//! dock —— dtk-gpui 跨进程窗口磁吸整合。
//!
//! 分层：
//! - [`protocol`]：版本化消息、窗口/菜单/槽位元数据（NDJSON）；
//! - [`layout`]：宿主窗口内四边分割布局树（纯逻辑）；
//! - [`target`]：30px 四边/槽位命中与策略（纯函数）；
//! - [`menu`]：标题栏菜单模型转换与锚点几何；
//! - [`backend`]：平台后端 trait（Linux X11 实现 + 不可用桩）。
//!
//! 运行时（T2+）：`transport`（Unix socket 发现/收发）、`manager`（App 全局
//! 协调者）、`controller`（每窗状态/拖拽/吸附/解吸附）、`ui`（DockWindow /
//! DockHost / 菜单按钮/预览/缝/手势）。

#[macro_export]
macro_rules! dock_trace {
    ($($arg:tt)*) => {
        if std::env::var_os("DTK_DOCK_DEBUG").is_some() {
            eprintln!("[dock {}] {}", std::process::id(), format_args!($($arg)*));
        }
    };
}

pub mod backend;
pub mod controller;
pub mod layout;
pub mod manager;
pub mod menu;
pub mod protocol;
pub mod target;
pub mod transport;
pub mod ui;

pub use backend::{DockBackend, PointerSample, WindowToken};
pub use controller::{
    clamp_move_rect, clamp_slot_rect, combined_window_bounds, expand_bounds_for_edge,
    logical_rect_to_device, plan_dock, preview_band_rect, preview_offset, rect_from_drag,
    remote_child_rect_local, resize_slot_rect, route_menu_action, slot_guest_rect_device,
    DockController, DockPlan, DisplayLayout, GestureKind, GesturePhase, HostGesture,
    MenuActionRoute, MenuTarget, OpenMenu, PreviewState, RemoteRegion, SlotEditInteraction,
    SlotResizeHandle, MIN_SLOT_SIZE_LOGICAL, PREVIEW_OUTER_LOGICAL, SLOT_GUTTER_LOGICAL,
};
pub use layout::{
    Axis, LayoutError, LayoutNode, LayoutResult, PaneRect, PaneRef, PaneSizes, RectF, Seam,
};
pub use manager::DockManager;
pub use menu::{menu_panel_right_inset, to_titlebar_items};
pub use protocol::{
    DockEdge, DockEdges, Envelope, MenuItem, Message, PeerInfo, ScreenRect, SizeI, SlotSpec,
    WindowMeta, PROTOCOL_VERSION,
};
pub use target::{
    Candidate, SnapConfig, accepts_edge, accepts_kind, effective_snap_distance,
    find_any_slot_candidate, find_any_slot_candidate_at, find_candidate, find_candidate_at,
    find_edge_candidate, find_slot_candidate, find_slot_candidate_at, request_allowed,
    slot_screen_rect,
};
pub use ui::{
    DockHost, DockSurface, DockWindow, ghost_content_rect, host_seam_geometry, menu_button_specs,
    region_menu_right_inset, slot_guest_rect, slot_rect_logical,
};

/// 初始化全局 DockManager（幂等；应用启动时调用一次，或在首个 DockController
/// 创建时自动调用）。需要 Linux X11/XWayland 后端；其他平台得到不可用桩。
pub fn init(cx: &mut gpui_kit::App) -> gpui_kit::Entity<DockManager> {
    manager::init(cx)
}

/// 当前会话是否具备跨进程嵌入能力（后端可用且有 X11 显示等）。
pub fn available() -> bool {
    backend::current().available()
}
