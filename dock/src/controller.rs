//! 每窗口 DockController：外扩拼接区域布局、宿主合并窗口 bounds 管理、30px 外沿
//! 预览外扩/恢复、客人区域三/X/关闭、焦点、菜单与手势。

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::channel::mpsc;
use futures::StreamExt as _;
use gpui_kit::{AnyWindowHandle, App, Context, Entity, Subscription, Window};
use theme::ActiveDtkTheme;

use crate::layout::{Axis, LayoutNode, LayoutResult, PaneRect, PaneRef, PaneSizes, RectF, Seam};
use crate::manager::{self, DockManager};
use crate::protocol::{
    DockEdge, DockEdges, MenuItem, Message, ScreenRect, SizeI, SlotSpec, WindowMeta,
};
use crate::target::{self, Candidate, SnapConfig};

/// 槽位环带宽度（逻辑像素）；guest 窗口在槽位矩形内缩该值。
pub const SLOT_GUTTER_LOGICAL: f32 = 4.0;
/// 外扩预览边宽度（逻辑像素）：拖到边缘时在宿主外侧多出的 30px 预览带。
pub const PREVIEW_OUTER_LOGICAL: f32 = 30.0;
/// 未收到 UI 上报前的标题栏/客人顶条默认高度（逻辑像素）。
pub const DEFAULT_TITLEBAR_LOGICAL: f32 = 50.0;
/// 桌面槽位编辑时的最小区域尺寸（逻辑像素）。
pub const MIN_SLOT_SIZE_LOGICAL: (f32, f32) = (80.0, 60.0);

/// 槽位编辑缩放手柄（8 向）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotResizeHandle {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl SlotResizeHandle {
    pub fn moves_left(self) -> bool {
        matches!(self, Self::Left | Self::TopLeft | Self::BottomLeft)
    }
    pub fn moves_right(self) -> bool {
        matches!(self, Self::Right | Self::TopRight | Self::BottomRight)
    }
    pub fn moves_top(self) -> bool {
        matches!(self, Self::Top | Self::TopLeft | Self::TopRight)
    }
    pub fn moves_bottom(self) -> bool {
        matches!(self, Self::Bottom | Self::BottomLeft | Self::BottomRight)
    }
}

/// 槽位编辑中的一次指针交互（坐标均为窗口本地逻辑像素）。
#[derive(Clone, Debug, PartialEq)]
pub enum SlotEditInteraction {
    Draw { start: (f32, f32), current: (f32, f32) },
    Move { id: String, start: (f32, f32), orig: RectF },
    Resize {
        id: String,
        handle: SlotResizeHandle,
        start: (f32, f32),
        orig: RectF,
    },
}

/// 菜单目标：宿主自己的标题栏菜单 or 某个已拼接客人区域的菜单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuTarget {
    Host,
    Pane(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenMenu {
    pub target: MenuTarget,
    pub submenu: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreviewState {
    pub source: String,
    pub edge: Option<DockEdge>,
    pub slot: Option<String>,
    pub source_size: SizeI,
}

#[derive(Clone, Debug)]
pub struct DragState {
    pub candidate: Option<Candidate>,
    pub started_at: Instant,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GestureKind {
    Seam {
        path: Vec<u8>,
        axis: Axis,
        remote: Option<String>,
    },
    Slot {
        slot_id: String,
        remote: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GesturePhase {
    Pending,
    Armed,
    Detaching,
    /// 直接拖动拼接缝调整相邻客人区域尺寸。
    Resizing,
}

#[derive(Clone, Debug)]
pub struct HostGesture {
    pub kind: GestureKind,
    pub phase: GesturePhase,
    pub started_at: Instant,
    pub start_pointer: Option<(i32, i32)>,
    pub last_pointer: (i32, i32),
    pub grab_offset: (f64, f64),
    pub pane_size: SizeI,
    /// 开始拖动拼接缝时的客人区域逻辑尺寸（内容区）。
    pub initial_remote_size: (f32, f32),
}

impl HostGesture {
    /// Detaching 阶段幽灵矩形在宿主窗口客户区内的逻辑矩形（供 UI 根层绘制）。
    pub fn ghost_window_rect(&self, host_origin: (i32, i32), scale: f64) -> Option<RectF> {
        if self.phase != GesturePhase::Detaching {
            return None;
        }
        let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        let x = self.last_pointer.0 as f64 - self.grab_offset.0 - host_origin.0 as f64;
        let y = self.last_pointer.1 as f64 - self.grab_offset.1 - host_origin.1 as f64;
        Some(RectF::new(
            (x / s) as f32,
            (y / s) as f32,
            (self.pane_size.width as f64 / s) as f32,
            (self.pane_size.height as f64 / s) as f32,
        ))
    }
}

/// 一个已拼接的客人区域：元数据 + 客人内容区逻辑尺寸（不含其标题栏）。
#[derive(Clone, Debug)]
pub struct RemoteRegion {
    pub meta: WindowMeta,
    pub size_logical: (f32, f32),
}

pub(crate) struct HostState {
    pub layout: LayoutNode,
    pub remotes: HashMap<String, RemoteRegion>,
    pub slot_panes: HashMap<String, String>,
    pub last_rects: HashMap<String, ScreenRect>,
}

impl HostState {
    pub(crate) fn new() -> Self {
        Self {
            layout: LayoutNode::local(),
            remotes: HashMap::new(),
            slot_panes: HashMap::new(),
            last_rects: HashMap::new(),
        }
    }
}

#[derive(Default)]
pub(crate) struct GuestState {
    pub drag: Option<DragState>,
    pub pending_dock: Option<Candidate>,
    /// 吸附到宿主槽位时记录 slot id（用于长按 3s 请求宿主进入编辑态）。
    pub slot: Option<String>,
    pub edit_hold_stop: Option<Arc<AtomicBool>>,
    pub edit_hold_gen: u64,
}

/// 显示用区域布局（已应用 30px 外扩预览偏移/预览带）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplayLayout {
    pub panes: Vec<PaneRect>,
    pub seams: Vec<Seam>,
    /// 显示窗口逻辑总尺寸（含预览外扩）。
    pub size: (f32, f32),
    /// 预览外侧 30px 高亮带（窗口本地逻辑坐标）；无外扩预览为 None。
    pub preview_band: Option<RectF>,
}
impl DisplayLayout {
    pub fn pane(&self, pane: &PaneRef) -> Option<&PaneRect> {
        self.panes.iter().find(|p| &p.pane == pane)
    }
}

/// 菜单动作路由：宿主菜单在本地执行，客人区域菜单经 IPC 回传 guest。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuActionRoute {
    Local,
    Remote { window: String, action: usize },
}

pub fn route_menu_action(target: &MenuTarget, action: usize) -> MenuActionRoute {
    match target {
        MenuTarget::Host => MenuActionRoute::Local,
        MenuTarget::Pane(window) => MenuActionRoute::Remote {
            window: window.clone(),
            action,
        },
    }
}

/// 宿主校验 `DockRequest` 后的纯决策结果（外扩拼接）。
#[derive(Clone, Debug, PartialEq)]
pub struct DockPlan {
    pub layout: LayoutNode,
    pub region_size_logical: (f32, f32),
    pub region_rect_logical: RectF,
    /// guest 子 X 窗口落点：宿主窗口客户区设备像素矩形（区域去掉顶部标题条）。
    pub child_rect_local_device: ScreenRect,
    pub slot_id: Option<String>,
}

/// 纯函数：计算外扩拼接落点（不触碰后端/GPUI）。
#[allow(clippy::too_many_arguments)]
pub fn plan_dock(
    host_layout: &LayoutNode,
    host_meta: &WindowMeta,
    source_meta: &WindowMeta,
    edge: Option<DockEdge>,
    slot: Option<&str>,
    sizes: &PaneSizes,
    titlebar_h: f32,
    host_scale: f64,
    slot_panes: &HashMap<String, String>,
) -> Result<DockPlan, String> {
    if host_meta.window.is_empty() {
        return Err("host inactive".into());
    }
    if source_meta.window == host_meta.window {
        return Err("self dock".into());
    }
    target::request_allowed(source_meta, host_meta, edge, slot).map_err(|e| e.to_string())?;
    let scale = if host_scale.is_finite() && host_scale > 0.0 {
        host_scale
    } else {
        1.0
    };

    if let Some(slot_id) = slot {
        let Some(slot_spec) = host_meta.slots.iter().find(|s| s.id == slot_id) else {
            return Err("unknown slot".into());
        };
        if slot_panes.contains_key(slot_id) {
            return Err("slot occupied".into());
        }
        let rect = slot_guest_rect_device(slot_spec, scale);
        let region_rect = RectF::new(
            slot_spec.rect.x as f32 / scale as f32,
            slot_spec.rect.y as f32 / scale as f32,
            slot_spec.rect.width as f32 / scale as f32,
            slot_spec.rect.height as f32 / scale as f32,
        );
        return Ok(DockPlan {
            layout: host_layout.clone(),
            region_size_logical: (region_rect.width, region_rect.height),
            region_rect_logical: region_rect,
            child_rect_local_device: rect,
            slot_id: Some(slot_id.to_string()),
        });
    }

    let edge = edge.ok_or_else(|| "missing edge".to_string())?;
    let source_scale = if source_meta.scale.is_finite() && source_meta.scale > 0.0 {
        source_meta.scale
    } else {
        1.0
    };
    let tb = titlebar_h.max(0.0);
    // 只合并客人内容区（不含其标题栏）。
    let guest_size = (
        (source_meta.bounds.width as f64 / source_scale).max(1.0) as f32,
        ((source_meta.bounds.height as f64 / source_scale) - tb as f64).max(1.0) as f32,
    );
    let new_layout = host_layout.insert_edge(edge, &source_meta.window);
    let mut new_sizes = sizes.clone();
    new_sizes.titlebar = tb;
    new_sizes
        .remote
        .insert(source_meta.window.clone(), guest_size);
    let result = new_layout.compute(&new_sizes);
    let Some(pane) = result.pane(&PaneRef::Remote(source_meta.window.clone())) else {
        return Err("region missing".into());
    };
    let r = pane.rect;
    let child = logical_rect_to_device(r, scale);
    Ok(DockPlan {
        layout: new_layout,
        region_size_logical: guest_size,
        region_rect_logical: r,
        child_rect_local_device: child,
        slot_id: None,
    })
}

pub struct DockController {
    token: Option<String>,
    manager: Entity<DockManager>,
    scale: f64,
    active: bool,
    meta: WindowMeta,
    window_handle: Option<AnyWindowHandle>,
    menu_handler: Option<Rc<dyn Fn(usize, &mut App)>>,
    pub(crate) host: HostState,
    pub(crate) guest: GuestState,
    open_menu: Option<OpenMenu>,
    overlay_present: bool,
    guests_covered: bool,
    preview: Option<PreviewState>,
    gesture: Option<HostGesture>,
    poll_stop: Option<Arc<AtomicBool>>,
    poll_gen: u64,
    local_size: Cell<(f32, f32)>,
    local_screen_origin: Cell<(i32, i32)>,
    titlebar_height: Cell<f32>,
    preview_window_edge: Option<DockEdge>,
    /// 宿主是否启用桌面槽位编辑（长按 3s 进入编辑、拖动/缩放区域、保存锁定）。
    slot_edit_enabled: bool,
    slot_edit_mode: bool,
    slot_edit_selected: Option<String>,
    slot_edit_interaction: Option<SlotEditInteraction>,
    slot_edit_dirty: bool,
    slot_save_handler: Option<Rc<dyn Fn(&[SlotSpec], &mut App)>>,
    /// 嵌入态右上角浮动三/X 抽屉悬停态与动画代次。
    floating_controls_hover: bool,
    floating_controls_epoch: u64,
    /// 宿主关闭前是否已同步摘出全部客人（避免重复执行）。
    host_close_prepared: bool,
    /// 拖动拼接缝期间：隐藏客人 X 子窗口，仅宿主 GPUI 绘制占位并实时分栏。
    split_resize_active: bool,
    /// 宿主菜单面板/子菜单矩形（宿主本地设备像素）：用于在重叠客人上挖洞显示菜单。
    menu_panel_rects: Vec<ScreenRect>,
    /// 宿主当前主题名（用于新客人拼接时补发）。
    current_theme: Option<String>,
    /// 客人是否接受宿主主题同步（默认接受；可关闭）。
    theme_sync_enabled: bool,
    theme_handler: Option<Rc<dyn Fn(&str, &mut App)>>,
    _subs: Vec<Subscription>,
}

impl DockController {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let manager = manager::init(cx);
        let (backend, peer) = {
            let m = manager.read(cx);
            (m.backend(), m.peer().clone())
        };
        let token = backend.window_token(window);
        let active = token.is_some();
        let scale = if active { backend.scale_factor(window) } else { 1.0 };
        let bounds = token
            .as_ref()
            .and_then(|t| backend.screen_rect(t))
            .unwrap_or_default();
        let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        let logical = (
            (bounds.width as f32 / s as f32).max(1.0),
            (bounds.height as f32 / s as f32).max(1.0),
        );
        let window_handle = Some(window.window_handle());
        let meta = WindowMeta {
            window: token.clone().unwrap_or_default(),
            owner: peer,
            title: String::new(),
            kind: "app".to_string(),
            bounds,
            scale: s,
            host_edges: DockEdges::ALL.bits(),
            snap_distance: None,
            accept_kinds: Vec::new(),
            min_size: SizeI::new(
                (160.0 * s).round().max(1.0) as i32,
                (120.0 * s).round().max(1.0) as i32,
            ),
            menu: Vec::new(),
            embedded_into: None,
            slots: Vec::new(),
        };

        let mut this = Self {
            token: token.clone(),
            manager: manager.clone(),
            scale: s,
            active,
            meta,
            window_handle,
            menu_handler: None,
            host: HostState::new(),
            guest: GuestState::default(),
            open_menu: None,
            overlay_present: false,
            guests_covered: false,
            preview: None,
            gesture: None,
            poll_stop: None,
            poll_gen: 0,
            local_size: Cell::new(logical),
            local_screen_origin: Cell::new((bounds.x, bounds.y)),
            titlebar_height: Cell::new(DEFAULT_TITLEBAR_LOGICAL),
            preview_window_edge: None,
            slot_edit_enabled: false,
            slot_edit_mode: false,
            slot_edit_selected: None,
            slot_edit_interaction: None,
            slot_edit_dirty: false,
            slot_save_handler: None,
            floating_controls_hover: false,
            floating_controls_epoch: 0,
            host_close_prepared: false,
            split_resize_active: false,
            menu_panel_rects: Vec::new(),
            current_theme: None,
            theme_sync_enabled: true,
            theme_handler: None,
            _subs: Vec::new(),
        };

        if let (true, Some(tok)) = (active, token) {
            let weak = cx.entity().downgrade();
            let meta = this.meta.clone();
            manager.update(cx, |mgr, cx| mgr.register(tok, weak, meta, cx));
        }

        let sub = cx.observe_window_bounds(window, |this, _window, cx| {
            this.sync_geometry(cx);
            cx.notify();
        });
        this._subs.push(sub);

        // WM 关闭（标题栏 X / 窗管 close）时，先同步把客人 X 窗口摘出回 root，
        // 再允许宿主窗口销毁；否则子窗口会随父窗口一起被 X 服务器销毁。
        let weak_close = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_window, cx| {
            let _ = weak_close.update(cx, |c, cx| c.prepare_host_close(cx));
            true
        });

        let release = cx.on_release(|this, cx| {
            let manager = this.manager.clone();
            let token = this.token.clone();
            let guests: Vec<(String, ScreenRect)> = this
                .host
                .remotes
                .keys()
                .cloned()
                .chain(this.host.slot_panes.values().cloned())
                .filter_map(|guest| {
                    this.guest_window_screen_rect(&guest)
                        .map(|rect| (guest, rect))
                })
                .collect();
            // 先把客人 X 窗口直接摘出回 root 顶层，避免宿主 X 窗口销毁时连带销毁
            // 子窗口（宿主进程退出后客人仍能恢复自己的窗口/标题栏）。
            let backend = manager.read(cx).backend();
            for (guest, screen_rect) in &guests {
                if let Err(err) = backend.detach(guest, *screen_rect) {
                    log::warn!("dock: host release detach {guest} failed: {err}");
                }
            }
            let _ = manager.update(cx, |mgr, cx| {
                if let Some(token) = &token {
                    mgr.broadcast(Message::HostClosing { host: token.clone() });
                    for (guest, screen_rect) in guests {
                        mgr.broadcast(Message::DetachRequest {
                            source: guest,
                            screen_rect,
                        });
                    }
                    mgr.unregister(token, cx);
                }
            });
        });
        this._subs.push(release);
        this
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn is_embedded(&self) -> bool {
        self.meta.embedded_into.is_some()
    }

    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    pub fn meta(&self) -> &WindowMeta {
        &self.meta
    }

    pub(crate) fn backend(&self, cx: &App) -> Arc<dyn crate::backend::DockBackend> {
        self.manager.read(cx).backend()
    }

    pub(crate) fn config(&self, cx: &App) -> SnapConfig {
        self.manager.read(cx).config()
    }

    pub(crate) fn broadcast(&self, msg: Message, cx: &mut Context<Self>) {
        self.manager.update(cx, |mgr, _| mgr.broadcast(msg));
    }

    // ------------------------------------------------------------------ meta

    fn push_meta(&self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        let meta = self.meta.clone();
        self.manager.update(cx, |mgr, cx| mgr.update_meta(meta, cx));
    }

    pub fn set_title(&mut self, title: impl Into<String>, cx: &mut Context<Self>) {
        let title = title.into();
        if self.meta.title != title {
            self.meta.title = title;
            self.push_meta(cx);
        }
    }

    pub fn set_kind(&mut self, kind: impl Into<String>, cx: &mut Context<Self>) {
        let kind = kind.into();
        if self.meta.kind != kind {
            self.meta.kind = kind;
            self.push_meta(cx);
        }
    }

    pub fn set_min_size(&mut self, width: f32, height: f32, cx: &mut Context<Self>) {
        let s = self.scale as f32;
        let sz = SizeI::new(
            (width.max(1.0) * s).round() as i32,
            (height.max(1.0) * s).round() as i32,
        );
        if self.meta.min_size != sz {
            self.meta.min_size = sz;
            self.push_meta(cx);
        }
    }

    pub fn set_accept(
        &mut self,
        edges: DockEdges,
        accept_kinds: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        if self.meta.host_edges != edges.bits() || self.meta.accept_kinds != accept_kinds {
            self.meta.host_edges = edges.bits();
            self.meta.accept_kinds = accept_kinds;
            self.push_meta(cx);
        }
    }

    pub fn set_slots(&mut self, slots: Vec<SlotSpec>, cx: &mut Context<Self>) {
        if self.meta.slots != slots {
            self.meta.slots = slots;
            self.push_meta(cx);
        }
    }

    /// 应用自定义本窗口的磁吸距离（逻辑像素）；`0` 表示只接受完全贴边。
    pub fn set_snap_distance(&mut self, distance: f64, cx: &mut Context<Self>) {
        let v = if distance.is_finite() {
            Some(distance.max(0.0))
        } else {
            None
        };
        if self.meta.snap_distance != v {
            self.meta.snap_distance = v;
            self.push_meta(cx);
        }
    }

    /// 清除窗口级磁吸距离覆盖，回退全局默认/宿主配置。
    pub fn clear_snap_distance(&mut self, cx: &mut Context<Self>) {
        if self.meta.snap_distance.is_some() {
            self.meta.snap_distance = None;
            self.push_meta(cx);
        }
    }

    /// 启用/关闭桌面槽位编辑能力（长按 3s 进入编辑态、任意区域绘制/移动/缩放/保存锁定）。
    pub fn set_slot_edit_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.slot_edit_enabled != enabled {
            self.slot_edit_enabled = enabled;
            if !enabled && self.slot_edit_mode {
                self.set_slot_edit_mode(false, cx);
            }
            cx.notify();
        }
    }

    /// 当前全局默认吸附距离（逻辑像素；本窗口未配置时生效）。
    pub fn config_snap_distance(&self, cx: &App) -> f64 {
        self.config(cx).distance
    }

    pub fn slot_edit_enabled(&self) -> bool {
        self.slot_edit_enabled
    }

    pub fn slot_edit_mode(&self) -> bool {
        self.slot_edit_mode
    }

    pub fn slot_edit_selected(&self) -> Option<&str> {
        self.slot_edit_selected.as_deref()
    }

    /// 保存桌面槽位布局时回调（应用可落盘持久化）；参数为最终 `SlotSpec` 列表。
    pub fn set_slot_save_handler(&mut self, handler: impl Fn(&[SlotSpec], &mut App) + 'static) {
        self.slot_save_handler = Some(Rc::new(handler));
    }

    /// 槽位可编辑区域（窗口本地逻辑坐标）：标题栏下方的内容区。
    pub fn slot_edit_bounds(&self) -> RectF {
        let (w, h) = self.local_size.get();
        let tb = self.titlebar_height.get().clamp(0.0, h.max(0.0));
        RectF::new(0.0, tb, w.max(1.0), (h - tb).max(1.0))
    }

    fn slot_logical_rect(&self, slot: &SlotSpec) -> RectF {
        let s = if self.scale.is_finite() && self.scale > 0.0 {
            self.scale
        } else {
            1.0
        } as f32;
        RectF::new(
            slot.rect.x as f32 / s,
            slot.rect.y as f32 / s,
            slot.rect.width as f32 / s,
            slot.rect.height as f32 / s,
        )
    }

    fn set_slot_logical_rect(&mut self, id: &str, rect: RectF) -> bool {
        let dev = logical_rect_to_device(rect, self.scale);
        if let Some(slot) = self.meta.slots.iter_mut().find(|s| s.id == id) {
            if slot.rect != dev {
                slot.rect = dev;
                return true;
            }
        }
        false
    }

    fn next_slot_id(&self) -> String {
        let mut n = 1usize;
        loop {
            let id = format!("slot-{n}");
            if !self.meta.slots.iter().any(|s| s.id == id) {
                return id;
            }
            n += 1;
        }
    }

    /// 进入/退出槽位编辑态。编辑态下宿主隐藏已嵌入客人 X 子窗口并渲染可编辑区域；
    /// 退出即锁定布局（保存路径见 `save_slot_layout`）。
    pub fn set_slot_edit_mode(&mut self, editing: bool, cx: &mut Context<Self>) {
        let editing = editing && self.slot_edit_enabled;
        if self.slot_edit_mode == editing {
            return;
        }
        if editing {
            self.open_menu = None;
            self.preview = None;
            self.hide_preview_highlight(cx);
            self.gesture = None;
            self.stop_pointer_poll();
            self.slot_edit_selected = None;
            self.slot_edit_interaction = None;
            self.slot_edit_dirty = false;
            self.slot_edit_mode = true;
            self.sync_guest_cover(cx);
        } else {
            self.slot_edit_interaction = None;
            self.slot_edit_selected = None;
            if self.slot_edit_dirty {
                self.slot_edit_dirty = false;
                self.push_meta(cx);
            }
            self.slot_edit_mode = false;
            self.sync_remote_children(cx);
            self.sync_guest_cover(cx);
        }
        cx.notify();
    }

    /// 保存并锁定槽位布局：退出编辑态、恢复客人窗口、通知保存回调。
    pub fn save_slot_layout(&mut self, cx: &mut Context<Self>) {
        if !self.slot_edit_mode {
            return;
        }
        if self.slot_edit_dirty {
            self.slot_edit_dirty = false;
            self.push_meta(cx);
        }
        let slots = self.meta.slots.clone();
        self.slot_edit_interaction = None;
        self.slot_edit_selected = None;
        self.slot_edit_mode = false;
        self.sync_remote_children(cx);
        self.sync_guest_cover(cx);
        if let Some(handler) = self.slot_save_handler.clone() {
            handler(&slots, cx);
        }
        cx.notify();
    }

    pub fn slot_edit_draft(&self) -> Option<RectF> {
        match &self.slot_edit_interaction {
            Some(SlotEditInteraction::Draw { start, current }) => {
                Some(rect_from_drag(*start, *current, self.slot_edit_bounds()))
            }
            _ => None,
        }
    }

    pub fn select_slot(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        if self.slot_edit_selected != id {
            self.slot_edit_selected = id;
            cx.notify();
        }
    }

    /// 在桌面空白处开始拖拽绘制新区域（窗口本地逻辑坐标）。
    pub fn begin_slot_draw(&mut self, pos: (f32, f32), cx: &mut Context<Self>) {
        if !self.slot_edit_mode {
            return;
        }
        self.slot_edit_selected = None;
        self.slot_edit_interaction = Some(SlotEditInteraction::Draw {
            start: pos,
            current: pos,
        });
        cx.notify();
    }

    /// 开始拖动已有区域（移动）。
    pub fn begin_slot_move(&mut self, id: &str, pos: (f32, f32), cx: &mut Context<Self>) {
        if !self.slot_edit_mode {
            return;
        }
        let Some(slot) = self.meta.slots.iter().find(|s| s.id == id) else {
            return;
        };
        let orig = self.slot_logical_rect(slot);
        self.slot_edit_selected = Some(id.to_string());
        self.slot_edit_interaction = Some(SlotEditInteraction::Move {
            id: id.to_string(),
            start: pos,
            orig,
        });
        cx.notify();
    }

    /// 开始拖动缩放手柄改变区域大小。
    pub fn begin_slot_resize(
        &mut self,
        id: &str,
        handle: SlotResizeHandle,
        pos: (f32, f32),
        cx: &mut Context<Self>,
    ) {
        if !self.slot_edit_mode {
            return;
        }
        let Some(slot) = self.meta.slots.iter().find(|s| s.id == id) else {
            return;
        };
        let orig = self.slot_logical_rect(slot);
        self.slot_edit_selected = Some(id.to_string());
        self.slot_edit_interaction = Some(SlotEditInteraction::Resize {
            id: id.to_string(),
            handle,
            start: pos,
            orig,
        });
        cx.notify();
    }

    /// 编辑态指针移动：更新绘制草稿 / 移动 / 缩放（仅本地更新，松手后广播）。
    pub fn update_slot_edit_pointer(&mut self, pos: (f32, f32), cx: &mut Context<Self>) {
        let Some(inter) = self.slot_edit_interaction.clone() else {
            return;
        };
        let bounds = self.slot_edit_bounds();
        match inter {
            SlotEditInteraction::Draw { start, .. } => {
                self.slot_edit_interaction = Some(SlotEditInteraction::Draw {
                    start,
                    current: pos,
                });
                cx.notify();
            }
            SlotEditInteraction::Move { id, start, orig } => {
                let rect = clamp_move_rect(orig, pos.0 - start.0, pos.1 - start.1, bounds);
                if self.set_slot_logical_rect(&id, rect) {
                    self.slot_edit_dirty = true;
                    cx.notify();
                }
            }
            SlotEditInteraction::Resize {
                id,
                handle,
                start,
                orig,
            } => {
                let rect = resize_slot_rect(
                    orig,
                    handle,
                    pos.0 - start.0,
                    pos.1 - start.1,
                    MIN_SLOT_SIZE_LOGICAL,
                    bounds,
                );
                if self.set_slot_logical_rect(&id, rect) {
                    self.slot_edit_dirty = true;
                    cx.notify();
                }
            }
        }
    }

    /// 指针松开：完成绘制（达到最小尺寸则创建区域）或提交移动/缩放并广播。
    pub fn finish_slot_edit_pointer(&mut self, cx: &mut Context<Self>) {
        let Some(inter) = self.slot_edit_interaction.take() else {
            return;
        };
        match inter {
            SlotEditInteraction::Draw { start, current } => {
                let r = rect_from_drag(start, current, self.slot_edit_bounds());
                if r.width >= MIN_SLOT_SIZE_LOGICAL.0
                    && r.height >= MIN_SLOT_SIZE_LOGICAL.1
                {
                    let _ = self.add_slot_logical(r, cx);
                }
            }
            SlotEditInteraction::Move { .. } | SlotEditInteraction::Resize { .. } => {
                if self.slot_edit_dirty {
                    self.slot_edit_dirty = false;
                    self.push_meta(cx);
                    self.sync_remote_children(cx);
                }
            }
        }
        cx.notify();
    }

    /// 新增任意逻辑矩形槽位（窗口本地逻辑坐标，自动生成 id 并广播）。
    pub fn add_slot_logical(&mut self, rect: RectF, cx: &mut Context<Self>) -> Option<String> {
        let bounds = self.slot_edit_bounds();
        let r = clamp_slot_rect(rect, bounds, MIN_SLOT_SIZE_LOGICAL)?;
        let id = self.next_slot_id();
        let spec = SlotSpec::new(id.clone(), logical_rect_to_device(r, self.scale));
        self.meta.slots.push(spec);
        self.slot_edit_selected = Some(id.clone());
        self.push_meta(cx);
        cx.notify();
        Some(id)
    }

    /// 删除槽位；若槽位内有已吸附客人则先请求其解吸附恢复独立窗口。
    pub fn remove_slot(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(idx) = self.meta.slots.iter().position(|s| s.id == id) else {
            return;
        };
        let slot = self.meta.slots.remove(idx);
        let occupied = self
            .host
            .slot_panes
            .iter()
            .find(|(sid, _)| sid.as_str() == id)
            .map(|(_, guest)| guest.clone());
        if let Some(guest) = occupied {
            let guest_rect = slot_guest_rect_device(&slot, self.scale);
            let base = self.base_window_bounds();
            let content_rect = ScreenRect::new(
                base.x + guest_rect.x,
                base.y + guest_rect.y,
                guest_rect.width,
                guest_rect.height,
            );
            let screen_rect = expand_content_to_window(
                content_rect,
                self.titlebar_height.get(),
                self.scale,
            );
            self.host.slot_panes.remove(id);
            self.host.last_rects.remove(&guest);
            self.broadcast(
                Message::DetachRequest {
                    source: guest,
                    screen_rect,
                },
                cx,
            );
        }
        if self.slot_edit_selected.as_deref() == Some(id) {
            self.slot_edit_selected = None;
        }
        self.push_meta(cx);
        self.sync_remote_children(cx);
        cx.notify();
    }

    /// 查询某槽位内已吸附客人的元数据（用于编辑态显示标题）。
    pub fn slot_guest_meta(&self, cx: &App, slot_id: &str) -> Option<WindowMeta> {
        let guest = self.host.slot_panes.get(slot_id)?;
        self.manager.read(cx).target_meta(guest)
    }

    pub fn set_menu(&mut self, items: Vec<MenuItem>, cx: &mut Context<Self>) {
        if self.meta.menu != items {
            self.meta.menu = items;
            self.push_meta(cx);
        }
    }

    pub fn set_menu_handler(&mut self, handler: impl Fn(usize, &mut App) + 'static) {
        self.menu_handler = Some(Rc::new(handler));
    }

    pub fn local_menu(&self) -> &[MenuItem] {
        &self.meta.menu
    }

    pub fn menu_handler(&self) -> Option<&Rc<dyn Fn(usize, &mut App)>> {
        self.menu_handler.as_ref()
    }

    pub fn focus_self(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        let Some(token) = self.token.clone() else { return };
        let backend = self.backend(cx);
        let _ = backend.set_focus(&token);
    }

    // -------------------------------------------------------------- geometry

    pub fn set_titlebar_height(&self, height: f32) {
        self.titlebar_height.set(height.max(0.0));
    }

    pub fn titlebar_height(&self) -> f32 {
        self.titlebar_height.get()
    }

    pub fn local_size(&self) -> (f32, f32) {
        self.local_size.get()
    }

    pub fn local_screen_origin(&self) -> (i32, i32) {
        self.local_screen_origin.get()
    }

    pub fn layout_sizes(&self) -> PaneSizes {
        let mut sizes = PaneSizes::new(self.local_size.get())
            .with_titlebar(self.titlebar_height.get());
        for (token, region) in &self.host.remotes {
            sizes.remote.insert(token.clone(), region.size_logical);
        }
        sizes
    }

    pub fn layout_result(&self) -> LayoutResult {
        self.host.layout.compute(&self.layout_sizes())
    }

    pub fn host_layout(&self) -> &LayoutNode {
        &self.host.layout
    }

    pub fn remotes(&self) -> &HashMap<String, RemoteRegion> {
        &self.host.remotes
    }

    pub fn remote_meta(&self, token: &str) -> Option<&WindowMeta> {
        self.host.remotes.get(token).map(|r| &r.meta)
    }

    pub fn slot_panes(&self) -> &HashMap<String, String> {
        &self.host.slot_panes
    }

    pub fn preview(&self) -> Option<&PreviewState> {
        self.preview.as_ref()
    }

    pub fn gesture(&self) -> Option<&HostGesture> {
        self.gesture.as_ref()
    }

    pub fn open_menu_state(&self) -> Option<&OpenMenu> {
        self.open_menu.as_ref()
    }

    pub fn floating_controls_hover(&self) -> bool {
        self.floating_controls_hover
    }

    pub fn floating_controls_epoch(&self) -> u64 {
        self.floating_controls_epoch
    }

    pub fn split_resize_active(&self) -> bool {
        self.split_resize_active
    }

    /// UI 渲染菜单面板/子菜单后上报其宿主本地设备矩形列表；控制器据此在重叠的
    /// 客人窗口上挖出透明洞（XShape bounding），让宿主 GPUI 菜单完整显示且客人
    /// 其余区域保持可见。
    pub fn set_menu_panel_rects(
        &mut self,
        rects: Vec<ScreenRect>,
        cx: &mut Context<Self>,
    ) {
        if self.menu_panel_rects == rects {
            return;
        }
        self.menu_panel_rects = rects;
        if !self.active {
            return;
        }
        let backend = self.backend(cx);
        let mut guests: Vec<String> = self
            .host
            .remotes
            .keys()
            .cloned()
            .chain(self.host.slot_panes.values().cloned())
            .collect();
        guests.sort();
        guests.dedup();
        for guest in guests {
            let mut holes = Vec::new();
            if let Some(guest_rect) = self.host.last_rects.get(&guest).copied() {
                for panel in &self.menu_panel_rects {
                    let x0 = panel.x.max(guest_rect.x);
                    let y0 = panel.y.max(guest_rect.y);
                    let x1 = panel
                        .x
                        .saturating_add(panel.width)
                        .min(guest_rect.x.saturating_add(guest_rect.width));
                    let y1 = panel
                        .y
                        .saturating_add(panel.height)
                        .min(guest_rect.y.saturating_add(guest_rect.height));
                    if x1 > x0 && y1 > y0 {
                        holes.push(ScreenRect::new(
                            x0 - guest_rect.x,
                            y0 - guest_rect.y,
                            x1 - x0,
                            y1 - y0,
                        ));
                    }
                }
            }
            let _ = backend.set_guest_shape_holes(&guest, &holes);
        }
    }

    /// 客人是否接受宿主主题同步（默认 true；设为 false 后忽略 ThemeSync）。
    pub fn set_theme_sync_enabled(&mut self, enabled: bool) {
        self.theme_sync_enabled = enabled;
    }

    pub fn theme_sync_enabled(&self) -> bool {
        self.theme_sync_enabled
    }

    /// 注册客人收到宿主主题同步时的处理回调（如应用主题切换）。
    pub fn set_theme_handler(&mut self, handler: impl Fn(&str, &mut App) + 'static) {
        self.theme_handler = Some(Rc::new(handler));
    }

    /// 宿主主题变化：记录当前主题并同步给所有已拼接/已吸附客人。
    pub fn sync_theme(&mut self, theme: impl Into<String>, cx: &mut Context<Self>) {
        let theme = theme.into();
        self.current_theme = Some(theme.clone());
        let mut guests: Vec<String> = self
            .host
            .remotes
            .keys()
            .cloned()
            .chain(self.host.slot_panes.values().cloned())
            .collect();
        guests.sort();
        guests.dedup();
        for guest in guests {
            self.broadcast(
                Message::ThemeSync {
                    target: guest,
                    theme: theme.clone(),
                },
                cx,
            );
        }
    }

    fn send_current_theme_to(&self, guest: &str, cx: &mut Context<Self>) {
        if let Some(theme) = self.current_theme.clone() {
            self.broadcast(
                Message::ThemeSync {
                    target: guest.to_string(),
                    theme,
                },
                cx,
            );
        }
    }

    pub(crate) fn on_theme_sync(&mut self, theme: &str, cx: &mut Context<Self>) {
        if !self.theme_sync_enabled {
            return;
        }
        if let Some(handler) = self.theme_handler.clone() {
            handler(theme, cx);
        }
    }

    /// 嵌入态右上角浮动控制抽屉的悬停切换（驱动抽屉展开/收起动画）。
    pub fn set_floating_controls_hover(
        &mut self,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        if self.floating_controls_hover != hovered {
            self.floating_controls_hover = hovered;
            self.floating_controls_epoch = self.floating_controls_epoch.wrapping_add(1);
            cx.notify();
        }
    }

    /// 嵌入态关闭自身（应用未提供 on_close 回调时的兜底）。
    pub fn close_self(&mut self, cx: &mut Context<Self>) {
        self.on_close_request(cx);
    }

    fn preview_window_edge(&self) -> Option<DockEdge> {
        match &self.preview {
            Some(p) if p.slot.is_none() => p.edge,
            _ => None,
        }
    }

    pub fn display_layout(&self) -> DisplayLayout {
        let base = self.layout_result();
        let Some(edge) = self.preview_window_edge() else {
            return DisplayLayout {
                panes: base.panes,
                seams: base.seams,
                size: base.size,
                preview_band: None,
            };
        };
        let (dx, dy) = preview_offset(edge, PREVIEW_OUTER_LOGICAL);
        let panes = base
            .panes
            .into_iter()
            .map(|p| PaneRect {
                pane: p.pane,
                rect: p.rect.translate(dx, dy),
            })
            .collect();
        let seams = base
            .seams
            .into_iter()
            .map(|mut s| {
                s.x += dx;
                s.y += dy;
                s
            })
            .collect();
        let size = (
            base.size.0
                + if matches!(edge, DockEdge::Left | DockEdge::Right) {
                    PREVIEW_OUTER_LOGICAL
                } else {
                    0.0
                },
            base.size.1
                + if matches!(edge, DockEdge::Top | DockEdge::Bottom) {
                    PREVIEW_OUTER_LOGICAL
                } else {
                    0.0
                },
        );
        DisplayLayout {
            panes,
            seams,
            size,
            preview_band: Some(preview_band_rect(base.size, edge, PREVIEW_OUTER_LOGICAL)),
        }
    }

    pub fn base_window_bounds(&self) -> ScreenRect {
        let result = self.layout_result();
        let local_rect = result
            .pane(&PaneRef::Local)
            .map(|p| p.rect)
            .unwrap_or_else(|| RectF::new(0.0, 0.0, result.size.0, result.size.1));
        combined_window_bounds(
            self.local_screen_origin.get(),
            &local_rect,
            result.size,
            self.scale,
        )
    }

    pub(crate) fn host_screen_origin(&self, cx: &App) -> (i32, i32) {
        let token = self.token.clone().unwrap_or_default();
        let backend = self.manager.read(cx).backend();
        backend
            .screen_rect(&token)
            .map(|r| (r.x, r.y))
            .unwrap_or((self.meta.bounds.x, self.meta.bounds.y))
    }

    pub fn remote_region_screen_rect(&self, remote: &str) -> Option<ScreenRect> {
        let result = self.layout_result();
        let pane = result.pane(&PaneRef::Remote(remote.to_string()))?;
        let local_rect = result.pane(&PaneRef::Local).map(|p| p.rect)?;
        let s = self.scale;
        let (ox, oy) = self.local_screen_origin.get();
        let wx = (ox as f64 - local_rect.x as f64 * s).round() as i32;
        let wy = (oy as f64 - local_rect.y as f64 * s).round() as i32;
        let r = pane.rect;
        Some(ScreenRect::new(
            wx + (r.x as f64 * s).round() as i32,
            wy + (r.y as f64 * s).round() as i32,
            (r.width as f64 * s).round().max(1.0) as i32,
            (r.height as f64 * s).round().max(1.0) as i32,
        ))
    }

    /// 客人区域（内容区）完整窗口屏幕矩形：把内容区向上扩展客人标题栏高度。
    pub fn remote_window_screen_rect(&self, remote: &str) -> Option<ScreenRect> {
        let content = self.remote_region_screen_rect(remote)?;
        Some(expand_content_to_window(content, self.titlebar_height.get(), self.scale))
    }

    fn slot_guest_screen_rect(&self, guest: &str) -> Option<ScreenRect> {
        let slot_id = self
            .host
            .slot_panes
            .iter()
            .find_map(|(slot, g)| (g == guest).then_some(slot))?;
        let slot = self.meta.slots.iter().find(|s| &s.id == slot_id)?;
        let guest_rect = slot_guest_rect_device(slot, self.scale);
        let base = self.base_window_bounds();
        Some(ScreenRect::new(
            base.x + guest_rect.x,
            base.y + guest_rect.y,
            guest_rect.width,
            guest_rect.height,
        ))
    }

    fn slot_guest_window_screen_rect(&self, guest: &str) -> Option<ScreenRect> {
        let content = self.slot_guest_screen_rect(guest)?;
        Some(expand_content_to_window(content, self.titlebar_height.get(), self.scale))
    }

    /// 已嵌入客人的完整独立窗口屏幕矩形（内容区 + 标题栏），供解吸附/宿主退出恢复。
    fn guest_window_screen_rect(&self, guest: &str) -> Option<ScreenRect> {
        self.remote_window_screen_rect(guest)
            .or_else(|| self.slot_guest_window_screen_rect(guest))
    }

    fn remote_child_rect_device(&self, region: &RectF) -> ScreenRect {
        let tb = self.titlebar_height.get();
        remote_child_rect_local(region, tb, self.scale)
    }

    fn sync_remote_children(&mut self, cx: &mut Context<Self>) {
        self.sync_remote_children_inner(cx, true);
    }

    fn sync_remote_children_inner(&mut self, cx: &mut Context<Self>, broadcast: bool) {
        if !self.active {
            return;
        }
        let backend = self.backend(cx);
        let Some(host) = self.token.clone() else { return };
        let display = self.display_layout();
        let mut updates: Vec<(String, ScreenRect)> = Vec::new();
        for token in self.host.remotes.keys() {
            if let Some(pane) = display.pane(&PaneRef::Remote(token.clone())) {
                let rect = self.remote_child_rect_device(&pane.rect);
                if self.host.last_rects.get(token) != Some(&rect) {
                    updates.push((token.clone(), rect));
                }
            }
        }
        for (slot_id, guest) in &self.host.slot_panes {
            if let Some(slot) = self.meta.slots.iter().find(|s| &s.id == slot_id) {
                let rect = slot_guest_rect_device(slot, self.scale);
                if self.host.last_rects.get(guest) != Some(&rect) {
                    updates.push((guest.clone(), rect));
                }
            }
        }
        for (guest, rect) in updates {
            if let Err(err) = backend.configure(&guest, &host, rect) {
                log::warn!("dock: configure guest {guest} failed: {err}");
                continue;
            }
            self.host.last_rects.insert(guest.clone(), rect);
            if broadcast {
                self.broadcast(
                    Message::PaneConfigure {
                        source: guest,
                        layout_rect: rect,
                    },
                    cx,
                );
            }
        }
        let remotes = &self.host.remotes;
        let slots = &self.host.slot_panes;
        self.host
            .last_rects
            .retain(|g, _| remotes.contains_key(g) || slots.values().any(|s| s == g));
    }

    fn apply_preview_geometry(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        let want = self.preview_window_edge();
        if want != self.preview_window_edge {
            let backend = self.backend(cx);
            if let Some(token) = self.token.clone() {
                let base = self.base_window_bounds();
                let bounds = match want {
                    Some(edge) => {
                        let t = (PREVIEW_OUTER_LOGICAL as f64 * self.scale).round() as i32;
                        expand_bounds_for_edge(base, edge, t)
                    }
                    None => base,
                };
                if let Err(err) = backend.set_window_bounds(&token, bounds) {
                    log::warn!("dock: set preview window bounds failed: {err}");
                }
            }
            self.preview_window_edge = want;
            self.sync_remote_children(cx);
        }
    }

    fn apply_layout_window_inner(&mut self, cx: &mut Context<Self>, broadcast: bool) {
        if !self.active {
            return;
        }
        self.preview_window_edge = None;
        let base = self.base_window_bounds();
        let Some(token) = self.token.clone() else { return };
        if base != self.meta.bounds {
            let backend = self.backend(cx);
            if let Err(err) = backend.set_window_bounds(&token, base) {
                log::warn!("dock: set host window bounds failed: {err}");
            }
            self.meta.bounds = base;
        }
        if broadcast {
            let meta = self.meta.clone();
            let scale = self.meta.scale;
            let embedded = self.meta.embedded_into.clone();
            self.manager.update(cx, |mgr, cx| {
                mgr.update_meta(meta, cx);
                mgr.update_geometry(&token, base, scale, embedded, cx);
            });
        }
        self.sync_remote_children(cx);
    }

    fn apply_layout_window(&mut self, cx: &mut Context<Self>) {
        self.apply_layout_window_inner(cx, true);
    }

    fn remote_min_content_size(&self, token: &str) -> (f32, f32) {
        let Some(region) = self.host.remotes.get(token) else {
            return (160.0, 120.0);
        };
        let ms = if region.meta.scale.is_finite() && region.meta.scale > 0.0 {
            region.meta.scale
        } else {
            1.0
        };
        (
            (region.meta.min_size.width as f64 / ms).max(80.0) as f32,
            (region.meta.min_size.height as f64 / ms).max(60.0) as f32,
        )
    }

    fn begin_split_resize(&mut self, cx: &mut Context<Self>) {
        if self.split_resize_active {
            return;
        }
        self.split_resize_active = true;
        let backend = self.backend(cx);
        let guests: Vec<String> = self.host.remotes.keys().cloned().collect();
        for guest in guests {
            let _ = backend.hide_guest(&guest);
        }
    }

    fn end_split_resize(&mut self, cx: &mut Context<Self>) {
        if !self.split_resize_active {
            return;
        }
        self.split_resize_active = false;
        // 先按最终尺寸 configure 隐藏中的客人，再恢复显示，避免旧帧拖影。
        self.apply_layout_window_inner(cx, true);
        if !self.guests_covered {
            let backend = self.backend(cx);
            let guests: Vec<String> = self.host.remotes.keys().cloned().collect();
            for guest in guests {
                let _ = backend.show_guest(&guest);
            }
        }
    }

    /// 拖动拼接缝：像 dock 布局一样同时调整缝两侧区域尺寸（A 与 B 同增同减，
    /// 合并窗总外框保持不变，缝跟随指针移动）。
    fn resize_split_from_pointer(
        &mut self,
        path: &[u8],
        axis: Axis,
        dx_device: i32,
        dy_device: i32,
        cx: &mut Context<Self>,
    ) {
        let s = if self.scale.is_finite() && self.scale > 0.0 {
            self.scale as f32
        } else {
            1.0
        };
        let delta = match axis {
            Axis::Horizontal => dx_device as f32 / s,
            Axis::Vertical => dy_device as f32 / s,
        };
        if delta.abs() < 0.01 {
            return;
        }
        // 找到路径对应的 Split 的两侧子树。
        let mut node = &self.host.layout;
        for &step in path {
            match node {
                LayoutNode::Split { first, second, .. } => {
                    node = if step == 0 { first } else { second };
                }
                _ => return,
            }
        }
        let LayoutNode::Split { first, second, .. } = node else {
            return;
        };
        let fixed_bounds = self.base_window_bounds();
        let mut sizes = self.layout_sizes();
        let ms = if self.meta.scale.is_finite() && self.meta.scale > 0.0 {
            self.meta.scale
        } else {
            1.0
        };
        let local_min = (
            ((self.meta.min_size.width as f64 / ms) as f32).max(160.0),
            ((self.meta.min_size.height as f64 / ms) as f32).max(120.0),
        );
        let remote_min: HashMap<String, (f32, f32)> = self
            .host
            .remotes
            .iter()
            .map(|(token, _)| (token.clone(), self.remote_min_content_size(token)))
            .collect();
        // 按两侧最小尺寸钳制 delta，保证两侧此消彼长、合并窗总尺寸严格不变
        // （避免拖超范围后窗口外扩/留下空白条）。
        let first_cur = subtree_extent(first, axis, &sizes);
        let second_cur = subtree_extent(second, axis, &sizes);
        let first_min = subtree_min_extent(first, axis, local_min, &remote_min);
        let second_min = subtree_min_extent(second, axis, local_min, &remote_min);
        let max_pos = (second_cur - second_min).max(0.0);
        let max_neg = (first_cur - first_min).max(0.0);
        let delta = delta.clamp(-max_neg, max_pos);
        if delta.abs() < 0.01 {
            return;
        }
        adjust_subtree_extent(first, axis, delta, &mut sizes, SeamEdge::End, local_min, &remote_min);
        adjust_subtree_extent(second, axis, -delta, &mut sizes, SeamEdge::Start, local_min, &remote_min);
        self.local_size.set(sizes.local);
        for (token, size) in &sizes.remote {
            if let Some(region) = self.host.remotes.get_mut(token) {
                region.size_logical = *size;
            }
        }
        // 保持合并窗总外框不变，反推本地屏幕原点（A 在合并窗内位置可能变化）。
        let result = self.layout_result();
        if let Some(local) = result.pane(&PaneRef::Local) {
            let sc = self.scale;
            self.local_screen_origin.set((
                fixed_bounds.x + (local.rect.x as f64 * sc).round() as i32,
                fixed_bounds.y + (local.rect.y as f64 * sc).round() as i32,
            ));
        }
        // 拖动中客人 X 子窗口已隐藏，只重绘宿主 GPUI（占位区域实时分栏）；
        // 不 configure 客人、不调用 EWMH、不广播 IPC，避免重排拖影/卡顿。
        cx.notify();
    }

    /// 外部调整合并窗口整体尺寸时，把区域尺寸按比例缩放并把残差吸收到本地区域，
    /// 使区域树总尺寸跟随窗口（标题栏/菜单/客人子窗口随之铺满，不被截断）。
    fn fit_layout_to_size(&mut self, new_w: f32, new_h: f32) -> bool {
        let new_w = new_w.max(1.0);
        let new_h = new_h.max(1.0);
        let old = self.layout_result();
        if (old.size.0 - new_w).abs() < 0.01 && (old.size.1 - new_h).abs() < 0.01 {
            return false;
        }
        let mut sizes = self.layout_sizes();
        let sx = if old.size.0 > 0.01 { new_w / old.size.0 } else { 1.0 };
        let sy = if old.size.1 > 0.01 { new_h / old.size.1 } else { 1.0 };
        let ms = if self.meta.scale.is_finite() && self.meta.scale > 0.0 {
            self.meta.scale
        } else {
            1.0
        };
        let local_min = (
            ((self.meta.min_size.width as f64 / ms) as f32).max(160.0),
            ((self.meta.min_size.height as f64 / ms) as f32).max(120.0),
        );
        let remote_min: HashMap<String, (f32, f32)> = self
            .host
            .remotes
            .keys()
            .map(|token| (token.clone(), self.remote_min_content_size(token)))
            .collect();
        sizes.local = (
            (sizes.local.0 * sx).max(local_min.0),
            (sizes.local.1 * sy).max(local_min.1),
        );
        for (token, size) in sizes.remote.iter_mut() {
            let min = remote_min.get(token).copied().unwrap_or((160.0, 120.0));
            size.0 = (size.0 * sx).max(min.0);
            size.1 = (size.1 * sy).max(min.1);
        }
        let r1 = self.host.layout.compute(&sizes);
        sizes.local.0 = (sizes.local.0 + (new_w - r1.size.0)).max(local_min.0);
        sizes.local.1 = (sizes.local.1 + (new_h - r1.size.1)).max(local_min.1);
        let r2 = self.host.layout.compute(&sizes);
        let rx = new_w - r2.size.0;
        let ry = new_h - r2.size.1;
        if rx.abs() > 0.01 || ry.abs() > 0.01 {
            let n = sizes.remote.len().max(1) as f32;
            for (token, size) in sizes.remote.iter_mut() {
                let min = remote_min.get(token).copied().unwrap_or((160.0, 120.0));
                if rx.abs() > 0.01 {
                    size.0 = (size.0 + rx / n).max(min.0);
                }
                if ry.abs() > 0.01 {
                    size.1 = (size.1 + ry / n).max(min.1);
                }
            }
        }
        // 铺满校正：横向并排的客人共享整窗高度（本地完整高=新窗高，客人内容高=
        // 新窗高-标题栏）；纵向堆叠的客人共享整窗宽度（两者宽都=新窗宽）。
        let r3 = self.host.layout.compute(&sizes);
        let tb = self.titlebar_height.get().max(0.0);
        if let Some(local) = r3.pane(&PaneRef::Local) {
            let content_top = local.rect.y + tb;
            let local_content_h = (new_h - tb).max(1.0);
            let mut horizontal: Vec<String> = Vec::new();
            let mut vertical: Vec<String> = Vec::new();
            for token in sizes.remote.keys() {
                if let Some(p) = r3.pane(&PaneRef::Remote(token.clone())) {
                    if (p.rect.y - content_top).abs() < 0.5
                        && (p.rect.right() <= local.rect.x + 0.5
                            || p.rect.x >= local.rect.right() - 0.5)
                    {
                        horizontal.push(token.clone());
                    }
                    if (p.rect.x - local.rect.x).abs() < 0.5
                        && (p.rect.y >= local.rect.bottom() - 0.5
                            || p.rect.bottom() <= local.rect.y + 0.5)
                    {
                        vertical.push(token.clone());
                    }
                }
            }
            if !horizontal.is_empty() {
                sizes.local.1 = new_h.max(local_min.1);
                for token in horizontal {
                    let min = remote_min.get(&token).copied().unwrap_or((160.0, 120.0));
                    if let Some(size) = sizes.remote.get_mut(&token) {
                        size.1 = local_content_h.max(min.1);
                    }
                }
            }
            if !vertical.is_empty() {
                sizes.local.0 = new_w.max(local_min.0);
                for token in vertical {
                    let min = remote_min.get(&token).copied().unwrap_or((160.0, 120.0));
                    if let Some(size) = sizes.remote.get_mut(&token) {
                        size.0 = new_w.max(min.0);
                    }
                }
            }
        }
        self.local_size.set(sizes.local);
        for (token, size) in &sizes.remote {
            if let Some(region) = self.host.remotes.get_mut(token) {
                region.size_logical = *size;
            }
        }
        true
    }

    pub(crate) fn sync_geometry(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        if self.preview_window_edge.is_some() {
            return;
        }
        if self.gesture.is_some() && !self.host.remotes.is_empty() {
            return;
        }
        let (backend, token) = {
            let m = self.manager.read(cx);
            (m.backend(), self.token.clone())
        };
        let Some(token) = token else { return };
        let Some(rect) = backend.screen_rect(&token) else {
            return;
        };
        let scale = self.scale;
        let embedded = self.meta.embedded_into.clone();
        if rect != self.meta.bounds || (scale - self.meta.scale).abs() > 1e-4 {
            self.meta.bounds = rect;
            self.meta.scale = scale;
            if self.host.remotes.is_empty() {
                let s = scale.max(1e-3) as f32;
                self.local_size.set((
                    (rect.width as f32 / s).max(1.0),
                    (rect.height as f32 / s).max(1.0),
                ));
                self.local_screen_origin.set((rect.x, rect.y));
            } else {
                let s = scale.max(1e-3) as f32;
                let new_w = (rect.width as f32 / s).max(1.0);
                let new_h = (rect.height as f32 / s).max(1.0);
                let fitted = self.fit_layout_to_size(new_w, new_h);
                let result = self.layout_result();
                if let Some(local) = result.pane(&PaneRef::Local) {
                    self.local_screen_origin.set((
                        rect.x + (local.rect.x as f64 * scale).round() as i32,
                        rect.y + (local.rect.y as f64 * scale).round() as i32,
                    ));
                }
                if fitted {
                    self.sync_remote_children(cx);
                }
            }
            self.manager.update(cx, |mgr, cx| {
                mgr.update_geometry(&token, rect, scale, embedded, cx)
            });
        }
    }

    pub fn begin_window_drag(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.active || self.is_embedded() {
            return;
        }
        if !self.host.remotes.is_empty() {
            return;
        }
        if self.guest.drag.is_some() {
            return;
        }
        self.guest.drag = Some(DragState {
            candidate: None,
            started_at: Instant::now(),
        });
        self.start_pointer_poll(cx);
    }

    fn start_pointer_poll(&mut self, cx: &mut Context<Self>) {
        if let Some(old) = self.poll_stop.take() {
            old.store(true, Ordering::Relaxed);
        }
        self.poll_gen = self.poll_gen.wrapping_add(1);
        let generation = self.poll_gen;
        let stop = Arc::new(AtomicBool::new(false));
        self.poll_stop = Some(Arc::clone(&stop));
        let backend = self.manager.read(cx).backend();
        let (tx, mut rx) = mpsc::unbounded::<crate::backend::PointerSample>();
        std::thread::Builder::new()
            .name("dtk-dock-pointer".into())
            .spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(60);
                while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
                    if let Some(sample) = backend.query_pointer() {
                        if tx.unbounded_send(sample).is_err() {
                            break;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(16));
                }
            })
            .ok();
        cx.spawn(async move |this, cx| {
            while let Some(sample) = rx.next().await {
                if this
                    .update(cx, |controller, cx| {
                        controller.on_pointer_sample(generation, sample, cx)
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn stop_pointer_poll(&mut self) {
        if let Some(stop) = self.poll_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.poll_gen = self.poll_gen.wrapping_add(1);
    }

    fn on_pointer_sample(
        &mut self,
        generation: u64,
        sample: crate::backend::PointerSample,
        cx: &mut Context<Self>,
    ) {
        if generation != self.poll_gen {
            return;
        }
        if self.guest.drag.is_some() {
            self.on_drag_sample(sample, cx);
        } else if self.gesture.is_some() {
            self.on_gesture_sample(sample, cx);
        } else {
            self.stop_pointer_poll();
        }
    }

    fn on_drag_sample(&mut self, sample: crate::backend::PointerSample, cx: &mut Context<Self>) {
        self.sync_geometry(cx);
        let Some(token) = self.token.clone() else {
            self.stop_pointer_poll();
            return;
        };
        let (config, all) = {
            let m = self.manager.read(cx);
            (m.config(), m.all_metas())
        };
        let candidate = target::find_candidate_at(
            &self.meta,
            &all,
            &config,
            Some((sample.x, sample.y)),
        );
        let old = self.guest.drag.as_ref().and_then(|d| d.candidate.clone());
        if old != candidate {
            if let Some(old) = &old {
                self.broadcast(
                    Message::PreviewClear {
                        source: token.clone(),
                        target: old.target().to_string(),
                    },
                    cx,
                );
            }
            if let Some(new) = &candidate {
                let s = self.scale.max(1e-3) as f32;
                let source_size = SizeI::new(
                    (self.meta.bounds.width as f32 / s).round().max(1.0) as i32,
                    (self.meta.bounds.height as f32 / s).round().max(1.0) as i32,
                );
                self.broadcast(
                    Message::Preview {
                        source: token.clone(),
                        target: new.target().to_string(),
                        edge: new.edge(),
                        source_size,
                        slot: new.slot().map(str::to_string),
                    },
                    cx,
                );
            }
            if let Some(drag) = self.guest.drag.as_mut() {
                drag.candidate = candidate.clone();
            }
        }

        if !sample.button_down {
            let candidate = self.guest.drag.take().and_then(|d| d.candidate);
            self.stop_pointer_poll();
            if let Some(candidate) = candidate {
                self.broadcast(
                    Message::DockRequest {
                        source: token,
                        target: candidate.target().to_string(),
                        edge: candidate.edge(),
                        slot: candidate.slot().map(str::to_string),
                        meta: self.meta.clone(),
                    },
                    cx,
                );
                self.guest.pending_dock = Some(candidate);
            }
            cx.notify();
        }
    }

    // ---------------------------------------------------------- peer callbacks

    pub(crate) fn on_remote_meta(&mut self, meta: WindowMeta, cx: &mut Context<Self>) {
        if let Some(region) = self.host.remotes.get_mut(&meta.window) {
            region.meta = meta;
            cx.notify();
        }
    }

    pub(crate) fn on_remote_window_closed(&mut self, window: &str, cx: &mut Context<Self>) {
        if self.meta.embedded_into.as_deref() == Some(window) {
            self.recover_from_host_gone(window, cx);
        }
        if self.remove_remote(window, cx) {
            cx.notify();
        }
        if self.preview.as_ref().is_some_and(|p| p.source == window) {
            self.preview = None;
            self.apply_preview_geometry(cx);
            self.hide_preview_highlight(cx);
            cx.notify();
        }
    }

    pub(crate) fn on_peer_gone(
        &mut self,
        _peer_id: &str,
        windows: &[String],
        cx: &mut Context<Self>,
    ) {
        if let Some(host) = self.meta.embedded_into.clone() {
            if windows.iter().any(|w| w == &host) {
                self.recover_from_host_gone(&host, cx);
            }
        }
        let mut changed = false;
        for w in windows {
            if self.remove_remote(w, cx) {
                changed = true;
            }
            if self.preview.as_ref().is_some_and(|p| &p.source == w) {
                self.preview = None;
                self.apply_preview_geometry(cx);
                self.hide_preview_highlight(cx);
                changed = true;
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// 客人恢复独立窗口时的目标屏幕矩形：若宿主/保存集已把窗口恢复到完整尺寸
    /// （含标题栏）则直接使用，否则把当前内容矩形向上补回标题栏高度。
    fn guest_restore_window_rect(
        &self,
        backend: &Arc<dyn crate::backend::DockBackend>,
        token: &String,
    ) -> ScreenRect {
        let current = backend.screen_rect(token).unwrap_or(self.meta.bounds);
        let s = if self.scale.is_finite() && self.scale > 0.0 {
            self.scale
        } else {
            1.0
        };
        let tb = self.titlebar_height.get();
        let (lw, lh) = self.local_size.get();
        let full_w = (lw as f64 * s).round() as i32;
        let full_h = ((lh + tb) as f64 * s).round() as i32;
        if current.height >= full_h.saturating_sub(2) && current.width >= full_w.saturating_sub(2) {
            current
        } else {
            expand_content_to_window(current, tb, s)
        }
    }

    fn recover_from_host_gone(&mut self, host: &str, cx: &mut Context<Self>) {
        if self.meta.embedded_into.as_deref() != Some(host) {
            return;
        }
        self.meta.embedded_into = None;
        self.guest.slot = None;
        self.floating_controls_hover = false;
        self.open_menu = None;
        if let Some(stop) = self.guest.edit_hold_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.guest.edit_hold_gen = self.guest.edit_hold_gen.wrapping_add(1);
        self.guest.drag = None;
        self.open_menu = None;
        let Some(token) = self.token.clone() else { return };
        let backend = self.backend(cx);
        let rect = self.guest_restore_window_rect(&backend, &token);
        if let Err(err) = backend.detach(&token, rect) {
            log::warn!("dock: recover detach failed: {err}");
        }
        let bounds = backend.screen_rect(&token).unwrap_or(rect);
        self.meta.bounds = bounds;
        let meta = self.meta.clone();
        let scale = self.meta.scale;
        self.manager.update(cx, |mgr, cx| {
            mgr.update_meta(meta, cx);
            mgr.update_geometry(&token, bounds, scale, None, cx);
        });
        cx.notify();
    }

    fn remove_remote(&mut self, guest: &str, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        let was_slot = self.host.slot_panes.values().any(|g| g == guest);
        if was_slot {
            self.host.slot_panes.retain(|_, g| g != guest);
            changed = true;
        }
        let was_region = self.host.remotes.remove(guest).is_some();
        if was_region {
            changed = true;
            if let Ok(Some(new_layout)) = self
                .host
                .layout
                .remove_pane(&PaneRef::Remote(guest.to_string()))
            {
                self.host.layout = new_layout;
            }
        }
        if self.host.last_rects.remove(guest).is_some() {
            changed = true;
        }
        if self
            .gesture
            .as_ref()
            .is_some_and(|g| g.kind.remote().as_deref() == Some(guest))
        {
            self.gesture = None;
            self.stop_pointer_poll();
        }
        let _ = self.manager.update(cx, |mgr, _| mgr.mark_remote_detached(guest));
        if was_region {
            if self.split_resize_active {
                self.end_split_resize(cx);
            } else {
                self.apply_layout_window(cx);
            }
        }
        changed
    }

    /// guest 根节点收到鼠标按下时调用：若已吸附到宿主槽位，监听 3 秒长按
    /// （期间未松开/未移动超过死区）→ 请求宿主进入槽位编辑态。
    pub fn note_guest_pointer_down(&mut self, cx: &mut Context<Self>) {
        if !self.active || !self.is_embedded() || self.guest.slot.is_none() {
            return;
        }
        let Some(host) = self.meta.embedded_into.clone() else {
            return;
        };
        let config = self.config(cx);
        let hold_ms = config.edit_hold_ms.max(1);
        let deadzone = config.resize_deadzone_px.max(0.0);
        let scale = if self.scale.is_finite() && self.scale > 0.0 {
            self.scale
        } else {
            1.0
        };
        if let Some(old) = self.guest.edit_hold_stop.take() {
            old.store(true, Ordering::Relaxed);
        }
        self.guest.edit_hold_gen = self.guest.edit_hold_gen.wrapping_add(1);
        let generation = self.guest.edit_hold_gen;
        let stop = Arc::new(AtomicBool::new(false));
        self.guest.edit_hold_stop = Some(Arc::clone(&stop));
        let backend = self.backend(cx);
        let (tx, mut rx) = mpsc::unbounded::<bool>();
        std::thread::Builder::new()
            .name("dtk-dock-edit-hold".into())
            .spawn(move || {
                let started = Instant::now();
                let mut start_pos: Option<(i32, i32)> = None;
                loop {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let Some(sample) = backend.query_pointer() else {
                        let _ = tx.unbounded_send(false);
                        break;
                    };
                    if !sample.button_down {
                        let _ = tx.unbounded_send(false);
                        break;
                    }
                    match start_pos {
                        None => start_pos = Some((sample.x, sample.y)),
                        Some((sx, sy)) => {
                            let dx = (sample.x - sx) as f64;
                            let dy = (sample.y - sy) as f64;
                            if (dx * dx + dy * dy).sqrt() > deadzone * scale {
                                let _ = tx.unbounded_send(false);
                                break;
                            }
                        }
                    }
                    if started.elapsed().as_millis() as u64 >= hold_ms {
                        let _ = tx.unbounded_send(true);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(30));
                }
            })
            .ok();
        cx.spawn(async move |this, cx| {
            while let Some(trigger) = rx.next().await {
                let _ = this.update(cx, |c, cx| {
                    if c.guest.edit_hold_gen != generation {
                        return;
                    }
                    c.guest.edit_hold_stop = None;
                    if trigger {
                        c.broadcast(
                            Message::SlotEditRequest {
                                target: host.clone(),
                            },
                            cx,
                        );
                    }
                });
            }
        })
        .detach();
    }

    /// 宿主收到 guest 的槽位编辑请求：长按 3 秒进入编辑态并让宿主接管输入焦点。
    pub(crate) fn on_slot_edit_request(&mut self, cx: &mut Context<Self>) {
        if !self.active || !self.slot_edit_enabled || self.slot_edit_mode {
            return;
        }
        self.set_slot_edit_mode(true, cx);
        if let Some(token) = self.token.clone() {
            let backend = self.backend(cx);
            backend.activate(&token);
            let _ = backend.set_focus(&token);
        }
        cx.notify();
    }

    fn refresh_preview_highlight(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        let backend = self.backend(cx);
        let Some(slot_id) = self.preview.as_ref().and_then(|p| p.slot.clone()) else {
            backend.hide_highlight_frame();
            return;
        };
        let Some(slot) = self.meta.slots.iter().find(|s| s.id == slot_id).cloned() else {
            backend.hide_highlight_frame();
            return;
        };
        let Some(token) = self.token.clone() else {
            backend.hide_highlight_frame();
            return;
        };
        let base = backend.screen_rect(&token).unwrap_or(self.meta.bounds);
        let rect = target::slot_screen_rect(&base, &slot);
        let c = cx.dtk_palette().highlight();
        let rgb = (
            (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        );
        backend.show_highlight_frame(rect, rgb);
    }

    fn hide_preview_highlight(&mut self, cx: &mut Context<Self>) {
        if self.active {
            self.backend(cx).hide_highlight_frame();
        }
    }

    // ------------------------------------------------------------ preview (host)

    pub(crate) fn on_preview(
        &mut self,
        source: &str,
        edge: Option<DockEdge>,
        source_size: SizeI,
        slot: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if !self.active {
            return;
        }
        let ok = match (edge, slot) {
            (Some(e), None) => target::accepts_edge(&self.meta, e),
            (None, Some(slot_id)) => self
                .meta
                .slots
                .iter()
                .any(|s| s.id == slot_id && !self.host.slot_panes.contains_key(&s.id)),
            _ => false,
        };
        if !ok {
            return;
        }
        self.preview = Some(PreviewState {
            source: source.to_string(),
            edge,
            slot: slot.map(str::to_string),
            source_size,
        });
        self.apply_preview_geometry(cx);
        self.refresh_preview_highlight(cx);
        cx.notify();
    }

    pub(crate) fn on_preview_clear(&mut self, source: &str, cx: &mut Context<Self>) {
        if self.preview.as_ref().is_some_and(|p| p.source == source) {
            self.preview = None;
            self.apply_preview_geometry(cx);
            self.hide_preview_highlight(cx);
            cx.notify();
        }
    }

    // --------------------------------------------------------- dock (host/guest)

    pub(crate) fn on_dock_request(
        &mut self,
        source: &str,
        edge: Option<DockEdge>,
        slot: Option<&str>,
        source_meta: &WindowMeta,
        cx: &mut Context<Self>,
    ) {
        let target = self.token.clone().unwrap_or_default();
        let reject = |reason: &str, this: &mut Self, cx: &mut Context<Self>| {
            dock_trace!("host {} reject {reason}", this.meta.window);
            this.preview = None;
            this.apply_preview_geometry(cx);
            this.hide_preview_highlight(cx);
            this.broadcast(
                Message::DockReject {
                    source: source.to_string(),
                    target: target.clone(),
                    reason: reason.to_string(),
                },
                cx,
            );
            cx.notify();
        };
        if !self.active {
            reject("host inactive", self, cx);
            return;
        }
        if self.host.remotes.contains_key(source)
            || self.host.slot_panes.values().any(|g| g == source)
            || self
                .meta
                .embedded_into
                .as_deref()
                .is_some_and(|h| h == source)
        {
            reject("already docked", self, cx);
            return;
        }

        let sizes = self.layout_sizes();
        let titlebar_h = self.titlebar_height.get();
        let plan = match plan_dock(
            &self.host.layout,
            &self.meta,
            source_meta,
            edge,
            slot,
            &sizes,
            titlebar_h,
            self.scale,
            &self.host.slot_panes,
        ) {
            Ok(plan) => plan,
            Err(reason) => {
                reject(&reason, self, cx);
                return;
            }
        };

        let source_token = source.to_string();
        let backend = self.backend(cx);
        if let Err(err) = backend.prepare_embed(&source_token) {
            reject(&format!("prepare embed: {err}"), self, cx);
            return;
        }
        if let Err(err) = backend.embed(&source_token, &target, plan.child_rect_local_device) {
            log::warn!("dock: embed {source} failed: {err}");
            let _ = backend.detach(&source_token, source_meta.bounds);
            reject(&format!("embed: {err}"), self, cx);
            return;
        }

        if let Some(slot_id) = &plan.slot_id {
            self.host
                .slot_panes
                .insert(slot_id.clone(), source.to_string());
            self.host
                .last_rects
                .insert(source.to_string(), plan.child_rect_local_device);
            self.preview = None;
            self.preview_window_edge = None;
            self.hide_preview_highlight(cx);
            if self.guests_covered {
                let _ = backend.hide_guest(&source_token);
            }
            self.manager
                .update(cx, |mgr, _| mgr.mark_remote_embedded(source, &target));
            self.send_current_theme_to(source, cx);
            let _ = backend.set_focus(&source_token);
            self.broadcast(
                Message::DockAccept {
                    source: source.to_string(),
                    target: target.clone(),
                    edge,
                    slot: plan.slot_id.clone(),
                    layout_rect: plan.child_rect_local_device,
                },
                cx,
            );
            self.broadcast(
                Message::DockCommitted {
                    source: source.to_string(),
                    target,
                    layout_rect: plan.child_rect_local_device,
                },
                cx,
            );
            self.broadcast(
                Message::PaneConfigure {
                    source: source.to_string(),
                    layout_rect: plan.child_rect_local_device,
                },
                cx,
            );
            cx.notify();
            return;
        }

        let edge = edge.unwrap_or(DockEdge::Right);
        self.host.layout = plan.layout;
        self.host.remotes.insert(
            source.to_string(),
            RemoteRegion {
                meta: source_meta.clone(),
                size_logical: plan.region_size_logical,
            },
        );
        self.host
            .last_rects
            .insert(source.to_string(), plan.child_rect_local_device);
        self.preview = None;
        self.preview_window_edge = None;
        self.hide_preview_highlight(cx);
        if self.guests_covered {
            let _ = backend.hide_guest(&source_token);
        }
        self.apply_layout_window(cx);
        self.manager
            .update(cx, |mgr, _| mgr.mark_remote_embedded(source, &target));
        self.send_current_theme_to(source, cx);
        let _ = backend.set_focus(&source_token);
        self.broadcast(
            Message::DockAccept {
                source: source.to_string(),
                target: target.clone(),
                edge: Some(edge),
                slot: None,
                layout_rect: plan.child_rect_local_device,
            },
            cx,
        );
        self.broadcast(
            Message::DockCommitted {
                source: source.to_string(),
                target,
                layout_rect: plan.child_rect_local_device,
            },
            cx,
        );
        self.broadcast(
            Message::PaneConfigure {
                source: source.to_string(),
                layout_rect: plan.child_rect_local_device,
            },
            cx,
        );
        cx.notify();
    }

    pub(crate) fn on_dock_accept(
        &mut self,
        target: &str,
        _edge: Option<DockEdge>,
        slot: Option<&str>,
        _layout_rect: ScreenRect,
        cx: &mut Context<Self>,
    ) {
        if !self.active {
            return;
        }
        dock_trace!("guest {} on_dock_accept target={target}", self.meta.window);
        self.meta.embedded_into = Some(target.to_string());
        self.guest.slot = slot.map(str::to_string);
        self.floating_controls_hover = false;
        self.open_menu = None;
        self.guest.drag = None;
        self.guest.pending_dock = None;
        self.open_menu = None;
        self.sync_guest_cover(cx);
        self.stop_pointer_poll();
        let meta = self.meta.clone();
        let Some(token) = self.token.clone() else { return };
        let bounds = self.meta.bounds;
        let scale = self.meta.scale;
        let embedded = Some(target.to_string());
        self.manager.update(cx, |mgr, cx| {
            mgr.update_meta(meta, cx);
            mgr.update_geometry(&token, bounds, scale, embedded, cx);
        });
        cx.notify();
    }

    pub(crate) fn on_dock_reject(&mut self, target: &str, reason: &str, cx: &mut Context<Self>) {
        dock_trace!(
            "guest {} on_dock_reject target={target} reason={reason}",
            self.meta.window
        );
        log::info!("dock: request to {target} rejected: {reason}");
        if let Some(pending) = self.guest.pending_dock.take() {
            if let Some(token) = self.token.clone() {
                self.broadcast(
                    Message::PreviewClear {
                        source: token,
                        target: pending.target().to_string(),
                    },
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub(crate) fn on_dock_committed(&mut self, _layout_rect: ScreenRect, _cx: &mut Context<Self>) {}

    pub(crate) fn on_pane_configure(&mut self, _layout_rect: ScreenRect, cx: &mut Context<Self>) {
        self.sync_geometry(cx);
    }

    pub(crate) fn on_detach_request(&mut self, screen_rect: ScreenRect, cx: &mut Context<Self>) {
        dock_trace!("guest {} on_detach_request {screen_rect:?}", self.meta.window);
        self.perform_detach(screen_rect, cx);
    }

    fn perform_detach(&mut self, screen_rect: ScreenRect, cx: &mut Context<Self>) {
        let Some(host) = self.meta.embedded_into.take() else {
            return;
        };
        self.guest.slot = None;
        self.floating_controls_hover = false;
        self.open_menu = None;
        if let Some(stop) = self.guest.edit_hold_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.guest.edit_hold_gen = self.guest.edit_hold_gen.wrapping_add(1);
        let Some(token) = self.token.clone() else { return };
        let backend = self.backend(cx);
        if let Err(err) = backend.detach(&token, screen_rect) {
            log::warn!("dock: detach guest {token} failed: {err}");
        }
        backend.activate(&token);
        let bounds = backend.screen_rect(&token).unwrap_or(screen_rect);
        self.meta.bounds = bounds;
        let meta = self.meta.clone();
        let scale = self.meta.scale;
        let embedded = None;
        self.manager.update(cx, |mgr, cx| {
            mgr.update_meta(meta, cx);
            mgr.update_geometry(&token, bounds, scale, embedded, cx);
        });
        self.broadcast(
            Message::Detached {
                source: token,
                host,
                screen_rect: bounds,
            },
            cx,
        );
        cx.notify();
    }

    pub(crate) fn on_detached(&mut self, guest: &str, cx: &mut Context<Self>) {
        if self.remove_remote(guest, cx) {
            cx.notify();
        }
    }

    pub(crate) fn on_detached_self(&mut self, source: &str, _cx: &mut Context<Self>) {
        if self.token.as_deref() == Some(source) {
            self.guest.drag = None;
            self.stop_pointer_poll();
        }
    }

    pub(crate) fn on_host_closing(&mut self, host: &str, cx: &mut Context<Self>) {
        // 宿主关闭时随后会发送带精确目标矩形的 DetachRequest；若宿主异常断开，
        // 则由 on_peer_gone/recover_from_host_gone 兜底恢复。这里不抢先按旧
        // 几何解吸附，避免跨 X 连接时序导致标题栏高度被重复叠加。
        if self.meta.embedded_into.as_deref() == Some(host) {
            self.stop_pointer_poll();
            cx.notify();
        }
    }

    /// 宿主窗口即将销毁前同步摘出所有已嵌入客人（回 root 顶层并恢复完整窗口
    /// 尺寸），并广播 HostClosing/DetachRequest，保证客人进程回到自己的窗口。
    pub fn prepare_host_close(&mut self, cx: &mut Context<Self>) {
        if self.host_close_prepared {
            return;
        }
        self.host_close_prepared = true;
        let token = self.token.clone();
        let guests: Vec<(String, ScreenRect)> = self
            .host
            .remotes
            .keys()
            .cloned()
            .chain(self.host.slot_panes.values().cloned())
            .filter_map(|guest| {
                self.guest_window_screen_rect(&guest)
                    .map(|rect| (guest, rect))
            })
            .collect();
        if guests.is_empty() {
            return;
        }
        let backend = self.backend(cx);
        for (guest, screen_rect) in &guests {
            if let Err(err) = backend.detach(guest, *screen_rect) {
                log::warn!("dock: prepare close detach {guest} failed: {err}");
            }
        }
        if let Some(token) = &token {
            self.broadcast(Message::HostClosing { host: token.clone() }, cx);
            for (guest, screen_rect) in guests {
                self.broadcast(
                    Message::DetachRequest {
                        source: guest,
                        screen_rect,
                    },
                    cx,
                );
            }
        }
    }

    pub(crate) fn on_close_request(&mut self, cx: &mut Context<Self>) {
        self.prepare_host_close(cx);
        let Some(handle) = self.window_handle else {
            return;
        };
        let _ = handle.update(cx, |_, window, _| {
            window.remove_window();
        });
    }

    pub fn request_pane_close(&mut self, guest: &str, cx: &mut Context<Self>) {
        self.broadcast(
            Message::CloseRequest {
                target: guest.to_string(),
            },
            cx,
        );
    }

    pub fn detach_pane(&mut self, guest: &str, cx: &mut Context<Self>) {
        let Some(screen_rect) = self.guest_window_screen_rect(guest) else {
            return;
        };
        self.broadcast(
            Message::DetachRequest {
                source: guest.to_string(),
                screen_rect,
            },
            cx,
        );
    }

    // ------------------------------------------------------------- gestures

    pub fn begin_seam_gesture(&mut self, seam: &Seam, cx: &mut Context<Self>) {
        if !self.active || self.gesture.is_some() {
            return;
        }
        if self.open_menu.take().is_some() {
            self.sync_guest_cover(cx);
            cx.notify();
        }
        let remote = self.host.layout.direct_remote_at_path(&seam.path);
        self.gesture = Some(HostGesture {
            kind: GestureKind::Seam {
                path: seam.path.clone(),
                axis: seam.axis,
                remote,
            },
            phase: GesturePhase::Pending,
            started_at: Instant::now(),
            start_pointer: None,
            last_pointer: (0, 0),
            grab_offset: (0.0, 0.0),
            pane_size: SizeI::default(),
            initial_remote_size: (0.0, 0.0),
        });
        self.start_pointer_poll(cx);
    }

    pub fn begin_slot_gesture(&mut self, slot_id: &str, cx: &mut Context<Self>) {
        if !self.active || self.gesture.is_some() {
            return;
        }
        let remote = self.host.slot_panes.get(slot_id).cloned();
        self.gesture = Some(HostGesture {
            kind: GestureKind::Slot {
                slot_id: slot_id.to_string(),
                remote,
            },
            phase: GesturePhase::Pending,
            started_at: Instant::now(),
            start_pointer: None,
            last_pointer: (0, 0),
            grab_offset: (0.0, 0.0),
            pane_size: SizeI::default(),
            initial_remote_size: (0.0, 0.0),
        });
        self.start_pointer_poll(cx);
    }

    fn on_gesture_sample(
        &mut self,
        sample: crate::backend::PointerSample,
        cx: &mut Context<Self>,
    ) {
        let Some(mut g) = self.gesture.clone() else {
            self.stop_pointer_poll();
            return;
        };
        let config = self.config(cx);

        if g.start_pointer.is_none() {
            if !sample.button_down {
                self.gesture = None;
                self.stop_pointer_poll();
                cx.notify();
                return;
            }
            g.start_pointer = Some((sample.x, sample.y));
        }
        let prev_pointer = g.last_pointer;
        g.last_pointer = (sample.x, sample.y);
        let (sx, sy) = g.start_pointer.unwrap_or((sample.x, sample.y));
        let dx = (sample.x - sx) as f64;
        let dy = (sample.y - sy) as f64;
        let moved = (dx * dx + dy * dy).sqrt();
        let elapsed_ms = g.started_at.elapsed().as_millis() as u64;

        if !sample.button_down {
            if g.phase == GesturePhase::Resizing {
                // 提交拼接缝拖动后的最终区域尺寸，configure 并恢复客人窗口。
                self.gesture = None;
                self.end_split_resize(cx);
                self.stop_pointer_poll();
                cx.notify();
                return;
            }
            if g.phase == GesturePhase::Detaching {
                if let Some(remote) = g.kind.remote() {
                    let x = (sample.x as f64 - g.grab_offset.0).round() as i32;
                    let y = (sample.y as f64 - g.grab_offset.1).round() as i32;
                    let w = g.pane_size.width.max(1);
                    let h = g.pane_size.height.max(1);
                    let screen_rect = ScreenRect::new(x, y, w, h);
                    self.broadcast(
                        Message::DetachRequest {
                            source: remote,
                            screen_rect,
                        },
                        cx,
                    );
                }
            }
            self.gesture = None;
            self.stop_pointer_poll();
            cx.notify();
            return;
        }

        // 桌面槽位宿主：锁定态长按槽位/组件 3 秒进入编辑态，不触发解吸附。
        if matches!(g.kind, GestureKind::Slot { .. })
            && self.slot_edit_enabled
            && !self.slot_edit_mode
        {
            if moved > config.resize_deadzone_px {
                self.gesture = None;
                self.stop_pointer_poll();
                cx.notify();
                return;
            }
            if elapsed_ms >= config.edit_hold_ms {
                self.gesture = None;
                self.stop_pointer_poll();
                self.set_slot_edit_mode(true, cx);
                if let Some(token) = self.token.clone() {
                    let backend = self.backend(cx);
                    backend.activate(&token);
                    let _ = backend.set_focus(&token);
                }
                cx.notify();
                return;
            }
            self.gesture = Some(g);
            return;
        }

        match g.phase {
            GesturePhase::Pending => {
                if moved > config.resize_deadzone_px {
                    // 直接拖动拼接缝：像 dock 布局一样同时调整缝两侧区域大小。
                    if let GestureKind::Seam { axis, path, .. } = &g.kind {
                        g.phase = GesturePhase::Resizing;
                        self.begin_split_resize(cx);
                        let path = path.clone();
                        let axis = *axis;
                        self.resize_split_from_pointer(
                            &path,
                            axis,
                            sample.x - sx,
                            sample.y - sy,
                            cx,
                        );
                        self.gesture = Some(g);
                        cx.notify();
                        return;
                    }
                    self.gesture = None;
                    self.stop_pointer_poll();
                    cx.notify();
                    return;
                }
                if elapsed_ms >= config.detach_hold_ms {
                    g.phase = GesturePhase::Armed;
                    cx.notify();
                }
            }
            GesturePhase::Armed => {
                if moved > config.detach_move_px {
                    let remote = g.kind.remote();
                    let pane_rect = remote.as_deref().and_then(|r| self.guest_window_screen_rect(r));
                    let size = pane_rect.map(|r| r.size()).unwrap_or_default();
                    let (px, py) = pane_rect
                        .map(|r| (r.x, r.y))
                        .unwrap_or((sample.x, sample.y));
                    let ox = (sx - px).clamp(0, size.width.max(1));
                    let oy = (sy - py).clamp(0, size.height.max(1));
                    g.grab_offset = (ox as f64, oy as f64);
                    g.pane_size = size;
                    g.phase = GesturePhase::Detaching;
                    cx.notify();
                }
            }
            GesturePhase::Detaching => {
                cx.notify();
            }
            GesturePhase::Resizing => {
                if let GestureKind::Seam { axis, path, .. } = &g.kind {
                    let path = path.clone();
                    let axis = *axis;
                    self.resize_split_from_pointer(
                        &path,
                        axis,
                        sample.x - prev_pointer.0,
                        sample.y - prev_pointer.1,
                        cx,
                    );
                }
            }
        }
        if self.gesture.is_some() {
            self.gesture = Some(g);
        }
    }

    // ----------------------------------------------------- cover UI vs guests

    fn sync_guest_cover(&mut self, cx: &mut Context<Self>) {
        // 菜单由各窗口在自己的 GPUI 内绘制，不再隐藏客人（避免客人区域变白）；
        // 仅模态覆盖层/桌面编辑态需要临时隐藏客人 X 子窗口。
        let want = self.overlay_present || self.slot_edit_mode;
        if want == self.guests_covered {
            return;
        }
        let backend = self.backend(cx);
        let guests: Vec<String> = self
            .host
            .remotes
            .keys()
            .cloned()
            .chain(self.host.slot_panes.values().cloned())
            .collect();
        for guest in guests {
            let result = if want {
                backend.hide_guest(&guest)
            } else {
                backend.show_guest(&guest)
            };
            if let Err(err) = result {
                log::warn!("dock: toggle guest cover failed for {guest}: {err}");
            }
        }
        self.guests_covered = want;
    }

    pub fn set_overlay_present(&mut self, present: bool, cx: &mut Context<Self>) {
        if self.overlay_present != present {
            self.overlay_present = present;
            self.sync_guest_cover(cx);
        }
    }

    pub fn guests_covered(&self) -> bool {
        self.guests_covered
    }

    // ------------------------------------------------------------------ menu

    pub fn open_menu(&mut self, target: MenuTarget, cx: &mut Context<Self>) {
        self.open_menu = Some(OpenMenu {
            target,
            submenu: None,
        });
        self.sync_guest_cover(cx);
        cx.notify();
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.open_menu.take().is_some() {
            self.sync_guest_cover(cx);
            cx.notify();
        }
    }

    pub fn set_open_submenu(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if let Some(menu) = self.open_menu.as_mut() {
            if menu.submenu != index {
                menu.submenu = index;
                cx.notify();
            }
        }
    }

    pub fn activate_menu_action(
        &mut self,
        target: &MenuTarget,
        action: usize,
        cx: &mut Context<Self>,
    ) {
        self.open_menu = None;
        self.sync_guest_cover(cx);
        match route_menu_action(target, action) {
            MenuActionRoute::Local => {
                if let Some(h) = self.menu_handler.clone() {
                    h(action, cx);
                }
            }
            MenuActionRoute::Remote { window, action } => {
                self.broadcast(Message::MenuAction { target: window, action }, cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn on_menu_action(&mut self, action: usize, cx: &mut Context<Self>) {
        if let Some(h) = self.menu_handler.clone() {
            h(action, cx);
        }
        cx.notify();
    }
}

impl GestureKind {
    pub fn remote(&self) -> Option<String> {
        match self {
            GestureKind::Seam { remote, .. } | GestureKind::Slot { remote, .. } => remote.clone(),
        }
    }

    pub fn slot_id(&self) -> Option<&str> {
        match self {
            GestureKind::Slot { slot_id, .. } => Some(slot_id),
            GestureKind::Seam { .. } => None,
        }
    }
}

impl Drop for DockController {
    fn drop(&mut self) {
        if let Some(stop) = self.poll_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

// ---------------------------------------------------------------------------
// 外扩几何纯函数
// ---------------------------------------------------------------------------

/// 逻辑矩形 → 宿主窗口本地设备像素矩形。
pub fn logical_rect_to_device(rect: RectF, scale: f64) -> ScreenRect {
    let s = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    ScreenRect::new(
        (rect.x as f64 * s).round() as i32,
        (rect.y as f64 * s).round() as i32,
        (rect.width as f64 * s).round().max(1.0) as i32,
        (rect.height as f64 * s).round().max(1.0) as i32,
    )
}

/// 把矩形约束到边界内并保证不小于最小尺寸；放不下/小于最小尺寸返回 None。
pub fn clamp_slot_rect(rect: RectF, bounds: RectF, min: (f32, f32)) -> Option<RectF> {
    let min_w = min.0.max(1.0);
    let min_h = min.1.max(1.0);
    let x0 = rect.x.min(rect.right()).max(bounds.x);
    let y0 = rect.y.min(rect.bottom()).max(bounds.y);
    let x1 = rect.x.max(rect.right()).min(bounds.right());
    let y1 = rect.y.max(rect.bottom()).min(bounds.bottom());
    let w = (x1 - x0).max(0.0);
    let h = (y1 - y0).max(0.0);
    if w < min_w || h < min_h {
        return None;
    }
    Some(RectF::new(x0, y0, w.min(bounds.width), h.min(bounds.height)))
}

/// 编辑态拖动绘制矩形：归一化两点并约束到边界。
pub fn rect_from_drag(start: (f32, f32), current: (f32, f32), bounds: RectF) -> RectF {
    let x0 = start.0.min(current.0).clamp(bounds.x, bounds.right());
    let x1 = start.0.max(current.0).clamp(bounds.x, bounds.right());
    let y0 = start.1.min(current.1).clamp(bounds.y, bounds.bottom());
    let y1 = start.1.max(current.1).clamp(bounds.y, bounds.bottom());
    RectF::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

/// 编辑态移动矩形：保持尺寸，整体约束在边界内。
pub fn clamp_move_rect(orig: RectF, dx: f32, dy: f32, bounds: RectF) -> RectF {
    let max_x = (bounds.right() - orig.width).max(bounds.x);
    let max_y = (bounds.bottom() - orig.height).max(bounds.y);
    let x = (orig.x + dx).clamp(bounds.x, max_x);
    let y = (orig.y + dy).clamp(bounds.y, max_y);
    RectF::new(x, y, orig.width, orig.height)
}

/// 编辑态按手柄缩放矩形：受最小尺寸与边界约束。
pub fn resize_slot_rect(
    orig: RectF,
    handle: SlotResizeHandle,
    dx: f32,
    dy: f32,
    min: (f32, f32),
    bounds: RectF,
) -> RectF {
    let min_w = min.0.max(1.0);
    let min_h = min.1.max(1.0);
    let mut left = orig.x;
    let mut right = orig.right();
    let mut top = orig.y;
    let mut bottom = orig.bottom();
    if handle.moves_left() {
        left = (orig.x + dx).clamp(bounds.x, (right - min_w).max(bounds.x));
    }
    if handle.moves_right() {
        right = (orig.right() + dx).clamp((left + min_w).min(bounds.right()), bounds.right());
    }
    if handle.moves_top() {
        top = (orig.y + dy).clamp(bounds.y, (bottom - min_h).max(bounds.y));
    }
    if handle.moves_bottom() {
        bottom = (orig.bottom() + dy).clamp((top + min_h).min(bounds.bottom()), bounds.bottom());
    }
    RectF::new(
        left,
        top,
        (right - left).max(min_w),
        (bottom - top).max(min_h),
    )
}

fn pane_extent(pane: &PaneRef, axis: Axis, sizes: &PaneSizes) -> f32 {
    let (w, h) = sizes.size_of(pane);
    match axis {
        Axis::Horizontal => w.max(0.0),
        Axis::Vertical => h.max(0.0),
    }
}

fn subtree_extent(node: &LayoutNode, axis: Axis, sizes: &PaneSizes) -> f32 {
    match node {
        LayoutNode::Pane(p) => pane_extent(p, axis, sizes),
        LayoutNode::Split {
            axis: split_axis,
            first,
            second,
        } => {
            let a = subtree_extent(first, axis, sizes);
            let b = subtree_extent(second, axis, sizes);
            if *split_axis == axis {
                a + b
            } else {
                a.max(b)
            }
        }
    }
}

fn pane_min_extent(
    pane: &PaneRef,
    axis: Axis,
    local_min: (f32, f32),
    remote_min: &HashMap<String, (f32, f32)>,
) -> f32 {
    let min = match pane {
        PaneRef::Local => local_min,
        PaneRef::Remote(token) => remote_min
            .get(token)
            .copied()
            .unwrap_or((160.0, 120.0)),
    };
    match axis {
        Axis::Horizontal => min.0,
        Axis::Vertical => min.1,
    }
}

fn subtree_min_extent(
    node: &LayoutNode,
    axis: Axis,
    local_min: (f32, f32),
    remote_min: &HashMap<String, (f32, f32)>,
) -> f32 {
    match node {
        LayoutNode::Pane(p) => pane_min_extent(p, axis, local_min, remote_min),
        LayoutNode::Split {
            axis: split_axis,
            first,
            second,
        } => {
            let a = subtree_min_extent(first, axis, local_min, remote_min);
            let b = subtree_min_extent(second, axis, local_min, remote_min);
            if *split_axis == axis {
                a + b
            } else {
                a.max(b)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SeamEdge {
    /// 缝贴在该子树起始边（左/上）：该子树是缝的第二侧。
    Start,
    /// 缝贴在该子树结束边（右/下）：该子树是缝的第一侧。
    End,
}

fn adjust_leaf_extent(
    pane: &PaneRef,
    axis: Axis,
    delta: f32,
    sizes: &mut PaneSizes,
    local_min: (f32, f32),
    remote_min: &HashMap<String, (f32, f32)>,
) {
    let (w, h) = sizes.size_of(pane);
    let min = match pane {
        PaneRef::Local => local_min,
        PaneRef::Remote(token) => remote_min
            .get(token)
            .copied()
            .unwrap_or((160.0, 120.0)),
    };
    let (nw, nh) = match axis {
        Axis::Horizontal => ((w + delta).max(min.0), h),
        Axis::Vertical => (w, (h + delta).max(min.1)),
    };
    match pane {
        PaneRef::Local => sizes.local = (nw, nh),
        PaneRef::Remote(token) => {
            sizes.remote.insert(token.clone(), (nw, nh));
        }
    }
}

fn adjust_subtree_extent(
    node: &LayoutNode,
    axis: Axis,
    delta: f32,
    sizes: &mut PaneSizes,
    edge: SeamEdge,
    local_min: (f32, f32),
    remote_min: &HashMap<String, (f32, f32)>,
) {
    match node {
        LayoutNode::Pane(pane) => {
            adjust_leaf_extent(pane, axis, delta, sizes, local_min, remote_min);
        }
        LayoutNode::Split {
            axis: split_axis,
            first,
            second,
        } => {
            if *split_axis == axis {
                // 同轴嵌套：缝所在边只属于靠近该边的那个子节点。
                match edge {
                    SeamEdge::End => {
                        adjust_subtree_extent(second, axis, delta, sizes, edge, local_min, remote_min)
                    }
                    SeamEdge::Start => {
                        adjust_subtree_extent(first, axis, delta, sizes, edge, local_min, remote_min)
                    }
                }
            } else {
                // 交叉轴嵌套：子树的该轴尺寸取子节点最大值，两个子节点都需同向调整。
                adjust_subtree_extent(first, axis, delta, sizes, edge, local_min, remote_min);
                adjust_subtree_extent(second, axis, delta, sizes, edge, local_min, remote_min);
            }
        }
    }
}

pub fn preview_offset(edge: DockEdge, thickness_logical: f32) -> (f32, f32) {
    match edge {
        DockEdge::Left => (thickness_logical, 0.0),
        DockEdge::Top => (0.0, thickness_logical),
        DockEdge::Right | DockEdge::Bottom => (0.0, 0.0),
    }
}

pub fn preview_band_rect(
    base_size: (f32, f32),
    edge: DockEdge,
    thickness_logical: f32,
) -> RectF {
    let t = thickness_logical.max(0.0);
    match edge {
        DockEdge::Left => RectF::new(0.0, 0.0, t, base_size.1),
        DockEdge::Right => RectF::new(base_size.0, 0.0, t, base_size.1),
        DockEdge::Top => RectF::new(0.0, 0.0, base_size.0, t),
        DockEdge::Bottom => RectF::new(0.0, base_size.1, base_size.0, t),
    }
}

pub fn expand_bounds_for_edge(
    bounds: ScreenRect,
    edge: DockEdge,
    thickness_device: i32,
) -> ScreenRect {
    let t = thickness_device.max(0);
    match edge {
        DockEdge::Left => ScreenRect::new(
            bounds.x.saturating_sub(t),
            bounds.y,
            bounds.width.saturating_add(t),
            bounds.height,
        ),
        DockEdge::Right => ScreenRect::new(
            bounds.x,
            bounds.y,
            bounds.width.saturating_add(t),
            bounds.height,
        ),
        DockEdge::Top => ScreenRect::new(
            bounds.x,
            bounds.y.saturating_sub(t),
            bounds.width,
            bounds.height.saturating_add(t),
        ),
        DockEdge::Bottom => ScreenRect::new(
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height.saturating_add(t),
        ),
    }
}

pub fn slot_guest_rect_device(slot: &SlotSpec, scale: f64) -> ScreenRect {
    let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let inset = (SLOT_GUTTER_LOGICAL as f64 * s).round() as i32;
    let w = (slot.rect.width - inset * 2).max(1);
    let h = (slot.rect.height - inset * 2).max(1);
    ScreenRect::new(slot.rect.x + inset, slot.rect.y + inset, w, h)
}

pub fn combined_window_bounds(
    local_screen_origin: (i32, i32),
    local_rect: &RectF,
    layout_size: (f32, f32),
    scale: f64,
) -> ScreenRect {
    let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let wx = (local_screen_origin.0 as f64 - local_rect.x as f64 * s).round() as i32;
    let wy = (local_screen_origin.1 as f64 - local_rect.y as f64 * s).round() as i32;
    let ww = (layout_size.0 as f64 * s).round().max(1.0) as i32;
    let wh = (layout_size.1 as f64 * s).round().max(1.0) as i32;
    ScreenRect::new(wx, wy, ww, wh)
}

/// 客人内容区矩形（逻辑）→ 宿主窗口本地设备像素（内容-only：区域本身即内容区）。
pub fn remote_child_rect_local(region: &RectF, _titlebar_h: f32, scale: f64) -> ScreenRect {
    logical_rect_to_device(*region, scale)
}

/// 内容区屏幕矩形 → 客人独立窗口屏幕矩形（向上补回标题栏高度）。
pub fn expand_content_to_window(
    content: ScreenRect,
    titlebar_h: f32,
    scale: f64,
) -> ScreenRect {
    let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let tb = (titlebar_h.max(0.0) as f64 * s).round() as i32;
    ScreenRect::new(
        content.x,
        content.y.saturating_sub(tb),
        content.width.max(1),
        content.height.saturating_add(tb).max(1),
    )
}
