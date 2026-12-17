//! 时间轴 Timeline（T29/B13）——FluentUI3Style `ExTimeline` 的 GPUI 移植
//! （水平/垂直、单侧/交错布局、六种状态节点 + Current 呼吸动画）。
//!
//! 真值来源（FluentUIStyle master @ 616cb092，只读克隆
//! `~/.cache/FluentUIStyle-investigate/`）：
//! - **控件本体**（`ExWidgets/media/extimeline.{h,cpp}`，QListView +
//!   自绘 delegate——fluentui3style.cpp 零 Timeline 覆写，源码即真值，
//!   无探针）：常量 TextGap 4 / AxisGap 12 / MinimumEventHeight 44；
//!   事件六状态 Normal/Completed/Current/Pending/Warning/Error +
//!   Placement Automatic/LeftSide/RightSide；布局 LayoutMode
//!   ContentOnRight/ContentOnLeft/Alternating/AlternatingReverse（水平
//!   模式左/右映射为下/上）；属性钳制（timestampWidth 32..400、
//!   nodeSize 6..64、itemSpacing 0..160、horizontalItemWidth 120..640、
//!   contentPadding 0..160、字号 0..96、lineWidth 0.5..24 有限值、
//!   animationDuration 200..10000）；sizeHint 垂直 640×420 / 水平
//!   720×280。
//! - **垂直 delegate paint**（逐式直译）：主体顶 = max(4, spacing×0.25)、
//!   节点中心 = 顶 + max(标题行高, nodeSize)/2；轴位（isTimestampVisible
//!   ? timestampWidth : 0 计入）= ContentOnRight 左+列+AxisGap+半径 /
//!   ContentOnLeft 对称 / 交错 = 居中；行高亮 = Highlight α18 圆角 6
//!   （内缩 2/1/2/2；Selected α34 在构造器 NoSelection 下不可达，不在
//!   模型）；轨道 = 不透明混合色（Base↔Text 0.22 / Disabled 0.12，逐
//!   通道 qRound）线宽 lineWidth FlatCap；标题/时间盒高 = 标题行高
//!   VCenter，描述顶 = 标题底 + TextGap 折行；交错时间盒钳
//!   timestampWidth 且朝轴线贴边；标题右/左对齐随内容侧。
//! - **水平 delegate paint**：verticalPadding = min(pad, (h−node)/2)、
//!   轴 Y = 非交错：内容下侧 top+时间行高+AxisGap+半径（上侧对称）、
//!   交错 = 居中钳制；内容区宽 = 全宽 − 2pad 恒定（居中对齐，跨轴）、
//!   内容底锚（上侧）/顶锚（下侧）；时间盒宽 = min(全宽−2pad,
//!   timestampWidth) 居中于节点 X、贴轴间隙；轨道横向贯通整项宽。
//! - **节点**（drawNode）：Current 呼吸环（半径 r+2+6p、笔宽 1.5、
//!   α round(105×(1−p))，仅 animationEnabled）；形状 = Normal 4px 描边
//!   + Base 内盘 / Pending 2px / 其余实心 1px 笔（adjustedRadius =
//!   r − w/2）；符号笔宽 max(1.2, n×0.11) RoundCap/RoundJoin：Completed
//!   对勾（−0.42r,0 → −0.10r,0.30r → 0.46r,−0.34r）、Error 双对角
//!   （±0.30r）、Warning 竖线（−0.36r..+0.10r）+ 笔宽圆点（+0.36r）；
//!   符号色 = 描边态取节点色、实心态取白。
//! - **呼吸动画**（QVariantAnimation loop −1 + InOutSine + 缺省
//!   1400ms；updateAnimationState：animationEnabled && 可见 && enabled
//!   && 有 Current 节点）：gpui 侧并入 [`TimelineState`] 后台 tick
//!   （Instant 相位 + 逐帧 notify，audio_meter/timerdial 同口径；停机
//!   = progress 归零不耗帧）。
//!
//! 简化在案（有意偏差/口径）：
//! - `icon` 属性不建模（ExFontIcon 字体资产，项目范围排除；符号恒用
//!   状态默认图形，调用方用 `color`/标题表达差异）。
//! - 事件为纯数据（Qt ExTimelineEvent QObject + itemChanged 信号 →
//!   调用方直接改 [`TimelineState::events`] + `set_event_status`）；
//!   eventActivated（双击/回车）不建模，仅 eventClicked。
//! - Qt 文本度量（QFontMetricsF）与 crate 字形度量天然差：布局语义
//!   （区宽/间隙/钳制）逐式直译，行高按 shape_line 实测；右对齐折行
//!   描述的行内对齐走 TextAlign。
//! - 水平 verticalPadding = min(pad, (h−node)/2) 的退化分支（h <
//!   node+2pad）不建模，恒用 contentPadding（正常高度下等价）；轴 Y
//!   钳制由 flex 布局自然承担。
//! - NoSelection（构造器缺省且从不更改）→ 无选中态；禁用 = 元素
//!   disabled 标志（组查询换色 + 停呼吸 + 不发点击），呼吸循环不感知
//!   可见性（T25 口径：状态实体不知可见性）。
//! - reduce_motion：呼吸环为无限循环动画无终态、无系统级查询 API——
//!   `set_animation_enabled(false)` 即静息（环消失），tick 停机不耗帧。
//! - 信号 → Entity observe；`animationDuration` 中途更改重置相位
//!   （Qt 循环续跑，相位差在案）；Qt 全部时间格式符只覆盖常用令牌
//!   （yyyy MM dd HH mm ss）。

use std::rc::Rc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike, Local, Timelike};

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, ElementId, Entity, FontWeight, Hsla, PathBuilder, Pixels, RenderOnce,
    SharedString, TextAlign, Window, canvas, div, hsla, point, px,
};

use theme::ActiveDtkTheme as _;
use theme::color::DtkColor;
use theme::font::DtkThemeFontExt as _;
use theme::palette::{ColorGroup, Role};

use crate::a11y::{self, A11yExt as _};
use crate::buttons::child_id;

// ---------------------------------------------------------------------------
// 常量（extimeline.cpp 字面值；纯常量即单测锚点）
// ---------------------------------------------------------------------------

/// 文本与描述间距（`TextGap`）。
pub const TIMELINE_TEXT_GAP: f64 = 4.0;
/// 内容与轴线间隙（`AxisGap`）。
pub const TIMELINE_AXIS_GAP: f64 = 12.0;
/// 事件主体最小高（`MinimumEventHeight`）。
pub const TIMELINE_MIN_EVENT_HEIGHT: f64 = 44.0;
/// 缺省时间列宽（`timestampWidth`，钳 32..400）。
pub const TIMELINE_TS_WIDTH: f64 = 116.0;
/// 缺省节点直径（`nodeSize`，钳 6..64）。
pub const TIMELINE_NODE_SIZE: f64 = 14.0;
/// 缺省线宽（`lineWidth`，钳 0.5..24）。
pub const TIMELINE_LINE_WIDTH: f64 = 2.0;
/// 缺省事件间距（`itemSpacing`，钳 0..160）。
pub const TIMELINE_ITEM_SPACING: f64 = 18.0;
/// 缺省水平事件宽（`horizontalItemWidth`，钳 120..640）。
pub const TIMELINE_HORIZONTAL_ITEM_WIDTH: f64 = 240.0;
/// 缺省内容边距（`contentPadding`，钳 0..160）。
pub const TIMELINE_CONTENT_PADDING: f64 = 12.0;
/// 缺省呼吸时长毫秒（`animationDuration`，钳 200..10000）。
pub const TIMELINE_ANIMATION_DURATION_MS: i64 = 1400;
/// 缺省时间戳格式（`timestampFormat`）。
pub const TIMELINE_TS_FORMAT: &str = "yyyy-MM-dd HH:mm";
/// sizeHint 垂直（640×420）。
pub const TIMELINE_SIZE_VERTICAL: (f64, f64) = (640.0, 420.0);
/// sizeHint 水平（720×280）。
pub const TIMELINE_SIZE_HORIZONTAL: (f64, f64) = (720.0, 280.0);
/// 控件正文字号（Qt 控件字体 ≈14px，T23/T25 口径）。
pub const TIMELINE_BASE_FONT_SIZE: f64 = 14.0;
/// 描述/时间字号相对正文的减量（`font.pixelSize() − 1`，下限 9）。
pub const TIMELINE_SECONDARY_FONT_DELTA: f64 = 1.0;
/// 轨道混合量（defaultRailColor；Disabled 0.12）。
pub const TIMELINE_RAIL_BLEND: f64 = 0.22;
/// 轨道混合量（Disabled 组）。
pub const TIMELINE_RAIL_BLEND_DISABLED: f64 = 0.12;
/// 呼吸环基础 α（`qRound(105 × (1 − p))`）。
pub const TIMELINE_PULSE_ALPHA: f64 = 105.0;
/// 呼吸环基础外扩（`radius + 2.0`）。
pub const TIMELINE_PULSE_INSET: f64 = 2.0;
/// 呼吸环最大增幅（`progress × 6.0`）。
pub const TIMELINE_PULSE_SPREAD: f64 = 6.0;
/// 呼吸环笔宽（1.5）。
pub const TIMELINE_PULSE_PEN_WIDTH: f64 = 1.5;
/// 行高亮 α（hover 18；Selected 34 在 NoSelection 下不可达）。
pub const TIMELINE_HOVER_ALPHA: f64 = 18.0 / 255.0;
/// 行高亮圆角（6）。
pub const TIMELINE_HOVER_RADIUS: f64 = 6.0;
/// 描述文字 α（Disabled 组 100）。
pub const TIMELINE_DESC_ALPHA: f64 = 170.0 / 255.0;
/// 描述文字 α（Disabled 组）。
pub const TIMELINE_DESC_ALPHA_DISABLED: f64 = 100.0 / 255.0;
/// 时间文字 α（Disabled 组 90）。
pub const TIMELINE_TS_ALPHA: f64 = 150.0 / 255.0;
/// 时间文字 α（Disabled 组）。
pub const TIMELINE_TS_ALPHA_DISABLED: f64 = 90.0 / 255.0;
/// Completed 字面色（#107C10）。
pub const TIMELINE_COLOR_COMPLETED: DtkColor =
    DtkColor::rgb(16.0 / 255.0, 124.0 / 255.0, 16.0 / 255.0);
/// Warning 字面色（#F2A900）。
pub const TIMELINE_COLOR_WARNING: DtkColor = DtkColor::rgb(242.0 / 255.0, 169.0 / 255.0, 0.0);
/// Error 字面色（#D13438）。
pub const TIMELINE_COLOR_ERROR: DtkColor = DtkColor::rgb(209.0 / 255.0, 52.0 / 255.0, 56.0 / 255.0);
/// 呼吸 tick 节拍（QVariantAnimation 逐帧视口刷新 ≈60fps）。
pub const TIMELINE_PULSE_TICK_MS: u64 = 16;

// ---------------------------------------------------------------------------
// 枚举（ExTimelineEvent / ExTimeline 的 Q_ENUM）
// ---------------------------------------------------------------------------

/// 事件状态（`ExTimelineEvent::Status`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineStatus {
    Normal,
    Completed,
    Current,
    Pending,
    Warning,
    Error,
}

/// 交错布局下单事件内容位置（`ExTimelineEvent::Placement`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelinePlacement {
    Automatic,
    LeftSide,
    RightSide,
}

/// 事件内容相对轴线的位置（`ExTimeline::LayoutMode`；水平模式右/左 =
/// 下/上）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineLayoutMode {
    ContentOnRight,
    ContentOnLeft,
    Alternating,
    AlternatingReverse,
}

/// 时间轴方向（`Qt::Orientation`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineOrientation {
    Vertical,
    Horizontal,
}

// ---------------------------------------------------------------------------
// 纯函数（绘制/布局真值，单测锚点）
// ---------------------------------------------------------------------------

/// 各属性 setter 的钳制（`EX_TIMELINE_INT_SETTER` qBound 宏展开）。
pub fn timeline_clamp_timestamp_width(v: f64) -> f64 {
    v.clamp(32.0, 400.0)
}
/// 节点直径钳制（6..64）。
pub fn timeline_clamp_node_size(v: f64) -> f64 {
    v.clamp(6.0, 64.0)
}
/// 事件间距钳制（0..160）。
pub fn timeline_clamp_item_spacing(v: f64) -> f64 {
    v.clamp(0.0, 160.0)
}
/// 水平事件宽钳制（120..640）。
pub fn timeline_clamp_horizontal_item_width(v: f64) -> f64 {
    v.clamp(120.0, 640.0)
}
/// 内容边距钳制（0..160）。
pub fn timeline_clamp_content_padding(v: f64) -> f64 {
    v.clamp(0.0, 160.0)
}
/// 字号钳制（0..96；0 = 自动）。
pub fn timeline_clamp_font_pixel_size(v: f64) -> f64 {
    v.clamp(0.0, 96.0)
}
/// 呼吸时长钳制（200..10000ms）。
pub fn timeline_clamp_animation_duration(v: i64) -> i64 {
    v.clamp(200, 10000)
}
/// 线宽钳制（`setLineWidth`：非有限忽略 + 0.5..24）。
pub fn timeline_clamp_line_width(v: f64) -> Option<f64> {
    if !v.is_finite() {
        return None;
    }
    Some(v.clamp(0.5, 24.0))
}

/// 事件主体顶部留白（`qMax(4.0, itemSpacing × 0.25)`）。
pub fn timeline_top_padding(item_spacing: f64) -> f64 {
    (item_spacing * 0.25).max(4.0)
}

/// `isContentOnRight`（垂直：内容在右；水平：内容在下）。
///
/// `row` 为**可视**行号（Qt delegate `index.row()`）；交错模式下事件
/// 显式 Placement 覆盖行奇偶。
pub fn timeline_is_content_right(
    placement: TimelinePlacement,
    mode: TimelineLayoutMode,
    row: usize,
) -> bool {
    let alternating = matches!(
        mode,
        TimelineLayoutMode::Alternating | TimelineLayoutMode::AlternatingReverse
    );
    if alternating && placement == TimelinePlacement::LeftSide {
        return false;
    }
    if alternating && placement == TimelinePlacement::RightSide {
        return true;
    }
    match mode {
        TimelineLayoutMode::ContentOnLeft => false,
        TimelineLayoutMode::Alternating => row % 2 == 0,
        TimelineLayoutMode::AlternatingReverse => row % 2 != 0,
        TimelineLayoutMode::ContentOnRight => true,
    }
}

/// 逐通道 `qRound(bg×(1−a) + fg×a)` 的不透明混合（`blendedColor`）。
pub fn timeline_blend(background: DtkColor, foreground: DtkColor, amount: f64) -> DtkColor {
    let a = amount.clamp(0.0, 1.0);
    let mix = |b: f64, f: f64| ((b * (1.0 - a) + f * a) * 255.0).round() / 255.0;
    DtkColor {
        r: mix(background.r, foreground.r),
        g: mix(background.g, foreground.g),
        b: mix(background.b, foreground.b),
        a: 1.0,
    }
}

/// `defaultRailColor`：混合（Base, Text, 0.22；Disabled 0.12）。
pub fn timeline_rail_color(base: DtkColor, text: DtkColor, disabled: bool) -> DtkColor {
    timeline_blend(
        base,
        text,
        if disabled {
            TIMELINE_RAIL_BLEND_DISABLED
        } else {
            TIMELINE_RAIL_BLEND
        },
    )
}

/// `resolvedEventColor`：自定义色仅非禁用生效 → Disabled 组一律
/// Disabled accent → Completed/Pending/Warning/Error 字面 → 其余 accent。
pub fn timeline_resolved_event_color(
    custom: Option<DtkColor>,
    status: TimelineStatus,
    rail: DtkColor,
    accent: DtkColor,
    disabled_accent: DtkColor,
    disabled: bool,
) -> DtkColor {
    if !disabled && custom.is_some() {
        return custom.unwrap();
    }
    if disabled {
        return disabled_accent;
    }
    match status {
        TimelineStatus::Completed => TIMELINE_COLOR_COMPLETED,
        TimelineStatus::Pending => rail,
        TimelineStatus::Warning => TIMELINE_COLOR_WARNING,
        TimelineStatus::Error => TIMELINE_COLOR_ERROR,
        TimelineStatus::Current | TimelineStatus::Normal => accent,
    }
}

/// InOutSine 缓动（`QEasingCurve::InOutSine`：−(cos(πt) − 1) / 2）。
pub fn timeline_pulse_ease(t: f64) -> f64 {
    -((std::f64::consts::PI * t.clamp(0.0, 1.0)).cos() - 1.0) / 2.0
}

/// 呼吸环 α（`qRound(105 × (1 − p))` → 0..255）。
pub fn timeline_pulse_alpha(p: f64) -> u8 {
    ((TIMELINE_PULSE_ALPHA * (1.0 - p.clamp(0.0, 1.0))).round() as i64).clamp(0, 255) as u8
}

/// 呼吸环半径（`radius + 2.0 + progress × 6.0`）。
pub fn timeline_pulse_radius(radius: f64, p: f64) -> f64 {
    radius + TIMELINE_PULSE_INSET + TIMELINE_PULSE_SPREAD * p.clamp(0.0, 1.0)
}

/// 节点符号笔宽（`qMax(1.2, nodeSize × 0.11)`）。
pub fn timeline_symbol_pen_width(node_size: f64) -> f64 {
    (node_size * 0.11).max(1.2)
}

/// 节点形状参数（`drawNode`）：`(描边宽, adjustedRadius)`；
/// Normal 4px / Pending 2px / 其余实心 1px，`adjustedRadius = r − w/2`。
pub fn timeline_node_outline(status: TimelineStatus, radius: f64) -> (f64, f64) {
    match status {
        TimelineStatus::Normal => (4.0, (radius - 2.0).max(0.0)),
        TimelineStatus::Pending => (2.0, (radius - 1.0).max(0.0)),
        _ => (1.0, (radius - 0.5).max(0.0)),
    }
}

/// `formattedTimestamp`：timeText 非空优先，否则 timestamp 按格式串
/// （timestamp 无效 = 空串）。
pub fn timeline_event_time_text(
    time_text: Option<&str>,
    timestamp: Option<&DateTime<Local>>,
    format: &str,
) -> String {
    if let Some(custom) = time_text.filter(|s| !s.is_empty()) {
        return custom.to_string();
    }
    timestamp
        .map(|t| timeline_format_timestamp(t, format))
        .unwrap_or_default()
}

/// Qt 时间格式串的常用令牌替换（yyyy MM dd HH mm ss；Qt 全部格式符
/// 与引号字面不覆盖，在案）。
pub fn timeline_format_timestamp(t: &DateTime<Local>, format: &str) -> String {
    let mut out = String::with_capacity(format.len());
    let mut rest = format;
    while !rest.is_empty() {
        let mut matched = false;
        for (token, width, value) in [
            ("yyyy", 4, t.year()),
            ("MM", 2, t.month() as i32),
            ("dd", 2, t.day() as i32),
            ("HH", 2, t.hour() as i32),
            ("mm", 2, t.minute() as i32),
            ("ss", 2, t.second() as i32),
        ] {
            if let Some(tail) = rest.strip_prefix(token) {
                out.push_str(&format!("{:0width$}", value, width = width));
                rest = tail;
                matched = true;
                break;
            }
        }
        if !matched {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 事件（ExTimelineEvent → 纯数据；itemChanged = 调用方直接改 Vec）
// ---------------------------------------------------------------------------

/// 时间轴事件（`ExTimelineEvent` 语义直译）。
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineEvent {
    /// 事件发生时间（缺省无效 = 不显示时间）。
    pub timestamp: Option<DateTime<Local>>,
    /// 自定义时间文本，非空时优先于 timestamp。
    pub time_text: Option<SharedString>,
    /// 事件标题。
    pub title: SharedString,
    /// 补充描述。
    pub description: SharedString,
    /// 状态（决定默认节点颜色和图形）。
    pub status: TimelineStatus,
    /// 自定义节点颜色（None = 按 status 自动；Disabled 组不生效）。
    pub color: Option<DtkColor>,
    /// 交错布局下的内容位置（水平轴中左/右 = 上/下）。
    pub placement: TimelinePlacement,
}

impl TimelineEvent {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            timestamp: None,
            time_text: None,
            title: title.into(),
            description: SharedString::from(""),
            status: TimelineStatus::Normal,
            color: None,
            placement: TimelinePlacement::Automatic,
        }
    }

    pub fn with_timestamp(mut self, timestamp: DateTime<Local>) -> Self {
        self.timestamp = Some(timestamp);
        self
    }

    pub fn with_time_text(mut self, text: impl Into<SharedString>) -> Self {
        self.time_text = Some(text.into());
        self
    }

    pub fn with_description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = description.into();
        self
    }

    pub fn with_status(mut self, status: TimelineStatus) -> Self {
        self.status = status;
        self
    }

    pub fn with_color(mut self, color: DtkColor) -> Self {
        self.color = Some(color);
        self
    }

    pub fn with_placement(mut self, placement: TimelinePlacement) -> Self {
        self.placement = placement;
        self
    }
}

// ---------------------------------------------------------------------------
// 状态实体（属性 + 事件表 + 呼吸 tick 循环）
// ---------------------------------------------------------------------------

/// 时间轴状态（`ExTimeline` 属性 + 事件表 + 呼吸动画引擎）。
///
/// 呼吸循环 = `updateAnimationState` 语义：`animation_enabled && 有
/// Current 节点` 才运转（enabled/visible 门控在元素侧，T25 口径）；
/// 停机即 progress 归零、不耗帧。
pub struct TimelineState {
    /// 事件表（源顺序；`reverse` 只影响显示顺序）。
    pub events: Vec<TimelineEvent>,
    /// 时间轴方向（缺省垂直）。
    pub orientation: TimelineOrientation,
    /// 布局模式（缺省 ContentOnRight）。
    pub layout_mode: TimelineLayoutMode,
    /// 是否反序显示（不改变 events 存储顺序）。
    pub reverse: bool,
    /// 是否显示事件时间。
    pub timestamp_visible: bool,
    /// 是否显示事件描述。
    pub description_visible: bool,
    /// 时间戳格式串。
    pub timestamp_format: SharedString,
    /// 时间列宽（交错布局 = 时间侧可用宽上限；钳 32..400）。
    pub timestamp_width: f64,
    /// 节点直径（钳 6..64）。
    pub node_size: f64,
    /// 轨道线宽（钳 0.5..24）。
    pub line_width: f64,
    /// 垂直相邻事件内容间距（钳 0..160）。
    pub item_spacing: f64,
    /// 水平单事件宽（钳 120..640）。
    pub horizontal_item_width: f64,
    /// 内容与视口边缘距离（钳 0..160）。
    pub content_padding: f64,
    /// 轨道颜色（None = 调色板混合自动）。
    pub line_color: Option<DtkColor>,
    /// 标题字号（0 = 控件字体）。
    pub title_font_pixel_size: f64,
    /// 描述字号（0 = 正文 −1）。
    pub description_font_pixel_size: f64,
    /// 时间字号（0 = 随描述字号）。
    pub timestamp_font_pixel_size: f64,
    /// 是否为 Current 节点播放呼吸动画。
    pub animation_enabled: bool,
    /// 呼吸一次时长毫秒（钳 200..10000）。
    pub animation_duration_ms: i64,
    /// 呼吸相位起点（None = 停机）。
    pub(crate) pulse_started_at: Option<Instant>,
    pub(crate) tick_running: bool,
    pub(crate) tick_epoch: u64,
    pub(crate) on_event_click: Option<Rc<dyn Fn(usize, &mut Context<Self>)>>,
}

impl TimelineState {
    pub fn new() -> Self {
        Self {
            events: Vec::new(),
            orientation: TimelineOrientation::Vertical,
            layout_mode: TimelineLayoutMode::ContentOnRight,
            reverse: false,
            timestamp_visible: true,
            description_visible: true,
            timestamp_format: SharedString::from(TIMELINE_TS_FORMAT),
            timestamp_width: TIMELINE_TS_WIDTH,
            node_size: TIMELINE_NODE_SIZE,
            line_width: TIMELINE_LINE_WIDTH,
            item_spacing: TIMELINE_ITEM_SPACING,
            horizontal_item_width: TIMELINE_HORIZONTAL_ITEM_WIDTH,
            content_padding: TIMELINE_CONTENT_PADDING,
            line_color: None,
            title_font_pixel_size: 0.0,
            description_font_pixel_size: 0.0,
            timestamp_font_pixel_size: 0.0,
            animation_enabled: true,
            animation_duration_ms: TIMELINE_ANIMATION_DURATION_MS,
            pulse_started_at: None,
            tick_running: false,
            tick_epoch: 0,
            on_event_click: None,
        }
    }

    // —— 事件表（addEvent/removeEvent/clearEvents/eventAt）——

    /// `addEvent`（重复追加无操作——`contains` 分支；本模型事件为纯
    /// 数据，重复判定按全等 PartialEq）。
    pub fn add_event(&mut self, event: TimelineEvent, cx: &mut Context<Self>) {
        if self.events.contains(&event) {
            return;
        }
        self.events.push(event);
        self.refresh(cx);
    }

    /// `removeEvent`（按源下标；越界无操作）。
    pub fn remove_event(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.events.len() {
            return;
        }
        self.events.remove(index);
        self.refresh(cx);
    }

    /// `clearEvents`。
    pub fn clear_events(&mut self, cx: &mut Context<Self>) {
        if self.events.is_empty() {
            return;
        }
        self.events.clear();
        self.refresh(cx);
    }

    /// `eventAt(visualIndex)`：可视下标 → 事件（reverse 显示序映射）。
    pub fn event_at(&self, visual_index: usize) -> Option<&TimelineEvent> {
        let n = self.events.len();
        if visual_index >= n {
            return None;
        }
        let source = if self.reverse {
            n - 1 - visual_index
        } else {
            visual_index
        };
        self.events.get(source)
    }

    /// `setStatus`（itemChanged 等价：改事件状态 + 布局刷新）。
    pub fn set_event_status(&mut self, index: usize, status: TimelineStatus, cx: &mut Context<Self>) {
        if index >= self.events.len() || self.events[index].status == status {
            return;
        }
        self.events[index].status = status;
        self.refresh(cx);
    }

    /// 事件表变化/状态变化的公共收尾（refreshItemLayout +
    /// updateAnimationState 的语义）。
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.ensure_tick(cx);
        cx.notify();
    }

    // —— 属性 setter（EX_TIMELINE_*_SETTER：钳制 + 同值早退）——

    pub fn set_orientation(&mut self, orientation: TimelineOrientation, cx: &mut Context<Self>) {
        if self.orientation == orientation {
            return;
        }
        self.orientation = orientation;
        cx.notify();
    }

    pub fn set_layout_mode(&mut self, mode: TimelineLayoutMode, cx: &mut Context<Self>) {
        if self.layout_mode == mode {
            return;
        }
        self.layout_mode = mode;
        cx.notify();
    }

    pub fn set_reverse(&mut self, reverse: bool, cx: &mut Context<Self>) {
        if self.reverse == reverse {
            return;
        }
        self.reverse = reverse;
        cx.notify();
    }

    pub fn set_timestamp_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.timestamp_visible == visible {
            return;
        }
        self.timestamp_visible = visible;
        cx.notify();
    }

    pub fn set_description_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.description_visible == visible {
            return;
        }
        self.description_visible = visible;
        cx.notify();
    }

    pub fn set_timestamp_format(&mut self, format: impl Into<SharedString>, cx: &mut Context<Self>) {
        let format = format.into();
        if self.timestamp_format == format {
            return;
        }
        self.timestamp_format = format;
        cx.notify();
    }

    pub fn set_timestamp_width(&mut self, width: f64, cx: &mut Context<Self>) {
        let width = timeline_clamp_timestamp_width(width);
        if self.timestamp_width == width {
            return;
        }
        self.timestamp_width = width;
        cx.notify();
    }

    pub fn set_node_size(&mut self, size: f64, cx: &mut Context<Self>) {
        let size = timeline_clamp_node_size(size);
        if self.node_size == size {
            return;
        }
        self.node_size = size;
        cx.notify();
    }

    pub fn set_line_width(&mut self, width: f64, cx: &mut Context<Self>) {
        // setLineWidth：非有限忽略 + 同值早退。
        let Some(width) = timeline_clamp_line_width(width) else {
            return;
        };
        if self.line_width == width {
            return;
        }
        self.line_width = width;
        cx.notify();
    }

    pub fn set_item_spacing(&mut self, spacing: f64, cx: &mut Context<Self>) {
        let spacing = timeline_clamp_item_spacing(spacing);
        if self.item_spacing == spacing {
            return;
        }
        self.item_spacing = spacing;
        cx.notify();
    }

    pub fn set_horizontal_item_width(&mut self, width: f64, cx: &mut Context<Self>) {
        let width = timeline_clamp_horizontal_item_width(width);
        if self.horizontal_item_width == width {
            return;
        }
        self.horizontal_item_width = width;
        cx.notify();
    }

    pub fn set_content_padding(&mut self, padding: f64, cx: &mut Context<Self>) {
        let padding = timeline_clamp_content_padding(padding);
        if self.content_padding == padding {
            return;
        }
        self.content_padding = padding;
        cx.notify();
    }

    pub fn set_line_color(&mut self, color: Option<DtkColor>, cx: &mut Context<Self>) {
        if self.line_color == color {
            return;
        }
        self.line_color = color;
        cx.notify();
    }

    pub fn set_title_font_pixel_size(&mut self, size: f64, cx: &mut Context<Self>) {
        let size = timeline_clamp_font_pixel_size(size);
        if self.title_font_pixel_size == size {
            return;
        }
        self.title_font_pixel_size = size;
        cx.notify();
    }

    pub fn set_description_font_pixel_size(&mut self, size: f64, cx: &mut Context<Self>) {
        let size = timeline_clamp_font_pixel_size(size);
        if self.description_font_pixel_size == size {
            return;
        }
        self.description_font_pixel_size = size;
        cx.notify();
    }

    pub fn set_timestamp_font_pixel_size(&mut self, size: f64, cx: &mut Context<Self>) {
        let size = timeline_clamp_font_pixel_size(size);
        if self.timestamp_font_pixel_size == size {
            return;
        }
        self.timestamp_font_pixel_size = size;
        cx.notify();
    }

    pub fn set_animation_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.animation_enabled == enabled {
            return;
        }
        self.animation_enabled = enabled;
        self.ensure_tick(cx);
        cx.notify();
    }

    pub fn set_animation_duration(&mut self, duration_ms: i64, cx: &mut Context<Self>) {
        let duration_ms = timeline_clamp_animation_duration(duration_ms);
        if self.animation_duration_ms == duration_ms {
            return;
        }
        self.animation_duration_ms = duration_ms;
        // setDuration 后循环续跑（相位重置为简化口径，在案）。
        if self.animation_enabled && self.has_current_event() {
            self.pulse_started_at = Some(Instant::now());
        }
        cx.notify();
    }

    /// 是否存在 Current 节点（updateAnimationState 的 hasCurrentEvent）。
    pub fn has_current_event(&self) -> bool {
        self.events
            .iter()
            .any(|e| e.status == TimelineStatus::Current)
    }

    /// 当前呼吸进度（InOutSine 缓动后的 0..1；停机 = None）。
    pub fn pulse_progress(&self) -> Option<f64> {
        if !self.animation_enabled || !self.has_current_event() {
            return None;
        }
        let started = self.pulse_started_at?;
        let period = self.animation_duration_ms.max(1) as f64;
        let raw = (started.elapsed().as_millis() as f64 % period) / period;
        Some(timeline_pulse_ease(raw))
    }

    /// tick 循环活性（「将有工作」= 开启动画且有 Current 节点）。
    fn tick_should_poll(&self) -> bool {
        self.animation_enabled && self.has_current_event()
    }

    /// 后台节拍（QVariantAnimation 逐帧刷新）：到点 notify 触发重渲染；
    /// 无工作停机并把相位归零（updateAnimationState stop 分支）。
    fn ensure_tick(&mut self, cx: &mut Context<Self>) {
        let should_run = self.tick_should_poll();
        if should_run {
            if !self.tick_running {
                self.tick_running = true;
                self.tick_epoch = self.tick_epoch.wrapping_add(1);
                self.pulse_started_at = Some(Instant::now());
                let epoch = self.tick_epoch;
                cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(TIMELINE_PULSE_TICK_MS))
                            .await;
                        let keep = this.update(cx, |s, cx| {
                            if !s.tick_running || s.tick_epoch != epoch {
                                return false;
                            }
                            if s.tick_should_poll() {
                                cx.notify();
                                true
                            } else {
                                s.tick_running = false;
                                s.pulse_started_at = None;
                                false
                            }
                        });
                        if !matches!(keep, Ok(true)) {
                            break;
                        }
                    }
                })
                .detach();
            }
        } else {
            self.tick_running = false;
            self.pulse_started_at = None;
        }
    }
}

// ---------------------------------------------------------------------------
// 元素
// ---------------------------------------------------------------------------

/// 时间轴（`ExTimeline` 呈现层）：水平/垂直、单侧/交错布局、六种状态
/// 节点 + Current 呼吸动画；点击事件回调 = eventClicked。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct Timeline {
    id: ElementId,
    state: Entity<TimelineState>,
    width: Option<f64>,
    height: Option<f64>,
    disabled: bool,
    on_event_click: Option<Rc<dyn Fn(usize, &mut Context<TimelineState>)>>,
}

impl Timeline {
    pub fn new(id: impl Into<ElementId>, state: &Entity<TimelineState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            width: None,
            height: None,
            disabled: false,
            on_event_click: None,
        }
    }

    pub fn width(mut self, width: f64) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f64) -> Self {
        self.height = Some(height);
        self
    }

    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    /// 禁用组调色（QWidget enabled 语义：Disabled 组 + 停呼吸 + 不发
    /// 点击）。
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// `eventClicked`（参数 = 事件源下标）。
    pub fn on_event_click(
        mut self,
        handler: impl Fn(usize, &mut Context<TimelineState>) + 'static,
    ) -> Self {
        self.on_event_click = Some(Rc::new(handler));
        self
    }
}

/// 节点符号图形（drawNode 的状态默认图形；icon 属性不建模在案）。
#[derive(Clone, Copy, PartialEq)]
enum NodeSymbol {
    None,
    Check,
    Cross,
    WarningMark,
}

/// 节点绘制快照（T24 判例：canvas 闭包零 cx 依赖）。
#[derive(Clone)]
struct NodePaint {
    cx: f64,
    cy: f64,
    radius: f64,
    outline_width: f64,
    adjusted_radius: f64,
    node_color: Hsla,
    inner_fill: Hsla,
    symbol_color: Hsla,
    symbol: NodeSymbol,
    symbol_pen: f64,
    pulse: Option<(f64, u8, Hsla)>, // (半径, α, 颜色)
}

/// 圆（闭合整圆子路径；EvenOdd 下同心双子路径成孔 = 环带，T28 判例）。
fn push_circle(b: &mut PathBuilder, cx: f64, cy: f64, r: f64) {
    if r <= 0.0 {
        return;
    }
    b.move_to(point(px(cx as f32), px((cy - r) as f32)));
    // ≤180° 分段（timerdial push_arc 同构；满圈可画）。
    let mut a = -90.0_f64;
    for _ in 0..3 {
        let next = a + 120.0;
        let rad = next.to_radians();
        b.arc_to(
            point(px(r as f32), px(r as f32)),
            px(0.),
            false,
            true,
            point(
                px((cx + r * rad.cos()) as f32),
                px((cy + r * rad.sin()) as f32),
            ),
        );
        a = next;
    }
    b.close();
}

/// 线段笔身（宽 2×hw 的四边形；端帽/拐点焊圆另画）。
fn push_segment(b: &mut PathBuilder, ax: f64, ay: f64, bx: f64, by: f64, hw: f64) {
    let (dx, dy) = (bx - ax, by - ay);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-9 {
        return;
    }
    let (nx, ny) = (-dy / len * hw, dx / len * hw);
    b.move_to(point(px((ax + nx) as f32), px((ay + ny) as f32)));
    b.line_to(point(px((bx + nx) as f32), px((by + ny) as f32)));
    b.line_to(point(px((bx - nx) as f32), px((by - ny) as f32)));
    b.line_to(point(px((ax - nx) as f32), px((ay - ny) as f32)));
    b.close();
}

/// 单路径圆填充（独立路径：同一颜色跨路径叠加=不透明覆盖）。
fn paint_circle(window: &mut Window, ox: f64, oy: f64, cx: f64, cy: f64, r: f64, color: Hsla) {
    if r <= 0.0 {
        return;
    }
    let mut b = PathBuilder::fill();
    push_circle(&mut b, ox + cx, oy + cy, r);
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 环带（笔宽 w 的圆环 = 内外双闭合圆，EvenOdd 成孔）。
fn paint_ring_band(
    window: &mut Window,
    ox: f64,
    oy: f64,
    cx: f64,
    cy: f64,
    mid_r: f64,
    width: f64,
    color: Hsla,
) {
    if width <= 0.0 || mid_r - width / 2.0 <= 0.0 {
        return;
    }
    let mut b = PathBuilder::fill();
    push_circle(&mut b, ox + cx, oy + cy, mid_r + width / 2.0);
    push_circle(&mut b, ox + cx, oy + cy, (mid_r - width / 2.0).max(0.0));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 折线段（RoundCap/RoundJoin：每段独立路径 + 段端/拐点焊圆——同路径
/// 内重叠子路径会被 EvenOdd XOR 成孔，故逐 primitive 分路径）。
fn paint_polyline(window: &mut Window, ox: f64, oy: f64, pts: &[(f64, f64)], hw: f64, color: Hsla) {
    if pts.len() < 2 {
        return;
    }
    for w in pts.windows(2) {
        let (ax, ay) = w[0];
        let (bx, by) = w[1];
        let mut b = PathBuilder::fill();
        push_segment(&mut b, ox + ax, oy + ay, ox + bx, oy + by, hw);
        if let Ok(path) = b.build() {
            window.paint_path(path, color);
        }
        paint_circle(window, ox, oy, ax, ay, hw, color);
        paint_circle(window, ox, oy, bx, by, hw, color);
    }
    for p in &pts[1..pts.len() - 1] {
        paint_circle(window, ox, oy, p.0, p.1, hw, color);
    }
}

fn paint_node(window: &mut Window, bounds: gpui_kit::Bounds<Pixels>, paint: &NodePaint) {
    let ox = f32::from(bounds.origin.x) as f64;
    let oy = f32::from(bounds.origin.y) as f64;
    // 本地中心（paint_circle/ring_band/polyline 内部统一加 bounds 原点）。
    let cx = paint.cx;
    let cy = paint.cy;

    // Current 呼吸环（半径 r+2+6p、笔宽 1.5、α round(105(1−p))）。
    if let Some((radius, alpha, color)) = paint.pulse {
        let band = Hsla {
            a: f32::from(alpha) / 255.0,
            ..color
        };
        paint_ring_band(window, ox, oy, cx, cy, radius, TIMELINE_PULSE_PEN_WIDTH, band);
    }

    // 节点本体：内盘（Normal/Pending = Base，其余 = 节点色）+ 描边环。
    let inner = (paint.adjusted_radius - paint.outline_width / 2.0).max(0.0);
    paint_circle(window, ox, oy, cx, cy, inner, paint.inner_fill);
    paint_ring_band(
        window,
        ox,
        oy,
        cx,
        cy,
        paint.adjusted_radius,
        paint.outline_width,
        paint.node_color,
    );

    // 状态符号（笔宽 max(1.2, n×0.11)，RoundCap/RoundJoin）。
    let hw = paint.symbol_pen / 2.0;
    let r = paint.radius;
    match paint.symbol {
        NodeSymbol::None => {}
        NodeSymbol::Check => paint_polyline(
            window,
            ox,
            oy,
            &[
                (cx - r * 0.42, cy),
                (cx - r * 0.10, cy + r * 0.30),
                (cx + r * 0.46, cy - r * 0.34),
            ],
            hw,
            paint.symbol_color,
        ),
        NodeSymbol::Cross => {
            paint_polyline(
                window,
                ox,
                oy,
                &[(cx - r * 0.30, cy - r * 0.30), (cx + r * 0.30, cy + r * 0.30)],
                hw,
                paint.symbol_color,
            );
            paint_polyline(
                window,
                ox,
                oy,
                &[(cx + r * 0.30, cy - r * 0.30), (cx - r * 0.30, cy + r * 0.30)],
                hw,
                paint.symbol_color,
            );
        }
        NodeSymbol::WarningMark => {
            paint_polyline(
                window,
                ox,
                oy,
                &[(cx, cy - r * 0.36), (cx, cy + r * 0.10)],
                hw,
                paint.symbol_color,
            );
            // drawPoint = 笔宽圆点。
            paint_circle(window, ox, oy, cx, cy + r * 0.36, hw, paint.symbol_color);
        }
    }
}

/// 单行文本盒（Qt 单行 drawText：截断 + 盒高 = 行高盒；横向贴边由
/// 外层 wrapper 的 items 端决定，无需行内对齐）。
fn single_line(
    text: &str,
    max_w: Option<f64>,
    box_h: f64,
    size: f64,
    color: Hsla,
    weight: Option<FontWeight>,
) -> gpui_kit::AnyElement {
    let mut d = div()
        .h(px(box_h as f32))
        .line_height(px(box_h as f32))
        .truncate()
        .text_size(px(size as f32))
        .text_color(color);
    d = match max_w {
        Some(w) => d.max_w(px(w as f32)),
        None => d.max_w_full(),
    };
    if let Some(w) = weight {
        d = d.font_weight(w);
    }
    d.child(text.to_string()).into_any_element()
}

/// 垂直时间盒 wrapper（时间列朝轴线贴边；交错 = 半区钳
/// timestampWidth、单侧 = 定宽 timestampWidth；Qt 时间盒高 = 标题行高）。
fn ts_wrapper_vertical(
    ts: gpui_kit::AnyElement,
    content_right: bool,
    alternating: bool,
    pad: f64,
    ts_w: f64,
    top_p: f64,
) -> gpui_kit::AnyElement {
    // 左包装 = 内容在右（时间在左，右贴轴）；右包装对称。
    let mut d = div().flex().flex_col().pt(px(top_p as f32));
    if alternating {
        d = d.flex_1();
    } else {
        d = d.flex_shrink_0().w(px((pad + ts_w) as f32));
    }
    if content_right {
        d.items_end().pl(px(pad as f32)).child(ts).into_any_element()
    } else {
        d.items_start().pr(px(pad as f32)).child(ts).into_any_element()
    }
}

/// 垂直内容 wrapper（flex_1；外缘 pad；主体顶留白 + 尾随间距吸收
/// itemSpacing）。
fn content_wrapper_vertical(
    content: gpui_kit::AnyElement,
    content_right: bool,
    pad: f64,
    top_p: f64,
    tail_pb: f64,
) -> gpui_kit::AnyElement {
    let d = div()
        .flex_1()
        .flex()
        .flex_col()
        .min_w_0()
        .pt(px(top_p as f32))
        .pb(px(tail_pb as f32));
    if content_right {
        d.items_start().pr(px(pad as f32)).child(content).into_any_element()
    } else {
        d.items_end().pl(px(pad as f32)).child(content).into_any_element()
    }
}

/// 垂直轴列（宽 AxisGap×2 + node；轨上段 = 主体顶留白 + 标题行半高 −
/// 半径（nodeCenterY 减半径的余段），轨下段 = 余高；首/末项相应段为
/// 等尺寸透明垫——Qt 仅首行不画上段、末行不画下段）。
fn axis_cell_vertical(
    rail: Hsla,
    line_w: f64,
    node: f64,
    rail_top_h: f64,
    first: bool,
    last: bool,
    np: NodePaint,
) -> gpui_kit::AnyElement {
    let node_canvas = canvas(
        move |_, _, _| (),
        move |bounds, _, window, _| paint_node(window, bounds, &np),
    )
    .w(px(node as f32))
    .h(px(node as f32))
    .flex_shrink_0();
    div()
        .w(px((TIMELINE_AXIS_GAP * 2.0 + node) as f32))
        .flex()
        .flex_col()
        .items_center()
        .flex_shrink_0()
        .child(
            div()
                .w(px(line_w as f32))
                .h(px(rail_top_h as f32))
                .flex_shrink_0()
                .when(!first, |d| d.bg(rail)),
        )
        .child(node_canvas)
        .child(
            div()
                .w(px(line_w as f32))
                .flex_1()
                .when(!last, |d| d.bg(rail)),
        )
        .into_any_element()
}

/// 水平轴行（轨左段 = 半宽、右段 = 余宽；首/末段为透明垫）。
fn axis_row_horizontal(
    rail: Hsla,
    line_w: f64,
    node: f64,
    hiw: f64,
    first: bool,
    last: bool,
    np: NodePaint,
) -> gpui_kit::AnyElement {
    let node_canvas = canvas(
        move |_, _, _| (),
        move |bounds, _, window, _| paint_node(window, bounds, &np),
    )
    .w(px(node as f32))
    .h(px(node as f32))
    .flex_shrink_0();
    div()
        .w_full()
        .h(px(node as f32))
        .flex()
        .flex_row()
        .items_center()
        .flex_shrink_0()
        .child(
            div()
                .w(px((hiw / 2.0) as f32))
                .h(px(line_w as f32))
                .flex_shrink_0()
                .when(!first, |d| d.bg(rail)),
        )
        .child(node_canvas)
        .child(div().flex_1().h(px(line_w as f32)).when(!last, |d| d.bg(rail)))
        .into_any_element()
}

impl RenderOnce for Timeline {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // 回调注册 + 呼吸活性（updateAnimationState 的渲染期对齐：
        // 调用方绕过 add_event 直接改 events/状态时 tick 也接线——
        // carousel render 期 sync_count+ensure_tick 同口径，幂等）。
        let on_click = self.on_event_click.clone();
        self.state.update(cx, |s, cx| {
            if let Some(cb) = on_click {
                s.on_event_click = Some(cb);
            }
            s.ensure_tick(cx);
        });

        let p = cx.dtk_palette().clone();
        let family = cx.dtk_font().effective_family().to_string();
        let st = self.state.read(cx);

        // —— 快照（Entity 借用在此结束）——
        let events = st.events.clone();
        let vertical = st.orientation == TimelineOrientation::Vertical;
        let (mode, reverse) = (st.layout_mode, st.reverse);
        let (ts_visible, desc_visible) = (st.timestamp_visible, st.description_visible);
        let ts_format = st.timestamp_format.to_string();
        let (ts_w, node, line_w) = (st.timestamp_width, st.node_size, st.line_width);
        let (spacing, hiw, pad) =
            (st.item_spacing, st.horizontal_item_width, st.content_padding);
        let line_color = st.line_color;
        let title_size = if st.title_font_pixel_size > 0.0 {
            st.title_font_pixel_size
        } else {
            TIMELINE_BASE_FONT_SIZE
        };
        let desc_size = if st.description_font_pixel_size > 0.0 {
            st.description_font_pixel_size
        } else {
            (TIMELINE_BASE_FONT_SIZE - TIMELINE_SECONDARY_FONT_DELTA).max(9.0)
        };
        let ts_size = if st.timestamp_font_pixel_size > 0.0 {
            st.timestamp_font_pixel_size
        } else {
            desc_size
        };
        let anim_enabled = st.animation_enabled;
        let pulse_p = if !self.disabled { st.pulse_progress() } else { None };
        let _ = st;

        let group = if self.disabled {
            ColorGroup::Disabled
        } else {
            ColorGroup::Normal
        };
        let rail_dtk = line_color.unwrap_or_else(|| {
            timeline_rail_color(p.q(group, Role::Base), p.q(group, Role::Text), self.disabled)
        });
        let rail = rail_dtk.to_hsla();
        let accent = p.q(group, Role::Highlight);
        let disabled_accent = p.q(ColorGroup::Disabled, Role::Highlight);
        let text_color = p.q(group, Role::Text).to_hsla();
        let base = p.q(group, Role::Base).to_hsla();
        let hover_bg = Hsla {
            a: TIMELINE_HOVER_ALPHA as f32,
            ..accent.to_hsla()
        };

        // —— 行高实测（shape_line，与布局字形同源）——
        let title_h = measure_line_height(window, &family, title_size);
        let ts_h = measure_line_height(window, &family, ts_size);

        // —— 布局常量 ——
        let top_p = timeline_top_padding(spacing);
        let tail_pb = (spacing - top_p).max(0.0);
        let radius = node / 2.0;
        // nodeCenterY = 顶 + max(标题行高, node)/2；轴列上段 = 该中心 − 半径。
        let rail_top_h = (top_p + title_h.max(node) / 2.0 - radius).max(0.0);
        let desc_color = Hsla {
            a: (if self.disabled {
                TIMELINE_DESC_ALPHA_DISABLED
            } else {
                TIMELINE_DESC_ALPHA
            }) as f32,
            ..text_color
        };
        let ts_color = Hsla {
            a: (if self.disabled {
                TIMELINE_TS_ALPHA_DISABLED
            } else {
                TIMELINE_TS_ALPHA
            }) as f32,
            ..text_color
        };

        let (default_w, default_h) = if vertical {
            TIMELINE_SIZE_VERTICAL
        } else {
            TIMELINE_SIZE_HORIZONTAL
        };
        let w = self.width.unwrap_or(default_w);
        let height = self.height.unwrap_or(default_h);

        let id = self.id.clone();
        let disabled = self.disabled;
        let n = events.len();
        let mut items: Vec<gpui_kit::AnyElement> = Vec::with_capacity(n);
        for vi in 0..n {
            let source = if reverse { n - 1 - vi } else { vi };
            let ev = &events[source];
            let content_right = timeline_is_content_right(ev.placement, mode, vi);
            let alternating = matches!(
                mode,
                TimelineLayoutMode::Alternating | TimelineLayoutMode::AlternatingReverse
            );

            let node_color = timeline_resolved_event_color(
                ev.color,
                ev.status,
                rail_dtk,
                accent,
                disabled_accent,
                disabled,
            )
            .to_hsla();
            let (outline_w, adjusted_r) = timeline_node_outline(ev.status, radius);
            let symbol = match ev.status {
                TimelineStatus::Completed => NodeSymbol::Check,
                TimelineStatus::Error => NodeSymbol::Cross,
                TimelineStatus::Warning => NodeSymbol::WarningMark,
                _ => NodeSymbol::None,
            };
            let outlined = matches!(ev.status, TimelineStatus::Normal | TimelineStatus::Pending);
            let symbol_color = if outlined { node_color } else { hsla(0., 0., 1., 1.) };
            let inner_fill = if outlined { base } else { node_color };
            let pulse = if ev.status == TimelineStatus::Current && anim_enabled && !disabled {
                pulse_p.map(|pr| {
                    (
                        timeline_pulse_radius(radius, pr),
                        timeline_pulse_alpha(pr),
                        node_color,
                    )
                })
            } else {
                None
            };
            let np = NodePaint {
                cx: node / 2.0,
                cy: node / 2.0,
                radius,
                outline_width: outline_w,
                adjusted_radius: adjusted_r,
                node_color,
                inner_fill,
                symbol_color,
                symbol,
                symbol_pen: timeline_symbol_pen_width(node),
                pulse,
            };

            let time_text = if ts_visible {
                timeline_event_time_text(ev.time_text.as_deref(), ev.timestamp.as_ref(), &ts_format)
            } else {
                String::new()
            };
            let show_desc = desc_visible && !ev.description.is_empty();
            let a11y_text = if ev.description.is_empty() {
                ev.title.to_string()
            } else {
                format!("{}, {}", ev.title, ev.description)
            };

            // —— 内容块（标题 + 描述；垂直按侧贴边、水平居中全宽）——
            let text_w = (hiw - pad * 2.0).max(0.0);
            let content = if vertical {
                let title_el = single_line(
                    &ev.title,
                    None,
                    title_h,
                    title_size,
                    text_color,
                    Some(FontWeight::SEMIBOLD),
                );
                let mut d = div().flex().flex_col().max_w_full();
                d = if content_right {
                    d.items_start()
                } else {
                    d.items_end()
                };
                d.child(title_el)
                    .when(show_desc, |d| {
                        d.child(
                            div()
                                .mt(px(TIMELINE_TEXT_GAP as f32))
                                .text_size(px(desc_size as f32))
                                .text_color(desc_color)
                                .text_align(if content_right {
                                    TextAlign::Left
                                } else {
                                    TextAlign::Right
                                })
                                .child(ev.description.to_string()),
                        )
                    })
                    .into_any_element()
            } else {
                let title_el = single_line(
                    &ev.title,
                    Some(text_w),
                    title_h,
                    title_size,
                    text_color,
                    Some(FontWeight::SEMIBOLD),
                );
                let mut d = div().flex().flex_col().items_center().max_w_full();
                d = d.child(title_el);
                if show_desc {
                    d = d.child(
                        div()
                            .mt(px(TIMELINE_TEXT_GAP as f32))
                            .max_w(px(text_w as f32))
                            .text_align(TextAlign::Center)
                            .text_size(px(desc_size as f32))
                            .text_color(desc_color)
                            .child(ev.description.to_string()),
                    );
                }
                d.into_any_element()
            };

            // —— 时间盒 ——
            let ts_box_w = if vertical {
                ts_w
            } else {
                text_w.min(ts_w)
            };
            let ts_el = single_line(
                &time_text,
                Some(ts_box_w),
                if vertical { title_h } else { ts_h },
                ts_size,
                ts_color,
                None,
            );

            let click_state = self.state.clone();
            let click_src = source;
            let mut item = div()
                .id(child_id(&id, format!("item-{vi}")))
                .relative()
                .overflow_hidden()
                .flex_shrink_0()
                .a11y_role(a11y::Role::ListItem)
                .a11y_id(a11y::id("timeline", &format!("{}-item-{vi}", id)))
                .a11y_label(a11y_text)
                .when(!disabled, |d| {
                    d.on_mouse_down(gpui_kit::MouseButton::Left, move |_, _, cx| {
                        click_state.update(cx, |s, cx| {
                            if let Some(cb) = s.on_event_click.clone() {
                                cb(click_src, cx);
                            }
                        });
                    })
                });

            if vertical {
                item = item
                    .min_h(px((TIMELINE_MIN_EVENT_HEIGHT + spacing) as f32))
                    .flex()
                    .flex_row()
                    .rounded(px(TIMELINE_HOVER_RADIUS as f32))
                    .hover(move |s| s.bg(hover_bg));
                if content_right {
                    item = item
                        .child(ts_wrapper_vertical(ts_el, true, alternating, pad, ts_w, top_p))
                        .child(axis_cell_vertical(
                            rail, line_w, node, rail_top_h, vi == 0, vi + 1 == n, np,
                        ))
                        .child(content_wrapper_vertical(content, true, pad, top_p, tail_pb));
                } else {
                    item = item
                        .child(content_wrapper_vertical(content, false, pad, top_p, tail_pb))
                        .child(axis_cell_vertical(
                            rail, line_w, node, rail_top_h, vi == 0, vi + 1 == n, np,
                        ))
                        .child(ts_wrapper_vertical(ts_el, false, alternating, pad, ts_w, top_p));
                }
            } else {
                // 水平：上区（内容/时间）+ 轴行 + 下区；非交错定宽区 +
                // flex_1 内容区，交错两区均 flex_1。
                let content_below = content_right;
                let (zone_above, zone_below) = if !alternating && content_below {
                    // 时间在上（定高 pad+ts_h+AxisGap），内容在下。
                    (
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .pt(px(pad as f32))
                            .pb(px(TIMELINE_AXIS_GAP as f32))
                            .child(ts_el),
                        div()
                            .flex_1()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .pt(px(TIMELINE_AXIS_GAP as f32))
                            .child(content),
                    )
                } else if !alternating && !content_below {
                    // 内容在上（底锚），时间在下（定高 AxisGap+ts_h+pad）。
                    (
                        div()
                            .flex_1()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_end()
                            .pb(px(TIMELINE_AXIS_GAP as f32))
                            .child(content),
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .pt(px(TIMELINE_AXIS_GAP as f32))
                            .pb(px(pad as f32))
                            .child(ts_el),
                    )
                } else if content_below {
                    // 交错·内容下：时间上贴轴（flex_1）、内容下。
                    (
                        div()
                            .flex_1()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_end()
                            .pb(px(TIMELINE_AXIS_GAP as f32))
                            .child(ts_el),
                        div()
                            .flex_1()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .pt(px(TIMELINE_AXIS_GAP as f32))
                            .child(content),
                    )
                } else {
                    // 交错·内容上：内容上（底锚）、时间下贴轴（flex_1）。
                    (
                        div()
                            .flex_1()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_end()
                            .pb(px(TIMELINE_AXIS_GAP as f32))
                            .child(content),
                        div()
                            .flex_1()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_start()
                            .pt(px(TIMELINE_AXIS_GAP as f32))
                            .child(ts_el),
                    )
                };
                item = item
                    .w(px(hiw as f32))
                    .h_full()
                    .flex()
                    .flex_col()
                    .rounded(px(TIMELINE_HOVER_RADIUS as f32))
                    .hover(move |s| s.bg(hover_bg))
                    .child(zone_above)
                    .child(axis_row_horizontal(
                        rail, line_w, node, hiw, vi == 0, vi + 1 == n, np,
                    ))
                    .child(zone_below);
            }
            items.push(item.into_any_element());
        }

        let mut root = div()
            .id(child_id(&id, "root"))
            .a11y_role(a11y::Role::List)
            .a11y_id(a11y::id("timeline", &id.to_string()))
            .a11y_label(a11y::label(a11y::KEY_TIMELINE))
            .relative()
            .overflow_hidden()
            .w(px(w as f32))
            .h(px(height as f32))
            .flex_shrink_0();
        if vertical {
            root = root.overflow_y_scroll().flex().flex_col();
        } else {
            root = root.overflow_x_scroll().flex().flex_row();
        }
        root.children(items).into_any_element()
    }
}

/// 行高实测（shape_line ascent+descent，audio_meter 同口径）。
fn measure_line_height(window: &mut Window, family: &str, size: f64) -> f64 {
    let run = gpui_kit::TextRun {
        len: "间".len(),
        font: gpui_kit::font(family),
        color: hsla(0.0, 0.0, 0.0, 1.0),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from("间".to_owned()),
        px(size as f32),
        &[run],
        None,
    );
    f64::from(line.ascent) + f64::from(line.descent)
}

// ---------------------------------------------------------------------------
// 测试（纯函数锚点；呼吸引擎在 gallery 冒烟，状态实体 setter 需 Context）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn sample_time() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 11, 9, 5, 3).single().unwrap()
    }

    #[test]
    fn timeline_defaults_match_cpp_widget() {
        let s = TimelineState::new();
        assert_eq!(s.orientation, TimelineOrientation::Vertical);
        assert_eq!(s.layout_mode, TimelineLayoutMode::ContentOnRight);
        assert!(!s.reverse);
        assert!(s.timestamp_visible);
        assert!(s.description_visible);
        assert_eq!(s.timestamp_format.as_ref(), "yyyy-MM-dd HH:mm");
        assert_eq!(s.timestamp_width, 116.0);
        assert_eq!(s.node_size, 14.0);
        assert_eq!(s.line_width, 2.0);
        assert_eq!(s.item_spacing, 18.0);
        assert_eq!(s.horizontal_item_width, 240.0);
        assert_eq!(s.content_padding, 12.0);
        assert_eq!(s.line_color, None);
        assert!(s.animation_enabled);
        assert_eq!(s.animation_duration_ms, 1400);
        // 常量真值。
        assert_eq!(TIMELINE_TEXT_GAP, 4.0);
        assert_eq!(TIMELINE_AXIS_GAP, 12.0);
        assert_eq!(TIMELINE_MIN_EVENT_HEIGHT, 44.0);
        assert_eq!(TIMELINE_SIZE_VERTICAL, (640.0, 420.0));
        assert_eq!(TIMELINE_SIZE_HORIZONTAL, (720.0, 280.0));
        assert_eq!(TIMELINE_PULSE_TICK_MS, 16);
        assert_eq!(TIMELINE_HOVER_ALPHA, 18.0 / 255.0);
    }

    #[test]
    fn timeline_setter_clamps_match_qbound_macro() {
        assert_eq!(timeline_clamp_timestamp_width(10.0), 32.0);
        assert_eq!(timeline_clamp_timestamp_width(116.0), 116.0);
        assert_eq!(timeline_clamp_timestamp_width(500.0), 400.0);
        assert_eq!(timeline_clamp_node_size(4.0), 6.0);
        assert_eq!(timeline_clamp_node_size(64.0), 64.0);
        assert_eq!(timeline_clamp_node_size(100.0), 64.0);
        assert_eq!(timeline_clamp_item_spacing(-5.0), 0.0);
        assert_eq!(timeline_clamp_item_spacing(200.0), 160.0);
        assert_eq!(timeline_clamp_horizontal_item_width(100.0), 120.0);
        assert_eq!(timeline_clamp_horizontal_item_width(700.0), 640.0);
        assert_eq!(timeline_clamp_content_padding(200.0), 160.0);
        assert_eq!(timeline_clamp_font_pixel_size(-1.0), 0.0);
        assert_eq!(timeline_clamp_font_pixel_size(200.0), 96.0);
        assert_eq!(timeline_clamp_animation_duration(100), 200);
        assert_eq!(timeline_clamp_animation_duration(20000), 10000);
        assert_eq!(timeline_clamp_line_width(f64::NAN), None);
        assert_eq!(timeline_clamp_line_width(0.1), Some(0.5));
        assert_eq!(timeline_clamp_line_width(100.0), Some(24.0));
    }

    #[test]
    fn timeline_is_content_right_matches_delegate_switch() {
        use TimelineLayoutMode as M;
        use TimelinePlacement as P;
        // 非交错：模式决定。
        assert!(timeline_is_content_right(P::Automatic, M::ContentOnRight, 0));
        assert!(!timeline_is_content_right(P::Automatic, M::ContentOnLeft, 1));
        // 交错：行奇偶（Alternating 偶右 / AlternatingReverse 奇右）。
        assert!(timeline_is_content_right(P::Automatic, M::Alternating, 0));
        assert!(!timeline_is_content_right(P::Automatic, M::Alternating, 1));
        assert!(timeline_is_content_right(P::Automatic, M::Alternating, 2));
        assert!(!timeline_is_content_right(P::Automatic, M::AlternatingReverse, 0));
        assert!(timeline_is_content_right(P::Automatic, M::AlternatingReverse, 1));
        // 交错 + 显式 Placement 覆盖奇偶。
        assert!(!timeline_is_content_right(P::LeftSide, M::Alternating, 0));
        assert!(timeline_is_content_right(P::RightSide, M::Alternating, 1));
        // 非交错下 Placement 无效（switch 只看模式）。
        assert!(timeline_is_content_right(P::LeftSide, M::ContentOnRight, 0));
    }

    #[test]
    fn timeline_blend_and_rail_match_blended_color() {
        // 逐通道 qRound：qRound(248×0.78) = 193。
        let bg = DtkColor::rgb(248.0 / 255.0, 248.0 / 255.0, 248.0 / 255.0);
        let fg = DtkColor::rgb(0.0, 0.0, 0.0);
        let mixed = timeline_blend(bg, fg, 0.22);
        // qRound(248×0.78) = 193。
        assert!((mixed.r * 255.0 - 193.0).abs() < 1e-9);
        // 钳制：amount 1 → 前景，amount 0 → 背景。
        assert_eq!(timeline_blend(bg, fg, 2.0), fg);
        assert_eq!(timeline_blend(bg, fg, -1.0), bg);
        // Disabled 0.12。
        let rail_d = timeline_rail_color(bg, fg, true);
        // qRound(248×0.88) = 218。
        assert!((rail_d.r * 255.0 - 218.0).abs() < 1e-9);
    }

    #[test]
    fn timeline_resolved_color_matches_switch() {
        let rail = DtkColor::rgb(0.5, 0.5, 0.5);
        let accent = DtkColor::rgb(31.0 / 255.0, 110.0 / 255.0, 231.0 / 255.0);
        let dis = DtkColor::rgb(0.2, 0.2, 0.2);
        let custom = DtkColor::rgb(1.0, 0.0, 0.0);
        assert_eq!(
            timeline_resolved_event_color(None, TimelineStatus::Completed, rail, accent, dis, false),
            TIMELINE_COLOR_COMPLETED
        );
        assert_eq!(
            timeline_resolved_event_color(None, TimelineStatus::Pending, rail, accent, dis, false),
            rail
        );
        assert_eq!(
            timeline_resolved_event_color(None, TimelineStatus::Warning, rail, accent, dis, false),
            TIMELINE_COLOR_WARNING
        );
        assert_eq!(
            timeline_resolved_event_color(None, TimelineStatus::Error, rail, accent, dis, false),
            TIMELINE_COLOR_ERROR
        );
        assert_eq!(
            timeline_resolved_event_color(None, TimelineStatus::Normal, rail, accent, dis, false),
            accent
        );
        assert_eq!(
            timeline_resolved_event_color(None, TimelineStatus::Current, rail, accent, dis, false),
            accent
        );
        // 自定义色仅非禁用生效；禁用一律 Disabled accent。
        assert_eq!(
            timeline_resolved_event_color(Some(custom), TimelineStatus::Error, rail, accent, dis, false),
            custom
        );
        assert_eq!(
            timeline_resolved_event_color(Some(custom), TimelineStatus::Error, rail, accent, dis, true),
            dis
        );
    }

    #[test]
    fn timeline_pulse_ease_alpha_radius_match_draw_node() {
        // InOutSine 端点/中点。
        assert!((timeline_pulse_ease(0.0)).abs() < 1e-9);
        assert!((timeline_pulse_ease(1.0) - 1.0).abs() < 1e-9);
        assert!((timeline_pulse_ease(0.5) - 0.5).abs() < 1e-9);
        assert!(timeline_pulse_ease(0.25) < 0.5);
        assert!(timeline_pulse_ease(0.75) > 0.5);
        // α = qRound(105×(1−p))，钳 0..255。
        assert_eq!(timeline_pulse_alpha(0.0), 105);
        assert_eq!(timeline_pulse_alpha(1.0), 0);
        assert_eq!(timeline_pulse_alpha(0.5), 53); // qRound(52.5) = 53
        assert_eq!(timeline_pulse_alpha(2.0), 0);
        // 半径 = r + 2 + 6p。
        assert!((timeline_pulse_radius(7.0, 0.0) - 9.0).abs() < 1e-9);
        assert!((timeline_pulse_radius(7.0, 1.0) - 15.0).abs() < 1e-9);
    }

    #[test]
    fn timeline_node_outline_and_symbol_pen_match_draw_node() {
        let r = 7.0;
        assert_eq!(timeline_node_outline(TimelineStatus::Normal, r), (4.0, 5.0));
        assert_eq!(timeline_node_outline(TimelineStatus::Pending, r), (2.0, 6.0));
        assert_eq!(
            timeline_node_outline(TimelineStatus::Completed, r),
            (1.0, 6.5)
        );
        assert_eq!(timeline_node_outline(TimelineStatus::Current, r), (1.0, 6.5));
        // 笔宽 = max(1.2, n×0.11)：14 → 1.54；10 → 1.2。
        assert!((timeline_symbol_pen_width(14.0) - 1.54).abs() < 1e-9);
        assert!((timeline_symbol_pen_width(10.0) - 1.2).abs() < 1e-9);
    }

    #[test]
    fn timeline_top_padding_and_tail_match_paint_math() {
        // qMax(4, spacing×0.25)；尾随 = (spacing − top_p).max(0)。
        assert_eq!(timeline_top_padding(18.0), 4.5);
        assert_eq!(timeline_top_padding(0.0), 4.0);
        assert_eq!(timeline_top_padding(40.0), 10.0);
        let tail = (18.0 - timeline_top_padding(18.0)).max(0.0);
        assert!((tail - 13.5).abs() < 1e-9);
        let tail0 = (0.0 - timeline_top_padding(0.0)).max(0.0);
        assert_eq!(tail0, 0.0);
        // 垂直轨上段 = top_p + max(title_h, node)/2 − radius（node ≤ title_h）。
        let h = 20.0_f64.max(14.0) / 2.0;
        let radius = 14.0 / 2.0;
        let rail_top_h = timeline_top_padding(18.0) + h - radius;
        assert!((rail_top_h - 7.5).abs() < 1e-9); // 4.5 + 10 − 7
    }

    #[test]
    fn timeline_format_timestamp_tokens() {
        let t = sample_time();
        assert_eq!(timeline_format_timestamp(&t, TIMELINE_TS_FORMAT), "2026-12-11 09:05");
        assert_eq!(timeline_format_timestamp(&t, "yyyy/MM/dd"), "2026/12/11");
        assert_eq!(timeline_format_timestamp(&t, "HH:mm:ss"), "09:05:03");
        // 单引号字面等非令牌原样透传（不在令牌表即逐字符拷贝）。
        assert_eq!(timeline_format_timestamp(&t, "dd日 HH时"), "11日 09时");
        // timeText 优先 / timestamp 缺省为空。
        assert_eq!(
            timeline_event_time_text(Some("自定义"), Some(&t), TIMELINE_TS_FORMAT),
            "自定义"
        );
        assert_eq!(timeline_event_time_text(Some(""), Some(&t), TIMELINE_TS_FORMAT), "2026-12-11 09:05");
        assert_eq!(timeline_event_time_text(None, None, TIMELINE_TS_FORMAT), "");
    }

    #[test]
    fn timeline_reverse_maps_visual_to_source() {
        let mut s = TimelineState::new();
        for i in 0..3 {
            s.events.push(TimelineEvent::new(format!("e{i}")));
        }
        // 正序：可视 = 源。
        assert_eq!(s.event_at(0).unwrap().title.as_ref(), "e0");
        assert_eq!(s.event_at(2).unwrap().title.as_ref(), "e2");
        assert!(s.event_at(3).is_none());
        // reverse：可视 i → 源 n−1−i。
        s.reverse = true;
        assert_eq!(s.event_at(0).unwrap().title.as_ref(), "e2");
        assert_eq!(s.event_at(2).unwrap().title.as_ref(), "e0");
    }

    #[test]
    fn timeline_event_builders_default_like_qt() {
        let e = TimelineEvent::new("标题");
        assert_eq!(e.status, TimelineStatus::Normal);
        assert_eq!(e.placement, TimelinePlacement::Automatic);
        assert_eq!(e.timestamp, None);
        assert_eq!(e.time_text, None);
        assert_eq!(e.color, None);
        assert!(e.description.is_empty());
        let e = e
            .with_timestamp(sample_time())
            .with_description("描述")
            .with_status(TimelineStatus::Warning)
            .with_color(TIMELINE_COLOR_WARNING)
            .with_placement(TimelinePlacement::LeftSide);
        assert_eq!(e.status, TimelineStatus::Warning);
        assert_eq!(e.placement, TimelinePlacement::LeftSide);
        assert!(e.timestamp.is_some());
    }
}
