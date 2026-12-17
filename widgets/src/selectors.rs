//! DTK 选择器族（T12/T39）——DSwitchButton/DCheckBox/DRadioButton/DSlider。
//!
//! 真值来源（T39 C++ 探针 `tools/probe/t39_slider.cpp` + 源码）：
//! - 开关：`dtkwidget/src/widgets/dstyle.cpp` CE_SwitchButton（静态动画路径，本机
//!   `HasAnimations=0` 实测）：sizeHint 58×32（轨道 50×24 + 四周 4px focus 预留），
//!   轨道 = 黑/白 20% 圆角 8，柄 = 轨道宽/2 × 高（25×24，紧凑 20×20）圆角 8，
//!   选中 Highlight、未选 ButtonText（70% 前景），禁用取 Disabled 组色。
//!   （动画开启时 DCI switch_on/off 图柄宽 30，属另一路径，本机不触发。）
//! - 复选/单选：`chameleonstyle.cpp` PE_IndicatorCheckBox/RadioButton。指示器 16
//!   （行高 28、左偏 4、文本间距 9，文本 16px WindowText 70%）；勾选态 = 18×18
//!   Highlight 圆角盒（半径 4）+ 白/黑对勾（探针实测），未选 = 16×16 半径 2、
//!   1px WindowText 描边，半选另加 8×2 TextTitle 横线。单选选中 = 16 圆环（外圆
//!   Highlight 实心 + 内圆 8 白/黑），未选 = 1px WindowText 描边圆（内缩 1px）。
//! - 滑条：`chameleonstyle.cpp` CC_Slider / DSlider 布局。轨道 = 4px 粗虚线
//!   （2 on / 1 off，FlatCap），轨道色 = adjustColor(ObviousBackground, +15)；
//!   滑块左侧（垂直为下侧）段用 Highlight，右侧段恒灰；带刻度时两段全灰。
//!   柄 = 20×24（垂直 24×20），圆角 PM_FrameRadius(8)，无刻度为圆角矩形、
//!   有刻度为尖角（圆角上半 + 三角尖）；刻度线在柄下滑条下方 33px 条带内，
//!   1px 宽 11px 高，色 = adjustColor(ObviousBackground, +20)。
//!   左右图标 16×16（#455A64 圆 + 白 −/+），DIconButton flat 居中。
//! - 滑条动效/气泡（T5）：值气泡 = `DSlider::setTipValue` + DFloatingWidget——
//!   Highlight 底 + HighlightedText 文本、圆角 PM_FrameRadius（紧凑 6/普通 8）、
//!   内容边距 = PM_FloatingWidgetShadowMargins（3/6）、1px hairline + 等效阴影
//!   （复用 floating.rs 的 T51 标定），气泡顶贴滑条行底、x 居中手柄并钳到
//!   `[−(m−1), 行宽−宽+(m−1)]`（`dslider.cpp` `updtateTool`：shadowMarge =
//!   阴影边距 − 1）；显隐即时（QWidget::show，无淡入）。手柄 spring = Fluent
//!   `sliderInnerRadius`（0.55/0.70/0.40）+
//!   QNumberStyleAnimation 300ms 存值续播（≈ spring 重定向，T2 Dial 先例）——
//!   系数归一到静止映射为柄整体缩放 1.0 / 1.27 / 0.73，DTK 圆角矩形观感不变。
//! - 选择器微动效（T39）：CheckBox 勾选 = Fluent `drawCheckBox` 的 150ms 水平
//!   裁剪揭示（`setClipRect` 宽 = rect.width × t，仅 Off→On 触发）；RadioButton
//!   内半径 = `radioButtonInnerRadius` 状态表（按下 outer/2.5、悬停且选中
//!   outer/1.8、选中 outer/2、其余 0）150ms；SwitchButton 拇指 = `_q_thumb_pos`
//!   0↔1（拖动期间直取指针位置，松手按 position ≥ 0.5 吸附，Fluent 120ms）。
//!   本仓把时长换成 motion 契约的 spring（[`spring_micro`] ≈150ms 感知），并
//!   映射到 DTK 视觉：复选 = 盒体 16→17 生长 + 对勾裁剪揭示；单选 = 选中内圆
//!   （白/黑孔）半径；开关 = 拇指位置（悬停/按下微加宽是本仓观感适配，Fluent
//!   原为 scale/stretch）。

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::slider::SliderState;
use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, fill, point, px, quad, AnimationExt as _, AnyElement, App, BorderStyle, Bounds,
    Context, Corners, DragMoveEvent, Edges, ElementId, Empty, Entity, IntoElement, MouseButton,
    MouseDownEvent, PathBuilder, Pixels, Point, Render, RenderOnce, SharedString, SpringAnimation,
    SpringConfig, Window,
};

use theme::color::{adjust_color, DtkColor};
use theme::font::DtkThemeFontExt as _;
use theme::palette::{ColorGroup, DRole, Palette, Role};
use theme::state::SizeMode;
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};
use crate::buttons::child_id;
use crate::flags::{read_flag, set_flag};
use crate::floating::{floating_border_color, floating_box_shadow};
use crate::moments::{
    SelectionBurstState, selection_burst_layer, track_bloom_canvas,
};
use crate::motion::spring_standard;
use crate::tabbar::measure_text_width;

// ---------------------------------------------------------------------------
// 几何真值（纯函数，单测锚点）
// ---------------------------------------------------------------------------

/// 开关四周的 focus 预留（dstyle.cpp CT_SwitchButton：`size += QSize(8, 8)`）。
pub const SWITCH_FOCUS_RESERVE: f64 = 4.0;

/// 开关轨道尺寸（dstyle.cpp PM_SwitchButtonHandleWidth*5/3 × PM_SwithcButtonHandleHeight）。
pub fn switch_groove_size_for(mode: SizeMode) -> (f64, f64) {
    crate::sizemode::switch_button_groove_size(mode)
}

/// 开关可见手柄尺寸（静态绘制路径 `SE_SwitchButtonHandle`：宽 = 轨道宽/2、高 = 轨道高）。
///
/// 注意与 `sizemode::switch_button_handle_size`（PM 度量 30×24）区分：PM 值只参与
/// sizeHint/尺寸模式表，实际静态绘制用轨道的一半；动画 DCI 路径才是 30 宽。
pub fn switch_handle_size_for(mode: SizeMode) -> (f64, f64) {
    let (gw, gh) = switch_groove_size_for(mode);
    (gw / 2.0, gh)
}

/// 开关控件整体尺寸（轨道 + 四周 4px）。
pub fn switch_button_size_for(mode: SizeMode) -> (f64, f64) {
    let (gw, gh) = switch_groove_size_for(mode);
    (gw + SWITCH_FOCUS_RESERVE * 2.0, gh + SWITCH_FOCUS_RESERVE * 2.0)
}

/// 开关轨道色（dstyle.cpp PE_SwitchButtonGroove：light 黑 20% / dark 白 20%）。
pub fn switch_groove_color(dark: bool) -> DtkColor {
    if dark {
        DtkColor::rgba(1.0, 1.0, 1.0, 0.2)
    } else {
        DtkColor::rgba(0.0, 0.0, 0.0, 0.2)
    }
}

/// 开关柄未选中态（PE_SwitchButtonHandle：QPalette::ButtonText）。
pub fn switch_handle_off_color(dark: bool) -> DtkColor {
    if dark {
        DtkColor::from_rgba8(255, 255, 255, 178)
    } else {
        DtkColor::from_rgba8(0, 0, 0, 178)
    }
}

/// 复选框指示器标称尺寸（PM_IndicatorWidth/Height = 16）。
pub const CHECKBOX_INDICATOR_SIZE: f64 = 16.0;
/// 勾选态图标外框（Qt 在 16 指示器外扩 1px 画 18×18 对勾图标）。
pub const CHECKBOX_CHECKED_SIZE: f64 = 18.0;
/// 勾选态圆角盒半径（图标实测 ~4）。
pub const CHECKBOX_CHECKED_RADIUS: f64 = 4.0;
/// 单选指示器尺寸（PM_ExclusiveIndicatorWidth = 16）。
pub const RADIO_INDICATOR_SIZE: f64 = 16.0;
/// 选择器行高（QCheckBox/QRadioButton sizeHint 高 28）。
pub const SELECTOR_ROW_HEIGHT: f64 = 28.0;
/// 指示器到文本的间距（探针：指示器 4..19，文本墨迹 29 起）。
pub const SELECTOR_SPACING: f64 = 9.0;
/// 指示器左偏（焦点框预留 4px）。
pub const SELECTOR_LEFT_INSET: f64 = 4.0;
/// 禁用态透明度（保留给非调色板场景；选择器实际走 Disabled 调色板组）。
pub const SELECTOR_DISABLED_OPACITY: f32 = 0.4;

// ---------------------------------------------------------------------------
// 选择器微动效（T39）几何/映射纯函数
// ---------------------------------------------------------------------------

/// 微动效弹簧：临界阻尼、ω=40（150ms 处残余 ≈1.7%，对齐 Fluent 的 150ms 时长）。
pub fn spring_micro() -> SpringConfig {
    SpringConfig::new(1600.0, 80.0, 1.0)
}

/// 拖动跟随弹簧：更硬（ω=100），指针映射近似直跟；松手交还 [`spring_micro`]。
pub fn spring_drag() -> SpringConfig {
    SpringConfig::new(10_000.0, 200.0, 1.0)
}

/// 开关拇指行程 = 轨道宽 − 柄宽（普通 50−25=25，紧凑 40−20=20）。
pub fn switch_thumb_travel(groove_w: f64, handle_w: f64) -> f64 {
    (groove_w - handle_w).max(0.0)
}

/// 拇指位置（0 = 贴左缘，1 = 贴右缘）→ 轨道内 x 偏移，钳 [0, 行程]。
pub fn switch_thumb_offset(pos: f64, groove_w: f64, handle_w: f64) -> f64 {
    pos.clamp(0.0, 1.0) * switch_thumb_travel(groove_w, handle_w)
}

/// 拖动位置 = 按下时的位置 + 指针位移/行程（Fluent `pressPosition + dragDistance/thumbTravel`），钳 [0,1]。
pub fn switch_drag_position(press_pos: f64, dx: f64, travel: f64) -> f64 {
    (press_pos + dx / travel.max(1.0)).clamp(0.0, 1.0)
}

/// 松手吸附判定（Fluent：`position >= 0.5` → checked）。
pub fn switch_drag_commit(position: f64) -> bool {
    position >= 0.5
}

/// 拇指绘制宽度：静止 = 柄宽；悬停 +2、按下 +5（本仓观感适配，Fluent 原为 scale/stretch）。
pub fn switch_thumb_width(handle_w: f64, hovered: bool, pressed: bool) -> f64 {
    handle_w + if pressed { 5.0 } else if hovered { 2.0 } else { 0.0 }
}

/// 拇指绘制 x：位置偏移 + 加宽居中，再钳回轨道 [0, 轨道宽 − 绘制宽]。
pub fn switch_thumb_x(
    pos: f64,
    groove_w: f64,
    handle_w: f64,
    hovered: bool,
    pressed: bool,
) -> f64 {
    let w = switch_thumb_width(handle_w, hovered, pressed);
    let centered = switch_thumb_offset(pos, groove_w, handle_w) + (handle_w - w) / 2.0;
    centered.clamp(0.0, (groove_w - w).max(0.0))
}

/// 单选内圆半径目标（Fluent `radioButtonInnerRadius` 状态表，`outer` = 指示器/2）。
///
/// 分支顺序照抄上游：按下（无论是否选中）→ 悬停且未选 → 悬停且选中 → 选中 → 未选。
/// 未选时上游不画内圆，值只在选中时有绘制意义。
pub fn radio_inner_radius_target(checked: bool, hovered: bool, pressed: bool, outer: f64) -> f64 {
    if pressed {
        outer / 2.5
    } else if hovered && !checked {
        0.0
    } else if hovered && checked {
        outer / 1.8
    } else if checked {
        outer / 2.0
    } else {
        0.0
    }
}

/// 复选勾选盒体几何 `(x, size, radius)`：t=0 与 16×16 未选盒（@1 半径 2）重合，
/// t=1 为真值勾选图标盒（17×17 @0.5 半径 5）。
pub fn checkbox_check_box(t: f64) -> (f64, f64, f64) {
    let t = t.clamp(0.0, 1.0);
    (1.0 - 0.5 * t, 16.0 + t, 2.0 + 3.0 * t)
}

/// 复选对勾的水平裁剪揭示（Fluent `drawCheckBox` 的 `setClipRect` 语义）：
/// 返回折线在 x ≤ `x_max` 内的可见线段（零长段丢弃）。
pub fn clip_polyline_x(points: &[(f64, f64)], x_max: f64) -> Vec<((f64, f64), (f64, f64))> {
    let mut out = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a.0 <= x_max && b.0 <= x_max {
            out.push((a, b));
        } else if a.0 <= x_max {
            let t = (x_max - a.0) / (b.0 - a.0);
            let cut = (x_max, a.1 + (b.1 - a.1) * t);
            if cut.0 - a.0 > f64::EPSILON {
                out.push((a, cut));
            }
        }
    }
    out
}

/// 滑条轨道线宽（chameleon pen width 4）。
pub const SLIDER_GROOVE_HEIGHT: f64 = 4.0;
/// 滑条行高（DSlider sizeHint 高 32）。
pub const SLIDER_ROW_HEIGHT: f64 = 32.0;
/// 滑条两端留白 / 焦点预留（chameleon `margin = FocusBorderWidth + FocusBorderSpacing`）。
pub const SLIDER_MARGIN: f64 = 4.0;
/// 手柄沿线长度（PM_SliderLength 普通 20）。
pub const SLIDER_HANDLE_LENGTH: f64 = 20.0;
/// 手柄横向厚度（PM_SliderControlThickness 普通 24）。
pub const SLIDER_HANDLE_THICKNESS: f64 = 24.0;
/// 刻度条带高度（SliderStrip sizeHint = fontMetrics.height()*1.5 ≈ 33）。
pub const SLIDER_TICK_STRIP_HEIGHT: f64 = 33.0;
/// 刻度线高度（fontMetrics.height()/2 = 11）。
pub const SLIDER_TICK_LENGTH: f64 = 11.0;
/// 滑条左右图标尺寸（DIconButton flat + iconSize 16）。
pub const SLIDER_ICON_SIZE: f64 = 16.0;
/// 滑条左右图标颜色（Papirus/bloom emblem-remove/added 圆色，两主题一致）。
pub const SLIDER_ICON_COLOR: (u8, u8, u8) = (0x45, 0x5A, 0x64);

/// 滑条柄尺寸（FlowStyle slider.handle 20×24）。
pub fn slider_handle_size() -> (f64, f64) {
    (SLIDER_HANDLE_LENGTH, SLIDER_HANDLE_THICKNESS)
}

/// 滑条柄尺寸（PM_SliderLength × PM_SliderControlThickness）：
/// 紧凑 16×20 / 普通 20×24（dstyle.cpp:2245-2249）。
pub fn slider_handle_size_for(mode: SizeMode) -> (f64, f64) {
    crate::sizemode::slider_handle_size(mode)
}

/// 滑条几何（随尺寸模式）：柄长/厚 + 行高。
///
/// T59 探针真值：`DSlider` 水平 sizeHint 高 32（普通）/ 28（紧凑），
/// 垂直宽 32 / 28；柄 = PM_SliderLength × PM_SliderControlThickness 20×24 / 16×20。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderMetrics {
    /// 手柄沿线长度（水平 = 宽，垂直 = 高）。
    pub handle_len: f64,
    /// 手柄横向厚度。
    pub thickness: f64,
    /// 滑条行高（cross 轴）。
    pub row_height: f64,
}

impl SliderMetrics {
    pub fn for_mode(mode: SizeMode) -> Self {
        let (handle_len, thickness) = crate::sizemode::slider_handle_size(mode);
        Self { handle_len, thickness, row_height: crate::sizemode::slider_row_height(mode) }
    }
}

/// 滑条值→填充比例（线性，[min,max] 截断）。
pub fn slider_ratio(value: f64, min: f64, max: f64) -> f64 {
    if max <= min {
        return 0.0;
    }
    (value.clamp(min, max) - min) / (max - min)
}

/// 刻度位置（相对 0..1）：从 min 到 max 每 `interval` 一个刻度，含两端。
pub fn slider_tick_positions(min: f64, max: f64, interval: f64) -> Vec<f64> {
    if interval <= 0.0 || max <= min {
        return vec![0.0];
    }
    let n = ((max - min) / interval).floor() as usize;
    let mut out = Vec::with_capacity(n + 2);
    for i in 0..=n {
        out.push(i as f64 * interval / (max - min));
    }
    if *out.last().unwrap() < 1.0 {
        out.push(1.0);
    }
    out
}

/// 吸附到最近刻度值（DSlider 未按住 Shift 的拖拽语义近似）。
pub fn slider_snap(value: f64, min: f64, max: f64, interval: f64) -> f64 {
    if interval <= 0.0 || max <= min {
        return value.clamp(min, max);
    }
    let n = ((value - min) / interval).round();
    (min + n * interval).clamp(min, max)
}

/// 手柄在滑条内的沿线偏移（含 4px 边距；垂直方向 min 在下）。
pub fn slider_handle_offset(ratio: f64, length: f64, vertical: bool) -> f64 {
    slider_handle_offset_for(ratio, length, vertical, SLIDER_HANDLE_LENGTH)
}

/// [`slider_handle_offset`] 的可变柄长版本（尺寸模式切换柄长）。
pub fn slider_handle_offset_for(
    ratio: f64,
    length: f64,
    vertical: bool,
    handle_len: f64,
) -> f64 {
    let travel = (length - SLIDER_MARGIN * 2.0 - handle_len).max(0.0);
    let r = ratio.clamp(0.0, 1.0);
    let t = if vertical { 1.0 - r } else { r };
    SLIDER_MARGIN + (t * travel).round()
}

/// 刻度线 x 位置（相对滑条左缘；Qt SliderStrip：起点 14、段距 (w-28)/(n-1)）。
pub fn slider_tick_x(index: usize, count: usize, length: f64) -> f64 {
    if count <= 1 {
        return 14.0;
    }
    let step = (length - 28.0) / (count - 1) as f64;
    (14.0 + index as f64 * step).floor()
}

// ---------------------------------------------------------------------------
// 手柄 spring 与值气泡真值（T5；纯函数，单测锚点）
// ---------------------------------------------------------------------------

/// 手柄内径系数——静止（Fluent `sliderInnerRadius` 默认分支 ≈L677）。
pub const SLIDER_HANDLE_FACTOR_REST: f64 = 0.55;
/// 手柄内径系数——悬停（`insideHandle`）。
pub const SLIDER_HANDLE_FACTOR_HOVER: f64 = 0.70;
/// 手柄内径系数——按下（`State_Sunken`）。
pub const SLIDER_HANDLE_FACTOR_PRESSED: f64 = 0.40;
/// 手柄 spring 的时长真值（Fluent CC_Slider 过渡 `setDuration(300)`；QNumber
/// StyleAnimation 存值续播 ≈ spring 重定向，按 motion 契约落 spring）。
pub const SLIDER_HANDLE_SPRING_MS: u64 = 300;

/// 手柄缩放系数（Fluent 内圆动效映射到 DTK 实心柄：静止观感不变 = 1.0）。
///
/// 系数归一到静止：悬停 0.70/0.55 ≈ 1.27、按下 0.40/0.55 ≈ 0.73；禁用恒 1.0。
/// 上游按下分支优先于悬停（`sliderInnerRadius` 先查 `State_Sunken`）。
pub fn slider_handle_scale(pressed: bool, hovered: bool, disabled: bool) -> f64 {
    if disabled {
        return 1.0;
    }
    let factor = if pressed {
        SLIDER_HANDLE_FACTOR_PRESSED
    } else if hovered {
        SLIDER_HANDLE_FACTOR_HOVER
    } else {
        SLIDER_HANDLE_FACTOR_REST
    };
    factor / SLIDER_HANDLE_FACTOR_REST
}

/// 手柄矩形命中（Fluent `isInsideHandle = activeSubControls == SC_SliderHandle`）。
///
/// 命中区 = 静止柄矩形（含 4px 边距定位，与绘制一致）。
pub fn slider_point_in_handle(x: f64, y: f64, along: f64, vertical: bool, metrics: SliderMetrics) -> bool {
    let (left, top, w, h) = if vertical {
        (SLIDER_MARGIN, along, metrics.thickness, metrics.handle_len)
    } else {
        (along, SLIDER_MARGIN, metrics.handle_len, metrics.thickness)
    };
    x >= left && x <= left + w && y >= top && y <= top + h
}

/// 值气泡圆角（DSlider `setFramRadius(PM_FrameRadius)`：紧凑 6 / 普通 8）。
pub fn slider_tip_radius_for(mode: SizeMode) -> f64 {
    match mode {
        SizeMode::Compact => 6.0,
        _ => 8.0,
    }
}

/// 值气泡内容边距（DFloatingWidget Polish `setContentsMargins(PM_FloatingWidget
/// ShadowMargins)`：紧凑 3 / 普通 6，复用 floating.rs 规格）。
pub fn slider_tip_padding_for(mode: SizeMode) -> f64 {
    crate::floating::floating_shadow_margins_for(mode)
}

/// 值气泡文本字号（DSlider 内部 DLabel 缺省字体 14px）。
pub const SLIDER_TIP_FONT_SIZE: f64 = 14.0;
/// 值气泡文本行高（14px 中文字体 QFontMetrics.height ≈ 21，×1.5）。
pub const SLIDER_TIP_LINE_HEIGHT: f64 = 21.0;

/// 值气泡尺寸（CT_FloatingWidget：`w = 2m + max(2r, text_w + r)`、
/// `h = 2m + max(2r, line_h)`；m = [`slider_tip_padding_for`]、r = 圆角）。
pub fn slider_tip_size(text_width: f64, mode: SizeMode) -> (f64, f64) {
    let m = slider_tip_padding_for(mode);
    let r = slider_tip_radius_for(mode);
    (
        2.0 * m + (2.0 * r).max(text_width + r),
        2.0 * m + (2.0 * r).max(SLIDER_TIP_LINE_HEIGHT),
    )
}

/// 值气泡 x（`dslider.cpp` `updtateTool`：贴手柄中心，钳
/// `[−(m−1), 行宽 − 宽 + (m−1)]`——Qt 的 shadowMarge = 阴影边距 − 1）。
pub fn slider_tip_offset_x(handle_center: f64, tip_width: f64, slider_width: f64, margin: f64) -> f64 {
    let m = (margin - 1.0).max(0.0);
    (handle_center - tip_width / 2.0).clamp(-m, slider_width - tip_width + m)
}

/// 值气泡文本（QSlider/DSlider 为 int 语义：整数直接显示；连续值退一位小数）。
pub fn slider_tip_text(value: f64) -> String {
    if (value - value.round()).abs() < f64::EPSILON {
        format!("{}", value.round() as i64)
    } else {
        format!("{:.1}", value)
    }
}

// ---------------------------------------------------------------------------
// 调色板辅助
// ---------------------------------------------------------------------------

fn role_color(p: &Palette, disabled: bool, role: Role) -> DtkColor {
    if disabled {
        p.q(ColorGroup::Disabled, role)
    } else {
        p.q(ColorGroup::Normal, role)
    }
}

fn ext_color(p: &Palette, disabled: bool, role: DRole) -> DtkColor {
    if disabled {
        p.d(ColorGroup::Disabled, role)
    } else {
        p.d(ColorGroup::Normal, role)
    }
}

/// 滑条轨道灰（adjustColor(ObviousBackground, alpha +15)）。
fn slider_track_color(p: &Palette, disabled: bool) -> DtkColor {
    adjust_color(ext_color(p, disabled, DRole::ObviousBackground), 0, 0, 0, 0, 0, 0, 15)
}

/// 刻度线色（adjustColor(ObviousBackground, alpha +20)）。
fn slider_tick_color(p: &Palette, disabled: bool) -> DtkColor {
    adjust_color(ext_color(p, disabled, DRole::ObviousBackground), 0, 0, 0, 0, 0, 0, 20)
}

fn slider_accent(p: &Palette, disabled: bool) -> DtkColor {
    role_color(p, disabled, Role::Highlight)
}

// ---------------------------------------------------------------------------
// SwitchButton（DSwitchButton）
// ---------------------------------------------------------------------------

/// `DSwitchButton`：受控开关。checked 由调用方持有，`on_change` 回传新值。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct SwitchButton {
    id: ElementId,
    label: Option<SharedString>,
    checked: bool,
    disabled: bool,
    on_change: Option<Rc<dyn Fn(&bool, &mut Window, &mut App) + 'static>>,
}

impl SwitchButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), label: None, checked: false, disabled: false, on_change: None }
    }

    /// 可访问名（DSwitchButton 无可见文本；缺省用 `dtk.a11y.switch`）。
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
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

    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for SwitchButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let mode = cx.dtk_theme().size_mode();
        let (gw, gh) = switch_groove_size_for(mode);
        let (hw, hh) = switch_handle_size_for(mode);
        let radius = crate::sizemode::frame_radius(mode);
        let checked = self.checked;
        let disabled = self.disabled;

        let groove_color = switch_groove_color(dark);
        let handle_color = if disabled {
            role_color(&p, true, if checked { Role::Highlight } else { Role::ButtonText })
        } else if checked {
            p.highlight()
        } else {
            switch_handle_off_color(dark)
        };

        // T39 拖动/悬停状态：RenderOnce 无法持态，键控实体承载（use_keyed_state 的
        // 实体由当前视图 observe，事件回调 update + notify 即重绘；menu/分栏同款）。
        let drag_state = window.use_keyed_state(
            child_id(&self.id, "switch-drag"),
            cx,
            |_, _| SwitchDragState::default(),
        );
        let (hovered, pressed, dragging, drag_pos) = {
            let s = drag_state.read(cx);
            let hovered = s.hovered && !disabled;
            let pressed = s.phase != SwitchDragPhase::Idle && !disabled;
            (hovered, pressed, s.phase == SwitchDragPhase::Dragging, s.position)
        };
        // 拇指目标：拖动中直取指针位置；否则 checked 端点。Fluent `_q_thumb_pos`。
        let pos_target = if dragging { drag_pos } else if checked { 1.0 } else { 0.0 };
        // 本次绘制出的位置（prepaint 期由 spring 闭包回写，按下命中测试用）。
        let painted_pos = Rc::new(Cell::new(pos_target));

        let travel = switch_thumb_travel(gw, hw);
        let thumb_spring = div().absolute().inset_0().with_spring(
            child_id(&self.id, "thumb-pos"),
            SpringAnimation::new(if dragging { spring_drag() } else { spring_micro() })
                .to(pos_target as f32)
                .from(pos_target as f32),
            {
                let painted = painted_pos.clone();
                move |el, pos: f32| {
                    painted.set(pos);
                    let w = switch_thumb_width(hw, hovered, pressed);
                    let x = SWITCH_FOCUS_RESERVE + switch_thumb_x(pos as f64, gw, hw, hovered, pressed);
                    el.child(
                        div()
                            .absolute()
                            .left(px(x as f32))
                            .top(px(SWITCH_FOCUS_RESERVE as f32))
                            .w(px(w as f32))
                            .h(px(hh as f32))
                            .rounded(px(radius as f32))
                            .bg(handle_color.to_hsla()),
                    )
                }
            },
        );

        // 控件 bounds（按下命中测试：指针局部坐标 → 拇指矩形）。
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
        let bounds_prepaint = bounds.clone();

        let a11y_id = a11y::id("switch", &self.id.to_string());
        let label = self
            .label
            .clone()
            .unwrap_or_else(|| a11y::label(a11y::KEY_SWITCH));

        // M14：切换时轨道上的墨晕（ui-moments Ink Switch 语义）；静态不绘制。
        let bloom_state = window.use_keyed_state(
            child_id(&self.id, "switch-bloom"),
            cx,
            |_, _| SelectionBurstState::new(checked),
        );
        {
            let animate = crate::motion::enabled(cx) && !disabled;
            bloom_state.update(cx, |s, cx| s.observe_change(checked, animate, cx));
        }
        let bloom_layer = bloom_state.read(cx).progress().map(|t| {
            track_bloom_canvas(
                t,
                gw as f32,
                gh as f32,
                radius as f32,
                p.highlight().to_hsla(),
            )
        });

        let mut root = div()
            .id(self.id.clone())
            .a11y_role(a11y::Role::Switch)
            .a11y_id(a11y_id)
            .a11y_label(label)
            .a11y_toggled(checked)
            .relative()
            .w(px((gw + SWITCH_FOCUS_RESERVE * 2.0) as f32))
            .h(px((gh + SWITCH_FOCUS_RESERVE * 2.0) as f32))
            .child(
                canvas(
                    move |b: Bounds<Pixels>, _, _| bounds_prepaint.set(b),
                    |_, _, _, _| (),
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .absolute()
                    .left(px(SWITCH_FOCUS_RESERVE as f32))
                    .top(px(SWITCH_FOCUS_RESERVE as f32))
                    .w(px(gw as f32))
                    .h(px(gh as f32))
                    .rounded(px(radius as f32))
                    .bg(groove_color.to_hsla()),
            );
        if let Some(layer) = bloom_layer {
            root = root.child(
                div()
                    .absolute()
                    .left(px(SWITCH_FOCUS_RESERVE as f32))
                    .top(px(SWITCH_FOCUS_RESERVE as f32))
                    .w(px(gw as f32))
                    .h(px(gh as f32))
                    .child(layer),
            );
        }
        root = root.child(thumb_spring);

        if !disabled {
            let hover_state = drag_state.clone();
            let down_state = drag_state.clone();
            let move_state = drag_state.clone();
            let up_state = drag_state.clone();
            let up_out_state = drag_state.clone();
            let bounds_down = bounds.clone();
            let painted_down = painted_pos.clone();
            let drag_id = child_id(&self.id, "thumb-drag");
            let drag_id_move = drag_id.clone();
            let on_change_up = self.on_change.clone();
            let on_change_out = self.on_change.clone();
            root = root
                .cursor_pointer()
                .on_hover(move |entered: &bool, _window, cx| {
                    hover_state.update(cx, |s, cx| {
                        if s.hovered != *entered {
                            s.hovered = *entered;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _window, cx| {
                    // 只有按在拇指上才进入拖动（Fluent thumbRect.contains）。
                    let b = bounds_down.get();
                    let lx = f64::from(event.position.x - b.origin.x) - SWITCH_FOCUS_RESERVE;
                    let ly = f64::from(event.position.y - b.origin.y) - SWITCH_FOCUS_RESERVE;
                    let pos = painted_down.get() as f64;
                    let tx = switch_thumb_x(pos, gw, hw, true, false);
                    let armed = lx >= tx
                        && lx <= tx + switch_thumb_width(hw, true, false)
                        && ly >= 0.0
                        && ly <= hh;
                    down_state.update(cx, |s, cx| {
                        s.phase = if armed { SwitchDragPhase::Pressed } else { SwitchDragPhase::Idle };
                        s.press_x = f32::from(event.position.x);
                        s.press_pos = pos as f32;
                        s.position = pos as f32;
                        cx.notify();
                    });
                })
                .on_drag(SwitchDrag(drag_id), |drag, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| drag.clone())
                })
                .on_drag_move(move |event: &DragMoveEvent<SwitchDrag>, _window, cx| {
                    if event.drag(cx).0 != drag_id_move {
                        return;
                    }
                    move_state.update(cx, |s, cx| {
                        if s.phase == SwitchDragPhase::Idle {
                            return;
                        }
                        // gpui 已在超过 DRAG_THRESHOLD 后才派发拖拽，进入即 Dragging。
                        s.phase = SwitchDragPhase::Dragging;
                        let dx = f64::from(event.event.position.x) - f64::from(s.press_x);
                        s.position =
                            switch_drag_position(s.press_pos as f64, dx, travel) as f32;
                        cx.notify();
                    });
                })
                .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                    let committed = up_state.update(cx, |s, cx| {
                        let dragged =
                            (s.phase == SwitchDragPhase::Dragging).then_some(s.position);
                        s.phase = SwitchDragPhase::Idle;
                        cx.notify();
                        dragged
                    });
                    if let (Some(pos), Some(cb)) = (committed, on_change_up.as_ref()) {
                        cb(&switch_drag_commit(pos as f64), window, cx);
                    }
                })
                .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                    let committed = up_out_state.update(cx, |s, cx| {
                        let dragged =
                            (s.phase == SwitchDragPhase::Dragging).then_some(s.position);
                        s.phase = SwitchDragPhase::Idle;
                        s.hovered = false;
                        cx.notify();
                        dragged
                    });
                    if let (Some(pos), Some(cb)) = (committed, on_change_out.as_ref()) {
                        cb(&switch_drag_commit(pos as f64), window, cx);
                    }
                })
                .when_some(self.on_change, |d, cb| {
                    d.on_click(move |_, w, cx| cb(&!checked, w, cx))
                });
        }
        root
    }
}

/// 开关拖动/悬停状态（键控实体；RenderOnce 无法持态）。
#[derive(Default)]
struct SwitchDragState {
    phase: SwitchDragPhase,
    hovered: bool,
    /// 按下时的指针窗口 x。
    press_x: f32,
    /// 按下时的拇指位置（0/1）。
    press_pos: f32,
    /// 拖动中的拇指位置 [0,1]。
    position: f32,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SwitchDragPhase {
    #[default]
    Idle,
    Pressed,
    Dragging,
}

/// 二进制拖拽载荷（gpui 拖动会话需要 Render 视图作载荷；滑条同款）。
#[derive(Clone)]
struct SwitchDrag(ElementId);

impl Render for SwitchDrag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

// ---------------------------------------------------------------------------
// CheckBox（DCheckBox）
// ---------------------------------------------------------------------------

/// `DCheckBox`：受控复选框（16×16 指示器 + 可选文本）。三态用 [`TriState`]。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct CheckBox {
    id: ElementId,
    label: Option<SharedString>,
    state: TriState,
    disabled: bool,
    on_change: Option<Rc<dyn Fn(&bool, &mut Window, &mut App) + 'static>>,
}

/// 复选三态（QCheckBox checkState）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TriState {
    #[default]
    Unchecked,
    Checked,
    /// 半选（所有子项部分选中；UI 呈"-"样式）。
    PartiallyChecked,
}

impl CheckBox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            state: TriState::Unchecked,
            disabled: false,
            on_change: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn checked(mut self, state: impl Into<TriState>) -> Self {
        self.state = state.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl From<bool> for TriState {
    fn from(v: bool) -> Self {
        if v { TriState::Checked } else { TriState::Unchecked }
    }
}

/// 复选未选/半选边框色（Qt 1px AA 双描边实测值，探针 t39）。
///
/// chameleon 的未选指示器是 `drawBorder(WindowText, 1, 2)`：1px 笔宽对称落在
/// 设备像素边界上，左右各占 50% 覆盖；实测两张描边叠加后呈 2px 视觉边框。
/// 这里用内/外两层 1px 描边复现同样的覆盖：外层实测量纲同 `α=0.83` 覆盖率。
fn checkbox_border_color(dark: bool, disabled: bool, inner: bool) -> DtkColor {
    let alpha = match (dark, disabled, inner) {
        (false, false, _) => 147,
        (false, true, _) => 60,
        (true, false, false) => 147,
        (true, false, true) => 103,
        (true, true, false) => 42,
        (true, true, true) => 22,
    };
    if dark {
        DtkColor::from_rgba8(255, 255, 255, alpha)
    } else {
        DtkColor::from_rgba8(0, 0, 0, alpha)
    }
}

/// 复选框未选/半选指示器（16×16 圆角 2、双 1px 描边、半选 8×2 TextTitle 横线）。
fn checkbox_plain_indicator(
    p: &Palette,
    dark: bool,
    disabled: bool,
    partial: bool,
) -> impl IntoElement {
    let outer = checkbox_border_color(dark, disabled, false);
    let inner = checkbox_border_color(dark, disabled, true);
    let fill = if dark {
        DtkColor::rgba(0.0, 0.0, 0.0, 0.5)
    } else {
        DtkColor::rgba(0.0, 0.0, 0.0, 0.0)
    };
    let line = ext_color(p, disabled, DRole::TextTitle);
    let size = CHECKBOX_CHECKED_SIZE; // 18 画布：16 指示器 + 1px 外扩

    canvas(
        move |_, _, _| (),
        move |bounds, _, window, _| {
            let o = bounds.origin;
            // 深色主题内圈黑 50% 填充（chameleon drawRoundedRect adjusted(1,1,-1,-1)）
            window.paint_quad(quad(
                Bounds::new(
                    point(o.x + px(1.), o.y + px(1.)),
                    gpui_kit::size(px(CHECKBOX_INDICATOR_SIZE as f32), px(CHECKBOX_INDICATOR_SIZE as f32)),
                ),
                Corners::all(px(2.)),
                fill.to_hsla(),
                Edges::all(px(0.)),
                DtkColor::rgba(0., 0., 0., 0.).to_hsla(),
                BorderStyle::default(),
            ));
            // 外层 1px
            window.paint_quad(quad(
                Bounds::new(
                    point(o.x + px(1.), o.y + px(1.)),
                    gpui_kit::size(px(CHECKBOX_INDICATOR_SIZE as f32), px(CHECKBOX_INDICATOR_SIZE as f32)),
                ),
                Corners::all(px(2.)),
                DtkColor::rgba(0., 0., 0., 0.).to_hsla(),
                Edges::all(px(1.)),
                outer.to_hsla(),
                BorderStyle::default(),
            ));
            // 内层 1px（与 Qt 双描边覆盖叠加后等价 2px）
            window.paint_quad(quad(
                Bounds::new(
                    point(o.x + px(2.), o.y + px(2.)),
                    gpui_kit::size(px(14.), px(14.)),
                ),
                Corners::all(px(1.5)),
                DtkColor::rgba(0., 0., 0., 0.).to_hsla(),
                Edges::all(px(1.)),
                inner.to_hsla(),
                BorderStyle::default(),
            ));
            if partial {
                // 8×2 横线居中（探针实测 x=5..12、y=8..9）
                window.paint_quad(quad(
                    Bounds::new(point(o.x + px(5.), o.y + px(8.)), gpui_kit::size(px(8.), px(2.))),
                    Corners::all(px(0.)),
                    line.to_hsla(),
                    Edges::all(px(0.)),
                    DtkColor::rgba(0., 0., 0., 0.).to_hsla(),
                    BorderStyle::default(),
                ));
            }
        },
    )
    .size(px(size as f32))
}

/// 复选框对勾折线（18 画布坐标：肘部在 (6.5,12.5)、尾端越出盒顶到右上角）。
pub const CHECKBOX_CHECK_POINTS: [(f64, f64); 3] = [(3.5, 9.0), (6.5, 12.5), (15.5, 0.5)];

/// 复选框勾选态的动画覆盖层：盒体 16→17 生长（圆角 2→5）+ 对勾自左向右裁剪揭示。
///
/// `t` 由 [`spring_micro`] 驱动；取消勾选时调用方即时回未选态（Fluent 只对
/// Off→On 起动画）。
fn checkbox_checked_overlay(
    p: &Palette,
    dark: bool,
    disabled: bool,
    t: f64,
) -> impl IntoElement {
    let accent = slider_accent(p, disabled);
    let mark = if dark {
        DtkColor::from_rgba8(0, 0, 0, 240)
    } else {
        DtkColor::from_rgba8(255, 255, 255, 225)
    };
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let t = t.clamp(0.0, 1.0);
            if t <= 0.0 {
                return;
            }
            let o = bounds.origin;
            // 盒体：未选 16×16 @1 半径 2 → 勾选图标 17×17 @0.5 半径 5。
            let (bx, bs, br) = checkbox_check_box(t);
            let mut box_path = PathBuilder::fill();
            box_path.move_to(point(o.x + px((bx + br) as f32), o.y + px(bx as f32)));
            box_path.line_to(point(o.x + px((bx + bs - br) as f32), o.y + px(bx as f32)));
            box_path.arc_to(
                point(px(br as f32), px(br as f32)),
                px(0.),
                false,
                true,
                point(o.x + px((bx + bs) as f32), o.y + px((bx + br) as f32)),
            );
            box_path.line_to(point(
                o.x + px((bx + bs) as f32),
                o.y + px((bx + bs - br) as f32),
            ));
            box_path.arc_to(
                point(px(br as f32), px(br as f32)),
                px(0.),
                false,
                true,
                point(o.x + px((bx + bs - br) as f32), o.y + px((bx + bs) as f32)),
            );
            box_path.line_to(point(o.x + px((bx + br) as f32), o.y + px((bx + bs) as f32)));
            box_path.arc_to(
                point(px(br as f32), px(br as f32)),
                px(0.),
                false,
                true,
                point(o.x + px(bx as f32), o.y + px((bx + bs - br) as f32)),
            );
            box_path.line_to(point(o.x + px(bx as f32), o.y + px((bx + br) as f32)));
            box_path.arc_to(
                point(px(br as f32), px(br as f32)),
                px(0.),
                false,
                true,
                point(o.x + px((bx + br) as f32), o.y + px(bx as f32)),
            );
            box_path.close();
            let mut fill = accent.to_hsla();
            fill.a *= t as f32;
            if let Ok(path) = box_path.build() {
                window.paint_path(path, fill);
            }
            // 对勾：Fluent setClipRect 语义，裁切宽 = 指示器宽 × t。
            let x_max = 1.0 + CHECKBOX_INDICATOR_SIZE * t;
            let mut path = PathBuilder::stroke(px(1.6));
            for ((ax, ay), (bx2, by2)) in clip_polyline_x(&CHECKBOX_CHECK_POINTS, x_max) {
                path.move_to(point(o.x + px(ax as f32), o.y + px(ay as f32)));
                path.line_to(point(o.x + px(bx2 as f32), o.y + px(by2 as f32)));
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, mark.to_hsla());
            }
        },
    )
    .size(px(CHECKBOX_CHECKED_SIZE as f32))
    .absolute()
    .left_0()
    .top_0()
}

impl RenderOnce for CheckBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let checked = self.state == TriState::Checked;
        let partial = self.state == TriState::PartiallyChecked;
        let disabled = self.disabled;
        let check_target = if checked { 1.0 } else { 0.0 };

        // M14：勾选跃迁时指示器外扩光环 + 四向星点（ui-moments 爆发语义）。
        let burst_state = window.use_keyed_state(
            child_id(&self.id, "check-burst"),
            cx,
            |_, _| SelectionBurstState::new(checked),
        );
        {
            let animate = crate::motion::enabled(cx) && !disabled;
            burst_state.update(cx, |s, cx| s.observe(checked, animate, cx));
        }
        let burst_progress = burst_state.read(cx).progress();

        let overlay_palette = p.clone();
        let mut indicator = div()
            .relative()
            .size(px(CHECKBOX_CHECKED_SIZE as f32))
            .child(checkbox_plain_indicator(&p, dark, disabled, partial))
            .child(div().absolute().inset_0().with_spring(
                child_id(&self.id, "check"),
                SpringAnimation::new(spring_micro())
                    .to(check_target as f32)
                    .from(check_target as f32),
                move |el, t: f32| {
                    if !checked {
                        return el;
                    }
                    el.child(
                        checkbox_checked_overlay(&overlay_palette, dark, disabled, t as f64),
                    )
                },
            ));
        if let Some(progress) = burst_progress {
            indicator = indicator.child(selection_burst_layer(
                progress,
                slider_accent(&p, disabled).to_hsla(),
            ));
        }

        let text_color = role_color(&p, disabled, Role::WindowText);
        let toggled = match self.state {
            TriState::Checked => a11y::Toggled::True,
            TriState::PartiallyChecked => a11y::Toggled::Mixed,
            TriState::Unchecked => a11y::Toggled::False,
        };
        let a11y_id = a11y::id("checkbox", &self.id.to_string());
        let label = self.label.clone();
        let a11y_label = label
            .clone()
            .unwrap_or_else(|| a11y::label(a11y::KEY_CHECKBOX));

        div()
            .id(self.id)
            .a11y_role(a11y::Role::CheckBox)
            .a11y_id(a11y_id)
            .a11y_label(a11y_label)
            .aria_toggled(toggled)
            .flex()
            .items_center()
            .h(px(SELECTOR_ROW_HEIGHT as f32))
            .pl(px((SELECTOR_LEFT_INSET - 1.0) as f32))
            .when(disabled, |d| d.cursor_default())
            .when(!disabled, |d| {
                d.cursor_pointer()
                    .when_some(self.on_change, |d, cb| {
                        d.on_click(move |_, w, cx| cb(&!checked, w, cx))
                    })
            })
            .child(indicator)
            .children(label.map(|l| {
                div()
                    .ml(px((SELECTOR_SPACING - 2.0) as f32))
                    .text_size(px(16.))
                    .text_color(text_color.to_hsla())
                    .child(l)
            }))
    }
}

// ---------------------------------------------------------------------------
// RadioButton（DRadioButton）
// ---------------------------------------------------------------------------

/// `DRadioButton`：受控单选（16 圆指示器 + 可选文本）；选中回传 `on_change(&true)`。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct RadioButton {
    id: ElementId,
    label: Option<SharedString>,
    checked: bool,
    disabled: bool,
    on_change: Option<Rc<dyn Fn(&bool, &mut Window, &mut App) + 'static>>,
}

impl RadioButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), label: None, checked: false, disabled: false, on_change: None }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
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

    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// 单选未选指示器：内圆填充（dark 黑 50%），再画 1px WindowText 圆环（内缩 1px，半径 7）。
fn radio_plain_indicator(p: &Palette, dark: bool, disabled: bool) -> impl IntoElement {
    // 禁用圆环实测（探针 t39）：1px 笔宽 50% 覆盖下 light 需 α120、dark 需 α42，
    // 与 Disabled 组 WindowText 的合成结果不同（Qt 侧 alpha 处理见 known-issues）。
    let border = if disabled {
        if dark {
            DtkColor::from_rgba8(255, 255, 255, 42)
        } else {
            DtkColor::from_rgba8(0, 0, 0, 120)
        }
    } else {
        role_color(p, disabled, Role::WindowText)
    };
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let o = bounds.origin;
            let c = (RADIO_INDICATOR_SIZE / 2.0) as f32;
            let center = point(o.x + px(c), o.y + px(c));
            let fill = if dark {
                DtkColor::rgba(0.0, 0.0, 0.0, 0.5)
            } else {
                DtkColor::rgba(0.0, 0.0, 0.0, 0.0)
            };
            let mut disc = PathBuilder::fill();
            disc.move_to(point(center.x - px(7.), center.y));
            disc.arc_to(point(px(7.), px(7.)), px(0.), false, true, point(center.x + px(7.), center.y));
            disc.arc_to(point(px(7.), px(7.)), px(0.), false, true, point(center.x - px(7.), center.y));
            disc.close();
            if let Ok(path) = disc.build() {
                window.paint_path(path, fill.to_hsla());
            }
            let mut ring = PathBuilder::stroke(px(1.));
            ring.move_to(point(center.x - px(7.), center.y));
            ring.arc_to(point(px(7.), px(7.)), px(0.), false, true, point(center.x + px(7.), center.y));
            ring.arc_to(point(px(7.), px(7.)), px(0.), false, true, point(center.x - px(7.), center.y));
            ring.close();
            if let Ok(path) = ring.build() {
                window.paint_path(path, border.to_hsla());
            }
        },
    )
    .size(px(RADIO_INDICATOR_SIZE as f32))
}

/// 单选选中底：16 实心 accent 圆（内圆孔由动画层叠加，见 [`radio_inner_hole`]）。
fn radio_checked_disc(p: &Palette, disabled: bool) -> impl IntoElement {
    let accent = slider_accent(p, disabled);
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let o = bounds.origin;
            let c = (RADIO_INDICATOR_SIZE / 2.0) as f32;
            let center = point(o.x + px(c), o.y + px(c));
            let mut outer = PathBuilder::fill();
            outer.move_to(point(center.x - px(8.), center.y));
            outer.arc_to(point(px(8.), px(8.)), px(0.), false, true, point(center.x + px(8.), center.y));
            outer.arc_to(point(px(8.), px(8.)), px(0.), false, true, point(center.x - px(8.), center.y));
            outer.close();
            if let Ok(path) = outer.build() {
                window.paint_path(path, accent.to_hsla());
            }
        },
    )
    .size(px(RADIO_INDICATOR_SIZE as f32))
}

/// 单选选中内圆（白/黑孔）：半径 `r` 由 spring 驱动（Fluent `_q_inner_radius`）。
fn radio_inner_hole(dark: bool, r: f64) -> impl IntoElement {
    let inner = if dark {
        DtkColor::rgba(0.0, 0.0, 0.0, 1.0)
    } else {
        DtkColor::rgba(1.0, 1.0, 1.0, 1.0)
    };
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            if r <= 0.0 {
                return;
            }
            let o = bounds.origin;
            let c = (RADIO_INDICATOR_SIZE / 2.0) as f32;
            let center = point(o.x + px(c), o.y + px(c));
            let rr = px(r as f32);
            let mut hole = PathBuilder::fill();
            hole.move_to(point(center.x - rr, center.y));
            hole.arc_to(point(rr, rr), px(0.), false, true, point(center.x + rr, center.y));
            hole.arc_to(point(rr, rr), px(0.), false, true, point(center.x - rr, center.y));
            hole.close();
            if let Ok(path) = hole.build() {
                window.paint_path(path, inner.to_hsla());
            }
        },
    )
    .size(px(RADIO_INDICATOR_SIZE as f32))
    .absolute()
    .left_0()
    .top_0()
}

impl RenderOnce for RadioButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let disabled = self.disabled;
        let checked = self.checked;
        let text_color = role_color(&p, disabled, Role::WindowText);

        // M14：选中跃迁时指示器外扩光环 + 四向星点。
        let burst_state = window.use_keyed_state(
            child_id(&self.id, "radio-burst"),
            cx,
            |_, _| SelectionBurstState::new(checked),
        );
        {
            let animate = crate::motion::enabled(cx) && !disabled;
            burst_state.update(cx, |s, cx| s.observe(checked, animate, cx));
        }
        let burst_progress = burst_state.read(cx).progress();

        // T39：内圆半径目标 = Fluent radioButtonInnerRadius 状态表（悬停/按下跟踪
        // 走元素键控布尔，事件回调写 flags + refresh）。
        let hovered = !disabled && read_flag(&self.id, "hover", cx);
        let pressed = !disabled && read_flag(&self.id, "pressed", cx);
        let inner_target = radio_inner_radius_target(
            checked,
            hovered,
            pressed,
            RADIO_INDICATOR_SIZE / 2.0,
        );
        let mut indicator = div()
            .relative()
            .size(px(RADIO_INDICATOR_SIZE as f32))
            .child(if checked {
                radio_checked_disc(&p, disabled).into_any_element()
            } else {
                radio_plain_indicator(&p, dark, disabled).into_any_element()
            })
            .child(div().absolute().inset_0().with_spring(
                child_id(&self.id, "inner"),
                SpringAnimation::new(spring_micro())
                    .to(inner_target as f32)
                    .from(inner_target as f32),
                move |el, r: f32| {
                    if !checked {
                        return el;
                    }
                    el.child(radio_inner_hole(dark, r as f64))
                },
            ));
        if let Some(progress) = burst_progress {
            indicator = indicator.child(selection_burst_layer(
                progress,
                slider_accent(&p, disabled).to_hsla(),
            ));
        }

        let a11y_id = a11y::id("radio", &self.id.to_string());
        let label = self.label.clone();
        let a11y_label = label
            .clone()
            .unwrap_or_else(|| a11y::label(a11y::KEY_RADIO));

        let root = div()
            .id(self.id.clone())
            .a11y_role(a11y::Role::RadioButton)
            .a11y_id(a11y_id)
            .a11y_label(a11y_label)
            .a11y_toggled(checked)
            .flex()
            .items_center()
            .h(px(SELECTOR_ROW_HEIGHT as f32))
            .pl(px(SELECTOR_LEFT_INSET as f32))
            .child(indicator)
            .children(label.map(|l| {
                div()
                    .ml(px((SELECTOR_SPACING - 1.0) as f32))
                    .text_size(px(16.))
                    .text_color(text_color.to_hsla())
                    .child(l)
            }));
        if disabled {
            root.cursor_default()
        } else {
            let hover_id = self.id.clone();
            let down_id = self.id.clone();
            let up_id = self.id.clone();
            let out_id = self.id.clone();
            root.cursor_pointer()
                .on_hover(move |entered: &bool, window, cx| {
                    set_flag(&hover_id, "hover", *entered, window, cx)
                })
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    set_flag(&down_id, "pressed", true, window, cx)
                })
                .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                    set_flag(&up_id, "pressed", false, window, cx)
                })
                .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                    set_flag(&out_id, "pressed", false, window, cx);
                    set_flag(&out_id, "hover", false, window, cx);
                })
                .when_some(self.on_change, |d, cb| {
                    d.on_click(move |_, w, cx| cb(&true, w, cx))
                })
        }
    }
}

// ---------------------------------------------------------------------------
// Slider（DSlider，自绘：虚线槽 + 圆角/尖角柄 + 刻度 + 左右图标）
// ---------------------------------------------------------------------------

/// 滑条方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SliderOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// 拖拽载荷（gpui 拖动需要 Render 视图作载荷）。
#[derive(Clone)]
struct SliderDrag(ElementId);

impl Render for SliderDrag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// `DSlider`：滑条（自绘 DTK 视觉；行为 = 按下/拖拽绝对定位）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct Slider {
    id: ElementId,
    state: Entity<SliderState>,
    label: Option<SharedString>,
    orientation: SliderOrientation,
    length: f64,
    ticks: usize,
    icons: bool,
    disabled: bool,
    /// 值气泡（拖动/悬浮显示；DSlider::setTipValue 语义）。
    tip: bool,
    /// 值文本格式化（缺省 [`slider_tip_text`]）。
    tip_format: Option<Rc<dyn Fn(f64) -> String + 'static>>,
}

impl Slider {
    pub fn new(state: &Entity<SliderState>) -> Self {
        Self {
            id: ElementId::from(("dtk-slider", state.entity_id())),
            state: state.clone(),
            label: None,
            orientation: SliderOrientation::Horizontal,
            length: 200.0,
            ticks: 0,
            icons: false,
            disabled: false,
            tip: false,
            tip_format: None,
        }
    }

    /// 可访问名（滑条无可见文本；缺省用 `dtk.a11y.slider`）。
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn vertical(mut self) -> Self {
        self.orientation = SliderOrientation::Vertical;
        self
    }

    /// 滑条行程区长度（水平 = 宽，垂直 = 高；不含左右图标）。
    pub fn length(mut self, length: f64) -> Self {
        self.length = length;
        self
    }

    /// 下方/右侧刻度线条数（0 = 无刻度；DSlider::setBelowTicks 的 7 档）。
    pub fn ticks(mut self, count: usize) -> Self {
        self.ticks = count;
        self
    }

    /// 水平滑条左右各加一个 16px 图标按钮（emblem-remove / emblem-added）。
    pub fn icons(mut self, icons: bool) -> Self {
        self.icons = icons;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 值气泡：拖动/悬浮时在行下方显示当前值（DSlider::setTipValue）。
    pub fn tip_value(mut self, tip: bool) -> Self {
        self.tip = tip;
        self
    }

    /// 值文本格式化（缺省 [`slider_tip_text`]：整数 / 一位小数）。
    pub fn tip_format(mut self, fmt: impl Fn(f64) -> String + 'static) -> Self {
        self.tip_format = Some(Rc::new(fmt));
        self
    }

    fn handle_along(&self, ratio: f64, metrics: SliderMetrics) -> f64 {
        slider_handle_offset_for(
            ratio,
            self.length,
            self.orientation == SliderOrientation::Vertical,
            metrics.handle_len,
        )
    }

    /// 控件整体尺寸（含左右图标 / 刻度条带），普通模式。
    pub fn outer_size(&self) -> (f64, f64) {
        self.outer_size_for(SizeMode::Normal)
    }

    /// 控件整体尺寸（含左右图标 / 刻度条带），按尺寸模式取行高。
    pub fn outer_size_for(&self, mode: SizeMode) -> (f64, f64) {
        let row_height = crate::sizemode::slider_row_height(mode);
        match self.orientation {
            SliderOrientation::Horizontal => {
                let icons = if self.icons { SLIDER_ICON_SIZE * 2.0 } else { 0.0 };
                let strip = if self.ticks > 0 { SLIDER_TICK_STRIP_HEIGHT } else { 0.0 };
                (self.length + icons, row_height + strip)
            }
            SliderOrientation::Vertical => (row_height, self.length),
        }
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let mode = cx.dtk_theme().size_mode();
        let metrics = SliderMetrics::for_mode(mode);
        let disabled = self.disabled;
        let vertical = self.orientation == SliderOrientation::Vertical;
        let ratio = self.state.read(cx).percentage().end.clamp(0.0, 1.0) as f64;
        let handle_along = self.handle_along(ratio, metrics);
        let length = self.length;
        let has_ticks = self.ticks > 0;
        let has_icons = self.icons && !vertical;
        // 行程区起点 = 左侧一个图标宽（16）；外框两侧各一个图标（outer_size 已加 32）。
        let icons_w = if has_icons { SLIDER_ICON_SIZE } else { 0.0 };
        let (outer_w, outer_h) = self.outer_size_for(mode);

        // T5 交互态（RenderOnce 无法持态 → crate::flags 元素键控布尔；事件回调
        // 写入 + window.refresh 重绘）：区域悬停（气泡显隐）/ 手柄命中（spring
        // 目标）/ 拖拽中（按下即 sunken）。键 = 区域 id——判别串必须含 tip：
        // 同 state 同几何的两根滑条（一根开气泡一根不开）完全可能，判别串漏
        // tip 时 a11y NodeId（只按叶子 id 哈希）与 flags/spring 键三处同时撞车
        // （T5 实测：--page Slider 启动即 panic Duplicate a11y node id）。
        let inst = format!(
            "{:?}-{}-{}-{}-{}-{}",
            self.orientation, length as i32, self.ticks, self.icons, self.tip, self.disabled
        );
        let area_id = ElementId::from((
            self.id.clone(),
            SharedString::from(format!("area-{inst}")),
        ));
        let area_hover = !disabled && crate::flags::read_flag(&area_id, "area-hover", cx);
        let handle_hover = !disabled && crate::flags::read_flag(&area_id, "handle-hover", cx);
        let dragging = !disabled && crate::flags::read_flag(&area_id, "dragging", cx);
        // 手柄 spring 目标（Fluent 系数归一：静止 1.0 / 悬停 1.27 / 按下 0.73）。
        let scale_target = slider_handle_scale(dragging, handle_hover, disabled);

        let shade = slider_track_color(&p, disabled);
        let accent = slider_accent(&p, disabled);
        let accent_normal = slider_accent(&p, false);
        let tick_color = slider_tick_color(&p, disabled);
        let tick_count = self.ticks;
        let icon_color = DtkColor::from_rgba8(
            SLIDER_ICON_COLOR.0,
            SLIDER_ICON_COLOR.1,
            SLIDER_ICON_COLOR.2,
            255,
        );

        // 拖拽/点击坐标映射用的行程区 bounds（prepaint 记录）
        let area_bounds: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
        let area_bounds_prepaint = area_bounds.clone();
        let area_bounds_down = area_bounds.clone();
        let area_bounds_move = area_bounds.clone();
        let area_bounds_hover = area_bounds.clone();
        let state_down = self.state.clone();
        let state_move = self.state.clone();
        // 拖拽载荷 id 必须逐实例唯一（含方向/行程/刻度/图标/气泡）：gpui 的
        // DragMoveEvent 会派发给全部同型 handler（非光标命中式），同 state
        // 的多根滑条若共用 id，拖 A 时 B 的 handler 也会按自己的轴映射写共享
        // state——表现为「垂直滑条水平拖也会动」。判别串同 area_id（inst）。
        let drag_id = ElementId::from((
            self.id.clone(),
            SharedString::from(format!("drag-{inst}")),
        ));
        let drag_id_move = drag_id.clone();

        let a11y_id = a11y::id("slider", &self.id.to_string());
        let a11y_label = self
            .label
            .clone()
            .unwrap_or_else(|| a11y::label(a11y::KEY_SLIDER));
        let (value, min, max) = {
            let state = self.state.read(cx);
            (
                f64::from(state.value().end()),
                f64::from(state.min_value()),
                f64::from(state.max_value()),
            )
        };

        // 绘制参数快照（spring 闭包逐帧复用；scale 为手柄 spring 插值系数）。
        let paint = SliderPaint {
            handle_along,
            vertical,
            has_ticks,
            accent,
            shade,
            metrics,
            length,
        };

        // 手柄层：启用的滑条走 with_spring（可中断重定向，静止不耗帧；T2 Dial
        // 先例——Fluent QNumberStyleAnimation 存值续播 ≈ spring 重定向）；闭包内
        // 新建 canvas 必须 `.absolute().inset_0()`（0×0 静默不画，T2 实测陷阱）。
        let canvas_layer: AnyElement = if disabled {
            canvas(
                {
                    let bounds = area_bounds_prepaint.clone();
                    move |b: Bounds<Pixels>, _, _| bounds.set(b)
                },
                move |bounds, _, window, _| paint_slider(window, bounds, &paint, scale_target),
            )
            .absolute()
            .left_0()
            .top_0()
            .size_full()
            .into_any_element()
        } else {
            let spring_id = ElementId::from((
                self.id.clone(),
                SharedString::from(format!("handle-scale-{inst}")),
            ));
            div()
                .absolute()
                .inset_0()
                .with_spring(
                    spring_id,
                    SpringAnimation::new(spring_standard())
                        .to(scale_target as f32)
                        .from(scale_target as f32),
                    {
                        let bounds_cell = area_bounds_prepaint.clone();
                        move |el, animated: f32| {
                            el.child(
                                canvas(
                                    {
                                        let bounds = bounds_cell.clone();
                                        move |b: Bounds<Pixels>, _, _| bounds.set(b)
                                    },
                                    move |bounds, _, window, _| {
                                        paint_slider(window, bounds, &paint, animated as f64)
                                    },
                                )
                                .absolute()
                                .inset_0(),
                            )
                        }
                    },
                )
                .into_any_element()
        };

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
            .aria_numeric_value(value)
            .aria_min_numeric_value(min)
            .aria_max_numeric_value(max)
            .relative()
            .w(px(if vertical { metrics.row_height } else { length } as f32))
            .h(px(if vertical { length } else { metrics.row_height } as f32))
            .child(canvas_layer);

        if !disabled {
            let orientation = self.orientation;
            let area_id_down = area_id.clone();
            let area_id_up = area_id.clone();
            let area_id_up_out = area_id.clone();
            let area_id_hover = area_id.clone();
            let area_id_track = area_id.clone();
            area = area
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, window, cx| {
                    // T5：按下即拖拽（QSlider 点击跳动 + sunken；spring pressed 分支）。
                    crate::flags::set_flag(&area_id_down, "dragging", true, window, cx);
                    update_slider_from_position(
                        &state_down,
                        orientation,
                        length,
                        metrics.handle_len,
                        event.position,
                        area_bounds_down.get(),
                        window,
                        cx,
                    );
                })
                .on_drag(SliderDrag(drag_id.clone()), |drag, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| drag.clone())
                })
                .on_drag_move(move |event: &DragMoveEvent<SliderDrag>, window, cx| {
                    if event.drag(cx).0 != drag_id_move {
                        return;
                    }
                    let bounds = area_bounds_move.get();
                    update_slider_from_position(
                        &state_move,
                        orientation,
                        length,
                        metrics.handle_len,
                        event.event.position,
                        bounds,
                        window,
                        cx,
                    );
                })
                .on_mouse_up(MouseButton::Left, move |_: &gpui_kit::MouseUpEvent, window, cx| {
                    crate::flags::set_flag(&area_id_up, "dragging", false, window, cx);
                })
                .on_mouse_up_out(
                    MouseButton::Left,
                    move |_: &gpui_kit::MouseUpEvent, window, cx| {
                        // 区域外松手（拖拽滑出后释放）：拖拽/悬停态一并清。
                        crate::flags::set_flag(&area_id_up_out, "dragging", false, window, cx);
                        crate::flags::set_flag(&area_id_up_out, "handle-hover", false, window, cx);
                        crate::flags::set_flag(&area_id_up_out, "area-hover", false, window, cx);
                    },
                )
                .on_hover(move |entered: &bool, window, cx| {
                    crate::flags::set_flag(&area_id_hover, "area-hover", *entered, window, cx);
                    if !*entered {
                        // 拖拽中指针滑出：气泡随拖拽保持（dragging 仍真），手柄命中清除。
                        crate::flags::set_flag(&area_id_hover, "handle-hover", false, window, cx);
                    }
                })
                .on_mouse_move(move |event: &gpui_kit::MouseMoveEvent, window, cx| {
                    let b = area_bounds_hover.get();
                    if f64::from(b.size.width) <= 0.0 {
                        return;
                    }
                    let (x, y) = (
                        f64::from(event.position.x - b.origin.x),
                        f64::from(event.position.y - b.origin.y),
                    );
                    let inside = slider_point_in_handle(x, y, handle_along, vertical, metrics);
                    crate::flags::set_flag(&area_id_track, "handle-hover", inside, window, cx);
                });
        }

        // T5 值气泡（DSlider::setTipValue + DFloatingWidget 真值）：悬停/拖动时
        // 显示在行下方；x 居中手柄并钳 [−(m−1), 行宽−宽+(m−1)]（updtateTool）；Highlight
        // 底 + HighlightedText 文本 + PM_FrameRadius 圆角 + 1px hairline + T51
        // 等效阴影；显隐即时（QWidget::show，无淡入）。
        let show_tip = self.tip && !disabled && (area_hover || dragging);
        let bubble = show_tip.then(|| {
            let tip_text = match &self.tip_format {
                Some(fmt) => fmt(value),
                None => slider_tip_text(value),
            };
            let font_family = cx.dtk_font().effective_family();
            let text_w = measure_text_width(window, &tip_text, &font_family, SLIDER_TIP_FONT_SIZE);
            let (w, h) = slider_tip_size(text_w, mode);
            let m = slider_tip_padding_for(mode);
            let r = slider_tip_radius_for(mode);
            // 垂直滑条：x 以行程区中心为基准（手柄横向居中），y 贴行程区底。
            let (handle_center_x, slider_width_x) = if vertical {
                (metrics.row_height / 2.0, metrics.row_height)
            } else {
                (handle_along + metrics.handle_len / 2.0, length)
            };
            let bx = slider_tip_offset_x(handle_center_x, w, slider_width_x, m);
            let by = if vertical { length } else { metrics.row_height };
            div()
                .absolute()
                .left(px(bx as f32))
                .top(px(by as f32))
                .w(px(w as f32))
                .h(px(h as f32))
                .rounded(px(r as f32))
                .bg(accent_normal.to_hsla())
                .border_1()
                .border_color(floating_border_color(&p))
                .shadow(vec![floating_box_shadow(mode)])
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(SLIDER_TIP_FONT_SIZE as f32))
                        .line_height(px(SLIDER_TIP_LINE_HEIGHT as f32))
                        .text_color(p.q(ColorGroup::Normal, Role::HighlightedText).to_hsla())
                        .child(tip_text),
                )
        });
        area = area.when_some(bubble, |d, layer| d.child(layer));

        // 刻度条带（水平下方 33px，垂直右侧未实现——collections 只用水平刻度）
        let ticks_layer = (has_ticks && !vertical).then(|| {
            div()
                .absolute()
                .left_0()
                .top(px(metrics.row_height as f32))
                .w(px(length as f32))
                .h(px(SLIDER_TICK_STRIP_HEIGHT as f32))
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let o = bounds.origin;
                            for i in 0..tick_count {
                                let x = slider_tick_x(i, tick_count, length);
                                let b = Bounds::new(
                                    point(o.x + px(x as f32), o.y),
                                    gpui_kit::size(px(1.), px(SLIDER_TICK_LENGTH as f32)),
                                );
                                window.paint_quad(fill(b, tick_color.to_hsla()));
                            }
                        },
                    )
                    .size_full(),
                )
        });

        let icon = |kind: i32, left: bool| {
            let state = self.state.clone();
            let disabled = self.disabled;
            let step = (self.state.read(cx).max_value() - self.state.read(cx).min_value()) / 10.0;
            div()
                .id(ElementId::from((
                    self.id.clone(),
                    SharedString::from(if left { "icon-left" } else { "icon-right" }),
                )))
                .absolute()
                .left(px(if left { 0.0 } else { (outer_w - SLIDER_ICON_SIZE) as f32 }))
                .top(px(((metrics.row_height - SLIDER_ICON_SIZE) / 2.0) as f32))
                .size(px(SLIDER_ICON_SIZE as f32))
                .when(!disabled, |d| {
                    d.cursor_pointer().on_click(move |_, window, cx| {
                        let current = state.read(cx).value().end();
                        let next = current + step * kind as f32;
                        state.update(cx, |s, cx| s.set_value(next, window, cx));
                    })
                })
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let o = bounds.origin;
                            let c = SLIDER_ICON_SIZE / 2.0;
                            let center = point(o.x + px(c as f32), o.y + px(c as f32));
                            let r = 7.0f32;
                            let mut circ = PathBuilder::fill();
                            circ.move_to(point(center.x - px(r), center.y));
                            circ.arc_to(point(px(r), px(r)), px(0.), false, true, point(center.x + px(r), center.y));
                            circ.arc_to(point(px(r), px(r)), px(0.), false, true, point(center.x - px(r), center.y));
                            circ.close();
                            if let Ok(path) = circ.build() {
                                window.paint_path(path, icon_color.to_hsla());
                            }
                            let white = DtkColor::rgba(1.0, 1.0, 1.0, 1.0).to_hsla();
                            // 横杠 8×2（y 7..9）
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(center.x - px(4.), center.y - px(1.)),
                                    gpui_kit::size(px(8.), px(2.)),
                                ),
                                white,
                            ));
                            if kind > 0 {
                                // 竖杠 2×8（x 7..9）
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(center.x - px(1.), center.y - px(4.)),
                                        gpui_kit::size(px(2.), px(8.)),
                                    ),
                                    white,
                                ));
                            }
                        },
                    )
                    .size_full(),
                )
        };

        div()
            .relative()
            .w(px(outer_w as f32))
            .h(px(outer_h as f32))
            .child(
                div()
                    .absolute()
                    .left(px(icons_w as f32))
                    .top_0()
                    .child(area),
            )
            .when_some(ticks_layer, |d, layer| {
                d.child(
                    div()
                        .absolute()
                        .left(px(icons_w as f32))
                        .top_0()
                        .child(layer),
                )
            })
            .when(has_icons, |d| d.child(icon(-1, true)).child(icon(1, false)))
            .into_any_element()
    }
}

/// 滑条绘制参数快照（RenderOnce 期采样，spring 闭包逐帧复用）。
#[derive(Clone, Copy)]
struct SliderPaint {
    handle_along: f64,
    vertical: bool,
    has_ticks: bool,
    accent: DtkColor,
    shade: DtkColor,
    metrics: SliderMetrics,
    length: f64,
}

/// 画滑条本体：虚线槽两段 + 手柄（scale 为 T5 手柄 spring 缩放系数）。
///
/// 手柄绕柄心整体缩放（Fluent `sliderInnerRadius` 内圆动效映射到 DTK 实心柄，
/// 见模块文档）；scale=1.0 即静止黄金观感，槽不受影响。
fn paint_slider(window: &mut Window, bounds: Bounds<Pixels>, paint: &SliderPaint, scale: f64) {
    let o = bounds.origin;
    let SliderPaint { handle_along, vertical, has_ticks, accent, shade, metrics, length } = *paint;
    let colored = !has_ticks;
    let center = handle_along + metrics.handle_len / 2.0;
    // 槽两端各让出柄长/2（chameleon CC_Slider：实色段起点 =
    // groove.left + rectHandle.width/2，灰段终点 = groove.right −
    // rectHandle.width/2；T63 官方示例垂直柄实测：灰段顶 =
    // groove.top + 10、柄下无槽）。
    let half = metrics.handle_len / 2.0;
    if vertical {
        // 下段（min 端，锚定底部）highlight；上段（锚定顶部）灰；
        // 带刻度时下段也灰（chameleon `_d_dtk_sldier_across` 分支）。
        paint_groove_segment(
            window,
            o,
            center,
            length - SLIDER_MARGIN - half,
            true,
            true,
            metrics.row_height,
            if colored { accent } else { shade },
        );
        paint_groove_segment(
            window,
            o,
            SLIDER_MARGIN + half,
            center,
            true,
            false,
            metrics.row_height,
            shade,
        );
    } else {
        paint_groove_segment(
            window,
            o,
            SLIDER_MARGIN + half,
            center,
            false,
            false,
            metrics.row_height,
            if colored { accent } else { shade },
        );
        paint_groove_segment(
            window,
            o,
            center,
            length - SLIDER_MARGIN - half,
            false,
            true,
            metrics.row_height,
            shade,
        );
    }
    if (scale - 1.0).abs() < f64::EPSILON {
        paint_handle(window, o, handle_along, vertical, has_ticks, accent, metrics, 8.0);
    } else {
        let scaled = SliderMetrics {
            handle_len: metrics.handle_len * scale,
            thickness: metrics.thickness * scale,
            row_height: metrics.row_height,
        };
        // 柄心不变：along = 柄心 − 缩放后柄长/2；圆角同比缩放保形状。
        let along = center - scaled.handle_len / 2.0;
        paint_handle(
            window,
            o,
            along,
            vertical,
            has_ticks,
            accent,
            scaled,
            HANDLE_RADIUS * scale,
        );
    }
}

/// 手柄圆角（PM_FrameRadius 普通 8；paint_slider 缩放分支按同比传入）。
const HANDLE_RADIUS: f64 = 8.0;

/// 画一段虚线轨道（a→b 沿主轴；`from_right` 时锚定 b 端）。
fn paint_groove_segment(
    window: &mut Window,
    origin: Point<Pixels>,
    a: f64,
    b: f64,
    vertical: bool,
    from_right: bool,
    row_height: f64,
    color: DtkColor,
) {
    if b <= a {
        return;
    }
    let thick = SLIDER_GROOVE_HEIGHT;
    // 水平槽真值行 14..17；垂直槽列 13..16（Qt 垂直绘制少 1px 取整）。
    let cross = row_height / 2.0 - thick / 2.0 - if vertical { 1.0 } else { 0.0 };
    // 虚线相位锚定：右侧段从 b 往下，左侧段从 a 往上（T39 修：原 p=b 导致
    // from_right=false 的分段永不绘制，垂直上段/水平左段全丢）。
    let mut p = if from_right { b } else { a };
    loop {
        let (s, e) = if from_right { (p - 2.0, p) } else { (p, p + 2.0) };
        let s = s.max(a);
        let e = e.min(b);
        if e > s {
            let bounds = if vertical {
                Bounds::new(
                    point(origin.x + px(cross as f32), origin.y + px(s as f32)),
                    gpui_kit::size(px(thick as f32), px((e - s) as f32)),
                )
            } else {
                Bounds::new(
                    point(origin.x + px(s as f32), origin.y + px(cross as f32)),
                    gpui_kit::size(px((e - s) as f32), px(thick as f32)),
                )
            };
            window.paint_quad(fill(bounds, color.to_hsla()));
        }
        if from_right {
            if p - 3.0 < a {
                break;
            }
            p -= 3.0;
        } else {
            if p + 3.0 > b {
                break;
            }
            p += 3.0;
        }
    }
}

/// 画手柄（圆角矩形 / 带刻度尖角；radius 由调用方传，缩放分支按同比）。
fn paint_handle(
    window: &mut Window,
    origin: Point<Pixels>,
    along: f64,
    vertical: bool,
    ticks: bool,
    color: DtkColor,
    metrics: SliderMetrics,
    radius: f64,
) {
    let len = metrics.handle_len;
    let thick = metrics.thickness;
    let radius = radius.max(2.0);
    // 垂直柄 24 宽 × 20 高（水平 20×24 互换），水平方向留 margin 4。
    let (left, top, w, h) = if vertical {
        (SLIDER_MARGIN, along, thick, len)
    } else {
        (along, SLIDER_MARGIN, len, thick)
    };
    let x = origin.x + px(left as f32);
    let y = origin.y + px(top as f32);

    if !ticks || vertical {
        window.paint_quad(quad(
            Bounds::new(point(x, y), gpui_kit::size(px(w as f32), px(h as f32))),
            Corners::all(px(radius as f32)),
            color.to_hsla(),
            Edges::all(px(0.)),
            DtkColor::rgba(0., 0., 0., 0.).to_hsla(),
            BorderStyle::default(),
        ));
        return;
    }

    // 水平尖角柄（刻度在下方）：上半 2r 圆角矩形 + 底部收口三角。
    // chameleonstyle drawSliderHandle TicksBelow 多边形：直边段 = top+r .. thick−r，
    // 尖点在 (center.x, thick)——收口从 thick−r 起（T63 官方示例 4x 放大逐像素复核：
    // 直边长、尖尾短；原实现自 y+r 收口导致柄圆钝、尾巴过长）。
    let taper_top = thick - radius;
    window.paint_quad(quad(
        Bounds::new(point(x, y), gpui_kit::size(px(len as f32), px((radius * 2.0) as f32))),
        Corners {
            top_left: px(radius as f32),
            top_right: px(radius as f32),
            bottom_left: px(0.),
            bottom_right: px(0.),
        },
        color.to_hsla(),
        Edges::all(px(0.)),
        DtkColor::rgba(0., 0., 0., 0.).to_hsla(),
        BorderStyle::default(),
    ));
    let mut tri = PathBuilder::fill();
    tri.move_to(point(x, y + px(taper_top as f32)));
    tri.line_to(point(x + px(len as f32), y + px(taper_top as f32)));
    tri.line_to(point(x + px((len / 2.0) as f32), y + px(thick as f32)));
    tri.close();
    if let Ok(path) = tri.build() {
        window.paint_path(path, color.to_hsla());
    }
}

/// 由窗口坐标更新滑条值（Qt：柄心行程 [margin+len/2, length-margin-len/2]）。
fn update_slider_from_position(
    state: &Entity<SliderState>,
    orientation: SliderOrientation,
    length: f64,
    handle_len: f64,
    position: Point<Pixels>,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let travel = (length - SLIDER_MARGIN * 2.0 - handle_len).max(1.0);
    let ratio = match orientation {
        SliderOrientation::Horizontal => {
            (f64::from(position.x - bounds.origin.x) - (SLIDER_MARGIN + handle_len / 2.0)) / travel
        }
        SliderOrientation::Vertical => {
            ((length - SLIDER_MARGIN - handle_len / 2.0)
                - f64::from(position.y - bounds.origin.y))
                / travel
        }
    }
    .clamp(0.0, 1.0);
    state.update(cx, |s, cx| {
        let min = s.min_value();
        let max = s.max_value();
        let step = s.step_value();
        let mut value = min + (max - min) * ratio as f32;
        if step > 0.0 && step.is_finite() {
            value = min + ((value - min) / step).round() * step;
        }
        s.set_value(value, window, cx);
    });
}

/// 水平滑条的便捷构造（旧 API 兼容）。
pub fn slider(state: &Entity<SliderState>) -> Slider {
    Slider::new(state)
}

/// 图标引用标记（DtkIcon 在本模块暂未直接使用；保留导入一致性）。
#[allow(dead_code)]
fn _icon_marker(_: icons::DtkIcon) {}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_geometry_matches_qt_static_path() {
        // 普通轨道 50×24 / 可见柄 25×24；紧凑 40×20 / 20×20
        assert_eq!(switch_groove_size_for(SizeMode::Normal), (50.0, 24.0));
        assert_eq!(switch_handle_size_for(SizeMode::Normal), (25.0, 24.0));
        assert_eq!(switch_groove_size_for(SizeMode::Compact), (40.0, 20.0));
        assert_eq!(switch_handle_size_for(SizeMode::Compact), (20.0, 20.0));
        // 整体 = 轨道 + 4px focus 预留
        assert_eq!(switch_button_size_for(SizeMode::Normal), (58.0, 32.0));
        // 轨道宽 = PM 柄宽 × 5/3
        let (gw, _) = switch_groove_size_for(SizeMode::Normal);
        let (pm_w, _) = crate::sizemode::switch_button_handle_size(SizeMode::Normal);
        assert!((gw - pm_w * 5.0 / 3.0).abs() < f64::EPSILON);
    }

    #[test]
    fn switch_colors_truth() {
        // 轨道：light 黑 20% / dark 白 20%
        assert_eq!(switch_groove_color(false).to_hex(), "#00000033");
        assert_eq!(switch_groove_color(true).to_hex(), "#FFFFFF33");
        // 柄未选中：ButtonText 70%
        assert_eq!(switch_handle_off_color(false).to_hex(), "#000000B2");
        assert_eq!(switch_handle_off_color(true).to_hex(), "#FFFFFFB2");
    }

    #[test]
    fn selector_indicator_sizes() {
        assert_eq!(CHECKBOX_INDICATOR_SIZE, 16.0);
        assert_eq!(RADIO_INDICATOR_SIZE, 16.0);
        assert_eq!(CHECKBOX_CHECKED_SIZE, 18.0);
        assert_eq!(SELECTOR_ROW_HEIGHT, 28.0);
        assert_eq!(SELECTOR_SPACING, 9.0);
        assert_eq!(SELECTOR_LEFT_INSET, 4.0);
    }

    #[test]
    fn slider_metrics() {
        assert_eq!(SLIDER_GROOVE_HEIGHT, 4.0);
        assert_eq!(slider_handle_size(), (20.0, 24.0));
        assert_eq!(SLIDER_ROW_HEIGHT, 32.0);
        // PM_SliderLength / PM_SliderControlThickness 随尺寸模式
        assert_eq!(slider_handle_size_for(SizeMode::Compact), (16.0, 20.0));
        assert_eq!(slider_handle_size_for(SizeMode::Normal), (20.0, 24.0));
    }

    #[test]
    fn slider_handle_offset_matches_qt() {
        // 479 宽、值 0 → 偏移 4；值 1 → 4 + (479-28)
        assert_eq!(slider_handle_offset(0.0, 479.0, false), 4.0);
        assert_eq!(slider_handle_offset(1.0, 479.0, false), 455.0);
        // 垂直：值 0 在底部（283 - 28）
        assert_eq!(slider_handle_offset(0.0, 283.0, true), 259.0);
        assert_eq!(slider_handle_offset(1.0, 283.0, true), 4.0);
        // 50% → round(0.5*451)=226 → 230（Qt 探针 232 用 max=99 的 50/99）
        assert_eq!(slider_handle_offset(0.5, 479.0, false), 230.0);
    }

    #[test]
    fn slider_tick_positions_match_qt_strip() {
        // 507 宽 7 档：14, 93, 173, 253, 333, 413, 493（Qt 非 AA 线取 floor）
        assert_eq!(slider_tick_x(0, 7, 507.0), 14.0);
        assert_eq!(slider_tick_x(1, 7, 507.0), 93.0);
        assert_eq!(slider_tick_x(2, 7, 507.0), 173.0);
        assert_eq!(slider_tick_x(3, 7, 507.0), 253.0);
        assert_eq!(slider_tick_x(4, 7, 507.0), 333.0);
        assert_eq!(slider_tick_x(5, 7, 507.0), 413.0);
        assert_eq!(slider_tick_x(6, 7, 507.0), 493.0);
    }

    #[test]
    fn slider_ratio_mapping() {
        assert_eq!(slider_ratio(0.0, 0.0, 100.0), 0.0);
        assert_eq!(slider_ratio(50.0, 0.0, 100.0), 0.5);
        assert_eq!(slider_ratio(100.0, 0.0, 100.0), 1.0);
        assert_eq!(slider_ratio(150.0, 0.0, 100.0), 1.0);
        assert_eq!(slider_ratio(-10.0, 0.0, 100.0), 0.0);
        assert_eq!(slider_ratio(5.0, 5.0, 5.0), 0.0);
    }

    #[test]
    fn slider_tick_positions_include_ends() {
        let ticks = slider_tick_positions(0.0, 100.0, 25.0);
        assert_eq!(ticks, vec![0.0, 0.25, 0.5, 0.75, 1.0]);
        let ticks = slider_tick_positions(0.0, 100.0, 30.0);
        assert_eq!(ticks.len(), 5);
        assert_eq!(*ticks.last().unwrap(), 1.0);
        assert_eq!(slider_tick_positions(0.0, 100.0, 0.0), vec![0.0]);
    }

    #[test]
    fn slider_snap_to_ticks() {
        assert_eq!(slider_snap(47.0, 0.0, 100.0, 25.0), 50.0);
        assert_eq!(slider_snap(12.0, 0.0, 100.0, 25.0), 0.0);
        assert_eq!(slider_snap(120.0, 0.0, 100.0, 25.0), 100.0);
        assert_eq!(slider_snap(47.0, 0.0, 100.0, 0.0), 47.0);
    }

    #[test]
    fn slider_handle_scale_matches_fluent_inner_radius() {
        // Fluent sliderInnerRadius：0.55 静止 / 0.70 悬停 / 0.40 按下，归一到静止
        assert!((slider_handle_scale(false, false, false) - 1.0).abs() < 1e-12);
        assert!((slider_handle_scale(false, true, false) - 0.70 / 0.55).abs() < 1e-12);
        assert!((slider_handle_scale(true, false, false) - 0.40 / 0.55).abs() < 1e-12);
        // 按下优先于悬停（上游先查 State_Sunken）；禁用恒静止
        assert!((slider_handle_scale(true, true, false) - 0.40 / 0.55).abs() < 1e-12);
        assert_eq!(slider_handle_scale(true, true, true), 1.0);
        // 时长真值（Fluent CC_Slider 过渡 setDuration(300)）
        assert_eq!(SLIDER_HANDLE_SPRING_MS, 300);
    }

    #[test]
    fn slider_handle_hit_rest_rect() {
        let m = SliderMetrics { handle_len: 20.0, thickness: 24.0, row_height: 32.0 };
        // 水平：柄 20×24 在 along=4 → x 4..24、y 4..28
        assert!(slider_point_in_handle(4.0, 16.0, 4.0, false, m));
        assert!(slider_point_in_handle(24.0, 4.0, 4.0, false, m));
        assert!(!slider_point_in_handle(25.0, 16.0, 4.0, false, m));
        assert!(!slider_point_in_handle(4.0, 29.0, 4.0, false, m));
        // 垂直：柄 24×20 在 along=100 → x 4..28、y 100..120
        assert!(slider_point_in_handle(16.0, 120.0, 100.0, true, m));
        assert!(!slider_point_in_handle(3.0, 110.0, 100.0, true, m));
    }

    #[test]
    fn slider_tip_geometry_matches_ct_floating_widget() {
        assert_eq!(slider_tip_radius_for(SizeMode::Normal), 8.0);
        assert_eq!(slider_tip_radius_for(SizeMode::Compact), 6.0);
        let m = crate::floating::floating_shadow_margins_for(SizeMode::Normal);
        // CT_FloatingWidget：w = 2m + max(2r, text_w + r)、h = 2m + max(2r, line_h)
        let (w, h) = slider_tip_size(40.0, SizeMode::Normal);
        assert_eq!(w, 2.0 * m + (2.0 * 8.0f64).max(40.0 + 8.0));
        assert_eq!(h, 2.0 * m + (2.0 * 8.0f64).max(SLIDER_TIP_LINE_HEIGHT));
        // 窄文本宽度由 2r 兜底
        let (w, _) = slider_tip_size(2.0, SizeMode::Normal);
        assert_eq!(w, 2.0 * m + 16.0);
    }

    #[test]
    fn slider_tip_offset_clamps_with_qt_shadow_marge() {
        // Qt updtateTool：shadowMarge = PM_FloatingWidgetShadowMargins − 1 = 5
        assert_eq!(slider_tip_offset_x(100.0, 40.0, 200.0, 6.0), 80.0);
        // 居中 x=−10 < 0 → 钳 −5
        assert_eq!(slider_tip_offset_x(10.0, 40.0, 200.0, 6.0), -5.0);
        // 居中 x=175 > 200−40+5=165 → 钳 165
        assert_eq!(slider_tip_offset_x(195.0, 40.0, 200.0, 6.0), 165.0);
    }

    #[test]
    fn slider_tip_text_int_semantics() {
        // QSlider/DSlider int 语义：整数直显；连续值退一位小数
        assert_eq!(slider_tip_text(50.0), "50");
        assert_eq!(slider_tip_text(-3.0), "-3");
        assert_eq!(slider_tip_text(0.0), "0");
        assert_eq!(slider_tip_text(33.3), "33.3");
        assert_eq!(slider_tip_text(7.34), "7.3");
    }

    #[test]
    fn tri_state_roundtrip() {
        assert_eq!(TriState::from(true), TriState::Checked);
        assert_eq!(TriState::from(false), TriState::Unchecked);
        assert_ne!(TriState::PartiallyChecked, TriState::Checked);
        assert_eq!(TriState::default(), TriState::Unchecked);
    }

    #[test]
    fn icon_marker_compiles() {
        let icon = icons::DtkIcon::from_theme("search");
        assert_eq!(f64::from(icon.icon_size()), 16.0);
    }

    // ---- T39 选择器微动效 ----

    #[test]
    fn switch_thumb_travel_and_offset() {
        // 普通轨道 50、柄 25 → 行程 25；紧凑 40/20 → 20
        assert_eq!(switch_thumb_travel(50.0, 25.0), 25.0);
        assert_eq!(switch_thumb_travel(40.0, 20.0), 20.0);
        assert_eq!(switch_thumb_travel(20.0, 25.0), 0.0);
        assert_eq!(switch_thumb_offset(0.0, 50.0, 25.0), 0.0);
        assert_eq!(switch_thumb_offset(0.5, 50.0, 25.0), 12.5);
        assert_eq!(switch_thumb_offset(1.0, 50.0, 25.0), 25.0);
        // 位置钳 [0,1]
        assert_eq!(switch_thumb_offset(-1.0, 50.0, 25.0), 0.0);
        assert_eq!(switch_thumb_offset(2.0, 50.0, 25.0), 25.0);
    }

    #[test]
    fn switch_drag_position_maps_pointer() {
        // Fluent：position = pressPosition + dragDistance / thumbTravel
        assert_eq!(switch_drag_position(0.0, 12.5, 25.0), 0.5);
        assert_eq!(switch_drag_position(1.0, -25.0, 25.0), 0.0);
        assert_eq!(switch_drag_position(0.0, 100.0, 25.0), 1.0);
        assert_eq!(switch_drag_position(0.4, -100.0, 25.0), 0.0);
        // 行程退化时按 1 计，不除零
        assert_eq!(switch_drag_position(0.5, 0.5, 0.0), 1.0);
    }

    #[test]
    fn switch_drag_commit_threshold() {
        assert!(!switch_drag_commit(0.0));
        assert!(!switch_drag_commit(0.499));
        assert!(switch_drag_commit(0.5));
        assert!(switch_drag_commit(1.0));
    }

    #[test]
    fn switch_thumb_width_and_x_stay_in_groove() {
        // 静止保持真值柄宽；悬停/按下微加宽，按下优先
        assert_eq!(switch_thumb_width(25.0, false, false), 25.0);
        assert_eq!(switch_thumb_width(25.0, true, false), 27.0);
        assert_eq!(switch_thumb_width(25.0, false, true), 30.0);
        assert_eq!(switch_thumb_width(25.0, true, true), 30.0);
        // 静止两端与静态真值一致
        assert_eq!(switch_thumb_x(0.0, 50.0, 25.0, false, false), 0.0);
        assert_eq!(switch_thumb_x(1.0, 50.0, 25.0, false, false), 25.0);
        // 加宽后贴边不越界（钳回轨道）
        assert_eq!(switch_thumb_x(0.0, 50.0, 25.0, true, false), 0.0);
        assert_eq!(switch_thumb_x(1.0, 50.0, 25.0, true, false), 23.0);
        assert_eq!(switch_thumb_x(1.0, 50.0, 25.0, false, true), 20.0);
        assert_eq!(switch_thumb_x(0.5, 50.0, 25.0, false, true), 10.0);
    }

    #[test]
    fn radio_inner_radius_state_table() {
        let outer = 8.0;
        // Fluent radioButtonInnerRadius 分支顺序：按下 > 悬停(未选) > 悬停(选) > 选中 > 未选
        assert!((radio_inner_radius_target(true, false, true, outer) - 3.2).abs() < 1e-12);
        assert!((radio_inner_radius_target(true, true, true, outer) - 3.2).abs() < 1e-12);
        assert_eq!(radio_inner_radius_target(false, true, false, outer), 0.0);
        assert!((radio_inner_radius_target(true, true, false, outer) - outer / 1.8).abs() < 1e-12);
        assert_eq!(radio_inner_radius_target(true, false, false, outer), 4.0);
        assert_eq!(radio_inner_radius_target(false, false, false, outer), 0.0);
    }

    #[test]
    fn checkbox_check_box_grows_to_icon() {
        assert_eq!(checkbox_check_box(0.0), (1.0, 16.0, 2.0));
        assert_eq!(checkbox_check_box(1.0), (0.5, 17.0, 5.0));
        let (x, s, r) = checkbox_check_box(0.5);
        assert_eq!((x, s, r), (0.75, 16.5, 3.5));
        // 越界钳制
        assert_eq!(checkbox_check_box(2.0), checkbox_check_box(1.0));
        assert_eq!(checkbox_check_box(-1.0), checkbox_check_box(0.0));
    }

    #[test]
    fn checkbox_check_clip_reveals_left_to_right() {
        let pts = CHECKBOX_CHECK_POINTS;
        assert!(clip_polyline_x(&pts, 0.0).is_empty());
        assert!(clip_polyline_x(&pts, 3.5).is_empty());
        // 首段中点
        let segs = clip_polyline_x(&pts, 5.0);
        assert_eq!(segs.len(), 1);
        let ((ax, ay), (bx, by)) = segs[0];
        assert_eq!((ax, ay), (3.5, 9.0));
        assert!((bx - 5.0).abs() < 1e-12);
        assert!((by - 10.75).abs() < 1e-12);
        // 肘部：首段完整、第二段零长丢弃
        let segs = clip_polyline_x(&pts, 6.5);
        assert_eq!(segs, vec![((3.5, 9.0), (6.5, 12.5))]);
        // 第二段中点：首段完整 + 第二段裁到一半
        let segs = clip_polyline_x(&pts, 11.0);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0], ((3.5, 9.0), (6.5, 12.5)));
        let ((ax, ay), (bx, by)) = segs[1];
        assert_eq!((ax, ay), (6.5, 12.5));
        assert!((bx - 11.0).abs() < 1e-12);
        assert!((by - 6.5).abs() < 1e-12);
        // 全揭示
        assert_eq!(clip_polyline_x(&pts, 15.5), vec![((3.5, 9.0), (6.5, 12.5)), ((6.5, 12.5), (15.5, 0.5))]);
        assert_eq!(clip_polyline_x(&pts, 99.0).len(), 2);
    }

    #[test]
    fn selector_springs_are_critical_and_micro_is_quick() {
        use crate::motion::spring_settle_ms;
        // 两种弹簧都临界阻尼（无过冲）
        assert!((spring_micro().canonical().1 - 1.0).abs() < 1e-6);
        assert!((spring_drag().canonical().1 - 1.0).abs() < 1e-6);
        let micro = spring_settle_ms(spring_micro(), 0.0, 1.0);
        let drag = spring_settle_ms(spring_drag(), 0.0, 1.0);
        // 150ms 处残余 <2%：感知时长贴近 Fluent 的 150ms，收敛上界 <400ms
        assert!(micro > 100 && micro < 400, "micro settle = {micro}");
        assert!(drag < micro, "drag {drag} < micro {micro}");
    }
}
