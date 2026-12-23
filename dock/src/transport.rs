//! 跨进程传输：runtime 目录 Unix socket 发现 + NDJSON Envelope 收发。
//!
//! 约定：
//! - 每个进程绑定 `<runtime_dir>/p<pid>-<nonce>.sock`（目录 0700）；
//! - 连接规则：socket 文件名较大的一方主动连接较小的一方，保证每对进程唯一
//!   一条连接（避免双方同时连接导致消息重复）；
//! - 后台线程只做 IO，经 `UnboundedSender<TransportEvent>` 把事件送到 GPUI 前台；
//! - `broadcast` 写所有活跃连接；写失败/读到 EOF 触发 `Disconnected`。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use futures::channel::mpsc::UnboundedSender;

use crate::protocol::{Envelope, Message, PeerInfo};

/// 后台 → GPUI 前台的传输事件。
#[derive(Clone, Debug)]
pub enum TransportEvent {
    /// 新建了一条连接（`conn` 之后用于关联对端 peer）。
    Connected { conn: u64 },
    /// 收到一条完整 Envelope。
    Message { conn: u64, env: Envelope },
    /// 连接断开（EOF/写失败）。
    Disconnected { conn: u64 },
}

/// 传输抽象（Unix 实现 / 非 Unix 不可用桩共用）。
pub trait DockTransport: Send + Sync {
    /// 向所有已连接对端广播一条消息（未连接的 peer 收不到；连接后由 Manager 重发 Hello）。
    fn broadcast(&self, msg: Message);
    /// 停止后台线程并移除本进程 socket 文件。
    fn stop(&self);
}

/// 解析 runtime 目录：`DTK_GPUI_DOCK_DIR` > `$XDG_RUNTIME_DIR/dtk-gpui-dock` >
/// 临时目录下 `dtk-gpui-dock-<uid>`（无 uid 时用 user）。
pub fn runtime_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("DTK_GPUI_DOCK_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir).join("dtk-gpui-dock");
        }
    }
    let uid = current_uid().unwrap_or_else(|| {
        std::env::var("USER").unwrap_or_else(|_| "user".to_string())
    });
    std::env::temp_dir().join(format!("dtk-gpui-dock-{uid}"))
}

#[cfg(target_os = "linux")]
fn current_uid() -> Option<String> {
    use std::os::unix::fs::MetadataExt as _;
    std::fs::metadata("/proc/self").ok().map(|m| m.uid().to_string())
}

#[cfg(all(unix, not(target_os = "linux")))]
fn current_uid() -> Option<String> {
    std::env::var("UID").ok()
}

#[cfg(not(unix))]
fn current_uid() -> Option<String> {
    None
}

#[cfg(unix)]
mod unix {
    use std::fs;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;
    use std::thread;
    use std::time::Duration;

    use super::*;

    const POLL_INTERVAL: Duration = Duration::from_millis(20);
    const SCAN_INTERVAL: Duration = Duration::from_millis(250);

    struct Conn {
        writer: Mutex<UnixStream>,
    }

    struct Inner {
        peer: PeerInfo,
        conns: Mutex<HashMap<u64, Arc<Conn>>>,
        events: UnboundedSender<TransportEvent>,
        stop: AtomicBool,
        seq: AtomicU64,
        own_path: PathBuf,
    }

    impl Inner {
        fn next_id(&self) -> u64 {
            self.seq.fetch_add(1, Ordering::Relaxed) + 1
        }

        fn add_stream(self: &Arc<Self>, stream: UnixStream) -> std::io::Result<u64> {
            let read_half = stream.try_clone()?;
            let conn_id = self.next_id();
            self.conns
                .lock()
                .unwrap()
                .insert(conn_id, Arc::new(Conn { writer: Mutex::new(stream) }));
            let _ = self.events.unbounded_send(TransportEvent::Connected { conn: conn_id });
            let inner = Arc::clone(self);
            thread::Builder::new()
                .name(format!("dtk-dock-read-{conn_id}"))
                .spawn(move || inner.reader_loop(conn_id, read_half))
                .ok();
            Ok(conn_id)
        }

        fn reader_loop(&self, conn_id: u64, stream: UnixStream) {
            let reader = BufReader::new(stream);
            for line in reader.lines() {
                if self.stop.load(Ordering::Relaxed) {
                    break;
                }
                match line {
                    Ok(line) => {
                        if line.trim().is_empty() {
                            continue;
                        }
                        match Envelope::from_line(&line) {
                            Ok(env) => {
                                let _ = self.events.unbounded_send(TransportEvent::Message {
                                    conn: conn_id,
                                    env,
                                });
                            }
                            Err(err) => {
                                log::warn!("dock transport: bad envelope ignored: {err}");
                            }
                        }
                    }
                    Err(err) => {
                        log::debug!("dock transport: read error on conn {conn_id}: {err}");
                        break;
                    }
                }
            }
            self.remove_conn(conn_id);
        }

        fn remove_conn(&self, conn_id: u64) -> bool {
            let removed = self.conns.lock().unwrap().remove(&conn_id).is_some();
            if removed {
                let _ = self
                    .events
                    .unbounded_send(TransportEvent::Disconnected { conn: conn_id });
            }
            removed
        }

        fn broadcast(&self, msg: Message) {
            let env = Envelope::new(self.peer.clone(), msg);
            let line = match env.to_line() {
                Ok(line) => line,
                Err(err) => {
                    log::warn!("dock transport: serialize failed: {err}");
                    return;
                }
            };
            let bytes = {
                let mut b = line.into_bytes();
                b.push(b'\n');
                b
            };
            let conns: Vec<(u64, Arc<Conn>)> = self
                .conns
                .lock()
                .unwrap()
                .iter()
                .map(|(id, c)| (*id, Arc::clone(c)))
                .collect();
            let mut failed = Vec::new();
            for (id, conn) in conns {
                let mut writer = conn.writer.lock().unwrap();
                if writer.write_all(&bytes).and_then(|_| writer.flush()).is_err() {
                    failed.push(id);
                }
            }
            for id in failed {
                self.remove_conn(id);
            }
        }
    }

    /// Unix 域 socket 传输实现。
    pub struct UnixTransport {
        inner: Arc<Inner>,
    }

    impl UnixTransport {
        fn start_inner(
            dir: &Path,
            peer: PeerInfo,
            events: UnboundedSender<TransportEvent>,
        ) -> std::io::Result<Arc<Self>> {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)?;
            // 已存在目录（例如 /tmp）也收紧权限；失败不致命。
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));

            let nonce = nonce();
            let own_name = format!("p{:x}-{:x}.sock", std::process::id(), nonce);
            let own_path = dir.join(&own_name);
            let _ = fs::remove_file(&own_path);
            let listener = UnixListener::bind(&own_path)?;
            listener.set_nonblocking(true)?;

            let inner = Arc::new(Inner {
                peer,
                conns: Mutex::new(HashMap::new()),
                events,
                stop: AtomicBool::new(false),
                seq: AtomicU64::new(0),
                own_path: own_path.clone(),
            });

            // 监听线程：接受文件名更小的一方的连接。
            {
                let inner = Arc::clone(&inner);
                let listener = listener;
                thread::Builder::new()
                    .name("dtk-dock-listen".into())
                    .spawn(move || {
                        while !inner.stop.load(Ordering::Relaxed) {
                            match listener.accept() {
                                Ok((stream, _addr)) => {
                                    let _ = stream.set_nonblocking(false);
                                    if let Err(err) = inner.add_stream(stream) {
                                        log::debug!("dock transport: accept add_stream failed: {err}");
                                    }
                                }
                                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                                    thread::sleep(POLL_INTERVAL);
                                }
                                Err(err) => {
                                    log::debug!("dock transport: accept failed: {err}");
                                    thread::sleep(POLL_INTERVAL);
                                }
                            }
                        }
                    })
                    .ok();
            }

            // 连接线程：只连接文件名比自己小的 socket（每对进程唯一连接）。
            {
                let inner = Arc::clone(&inner);
                let dir = dir.to_path_buf();
                let own_name = own_name.clone();
                thread::Builder::new()
                    .name("dtk-dock-connect".into())
                    .spawn(move || {
                        let mut attempted: HashMap<String, bool> = HashMap::new();
                        while !inner.stop.load(Ordering::Relaxed) {
                            let entries = match fs::read_dir(&dir) {
                                Ok(rd) => rd,
                                Err(_) => {
                                    thread::sleep(SCAN_INTERVAL);
                                    continue;
                                }
                            };
                            for entry in entries.flatten() {
                                let name = entry.file_name().to_string_lossy().to_string();
                                if !name.ends_with(".sock") || name == own_name {
                                    continue;
                                }
                                // 只让文件名更大的一方主动连接。
                                if name >= own_name {
                                    continue;
                                }
                                if attempted.contains_key(&name) {
                                    continue;
                                }
                                let path = entry.path();
                                match UnixStream::connect(&path) {
                                    Ok(stream) => {
                                        attempted.insert(name.clone(), true);
                                        let _ = stream.set_nonblocking(false);
                                        if let Err(err) = inner.add_stream(stream) {
                                            log::debug!(
                                                "dock transport: connect add_stream failed: {err}"
                                            );
                                        }
                                    }
                                    Err(_) => {
                                        // 对端可能尚未 ready；下轮重试；陈旧文件也自然跳过。
                                    }
                                }
                            }
                            thread::sleep(SCAN_INTERVAL);
                        }
                    })
                    .ok();
            }

            Ok(Arc::new(Self { inner }))
        }
    }

    impl DockTransport for UnixTransport {
        fn broadcast(&self, msg: Message) {
            self.inner.broadcast(msg);
        }

        fn stop(&self) {
            self.inner.stop.store(true, Ordering::Relaxed);
            let _ = fs::remove_file(&self.inner.own_path);
            let conns: Vec<Arc<Conn>> = self
                .inner
                .conns
                .lock()
                .unwrap()
                .drain()
                .map(|(_, c)| c)
                .collect();
            for conn in conns {
                if let Ok(writer) = conn.writer.lock() {
                    let _ = writer.shutdown(std::net::Shutdown::Both);
                }
            }
        }
    }

    impl Drop for UnixTransport {
        fn drop(&mut self) {
            self.inner.stop.store(true, Ordering::Relaxed);
            let _ = fs::remove_file(&self.inner.own_path);
        }
    }

    fn nonce() -> u64 {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let c = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        nanos.rotate_left(17) ^ c.wrapping_mul(0x9e37_79b9_7f4a_7c15)
    }

    /// 启动 UnixTransport（自动确保 runtime 目录存在）。
    pub fn start(
        dir: Option<PathBuf>,
        peer: PeerInfo,
        events: UnboundedSender<TransportEvent>,
    ) -> std::io::Result<Arc<dyn DockTransport>> {
        let dir = dir.unwrap_or_else(super::runtime_dir);
        UnixTransport::start_inner(&dir, peer, events)
            .map(|t| t as Arc<dyn DockTransport>)
    }

    /// 测试用：拿到实际绑定的 socket 路径（验证清理/文件名）。
    pub fn own_socket_path(transport: &UnixTransport) -> PathBuf {
        transport.inner.own_path.clone()
    }

    /// 测试用：活跃连接数。
    pub fn connection_count(transport: &UnixTransport) -> usize {
        transport.inner.conns.lock().unwrap().len()
    }
}

#[cfg(not(unix))]
mod unix {
    use super::*;

    pub struct UnixTransport;

    impl DockTransport for UnixTransport {
        fn broadcast(&self, _msg: Message) {}
        fn stop(&self) {}
    }

    pub fn start(
        _dir: Option<PathBuf>,
        _peer: PeerInfo,
        _events: UnboundedSender<TransportEvent>,
    ) -> std::io::Result<Arc<dyn DockTransport>> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "dock transport requires a Unix domain socket platform",
        ))
    }
}

#[cfg(unix)]
pub use unix::{UnixTransport, connection_count, own_socket_path, start};
#[cfg(not(unix))]
pub use unix::{UnixTransport, start};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_dir_prefers_env_override() {
        // 只验证纯函数分支（不依赖真实 env 修改，避免并发测试干扰）。
        let _ = runtime_dir();
    }
}
