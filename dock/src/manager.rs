//! App 全局 DockManager：平台后端、IPC 传输、对等窗口注册表与消息路由。
//!
//! 控制器（每窗口一个 `Entity<DockController>`）通过 Manager 广播/查询；Manager
//! 收到传输消息后用 `cx.defer` 延迟路由到控制器，避免在 Manager 借用期间重入
//! `manager.update` 造成借用冲突。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use futures::channel::mpsc;
use futures::StreamExt as _;
use gpui_kit::{App, AppContext as _, Context, Entity, Global, WeakEntity};

use crate::backend::{self, DockBackend};
use crate::controller::DockController;
use crate::protocol::{
    DockEdge, Message, PeerInfo, ScreenRect, WindowMeta, PROTOCOL_VERSION,
};
use crate::target::SnapConfig;
use crate::transport::{self, DockTransport, TransportEvent};

#[derive(Clone)]
pub(crate) struct DockGlobal {
    pub manager: Entity<DockManager>,
}

impl Global for DockGlobal {}

/// 初始化（幂等）：创建全局 `Entity<DockManager>`；若后端可用则启动传输线程。
pub fn init(cx: &mut App) -> Entity<DockManager> {
    if let Some(g) = cx.try_global::<DockGlobal>() {
        return g.manager.clone();
    }
    let manager = cx.new(|cx| DockManager::new(cx));
    cx.set_global(DockGlobal { manager: manager.clone() });
    manager
}

/// 读取已初始化的 Manager（未调用 `init` 时返回 None）。
pub fn get(cx: &App) -> Option<Entity<DockManager>> {
    cx.try_global::<DockGlobal>().map(|g| g.manager.clone())
}

#[derive(Default)]
struct PeerWindows {
    windows: HashMap<String, WindowMeta>,
}

pub struct DockManager {
    backend: Arc<dyn DockBackend>,
    transport: Option<Arc<dyn DockTransport>>,
    peer: PeerInfo,
    config: SnapConfig,
    local_metas: HashMap<String, WindowMeta>,
    local_controllers: HashMap<String, WeakEntity<DockController>>,
    peers: HashMap<String, PeerWindows>,
    peer_infos: HashMap<String, PeerInfo>,
    conn_peers: HashMap<u64, String>,
}

impl DockManager {
    fn new(cx: &mut Context<Self>) -> Self {
        let backend = backend::current();
        let peer = local_peer_info();
        let config = SnapConfig::default();
        let mut transport = None;

        if backend.available() {
            let (tx, mut rx) = mpsc::unbounded::<TransportEvent>();
            match transport::start(None, peer.clone(), tx) {
                Ok(t) => {
                    transport = Some(t);
                    cx.spawn(async move |this, cx| {
                        while let Some(ev) = rx.next().await {
                            let _ = this.update(cx, |mgr, cx| {
                                mgr.handle_transport_event(ev, cx);
                            });
                        }
                    })
                    .detach();
                }
                Err(err) => {
                    log::warn!("dock: transport start failed, cross-process disabled: {err}");
                }
            }
        }

        Self {
            backend,
            transport,
            peer,
            config,
            local_metas: HashMap::new(),
            local_controllers: HashMap::new(),
            peers: HashMap::new(),
            peer_infos: HashMap::new(),
            conn_peers: HashMap::new(),
        }
    }

    pub fn backend(&self) -> Arc<dyn DockBackend> {
        Arc::clone(&self.backend)
    }

    pub fn peer(&self) -> &PeerInfo {
        &self.peer
    }

    pub fn config(&self) -> SnapConfig {
        self.config
    }

    pub fn set_config(&mut self, config: SnapConfig, cx: &mut Context<Self>) {
        self.config = config;
        cx.notify();
    }

    /// 跨进程传输是否启动。
    pub fn is_active(&self) -> bool {
        self.transport.is_some()
    }

    pub fn broadcast(&self, msg: Message) {
        if let Some(t) = &self.transport {
            t.broadcast(msg);
        }
    }

    pub(crate) fn register(
        &mut self,
        token: String,
        controller: WeakEntity<DockController>,
        meta: WindowMeta,
        cx: &mut Context<Self>,
    ) {
        self.local_metas.insert(token.clone(), meta.clone());
        self.local_controllers.insert(token, controller);
        self.broadcast(Message::WindowUpsert { meta });
        cx.notify();
    }

    pub(crate) fn unregister(&mut self, token: &str, cx: &mut Context<Self>) {
        self.local_metas.remove(token);
        self.local_controllers.remove(token);
        self.broadcast(Message::WindowClosed { window: token.to_string() });
        cx.notify();
    }

    pub(crate) fn update_meta(&mut self, meta: WindowMeta, cx: &mut Context<Self>) {
        if self.local_metas.contains_key(&meta.window) {
            self.local_metas.insert(meta.window.clone(), meta.clone());
        }
        self.broadcast(Message::WindowUpsert { meta });
        cx.notify();
    }

    pub(crate) fn update_geometry(
        &mut self,
        token: &str,
        bounds: ScreenRect,
        scale: f64,
        embedded_into: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if let Some(meta) = self.local_metas.get_mut(token) {
            meta.bounds = bounds;
            meta.scale = scale;
            meta.embedded_into = embedded_into.clone();
        }
        self.broadcast(Message::WindowGeometry {
            window: token.to_string(),
            bounds,
            scale,
            embedded_into,
        });
        cx.notify();
    }

    /// 远端窗口被本窗口吸附后，更新 Manager 侧远端元数据。
    pub(crate) fn mark_remote_embedded(&mut self, source_token: &str, host_token: &str) {
        for pw in self.peers.values_mut() {
            if let Some(meta) = pw.windows.get_mut(source_token) {
                meta.embedded_into = Some(host_token.to_string());
            }
        }
    }

    pub(crate) fn mark_remote_detached(&mut self, source_token: &str) {
        for pw in self.peers.values_mut() {
            if let Some(meta) = pw.windows.get_mut(source_token) {
                meta.embedded_into = None;
            }
        }
    }

    /// 所有已知窗口（本地 + 远端），用于拖拽候选计算。
    pub fn all_metas(&self) -> Vec<WindowMeta> {
        let mut out: Vec<WindowMeta> = self.local_metas.values().cloned().collect();
        for pw in self.peers.values() {
            out.extend(pw.windows.values().cloned());
        }
        out
    }

    pub fn target_meta(&self, token: &str) -> Option<WindowMeta> {
        self.local_metas.get(token).cloned().or_else(|| {
            self.peers
                .values()
                .find_map(|pw| pw.windows.get(token).cloned())
        })
    }

    pub fn local_controller(&self, token: &str) -> Option<WeakEntity<DockController>> {
        self.local_controllers.get(token).cloned()
    }

    fn broadcast_hello(&self) {
        let windows: Vec<WindowMeta> = self.local_metas.values().cloned().collect();
        self.broadcast(Message::Hello {
            proto: PROTOCOL_VERSION,
            peer: self.peer.clone(),
            windows,
        });
    }

    fn route_local(
        &self,
        token: &str,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut DockController, &mut Context<DockController>) + 'static,
    ) {
        if let Some(weak) = self.local_controllers.get(token).cloned() {
            cx.defer(move |cx| {
                let _ = weak.update(cx, |controller, cx| f(controller, cx));
            });
        }
    }

    fn route_all(
        &self,
        cx: &mut Context<Self>,
        f: impl Fn(&mut DockController, &mut Context<DockController>) + Clone + 'static,
    ) {
        let weaks: Vec<WeakEntity<DockController>> =
            self.local_controllers.values().cloned().collect();
        for weak in weaks {
            let f = f.clone();
            cx.defer(move |cx| {
                let _ = weak.update(cx, |controller, cx| f(controller, cx));
            });
        }
    }

    fn remove_peer(&mut self, peer_id: &str) -> Vec<String> {
        self.peer_infos.remove(peer_id);
        self.peers
            .remove(peer_id)
            .map(|pw| pw.windows.into_keys().collect())
            .unwrap_or_default()
    }

    fn handle_transport_event(&mut self, ev: TransportEvent, cx: &mut Context<Self>) {
        match ev {
            TransportEvent::Connected { conn } => {
                log::debug!("dock: transport connected conn={conn}");
                // 新连接建立：广播我们的 Hello 快照（对端也会在 Connected 时广播）。
                self.broadcast_hello();
            }
            TransportEvent::Disconnected { conn } => {
                if let Some(peer_id) = self.conn_peers.remove(&conn) {
                    let windows = self.remove_peer(&peer_id);
                    self.route_all(cx, move |c, cx| {
                        c.on_peer_gone(&peer_id, &windows, cx);
                    });
                    cx.notify();
                }
            }
            TransportEvent::Message { conn, env } => {
                if env.from.peer_id == self.peer.peer_id {
                    return;
                }
                self.conn_peers.insert(conn, env.from.peer_id.clone());
                self.peer_infos
                    .entry(env.from.peer_id.clone())
                    .or_insert_with(|| env.from.clone());
                self.handle_message(env.from, env.msg, cx);
            }
        }
    }

    fn handle_message(&mut self, from: PeerInfo, msg: Message, cx: &mut Context<Self>) {
        let peer_id = from.peer_id.clone();
        dock_trace!("recv from={} kind={}", peer_id, crate::protocol::message_kind(&msg));
        match msg {
            Message::Hello { proto, peer: _, windows } => {
                if proto != PROTOCOL_VERSION {
                    log::warn!(
                        "dock: peer {} protocol {} != {}; ignoring",
                        peer_id,
                        proto,
                        PROTOCOL_VERSION
                    );
                    return;
                }
                let old: Vec<String> = self
                    .peers
                    .get(&peer_id)
                    .map(|pw| pw.windows.keys().cloned().collect())
                    .unwrap_or_default();
                let mut map = HashMap::new();
                for mut meta in windows {
                    meta.owner = from.clone();
                    if self.local_metas.contains_key(&meta.window) {
                        continue;
                    }
                    map.insert(meta.window.clone(), meta);
                }
                let removed: Vec<String> = old.into_iter().filter(|t| !map.contains_key(t)).collect();
                self.peers.insert(peer_id.clone(), PeerWindows { windows: map });
                for token in removed {
                    self.route_all(cx, move |c, cx| c.on_remote_window_closed(&token, cx));
                }
                cx.notify();
            }
            Message::WindowUpsert { mut meta } => {
                if self.local_metas.contains_key(&meta.window) {
                    return;
                }
                meta.owner = from.clone();
                let meta_clone = meta.clone();
                self.peers
                    .entry(peer_id)
                    .or_default()
                    .windows
                    .insert(meta.window.clone(), meta);
                self.route_all(cx, move |c, cx| c.on_remote_meta(meta_clone.clone(), cx));
                cx.notify();
            }
            Message::WindowGeometry { window, bounds, scale, embedded_into } => {
                for pw in self.peers.values_mut() {
                    if let Some(meta) = pw.windows.get_mut(&window) {
                        meta.bounds = bounds;
                        meta.scale = scale;
                        meta.embedded_into = embedded_into;
                        break;
                    }
                }
            }
            Message::WindowClosed { window } => {
                for pw in self.peers.values_mut() {
                    pw.windows.remove(&window);
                }
                let w = window.clone();
                self.route_all(cx, move |c, cx| c.on_remote_window_closed(&w, cx));
                cx.notify();
            }
            Message::Preview { source, target, edge, source_size, slot } => {
                self.route_local(&target, cx, move |c, cx| {
                    c.on_preview(&source, edge, source_size, slot.as_deref(), cx);
                });
            }
            Message::PreviewClear { source, target } => {
                self.route_local(&target, cx, move |c, cx| {
                    c.on_preview_clear(&source, cx);
                });
            }
            Message::DockRequest { source, target, edge, slot, mut meta } => {
                meta.owner = from.clone();
                self.peers
                    .entry(peer_id)
                    .or_default()
                    .windows
                    .insert(source.clone(), meta.clone());
                let source2 = source.clone();
                self.route_local(&target, cx, move |c, cx| {
                    c.on_dock_request(&source2, edge, slot.as_deref(), &meta, cx);
                });
            }
            Message::DockAccept { source, target, edge, slot, layout_rect } => {
                self.route_local(&source, cx, move |c, cx| {
                    c.on_dock_accept(&target, edge, slot.as_deref(), layout_rect, cx);
                });
            }
            Message::DockReject { source, target, reason } => {
                self.route_local(&source, cx, move |c, cx| {
                    c.on_dock_reject(&target, &reason, cx);
                });
            }
            Message::DockCommitted { source, target: _, layout_rect } => {
                self.route_local(&source, cx, move |c, cx| {
                    c.on_dock_committed(layout_rect, cx);
                });
            }
            Message::PaneConfigure { source, layout_rect } => {
                self.route_local(&source, cx, move |c, cx| {
                    c.on_pane_configure(layout_rect, cx);
                });
            }
            Message::DetachRequest { source, screen_rect } => {
                self.route_local(&source, cx, move |c, cx| {
                    c.on_detach_request(screen_rect, cx);
                });
            }
            Message::Detached { source, host, screen_rect: _ } => {
                let s1 = source.clone();
                let s2 = source.clone();
                self.route_local(&host, cx, move |c, cx| c.on_detached(&s1, cx));
                self.route_local(&source, cx, move |c, cx| c.on_detached_self(&s2, cx));
            }
            Message::MenuAction { target, action } => {
                self.route_local(&target, cx, move |c, cx| c.on_menu_action(action, cx));
            }
            Message::CloseRequest { target } => {
                self.route_local(&target, cx, move |c, cx| c.on_close_request(cx));
            }
            Message::SlotEditRequest { target } => {
                self.route_local(&target, cx, move |c, cx| c.on_slot_edit_request(cx));
            }
            Message::ThemeSync { target, theme } => {
                self.route_local(&target, cx, move |c, cx| {
                    c.on_theme_sync(&theme, cx)
                });
            }
            Message::HostClosing { host } => {
                self.route_all(cx, move |c, cx| c.on_host_closing(&host, cx));
            }
            Message::Bye { peer } => {
                let windows = self.remove_peer(&peer.peer_id);
                let pid = peer.peer_id.clone();
                self.route_all(cx, move |c, cx| c.on_peer_gone(&pid, &windows, cx));
                cx.notify();
            }
        }
    }
}

fn local_peer_info() -> PeerInfo {
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let app_id = std::env::var("DTK_DOCK_APP_ID").unwrap_or_else(|_| {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "dtk-gpui-app".to_string())
    });
    PeerInfo {
        peer_id: format!("p{pid:x}-{nanos:x}"),
        pid,
        app_id,
    }
}

/// 测试/调试用：列出已知远端窗口（(peer_id, window token)）。
pub fn peer_window_list(manager: &DockManager) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (pid, pw) in &manager.peers {
        for token in pw.windows.keys() {
            out.push((pid.clone(), token.clone()));
        }
    }
    out
}

/// 测试用：按目标边构造 `DockRequest` 所需 source meta 校验辅助（无 UI）。
#[allow(dead_code)]
pub(crate) fn edge_allowed(meta: &WindowMeta, edge: DockEdge) -> bool {
    crate::target::accepts_edge(meta, edge)
}
