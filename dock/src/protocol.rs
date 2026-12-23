//! 跨进程 Dock 协议：版本化消息、窗口/面板元数据、菜单模型（NDJSON）。
//!
//! 这一层只依赖 serde/serde_json，不触碰窗口/平台类型；X11 后端只贡献坐标
//! 设备像素的约定。所有消息可独立序列化做单测。

use serde::{Deserialize, Serialize};

/// 协议版本（不兼容变更递增；接收方不匹配则忽略 Hello）。
pub const PROTOCOL_VERSION: u32 = 1;

/// 屏幕/宿主窗口本地矩形，单位均为设备像素（X11 物理像素）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl ScreenRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    pub const fn right(&self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub const fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height)
    }

    pub const fn origin(&self) -> (i32, i32) {
        (self.x, self.y)
    }

    pub const fn size(&self) -> SizeI {
        SizeI { width: self.width, height: self.height }
    }

    /// 两矩形交集（不重叠返回 None）。
    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let r = self.right().min(other.right());
        let b = self.bottom().min(other.bottom());
        (r > x && b > y).then_some(Self {
            x,
            y,
            width: r - x,
            height: b - y,
        })
    }

    /// 曼哈顿式矩形间距（相交为 0；x/y 分量分别取正）。
    pub fn distance_to(&self, other: &Self) -> (i64, i64) {
        let dx = (i64::from(self.x) - i64::from(other.right()))
            .max(i64::from(other.x) - i64::from(self.right()))
            .max(0);
        let dy = (i64::from(self.y) - i64::from(other.bottom()))
            .max(i64::from(other.y) - i64::from(self.bottom()))
            .max(0);
        (dx, dy)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SizeI {
    pub width: i32,
    pub height: i32,
}

impl SizeI {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// 进程身份（发现/日志/断连清理；不用于安全认证）。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PeerInfo {
    pub peer_id: String,
    pub pid: u32,
    pub app_id: String,
}

/// 四边吸附方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockEdge {
    Left,
    Right,
    Top,
    Bottom,
}

impl DockEdge {
    pub const ALL: [DockEdge; 4] = [
        DockEdge::Left,
        DockEdge::Right,
        DockEdge::Top,
        DockEdge::Bottom,
    ];

    pub const fn bit(self) -> u8 {
        match self {
            DockEdge::Left => 1 << 0,
            DockEdge::Right => 1 << 1,
            DockEdge::Top => 1 << 2,
            DockEdge::Bottom => 1 << 3,
        }
    }
}

/// 四边允许位图（`WindowMeta::host_edges` 的强类型视图）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DockEdges(pub u8);

impl DockEdges {
    pub const NONE: Self = Self(0);
    pub const LEFT: Self = Self(1 << 0);
    pub const RIGHT: Self = Self(1 << 1);
    pub const TOP: Self = Self(1 << 2);
    pub const BOTTOM: Self = Self(1 << 3);
    pub const ALL: Self = Self(0b1111);

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, edge: DockEdge) -> bool {
        self.0 & edge.bit() != 0
    }

    pub const fn with(self, edge: DockEdge) -> Self {
        Self(self.0 | edge.bit())
    }
}

/// 标题栏菜单模型（`TitlebarMenuItem` 的可序列化子集）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuItem {
    pub label: String,
    #[serde(default)]
    pub action: Option<usize>,
    #[serde(default)]
    pub checked: bool,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub separator_before: bool,
    #[serde(default)]
    pub children: Vec<MenuItem>,
}

impl MenuItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), ..Self::default() }
    }

    pub fn action(mut self, action: usize) -> Self {
        self.action = Some(action);
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn separator_before(mut self) -> Self {
        self.separator_before = true;
        self
    }

    pub fn child(mut self, child: MenuItem) -> Self {
        self.children.push(child);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = MenuItem>) -> Self {
        self.children.extend(children);
        self
    }

    pub fn is_submenu(&self) -> bool {
        !self.children.is_empty()
    }
}

/// 桌面/宿主声明的固定槽位（宿主窗口本地设备像素矩形）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotSpec {
    pub id: String,
    pub rect: ScreenRect,
    #[serde(default)]
    pub accept_kinds: Vec<String>,
}

impl SlotSpec {
    pub fn new(id: impl Into<String>, rect: ScreenRect) -> Self {
        Self { id: id.into(), rect, accept_kinds: Vec::new() }
    }

    pub fn accept_kinds(mut self, kinds: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.accept_kinds = kinds.into_iter().map(Into::into).collect();
        self
    }
}

/// 窗口元数据：发现、命中、策略、菜单迁移与槽位都靠它。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowMeta {
    /// 后端窗口 token（X11 = XID 十六进制字符串）。
    pub window: String,
    pub owner: PeerInfo,
    #[serde(default)]
    pub title: String,
    /// 内容种类（"app" / "widget" / 应用自定义）；槽位/宿主按它过滤。
    #[serde(default)]
    pub kind: String,
    /// 屏幕绝对矩形（设备像素）。
    pub bounds: ScreenRect,
    #[serde(default = "default_scale")]
    pub scale: f64,
    /// 允许吸附到本窗口的边（`DockEdges::bits`）。
    #[serde(default = "default_host_edges")]
    pub host_edges: u8,
    /// 本窗口自定义的磁吸距离（逻辑像素）；`None` = 使用全局默认（30px）。
    /// 作为拖拽源时优先于全局默认/宿主配置；作为宿主时在源未配置时生效。
    #[serde(default)]
    pub snap_distance: Option<f64>,
    /// 接受的 guest kind；空 = 任意。
    #[serde(default)]
    pub accept_kinds: Vec<String>,
    /// 本窗口作为 guest 的最小内容尺寸（设备像素）。
    #[serde(default = "default_min_size")]
    pub min_size: SizeI,
    /// 标题栏菜单（吸附后迁移到宿主标题栏）。
    #[serde(default)]
    pub menu: Vec<MenuItem>,
    /// 已被哪个 host 窗口吸附；锁定期间不参与拖拽候选/不再作为目标。
    #[serde(default)]
    pub embedded_into: Option<String>,
    /// 固定槽位声明（桌面/壳）。
    #[serde(default)]
    pub slots: Vec<SlotSpec>,
}

fn default_scale() -> f64 {
    1.0
}

fn default_host_edges() -> u8 {
    DockEdges::ALL.bits()
}

fn default_min_size() -> SizeI {
    SizeI::new(160, 120)
}

impl WindowMeta {
    /// 仅用于测试/协议最小构造的脚手架（真实值由 Controller 填）。
    pub fn minimal(window: impl Into<String>, owner: PeerInfo, bounds: ScreenRect) -> Self {
        Self {
            window: window.into(),
            owner,
            title: String::new(),
            kind: String::new(),
            bounds,
            scale: 1.0,
            host_edges: DockEdges::ALL.bits(),
            snap_distance: None,
            accept_kinds: Vec::new(),
            min_size: default_min_size(),
            menu: Vec::new(),
            embedded_into: None,
            slots: Vec::new(),
        }
    }
}

/// 新协议消息。字段命名固定、serde tag = `type`（snake_case）。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// 连接后互相交换：协议版本、身份、当前窗口快照。
    Hello {
        proto: u32,
        peer: PeerInfo,
        #[serde(default)]
        windows: Vec<WindowMeta>,
    },
    /// 窗口元数据新增/变更（标题、菜单、kind、策略、槽位等）。
    WindowUpsert { meta: WindowMeta },
    /// 高频几何更新（移动/缩放/拖拽采样）。
    WindowGeometry {
        window: String,
        bounds: ScreenRect,
        scale: f64,
        #[serde(default)]
        embedded_into: Option<String>,
    },
    /// 窗口关闭/销毁。
    WindowClosed { window: String },
    /// 拖拽发起方（guest）向候选宿主发预览。
    Preview {
        source: String,
        target: String,
        #[serde(default)]
        edge: Option<DockEdge>,
        source_size: SizeI,
        #[serde(default)]
        slot: Option<String>,
    },
    PreviewClear { source: String, target: String },
    /// guest 请求吸附到 host 的指定边/槽位。
    DockRequest {
        source: String,
        target: String,
        #[serde(default)]
        edge: Option<DockEdge>,
        #[serde(default)]
        slot: Option<String>,
        meta: WindowMeta,
    },
    /// host 已校验并完成嵌入，通知 guest 切换嵌入态。
    DockAccept {
        source: String,
        target: String,
        #[serde(default)]
        edge: Option<DockEdge>,
        #[serde(default)]
        slot: Option<String>,
        /// host 窗口本地设备像素矩形（guest 窗口落点）。
        layout_rect: ScreenRect,
    },
    /// host 拒绝吸附（保持独立窗口）。
    DockReject { source: String, target: String, reason: String },
    /// host 完成嵌入后广播（供其他观察者/冗余状态同步）。
    DockCommitted {
        source: String,
        target: String,
        layout_rect: ScreenRect,
    },
    /// host 调整已嵌入 guest 的窗口本地矩形。
    PaneConfigure { source: String, layout_rect: ScreenRect },
    /// host 请求解吸附；携带 guest 解吸附后的目标屏幕矩形（内容区尺寸）。
    DetachRequest { source: String, screen_rect: ScreenRect },
    /// guest 完成解吸附后广播。
    Detached {
        source: String,
        host: String,
        screen_rect: ScreenRect,
    },
    /// 宿主标题栏中面板菜单点击 → 回传 guest 执行。
    MenuAction { target: String, action: usize },
    /// 宿主点击客人区域的「X」关闭按钮：请求 guest 关闭自身窗口（宿主随后收缩合并窗）。
    CloseRequest { target: String },
    /// 已吸附到桌面槽位的 guest 长按 ≥ 编辑时长（默认 3s）：请求宿主进入槽位编辑态。
    SlotEditRequest { target: String },
    /// 宿主主题变化同步给已拼接客人（guest 可通过 set_theme_sync_enabled(false) 拒绝）。
    ThemeSync { target: String, theme: String },
    /// 宿主窗口即将关闭，请已嵌入 guest 主动解吸附。
    HostClosing { host: String },
    /// 对端主动告别。
    Bye { peer: PeerInfo },
}

/// 传输信封：每行一条 NDJSON。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    pub from: PeerInfo,
    pub msg: Message,
}

impl Envelope {
    pub fn new(from: PeerInfo, msg: Message) -> Self {
        Self { from, msg }
    }

    /// 序列化为单行 JSON（不包含换行）。
    pub fn to_line(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_line(line: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(line.trim())
    }
}

/// `Message::type` 判别辅助（用于测试/日志）。
pub fn message_kind(msg: &Message) -> &'static str {
    match msg {
        Message::Hello { .. } => "hello",
        Message::WindowUpsert { .. } => "window_upsert",
        Message::WindowGeometry { .. } => "window_geometry",
        Message::WindowClosed { .. } => "window_closed",
        Message::Preview { .. } => "preview",
        Message::PreviewClear { .. } => "preview_clear",
        Message::DockRequest { .. } => "dock_request",
        Message::DockAccept { .. } => "dock_accept",
        Message::DockReject { .. } => "dock_reject",
        Message::DockCommitted { .. } => "dock_committed",
        Message::PaneConfigure { .. } => "pane_configure",
        Message::DetachRequest { .. } => "detach_request",
        Message::Detached { .. } => "detached",
        Message::MenuAction { .. } => "menu_action",
        Message::CloseRequest { .. } => "close_request",
        Message::SlotEditRequest { .. } => "slot_edit_request",
        Message::ThemeSync { .. } => "theme_sync",
        Message::HostClosing { .. } => "host_closing",
        Message::Bye { .. } => "bye",
    }
}
