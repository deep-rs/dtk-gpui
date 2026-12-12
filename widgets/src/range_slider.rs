//! 范围滑块 RangeSlider（T21/B1）——ExRangeSlider 的 GPUI 移植（WinUI3 风格
//! 全自绘控件，双端手柄 + snap/tick/tracking）。
//!
//! 真值来源（参照克隆 `~/.cache/FluentUIStyle-investigate`）：
//! - `ExWidgets/controls/exrangeslider.{h,cpp}`（源码即真值；Qt Quick
//!   Controls RangeSlider 语义 + QAbstractSlider 风格整型 API，无探针——
//!   全自绘、fluentui3style.cpp 零覆写，色值取 FluentUI3Colors
//!   WINUI3Colors 表）。
//! - 常量：手柄 PM 半宽 10（绘制半径 9）、槽厚 4、刻度 4×1 隙 6、槽内缩 2
//!   （源码 `/*kSliderHandlePmHalf*/2` 即 2）、行程长 = 控件长 − 2×10、
//!   sizeHint 160×32 / min 44×32（kMinExtent 24 / kCrossExtent 32）。
//! - 色值（WINUI3Colors 亮/暗逐位）：槽 = controlStrongFill（黑 α0x72 /
//!   白 α0x8B，禁用 α×0.6）、活动区段 = accent（禁用同槽色不乘系数）、
//!   刻度 = QPalette::Text（DTK 口径取 WindowText）、手柄外圆 =
//!   controlFillSolid（白 / #454545）、外描边 = controlStrokeSecondary
//!   （黑 α0x29 / 白 α0x18）1px 于 r+0.5、内圆 = accent（按下 α0.8 /
//!   悬停 α0.9020 / 禁用 fillAccentDisabled：黑 α55 / 白 α40）、阴影 =
//!   5 层同心圆（α = round(40/i)×strength，strength 亮 0.7 / 暗 1.0，
//!   半径 9+i×0.8）；焦点环（缺省关）= accent α（暗 200/255 / 亮 130/255）
//!   2px 于 r+2（quad 描边恒 1px → r+1/r+2 双圈近似）。
//! - 手柄内圆半径动效：`ExRangeSliderNode::syncInnerAnimation`——
//!   QVariantAnimation 300ms OutCubic 存当前值续播（静止 9×0.55=4.95 /
//!   悬停 ×0.65=5.85 / 按下 ×0.40=3.60，禁用恒静止）→ 按 motion 契约落
//!   spring 重定向（T2/T5/T9 先例，可中断、静止不耗帧、reduce_motion 由
//!   gpui 动画层落终态）；alpha 为绘制期即时读取（不随动画过渡，同源）。
//! - 交互语义（逐分支直译）：按下 = 手柄圆命中（半径 9，双命中取轴向近端
//!   且平局按 press 相对 lower 取侧）→ 未命中手柄时按轴向距离取近端
//!   （平局：水平 press<lower 取 Lower / 垂直 press>lower 取 Lower——
//!   min 在底），**未命中即跳值**（SnapAlways 先 snap）且 pressOffset
//!   清零；拖动 = (press − offset) 映射值，SnapAlways 途中 snap，
//!   tracking 关时只发 sliderMoved 不改值；**松手恒落值**且
//!   snapMode≠NoSnap 时 snap（SnapOnRelease 只在松手生效）；滚轮/键盘对
//!   活动手柄 ±step（上滚增值）；键盘 Left/Right（水平 ±step / 垂直切
//!   手柄）、Up/Down（水平切手柄 / 垂直 ±step）、Page±page、Home
//!   （Lower→min / Upper→lower）、End（Lower→upper / Upper→max）、按方向
//!   键期间手柄呈按下视觉（keyRelease 清除）；节点 setValue 恒钳
//!   first ≤ second（拖动不换位，setValues 才换位）；setRange 重钳顺序 =
//!   second 后 first（Qt 同序）。
//! - 缺省：tickPosition **true**、tickInterval 10（ExRangeSlider 构造器）、
//!   tracking true、snapMode NoSnap、activeHandle Lower、StrongFocus、
//!   值气泡关（参照为 SliderValueTipProperty 属性门控缺省无效）；气泡只在
//!   按下期间跟随被按手柄（水平悬于手柄上方 / 垂直悬于左侧，Qt ToolTip
//!   语义），视觉走 crate T5 的 DTK DFloatingWidget 口径（与单值 Slider
//!   气泡同款；参照的 PE_PanelTipLabel 观感不采用）。
//!
//! 差异区（简化在案）：
//! - RTL（layoutDirection RightToLeft）不建模（crate 全库同口径）——
//!   平局/反向分支按非 RTL 直译。
//! - Qt 鼠标抓取（拖出窗仍跟踪）→ gpui 边界内派发；`on_mouse_up_out`
//!   只清按下态不落值（dial/comet 同款；tracking 开时值已是最后拖动值）。
//! - focusOut 清按下态不接线（RenderOnce 无 App 级 blur 订阅）；键盘按下
//!   视觉由 on_key_up 清除。
//! - 值域整型（i32，QAbstractSlider 风格）；尺寸模式不适用（WinUI3 固定
//!   32 横向跨度几何真值，无 sizeHint 档位）。
//! - setRange 收缩怪癖（参照逐字行为）：节点 setValue 先值域钳、后对侧钳
//!   （qMax/qMin peer），新值域低于现值时上端可落在值域外（手柄画出行程
//!   区）——调用方收缩值域前应先 `set_values`。
//! - 回调为同步派发（dial 同口径）：仅从输入事件路径触发，不在渲染栈内
//!   调用（T19 嵌套 update 判例不适用；程序化改值走 [`RangeSliderState`]
//!   的 `set_*`/公开字段，无回调——渲染自动跟随）。
//!
//! 命名：Qt Quick `RangeSlider` first/second → [`RangeHandle::Lower`] /
//! [`RangeHandle::Upper`]；SnapMode 三值同名。

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, BorderStyle, Bounds, Corners, DragMoveEvent, Edges,
    ElementId, Empty, FocusHandle, Pixels, RenderOnce, ScrollDelta, SharedString, SpringAnimation,
    Window, canvas, div, hsla, point, px, quad, size,
};

use theme::ActiveDtkTheme as _;
use theme::color::DtkColor;
use theme::palette::{ColorGroup, Role};
use theme::DtkThemeFontExt as _;

use crate::a11y::{self, A11yExt as _};
use crate::motion::spring_standard;

// ---------------------------------------------------------------------------
// 常量与几何真值（纯函数，单测锚点）
// ---------------------------------------------------------------------------

/// 手柄 PM 半宽（PM_SliderLength+20 → 20×20 手柄的一半）。
pub const RANGE_SLIDER_HANDLE_PM_HALF: f64 = 10.0;
/// 手柄绘制半径（qMin(10, dim/2−1) = 9）。
pub const RANGE_SLIDER_HANDLE_PAINT_RADIUS: f64 = 9.0;
/// 槽厚。
pub const RANGE_SLIDER_GROOVE_THICKNESS: f64 = 4.0;
/// 刻度厚（沿主轴方向；径向恒 1px）。
pub const RANGE_SLIDER_TICK_THICKNESS: f64 = 4.0;
/// 刻度与槽的间隙。
pub const RANGE_SLIDER_TICK_GAP: f64 = 6.0;
/// 值气泡与手柄上缘的间隙（kGapAboveHandle）。
pub const RANGE_SLIDER_GAP_ABOVE_HANDLE: f64 = 4.0;
/// 槽两端内缩（源码 `/*kSliderHandlePmHalf*/2`）。
pub const RANGE_SLIDER_GROOVE_OFFSET: f64 = 2.0;
/// 横向最小行程（minimumSizeHint 主轴 = 24 + 2×10）。
pub const RANGE_SLIDER_MIN_EXTENT: f64 = 24.0;
/// 横向跨度（sizeHint 次轴 32；刻度上下各占 10 恰好容纳）。
pub const RANGE_SLIDER_CROSS_EXTENT: f64 = 32.0;
/// 缺省行程长（sizeHint 主轴 160）。
pub const RANGE_SLIDER_DEFAULT_LENGTH: f64 = 160.0;
/// 内圆半径：静止（9×0.55）。
pub const RANGE_SLIDER_INNER_NORMAL: f64 = 4.95;
/// 内圆半径：悬停（9×0.65）。
pub const RANGE_SLIDER_INNER_HOVERED: f64 = 5.85;
/// 内圆半径：按下（9×0.40）。
pub const RANGE_SLIDER_INNER_PRESSED: f64 = 3.60;
/// 内圆 accent alpha：按下 0.8（RangeSlider.qml indicator）。
pub const RANGE_SLIDER_INNER_ALPHA_PRESSED: f64 = 0.8;
/// 内圆 accent alpha：悬停 0.9020（RangeSlider.qml indicator）。
pub const RANGE_SLIDER_INNER_ALPHA_HOVERED: f64 = 0.9020;

/// 可用行程长 = 控件长 − 2×手柄半宽（availableLength；负值钳 0）。
pub fn range_slider_available_length(length: f64) -> f64 {
    (length - 2.0 * RANGE_SLIDER_HANDLE_PM_HALF).max(0.0)
}

/// 节点归一位置 [0,1]（ExRangeSliderNode::position；max==min → 0.0）。
pub fn range_slider_position(value: i32, min: i32, max: i32) -> f64 {
    if max == min {
        return 0.0;
    }
    f64::from(value - min) / f64::from(max - min)
}

/// 手柄沿主轴中心（positionOf：水平 = 半宽 + t×行程，垂直 = 半宽 +
/// (1−t)×行程——min 在底；退化（零行程/恒值域）→ 半宽）。
pub fn range_slider_handle_center(
    value: i32,
    min: i32,
    max: i32,
    length: f64,
    vertical: bool,
) -> f64 {
    let extent = range_slider_available_length(length);
    if extent <= 0.0 || max == min {
        return RANGE_SLIDER_HANDLE_PM_HALF;
    }
    let t = f64::from(value - min) / f64::from(max - min);
    let t = if vertical { 1.0 - t } else { t };
    RANGE_SLIDER_HANDLE_PM_HALF + t * extent
}

/// 位置 → 值（valueOfPosition：qRound 四舍五入、t 钳 [0,1]、退化 → min）。
pub fn range_slider_value_at(along: f64, min: i32, max: i32, length: f64, vertical: bool) -> i32 {
    let extent = range_slider_available_length(length);
    if extent <= 0.0 || max == min {
        return min;
    }
    let mut t = (along - RANGE_SLIDER_HANDLE_PM_HALF) / extent;
    if vertical {
        t = 1.0 - t;
    }
    let t = t.clamp(0.0, 1.0);
    (f64::from(min) + t * f64::from(max - min)).round() as i32
}

/// snap（snapValue：四舍五入到 step 整数倍再钳 [min,max]；step≤0 → 原值）。
pub fn range_slider_snap_value(value: i32, min: i32, max: i32, step: i32) -> i32 {
    if step <= 0 {
        return value;
    }
    let rel = value - min;
    let snapped = (rel / step) * step + if (rel % step) * 2 >= step { step } else { 0 };
    (min + snapped).clamp(min.min(max), min.max(max))
}

/// 节点 setValue 的钳制链（先钳值域，再按端序钳对侧：first = min(v, peer)、
/// second = max(v, peer)——拖动不换位）。
pub fn range_slider_node_value(value: i32, min: i32, max: i32, peer: i32, is_first: bool) -> i32 {
    let v = value.clamp(min.min(max), min.max(max));
    if is_first { v.min(peer) } else { v.max(peer) }
}

/// setRange 的双端重钳（second 先对旧 first 钳、first 再对新 second 钳，
/// ExRangeSlider::setRange 调序）。
pub fn range_slider_range_clamp(lower: i32, upper: i32, min: i32, max: i32) -> (i32, i32) {
    let upper = range_slider_node_value(upper, min, max, lower, false);
    let lower = range_slider_node_value(lower, min, max, upper, true);
    (lower, upper)
}

/// setValues：lower>upper 换位后双端钳值域。
pub fn range_slider_pair_clamp(mut lower: i32, mut upper: i32, min: i32, max: i32) -> (i32, i32) {
    if lower > upper {
        std::mem::swap(&mut lower, &mut upper);
    }
    let lo = min.min(max);
    let hi = min.max(max);
    (lower.clamp(lo, hi), upper.clamp(lo, hi))
}

/// 手柄圆命中（handleAt：r² 欧氏距离，双命中平局按 press 相对 lower 的
/// 轴向位置取侧，单命中直取，皆不中 → None）。
pub fn range_slider_handle_hit(
    x: f64,
    y: f64,
    lower: (f64, f64),
    upper: (f64, f64),
    radius: f64,
    horizontal: bool,
) -> Option<RangeHandle> {
    let r2 = radius * radius;
    let d2 = |c: (f64, f64)| (x - c.0) * (x - c.0) + (y - c.1) * (y - c.1);
    let (dl, du) = (d2(lower), d2(upper));
    let in_lower = dl <= r2;
    let in_upper = du <= r2;
    let pick = |dl: f64, du: f64| -> RangeHandle {
        if (dl - du).abs() < f64::EPSILON {
            let along = if horizontal { x } else { y };
            let lower_along = if horizontal { lower.0 } else { lower.1 };
            if along < lower_along {
                RangeHandle::Lower
            } else {
                RangeHandle::Upper
            }
        } else if dl < du {
            RangeHandle::Lower
        } else {
            RangeHandle::Upper
        }
    };
    if in_lower && in_upper {
        return Some(pick(dl, du));
    }
    if in_lower {
        return Some(RangeHandle::Lower);
    }
    if in_upper {
        return Some(RangeHandle::Upper);
    }
    None
}

/// 未命中手柄时的近端拾取（mousePressEvent fallback：轴向距离，平局按
/// 方向取侧——垂直 press>lower 朝 min 端（Lower），水平（非 RTL）
/// press<lower 取 Lower）。
pub fn range_slider_pick_nearest(
    dist_lower: f64,
    dist_upper: f64,
    along: f64,
    lower_along: f64,
    vertical: bool,
) -> RangeHandle {
    let towards_lower = if vertical {
        along > lower_along
    } else {
        along < lower_along
    };
    if (dist_lower - dist_upper).abs() < f64::EPSILON {
        if towards_lower {
            RangeHandle::Lower
        } else {
            RangeHandle::Upper
        }
    } else if dist_lower < dist_upper {
        RangeHandle::Lower
    } else {
        RangeHandle::Upper
    }
}

/// 键盘动作（keyPressEvent 逐分支直译；RTL 反向分支不建模）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeKeyAction {
    /// 活动手柄 ± delta（d 已含方向）。
    Step(i32),
    /// 切换活动手柄（不改值）。
    Switch(RangeHandle),
    /// Home：Lower → min / Upper → lower（落值由调用方按活动手柄取目标）。
    Minimize,
    /// End：Lower → upper / Upper → max。
    Maximize,
    /// 不消费（Tab/未知键走基类）。
    Ignore,
}

/// 键 → 动作（`key` 为 gpui keystroke 键名；step/page 钳 ≥1/≥step）。
pub fn range_slider_key_action(
    key: &str,
    horizontal: bool,
    step: i32,
    page: i32,
) -> RangeKeyAction {
    let step = step.max(1);
    let page = page.max(step);
    match key {
        "left" => {
            if horizontal {
                RangeKeyAction::Step(-step)
            } else {
                RangeKeyAction::Switch(RangeHandle::Lower)
            }
        }
        "right" => {
            if horizontal {
                RangeKeyAction::Step(step)
            } else {
                RangeKeyAction::Switch(RangeHandle::Upper)
            }
        }
        "up" => {
            if horizontal {
                RangeKeyAction::Switch(RangeHandle::Upper)
            } else {
                RangeKeyAction::Step(step)
            }
        }
        "down" => {
            if horizontal {
                RangeKeyAction::Switch(RangeHandle::Lower)
            } else {
                RangeKeyAction::Step(-step)
            }
        }
        "pageup" => RangeKeyAction::Step(page),
        "pagedown" => RangeKeyAction::Step(-page),
        "home" => RangeKeyAction::Minimize,
        "end" => RangeKeyAction::Maximize,
        _ => RangeKeyAction::Ignore,
    }
}

/// 刻度取值序列（paintEvent tick 循环：interval≤0 回退 max(1, singleStep)；
/// 从 min 步进 interval 直到 > max；恰达 max 画后即停；恒值域 → 空）。
pub fn range_slider_tick_values(min: i32, max: i32, interval: i32, single_step: i32) -> Vec<i32> {
    let interval = if interval <= 0 {
        single_step.max(1)
    } else {
        interval
    };
    let mut out = Vec::new();
    if max == min || interval <= 0 {
        return out;
    }
    let mut v = min;
    while v <= max {
        out.push(v);
        if v == max {
            break;
        }
        v += interval;
    }
    out
}

/// 活动区段带（paintEvent：两柄心沿主轴的 [min, max] 区间）。
pub fn range_slider_track_band(lower_c: f64, upper_c: f64) -> (f64, f64) {
    (lower_c.min(upper_c), lower_c.max(upper_c))
}

/// 内圆半径目标（syncInnerAnimation：禁用恒静止，按下优先于悬停）。
pub fn range_slider_inner_radius_target(pressed: bool, hovered: bool, disabled: bool) -> f64 {
    if disabled {
        RANGE_SLIDER_INNER_NORMAL
    } else if pressed {
        RANGE_SLIDER_INNER_PRESSED
    } else if hovered {
        RANGE_SLIDER_INNER_HOVERED
    } else {
        RANGE_SLIDER_INNER_NORMAL
    }
}

// ---------------------------------------------------------------------------
// 枚举
// ---------------------------------------------------------------------------

/// 手柄端（Qt Quick first/second；ExRangeSlider::Handle Lower/Upper）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeHandle {
    /// 下端（first，值 ≤ 对侧）。
    Lower,
    /// 上端（second，值 ≥ 对侧）。
    Upper,
}

/// 范围滑块方向（ExRangeSlider 构造器参数；缺省水平）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RangeSliderOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// snap 模式（ExRangeSlider::SnapMode）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RangeSliderSnapMode {
    /// 不吸附（缺省）。
    #[default]
    NoSnap,
    /// 按下跳值与拖动途中都吸附。
    SnapAlways,
    /// 仅松手时吸附（松手落值时 snapMode≠NoSnap 都吸附，本档途中不吸附）。
    SnapOnRelease,
}

// ---------------------------------------------------------------------------
// 状态
// ---------------------------------------------------------------------------

/// 范围滑块状态（调用方以 `cx.new` 持有；值域/步距可直接改字段或经 `set_*`
/// 钳制方法；交互态由元素事件侧维护）。
pub struct RangeSliderState {
    pub minimum: i32,
    pub maximum: i32,
    /// 下端值（first，≤ upper）。
    pub lower: i32,
    /// 上端值（second，≥ lower）。
    pub upper: i32,
    /// 单步（滚轮/方向键；≤0 在交互侧视作 1）。
    pub single_step: i32,
    /// 页步（PageUp/Down；< step 在交互侧视作 step）。
    pub page_step: i32,
    /// 活动手柄（滚轮/键盘目标；缺省 Lower）。
    pub active: RangeHandle,
    /// 按下中的手柄（拖拽/键盘步进期间）。
    pub pressed: Option<RangeHandle>,
    /// 悬停中的手柄。
    pub hovered: Option<RangeHandle>,
    /// 按下点相对柄心的偏移（拖动映射用；跳值按下时为 0）。
    pub press_offset: f64,
    focus: FocusHandle,
}

impl RangeSliderState {
    /// 创建状态（[0,100]，lower=0/upper=100——ExRangeSliderNode 构造初值）。
    pub fn new(cx: &mut App) -> Self {
        Self {
            minimum: 0,
            maximum: 100,
            lower: 0,
            upper: 100,
            single_step: 1,
            page_step: 10,
            active: RangeHandle::Lower,
            pressed: None,
            hovered: None,
            press_offset: 0.0,
            focus: cx.focus_handle(),
        }
    }

    /// 焦点句柄（键盘交互用）。
    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// setRange：min>max 换位；双端重钳（second 先 first 后）。
    pub fn set_range(&mut self, min: i32, max: i32) {
        let (lo, hi) = if min > max { (max, min) } else { (min, max) };
        self.minimum = lo;
        self.maximum = hi;
        let (lower, upper) = range_slider_range_clamp(self.lower, self.upper, lo, hi);
        self.lower = lower;
        self.upper = upper;
    }

    /// setValues：lower>upper 换位后双端钳值域。
    pub fn set_values(&mut self, lower: i32, upper: i32) {
        let (l, u) = range_slider_pair_clamp(lower, upper, self.minimum, self.maximum);
        self.lower = l;
        self.upper = u;
    }

    /// setLowerValue（节点钳制：≤ upper）。
    pub fn set_lower(&mut self, value: i32) {
        self.lower = range_slider_node_value(value, self.minimum, self.maximum, self.upper, true);
    }

    /// setUpperValue（节点钳制：≥ lower）。
    pub fn set_upper(&mut self, value: i32) {
        self.upper = range_slider_node_value(value, self.minimum, self.maximum, self.lower, false);
    }
}

// ---------------------------------------------------------------------------
// 控件
// ---------------------------------------------------------------------------

/// (lower, upper) 回调（valuesChanged / sliderMoved 语义）。
type RangePairCb = Rc<dyn Fn(i32, i32, &mut Window, &mut App) + 'static>;
/// 单值回调（lowerValueChanged / upperValueChanged 语义）。
type RangeValueCb = Rc<dyn Fn(i32, &mut Window, &mut App) + 'static>;
/// 手柄回调（sliderPressed / sliderReleased 语义）。
type RangeHandleCb = Rc<dyn Fn(RangeHandle, &mut Window, &mut App) + 'static>;

/// 事件闭包共享的回调束（apply 后依 Qt 源码次序派发）。
#[derive(Clone, Default)]
struct RangeCallbacks {
    on_lower_change: Option<RangeValueCb>,
    on_upper_change: Option<RangeValueCb>,
    on_values_change: Option<RangePairCb>,
    on_moved: Option<RangePairCb>,
    on_pressed: Option<RangeHandleCb>,
    on_released: Option<RangeHandleCb>,
}

/// 落值（setLower/UpperValueInternal 直译：值变才发端值/双值信号；
/// from_user 恒发 sliderMoved）。
fn range_slider_apply(
    state: &gpui_kit::Entity<RangeSliderState>,
    handle: RangeHandle,
    value: i32,
    from_user: bool,
    cbs: &RangeCallbacks,
    window: &mut Window,
    cx: &mut App,
) {
    let is_first = handle == RangeHandle::Lower;
    let snapshot = {
        let s = state.read(cx);
        (s.minimum, s.maximum, s.lower, s.upper)
    };
    let (min, max, lower, upper) = snapshot;
    let clamped = if is_first {
        range_slider_node_value(value, min, max, upper, true)
    } else {
        range_slider_node_value(value, min, max, lower, false)
    };
    let changed = clamped != if is_first { lower } else { upper };
    state.update(cx, |s, cx| {
        if is_first {
            s.lower = clamped;
        } else {
            s.upper = clamped;
        }
        cx.notify();
    });
    let (lower, upper) = {
        let s = state.read(cx);
        (s.lower, s.upper)
    };
    if changed {
        if is_first {
            if let Some(cb) = &cbs.on_lower_change {
                cb(clamped, window, cx);
            }
        } else if let Some(cb) = &cbs.on_upper_change {
            cb(clamped, window, cx);
        }
        if let Some(cb) = &cbs.on_values_change {
            cb(lower, upper, window, cx);
        }
    }
    if from_user && let Some(cb) = &cbs.on_moved {
        cb(lower, upper, window, cx);
    }
}

/// 拖拽载荷（gpui 拖动需要 Render 视图作载荷；id 逐实例判别——
/// DragMoveEvent 会派发给全部同型 handler，T5 判例）。
#[derive(Clone)]
struct RangeSliderDrag(ElementId);

impl Render for RangeSliderDrag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// 手柄绘制参数（阴影/外圆/描边/内圆基色 + 交互 alpha；inner 半径为
/// spring 插值，由 paint 闭包传入）。
struct RangeHandlePaint {
    center: (f64, f64),
    dark: bool,
    outer_fill: gpui_kit::Hsla,
    outer_stroke: gpui_kit::Hsla,
    inner_base: gpui_kit::Hsla,
    inner_alpha: f64,
    focus_ring_on: bool,
    focused: bool,
    is_top: bool,
    shadow_strength: f64,
}

/// 槽/活动段/刻度绘制快照（柄心与刻度中心在渲染期预算）。
struct RangePaint {
    vertical: bool,
    length: f64,
    lower_c: f64,
    upper_c: f64,
    groove: gpui_kit::Hsla,
    track: gpui_kit::Hsla,
    tick: gpui_kit::Hsla,
    tick_centers: Vec<f64>,
}

/// WinUI3 风格范围滑块（ExRangeSlider 语义直译）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct RangeSlider {
    id: ElementId,
    state: gpui_kit::Entity<RangeSliderState>,
    orientation: RangeSliderOrientation,
    /// 行程区长度（水平 = 宽，垂直 = 高；缺省 160）。
    length: f64,
    snap_mode: RangeSliderSnapMode,
    /// 刻度显隐（ExRangeSlider 构造器缺省 **true**）。
    tick_marks: bool,
    /// 刻度间隔（≤0 回退 max(1, singleStep)；缺省 10）。
    tick_interval: i32,
    /// 拖动实时落值（缺省 true；false 时松手才落值）。
    tracking: bool,
    /// 手柄焦点环（handleFocusRingEnabled，缺省 false）。
    focus_ring: bool,
    /// 值气泡（按下期间跟随被按手柄；SliderValueTipProperty 缺省关）。
    value_tip: bool,
    disabled: bool,
    /// 可访问名（缺省 `dtk.a11y.range_slider`）。
    label: Option<SharedString>,
    cbs: RangeCallbacks,
}

impl RangeSlider {
    /// 创建范围滑块（缺省：水平 160、tick 开/间隔 10、tracking、无 snap、
    /// 活动手柄 Lower）。
    pub fn new(id: impl Into<ElementId>, state: &gpui_kit::Entity<RangeSliderState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            orientation: RangeSliderOrientation::Horizontal,
            length: RANGE_SLIDER_DEFAULT_LENGTH,
            snap_mode: RangeSliderSnapMode::NoSnap,
            tick_marks: true,
            tick_interval: 10,
            tracking: true,
            focus_ring: false,
            value_tip: false,
            disabled: false,
            label: None,
            cbs: RangeCallbacks::default(),
        }
    }

    /// 方向。
    pub fn orientation(mut self, o: RangeSliderOrientation) -> Self {
        self.orientation = o;
        self
    }

    /// 行程区长度（水平 = 宽 / 垂直 = 高）。
    pub fn length(mut self, length: f64) -> Self {
        self.length = length;
        self
    }

    /// snap 模式。
    pub fn snap_mode(mut self, mode: RangeSliderSnapMode) -> Self {
        self.snap_mode = mode;
        self
    }

    /// 刻度显隐（构造器缺省开）。
    pub fn tick_marks(mut self, on: bool) -> Self {
        self.tick_marks = on;
        self
    }

    /// 刻度间隔（≤0 回退 max(1, singleStep)）。
    pub fn tick_interval(mut self, interval: i32) -> Self {
        self.tick_interval = interval;
        self
    }

    /// 拖动实时落值（false = 松手才落值，Qt tracking 关）。
    pub fn tracking(mut self, on: bool) -> Self {
        self.tracking = on;
        self
    }

    /// 手柄焦点环（hasFocus 且为顶层手柄时绘制）。
    pub fn focus_ring(mut self, on: bool) -> Self {
        self.focus_ring = on;
        self
    }

    /// 值气泡：按下期间在被按手柄上方（水平）/左侧（垂直）跟随显示。
    pub fn value_tip(mut self, on: bool) -> Self {
        self.value_tip = on;
        self
    }

    /// 禁用态。
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 可访问名（缺省 `dtk.a11y.range_slider`）。
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// 下端值变化回调（lowerValueChanged）。
    pub fn on_lower_change(mut self, cb: impl Fn(i32, &mut Window, &mut App) + 'static) -> Self {
        self.cbs.on_lower_change = Some(Rc::new(cb));
        self
    }

    /// 上端值变化回调（upperValueChanged）。
    pub fn on_upper_change(mut self, cb: impl Fn(i32, &mut Window, &mut App) + 'static) -> Self {
        self.cbs.on_upper_change = Some(Rc::new(cb));
        self
    }

    /// 双值变化回调（valuesChanged）。
    pub fn on_values_change(
        mut self,
        cb: impl Fn(i32, i32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.cbs.on_values_change = Some(Rc::new(cb));
        self
    }

    /// 用户拖动/滚轮/键盘移动回调（sliderMoved；tracking 关的拖动携带
    /// 候选值）。
    pub fn on_moved(mut self, cb: impl Fn(i32, i32, &mut Window, &mut App) + 'static) -> Self {
        self.cbs.on_moved = Some(Rc::new(cb));
        self
    }

    /// 按下回调（sliderPressed）。
    pub fn on_pressed(mut self, cb: impl Fn(RangeHandle, &mut Window, &mut App) + 'static) -> Self {
        self.cbs.on_pressed = Some(Rc::new(cb));
        self
    }

    /// 松手回调（sliderReleased）。
    pub fn on_released(
        mut self,
        cb: impl Fn(RangeHandle, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.cbs.on_released = Some(Rc::new(cb));
        self
    }

    /// 控件整体尺寸（水平 = (length, 32)；垂直 = (32, length)）。
    pub fn outer_size(&self) -> (f64, f64) {
        match self.orientation {
            RangeSliderOrientation::Horizontal => (self.length, RANGE_SLIDER_CROSS_EXTENT),
            RangeSliderOrientation::Vertical => (RANGE_SLIDER_CROSS_EXTENT, self.length),
        }
    }
}

impl RenderOnce for RangeSlider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_theme().color_type().is_dark();
        let vertical = self.orientation == RangeSliderOrientation::Vertical;
        let horizontal = !vertical;
        let length = self.length;
        let disabled = self.disabled;
        let snap_mode = self.snap_mode;
        let tracking = self.tracking;

        let st = self.state.read(cx);
        let (min, max, lower, upper) = (st.minimum, st.maximum, st.lower, st.upper);
        let single_step = st.single_step;
        let active = st.active;
        let pressed = st.pressed;
        let hovered = st.hovered;
        let focus = st.focus_handle();
        let focused = !disabled && focus.is_focused(window);

        // 交互目标（syncInnerAnimation；禁用恒静止）。
        let lower_pressed = pressed == Some(RangeHandle::Lower);
        let upper_pressed = pressed == Some(RangeHandle::Upper);
        let lower_hovered = hovered == Some(RangeHandle::Lower) || lower_pressed;
        let upper_hovered = hovered == Some(RangeHandle::Upper) || upper_pressed;
        let lower_target = range_slider_inner_radius_target(lower_pressed, lower_hovered, disabled);
        let upper_target = range_slider_inner_radius_target(upper_pressed, upper_hovered, disabled);
        let inner_alpha = |h: RangeHandle| {
            if disabled {
                1.0
            } else if pressed == Some(h) {
                RANGE_SLIDER_INNER_ALPHA_PRESSED
            } else if hovered == Some(h) {
                RANGE_SLIDER_INNER_ALPHA_HOVERED
            } else {
                1.0
            }
        };

        // 色板（WINUI3Colors 亮/暗逐位；accent = Highlight，crate 口径）。
        let group = if disabled {
            ColorGroup::Disabled
        } else {
            ColorGroup::Normal
        };
        let accent = p.q(group, Role::Highlight);
        let alpha_of = |c: DtkColor, a: f64| DtkColor { a: c.a * a, ..c };
        let (strong_fill, stroke_secondary, fill_solid, accent_disabled) = if dark {
            (
                DtkColor::from_rgba8(0xFF, 0xFF, 0xFF, 0x8B),
                DtkColor::from_rgba8(0xFF, 0xFF, 0xFF, 0x18),
                DtkColor::from_rgba8(0x45, 0x45, 0x45, 0xFF),
                DtkColor::from_rgba8(0xFF, 0xFF, 0xFF, 0x28),
            )
        } else {
            (
                DtkColor::from_rgba8(0x00, 0x00, 0x00, 0x72),
                DtkColor::from_rgba8(0x00, 0x00, 0x00, 0x29),
                DtkColor::from_rgba8(0xFF, 0xFF, 0xFF, 0xFF),
                DtkColor::from_rgba8(0x00, 0x00, 0x00, 0x37),
            )
        };
        let groove = alpha_of(strong_fill, if disabled { 0.6 } else { 1.0 }).to_hsla();
        let track = if disabled {
            strong_fill.to_hsla()
        } else {
            accent.to_hsla()
        };
        let tick = p.q(group, Role::WindowText).to_hsla();
        let inner_base = if disabled { accent_disabled } else { accent }.to_hsla();

        let lower_c = range_slider_handle_center(lower, min, max, length, vertical);
        let upper_c = range_slider_handle_center(upper, min, max, length, vertical);
        let tick_centers = if self.tick_marks {
            range_slider_tick_values(min, max, self.tick_interval, single_step)
                .into_iter()
                .map(|v| range_slider_handle_center(v, min, max, length, vertical))
                .collect()
        } else {
            Vec::new()
        };
        let paint = RangePaint {
            vertical,
            length,
            lower_c,
            upper_c,
            groove,
            track,
            tick,
            tick_centers,
        };

        // 顶层手柄（按下优先，否则活动手柄）——后画者在上。
        let top = pressed.unwrap_or(active);

        // 实例判别串（T5 判例：a11y NodeId / spring 键同源撞车——同 state
        // 多实例必须以全部可见/行为差异判别）。
        let inst = format!(
            "{:?}-{}-{:?}-{}-{}-{}-{}-{}-{}",
            self.orientation,
            length as i32,
            self.snap_mode,
            self.tick_marks as u8,
            self.tick_interval,
            self.tracking as u8,
            self.focus_ring as u8,
            self.value_tip as u8,
            disabled as u8,
        );
        let area_id = ElementId::from((self.id.clone(), SharedString::from(format!("area-{inst}"))));
        let drag_id = ElementId::from((self.id.clone(), SharedString::from(format!("drag-{inst}"))));
        let drag_id_move = drag_id.clone();

        let a11y_id = a11y::id("range_slider", &self.id.to_string());
        let a11y_label = self
            .label
            .clone()
            .unwrap_or_else(|| a11y::label(a11y::KEY_RANGE_SLIDER));

        // 行程区 bounds（prepaint 捕获，事件坐标映射用）。
        let bounds_cell = Rc::new(Cell::new(Bounds::default()));

        // 基础层（槽 + 活动段 + 刻度）。
        let base_layer = canvas(
            {
                let bounds = bounds_cell.clone();
                move |b: Bounds<Pixels>, _, _| bounds.set(b)
            },
            {
                let paint = paint;
                move |bounds, _, window, _| paint_range_base(window, bounds, &paint)
            },
        )
        .absolute()
        .inset_0();

        // 手柄层：启用走双 spring（内圆半径重定向）；禁用静态。
        let mk_handle_layer = |handle: RangeHandle,
                               target: f64,
                               alpha: f64,
                               spring_key: &'static str|
         -> AnyElement {
            let along_c = if handle == RangeHandle::Lower {
                lower_c
            } else {
                upper_c
            };
            let hp = RangeHandlePaint {
                // 水平 = (沿轴, 跨轴 16)；垂直 = (跨轴 16, 沿轴)——沿轴恒为
                // 中心偶对的 y（首版垂直把沿轴放进 x，手柄画出行程区，实机
                // 抓出修复）。
                center: if vertical {
                    (RANGE_SLIDER_CROSS_EXTENT / 2.0, along_c)
                } else {
                    (along_c, RANGE_SLIDER_CROSS_EXTENT / 2.0)
                },
                dark,
                outer_fill: fill_solid.to_hsla(),
                outer_stroke: stroke_secondary.to_hsla(),
                inner_base,
                inner_alpha: alpha,
                focus_ring_on: self.focus_ring,
                focused,
                is_top: top == handle,
                shadow_strength: if dark { 1.0 } else { 0.7 },
            };
            if disabled {
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| paint_range_handle(window, bounds, &hp, target),
                )
                .absolute()
                .inset_0()
                .into_any_element()
            } else {
                let spring_id = ElementId::from((
                    self.id.clone(),
                    SharedString::from(format!("{spring_key}-{inst}")),
                ));
                div()
                    .absolute()
                    .inset_0()
                    .with_spring(
                        spring_id,
                        SpringAnimation::new(spring_standard())
                            .to(target as f32)
                            .from(target as f32),
                        move |el, animated: f32| {
                            el.child(
                                canvas(
                                    |_, _, _| (),
                                    move |bounds, _, window, _| {
                                        paint_range_handle(
                                            window,
                                            bounds,
                                            &hp,
                                            f64::from(animated),
                                        )
                                    },
                                )
                                .absolute()
                                .inset_0(),
                            )
                        },
                    )
                    .into_any_element()
            }
        };

        let lower_layer =
            mk_handle_layer(RangeHandle::Lower, lower_target, inner_alpha(RangeHandle::Lower), "lower-inner");
        let upper_layer =
            mk_handle_layer(RangeHandle::Upper, upper_target, inner_alpha(RangeHandle::Upper), "upper-inner");
        let mut handle_layers: Vec<AnyElement> = if top == RangeHandle::Lower {
            vec![upper_layer, lower_layer]
        } else {
            vec![lower_layer, upper_layer]
        };

        // 值气泡（按下期间跟随被按手柄；水平 = 手柄上方居中、垂直 = 左侧
        // 垂直居中；视觉 = T5 DTK DFloatingWidget 口径，Normal 档）。
        if self.value_tip && !disabled && let Some(h) = pressed {
            let value = if h == RangeHandle::Lower { lower } else { upper };
            let text = value.to_string();
            let font_family = cx.dtk_font().effective_family();
            let text_w = crate::tabbar::measure_text_width(
                window,
                &text,
                &font_family,
                crate::selectors::SLIDER_TIP_FONT_SIZE,
            );
            let mode = crate::sizemode::SizeMode::Normal;
            let (w, bh) = crate::selectors::slider_tip_size(text_w, mode);
            let center = if h == RangeHandle::Lower { lower_c } else { upper_c };
            let m = crate::selectors::slider_tip_padding_for(mode);
            let (bx, by) = if horizontal {
                (
                    crate::selectors::slider_tip_offset_x(center, w, length, m),
                    RANGE_SLIDER_CROSS_EXTENT / 2.0
                        - RANGE_SLIDER_HANDLE_PAINT_RADIUS
                        - RANGE_SLIDER_GAP_ABOVE_HANDLE
                        - bh,
                )
            } else {
                (
                    RANGE_SLIDER_CROSS_EXTENT / 2.0
                        - RANGE_SLIDER_HANDLE_PAINT_RADIUS
                        - RANGE_SLIDER_GAP_ABOVE_HANDLE
                        - w,
                    center - bh / 2.0,
                )
            };
            handle_layers.push(
                div()
                    .absolute()
                    .left(px(bx as f32))
                    .top(px(by as f32))
                    .w(px(w as f32))
                    .h(px(bh as f32))
                    .rounded(px(crate::selectors::slider_tip_radius_for(mode) as f32))
                    .bg(accent.to_hsla())
                    .border_1()
                    .border_color(crate::floating::floating_border_color(&p))
                    .shadow(vec![crate::floating::floating_box_shadow(mode)])
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_size(px(crate::selectors::SLIDER_TIP_FONT_SIZE as f32))
                            .line_height(px(crate::selectors::SLIDER_TIP_LINE_HEIGHT as f32))
                            .text_color(p.q(ColorGroup::Normal, Role::HighlightedText).to_hsla())
                            .child(text),
                    )
                    .into_any_element(),
            );
        }

        // 事件闭包克隆（每闭包独立句柄）。
        let state_down = self.state.clone();
        let state_drag = self.state.clone();
        let state_up = self.state.clone();
        let state_up_out = self.state.clone();
        let state_hover_leave = self.state.clone();
        let state_scroll = self.state.clone();
        let state_key = self.state.clone();
        let state_key_up = self.state.clone();
        let state_mm = self.state.clone();
        let cbs_down = self.cbs.clone();
        let cbs_drag = self.cbs.clone();
        let cbs_up = self.cbs.clone();
        let cbs_scroll = self.cbs.clone();
        let cbs_key = self.cbs.clone();
        let bounds_down = bounds_cell.clone();
        let bounds_drag = bounds_cell.clone();
        let bounds_up = bounds_cell.clone();
        let bounds_mm = bounds_cell.clone();

        let mut area = div()
            .id(area_id.clone())
            .a11y_role(a11y::Role::Slider)
            .a11y_id(a11y_id)
            .a11y_label(a11y_label)
            .aria_orientation(if vertical {
                gpui_kit::Orientation::Vertical
            } else {
                gpui_kit::Orientation::Horizontal
            })
            .aria_numeric_value(f64::from(lower))
            .aria_min_numeric_value(f64::from(min))
            .aria_max_numeric_value(f64::from(max))
            .relative()
            .w(px(if vertical {
                RANGE_SLIDER_CROSS_EXTENT as f32
            } else {
                length as f32
            }))
            .h(px(if vertical {
                length as f32
            } else {
                RANGE_SLIDER_CROSS_EXTENT as f32
            }))
            .flex_shrink_0()
            .child(base_layer);
        for layer in handle_layers {
            area = area.child(layer);
        }

        if !disabled {
            area = area
                .cursor_pointer()
                .track_focus(&focus)
                .on_mouse_down(gpui_kit::MouseButton::Left, {
                    move |event: &gpui_kit::MouseDownEvent, window, cx| {
                        let b = bounds_down.get();
                        let (w, h) = (f64::from(b.size.width), f64::from(b.size.height));
                        if w <= 0.0 || h <= 0.0 {
                            return;
                        }
                        let x = f64::from(event.position.x - b.origin.x);
                        let y = f64::from(event.position.y - b.origin.y);
                        let along = if horizontal { x } else { y };
                        let (min, max, lower, upper, step) = {
                            let s = state_down.read(cx);
                            (s.minimum, s.maximum, s.lower, s.upper, s.single_step)
                        };
                        let lx = range_slider_handle_center(lower, min, max, length, vertical);
                        let ux = range_slider_handle_center(upper, min, max, length, vertical);
                        let cross = h / 2.0;
                        let (lower_pt, upper_pt) = if horizontal {
                            ((lx, cross), (ux, cross))
                        } else {
                            ((cross, lx), (cross, ux))
                        };
                        let on_handle = range_slider_handle_hit(
                            x,
                            y,
                            lower_pt,
                            upper_pt,
                            RANGE_SLIDER_HANDLE_PAINT_RADIUS,
                            horizontal,
                        );
                        let hit = on_handle.unwrap_or_else(|| {
                            range_slider_pick_nearest(
                                (along - lx).abs(),
                                (along - ux).abs(),
                                along,
                                lx,
                                vertical,
                            )
                        });
                        let mut offset = along - if hit == RangeHandle::Lower { lx } else { ux };
                        // 未命中手柄：跳值按下（SnapAlways 先吸附），offset 清零。
                        if on_handle.is_none() {
                            let mut v = range_slider_value_at(along, min, max, length, vertical);
                            if snap_mode == RangeSliderSnapMode::SnapAlways {
                                v = range_slider_snap_value(v, min, max, step);
                            }
                            range_slider_apply(&state_down, hit, v, true, &cbs_down, window, cx);
                            offset = 0.0;
                        }
                        state_down.update(cx, |s, cx| {
                            s.pressed = Some(hit);
                            s.active = hit;
                            s.press_offset = offset;
                            cx.notify();
                        });
                        if let Some(cb) = &cbs_down.on_pressed {
                            cb(hit, window, cx);
                        }
                    }
                })
                .on_drag(RangeSliderDrag(drag_id.clone()), |drag, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| drag.clone())
                })
                .on_drag_move(move |event: &DragMoveEvent<RangeSliderDrag>, window, cx| {
                    if event.drag(cx).0 != drag_id_move {
                        return;
                    }
                    let (handle, offset) = {
                        let s = state_drag.read(cx);
                        match s.pressed {
                            Some(h) => (h, s.press_offset),
                            None => return,
                        }
                    };
                    let b = bounds_drag.get();
                    let (w, h) = (f64::from(b.size.width), f64::from(b.size.height));
                    if w <= 0.0 || h <= 0.0 {
                        return;
                    }
                    let x = f64::from(event.event.position.x - b.origin.x);
                    let y = f64::from(event.event.position.y - b.origin.y);
                    let along = (if horizontal { x } else { y }) - offset;
                    let (min, max, lower, upper, step) = {
                        let s = state_drag.read(cx);
                        (s.minimum, s.maximum, s.lower, s.upper, s.single_step)
                    };
                    let mut v = range_slider_value_at(along, min, max, length, vertical);
                    if snap_mode == RangeSliderSnapMode::SnapAlways {
                        v = range_slider_snap_value(v, min, max, step);
                    }
                    if tracking {
                        range_slider_apply(&state_drag, handle, v, true, &cbs_drag, window, cx);
                    } else if let Some(cb) = &cbs_drag.on_moved {
                        // tracking 关：只报候选值，不改值（mouseMoveEvent）。
                        let (l, u) = if handle == RangeHandle::Lower {
                            (v, upper)
                        } else {
                            (lower, v)
                        };
                        cb(l, u, window, cx);
                    }
                })
                .on_mouse_up(gpui_kit::MouseButton::Left, {
                    move |event: &gpui_kit::MouseUpEvent, window, cx| {
                        let released = match state_up.read(cx).pressed {
                            Some(h) => h,
                            None => return,
                        };
                        let b = bounds_up.get();
                        let (w, h) = (f64::from(b.size.width), f64::from(b.size.height));
                        if w <= 0.0 || h <= 0.0 {
                            return;
                        }
                        let x = f64::from(event.position.x - b.origin.x);
                        let y = f64::from(event.position.y - b.origin.y);
                        let (min, max, step, offset) = {
                            let s = state_up.read(cx);
                            (s.minimum, s.maximum, s.single_step, s.press_offset)
                        };
                        let along = (if horizontal { x } else { y }) - offset;
                        let mut v = range_slider_value_at(along, min, max, length, vertical);
                        if snap_mode != RangeSliderSnapMode::NoSnap {
                            v = range_slider_snap_value(v, min, max, step);
                        }
                        range_slider_apply(&state_up, released, v, true, &cbs_up, window, cx);
                        // 松手后按当前位置重算悬停（mouseReleaseEvent 语义）。
                        let hovered = {
                            let s = state_up.read(cx);
                            let lx =
                                range_slider_handle_center(s.lower, s.minimum, s.maximum, length, vertical);
                            let ux =
                                range_slider_handle_center(s.upper, s.minimum, s.maximum, length, vertical);
                            let cross = h / 2.0;
                            let (lower_pt, upper_pt) = if horizontal {
                                ((lx, cross), (ux, cross))
                            } else {
                                ((cross, lx), (cross, ux))
                            };
                            range_slider_handle_hit(
                                x,
                                y,
                                lower_pt,
                                upper_pt,
                                RANGE_SLIDER_HANDLE_PAINT_RADIUS,
                                horizontal,
                            )
                        };
                        state_up.update(cx, |s, cx| {
                            s.pressed = None;
                            s.hovered = hovered;
                            cx.notify();
                        });
                        if let Some(cb) = &cbs_up.on_released {
                            cb(released, window, cx);
                        }
                    }
                })
                .on_mouse_up_out(gpui_kit::MouseButton::Left, move |_, _, cx| {
                    // 拖出控件后松手：只清按下态不落值（Qt 抓取语义的 gpui
                    // 近似；tracking 开时值已是最后拖动值）。
                    state_up_out.update(cx, |s, cx| {
                        if s.pressed.is_some() {
                            s.pressed = None;
                            cx.notify();
                        }
                    });
                })
                .on_hover(move |entered: &bool, _, cx| {
                    if *entered {
                        return;
                    }
                    // HoverLeave（HoverEnter 交由 on_mouse_move 重算）。
                    state_hover_leave.update(cx, |s, cx| {
                        if s.hovered.is_some() {
                            s.hovered = None;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_move(move |event: &gpui_kit::MouseMoveEvent, _, cx| {
                    // 按下期间不重算悬停（mouseMoveEvent pressed 分支）。
                    if state_mm.read(cx).pressed.is_some() {
                        return;
                    }
                    let b = bounds_mm.get();
                    let (w, h) = (f64::from(b.size.width), f64::from(b.size.height));
                    if w <= 0.0 || h <= 0.0 {
                        return;
                    }
                    let x = f64::from(event.position.x - b.origin.x);
                    let y = f64::from(event.position.y - b.origin.y);
                    let now = {
                        let s = state_mm.read(cx);
                        let lx = range_slider_handle_center(s.lower, s.minimum, s.maximum, length, vertical);
                        let ux = range_slider_handle_center(s.upper, s.minimum, s.maximum, length, vertical);
                        let cross = h / 2.0;
                        let (lower_pt, upper_pt) = if horizontal {
                            ((lx, cross), (ux, cross))
                        } else {
                            ((cross, lx), (cross, ux))
                        };
                        range_slider_handle_hit(
                            x,
                            y,
                            lower_pt,
                            upper_pt,
                            RANGE_SLIDER_HANDLE_PAINT_RADIUS,
                            horizontal,
                        )
                    };
                    state_mm.update(cx, |s, cx| {
                        if s.hovered != now {
                            s.hovered = now;
                            cx.notify();
                        }
                    });
                })
                .on_scroll(move |event: &gpui_kit::ScrollEvent, window, cx| {
                    let dy = match event.delta {
                        ScrollDelta::Pixels(pt) => f64::from(pt.y),
                        ScrollDelta::Lines(lines) => f64::from(lines.y) * 40.0,
                    };
                    if dy == 0.0 {
                        return;
                    }
                    // Qt scrollByDelta：delta>0（上滚）→ 值增；对活动手柄。
                    let (handle, current, step) = {
                        let s = state_scroll.read(cx);
                        if s.active == RangeHandle::Lower {
                            (RangeHandle::Lower, s.lower, s.single_step)
                        } else {
                            (RangeHandle::Upper, s.upper, s.single_step)
                        }
                    };
                    let v = current + if dy > 0.0 { step.max(1) } else { -step.max(1) };
                    range_slider_apply(&state_scroll, handle, v, true, &cbs_scroll, window, cx);
                })
                .on_key_down(move |event: &gpui_kit::KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let (act, active, lower, upper, min, max) = {
                        let s = state_key.read(cx);
                        (
                            range_slider_key_action(key, horizontal, s.single_step, s.page_step),
                            s.active,
                            s.lower,
                            s.upper,
                            s.minimum,
                            s.maximum,
                        )
                    };
                    match act {
                        RangeKeyAction::Ignore => return,
                        RangeKeyAction::Switch(h) => {
                            state_key.update(cx, |s, cx| {
                                s.active = h;
                                cx.notify();
                            });
                        }
                        RangeKeyAction::Step(d) => {
                            let current = if active == RangeHandle::Lower { lower } else { upper };
                            state_key.update(cx, |s, cx| {
                                // 按方向键期间手柄呈按下视觉（setPressedHandle
                                // (activeHandle)；keyRelease 清除）。
                                s.pressed = Some(active);
                                cx.notify();
                            });
                            range_slider_apply(
                                &state_key,
                                active,
                                current + d,
                                true,
                                &cbs_key,
                                window,
                                cx,
                            );
                        }
                        RangeKeyAction::Minimize => {
                            let (h, v) = if active == RangeHandle::Lower {
                                (RangeHandle::Lower, min)
                            } else {
                                (RangeHandle::Upper, lower)
                            };
                            range_slider_apply(&state_key, h, v, true, &cbs_key, window, cx);
                        }
                        RangeKeyAction::Maximize => {
                            let (h, v) = if active == RangeHandle::Lower {
                                (RangeHandle::Lower, upper)
                            } else {
                                (RangeHandle::Upper, max)
                            };
                            range_slider_apply(&state_key, h, v, true, &cbs_key, window, cx);
                        }
                    }
                    cx.stop_propagation();
                })
                .on_key_up(move |_, _, cx| {
                    // keyReleaseEvent：清除键盘按下的按下视觉。
                    state_key_up.update(cx, |s, cx| {
                        if s.pressed.is_some() {
                            s.pressed = None;
                            cx.notify();
                        }
                    });
                });
        }

        area
    }
}

// ---------------------------------------------------------------------------
// 绘制
// ---------------------------------------------------------------------------

/// 实心圆（等边全圆角矩形 ≈ 圆，SDF AA）。
fn paint_circle(window: &mut Window, cx: f32, cy: f32, r: f32, color: gpui_kit::Hsla) {
    if r <= 0.0 || color.a <= 0.001 {
        return;
    }
    window.paint_quad(quad(
        Bounds::new(point(px(cx - r), px(cy - r)), size(px(2.0 * r), px(2.0 * r))),
        Corners::all(px(r)),
        color,
        Edges::all(px(0.0)),
        gpui_kit::Hsla::default(),
        BorderStyle::default(),
    ));
}

/// 描边圆（transparent 填充 + 1px 边）。
fn paint_circle_stroke(window: &mut Window, cx: f32, cy: f32, r: f32, color: gpui_kit::Hsla) {
    if r <= 0.0 || color.a <= 0.001 {
        return;
    }
    window.paint_quad(quad(
        Bounds::new(point(px(cx - r), px(cy - r)), size(px(2.0 * r), px(2.0 * r))),
        Corners::all(px(r)),
        hsla(0.0, 0.0, 0.0, 0.0),
        Edges::all(px(1.0)),
        color,
        BorderStyle::default(),
    ));
}

/// 槽 + 活动段 + 刻度（paintEvent 静态层；bounds = 控件区）。
fn paint_range_base(window: &mut Window, bounds: Bounds<Pixels>, paint: &RangePaint) {
    let o = bounds.origin;
    let (w, h) = (f64::from(bounds.size.width), f64::from(bounds.size.height));
    let length = paint.length;
    let off = RANGE_SLIDER_GROOVE_OFFSET;
    let thick = RANGE_SLIDER_GROOVE_THICKNESS;
    let ox = f64::from(o.x);
    let oy = f64::from(o.y);
    let mut quad_rect = |x: f64, y: f64, qw: f64, qh: f64, radius: f64, color: gpui_kit::Hsla| {
        if qw <= 0.0 || qh <= 0.0 || color.a <= 0.001 {
            return;
        }
        window.paint_quad(quad(
            Bounds::new(
                point(px((ox + x) as f32), px((oy + y) as f32)),
                size(px(qw as f32), px(qh as f32)),
            ),
            Corners::all(px(radius as f32)),
            color,
            Edges::all(px(0.0)),
            gpui_kit::Hsla::default(),
            BorderStyle::default(),
        ));
    };

    // 槽（内缩 2、厚 4、横向居中）。
    let groove = if paint.vertical {
        (w / 2.0 - thick / 2.0, off, thick, (length - 2.0 * off).max(0.0))
    } else {
        (off, h / 2.0 - thick / 2.0, (length - 2.0 * off).max(0.0), thick)
    };
    quad_rect(groove.0, groove.1, groove.2, groove.3, thick / 2.0, paint.groove);

    // 活动段（两柄心之间，钳进槽带；handleCenter 退化时柄在半宽处）。
    let (a, b) = range_slider_track_band(paint.lower_c, paint.upper_c);
    let hi = (length - off).max(off);
    if paint.vertical {
        let (y0, y1) = (a.clamp(off, hi), b.clamp(off, hi));
        quad_rect(groove.0, y0, thick, y1 - y0, thick / 2.0, paint.track);
    } else {
        let (x0, x1) = (a.clamp(off, hi), b.clamp(off, hi));
        quad_rect(x0, groove.1, x1 - x0, thick, thick / 2.0, paint.track);
    }

    // 刻度（1px × 4px，槽两侧各一，隙 6）。
    for c in &paint.tick_centers {
        if paint.vertical {
            let cy = *c;
            let xl = w / 2.0 - thick / 2.0 - RANGE_SLIDER_TICK_GAP - RANGE_SLIDER_TICK_THICKNESS;
            let xr = w / 2.0 + thick / 2.0 + RANGE_SLIDER_TICK_GAP;
            quad_rect(xl, cy - 0.5, RANGE_SLIDER_TICK_THICKNESS, 1.0, 0.0, paint.tick);
            quad_rect(xr, cy - 0.5, RANGE_SLIDER_TICK_THICKNESS, 1.0, 0.0, paint.tick);
        } else {
            let cxf = *c;
            let yt = h / 2.0 - thick / 2.0 - RANGE_SLIDER_TICK_GAP - RANGE_SLIDER_TICK_THICKNESS;
            let yb = h / 2.0 + thick / 2.0 + RANGE_SLIDER_TICK_GAP;
            quad_rect(cxf - 0.5, yt, 1.0, RANGE_SLIDER_TICK_THICKNESS, 0.0, paint.tick);
            quad_rect(cxf - 0.5, yb, 1.0, RANGE_SLIDER_TICK_THICKNESS, 0.0, paint.tick);
        }
    }
}

/// 手柄（阴影 5 层同心圆 + 外圆 + 内圆 + 描边 + 可选焦点环；`inner` 为
/// spring 插值后的内圆半径）。
fn paint_range_handle(window: &mut Window, bounds: Bounds<Pixels>, hp: &RangeHandlePaint, inner: f64) {
    let o = bounds.origin;
    let (cx, cy) = (
        (f64::from(o.x) + hp.center.0) as f32,
        (f64::from(o.y) + hp.center.1) as f32,
    );
    let r = RANGE_SLIDER_HANDLE_PAINT_RADIUS as f32;

    // 阴影：i=5..1 顺画（α = round(40/i)×strength，半径 9+i×0.8，同心）。
    for i in (1..=5u32).rev() {
        let alpha = ((40.0 / f64::from(i)) * hp.shadow_strength).round() / 255.0;
        let sr = (RANGE_SLIDER_HANDLE_PAINT_RADIUS + f64::from(i) * 0.8) as f32;
        paint_circle(window, cx, cy, sr, hsla(0.0, 0.0, 0.0, alpha as f32));
    }

    // 外圆 + 内圆 + 描边（1px 于 r+0.5）。
    paint_circle(window, cx, cy, r, hp.outer_fill);
    let inner_color = gpui_kit::Hsla {
        a: hp.inner_base.a * hp.inner_alpha as f32,
        ..hp.inner_base
    };
    paint_circle(window, cx, cy, inner as f32, inner_color);
    paint_circle_stroke(window, cx, cy, r + 0.5, hp.outer_stroke);

    // 焦点环（缺省关；accent α 暗 200/亮 130；quad 描边恒 1px → 双圈近似
    // 2px，外圈 r+2 / 内圈 r+1）。
    if hp.focus_ring_on && hp.focused && hp.is_top {
        let ring_a = if hp.dark { 200.0 / 255.0 } else { 130.0 / 255.0 };
        let ring = gpui_kit::Hsla {
            a: ring_a as f32,
            ..hp.inner_base
        };
        paint_circle_stroke(window, cx, cy, r + 2.0, ring);
        paint_circle_stroke(window, cx, cy, r + 1.0, ring);
    }
}

// ---------------------------------------------------------------------------
// 单测（真值锚点；verify 过滤 `range_slider`）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_slider_position_value_roundtrip() {
        // 水平：0 → 半宽 10，100 → 行程末端，50 → 中点。
        assert!((range_slider_handle_center(0, 0, 100, 160.0, false) - 10.0).abs() < 1e-9);
        assert!((range_slider_handle_center(100, 0, 100, 160.0, false) - 150.0).abs() < 1e-9);
        assert!((range_slider_handle_center(50, 0, 100, 160.0, false) - 80.0).abs() < 1e-9);
        // 垂直：min 在底（半宽 + (1−0)×行程），max 在顶（半宽）。
        assert!((range_slider_handle_center(0, 0, 100, 160.0, true) - 150.0).abs() < 1e-9);
        assert!((range_slider_handle_center(100, 0, 100, 160.0, true) - 10.0).abs() < 1e-9);
        // 往返：中心 → 值 → 中心。
        for v in [0i32, 7, 33, 50, 66, 99, 100] {
            let c = range_slider_handle_center(v, 0, 100, 160.0, false);
            assert_eq!(range_slider_value_at(c, 0, 100, 160.0, false), v);
        }
        // 退化：零行程 / 恒值域。
        assert!((range_slider_handle_center(5, 0, 100, 15.0, false) - 10.0).abs() < 1e-9);
        assert_eq!(range_slider_value_at(50.0, 7, 7, 160.0, false), 7);
        assert!((range_slider_position(42, 7, 7) - 0.0).abs() < 1e-9);
        // 越界钳 [0,1]。
        assert_eq!(range_slider_value_at(-30.0, 0, 100, 160.0, false), 0);
        assert_eq!(range_slider_value_at(999.0, 0, 100, 160.0, false), 100);
        // qRound 语义（四舍五入到最近值）。
        assert_eq!(range_slider_value_at(10.0 + 0.335 * 140.0, 0, 100, 160.0, false), 34);
    }

    #[test]
    fn range_slider_snap_rounding() {
        // 四舍五入到 step 整数倍：(rel/step)*step + (2×余 ≥ step ? step : 0)。
        assert_eq!(range_slider_snap_value(10, 0, 100, 7), 7); // 余 3，6 < 7
        assert_eq!(range_slider_snap_value(11, 0, 100, 7), 14); // 余 4，8 ≥ 7
        assert_eq!(range_slider_snap_value(3, 0, 100, 7), 0);
        assert_eq!(range_slider_snap_value(4, 0, 100, 7), 7);
        // 端点与钳制。
        assert_eq!(range_slider_snap_value(100, 0, 100, 7), 98);
        assert_eq!(range_slider_snap_value(99, 0, 100, 100), 100);
        assert_eq!(range_slider_snap_value(50, 20, 80, 15), 50); // rel 30 恰 2 步
        assert_eq!(range_slider_snap_value(79, 20, 80, 15), 80); // rel 59 → 60 → 钳 80
        // step ≤ 0 不动。
        assert_eq!(range_slider_snap_value(43, 0, 100, 0), 43);
        assert_eq!(range_slider_snap_value(43, 0, 100, -2), 43);
    }

    #[test]
    fn range_slider_node_clamp_ordering() {
        // first ≤ second、second ≥ first（拖动不换位）。
        assert_eq!(range_slider_node_value(80, 0, 100, 50, true), 50);
        assert_eq!(range_slider_node_value(20, 0, 100, 50, false), 50);
        assert_eq!(range_slider_node_value(30, 0, 100, 50, true), 30);
        assert_eq!(range_slider_node_value(70, 0, 100, 50, false), 70);
        // 值域钳优先于对侧钳。
        assert_eq!(range_slider_node_value(120, 0, 100, 50, false), 100);
        assert_eq!(range_slider_node_value(-5, 0, 100, 50, true), 0);
        // setRange 重钳（second 先、first 后）——值域上移后双端贴新域。
        let (l, u) = range_slider_range_clamp(0, 100, 50, 60);
        assert_eq!((l, u), (50, 60));
        // 收缩到低于现值：节点 setValue 先值域钳、后对侧钳（qMax/qMin peer），
        // 顺序副作用 = 上端 50 落在值域 [0,10] 外——参照逐字行为（怪癖在案，
        // 上端手柄会画出行程区；调用方收缩值域时应先 setValues）。
        let (l, u) = range_slider_range_clamp(50, 60, 0, 10);
        assert_eq!((l, u), (10, 50));
        let (l, u) = range_slider_range_clamp(20, 40, 30, 100);
        assert_eq!((l, u), (30, 40)); // second 先钳对旧 first=20 → 40；first → 30
        // setValues 换位 + 钳制。
        assert_eq!(range_slider_pair_clamp(70, 30, 0, 100), (30, 70));
        assert_eq!(range_slider_pair_clamp(-10, 500, 0, 100), (0, 100));
        assert_eq!(range_slider_pair_clamp(40, 40, 0, 100), (40, 40));
    }

    #[test]
    fn range_slider_handle_pick() {
        let r = RANGE_SLIDER_HANDLE_PAINT_RADIUS;
        // 单命中。
        assert_eq!(
            range_slider_handle_hit(10.0, 16.0, (10.0, 16.0), (150.0, 16.0), r, true),
            Some(RangeHandle::Lower)
        );
        assert_eq!(
            range_slider_handle_hit(150.0, 16.0, (10.0, 16.0), (150.0, 16.0), r, true),
            Some(RangeHandle::Upper)
        );
        assert_eq!(
            range_slider_handle_hit(80.0, 16.0, (10.0, 16.0), (150.0, 16.0), r, true),
            None
        );
        // 双命中（柄重合）：平局按 press 相对 lower 轴向取侧。
        assert_eq!(
            range_slider_handle_hit(6.0, 16.0, (10.0, 16.0), (10.0, 16.0), r, true),
            Some(RangeHandle::Lower)
        );
        assert_eq!(
            range_slider_handle_hit(14.0, 16.0, (10.0, 16.0), (10.0, 16.0), r, true),
            Some(RangeHandle::Upper)
        );
        // 等距外部 → 近端拾取（水平：press<lower 取 Lower）。
        assert_eq!(range_slider_pick_nearest(5.0, 5.0, 8.0, 10.0, false), RangeHandle::Lower);
        assert_eq!(range_slider_pick_nearest(5.0, 5.0, 12.0, 10.0, false), RangeHandle::Upper);
        // 垂直平局：press>lower（下方）朝 Lower（min 在底）。
        assert_eq!(range_slider_pick_nearest(5.0, 5.0, 20.0, 10.0, true), RangeHandle::Lower);
        assert_eq!(range_slider_pick_nearest(5.0, 5.0, 5.0, 10.0, true), RangeHandle::Upper);
        // 非平局近者胜。
        assert_eq!(range_slider_pick_nearest(3.0, 9.0, 0.0, 0.0, false), RangeHandle::Lower);
        assert_eq!(range_slider_pick_nearest(9.0, 3.0, 0.0, 0.0, false), RangeHandle::Upper);
    }

    #[test]
    fn range_slider_keymap() {
        use RangeKeyAction::*;
        // 水平：Left/Right ± step；Up/Down 切手柄。
        assert_eq!(range_slider_key_action("left", true, 1, 10), Step(-1));
        assert_eq!(range_slider_key_action("right", true, 1, 10), Step(1));
        assert_eq!(range_slider_key_action("up", true, 1, 10), Switch(RangeHandle::Upper));
        assert_eq!(range_slider_key_action("down", true, 1, 10), Switch(RangeHandle::Lower));
        // 垂直：Up/Down ± step；Left/Right 切手柄。
        assert_eq!(range_slider_key_action("up", false, 1, 10), Step(1));
        assert_eq!(range_slider_key_action("down", false, 1, 10), Step(-1));
        assert_eq!(range_slider_key_action("left", false, 1, 10), Switch(RangeHandle::Lower));
        assert_eq!(range_slider_key_action("right", false, 1, 10), Switch(RangeHandle::Upper));
        // Page / Home / End / 忽略。
        assert_eq!(range_slider_key_action("pageup", true, 1, 10), Step(10));
        assert_eq!(range_slider_key_action("pagedown", false, 1, 10), Step(-10));
        assert_eq!(range_slider_key_action("pageup", true, 1, 0), Step(1)); // page 钳 ≥ step
        assert_eq!(range_slider_key_action("home", true, 1, 10), Minimize);
        assert_eq!(range_slider_key_action("end", true, 1, 10), Maximize);
        assert_eq!(range_slider_key_action("tab", true, 1, 10), Ignore);
        // step ≤ 0 视作 1。
        assert_eq!(range_slider_key_action("right", true, 0, 0), Step(1));
    }

    #[test]
    fn range_slider_tick_values_seq() {
        // 恰达 max：画后即停。
        assert_eq!(
            range_slider_tick_values(0, 100, 10, 1),
            (0..=100).step_by(10).collect::<Vec<_>>()
        );
        // 不落 max：0,30,60,90（无 100）。
        assert_eq!(range_slider_tick_values(0, 100, 30, 1), vec![0, 30, 60, 90]);
        // interval ≤ 0 回退 max(1, singleStep)。
        assert_eq!(range_slider_tick_values(0, 10, 0, 5), vec![0, 5, 10]);
        assert_eq!(range_slider_tick_values(0, 3, 0, 0), vec![0, 1, 2, 3]);
        // 恒值域 → 空。
        assert!(range_slider_tick_values(7, 7, 10, 1).is_empty());
        // 非 0 起。
        assert_eq!(range_slider_tick_values(10, 20, 4, 1), vec![10, 14, 18]);
    }

    #[test]
    fn range_slider_geometry_and_motion() {
        // 活动段带 = 两柄心 [min, max]。
        assert_eq!(range_slider_track_band(150.0, 30.0), (30.0, 150.0));
        assert_eq!(range_slider_track_band(20.0, 80.0), (20.0, 80.0));
        // 内圆半径目标（禁用恒静止；按下优先于悬停）。
        assert!(
            (range_slider_inner_radius_target(false, false, false) - RANGE_SLIDER_INNER_NORMAL).abs()
                < 1e-9
        );
        assert!(
            (range_slider_inner_radius_target(false, true, false) - RANGE_SLIDER_INNER_HOVERED).abs()
                < 1e-9
        );
        assert!(
            (range_slider_inner_radius_target(true, true, false) - RANGE_SLIDER_INNER_PRESSED).abs()
                < 1e-9
        );
        assert!(
            (range_slider_inner_radius_target(true, false, true) - RANGE_SLIDER_INNER_NORMAL).abs()
                < 1e-9
        );
        // 常量真值（源码匿名 namespace / kSliderHandlePaintRadius×系数；
        // 浮点字面量与乘积二进制表示有差，取近似比较）。
        assert!((RANGE_SLIDER_INNER_NORMAL - 9.0 * 0.55).abs() < 1e-9);
        assert!((RANGE_SLIDER_INNER_HOVERED - 9.0 * 0.65).abs() < 1e-9);
        assert!((RANGE_SLIDER_INNER_PRESSED - 9.0 * 0.40).abs() < 1e-9);
        assert_eq!(range_slider_available_length(160.0), 140.0);
        assert_eq!(range_slider_available_length(15.0), 0.0);
        // 几何真值：sizeHint 160×32 / min 24+20 / 槽内缩 2。
        assert_eq!(RANGE_SLIDER_CROSS_EXTENT, 32.0);
        assert_eq!(RANGE_SLIDER_MIN_EXTENT + 2.0 * RANGE_SLIDER_HANDLE_PM_HALF, 44.0);
        assert_eq!(RANGE_SLIDER_GROOVE_OFFSET, 2.0);
        assert_eq!(RANGE_SLIDER_DEFAULT_LENGTH, 160.0);
    }
}
