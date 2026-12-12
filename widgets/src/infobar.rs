//! 通知条 InfoBar（T26/B6）——ExInfoBar + ExInfoBarHost 的 GPUI 移植
//! （页面内非阻塞通知条 + 窗口级六向弹出宿主：四级严重度、六向定位、
//! 多条堆叠 FIFO、超时、Element 风格进出场动效）。
//!
//! 真值来源（参照克隆 `~/.cache/FluentUIStyle-investigate`）：
//! - `ExWidgets/dialogs/exinfobar.{h,cpp}`（全自绘 QWidget，源码即真值，
//!   无探针。常量：圆角 4 / 最小高 48 / 弹出最大高 160 / 左内距 16 /
//!   图标 16+顶部 16+尾随 14 / 关闭钮 32+边距 4 / 横排标题顶 14、消息
//!   前导 12、动作前导 16、动作顶 8 / 纵排顶 14、消息顶 4、动作顶 12、
//!   底 18 / 展开动画缺省 167ms / 关闭钮 X 字形 ±4、笔 1.35 圆帽）。
//! - `ExWidgets/dialogs/exinfobarhost.{h,cpp}`（Host 真值：margin 24 /
//!   spacing 8 / 最大宽 360 / 缺省超时 4500ms / 阴影边 6 / 元素过渡
//!   300ms / 位置过渡 400ms（底排在 repositionPosition 里改用 300ms
//!   ——quirk 忠实）/ cubic-bezier(0.25,0.1,0.25,1) 缓动）。
//! - DTK `DMessageManager` 交叉核对（dtkwidget 6.7.52）：DTK 自有通知
//!   管理器是底部居中单列堆叠（Transient 最多 3 条、400ms OutCubic、
//!   DFloatingMessage 语义），与 ExInfoBarHost 的六向 Element 风格不同
//!   源——本移植以 exinfobarhost 为准，DMessageManager 仅作交叉参照。
//!
//! 语义逐分支直译：
//! - **四级严重度**：Informational/Success/Warning/Error；色值取参照
//!   字面值（[`info_bar_severity_color`] / [`info_bar_severity_background`]）；
//!   Informational 墨色 = QPalette::Highlight → DTK accent（T13 口径）。
//!   反色文字 = 亮度 0.2126r+0.7152g+0.0722b > 0.58 ? 黑 : 白
//!   （inverseTextColor 逐字）。描边 = QPalette::Mid α（暗 150/255、
//!   亮 88/255）。弹出面 Informational 必须用实底（亮 #F7F7F7 /
//!   暗 #2E2E2E，避免透出窗口内容）。
//! - **自适应面板**（AdaptivePanel 直译）：useHorizontalLayout(width) =
//!   width ≥ 横排自然宽（标题+消息+动作自然宽 + 前导，首条无前导）；
//!   横排消息 = 弹性区（占满标题后、动作前全部剩余宽，Y 对齐标题顶
//!   14）；纵排按 14 顶距、消息 4 / 动作 12 间隔、18 底距堆叠。弹出
//!   面板最大高 160 + flex 收缩实现「消息高度钳在 Title/Action 之外」。
//! - **展开动画**（内联）：setOpen 高度补间 0↔自然高，OutCubic 开 /
//!   InCubic 关，缺省 167ms；动画关闭或时长 0 直切；弹出面板不做高度
//!   补间（Host 负责淡出收尾 = finishPopupClose 语义）。
//! - **Host 六向**：TopLeft/Top/TopRight/BottomLeft/Bottom/BottomRight；
//!   顶排自 margin 下堆、底排自 (height−margin) 上堆；surface 宽 =
//!   min(maximumWidth, max(0, target−2×margin))（maximumWidth 钳 ≥160）；
//!   x 居中/右贴/左贴，钳 ≥0。
//! - **堆叠 FIFO**（fitActiveEntries/activatePending 直译）：同锚点按
//!   加入顺序保留最早且能完整放下的通知，一旦某项放不下，其后全部退回
//!   等待（严格 FIFO）；淡出期该锚点冻结补入（closing 挡住
//!   activatePending）；腾位后等待项按序补入并重排（animate 透传）；
//!   隐藏的新项直接落到目标位（Qt「隐藏的新项会直接放到目标位置」），
//!   已有项在腾位时走位置过渡。
//! - **超时**：timeout<0 用缺省（4500ms）、0 = 不自动关；悬停暂停
//!   （QEvent::Enter/Leave 直译：冻结剩余毫秒 / 恢复倒计时；剩余 ≤0
//!   恢复时立即关）；到时 → dismiss（开始淡出）。
//! - **动效**：入场 = 按锚点方向整面滑入 300ms（Left 列从左、Right 列
//!   从右、Top 从上、Bottom 从下；opacity 恒 1——startEnter 只滑不淡）；
//!   出场 = 原位淡出 300ms（Element leave-to 只有 opacity:0，不反向
//!   滑走；滑入途中淡出则冻结当前偏移——currentVisualOffset 语义）；
//!   补位 = 其余通知并行滑动（顶 400ms / 底 300ms），缓动同 bezier。
//! - **阴影**：FluShadow elevation 5（可见 4 环，extent=6×level/4、
//!   α=1%×(5−level+1)、亮 #999999/暗黑）——paintEvent 四环偶奇路径
//!   直译（canvas even-odd，T24 同法）。
//!
//! 差异区（简化在案）：
//! - **setActionWidget 自定义动作控件不建模**：动作区只承载
//!   actionButtonText 文本按钮（QPointer/destroyed 所有权链是 Qt 特有；
//!   gpui 侧调用方需要自定义内容时直接组合元素）。
//! - **弹出消息三行省略号不复刻**：Qt 用 QTextLayout 逐行断行 + 末行
//!   ElideRight"…"；gpui 侧以 max-height 160 + flex 收缩 + clip 兜底
//!   （超长消息被裁切而非加省略号；可视行数上限语义等价）。
//! - 内联条高度补间需要自然高：首开先在 0 高 clip 内量测一帧
//!   （prepaint 回写、defer 刷新），随后从 0 补间——无满高闪帧。
//! - Host 生命周期 = 渲染处挂载窗口（gallery 页面级挂载；Qt Host 跟随
//!   target 窗口销毁，语义等价）。setDefaultTarget/defaultHost 静态
//!   单例不建模（调用方持有 Entity 即是）。
//! - 动作钮 = 紧凑 DTK Push 形态（高 28——WinUI InfoBar 动作钮语义档；
//!   参照仅保证 minimumSize 96×24，sizeHint 走风格链无像素真值）；
//!   关闭钮 hover = ItemBackground hover 真值（PE_PanelButtonTool
//!   subtle 口径，T18 先例）。
//! - on_shown/on_closed 与 bar 回调均为无 window 参（tick 异步上下文
//!   也能触发）。
//! - 信号映射：openChanged/severityChanged 等属性通知 → Entity notify
//!   （渲染自反映）；opened/closed/actionTriggered/closeButtonClicked →
//!   回调；infoBarShown/infoBarClosed → Host on_shown/on_closed。
//! - reduce_motion：进出场/补位/展开统一经 effective_ms 落 0 → 直切
//!   终态（motion 契约）；超时计时是数据语义不受影响。

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, Context, Corners, Edges, ElementId,
    Entity, FontWeight, Hsla, PathBuilder, Pixels, RenderOnce, SharedString, TextRun, Window,
    anchored, canvas, deferred, div, font, hsla, px, point, quad, size,
};

use theme::ActiveDtkTheme as _;
use theme::color::DtkColor;
use theme::font::DtkThemeFontExt as _;
use theme::palette::{ColorGroup, Role};

use crate::a11y::{self, A11yExt as _};
use crate::buttons::{BrushState, ButtonKind, child_id, resolve_button_colors};
use crate::motion::{ease_out_cubic, effective_ms, ms};

// ---------------------------------------------------------------------------
// 常量（exinfobar.cpp / exinfobarhost.cpp 匿名 namespace，逐条对齐）
// ---------------------------------------------------------------------------

/// 圆角（CornerRadius）。
pub const INFO_BAR_CORNER_RADIUS: f64 = 4.0;
/// 最小高度（InfoBarMinHeight）。
pub const INFO_BAR_MIN_HEIGHT: f64 = 48.0;
/// 弹出面最大高度（PopupInfoBarMaxHeight）。
pub const INFO_BAR_POPUP_MAX_HEIGHT: f64 = 160.0;
/// 弹出消息最大行数（PopupMessageMaxLines；gpui 侧以可视高度钳制等价）。
pub const INFO_BAR_POPUP_MESSAGE_MAX_LINES: usize = 3;
/// 内容左内距（ContentLeftPadding）。
pub const INFO_BAR_CONTENT_LEFT_PADDING: f64 = 16.0;
/// 图标径（IconSize）。
pub const INFO_BAR_ICON_SIZE: f64 = 16.0;
/// 图标顶距（IconTopMargin）。
pub const INFO_BAR_ICON_TOP_MARGIN: f64 = 16.0;
/// 图标列尾随（IconTrailingMargin；列宽 = 16+14）。
pub const INFO_BAR_ICON_TRAILING_MARGIN: f64 = 14.0;
/// 关闭钮边长（CloseButtonSize）。
pub const INFO_BAR_CLOSE_BUTTON_SIZE: f64 = 32.0;
/// 关闭钮边距（CloseButtonMargin）。
pub const INFO_BAR_CLOSE_BUTTON_MARGIN: f64 = 4.0;
/// 关闭区宽 = 钮 + 2×边距（closeArea fixed 40×48）。
pub const INFO_BAR_CLOSE_AREA_WIDTH: f64 =
    INFO_BAR_CLOSE_BUTTON_SIZE + INFO_BAR_CLOSE_BUTTON_MARGIN * 2.0;
/// 横排标题顶距（HorizontalTitleTop）。
pub const INFO_BAR_HORIZONTAL_TITLE_TOP: f64 = 14.0;
/// 横排消息前导（HorizontalMessageLeading）。
pub const INFO_BAR_HORIZONTAL_MESSAGE_LEADING: f64 = 12.0;
/// 横排动作前导（HorizontalActionLeading）。
pub const INFO_BAR_HORIZONTAL_ACTION_LEADING: f64 = 16.0;
/// 横排动作顶距（HorizontalActionTop）。
pub const INFO_BAR_HORIZONTAL_ACTION_TOP: f64 = 8.0;
/// 纵排顶距（VerticalTopPadding）。
pub const INFO_BAR_VERTICAL_TOP_PADDING: f64 = 14.0;
/// 纵排消息顶距（VerticalMessageTop）。
pub const INFO_BAR_VERTICAL_MESSAGE_TOP: f64 = 4.0;
/// 纵排动作顶距（VerticalActionTop）。
pub const INFO_BAR_VERTICAL_ACTION_TOP: f64 = 12.0;
/// 纵排底距（VerticalBottomPadding）。
pub const INFO_BAR_VERTICAL_BOTTOM_PADDING: f64 = 18.0;
/// 动作钮最小宽（setMinimumSize(96, 24)）。
pub const INFO_BAR_ACTION_BUTTON_MIN_WIDTH: f64 = 96.0;
/// 动作钮高（WinUI InfoBar 动作钮语义档；参照 minimum 24，sizeHint 无像素真值）。
pub const INFO_BAR_ACTION_BUTTON_HEIGHT: f64 = 28.0;
/// 动作钮水平内距。
pub const INFO_BAR_ACTION_BUTTON_H_PADDING: f64 = 12.0;
/// 标题字号（setPixelSize(14)）。
pub const INFO_BAR_TITLE_FONT_PX: f64 = 14.0;
/// 消息字号（setPixelSize(13)）。
pub const INFO_BAR_MESSAGE_FONT_PX: f64 = 13.0;
/// 动作钮字号（QPushButton 缺省 = 应用字体 ≈14px，T23 口径）。
pub const INFO_BAR_ACTION_FONT_PX: f64 = 14.0;
/// 展开动画缺省时长（m_animationDuration = 167）。
pub const INFO_BAR_ANIMATION_MS: u64 = 167;
/// 关闭钮 X 字形笔画宽（QPen 1.35）。
pub const INFO_BAR_CLOSE_PEN: f32 = 1.35;

// Host（exinfobarhost.cpp）
/// 宿主边距（margin = 24）。
pub const INFO_BAR_HOST_MARGIN: f64 = 24.0;
/// 宿主间距（spacing = 8）。
pub const INFO_BAR_HOST_SPACING: f64 = 8.0;
/// 通知最大宽（maximumWidth = 360）。
pub const INFO_BAR_HOST_MAXIMUM_WIDTH: f64 = 360.0;
/// setMaximumWidth 下限（qMax(160, width)）。
pub const INFO_BAR_HOST_MINIMUM_WIDTH: f64 = 160.0;
/// 缺省超时（defaultTimeout = 4500ms）。
pub const INFO_BAR_HOST_DEFAULT_TIMEOUT_MS: u64 = 4500;
/// 阴影边（FlyoutShadowBorderWidth = 6；surface = bar + 2×6）。
pub const INFO_BAR_FLYOUT_SHADOW_BORDER: f64 = 6.0;
/// 元素过渡时长（ElementTransitionDuration = 300）。
pub const INFO_BAR_ELEMENT_TRANSITION_MS: u64 = 300;
/// 位置过渡时长（ElementPositionDuration = 400；底排用 300——quirk）。
pub const INFO_BAR_ELEMENT_POSITION_MS: u64 = 400;
/// 宿主后台节拍（Qt 单发 QTimer 的轮询近似）。
pub const INFO_BAR_HOST_TICK_MS: u64 = 100;
/// 弹出层 deferred 优先级（menu/colorpicker/teachingtip 同值镜像）。
const INFO_BAR_POPUP_PRIORITY: usize = 100;

// ---------------------------------------------------------------------------
// 枚举
// ---------------------------------------------------------------------------

/// 严重度（ExInfoBar::Severity）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum InfoBarSeverity {
    #[default]
    Informational,
    Success,
    Warning,
    Error,
}

/// 弹出方位（ExInfoBarHost::Position）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum InfoBarPosition {
    TopLeft,
    #[default]
    Top,
    TopRight,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl InfoBarPosition {
    /// isTopPosition。
    pub fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::Top | Self::TopRight)
    }

    /// positionIndex（qBound 0..5；Rust 枚举本身合法，供遍历用）。
    pub const ALL: [InfoBarPosition; 6] = [
        InfoBarPosition::TopLeft,
        InfoBarPosition::Top,
        InfoBarPosition::TopRight,
        InfoBarPosition::BottomLeft,
        InfoBarPosition::Bottom,
        InfoBarPosition::BottomRight,
    ];
}

// ---------------------------------------------------------------------------
// 色值（参照字面值；纯函数，单测锚点）
// ---------------------------------------------------------------------------

/// `severityColor`：图标圆底/反色基准。Informational = Highlight。
pub fn info_bar_severity_color(
    severity: InfoBarSeverity,
    dark: bool,
    highlight: DtkColor,
) -> DtkColor {
    match severity {
        InfoBarSeverity::Success => {
            if dark {
                DtkColor::rgb(108.0 / 255.0, 203.0 / 255.0, 95.0 / 255.0)
            } else {
                DtkColor::rgb(15.0 / 255.0, 123.0 / 255.0, 15.0 / 255.0)
            }
        }
        InfoBarSeverity::Warning => {
            if dark {
                DtkColor::rgb(252.0 / 255.0, 225.0 / 255.0, 0.0)
            } else {
                DtkColor::rgb(157.0 / 255.0, 93.0 / 255.0, 0.0)
            }
        }
        InfoBarSeverity::Error => {
            if dark {
                DtkColor::rgb(255.0 / 255.0, 153.0 / 255.0, 164.0 / 255.0)
            } else {
                DtkColor::rgb(196.0 / 255.0, 43.0 / 255.0, 28.0 / 255.0)
            }
        }
        InfoBarSeverity::Informational => highlight,
    }
}

/// `severityBackground`：面板底色（字面值；Informational 半透明）。
pub fn info_bar_severity_background(severity: InfoBarSeverity, dark: bool) -> DtkColor {
    match severity {
        InfoBarSeverity::Success => {
            if dark {
                DtkColor::rgba(57.0 / 255.0, 61.0 / 255.0, 27.0 / 255.0, 1.0)
            } else {
                DtkColor::rgba(223.0 / 255.0, 246.0 / 255.0, 221.0 / 255.0, 1.0)
            }
        }
        InfoBarSeverity::Warning => {
            if dark {
                DtkColor::rgba(67.0 / 255.0, 53.0 / 255.0, 25.0 / 255.0, 1.0)
            } else {
                DtkColor::rgba(255.0 / 255.0, 244.0 / 255.0, 206.0 / 255.0, 1.0)
            }
        }
        InfoBarSeverity::Error => {
            if dark {
                DtkColor::rgba(68.0 / 255.0, 39.0 / 255.0, 38.0 / 255.0, 1.0)
            } else {
                DtkColor::rgba(253.0 / 255.0, 231.0 / 255.0, 233.0 / 255.0, 1.0)
            }
        }
        InfoBarSeverity::Informational => {
            if dark {
                DtkColor::rgba(1.0, 1.0, 1.0, 8.0 / 255.0)
            } else {
                DtkColor::rgba(246.0 / 255.0, 246.0 / 255.0, 246.0 / 255.0, 128.0 / 255.0)
            }
        }
    }
}

/// 弹出面 Informational 实底（paintEvent 分支：窗口级弹出必须用
/// SolidAttentionBackground，避免透出主窗口内容）。
pub fn info_bar_popup_info_background(dark: bool) -> DtkColor {
    if dark {
        DtkColor::rgb(46.0 / 255.0, 46.0 / 255.0, 46.0 / 255.0)
    } else {
        DtkColor::rgb(247.0 / 255.0, 247.0 / 255.0, 247.0 / 255.0)
    }
}

/// `inverseTextColor`：亮度 0.2126r + 0.7152g + 0.0722b > 0.58 ? 黑 : 白。
/// 返回 true = 用白。
pub fn info_bar_inverse_text_is_white(background: &DtkColor) -> bool {
    let luminance = 0.2126 * background.r + 0.7152 * background.g + 0.0722 * background.b;
    luminance <= 0.58
}

/// 描边：QPalette::Mid α（暗 150/255、亮 88/255）。
pub fn info_bar_border_color(mid: &DtkColor, dark: bool) -> DtkColor {
    let alpha = if dark { 150.0 / 255.0 } else { 88.0 / 255.0 };
    DtkColor::rgba(mid.r, mid.g, mid.b, alpha)
}

// ---------------------------------------------------------------------------
// 布局（AdaptivePanel / Host 布局纯函数）
// ---------------------------------------------------------------------------

/// `horizontalNaturalWidth`：可见条目自然宽 + 前导（首条无前导）。
pub fn info_bar_natural_width(
    title_w: f64,
    message_w: f64,
    action_w: f64,
    has_title: bool,
    has_message: bool,
    has_action: bool,
) -> f64 {
    let mut width = 0.0f64; // PanelTrailingMargin = 0
    let mut has_previous = false;
    if has_title {
        width += title_w;
        has_previous = true;
    }
    if has_message {
        width += (if has_previous { INFO_BAR_HORIZONTAL_MESSAGE_LEADING } else { 0.0 }) + message_w;
        has_previous = true;
    }
    if has_action {
        width += (if has_previous { INFO_BAR_HORIZONTAL_ACTION_LEADING } else { 0.0 }) + action_w;
    }
    width
}

/// `useHorizontalLayout`：面板宽 ≥ 自然宽 ⇒ 横排。
pub fn info_bar_use_horizontal(panel_w: f64, natural_w: f64) -> bool {
    panel_w >= natural_w
}

/// `horizontalHeight`：三条目各自 `top + 自然高` 取最大，再钳最小高。
pub fn info_bar_horizontal_height(
    title_h: f64,
    message_h: f64,
    action_h: f64,
    has_title: bool,
    has_message: bool,
    has_action: bool,
) -> f64 {
    let mut height = 0.0f64;
    if has_title {
        height = height.max(INFO_BAR_HORIZONTAL_TITLE_TOP + title_h);
    }
    if has_message {
        height = height.max(INFO_BAR_HORIZONTAL_TITLE_TOP + message_h);
    }
    if has_action {
        height = height.max(INFO_BAR_HORIZONTAL_ACTION_TOP + action_h);
    }
    height.max(INFO_BAR_MIN_HEIGHT)
}

/// `verticalHeightForWidth`：14 顶距 + 条目间隔（消息 4 / 动作 12）+ 18 底距；
/// 无可见条目 = 最小高。
pub fn info_bar_vertical_height(
    title_h: f64,
    message_h: f64,
    action_h: f64,
    has_title: bool,
    has_message: bool,
    has_action: bool,
) -> f64 {
    let mut height = INFO_BAR_VERTICAL_TOP_PADDING;
    let mut has_previous = false;
    if has_title {
        height += title_h;
        has_previous = true;
    }
    if has_message {
        height += (if has_previous { INFO_BAR_VERTICAL_MESSAGE_TOP } else { 0.0 }) + message_h;
        has_previous = true;
    }
    if has_action {
        height += (if has_previous { INFO_BAR_VERTICAL_ACTION_TOP } else { 0.0 }) + action_h;
        has_previous = true;
    }
    if has_previous {
        height + INFO_BAR_VERTICAL_BOTTOM_PADDING
    } else {
        INFO_BAR_MIN_HEIGHT
    }
}

/// Element 缓动 `cubic-bezier(0.25, 0.1, 0.25, 1.0)`（QBezierSpline 逐参）。
/// x(u) 单调，二分求 u 后取 y(u)；端点恒等。
pub fn info_bar_element_ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    const X1: f32 = 0.25;
    const Y1: f32 = 0.1;
    const X2: f32 = 0.25;
    const Y2: f32 = 1.0;
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let bezier = |a: f32, b: f32, u: f32| -> f32 {
        // (1-u)³·0 + 3(1-u)²u·a + 3(1-u)u²·b + u³·1
        let v = 1.0 - u;
        3.0 * v * v * u * a + 3.0 * v * u * u * b + u * u * u
    };
    let mut lo = 0.0f32;
    let mut hi = 1.0f32;
    for _ in 0..24 {
        let mid = (lo + hi) * 0.5;
        if bezier(X1, X2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let u = (lo + hi) * 0.5;
    bezier(Y1, Y2, u)
}

/// `startEnter` 入场方向（Left 列 -x、Right 列 +x、Top -y、Bottom +y）。
pub fn info_bar_enter_direction(position: InfoBarPosition) -> (f64, f64) {
    match position {
        InfoBarPosition::TopLeft | InfoBarPosition::BottomLeft => (-1.0, 0.0),
        InfoBarPosition::TopRight | InfoBarPosition::BottomRight => (1.0, 0.0),
        InfoBarPosition::Top => (0.0, -1.0),
        InfoBarPosition::Bottom => (0.0, 1.0),
    }
}

/// `surfaceWidth` = min(maximumWidth, max(0, target − 2×margin))；无 target = 0。
pub fn info_bar_surface_width(max_w: f64, target_w: f64, margin: f64) -> f64 {
    if target_w <= 0.0 {
        return 0.0;
    }
    max_w.min((target_w - margin * 2.0).max(0.0))
}

/// surface 高 = bar 高 + 2×阴影边。
pub fn info_bar_surface_height(bar_h: f64) -> f64 {
    bar_h + INFO_BAR_FLYOUT_SHADOW_BORDER * 2.0
}

/// `horizontalPosition`（未钳；调用方钳 ≥0）：居中 = (target−w)/2、
/// 右贴 = target−margin−w、左贴 = margin。
pub fn info_bar_position_x(
    position: InfoBarPosition,
    width: f64,
    target_w: f64,
    margin: f64,
) -> f64 {
    match position {
        InfoBarPosition::Top | InfoBarPosition::Bottom => (target_w - width) / 2.0,
        InfoBarPosition::TopRight | InfoBarPosition::BottomRight => target_w - margin - width,
        _ => margin,
    }
}

/// 同锚点堆叠坐标（顶排自 margin 下堆 / 底排自 height−margin 上堆）。
/// 入参按显示顺序；返回每条 surface 的 (x, y)。
pub fn info_bar_stack_positions(
    heights: &[f64],
    position: InfoBarPosition,
    viewport: (f64, f64),
    margin: f64,
    spacing: f64,
    surface_w: f64,
) -> Vec<(f64, f64)> {
    let x = info_bar_position_x(position, surface_w, viewport.0, margin).max(0.0);
    let mut y = if position.is_top() { margin } else { viewport.1 - margin };
    let mut out = Vec::with_capacity(heights.len());
    for &h in heights {
        if position.is_top() {
            out.push((x, y));
            y += h + spacing;
        } else {
            y -= h;
            out.push((x, y));
            y -= spacing;
        }
    }
    out
}

/// `fitActiveEntries` 的 FIFO 可容纳条数：一旦某项放不下即截断
/// （严格 FIFO，后续继续等待）。
pub fn info_bar_fit_count(heights: &[f64], available: f64, spacing: f64) -> usize {
    if available <= 0.0 {
        return 0;
    }
    let mut used = 0.0f64;
    let mut count = 0usize;
    for &h in heights {
        let required = if count > 0 { spacing } else { 0.0 } + h;
        if used + required > available {
            break;
        }
        used += required;
        count += 1;
    }
    count
}

/// `pauseTimer`：剩余 = 原 remaining − 已流逝（钳 0）。
pub fn info_bar_pause_remaining(remaining_ms: u64, elapsed_ms: u64) -> u64 {
    remaining_ms.saturating_sub(elapsed_ms)
}

/// `addInfoBar` 超时解析：timeout<0 用缺省；否则钳 ≥0。
pub fn info_bar_resolve_timeout(timeout: i64, default_ms: u64) -> u64 {
    if timeout < 0 {
        default_ms
    } else {
        timeout.max(0) as u64
    }
}

// ---------------------------------------------------------------------------
// 标签度量
// ---------------------------------------------------------------------------

/// 自然宽/高（shape_line advance + ascent+descent，audio_meter 同款）。
fn measure_label(window: &mut Window, family: &str, text: &str, size_px: f64, weight: FontWeight) -> (f64, f64) {
    if text.is_empty() {
        return (0.0, 0.0);
    }
    let run = TextRun {
        len: text.len(),
        font: gpui_kit::Font { weight, ..font(family.to_string()) },
        color: hsla(0.0, 0.0, 0.0, 1.0),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from(text.to_owned()),
        px(size_px as f32),
        &[run],
        None,
    );
    (f64::from(line.width()), f64::from(line.ascent) + f64::from(line.descent))
}

// ---------------------------------------------------------------------------
// InfoBar 状态实体
// ---------------------------------------------------------------------------

/// 内联展开/收起补间（QVariantAnimation 高度语义）。
#[derive(Clone, Copy, Debug)]
struct BarTransition {
    opening: bool,
    from: f64,
    to: f64,
    started: Instant,
    duration_ms: u64,
    epoch: u64,
}

type BarCallback = Rc<dyn Fn(&mut App) + 'static>;

/// Host 回链（bar 的关闭钮/度量写回经此驱动宿主）。
#[derive(Clone)]
pub(crate) struct InfoBarHostLink {
    pub host: Entity<InfoBarHostState>,
    pub entry: usize,
}

/// 一条通知条的状态（[`InfoBar`] 元素的实体侧；popup = 宿主托管形态）。
pub struct InfoBarState {
    severity: InfoBarSeverity,
    title: SharedString,
    message: SharedString,
    action_button_text: SharedString,
    open: bool,
    closable: bool,
    icon_visible: bool,
    animation_enabled: bool,
    animation_duration_ms: u64,
    /// `_q_exInfoBarPopupSurface` 属性等价：弹出面（实底 Informational、
    /// 最大高 160、不做内联高度补间）。
    popup_surface: bool,
    /// 弹出淡出期（Host begin_entry_close → finish_popup_close 之间保持渲染）。
    popup_closing: bool,
    transition: Option<BarTransition>,
    /// 度量缓存（prepaint 回写；Cell 免 notify——刷新经 defer）。
    measured: Cell<Option<(f64, f64)>>,
    pending_open_measure: bool,
    transition_epoch: u64,
    host_link: Option<InfoBarHostLink>,
    on_action: Option<BarCallback>,
    on_close_click: Option<BarCallback>,
    on_opened: Option<BarCallback>,
    on_closed: Option<BarCallback>,
}

impl Default for InfoBarState {
    fn default() -> Self {
        Self::new()
    }
}

impl InfoBarState {
    pub fn new() -> Self {
        Self {
            severity: InfoBarSeverity::Informational,
            title: "".into(),
            message: "".into(),
            action_button_text: "".into(),
            open: false,
            closable: true,
            icon_visible: true,
            animation_enabled: true,
            animation_duration_ms: INFO_BAR_ANIMATION_MS,
            popup_surface: false,
            popup_closing: false,
            transition: None,
            measured: Cell::new(None),
            pending_open_measure: false,
            transition_epoch: 0,
            host_link: None,
            on_action: None,
            on_close_click: None,
            on_opened: None,
            on_closed: None,
        }
    }

    /// 弹出面形态（ExInfoBarHost::addInfoBar 的 setProperty 等价）。
    pub fn new_popup() -> Self {
        Self {
            popup_surface: true,
            ..Self::new()
        }
    }

    pub fn severity(&self) -> InfoBarSeverity {
        self.severity
    }

    pub fn set_severity(&mut self, severity: InfoBarSeverity, cx: &mut Context<Self>) {
        if self.severity == severity {
            return;
        }
        self.severity = severity;
        cx.notify();
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn set_title(&mut self, title: impl Into<SharedString>, cx: &mut Context<Self>) {
        let title = title.into();
        if self.title == title {
            return;
        }
        self.title = title;
        cx.notify();
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn set_message(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        let message = message.into();
        if self.message == message {
            return;
        }
        self.message = message;
        cx.notify();
    }

    pub fn action_button_text(&self) -> &str {
        &self.action_button_text
    }

    pub fn set_action_button_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        if self.action_button_text == text {
            return;
        }
        self.action_button_text = text;
        cx.notify();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn is_closable(&self) -> bool {
        self.closable
    }

    pub fn set_closable(&mut self, closable: bool, cx: &mut Context<Self>) {
        if self.closable == closable {
            return;
        }
        self.closable = closable;
        cx.notify();
    }

    pub fn is_icon_visible(&self) -> bool {
        self.icon_visible
    }

    pub fn set_icon_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.icon_visible == visible {
            return;
        }
        self.icon_visible = visible;
        cx.notify();
    }

    pub fn is_animation_enabled(&self) -> bool {
        self.animation_enabled
    }

    /// setAnimationEnabled：关闭时在途补间立即收尾（stop + finishTransition）。
    pub fn set_animation_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.animation_enabled == enabled {
            return;
        }
        self.animation_enabled = enabled;
        if !enabled && self.transition.is_some() {
            self.finish_transition(cx);
        }
        cx.notify();
    }

    pub fn animation_duration(&self) -> u64 {
        self.animation_duration_ms
    }

    pub fn set_animation_duration(&mut self, duration_ms: u64, cx: &mut Context<Self>) {
        if self.animation_duration_ms == duration_ms {
            return;
        }
        self.animation_duration_ms = duration_ms;
        cx.notify();
    }

    /// a11y 名称（updateAccessibleText：title / message / "title. message"）。
    pub fn accessible_text(&self) -> String {
        let t = self.title.trim();
        let m = self.message.trim();
        if t.is_empty() {
            m.to_string()
        } else if m.is_empty() {
            t.to_string()
        } else {
            format!("{t}. {m}")
        }
    }

    pub fn on_action(&mut self, cb: impl Fn(&mut App) + 'static) {
        self.on_action = Some(Rc::new(cb));
    }

    pub fn on_close_click(&mut self, cb: impl Fn(&mut App) + 'static) {
        self.on_close_click = Some(Rc::new(cb));
    }

    pub fn on_opened(&mut self, cb: impl Fn(&mut App) + 'static) {
        self.on_opened = Some(Rc::new(cb));
    }

    pub fn on_closed(&mut self, cb: impl Fn(&mut App) + 'static) {
        self.on_closed = Some(Rc::new(cb));
    }

    pub(crate) fn set_host_link(&mut self, link: Option<InfoBarHostLink>) {
        self.host_link = link;
    }

    fn fire(&self, which: Fire, cx: &mut App) {
        let cb = match which {
            Fire::CloseClick => &self.on_close_click,
            Fire::Opened => &self.on_opened,
            Fire::Closed => &self.on_closed,
        };
        if let Some(cb) = cb.clone() {
            cb(cx);
        }
    }

    /// 当前可视高度（补间插值 / 打开自然高 / 关闭 0）。
    fn current_height(&self) -> f64 {
        if let Some(t) = &self.transition {
            let elapsed = t.started.elapsed().as_millis() as f64;
            let p = (elapsed / t.duration_ms.max(1) as f64).clamp(0.0, 1.0);
            let e = if t.opening {
                // OutCubic（open 分支 easing）。
                ease_out_cubic(p as f32) as f64
            } else {
                // InCubic = t³。
                p * p * p
            };
            return t.from + (t.to - t.from) * e;
        }
        if self.open {
            self.measured.get().map(|m| m.0).unwrap_or(INFO_BAR_MIN_HEIGHT)
        } else {
            0.0
        }
    }

    /// setOpen（内联：高度补间；弹出：只管 open 语义，淡出由 Host 驱动）。
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.open == open {
            return;
        }
        self.open = open;

        if self.popup_surface {
            self.transition = None;
            self.pending_open_measure = false;
            if open {
                self.fire(Fire::Opened, cx);
            }
            cx.notify();
            return;
        }

        self.pending_open_measure = false;
        let can_animate = self.animation_enabled && self.animation_duration_ms > 0;
        let measured = self.measured.get();
        if !can_animate || (!open && measured.is_none()) {
            // 直切（动画关 / 时长 0 / 收起但从未量高——直接卸载）。
            self.transition = None;
            self.fire(if open { Fire::Opened } else { Fire::Closed }, cx);
            cx.notify();
            return;
        }

        if open {
            match measured.map(|m| m.0) {
                Some(to) => {
                    let from = self.current_height().min(to);
                    self.begin_transition(true, from, to);
                }
                None => {
                    // 从未量高：先在 0 高 clip 内量测一帧，量得后从 0 展开。
                    self.pending_open_measure = true;
                }
            }
        } else {
            let from = self.current_height();
            self.begin_transition(false, from, 0.0);
        }
        cx.notify();
    }

    fn begin_transition(&mut self, opening: bool, from: f64, to: f64) {
        self.transition_epoch = self.transition_epoch.wrapping_add(1);
        self.transition = Some(BarTransition {
            opening,
            from,
            to,
            started: Instant::now(),
            duration_ms: self.animation_duration_ms,
            epoch: self.transition_epoch,
        });
    }

    /// 度量回写（prepaint）：刷新缓存；首开量得后启动展开补间。
    pub(crate) fn bar_measured(&mut self, bar_h: f64, bar_w: f64, cx: &mut Context<Self>) {
        let changed = match self.measured.get() {
            Some((h, w)) => (h - bar_h).abs() > 0.5 || (w - bar_w).abs() > 0.5,
            None => true,
        };
        self.measured.set(Some((bar_h, bar_w)));
        if self.pending_open_measure && bar_h > 0.0 {
            self.pending_open_measure = false;
            self.begin_transition(true, 0.0, bar_h);
            cx.notify();
        }
        if changed {
            cx.notify();
        }
    }

    /// 补间收尾（finishTransition）：打开 = 满高 + opened；关闭 = 卸载 + closed。
    fn finish_transition(&mut self, cx: &mut Context<Self>) {
        let opening = self.transition.map(|t| t.opening);
        self.transition = None;
        match opening {
            Some(true) => {
                if self.open {
                    self.fire(Fire::Opened, cx);
                }
            }
            Some(false) => {
                if !self.open {
                    self.fire(Fire::Closed, cx);
                }
            }
            None => {}
        }
        cx.notify();
    }

    /// 关闭钮：先 emit closeButtonClicked，再走关闭（弹出面转 Host 淡出）。
    pub(crate) fn close_button_clicked(&mut self, cx: &mut Context<Self>) {
        self.fire(Fire::CloseClick, cx);
        if let Some(link) = self.host_link.clone() {
            link.host.update(cx, |h, cx| h.begin_entry_close(link.entry, cx));
            return;
        }
        self.set_open(false, cx);
    }

    /// 弹出面淡出开始（Host begin_entry_close 内调用；静默置 open=false）。
    pub(crate) fn dismiss_popup(&mut self, cx: &mut Context<Self>) {
        if self.popup_surface && self.open {
            self.open = false;
            self.popup_closing = true;
            self.transition = None;
            cx.notify();
        }
    }

    /// 弹出淡出完成收尾（finishPopupClose）：卸载 + closed。
    pub(crate) fn finish_popup_close(&mut self, cx: &mut Context<Self>) {
        if !self.popup_surface {
            return;
        }
        self.popup_closing = false;
        self.fire(Fire::Closed, cx);
        cx.notify();
    }

    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.set_open(true, cx);
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.set_open(false, cx);
    }
}

#[derive(Clone, Copy)]
enum Fire {
    CloseClick,
    Opened,
    Closed,
}

// ---------------------------------------------------------------------------
// bar 主体（内联与弹出共用；关闭钮由元素侧注入）
// ---------------------------------------------------------------------------

/// 渲染快照（paint 闭包零 cx 依赖——T24 判例）。
struct BarSnapshot {
    severity: InfoBarSeverity,
    title: SharedString,
    message: SharedString,
    action_button_text: SharedString,
    closable: bool,
    icon_visible: bool,
    popup_surface: bool,
    on_action: Option<BarCallback>,
    button_radius: f32,
    id: ElementId,
}

/// 图标字形（paintEvent 逐坐标直译：16 圆底 + 1.45 笔画圆帽 + 半笔宽点）。
fn paint_severity_icon(
    window: &mut Window,
    ox: f64,
    oy: f64,
    severity: InfoBarSeverity,
    base: Hsla,
    fg: Hsla,
) {
    let cx16 = ox + INFO_BAR_ICON_SIZE * 0.5;
    let cy16 = oy + INFO_BAR_ICON_TOP_MARGIN + INFO_BAR_ICON_SIZE * 0.5;
    let r = INFO_BAR_ICON_SIZE * 0.5;
    // 圆底（四段三次贝塞尔 kappa 近似，T24 同法）。
    let mut circle = PathBuilder::fill();
    let kr = r * 0.552_284_75;
    circle.move_to(point(px(cx16 as f32), px((cy16 - r) as f32)));
    circle.cubic_bezier_to(
        point(px((cx16 + kr) as f32), px((cy16 - r) as f32)),
        point(px((cx16 + r) as f32), px((cy16 - kr) as f32)),
        point(px((cx16 + r) as f32), px(cy16 as f32)),
    );
    circle.cubic_bezier_to(
        point(px((cx16 + r) as f32), px((cy16 + kr) as f32)),
        point(px((cx16 + kr) as f32), px((cy16 + r) as f32)),
        point(px(cx16 as f32), px((cy16 + r) as f32)),
    );
    circle.cubic_bezier_to(
        point(px((cx16 - kr) as f32), px((cy16 + r) as f32)),
        point(px((cx16 - r) as f32), px((cy16 + kr) as f32)),
        point(px((cx16 - r) as f32), px(cy16 as f32)),
    );
    circle.cubic_bezier_to(
        point(px((cx16 - r) as f32), px((cy16 - kr) as f32)),
        point(px((cx16 - kr) as f32), px((cy16 - r) as f32)),
        point(px(cx16 as f32), px((cy16 - r) as f32)),
    );
    if let Ok(path) = circle.build() {
        window.paint_path(path, base);
    }
    // 笔画（QPen 1.45 圆帽圆角；drawPoint = 半笔宽实心点）。
    // 闭包显式收 window 参（两个闭包并存会争 &mut window 借用）。
    let stroke = |window: &mut Window, pts: &[(f64, f64)]| {
        let mut path = PathBuilder::stroke(px(1.45));
        if let Some(&(x0, y0)) = pts.first() {
            path.move_to(point(px((cx16 + x0) as f32), px((cy16 + y0) as f32)));
            for &(x, y) in &pts[1..] {
                path.line_to(point(px((cx16 + x) as f32), px((cy16 + y) as f32)));
            }
        }
        if let Ok(p) = path.build() {
            window.paint_path(p, fg);
        }
    };
    let dot = |window: &mut Window, dx: f64, dy: f64| {
        let (x, y) = (cx16 + dx, cy16 + dy);
        let d = 1.45f64;
        window.paint_quad(quad(
            gpui_kit::Bounds::new(
                point(px((x - d / 2.0) as f32), px((y - d / 2.0) as f32)),
                size(px(d as f32), px(d as f32)),
            ),
            Corners::all(px(d as f32 / 2.0)),
            fg,
            Edges::all(px(0.0)),
            hsla(0.0, 0.0, 0.0, 0.0),
            gpui_kit::BorderStyle::default(),
        ));
    };
    match severity {
        InfoBarSeverity::Success => stroke(window, &[(-3.5, 0.0), (-1.0, 2.5), (4.0, -2.5)]),
        InfoBarSeverity::Warning => {
            stroke(window, &[(0.0, -3.5), (0.0, 1.0)]);
            dot(window, 0.0, 3.5);
        }
        InfoBarSeverity::Error => {
            stroke(window, &[(-2.8, -2.8), (2.8, 2.8)]);
            stroke(window, &[(2.8, -2.8), (-2.8, 2.8)]);
        }
        InfoBarSeverity::Informational => {
            stroke(window, &[(0.0, -0.5), (0.0, 3.5)]);
            dot(window, 0.0, -3.2);
        }
    }
}

/// 圆角矩形路径（偶奇环带用；四角三阶贝塞尔 kappa 近似，T24 同法）。
fn rounded_rect_path(pb: &mut PathBuilder, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * 0.552_284_75;
    let (l, t, rt, b) = (x, y, x + w, y + h);
    pb.move_to(point(px((l + r) as f32), px(t as f32)));
    pb.line_to(point(px((rt - r) as f32), px(t as f32)));
    pb.cubic_bezier_to(
        point(px((rt - r + k) as f32), px(t as f32)),
        point(px(rt as f32), px((t + r - k) as f32)),
        point(px(rt as f32), px((t + r) as f32)),
    );
    pb.line_to(point(px(rt as f32), px((b - r) as f32)));
    pb.cubic_bezier_to(
        point(px(rt as f32), px((b - r + k) as f32)),
        point(px((rt - r + k) as f32), px(b as f32)),
        point(px((rt - r) as f32), px(b as f32)),
    );
    pb.line_to(point(px((l + r) as f32), px(b as f32)));
    pb.cubic_bezier_to(
        point(px((l + r - k) as f32), px(b as f32)),
        point(px(l as f32), px((b - r + k) as f32)),
        point(px(l as f32), px((b - r) as f32)),
    );
    pb.line_to(point(px(l as f32), px((t + r) as f32)));
    pb.cubic_bezier_to(
        point(px(l as f32), px((t + r - k) as f32)),
        point(px((l + r - k) as f32), px(t as f32)),
        point(px((l + r) as f32), px(t as f32)),
    );
}

/// 阴影四环（paintEvent：elevation 5 / 可见 4 环 / extent=6×level/4 /
/// α=1%×(5−level+1) / 亮 #999999 暗 黑；偶奇环带）。
fn paint_flyout_shadow(window: &mut Window, bounds: gpui_kit::Bounds<Pixels>, dark: bool, opacity: f64) {
    let ox = f64::from(bounds.origin.x);
    let oy = f64::from(bounds.origin.y);
    let w = f64::from(bounds.size.width);
    let h = f64::from(bounds.size.height);
    if w <= INFO_BAR_FLYOUT_SHADOW_BORDER * 2.0 || h <= INFO_BAR_FLYOUT_SHADOW_BORDER * 2.0 {
        return;
    }
    let base: f64 = if dark { 0.0 } else { f64::from(0x99) };
    let panel_w = w - INFO_BAR_FLYOUT_SHADOW_BORDER * 2.0;
    let panel_h = h - INFO_BAR_FLYOUT_SHADOW_BORDER * 2.0;
    let visible_levels = 4u32; // elevation - 1
    for level in 1..=visible_levels {
        let extent = INFO_BAR_FLYOUT_SHADOW_BORDER * f64::from(level) / f64::from(visible_levels);
        let alpha = 0.01 * f64::from(5 - level + 1) * opacity;
        let mut ring = PathBuilder::fill();
        rounded_rect_path(
            &mut ring,
            ox + INFO_BAR_FLYOUT_SHADOW_BORDER - extent,
            oy + INFO_BAR_FLYOUT_SHADOW_BORDER - extent,
            panel_w + extent * 2.0,
            panel_h + extent * 2.0,
            INFO_BAR_CORNER_RADIUS + extent,
        );
        rounded_rect_path(
            &mut ring,
            ox + INFO_BAR_FLYOUT_SHADOW_BORDER,
            oy + INFO_BAR_FLYOUT_SHADOW_BORDER,
            panel_w,
            panel_h,
            INFO_BAR_CORNER_RADIUS,
        );
        if let Ok(path) = ring.build() {
            window.paint_path(
                path,
                hsla(
                    (base / 255.0) as f32,
                    0.0,
                    (base / 255.0) as f32,
                    (alpha.min(1.0)) as f32,
                ),
            );
        }
    }
}

/// 紧凑动作钮（min 96×28；DTK Push 形态色链 resolve_button_colors）。
fn info_bar_action_button(
    id: ElementId,
    label: SharedString,
    dark: bool,
    p: &theme::Palette,
    radius: f32,
    on_click: impl Fn(&mut App) + 'static,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let normal = resolve_button_colors(ButtonKind::Push, BrushState::Normal, p, dark);
    let hover = resolve_button_colors(ButtonKind::Push, BrushState::Hover, p, dark);
    let press = resolve_button_colors(ButtonKind::Push, BrushState::Press, p, dark);
    div()
        .id(id)
        .a11y_role(a11y::Role::Button)
        .a11y_id(a11y::id("infobar", "action"))
        .a11y_label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(INFO_BAR_ACTION_BUTTON_MIN_WIDTH as f32))
        .h(px(INFO_BAR_ACTION_BUTTON_HEIGHT as f32))
        .px(px(INFO_BAR_ACTION_BUTTON_H_PADDING as f32))
        .rounded(px(radius))
        .text_size(px(INFO_BAR_ACTION_FONT_PX as f32))
        .cursor_pointer()
        .bg(normal.bg)
        .text_color(normal.fg)
        .hover(move |s| s.bg(hover.bg).text_color(hover.fg))
        .active(move |s| s.bg(press.bg).text_color(press.fg))
        .on_click(move |_, _, cx| on_click(cx))
}

/// 关闭钮（32×32；X 字形 ±4 / 笔 1.35 圆帽 / ButtonText；hover subtle）。
fn info_bar_close_button(
    id: ElementId,
    dark: bool,
    p: &theme::Palette,
    on_click: impl Fn(&mut App) + 'static,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let ink = p.q(ColorGroup::Normal, Role::ButtonText).to_hsla();
    let hover_bg = crate::listview::item_background_hover(p.item_background(), dark).to_hsla();
    let press_bg = {
        let mut c = crate::listview::item_background_hover(p.item_background(), dark);
        c.a = (c.a * 1.4).min(1.0);
        c.to_hsla()
    };
    div()
        .id(id)
        .a11y_role(a11y::Role::Button)
        .a11y_id(a11y::id("infobar", "close"))
        .a11y_label_key(crate::a11y::KEY_INFO_BAR_CLOSE)
        .flex()
        .items_center()
        .justify_center()
        .size(px(INFO_BAR_CLOSE_BUTTON_SIZE as f32))
        .rounded(px(INFO_BAR_CLOSE_BUTTON_MARGIN as f32))
        .cursor_pointer()
        .hover(|s| s.bg(hover_bg))
        .active(|s| s.bg(press_bg))
        .on_click(move |_, _, cx| on_click(cx))
        .child(canvas(
            move |_, _, _| (),
            move |bounds, _, window, _| {
                let c = f64::from(bounds.origin.x) + f64::from(bounds.size.width) / 2.0;
                let cy = f64::from(bounds.origin.y) + f64::from(bounds.size.height) / 2.0;
                let mut path = PathBuilder::stroke(px(INFO_BAR_CLOSE_PEN));
                path.move_to(point(px((c - 4.0) as f32), px((cy - 4.0) as f32)));
                path.line_to(point(px((c + 4.0) as f32), px((cy + 4.0) as f32)));
                path.move_to(point(px((c + 4.0) as f32), px((cy - 4.0) as f32)));
                path.line_to(point(px((c - 4.0) as f32), px((cy + 4.0) as f32)));
                if let Ok(p) = path.build() {
                    window.paint_path(p, ink);
                }
            },
        ))
}

/// bar 主体构建（横/纵排面板 + 图标列 + 关闭区；`close_btn` 由元素侧注入）。
fn bar_root(
    snap: &BarSnapshot,
    dark: bool,
    p: &theme::Palette,
    horizontal: bool,
    close_btn: Option<AnyElement>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let background = if snap.popup_surface && snap.severity == InfoBarSeverity::Informational {
        info_bar_popup_info_background(dark)
    } else {
        info_bar_severity_background(snap.severity, dark)
    };
    let border = info_bar_border_color(&p.q(ColorGroup::Normal, Role::Mid), dark);
    let ink = p.q(ColorGroup::Normal, Role::WindowText);
    let severity_ink =
        info_bar_severity_color(snap.severity, dark, p.highlight());
    let white = info_bar_inverse_text_is_white(&severity_ink);
    let icon_fg = hsla(0.0, 0.0, if white { 1.0 } else { 0.0 }, 1.0);
    let icon_base = severity_ink.to_hsla();

    // 图标列（IconWidget：固定宽 30，透明鼠标，字形画在顶部 16）。
    let icon_sev = snap.severity;
    let icon_visible = snap.icon_visible;
    let icon_col = div()
        .flex_shrink_0()
        .w(px(if icon_visible {
            (INFO_BAR_ICON_SIZE + INFO_BAR_ICON_TRAILING_MARGIN) as f32
        } else {
            0.0
        }))
        .h_full()
        .relative()
        .when(icon_visible, |d| {
            d.child(
                canvas(
                    move |_, _, _| (),
                    move |bounds, _, window, _| {
                        paint_severity_icon(
                            window,
                            f64::from(bounds.origin.x),
                            f64::from(bounds.origin.y),
                            icon_sev,
                            icon_base,
                            icon_fg,
                        );
                    },
                )
                .absolute()
                .inset_0(),
            )
        });

    let has_title = !snap.title.is_empty();
    let has_message = !snap.message.is_empty();
    let has_action = !snap.action_button_text.is_empty();

    let title_el = has_title.then(|| {
        div()
            .flex_shrink_0()
            .min_w_0()
            .text_size(px(INFO_BAR_TITLE_FONT_PX as f32))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ink.to_hsla())
            .child(snap.title.clone())
    });

    let message_el = has_message.then(|| {
        div()
            .min_w_0()
            .text_size(px(INFO_BAR_MESSAGE_FONT_PX as f32))
            .text_color(ink.to_hsla())
            .when(horizontal, |d| d.text_ellipsis())
            .when(!horizontal && snap.popup_surface, |d| {
                d.min_h_0().overflow_hidden().flex_shrink_1()
            })
            .when(!(!horizontal && snap.popup_surface), |d| d.flex_shrink_0())
            .child(snap.message.clone())
    });

    let action_id = child_id(&snap.id, "action");
    let action_on = snap.on_action.clone();
    let action_el = has_action.then(|| {
        let text = snap.action_button_text.clone();
        info_bar_action_button(action_id, text, dark, p, snap.button_radius, move |cx| {
            if let Some(cb) = action_on.clone() {
                cb(cx);
            }
        })
    });

    // 横排：标题(顶14) 消息(flex_1, 前导12, 顶14) 动作(前导16, 顶8)。
    // 纵排：顶14 + 标题 + 消息(顶4) + 动作(顶12) + 底18。
    let panel = if horizontal {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_row()
            .items_start()
            .when_some(title_el, |d, t| {
                d.child(t.mt(px(INFO_BAR_HORIZONTAL_TITLE_TOP as f32)).into_any_element())
            })
            .when_some(message_el, |d, m| {
                d.child(
                    m.mt(px(INFO_BAR_HORIZONTAL_TITLE_TOP as f32))
                        .ml(px(INFO_BAR_HORIZONTAL_MESSAGE_LEADING as f32))
                        .flex_1()
                        .into_any_element(),
                )
            })
            .when_some(action_el, |d, a| {
                d.child(
                    a.mt(px(INFO_BAR_HORIZONTAL_ACTION_TOP as f32))
                        .ml(px(INFO_BAR_HORIZONTAL_ACTION_LEADING as f32))
                        .flex_shrink_0()
                        .into_any_element(),
                )
            })
    } else {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_start()
            .pt(px(INFO_BAR_VERTICAL_TOP_PADDING as f32))
            .pb(px(INFO_BAR_VERTICAL_BOTTOM_PADDING as f32))
            .when_some(title_el, |d, t| d.child(t.flex_shrink_0().into_any_element()))
            .when_some(message_el, |d, m| {
                d.child(
                    m.mt(px(INFO_BAR_VERTICAL_MESSAGE_TOP as f32))
                        .w_full()
                        .into_any_element(),
                )
            })
            .when_some(action_el, |d, a| {
                d.child(
                    a.mt(px(INFO_BAR_VERTICAL_ACTION_TOP as f32))
                        .flex_shrink_0()
                        .into_any_element(),
                )
            })
    };

    let a11y_label = {
        let mut label = String::new();
        if has_title {
            label.push_str(&snap.title);
            if has_message {
                label.push_str(". ");
            }
        }
        label.push_str(&snap.message);
        label
    };

    div()
        .id(child_id(&snap.id, "bar"))
        .a11y_role(a11y::Role::Alert)
        .a11y_id(a11y::id("infobar", "bar"))
        .when(has_title || has_message, |d| d.a11y_label(a11y_label))
        .flex()
        .flex_row()
        .items_start()
        .min_h(px(INFO_BAR_MIN_HEIGHT as f32))
        .when(snap.popup_surface, |d| {
            d.max_h(px(INFO_BAR_POPUP_MAX_HEIGHT as f32)).overflow_hidden()
        })
        .pl(px(if snap.icon_visible {
            INFO_BAR_CONTENT_LEFT_PADDING as f32
        } else {
            (INFO_BAR_CONTENT_LEFT_PADDING - INFO_BAR_ICON_TRAILING_MARGIN) as f32
        }))
        .rounded(px(INFO_BAR_CORNER_RADIUS as f32))
        .border_1()
        .border_color(border.to_hsla())
        .bg(background.to_hsla())
        .child(icon_col)
        .child(panel)
        .when_some(close_btn, |d, c| d.child(c))
}

// ---------------------------------------------------------------------------
// InfoBar 元素
// ---------------------------------------------------------------------------

/// 度量回调（Host 注入：写 entry 高度缓存 + defer 刷新）。
pub(crate) type MeasureSink = Rc<dyn Fn(f64, f64, &mut Window, &mut App) + 'static>;

/// 通知条元素。内联用法：放入任意布局，open/dismiss 带高度补间；
/// 弹出用法（Host 托管）：宽度由 surface 给定，最大高 160。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct InfoBar {
    id: ElementId,
    state: Entity<InfoBarState>,
    measure_sink: Option<MeasureSink>,
}

impl InfoBar {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InfoBarState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            measure_sink: None,
        }
    }

    /// Host 度量回链（bar 自然高/宽 → 宿主堆叠布局）。
    pub(crate) fn with_measure_sink(mut self, sink: MeasureSink) -> Self {
        self.measure_sink = Some(sink);
        self
    }
}

impl RenderOnce for InfoBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let entity = self.state.clone();
        let button_radius = f64::from(crate::buttons::button_geometry(cx).1) as f32;
        let (visible, snap, transition, pending_open_measure) = {
            let st = entity.read(cx);
            (
                st.open || st.transition.is_some() || st.popup_closing,
                BarSnapshot {
                    severity: st.severity,
                    title: st.title.clone(),
                    message: st.message.clone(),
                    action_button_text: st.action_button_text.clone(),
                    closable: st.closable,
                    icon_visible: st.icon_visible,
                    popup_surface: st.popup_surface,
                    on_action: st.on_action.clone(),
                    button_radius,
                    id: self.id.clone(),
                },
                st.transition,
                st.pending_open_measure,
            )
        };
        if !visible {
            return div().into_any_element();
        }

        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let family = cx.dtk_font().effective_family().to_string();
        let measured = entity.read(cx).measured.get();
        let duration_ms = entity.read(cx).animation_duration_ms;
        let animation_on = entity.read(cx).animation_enabled;

        // 自然宽（横/纵判定）：shape_line 度量 render 期可得（T25 口径）。
        let (title_w, _title_h) =
            measure_label(window, &family, &snap.title, INFO_BAR_TITLE_FONT_PX, FontWeight::SEMIBOLD);
        let (msg_w, _msg_h) =
            measure_label(window, &family, &snap.message, INFO_BAR_MESSAGE_FONT_PX, FontWeight::NORMAL);
        let (act_w, _act_h) =
            measure_label(window, &family, &snap.action_button_text, INFO_BAR_ACTION_FONT_PX, FontWeight::NORMAL);
        let action_w = if snap.action_button_text.is_empty() {
            0.0
        } else {
            INFO_BAR_ACTION_BUTTON_MIN_WIDTH.max(act_w + INFO_BAR_ACTION_BUTTON_H_PADDING * 2.0)
        };
        let natural = info_bar_natural_width(
            title_w,
            msg_w,
            action_w,
            !snap.title.is_empty(),
            !snap.message.is_empty(),
            !snap.action_button_text.is_empty(),
        );
        // 面板宽 = 上帧 bar 宽 − 左内距 − 图标列 − 关闭区（Qt 布局算术等价）。
        let icon_part = if snap.icon_visible {
            INFO_BAR_ICON_SIZE + INFO_BAR_ICON_TRAILING_MARGIN
        } else {
            0.0
        };
        let close_part = if snap.closable { INFO_BAR_CLOSE_AREA_WIDTH } else { 0.0 };
        let horizontal = match measured.map(|m| m.1) {
            Some(bw) => info_bar_use_horizontal(
                (bw - INFO_BAR_CONTENT_LEFT_PADDING - icon_part - close_part).max(0.0),
                natural,
            ),
            None => true, // 量测帧缺省横排假设（prepaint 回写后自校正）
        };

        // 关闭钮（含实体回链）。
        let close_btn = snap.closable.then(|| {
            let entity = entity.clone();
            info_bar_close_button(child_id(&self.id, "close"), dark, &p, move |cx| {
                entity.update(cx, |s, cx| s.close_button_clicked(cx));
            })
            .into_any_element()
        });

        let bar = bar_root(&snap, dark, &p, horizontal, close_btn);

        // 度量包装（prepaint 读 bar 自然 bounds → 回写）。
        let measure_entity = entity.clone();
        let sink = self.measure_sink.clone();
        let wrapper = div()
            .w_full()
            .on_children_prepainted(move |child_bounds, window, cx| {
                if let Some(b) = child_bounds.first() {
                    let h = f64::from(b.size.height);
                    let w = f64::from(b.size.width);
                    if h <= 0.0 || w <= 0.0 {
                        return;
                    }
                    if let Some(sink) = sink.clone() {
                        // Host 托管：回写宿主高度缓存；bar 自身度量同样
                        // 刷新（横/纵判定依赖 bar 宽缓存）。
                        measure_entity.update(cx, |s, cx| s.bar_measured(h, w, cx));
                        sink(h, w, window, cx);
                        return;
                    }
                    measure_entity.update(cx, |s, cx| s.bar_measured(h, w, cx));
                    window.defer(cx, |window, _cx| window.refresh());
                }
            })
            .child(bar);

        // 内联高度补间（弹出面不补间——Host 淡出）。
        match transition {
            Some(t) if !snap.popup_surface => {
                let animated = animation_on && duration_ms > 0 && effective_ms(duration_ms, cx) > 0;
                if !animated {
                    return wrapper.into_any_element();
                }
                let clip = div()
                    .w_full()
                    .overflow_hidden()
                    .child(wrapper)
                    .with_animation(
                        child_id(&self.id, format!("bar-anim-{}", t.epoch)),
                        Animation::new(ms(duration_ms)),
                        move |el, tt| {
                            let p = if t.opening {
                                ease_out_cubic(tt) as f64
                            } else {
                                let tt = tt as f64;
                                tt * tt * tt
                            };
                            el.h(px((t.from + (t.to - t.from) * p) as f32))
                        },
                    );
                // 补间完成检测（render 期发现 → defer 收尾；T19 嵌套对策）。
                let elapsed = t.started.elapsed().as_millis() as u64;
                if elapsed >= duration_ms {
                    let entity = entity.clone();
                    window.defer(cx, move |_window, cx| {
                        entity.update(cx, |s, cx| s.finish_transition(cx));
                    });
                }
                clip.into_any_element()
            }
            _ => {
                // 首开量测帧：0 高 clip 内量自然高（无满高闪帧）。
                if pending_open_measure {
                    return div()
                        .w_full()
                        .h(px(0.))
                        .overflow_hidden()
                        .child(wrapper)
                        .into_any_element();
                }
                wrapper.into_any_element()
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Host 状态实体（ExInfoBarHost::Private 直译）
// ---------------------------------------------------------------------------

/// surface 相位（进出场/补位共用单一动画位；Qt 三动画位的互斥化简）。
#[derive(Clone, Copy, Debug)]
enum SurfacePhase {
    None,
    /// startEnter：方向滑入（opacity 恒 1）。
    Enter { started: Instant },
    /// moveTo 补位滑动（顶 400 / 底 300）。
    Slide {
        from: (f64, f64),
        to: (f64, f64),
        duration_ms: u64,
    },
    /// startLeave：原位淡出（offset 冻结 = 淡出起点的当前可视偏移）。
    Leave {
        offset: (f64, f64),
        base: (f64, f64),
        started: Instant,
    },
}

impl SurfacePhase {
    fn duration_ms(&self, _position: InfoBarPosition) -> u64 {
        match self {
            SurfacePhase::None => 1,
            SurfacePhase::Enter { .. } => INFO_BAR_ELEMENT_TRANSITION_MS,
            SurfacePhase::Slide { duration_ms, .. } => *duration_ms,
            SurfacePhase::Leave { .. } => INFO_BAR_ELEMENT_TRANSITION_MS,
        }
        .max(1)
    }
}

/// 一条托管通知（ExInfoBarHost::Private::Entry 直译）。
struct HostEntry {
    id: usize,
    bar: Entity<InfoBarState>,
    position: InfoBarPosition,
    timeout_ms: u64,
    /// 倒计时（QTimer 语义；悬停暂停时冻结 remaining）。
    deadline: Option<Instant>,
    remaining_ms: Option<u64>,
    active: bool,
    closing: bool,
    hovering: bool,
    /// bar 自然高缓存（prepaint 回写；初值 = 最小高估计）。
    height: Cell<f64>,
    phase: SurfacePhase,
    phase_epoch: u64,
    /// 最近一次渲染位置（补位滑动起点快照 / 淡出冻结基点）。
    pos: Cell<(f64, f64)>,
    target: (f64, f64),
}

type HostCallback = Rc<dyn Fn(&Entity<InfoBarState>, InfoBarPosition, &mut App) + 'static>;

/// 窗口级通知宿主（位置/堆叠/排队/超时；渲染为窗口坐标覆盖层）。
pub struct InfoBarHostState {
    margin: f64,
    spacing: f64,
    maximum_width: f64,
    default_timeout_ms: u64,
    /// 视口（prepaint 回写；Cell 免 notify）。
    viewport: Cell<(f64, f64)>,
    entries: Vec<HostEntry>,
    seq: usize,
    tick_running: bool,
    tick_epoch: u64,
    on_shown: Option<HostCallback>,
    on_closed: Option<HostCallback>,
}

impl Default for InfoBarHostState {
    fn default() -> Self {
        Self::new()
    }
}

impl InfoBarHostState {
    pub fn new() -> Self {
        Self {
            margin: INFO_BAR_HOST_MARGIN,
            spacing: INFO_BAR_HOST_SPACING,
            maximum_width: INFO_BAR_HOST_MAXIMUM_WIDTH,
            default_timeout_ms: INFO_BAR_HOST_DEFAULT_TIMEOUT_MS,
            viewport: Cell::new((0.0, 0.0)),
            entries: Vec::new(),
            seq: 0,
            tick_running: false,
            tick_epoch: 0,
            on_shown: None,
            on_closed: None,
        }
    }

    pub fn margin(&self) -> f64 {
        self.margin
    }

    pub fn set_margin(&mut self, margin: f64, cx: &mut Context<Self>) {
        let margin = margin.max(0.0);
        if self.margin == margin {
            return;
        }
        self.margin = margin;
        self.reposition_all(false, cx);
        cx.notify();
    }

    pub fn spacing(&self) -> f64 {
        self.spacing
    }

    pub fn set_spacing(&mut self, spacing: f64, cx: &mut Context<Self>) {
        let spacing = spacing.max(0.0);
        if self.spacing == spacing {
            return;
        }
        self.spacing = spacing;
        self.reposition_all(false, cx);
        cx.notify();
    }

    pub fn maximum_width(&self) -> f64 {
        self.maximum_width
    }

    pub fn set_maximum_width(&mut self, width: f64, cx: &mut Context<Self>) {
        let width = width.max(INFO_BAR_HOST_MINIMUM_WIDTH);
        if self.maximum_width == width {
            return;
        }
        self.maximum_width = width;
        self.reposition_all(false, cx);
        cx.notify();
    }

    pub fn default_timeout(&self) -> u64 {
        self.default_timeout_ms
    }

    /// 在队条数（含等待/淡出中；gallery 状态行用）。
    pub fn entries_len(&self) -> usize {
        self.entries.len()
    }

    pub fn set_default_timeout(&mut self, milliseconds: u64, cx: &mut Context<Self>) {
        self.default_timeout_ms = milliseconds;
        cx.notify();
    }

    pub fn on_shown(
        &mut self,
        cb: impl Fn(&Entity<InfoBarState>, InfoBarPosition, &mut App) + 'static,
    ) {
        self.on_shown = Some(Rc::new(cb));
    }

    pub fn on_closed(
        &mut self,
        cb: impl Fn(&Entity<InfoBarState>, InfoBarPosition, &mut App) + 'static,
    ) {
        self.on_closed = Some(Rc::new(cb));
    }

    /// 视口回写（prepaint；变化时重排——Qt Resize/Move eventFilter 直译，
    /// animate=false 与参照一致）。
    pub(crate) fn sync_viewport(&mut self, vp: (f64, f64), cx: &mut Context<Self>) {
        let old = self.viewport.get();
        let changed = (old.0 - vp.0).abs() > 0.5 || (old.1 - vp.1).abs() > 0.5;
        if changed {
            self.viewport.set(vp);
            self.reposition_all(false, cx);
            cx.notify();
        } else if old.0 <= 0.0 {
            self.viewport.set(vp);
        }
    }

    fn find_entry(&self, id: usize) -> Option<&HostEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    fn find_entry_mut(&mut self, id: usize) -> Option<&mut HostEntry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    /// showInfoBar：建弹出条 + addInfoBar。
    pub fn show_info_bar(
        &mut self,
        severity: InfoBarSeverity,
        title: impl Into<SharedString>,
        message: impl Into<SharedString>,
        position: InfoBarPosition,
        timeout: i64,
        cx: &mut Context<Self>,
    ) -> Entity<InfoBarState> {
        let bar = cx.new(|_| {
            let mut s = InfoBarState::new_popup();
            s.severity = severity;
            s.title = title.into();
            s.message = message.into();
            s
        });
        self.add_info_bar(bar.clone(), position, timeout, cx);
        bar
    }

    /// addInfoBar：入队 + 全量重排（animate=false，参照逐字）。
    pub fn add_info_bar(
        &mut self,
        bar: Entity<InfoBarState>,
        position: InfoBarPosition,
        timeout: i64,
        cx: &mut Context<Self>,
    ) {
        let timeout_ms = info_bar_resolve_timeout(timeout, self.default_timeout_ms);
        self.seq += 1;
        let id = self.seq;
        self.entries.push(HostEntry {
            id,
            bar: bar.clone(),
            position,
            timeout_ms,
            deadline: None,
            remaining_ms: None,
            active: false,
            closing: false,
            hovering: false,
            height: Cell::new(INFO_BAR_MIN_HEIGHT),
            phase: SurfacePhase::None,
            phase_epoch: 0,
            pos: Cell::new((0.0, 0.0)),
            target: (0.0, 0.0),
        });
        let host = cx.entity();
        bar.update(cx, |s, _| {
            s.set_host_link(Some(InfoBarHostLink {
                host: host.clone(),
                entry: id,
            }));
        });
        self.reposition_all(false, cx);
        cx.notify();
    }

    /// bar 度量回写（prepaint sink）：刷新高度缓存 + 重排（snap——高度
    /// 变化伴随文本变化，滑动反而突兀；Qt 布局激活同语义）。
    pub(crate) fn entry_measured(&mut self, id: usize, bar_h: f64, cx: &mut Context<Self>) {
        let changed = match self.find_entry(id) {
            Some(e) => (e.height.get() - bar_h).abs() > 0.5,
            None => false,
        };
        if changed {
            if let Some(e) = self.find_entry_mut(id) {
                e.height.set(bar_h);
            }
            self.reposition_all(false, cx);
            cx.notify();
        }
    }

    /// 悬停暂停（QEvent::Enter：冻结剩余）/ 恢复（Leave：重启倒计时）。
    pub(crate) fn entry_hover(&mut self, id: usize, hovering: bool, cx: &mut Context<Self>) {
        enum HoverAct {
            Resume(u64),
            ResumeZero,
            None,
        }
        let act = {
            let Some(e) = self.find_entry_mut(id) else { return };
            if hovering {
                if e.hovering {
                    HoverAct::None
                } else {
                    e.hovering = true;
                    if let Some(d) = e.deadline.take() {
                        let remaining =
                            d.saturating_duration_since(Instant::now()).as_millis() as u64;
                        e.remaining_ms = Some(remaining + 1); // +1ms 补偿毫秒截断
                    }
                    HoverAct::None
                }
            } else if e.hovering {
                e.hovering = false;
                if e.closing {
                    HoverAct::None
                } else {
                    match e.remaining_ms.take() {
                        Some(0) => HoverAct::ResumeZero,
                        Some(remaining) => HoverAct::Resume(remaining),
                        None => HoverAct::None,
                    }
                }
            } else {
                HoverAct::None
            }
        };
        match act {
            HoverAct::None => {}
            HoverAct::ResumeZero => {
                self.begin_entry_close(id, cx);
            }
            HoverAct::Resume(remaining) => {
                if let Some(e) = self.find_entry_mut(id) {
                    e.deadline = Some(Instant::now() + Duration::from_millis(remaining));
                }
                // 循环可能在悬停期停机——恢复时确保在跑。
                self.ensure_tick(cx);
            }
        }
        cx.notify();
    }

    /// 开始关闭（openChanged(false) 分支直译）：冻结计时、原位淡出、
    /// 其余通知并行补位。
    pub fn begin_entry_close(&mut self, id: usize, cx: &mut Context<Self>) {
        let (bar, position) = {
            let surface_w = self.surface_width();
            let Some(e) = self.find_entry_mut(id) else { return };
            if e.closing {
                return;
            }
            // pauseTimer：冻结剩余毫秒。
            Self::pause_timer(e);
            // 冻结当前可视偏移（滑入途中淡出 → 从当前位置淡出）。
            let offset = match e.phase {
                SurfacePhase::Enter { started } => {
                    let p = (started.elapsed().as_millis() as f64
                        / INFO_BAR_ELEMENT_TRANSITION_MS.max(1) as f64)
                        .clamp(0.0, 1.0);
                    let rest = 1.0 - info_bar_element_ease(p as f32) as f64;
                    let (dx, dy) = info_bar_enter_direction(e.position);
                    let panel_w =
                        (surface_w - INFO_BAR_FLYOUT_SHADOW_BORDER * 2.0).max(0.0);
                    let panel_h = (info_bar_surface_height(e.height.get())
                        - INFO_BAR_FLYOUT_SHADOW_BORDER * 2.0)
                        .max(0.0);
                    (dx * panel_w * rest, dy * panel_h * rest)
                }
                _ => (0.0, 0.0),
            };
            let base = e.pos.get();
            e.phase_epoch = e.phase_epoch.wrapping_add(1);
            e.phase = SurfacePhase::Leave {
                offset,
                base,
                started: Instant::now(),
            };
            e.closing = true;
            (e.bar.clone(), e.position)
        };
        bar.update(cx, |s, cx| s.dismiss_popup(cx));
        // Element 在当前项淡出的同时就更新其余实例的 top/bottom。
        self.reposition_position(position, true);
        cx.notify();
        self.ensure_tick(cx);
    }

    /// removeEntry：出队 + closed 回调 + 全量重排（animate=true）。
    fn remove_entry(&mut self, id: usize, cx: &mut Context<Self>) {
        let Some(e) = self.find_entry(id) else { return };
        let (bar, position) = (e.bar.clone(), e.position);
        self.entries.retain(|e| e.id != id);
        bar.update(cx, |s, cx| s.finish_popup_close(cx));
        if let Some(cb) = self.on_closed.clone() {
            cb(&bar, position, cx);
        }
        self.reposition_all(true, cx);
        cx.notify();
        self.ensure_tick(cx);
    }

    /// dismissAll（全量/按锚点）：淡出中的跳过；未显示的直接收尾出队。
    pub fn dismiss_all(&mut self, cx: &mut Context<Self>) {
        self.dismiss_impl(None, cx);
    }

    pub fn dismiss_all_at(&mut self, position: InfoBarPosition, cx: &mut Context<Self>) {
        self.dismiss_impl(Some(position), cx);
    }

    fn dismiss_impl(&mut self, only: Option<InfoBarPosition>, cx: &mut Context<Self>) {
        let ids: Vec<usize> = self
            .entries
            .iter()
            .filter(|e| !e.closing && only.map(|p| e.position == p).unwrap_or(true))
            .map(|e| e.id)
            .collect();
        for id in ids {
            let shown = self.find_entry(id).map(|e| e.active).unwrap_or(false);
            if shown {
                self.begin_entry_close(id, cx);
            } else {
                self.remove_entry(id, cx);
            }
        }
    }

    fn surface_width(&self) -> f64 {
        let vp = self.viewport.get();
        info_bar_surface_width(self.maximum_width, vp.0, self.margin)
    }

    /// 冻结计时（pauseTimer）。
    fn pause_timer(e: &mut HostEntry) {
        if let Some(d) = e.deadline.take() {
            let remaining = d.saturating_duration_since(Instant::now()).as_millis() as u64;
            e.remaining_ms = Some(remaining);
        }
    }

    /// fitActiveEntries：同锚点按序保留放得下的，其余退回等待。
    fn fit_active_entries(&mut self, position: InfoBarPosition) {
        let vp = self.viewport.get();
        let available = (vp.1 - self.margin * 2.0).max(0.0);
        let mut used = 0.0f64;
        let mut count = 0usize;
        let mut blocked = false;
        for e in self.entries.iter_mut() {
            if e.position != position || !e.active || e.closing {
                continue;
            }
            let h = e.height.get();
            let required = (if count > 0 { self.spacing } else { 0.0 }) + h;
            if blocked || used + required > available {
                blocked = true;
                e.active = false;
                // pauseTimer + deactivateForQueue。
                Self::pause_timer(e);
                e.phase = SurfacePhase::None;
                continue;
            }
            used += required;
            count += 1;
        }
    }

    /// repositionPosition：同锚点活动条堆叠坐标（moveTo 动画）。
    fn reposition_position(&mut self, position: InfoBarPosition, animate: bool) {
        let vp = self.viewport.get();
        let width = self.surface_width();
        if width <= 0.0 {
            return;
        }
        let x = info_bar_position_x(position, width, vp.0, self.margin).max(0.0);
        let mut y = if position.is_top() { self.margin } else { vp.1 - self.margin };
        let ids: Vec<usize> = self
            .entries
            .iter()
            .filter(|e| e.position == position && e.active && !e.closing)
            .map(|e| e.id)
            .collect();
        for id in ids {
            let h = info_bar_surface_height(
                self.find_entry(id).map(|e| e.height.get()).unwrap_or(INFO_BAR_MIN_HEIGHT),
            );
            let target = if position.is_top() {
                let t = (x, y);
                y += h + self.spacing;
                t
            } else {
                y -= h;
                let t = (x, y);
                y -= self.spacing;
                t
            };
            self.move_to(id, target, animate, position);
        }
    }

    /// moveTo：同目标保留在途动画；不同目标从当前可视位重启
    /// （Qt stop + setStartValue(pos) 语义）；无动画直落。
    fn move_to(&mut self, id: usize, target: (f64, f64), animate: bool, position: InfoBarPosition) {
        let Some(e) = self.find_entry_mut(id) else { return };
        if (e.target.0 - target.0).abs() < 0.5 && (e.target.1 - target.1).abs() < 0.5 {
            return; // 在途同目标：保留当前动画，不截断补位效果。
        }
        e.target = target;
        let from = e.pos.get();
        let settled = !animate
            || ((from.0 - target.0).abs() < 0.5 && (from.1 - target.1).abs() < 0.5)
            || matches!(e.phase, SurfacePhase::None | SurfacePhase::Leave { .. });
        if settled {
            e.phase = SurfacePhase::None;
            e.pos.set(target);
            return;
        }
        let duration_ms = if position.is_top() {
            INFO_BAR_ELEMENT_POSITION_MS
        } else {
            INFO_BAR_ELEMENT_TRANSITION_MS
        };
        e.phase_epoch = e.phase_epoch.wrapping_add(1);
        e.phase = SurfacePhase::Slide {
            from,
            to: target,
            duration_ms,
        };
    }

    /// activatePending：淡出期冻结；腾位后按 FIFO 补入（入场 + 计时）。
    /// 隐藏的新项直接落到目标位（Qt：隐藏的新项会直接放到目标位置）。
    fn activate_pending(
        &mut self,
        position: InfoBarPosition,
        animate_existing: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let vp = self.viewport.get();
        let width = self.surface_width();
        let available = (vp.1 - self.margin * 2.0).max(0.0);
        if width <= 0.0 || available <= 0.0 {
            return false;
        }
        // 淡出期间只允许已有通知补位（closing 挡住补入）。
        if self.entries.iter().any(|e| e.position == position && e.closing) {
            return false;
        }
        let mut count = 0usize;
        let mut used = 0.0f64;
        for e in self.entries.iter() {
            if e.position != position || !e.active || e.closing {
                continue;
            }
            used += (if count > 0 { self.spacing } else { 0.0 }) + e.height.get();
            count += 1;
        }
        let mut activated: Vec<usize> = Vec::new();
        for e in self.entries.iter_mut() {
            if e.position != position || e.active || e.closing {
                continue;
            }
            let required = (if count > 0 { self.spacing } else { 0.0 }) + e.height.get();
            if used + required > available {
                break; // 严格 FIFO：放不下时后续继续等待。
            }
            e.active = true;
            activated.push(e.id);
            used += required;
            count += 1;
        }
        if activated.is_empty() {
            return false;
        }
        // 新项直落目标位（pos=target、无滑动相位）→ move_to 同目标早退。
        for &id in &activated {
            if let Some(e) = self.find_entry_mut(id) {
                e.pos.set(e.target);
            }
        }
        self.reposition_position(position, animate_existing);
        for id in activated {
            let Some(e) = self.find_entry_mut(id) else { continue };
            let bar = e.bar.clone();
            let position = e.position;
            e.pos.set(e.target);
            e.phase_epoch = e.phase_epoch.wrapping_add(1);
            e.phase = SurfacePhase::Enter {
                started: Instant::now(),
            };
            // startTimer（单发 QTimer）。
            if e.timeout_ms > 0 {
                e.deadline = Some(Instant::now() + Duration::from_millis(e.timeout_ms));
                e.remaining_ms = None;
            }
            let cb = self.on_shown.clone();
            bar.update(cx, |s, cx| s.set_open(true, cx));
            if let Some(cb) = cb {
                cb(&bar, position, cx);
            }
        }
        // startTimer 后需要节拍循环在跑（QTimer 激活语义）。
        self.ensure_tick(cx);
        true
    }

    /// repositionAll：六锚点 fit + activate/reposition（Qt 逐锚点顺序）。
    fn reposition_all(&mut self, animate: bool, cx: &mut Context<Self>) {
        for position in InfoBarPosition::ALL {
            self.fit_active_entries(position);
            if !self.activate_pending(position, animate, cx) {
                self.reposition_position(position, animate);
            }
        }
    }

    /// 后台节拍（QTimer 轮询近似）：到时关闭、淡出完成出队；无工作即停机。
    fn ensure_tick(&mut self, cx: &mut Context<Self>) {
        let should_run = self.entries.iter().any(|e| {
            // 悬停暂停（deadline=None、remaining 冻结）同样需要循环待命。
            (e.active && e.timeout_ms > 0)
                || e.closing
                || (!e.active && e.remaining_ms.is_some())
        });
        if should_run && !self.tick_running {
            self.tick_running = true;
            self.tick_epoch = self.tick_epoch.wrapping_add(1);
            let epoch = self.tick_epoch;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(INFO_BAR_HOST_TICK_MS))
                        .await;
                    let keep = this.update(cx, |s, cx| {
                        if !s.tick_running || s.tick_epoch != epoch {
                            return false;
                        }
                        s.tick(cx);
                        s.tick_running && s.tick_epoch == epoch
                    });
                    if !matches!(keep, Ok(true)) {
                        break;
                    }
                }
            })
            .detach();
        } else if !should_run && self.tick_running {
            self.tick_running = false;
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        // 到时 → 关闭（开始淡出）。
        let timeouts: Vec<usize> = self
            .entries
            .iter()
            .filter(|e| !e.closing && e.active && !e.hovering)
            .filter(|e| e.deadline.is_some_and(|d| now >= d))
            .map(|e| e.id)
            .collect();
        for id in timeouts {
            self.begin_entry_close(id, cx);
        }
        // 淡出完成 → 出队（finishPopupClose + removeEntry）。
        let done: Vec<usize> = self
            .entries
            .iter()
            .filter(|e| e.closing)
            .filter(|e| match e.phase {
                SurfacePhase::Leave { started, .. } => {
                    started.elapsed().as_millis() as u64 >= INFO_BAR_ELEMENT_TRANSITION_MS + 20
                }
                _ => true, // 无相位（dismissAll 直关路径）→ 立即出队
            })
            .map(|e| e.id)
            .collect();
        for id in done {
            self.remove_entry(id, cx);
        }
        self.ensure_tick(cx);
    }
}

// ---------------------------------------------------------------------------
// Host 元素（窗口坐标覆盖层；deferred(anchored) 同 menu/teachingtip）
// ---------------------------------------------------------------------------

/// 宿主元素：渲染所有 active/closing 通知的 surface（阴影 + bar）。
/// 放在窗口根层（覆盖层不拦截页面事件——anchored 独立命中链）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct InfoBarHost {
    id: ElementId,
    state: Entity<InfoBarHostState>,
}

impl InfoBarHost {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InfoBarHostState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
        }
    }
}

/// 一条 surface 的渲染参数（walk 期算好，paint 闭包零 cx 依赖）。
struct SurfaceView {
    id: usize,
    bar: Entity<InfoBarState>,
    position: InfoBarPosition,
    phase: SurfacePhase,
    phase_epoch: u64,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl RenderOnce for InfoBarHost {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let entity = self.state.clone();
        let has_entries = !entity.read(cx).entries.is_empty();
        if !has_entries {
            return div().into_any_element();
        }

        let dark = cx.dtk_is_dark();
        let (margin, spacing, maximum_width, viewport, surface_w) = {
            let st = entity.read(cx);
            let vp = st.viewport.get();
            (
                st.margin,
                st.spacing,
                st.maximum_width,
                vp,
                info_bar_surface_width(st.maximum_width, vp.0, st.margin),
            )
        };
        let vp = window.viewport_size();
        let live_vp = (f64::from(vp.width), f64::from(vp.height));
        // 首帧视口未回写时用实时值（不回写状态——render 期禁 update）。
        let vp = if viewport.0 > 0.5 { viewport } else { live_vp };
        let surface_w = if viewport.0 > 0.5 {
            surface_w
        } else {
            info_bar_surface_width(maximum_width, live_vp.0, margin)
        };

        // 逐锚点堆叠坐标（纯 walk；heights 从 Cell 读；pos 回写供
        // 补位滑动/淡出冻结取「当前可视位」）。
        let mut views: Vec<SurfaceView> = Vec::new();
        {
            let st = entity.read(cx);
            for position in InfoBarPosition::ALL {
                let list: Vec<(usize, Entity<InfoBarState>, f64)> = st
                    .entries
                    .iter()
                    .filter(|e| e.position == position && e.active && !e.closing)
                    .map(|e| (e.id, e.bar.clone(), e.height.get()))
                    .collect();
                let heights: Vec<f64> =
                    list.iter().map(|(_, _, h)| info_bar_surface_height(*h)).collect();
                let positions =
                    info_bar_stack_positions(&heights, position, vp, margin, spacing, surface_w);
                for ((id, bar, _), (x, y)) in list.into_iter().zip(positions) {
                    let e = st.entries.iter().find(|e| e.id == id);
                    let (phase, epoch) = e
                        .map(|e| (e.phase, e.phase_epoch))
                        .unwrap_or((SurfacePhase::None, 0));
                    if let Some(e) = st.entries.iter().find(|e| e.id == id) {
                        e.pos.set((x, y));
                    }
                    views.push(SurfaceView {
                        id,
                        bar,
                        position,
                        phase,
                        phase_epoch: epoch,
                        x,
                        y,
                        w: surface_w,
                        h: info_bar_surface_height(
                            st.entries
                                .iter()
                                .find(|e| e.id == id)
                                .map(|e| e.height.get())
                                .unwrap_or(INFO_BAR_MIN_HEIGHT),
                        ),
                    });
                }
            }
            // 淡出中的 surface（不在堆叠 walk 内——原位冻结）。
            for e in st.entries.iter().filter(|e| e.closing) {
                let (px_, py_) = e.pos.get();
                views.push(SurfaceView {
                    id: e.id,
                    bar: e.bar.clone(),
                    position: e.position,
                    phase: e.phase,
                    phase_epoch: e.phase_epoch,
                    x: px_,
                    y: py_,
                    w: surface_w,
                    h: info_bar_surface_height(e.height.get()),
                });
            }
        }

        // 渲染每条 surface（相位动画包装）。
        let mut surfaces: Vec<AnyElement> = Vec::with_capacity(views.len());
        for v in views {
            // 相位几何：None 静置 / Enter 方向滑入 / Slide 补位 / Leave 原位淡出。
            let base = match v.phase {
                SurfacePhase::None => (v.x, v.y),
                SurfacePhase::Enter { .. } => (v.x, v.y),
                SurfacePhase::Slide { to, .. } => to,
                SurfacePhase::Leave { base, .. } => base,
            };
            // 渲染位置写回 pos（补位滑动/淡出冻结的起点快照源）。
            let _ = &entity;
            let id_for_hover = v.id;
            let (panel_w, panel_h) = (
                (v.w - INFO_BAR_FLYOUT_SHADOW_BORDER * 2.0).max(0.0),
                (v.h - INFO_BAR_FLYOUT_SHADOW_BORDER * 2.0).max(0.0),
            );
            let dir = info_bar_enter_direction(v.position);
            let phase = v.phase;
            let (bx, by) = base;

            let measure_entity = entity.clone();
            let measure_id = v.id;
            let bar_el = InfoBar::new(
                child_id(&self.id, format!("bar-{}", v.id)),
                &v.bar,
            )
            .with_measure_sink(Rc::new(move |h, _w, _window, cx| {
                measure_entity.update(cx, |s, cx| s.entry_measured(measure_id, h, cx));
            }));

            let shadow_sev_dark = dark;
            // bar 容器 = surface 局部坐标内缩阴影边（bx/by 是 surface 自身的
            // 绝对位——首版误用窗口坐标造成双重偏移推出窗外）。
            let body = div()
                .absolute()
                .left(px(INFO_BAR_FLYOUT_SHADOW_BORDER as f32))
                .top(px(INFO_BAR_FLYOUT_SHADOW_BORDER as f32))
                .w(px(panel_w as f32))
                .h(px(panel_h as f32))
                .child(bar_el.into_any_element())
                .child(canvas(
                    move |_, _, _| (),
                    move |bounds, _, window, _| {
                        paint_flyout_shadow(window, bounds, shadow_sev_dark, 1.0);
                    },
                )
                .absolute()
                .inset_0());

            let hover_entity = entity.clone();
            let surface = div()
                .id(child_id(&self.id, format!("surface-{}", v.id)))
                .absolute()
                .left(px(bx as f32))
                .top(px(by as f32))
                .w(px(v.w as f32))
                .h(px(v.h as f32))
                .on_hover(move |entered: &bool, _window, cx| {
                    hover_entity.update(cx, |s, cx| s.entry_hover(id_for_hover, *entered, cx));
                })
                .child(body);

            // 相位动画（with_animation 驱动帧；epoch 换相重播）。
            let animated_surface = match phase {
                SurfacePhase::None => surface.into_any_element(),

                _ => {
                    let duration = phase.duration_ms(v.position);
                    surface
                        .with_animation(
                            child_id(&self.id, format!("phase-{}-{}", v.id, v.phase_epoch)),
                            Animation::new(ms(duration)),
                            move |el, tt| {
                                let e = info_bar_element_ease(tt) as f64;
                                match phase {
                                    SurfacePhase::Enter { .. } => {
                                        el.left(px((bx + dir.0 * panel_w * (1.0 - e)) as f32))
                                            .top(px((by + dir.1 * panel_h * (1.0 - e)) as f32))
                                    }
                                    SurfacePhase::Slide { from, to, .. } => {
                                        el.left(px((from.0 + (to.0 - from.0) * e) as f32))
                                            .top(px((from.1 + (to.1 - from.1) * e) as f32))
                                    }
                                    SurfacePhase::Leave { offset, .. } => {
                                        el.left(px((bx + offset.0) as f32))
                                            .top(px((by + offset.1) as f32))
                                            .opacity(((1.0 - e).max(0.0)) as f32)
                                    }
                                    SurfacePhase::None => el,
                                }
                            },
                        )
                        .into_any_element()
                }
            };
            surfaces.push(animated_surface);
        }

        // 视口同步挂 layer prepaint（resize → 重排；Qt Resize eventFilter
        // 直译，animate=false）。deferred(anchored) 窗口坐标浮出。
        let sync_entity = entity.clone();
        let layer = div()
            .on_children_prepainted(move |_child_bounds, window, cx| {
                let size = window.viewport_size();
                let vp = (f64::from(size.width), f64::from(size.height));
                sync_entity.update(cx, |s, cx| {
                    s.sync_viewport(vp, cx);
                });
            })
            .id(child_id(&self.id, "layer"))
            .relative()
            .w(px(vp.0 as f32))
            .h(px(vp.1 as f32))
            .children(surfaces);

        div()
            .child(
                deferred(
                    anchored()
                        .position(point(px(0.), px(0.)))
                        .anchor(Anchor::TopLeft)
                        .child(layer),
                )
                .with_priority(INFO_BAR_POPUP_PRIORITY),
            )
            .into_any_element()
    }
}

// ---------------------------------------------------------------------------
// 单测（纯函数锚点；测试名与被测纯函数错开——glob 遮蔽判例 T25）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const HL: DtkColor = DtkColor::rgb(0.0, 0.0, 0.0); // Highlight 占位（非 Informational 用例）

    fn rgb8(c: &DtkColor) -> (u8, u8, u8) {
        (
            (c.r * 255.0).round() as u8,
            (c.g * 255.0).round() as u8,
            (c.b * 255.0).round() as u8,
        )
    }

    #[test]
    fn severity_colors_literal() {
        // 亮色表：(15,123,15) / (157,93,0) / (196,43,28)。
        assert_eq!(rgb8(&info_bar_severity_color(InfoBarSeverity::Success, false, HL)), (15, 123, 15));
        assert_eq!(rgb8(&info_bar_severity_color(InfoBarSeverity::Warning, false, HL)), (157, 93, 0));
        assert_eq!(rgb8(&info_bar_severity_color(InfoBarSeverity::Error, false, HL)), (196, 43, 28));
        // 暗色表：(108,203,95) / (252,225,0) / (255,153,164)。
        assert_eq!(rgb8(&info_bar_severity_color(InfoBarSeverity::Success, true, HL)), (108, 203, 95));
        assert_eq!(rgb8(&info_bar_severity_color(InfoBarSeverity::Warning, true, HL)), (252, 225, 0));
        assert_eq!(rgb8(&info_bar_severity_color(InfoBarSeverity::Error, true, HL)), (255, 153, 164));
        // Informational = Highlight 原色。
        let hl = DtkColor::rgb(0.1, 0.2, 0.3);
        let got = info_bar_severity_color(InfoBarSeverity::Informational, false, hl);
        assert_eq!(rgb8(&got), rgb8(&hl));
    }

    #[test]
    fn severity_backgrounds_literal() {
        assert_eq!(rgb8(&info_bar_severity_background(InfoBarSeverity::Success, false)), (223, 246, 221));
        assert_eq!(rgb8(&info_bar_severity_background(InfoBarSeverity::Warning, false)), (255, 244, 206));
        assert_eq!(rgb8(&info_bar_severity_background(InfoBarSeverity::Error, false)), (253, 231, 233));
        assert_eq!(rgb8(&info_bar_severity_background(InfoBarSeverity::Success, true)), (57, 61, 27));
        assert_eq!(rgb8(&info_bar_severity_background(InfoBarSeverity::Warning, true)), (67, 53, 25));
        assert_eq!(rgb8(&info_bar_severity_background(InfoBarSeverity::Error, true)), (68, 39, 38));
        // Informational 半透明：亮 α128、暗白 α8。
        let light = info_bar_severity_background(InfoBarSeverity::Informational, false);
        let dark = info_bar_severity_background(InfoBarSeverity::Informational, true);
        assert_eq!(rgb8(&light), (246, 246, 246));
        assert!((light.a - 128.0 / 255.0).abs() < 1e-9);
        assert_eq!(rgb8(&dark), (255, 255, 255));
        assert!((dark.a - 8.0 / 255.0).abs() < 1e-9);
    }

    #[test]
    fn popup_info_background_solid() {
        assert_eq!(rgb8(&info_bar_popup_info_background(false)), (247, 247, 247));
        assert_eq!(rgb8(&info_bar_popup_info_background(true)), (46, 46, 46));
    }

    #[test]
    fn inverse_text_threshold() {
        // 白底（亮度 1.0 > 0.58）→ 黑字；暗底 → 白字。
        assert!(!info_bar_inverse_text_is_white(&DtkColor::rgb(1.0, 1.0, 1.0)));
        assert!(info_bar_inverse_text_is_white(&DtkColor::rgb(0.1, 0.1, 0.1)));
        // 阈值边界：亮度恰 0.58 → 白（> 判定）。
        let edge = DtkColor::rgb(0.58, 0.58, 0.58);
        assert!(info_bar_inverse_text_is_white(&edge));
        // 警告亮底 (157,93,0)：亮度 ≈ 0.42 → 白字（check 图标前景）。
        assert!(info_bar_inverse_text_is_white(&info_bar_severity_color(InfoBarSeverity::Warning, false, HL)));
    }

    #[test]
    fn border_alpha_quirk() {
        let mid = DtkColor::rgb(0.5, 0.5, 0.5);
        let light = info_bar_border_color(&mid, false);
        let dark = info_bar_border_color(&mid, true);
        assert!((light.a - 88.0 / 255.0).abs() < 1e-9);
        assert!((dark.a - 150.0 / 255.0).abs() < 1e-9);
        assert_eq!((light.r, light.g, light.b), (0.5, 0.5, 0.5));
    }

    #[test]
    fn natural_width_leading_rules() {
        // 单条目无前导。
        assert_eq!(info_bar_natural_width(100.0, 50.0, 96.0, true, false, false), 100.0);
        // 标题+消息：+12。
        assert_eq!(info_bar_natural_width(100.0, 50.0, 0.0, true, true, false), 162.0);
        // 标题+消息+动作：+12+16。
        assert_eq!(info_bar_natural_width(100.0, 50.0, 96.0, true, true, true), 274.0);
        // 无标题：消息为首条（无前导）+动作 16。
        assert_eq!(info_bar_natural_width(100.0, 50.0, 96.0, false, true, true), 162.0);
    }

    #[test]
    fn use_horizontal_exact() {
        // 恰好相等 ⇒ 横排（>=）。
        assert!(info_bar_use_horizontal(274.0, 274.0));
        assert!(!info_bar_use_horizontal(273.9, 274.0));
    }

    #[test]
    fn horizontal_height_min() {
        // 无条目 → 最小高 48。
        assert_eq!(info_bar_horizontal_height(0.0, 0.0, 0.0, false, false, false), 48.0);
        // 各条目取 max(顶距+高)，再钳 48。
        assert_eq!(info_bar_horizontal_height(20.0, 18.0, 28.0, true, true, true), 48.0);
        assert_eq!(info_bar_horizontal_height(40.0, 18.0, 28.0, true, true, true), 54.0);
        // 动作顶 8 + 28 = 36 < 48；标题顶 14 + 40 = 54。
    }

    #[test]
    fn vertical_height_paddings() {
        // 14 + title 20 + 4 + msg 18 + 12 + act 28 + 18 = 114。
        assert_eq!(info_bar_vertical_height(20.0, 18.0, 28.0, true, true, true), 114.0);
        // 只有消息：14 + 18 + 18 = 50。
        assert_eq!(info_bar_vertical_height(0.0, 18.0, 0.0, false, true, false), 50.0);
        // 无可见条目 → 48。
        assert_eq!(info_bar_vertical_height(0.0, 0.0, 0.0, false, false, false), 48.0);
    }

    #[test]
    fn element_ease_endpoints_and_monotonic() {
        assert_eq!(info_bar_element_ease(0.0), 0.0);
        assert_eq!(info_bar_element_ease(1.0), 1.0);
        assert!((info_bar_element_ease(-0.5) - 0.0).abs() < 1e-6);
        assert!((info_bar_element_ease(1.5) - 1.0).abs() < 1e-6);
        let mut prev = 0.0f32;
        for i in 1..=100 {
            let t = i as f32 / 100.0;
            let v = info_bar_element_ease(t);
            assert!(v >= prev, "non-monotonic at t={t}");
            assert!((0.0..=1.0).contains(&v));
            prev = v;
        }
        // y2=1 强拉：x=0.25 处 y≈0.41（前段缓、中段加速的 ease-out 形）。
        assert!(info_bar_element_ease(0.25) > 0.25);
    }

    #[test]
    fn enter_directions_six() {
        assert_eq!(info_bar_enter_direction(InfoBarPosition::TopLeft), (-1.0, 0.0));
        assert_eq!(info_bar_enter_direction(InfoBarPosition::BottomLeft), (-1.0, 0.0));
        assert_eq!(info_bar_enter_direction(InfoBarPosition::TopRight), (1.0, 0.0));
        assert_eq!(info_bar_enter_direction(InfoBarPosition::BottomRight), (1.0, 0.0));
        assert_eq!(info_bar_enter_direction(InfoBarPosition::Top), (0.0, -1.0));
        assert_eq!(info_bar_enter_direction(InfoBarPosition::Bottom), (0.0, 1.0));
        // 顶排判定。
        assert!(InfoBarPosition::TopLeft.is_top());
        assert!(InfoBarPosition::Top.is_top());
        assert!(InfoBarPosition::TopRight.is_top());
        assert!(!InfoBarPosition::BottomLeft.is_top());
        assert!(!InfoBarPosition::Bottom.is_top());
        assert!(!InfoBarPosition::BottomRight.is_top());
    }

    #[test]
    fn surface_width_clamps() {
        // min(360, target−48)。
        assert_eq!(info_bar_surface_width(360.0, 800.0, 24.0), 360.0);
        assert_eq!(info_bar_surface_width(360.0, 300.0, 24.0), 252.0);
        // target 太窄 → 0（隐藏）。
        assert_eq!(info_bar_surface_width(360.0, 40.0, 24.0), 0.0);
        assert_eq!(info_bar_surface_width(360.0, 0.0, 24.0), 0.0);
    }

    #[test]
    fn surface_height_shadow_border() {
        assert_eq!(info_bar_surface_height(48.0), 60.0);
        assert_eq!(info_bar_surface_height(160.0), 172.0);
    }

    #[test]
    fn position_x_center_right_left() {
        let w = 360.0;
        assert_eq!(info_bar_position_x(InfoBarPosition::Top, w, 800.0, 24.0), 220.0);
        assert_eq!(info_bar_position_x(InfoBarPosition::TopRight, w, 800.0, 24.0), 416.0);
        assert_eq!(info_bar_position_x(InfoBarPosition::TopLeft, w, 800.0, 24.0), 24.0);
        assert_eq!(info_bar_position_x(InfoBarPosition::Bottom, w, 800.0, 24.0), 220.0);
    }

    #[test]
    fn stack_top_and_bottom() {
        // 顶排：y = 24, 24+60+8, ...（h=60 含阴影边）。
        let top = info_bar_stack_positions(&[60.0, 60.0], InfoBarPosition::Top, (800.0, 600.0), 24.0, 8.0, 360.0);
        assert_eq!(top[0], (220.0, 24.0));
        assert_eq!(top[1], (220.0, 92.0));
        // 底排：y1 = 600−24−60 = 516；y2 = 516−8−60 = 448。
        let bottom = info_bar_stack_positions(&[60.0, 60.0], InfoBarPosition::BottomRight, (800.0, 600.0), 24.0, 8.0, 360.0);
        assert_eq!(bottom[0], (416.0, 516.0));
        assert_eq!(bottom[1], (416.0, 448.0));
    }

    #[test]
    fn fifo_fit_count_blocks() {
        // 可用 200，间距 8：60 → 1 条（60+8+60=128 ≤ 200? 2 条 128 ≤ 200 →
        // 3 条 196 ≤ 200 → 3；第 4 条 264 > 200 → 3）。
        assert_eq!(info_bar_fit_count(&[60.0; 4], 200.0, 8.0), 3);
        // 首条就放不下 → 0。
        assert_eq!(info_bar_fit_count(&[60.0], 50.0, 8.0), 0);
        // 可用 0 → 0。
        assert_eq!(info_bar_fit_count(&[60.0], 0.0, 8.0), 0);
    }

    #[test]
    fn pause_remaining_math() {
        assert_eq!(info_bar_pause_remaining(4500, 1000), 3500);
        assert_eq!(info_bar_pause_remaining(1000, 2000), 0);
        assert_eq!(info_bar_pause_remaining(0, 0), 0);
    }

    #[test]
    fn resolve_timeout_rules() {
        // -1 → 缺省。
        assert_eq!(info_bar_resolve_timeout(-1, 4500), 4500);
        // 任何负值 = 用缺省（参照 timeout<0 分支逐字）。
        assert_eq!(info_bar_resolve_timeout(-5, 4500), 4500);
        assert_eq!(info_bar_resolve_timeout(0, 4500), 0);
        assert_eq!(info_bar_resolve_timeout(8000, 4500), 8000);
    }

    #[test]
    fn accessible_text_combinations() {
        let mut s = InfoBarState::new();
        assert_eq!(s.accessible_text(), "");
        s.title = "标题".into();
        assert_eq!(s.accessible_text(), "标题");
        s.message = "正文".into();
        assert_eq!(s.accessible_text(), "标题. 正文");
        s.title = "".into();
        assert_eq!(s.accessible_text(), "正文");
    }

    #[test]
    fn shadow_constants_match_reference() {
        // FluShadow elevation 5 / 可见 4 环 / 阴影边 6。
        assert_eq!(INFO_BAR_FLYOUT_SHADOW_BORDER, 6.0);
        // 环 α = 1%×(5−level+1) ∈ {5,4,3,2}%。
        let alphas: Vec<f64> = (1u32..=4).map(|l| 0.01 * f64::from(5 - l + 1)).collect();
        assert_eq!(alphas, vec![0.05, 0.04, 0.03, 0.02]);
        // extent = 6×level/4 ∈ {1.5, 3, 4.5, 6}。
        let extents: Vec<f64> = (1u32..=4)
            .map(|l| INFO_BAR_FLYOUT_SHADOW_BORDER * f64::from(l) / 4.0)
            .collect();
        assert_eq!(extents, vec![1.5, 3.0, 4.5, 6.0]);
    }

    #[test]
    fn default_constants() {
        assert_eq!(INFO_BAR_HOST_MARGIN, 24.0);
        assert_eq!(INFO_BAR_HOST_SPACING, 8.0);
        assert_eq!(INFO_BAR_HOST_MAXIMUM_WIDTH, 360.0);
        assert_eq!(INFO_BAR_HOST_MINIMUM_WIDTH, 160.0);
        assert_eq!(INFO_BAR_HOST_DEFAULT_TIMEOUT_MS, 4500);
        assert_eq!(INFO_BAR_ELEMENT_TRANSITION_MS, 300);
        assert_eq!(INFO_BAR_ELEMENT_POSITION_MS, 400);
        assert_eq!(INFO_BAR_ANIMATION_MS, 167);
        assert_eq!(INFO_BAR_POPUP_MAX_HEIGHT, 160.0);
        assert_eq!(INFO_BAR_MIN_HEIGHT, 48.0);
        assert_eq!(INFO_BAR_CLOSE_PEN, 1.35);
        assert_eq!(INFO_BAR_POPUP_MESSAGE_MAX_LINES, 3);
    }
}
