//! T2 传输层单测：发现/握手/广播/唯一连接/断连清理。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use dock::protocol::{
    DockEdge, Envelope, Message, PeerInfo, ScreenRect, SizeI, WindowMeta, PROTOCOL_VERSION,
};
use dock::transport::{self, DockTransport, TransportEvent};
use futures::channel::mpsc;

fn peer(id: &str) -> PeerInfo {
    PeerInfo { peer_id: id.into(), pid: 400 + id.len() as u32, app_id: "dock-test".into() }
}

fn temp_dir(tag: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dtk-gpui-dock-test-{}-{tag}-{nonce}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn sock_count(dir: &PathBuf) -> usize {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".sock"))
                .count()
        })
        .unwrap_or(0)
}

struct Events {
    rx: mpsc::UnboundedReceiver<TransportEvent>,
    stash: Vec<TransportEvent>,
    connected: usize,
    disconnected: usize,
}

impl Events {
    fn new() -> (mpsc::UnboundedSender<TransportEvent>, Self) {
        let (tx, rx) = mpsc::unbounded();
        (tx, Self { rx, stash: Vec::new(), connected: 0, disconnected: 0 })
    }

    /// 等待一个满足谓词的事件；不匹配的事件保留在 stash（下次可再取）。
    fn wait_for(
        &mut self,
        timeout: Duration,
        mut pred: impl FnMut(&TransportEvent) -> bool,
    ) -> Option<TransportEvent> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(pos) = self.stash.iter().position(|e| pred(e)) {
                return Some(self.stash.remove(pos));
            }
            while let Ok(ev) = self.rx.try_recv() {
                match &ev {
                    TransportEvent::Connected { .. } => self.connected += 1,
                    TransportEvent::Disconnected { .. } => self.disconnected += 1,
                    _ => {}
                }
                if pred(&ev) {
                    return Some(ev);
                }
                self.stash.push(ev);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn wait_connected(&mut self, timeout: Duration) -> Option<u64> {
        match self.wait_for(timeout, |e| matches!(e, TransportEvent::Connected { .. }))? {
            TransportEvent::Connected { conn } => Some(conn),
            _ => unreachable!(),
        }
    }

    fn wait_message(
        &mut self,
        timeout: Duration,
        mut pred: impl FnMut(&Envelope) -> bool,
    ) -> Option<(u64, Envelope)> {
        match self.wait_for(timeout, |e| {
            matches!(e, TransportEvent::Message { env, .. } if pred(env))
        })? {
            TransportEvent::Message { conn, env } => Some((conn, env)),
            _ => unreachable!(),
        }
    }
}

#[test]
fn two_peers_discover_handshake_broadcast_and_disconnect() {
    let dir = temp_dir("two-peers");
    let (tx_a, mut ev_a) = Events::new();
    let (tx_b, mut ev_b) = Events::new();

    let a: std::sync::Arc<dyn DockTransport> =
        transport::start(Some(dir.clone()), peer("peer-a"), tx_a).expect("start A");
    let b: std::sync::Arc<dyn DockTransport> =
        transport::start(Some(dir.clone()), peer("peer-b"), tx_b).expect("start B");

    // 两个 socket 文件建立。
    assert_eq!(sock_count(&dir), 2);
    let ca = ev_a.wait_connected(Duration::from_secs(3)).expect("A connected");
    let _cb = ev_b.wait_connected(Duration::from_secs(3)).expect("B connected");

    // 握手 Hello 互达。
    let hello_a = Message::Hello {
        proto: PROTOCOL_VERSION,
        peer: peer("peer-a"),
        windows: vec![WindowMeta::minimal(
            "0xa1",
            peer("peer-a"),
            ScreenRect::new(0, 0, 400, 300),
        )],
    };
    let hello_b = Message::Hello {
        proto: PROTOCOL_VERSION,
        peer: peer("peer-b"),
        windows: vec![WindowMeta::minimal(
            "0xb1",
            peer("peer-b"),
            ScreenRect::new(500, 0, 400, 300),
        )],
    };
    a.broadcast(hello_a.clone());
    b.broadcast(hello_b.clone());
    let (_, got_a) = ev_a
        .wait_message(Duration::from_secs(3), |env| matches!(env.msg, Message::Hello { .. }))
        .expect("A got Hello from B");
    assert_eq!(got_a.from.peer_id, "peer-b");
    assert_eq!(got_a.msg, hello_b);
    let (_, got_b) = ev_b
        .wait_message(Duration::from_secs(3), |env| matches!(env.msg, Message::Hello { .. }))
        .expect("B got Hello from A");
    assert_eq!(got_b.from.peer_id, "peer-a");
    assert_eq!(got_b.msg, hello_a);

    // 广播低频/高频协议消息。
    let preview = Message::Preview {
        source: "0xa1".into(),
        target: "0xb1".into(),
        edge: Some(DockEdge::Bottom),
        source_size: SizeI::new(400, 300),
        slot: None,
    };
    a.broadcast(preview.clone());
    let (_, got) = ev_b
        .wait_message(Duration::from_secs(3), |env| matches!(env.msg, Message::Preview { .. }))
        .expect("B got Preview");
    assert_eq!(got.msg, preview);
    assert_eq!(got.from, peer("peer-a"));

    // 只有唯一连接：等待一段时间后每端 Connected 仍只收到 1 次。
    std::thread::sleep(Duration::from_millis(600));
    let _ = ev_a.wait_for(Duration::from_millis(1), |_| false);
    let _ = ev_b.wait_for(Duration::from_millis(1), |_| false);
    assert_eq!(ev_a.connected, 1, "A must have exactly one connection");
    assert_eq!(ev_b.connected, 1, "B must have exactly one connection");

    // 断开：B stop 后 A 收到 Disconnected，socket 文件被清理。
    b.stop();
    let _ = ev_b.wait_for(Duration::from_millis(1), |_| false);
    let disc = ev_a
        .wait_for(Duration::from_secs(3), |e| matches!(e, TransportEvent::Disconnected { .. }))
        .expect("A got Disconnected");
    match disc {
        TransportEvent::Disconnected { conn } => assert_eq!(conn, ca),
        _ => unreachable!(),
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    while sock_count(&dir) != 1 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(sock_count(&dir), 1, "B socket removed, A still present");

    a.stop();
    let deadline = Instant::now() + Duration::from_secs(2);
    while sock_count(&dir) != 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(sock_count(&dir), 0, "all sockets cleaned");
    drop(a);
    drop(b);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn broadcast_before_any_peer_is_harmless_and_orphan_socket_ignored() {
    let dir = temp_dir("orphan");
    // 伪造一个陈旧 socket 文件/目录项：连接失败应无害、不影响新进程。
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p00000001-dead.sock"), b"not-a-socket").unwrap();

    let (tx, mut ev) = Events::new();
    let a: std::sync::Arc<dyn DockTransport> =
        transport::start(Some(dir.clone()), peer("peer-solo"), tx).expect("start solo");
    // 无 peer 时广播不恐慌。
    a.broadcast(Message::WindowClosed { window: "0xnone".into() });
    std::thread::sleep(Duration::from_millis(400));
    let _ = ev.wait_for(Duration::from_millis(1), |_| false);
    assert_eq!(ev.connected, 0, "orphan file must not connect");
    assert!(sock_count(&dir) >= 2); // 原有伪文件 + 自己的 socket

    a.stop();
    drop(a);
    let _ = std::fs::remove_dir_all(&dir);
}
