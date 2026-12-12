//! 径向仪表盘 RadialGauge（B17 `ExRadialGauge` 语义直译）。
//!
//! 真值来源：`ExWidgets/gauges/exradialgauge.{h,cpp}`（230+1376 行，全自绘）。
//!
//! - **几何**：边长 `side = min(w,h)`；刻度环半径
//!   `radius = max(1, side/2 − scalePadding − scaleWidth/2 − 1)`；
//!   角度以正上方为 0°、顺时针为正；`sweep = fmod(maxAngle − minAngle, 360)`，
//!   ≤ 0 时 +360（满圆 360）。
//! - **刻度**：主刻度数 = `min(配置, min(range+1, 180))`（range ≤ 0 → 0），
//!   次刻度数 = `min(配置, max(0, 720/(主刻度间隔) − 1))`。
//! - **三种刻度环模式**：Track（纯轨道）/ Progress（数值进度，可渐变 +
//!   扫过扇形）/ Range（彩色区间，from/to 分数排序后绘制）。
//! - **端点扩展**：非满圆时 Qt 把绘弧向两端各延 1°（`EndpointExtensionAngle`），
//!   避免圆头端点在起止角处错位；满圆不延。
//! - **指针**：线形（RoundCap）/ 三角（尖 → 中心两侧 → 尾），轴心双圆
//!   （指针色 + Base 0.38 半径）。
//! - **文本**：主刻度数值标签（半径 = ring − scaleWidth/2 − labelPadding）、
//!   当前值（底部/中心两种位置，字号自动 `clamp(side×0.12, 14, 38)`）、
//!   标题（值字号 ×0.48，至少 8）。
//!
//! 本仓差异（记录在案）：Qt 的 `QConicalGradient` 用分段弧近似（每段实色，
//! 视觉连续）；圆头端点以端点圆补画（PathBuilder 无 cap 配置）；数值动画用
//! 16ms tick 循环线性插值（Qt `QVariantAnimation` 缺省缓动也是线性）。

use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, point, px, AnyElement, App, Context, ElementId, Entity, FontWeight, Hsla,
    IntoElement, PathBuilder, RenderOnce, SharedString, Window,
};

use theme::palette::{ColorGroup, Role};
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};

/// 主刻度上限（`MaximumMajorTickCount`）。
pub const RADIAL_GAUGE_MAX_MAJOR_TICKS: usize = 180;
/// 刻度总数上限（`MaximumTickCount`）。
pub const RADIAL_GAUGE_MAX_TICKS: usize = 720;
/// 非满圆时的端点扩展角（`EndpointExtensionAngle`）。
pub const RADIAL_GAUGE_ENDPOINT_EXTENSION: f64 = 1.0;
/// `sizeHint()`。
pub const RADIAL_GAUGE_DEFAULT_SIZE: f64 = 240.0;
/// `minimumSizeHint()`。
pub const RADIAL_GAUGE_MIN_SIZE: f64 = 100.0;
/// 动画帧间隔。
pub const RADIAL_GAUGE_TICK_MS: u64 = 16;

// ---------------------------------------------------------------------------
// 枚举与区间
// ---------------------------------------------------------------------------

/// 刻度环绘制模式（`ExRadialGauge::ScaleMode`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadialScaleMode {
    /// 纯 Track。
    Track,
    /// 数值进度（缺省）。
    #[default]
    Progress,
    /// 彩色区间。
    Range,
}

/// 指针样式（`ExRadialGauge::NeedleStyle`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadialNeedleStyle {
    /// 不画指针。
    None,
    /// 线形指针（缺省）。
    #[default]
    Line,
    /// 三角指针。
    Triangle,
}

/// 当前值位置（`ExRadialGauge::ValuePosition`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadialValuePosition {
    /// 盘面中心偏下。
    Center,
    /// 底部（缺省）。
    #[default]
    Bottom,
}

/// 端点样式（`Qt::PenCapStyle` 的可移植子集）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadialCap {
    /// 圆头（缺省）。
    #[default]
    Round,
    /// 平头。
    Flat,
    /// 方头（本仓按平头近似，差异记录在案）。
    Square,
}

/// 刻度环上的彩色区间（`ExRadialGaugeRange`）。
#[derive(Clone, Debug, PartialEq)]
pub struct RadialGaugeRange {
    /// 起始数值。
    pub from_value: i32,
    /// 结束数值。
    pub to_value: i32,
    /// 区间颜色（None = 强调色）。
    pub color: Option<Hsla>,
}

impl RadialGaugeRange {
    /// 新建区间。
    pub fn new(from_value: i32, to_value: i32, color: Option<Hsla>) -> Self {
        Self {
            from_value,
            to_value,
            color,
        }
    }
}

// ---------------------------------------------------------------------------
// 纯几何真值（单测锚点）
// ---------------------------------------------------------------------------

/// 扫掠角：`fmod(max−min, 360)`，≤ 0 时 +360。
pub fn radial_gauge_sweep_angle(minimum_angle: f64, maximum_angle: f64) -> f64 {
    let mut sweep = (maximum_angle - minimum_angle) % 360.0;
    if sweep <= 0.0 {
        sweep += 360.0;
    }
    sweep
}

/// 数值分数：`(value−min)/range` 钳 [0,1]；range ≤ 0 → 0；反向外观取 `1−f`。
pub fn radial_gauge_value_fraction(
    value: f64,
    minimum: f64,
    maximum: f64,
    inverted: bool,
) -> f64 {
    let range = maximum - minimum;
    if range <= 0.0 {
        return 0.0;
    }
    let fraction = ((value - minimum) / range).clamp(0.0, 1.0);
    if inverted {
        1.0 - fraction
    } else {
        fraction
    }
}

/// 极坐标点：角度以正上方为 0°、顺时针为正（Qt `pointAtAngle`）。
pub fn radial_gauge_point_at(
    center_x: f64,
    center_y: f64,
    radius: f64,
    angle_deg: f64,
) -> (f64, f64) {
    let radians = angle_deg.to_radians();
    (
        center_x + radius * radians.sin(),
        center_y - radius * radians.cos(),
    )
}

/// 刻度环半径：`max(1, side/2 − padding − width/2 − 1)`。
pub fn radial_gauge_scale_radius(side: f64, scale_padding: f64, scale_width: f64) -> f64 {
    (side * 0.5 - scale_padding - scale_width * 0.5 - 1.0).max(1.0)
}

/// 端点扩展角：非满圆 1°，满圆 0°。
pub fn radial_gauge_endpoint_extension(sweep: f64) -> f64 {
    if sweep < 360.0 - 0.001 {
        RADIAL_GAUGE_ENDPOINT_EXTENSION
    } else {
        0.0
    }
}

/// 主刻度数：`range > 0 ? min(配置, min(range+1, 180)) : 0`。
pub fn radial_gauge_major_tick_count(range: i64, configured: usize) -> usize {
    if range <= 0 {
        return 0;
    }
    configured.min((range + 1).min(RADIAL_GAUGE_MAX_MAJOR_TICKS as i64) as usize)
}

/// 次刻度数：`min(配置, max(0, 720/主刻度间隔 − 1))`。
pub fn radial_gauge_minor_tick_count(configured: usize, major_tick_count: usize) -> usize {
    let major_interval = (major_tick_count.max(1) - 1).max(1);
    let maximum = (RADIAL_GAUGE_MAX_TICKS / major_interval).saturating_sub(1);
    configured.min(maximum)
}

/// 主刻度数值：末刻度强制 maximum，否则 `minimum + round(range×logical)`。
pub fn radial_gauge_label_value(
    minimum: i64,
    maximum: i64,
    logical_fraction: f64,
    is_last: bool,
) -> i64 {
    if is_last {
        return maximum;
    }
    minimum
        + ((maximum - minimum) as f64 * logical_fraction).round() as i64
}

/// 刻度角：`minimumAngle + sweep × fraction`。
pub fn radial_gauge_tick_angle(minimum_angle: f64, sweep: f64, fraction: f64) -> f64 {
    minimum_angle + sweep * fraction
}

/// 一段弧的 `(起始角, 跨角)`（顶部 0° 顺时针；含端点扩展规则）。
pub fn radial_gauge_section_arc(
    minimum_angle: f64,
    sweep: f64,
    first_fraction: f64,
    second_fraction: f64,
    endpoint_extension: f64,
) -> (f64, f64) {
    let mut first = first_fraction.clamp(0.0, 1.0);
    let mut second = second_fraction.clamp(0.0, 1.0);
    if first > second {
        std::mem::swap(&mut first, &mut second);
    }
    let mut start = minimum_angle + sweep * first;
    let mut span = sweep * (second - first);
    if endpoint_extension > 0.0 && first <= 1e-9 {
        start -= endpoint_extension;
        span += endpoint_extension;
    }
    if endpoint_extension > 0.0 && (second - 1.0).abs() <= 1e-9 {
        span += endpoint_extension;
    }
    (start, span)
}

/// 自动值字号：`clamp(round(side×0.12), 14, 38)`；显式 > 0 用之。
pub fn radial_gauge_value_font_size(side: f64, configured: f64) -> f64 {
    if configured > 0.0 {
        configured
    } else {
        (side * 0.12).round().clamp(14.0, 38.0)
    }
}

/// 标题字号：`max(8, round(值字号×0.48))`。
pub fn radial_gauge_title_font_size(value_font: f64) -> f64 {
    (value_font * 0.48).round().max(8.0)
}

/// 标签字号：`min(配置, max(1, round(side×0.12)))`。
pub fn radial_gauge_label_font_size(configured: f64, side: f64) -> f64 {
    configured.min((side * 0.12).round().max(1.0))
}

/// 当前值文本：`sliderPosition [unit]`。
pub fn radial_gauge_value_text(value: i32, unit: &str) -> String {
    if unit.is_empty() {
        value.to_string()
    } else {
        format!("{value} {unit}")
    }
}

/// 当前值中心 y：`(中心 ? cy+0.38r : cy+0.72r) + titleOffset`。
pub fn radial_gauge_value_center_y(
    center_y: f64,
    radius: f64,
    position: RadialValuePosition,
    title_offset: f64,
) -> f64 {
    let base = match position {
        RadialValuePosition::Center => center_y + radius * 0.38,
        RadialValuePosition::Bottom => center_y + radius * 0.72,
    };
    base + title_offset
}

/// 标题偏移：`clamp(值行高×0.1, 2, 5)`（无标题 0）。
pub fn radial_gauge_title_offset(title: &str, value_font: f64) -> f64 {
    if title.is_empty() {
        0.0
    } else {
        (value_font * 1.2 * 0.1).clamp(2.0, 5.0)
    }
}

/// 鼠标位置 → 数值（`positionFromPoint` 直译；含满圆起点歧义与对角均分）。
#[allow(clippy::too_many_arguments)]
pub fn radial_gauge_position_from_point(
    x: f64,
    y: f64,
    center_x: f64,
    center_y: f64,
    minimum_angle: f64,
    maximum_angle: f64,
    inverted: bool,
    minimum: i32,
    maximum: i32,
    current_fraction: f64,
) -> i32 {
    let dx = x - center_x;
    let dy = y - center_y;
    if dx.abs() < 1e-6 && dy.abs() < 1e-6 {
        return minimum + ((maximum - minimum) as f64 * current_fraction).round() as i32;
    }
    let mut angle = dx.atan2(-dy).to_degrees();
    while angle < minimum_angle {
        angle += 360.0;
    }
    while angle >= minimum_angle + 360.0 {
        angle -= 360.0;
    }
    let sweep = radial_gauge_sweep_angle(minimum_angle, maximum_angle);
    let end_angle = minimum_angle + sweep;
    if (sweep - 360.0).abs() < 0.0001
        && (angle - minimum_angle).abs() < 0.0001
        && current_fraction > 0.5
    {
        angle = end_angle;
    }
    if angle > end_angle {
        let circular = |a: f64, b: f64| ((a - b) % 360.0 + 540.0) % 360.0 - 180.0;
        let min_distance = circular(angle, minimum_angle).abs();
        let max_distance = circular(angle, end_angle).abs();
        angle = if (min_distance - max_distance).abs() < 0.0001 {
            if current_fraction < 0.5 {
                minimum_angle
            } else {
                end_angle
            }
        } else if min_distance < max_distance {
            minimum_angle
        } else {
            end_angle
        };
    }
    let mut fraction = (angle - minimum_angle) / sweep;
    if inverted {
        fraction = 1.0 - fraction;
    }
    let range = i64::from(maximum) - i64::from(minimum);
    let position = i64::from(minimum) + (fraction * range as f64).round() as i64;
    position.clamp(i64::from(minimum), i64::from(maximum)) as i32
}

/// 两色线性混合（Hsla 逐分量）。
pub fn radial_gauge_mix_color(from: Hsla, to: Hsla, t: f64) -> Hsla {
    let t = t.clamp(0.0, 1.0) as f32;
    Hsla {
        h: from.h + (to.h - from.h) * t,
        s: from.s + (to.s - from.s) * t,
        l: from.l + (to.l - from.l) * t,
        a: from.a + (to.a - from.a) * t,
    }
}

// ---------------------------------------------------------------------------
// 状态实体
// ---------------------------------------------------------------------------

/// 径向仪表盘状态（QDial 值域 + ExRadialGauge 全部属性）。
pub struct RadialGaugeState {
    /// 量程下限。
    pub minimum: i32,
    /// 量程上限。
    pub maximum: i32,
    /// 目标数值。
    pub value: i32,
    /// 动画中的显示值。
    pub displayed_value: f64,
    /// 是否允许交互修改。
    pub interactive: bool,
    /// 数值动画时长（ms；0 = 关闭）。
    pub value_animation_duration: u64,
    /// 刻度环模式。
    pub scale_mode: RadialScaleMode,
    /// 起始角（正上方 0°，顺时针正）。
    pub minimum_angle: f64,
    /// 结束角。
    pub maximum_angle: f64,
    /// 主刻度数（含两端）。
    pub major_tick_count: usize,
    /// 相邻主刻度间次刻度数。
    pub minor_tick_count: usize,
    /// 刻度环线宽。
    pub scale_width: f64,
    /// 刻度环与控件外缘间距。
    pub scale_padding: f64,
    /// 是否画 Track。
    pub track_visible: bool,
    /// Track 颜色（None = Mid）。
    pub track_color: Option<Hsla>,
    /// Track 端点样式。
    pub track_cap: RadialCap,
    /// 进度/区间弧端点样式。
    pub ring_cap: RadialCap,
    /// 进度弧是否渐变。
    pub progress_gradient_enabled: bool,
    /// 是否画扫过扇形。
    pub sweep_area_visible: bool,
    /// 扫过扇形不透明度。
    pub sweep_area_opacity: f64,
    /// 渐变起点色（None = 强调色提亮 135%）。
    pub progress_gradient_start_color: Option<Hsla>,
    /// 渐变终点色（None = 强调色）。
    pub progress_gradient_end_color: Option<Hsla>,
    /// 指针线宽。
    pub needle_width: f64,
    /// 指针样式。
    pub needle_style: RadialNeedleStyle,
    /// 指针长度比例（0.05..1）。
    pub needle_length: f64,
    /// 次刻度长度。
    pub tick_length: f64,
    /// 次刻度线宽。
    pub tick_width: f64,
    /// 主刻度长度。
    pub major_tick_length: f64,
    /// 主刻度线宽。
    pub major_tick_width: f64,
    /// 刻度与刻度环间距。
    pub tick_padding: f64,
    /// 是否显示数值标签。
    pub labels_visible: bool,
    /// 标签与环内缘间距。
    pub label_padding: f64,
    /// 标签字号。
    pub label_font_pixel_size: f64,
    /// 是否画轴心。
    pub hub_visible: bool,
    /// 轴心半径。
    pub hub_radius: f64,
    /// 是否显示当前值。
    pub value_visible: bool,
    /// 当前值位置。
    pub value_position: RadialValuePosition,
    /// 标题。
    pub title: SharedString,
    /// 单位。
    pub unit: SharedString,
    /// 值字号（0 = 自动）。
    pub value_font_pixel_size: f64,
    /// 指针颜色（None = 强调色）。
    pub needle_color: Option<Hsla>,
    /// 刻线颜色（None = Text α150）。
    pub tick_color: Option<Hsla>,
    /// 标签颜色（None = Text α180）。
    pub label_color: Option<Hsla>,
    /// 值/标题/单位颜色（None = Text）。
    pub value_color: Option<Hsla>,
    /// 彩色区间。
    pub ranges: Vec<RadialGaugeRange>,
    /// 是否为反向外观（QDial::invertedAppearance）。
    pub inverted: bool,

    animation_from: f64,
    animation_started: Option<Instant>,
    running: bool,
    epoch: u64,
}

impl RadialGaugeState {
    /// 缺省构造（QDial 0..100、值 0 + ExRadialGauge 属性缺省）。
    pub fn new() -> Self {
        Self {
            minimum: 0,
            maximum: 100,
            value: 0,
            displayed_value: 0.0,
            interactive: true,
            value_animation_duration: 500,
            scale_mode: RadialScaleMode::Progress,
            minimum_angle: -135.0,
            maximum_angle: 135.0,
            major_tick_count: 11,
            minor_tick_count: 4,
            scale_width: 8.0,
            scale_padding: 12.0,
            track_visible: true,
            track_color: None,
            track_cap: RadialCap::Round,
            ring_cap: RadialCap::Round,
            progress_gradient_enabled: false,
            sweep_area_visible: false,
            sweep_area_opacity: 0.16,
            progress_gradient_start_color: None,
            progress_gradient_end_color: None,
            needle_width: 10.0,
            needle_style: RadialNeedleStyle::Line,
            needle_length: 0.62,
            tick_length: 7.0,
            tick_width: 1.5,
            major_tick_length: 10.0,
            major_tick_width: 2.0,
            tick_padding: 8.0,
            labels_visible: false,
            label_padding: 28.0,
            label_font_pixel_size: 11.0,
            hub_visible: false,
            hub_radius: 11.0,
            value_visible: true,
            value_position: RadialValuePosition::Bottom,
            title: SharedString::default(),
            unit: SharedString::default(),
            value_font_pixel_size: 0.0,
            needle_color: None,
            tick_color: None,
            label_color: None,
            value_color: None,
            ranges: Vec::new(),
            inverted: false,
            animation_from: 0.0,
            animation_started: None,
            running: false,
            epoch: 0,
        }
    }

    /// 量程。
    pub fn set_range(&mut self, minimum: i32, maximum: i32, cx: &mut Context<Self>) {
        if maximum < minimum {
            return;
        }
        self.minimum = minimum;
        self.maximum = maximum;
        self.value = self.value.clamp(minimum, maximum);
        self.displayed_value = self.value as f64;
        cx.notify();
    }

    /// 设值（带 500ms 线性动画；duration = 0 直设）。
    pub fn set_value(&mut self, value: i32, cx: &mut Context<Self>) {
        let value = value.clamp(self.minimum, self.maximum);
        if value == self.value {
            return;
        }
        self.value = value;
        if self.value_animation_duration == 0 {
            self.displayed_value = value as f64;
            cx.notify();
            return;
        }
        self.animation_from = self.displayed_value;
        self.animation_started = Some(Instant::now());
        self.ensure_animation(cx);
    }

    /// 是否在动画中。
    pub fn is_value_animating(&self) -> bool {
        self.running
    }

    /// 刻度环模式。
    pub fn set_scale_mode(&mut self, mode: RadialScaleMode, cx: &mut Context<Self>) {
        if self.scale_mode == mode {
            return;
        }
        self.scale_mode = mode;
        cx.notify();
    }

    /// 起止角（major/minor 无法为负时由绘制侧兜底）。
    pub fn set_angles(&mut self, minimum_angle: f64, maximum_angle: f64, cx: &mut Context<Self>) {
        if !minimum_angle.is_finite() || !maximum_angle.is_finite() {
            return;
        }
        self.minimum_angle = minimum_angle;
        self.maximum_angle = maximum_angle;
        cx.notify();
    }

    /// 指针样式。
    pub fn set_needle_style(&mut self, style: RadialNeedleStyle, cx: &mut Context<Self>) {
        if self.needle_style == style {
            return;
        }
        self.needle_style = style;
        cx.notify();
    }

    /// 值位置。
    pub fn set_value_position(&mut self, position: RadialValuePosition, cx: &mut Context<Self>) {
        if self.value_position == position {
            return;
        }
        self.value_position = position;
        cx.notify();
    }

    /// 标题。
    pub fn set_title(&mut self, title: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.title = title.into();
        cx.notify();
    }

    /// 单位。
    pub fn set_unit(&mut self, unit: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.unit = unit.into();
        cx.notify();
    }

    /// 追加彩色区间。
    pub fn add_range(
        &mut self,
        from_value: i32,
        to_value: i32,
        color: Option<Hsla>,
        cx: &mut Context<Self>,
    ) {
        self.ranges.push(RadialGaugeRange::new(from_value, to_value, color));
        cx.notify();
    }

    /// 清空区间。
    pub fn clear_ranges(&mut self, cx: &mut Context<Self>) {
        self.ranges.clear();
        cx.notify();
    }

    /// 数值动画一帧。
    fn animation_tick(&mut self, cx: &mut Context<Self>) {
        let Some(started) = self.animation_started else {
            self.running = false;
            return;
        };
        let duration = self.value_animation_duration as f64 / 1000.0;
        let t = if duration <= 0.0 {
            1.0
        } else {
            (started.elapsed().as_secs_f64() / duration).clamp(0.0, 1.0)
        };
        self.displayed_value =
            self.animation_from + (self.value as f64 - self.animation_from) * t;
        if t >= 1.0 {
            self.displayed_value = self.value as f64;
            self.animation_started = None;
            self.running = false;
        }
        cx.notify();
    }

    /// 按需启动动画循环。
    fn ensure_animation(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        self.running = true;
        self.epoch = self.epoch.wrapping_add(1);
        let epoch = self.epoch;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(RADIAL_GAUGE_TICK_MS))
                    .await;
                let keep = this.update(cx, |s, cx| {
                    if s.epoch != epoch || !s.running {
                        return false;
                    }
                    s.animation_tick(cx);
                    s.running && s.epoch == epoch
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }
}

impl Default for RadialGaugeState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// 弧段绘制辅助
// ---------------------------------------------------------------------------

/// 把一段圆弧追加到路径（≤180° 分段；屏幕角 0° = +x 轴，顺时针正）。
fn push_arc(
    b: &mut PathBuilder,
    cx: f64,
    cy: f64,
    r: f64,
    start_deg: f64,
    sweep_deg: f64,
    move_first: bool,
) {
    if r <= 0.0 || sweep_deg.abs() < 1e-6 {
        return;
    }
    let a0 = start_deg.to_radians();
    if move_first {
        b.move_to(point(
            px((cx + r * a0.cos()) as f32),
            px((cy + r * a0.sin()) as f32),
        ));
    }
    let mut remaining = sweep_deg;
    let mut a = a0;
    while remaining.abs() > 1e-9 {
        let step = remaining.signum() * remaining.abs().min(180.0);
        let next = a + step.to_radians();
        b.arc_to(
            point(px(r as f32), px(r as f32)),
            px(0.),
            false,
            step > 0.0,
            point(
                px((cx + r * next.cos()) as f32),
                px((cy + r * next.sin()) as f32),
            ),
        );
        a = next;
        remaining -= step;
    }
}

/// 端点圆（圆头 cap 的补画）。
fn paint_cap_circle(window: &mut Window, x: f64, y: f64, radius: f64, color: Hsla) {
    if radius <= 0.0 {
        return;
    }
    let mut b = PathBuilder::fill();
    let samples = 20;
    for i in 0..samples {
        let a = std::f64::consts::TAU * i as f64 / samples as f64;
        let p = point(
            px((x + radius * a.cos()) as f32),
            px((y + radius * a.sin()) as f32),
        );
        if i == 0 {
            b.move_to(p);
        } else {
            b.line_to(p);
        }
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 画一段带线宽的弧（顶部角度制；圆头时补端点圆）。
#[allow(clippy::too_many_arguments)]
fn paint_arc_section(
    window: &mut Window,
    center: (f64, f64),
    radius: f64,
    width: f64,
    start_top: f64,
    span: f64,
    cap: RadialCap,
    color: Hsla,
) {
    if span.abs() < 1e-6 {
        return;
    }
    let mut b = PathBuilder::stroke(px(width as f32));
    push_arc(&mut b, center.0, center.1, radius, start_top - 90.0, span, true);
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
    if cap == RadialCap::Round {
        let half = width * 0.5;
        for (angle, _) in [(start_top, ()), (start_top + span, ())] {
            let p = radial_gauge_point_at(center.0, center.1, radius, angle);
            paint_cap_circle(window, p.0, p.1, half, color);
        }
    }
}

/// 填充极坐标多边形（扇形/三角等）。
fn paint_polygon(window: &mut Window, points: &[(f64, f64)], color: Hsla) {
    if points.len() < 3 {
        return;
    }
    let mut b = PathBuilder::fill();
    b.move_to(point(px(points[0].0 as f32), px(points[0].1 as f32)));
    for &(x, y) in &points[1..] {
        b.line_to(point(px(x as f32), px(y as f32)));
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 画圆（fill）。
fn paint_disc(window: &mut Window, x: f64, y: f64, radius: f64, color: Hsla) {
    paint_cap_circle(window, x, y, radius, color);
}

// ---------------------------------------------------------------------------
// 元素
// ---------------------------------------------------------------------------

/// 径向仪表盘（`ExRadialGauge` 语义直译）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct RadialGauge {
    id: ElementId,
    state: Entity<RadialGaugeState>,
    size: f64,
}

impl RadialGauge {
    /// 创建仪表盘（缺省 240×240）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<RadialGaugeState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            size: RADIAL_GAUGE_DEFAULT_SIZE,
        }
    }

    /// 显式边长（正方形）。
    pub fn size(mut self, size: f64) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for RadialGauge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let st = self.state.read(cx);

        let side = self.size;
        let center = (side * 0.5, side * 0.5);
        let inverted = st.inverted;
        let radius = radial_gauge_scale_radius(side, st.scale_padding, st.scale_width);
        let sweep = radial_gauge_sweep_angle(st.minimum_angle, st.maximum_angle);
        let extension = radial_gauge_endpoint_extension(sweep);
        let range = i64::from(st.maximum) - i64::from(st.minimum);
        let fraction = radial_gauge_value_fraction(
            st.displayed_value,
            st.minimum as f64,
            st.maximum as f64,
            inverted,
        );

        let accent = p.q(ColorGroup::Normal, Role::Highlight).to_hsla();
        let track = st
            .track_color
            .unwrap_or_else(|| p.q(ColorGroup::Normal, Role::Mid).to_hsla());
        let needle = st.needle_color.unwrap_or(accent);
        let tick_color = st.tick_color.unwrap_or_else(|| {
            let mut c = p.q(ColorGroup::Normal, Role::Text).to_hsla();
            c.a = 150.0 / 255.0;
            c
        });
        let label_color = st.label_color.unwrap_or_else(|| {
            let mut c = p.q(ColorGroup::Normal, Role::Text).to_hsla();
            c.a = 180.0 / 255.0;
            c
        });
        let value_color = st
            .value_color
            .unwrap_or_else(|| p.q(ColorGroup::Normal, Role::Text).to_hsla());
        let gradient_start = st
            .progress_gradient_start_color
            .unwrap_or_else(|| crate::spectrum::spectrum_lighter(accent, 135.0));
        let gradient_end = st.progress_gradient_end_color.unwrap_or(accent);
        let gradient_enabled = st.progress_gradient_enabled;
        let scale_mode = st.scale_mode;
        let ranges: Vec<RadialGaugeRange> = st.ranges.clone();
        let ring_cap = st.ring_cap;
        let track_cap = st.track_cap;
        let scale_width = st.scale_width;
        let track_visible = st.track_visible;
        let sweep_area_visible = st.sweep_area_visible;
        let sweep_area_opacity = st.sweep_area_opacity;
        let needle_style = st.needle_style;
        let needle_width = st.needle_width;
        let needle_length = st.needle_length;
        let hub_visible = st.hub_visible;
        let hub_radius = st.hub_radius;
        let minimum_angle = st.minimum_angle;
        let inverted = inverted;

        let major_count = radial_gauge_major_tick_count(range, st.major_tick_count);
        let minor_count = radial_gauge_minor_tick_count(st.minor_tick_count, major_count);
        let major_interval = (major_count.max(1) - 1).max(1);
        let tick_length = st.tick_length;
        let tick_width = st.tick_width;
        let major_tick_length = st.major_tick_length;
        let major_tick_width = st.major_tick_width;
        let tick_padding = st.tick_padding;
        let labels_visible = st.labels_visible;
        let label_padding = st.label_padding;
        let label_font = radial_gauge_label_font_size(st.label_font_pixel_size, side);
        let minimum = st.minimum;
        let maximum = st.maximum;

        let value_font = radial_gauge_value_font_size(side, st.value_font_pixel_size);
        let title_font = radial_gauge_title_font_size(value_font);
        let title = st.title.clone();
        let title_offset = radial_gauge_title_offset(&title, value_font);
        let value_y = radial_gauge_value_center_y(
            center.1,
            radius,
            st.value_position,
            title_offset,
        );
        let value_text = radial_gauge_value_text(st.displayed_value.round() as i32, &st.unit);
        let value_visible = st.value_visible;

        // 刻度标签文本/位置（主刻度逐个）。
        let label_radius = (radius - scale_width * 0.5 - label_padding).max(0.0);
        let labels: Vec<(f64, f64, String)> = if labels_visible && major_count >= 2 {
            (0..major_count)
                .map(|index| {
                    let logical = index as f64 / major_interval as f64;
                    let visual = if inverted { 1.0 - logical } else { logical };
                    let label_value = radial_gauge_label_value(
                        i64::from(minimum),
                        i64::from(maximum),
                        logical,
                        index == major_count - 1,
                    );
                    let angle = radial_gauge_tick_angle(minimum_angle, sweep, visual);
                    let (x, y) = radial_gauge_point_at(center.0, center.1, label_radius, angle);
                    (x, y, label_value.to_string())
                })
                .collect()
        } else {
            Vec::new()
        };

        // 区间弧（排序分数对后绘制）。
        let range_sections: Vec<(f64, f64, Hsla)> = ranges
            .iter()
            .map(|r| {
                let a = radial_gauge_value_fraction(
                    r.from_value as f64,
                    minimum as f64,
                    maximum as f64,
                    inverted,
                );
                let b = radial_gauge_value_fraction(
                    r.to_value as f64,
                    minimum as f64,
                    maximum as f64,
                    inverted,
                );
                (a.min(b), a.max(b), r.color.unwrap_or(accent))
            })
            .collect();

        let paint_center = center;
        let paint_radius = radius;
        let paint_fraction = fraction;
        let paint_sweep = sweep;
        let paint_extension = extension;
        let paint_gradient_start = gradient_start;
        let paint_gradient_end = gradient_end;
        let paint_track = track;
        let paint_needle = needle;
        let paint_tick = tick_color;
        let base_color = p.q(ColorGroup::Normal, Role::Base).to_hsla();

        let canvas_layer = canvas(
            |_, _, _| (),
            move |bounds, _, window, _cx| {
                let ox = f32::from(bounds.origin.x) as f64;
                let oy = f32::from(bounds.origin.y) as f64;
                let center = (ox + paint_center.0, oy + paint_center.1);

                // 扫过扇形（16 段近似锥形渐变）。
                if scale_mode == RadialScaleMode::Progress
                    && sweep_area_visible
                    && paint_fraction > 0.0
                    && sweep_area_opacity > 0.0
                {
                    let area_start = minimum_angle;
                    let area_span = paint_sweep * paint_fraction;
                    let segments = 16;
                    for i in 0..segments {
                        let t0 = i as f64 / segments as f64;
                        let t1 = (i + 1) as f64 / segments as f64;
                        let c = radial_gauge_mix_color(
                            paint_gradient_start,
                            paint_gradient_end,
                            (t0 + t1) * 0.5,
                        );
                        let color = Hsla {
                            a: c.a * sweep_area_opacity as f32,
                            ..c
                        };
                        let mut poly = vec![center];
                        let steps = 3;
                        for k in 0..=steps {
                            let t = t0 + (t1 - t0) * k as f64 / steps as f64;
                            poly.push(radial_gauge_point_at(
                                center.0,
                                center.1,
                                paint_radius,
                                area_start + area_span * t,
                            ));
                        }
                        paint_polygon(window, &poly, color);
                    }
                }

                // Track。
                if track_visible {
                    paint_arc_section(
                        window,
                        center,
                        paint_radius,
                        scale_width,
                        minimum_angle - paint_extension,
                        paint_sweep + paint_extension * 2.0,
                        track_cap,
                        paint_track,
                    );
                }

                // 进度 / 区间弧。
                if scale_mode == RadialScaleMode::Progress && paint_fraction > 0.0 {
                    let (start, span) = radial_gauge_section_arc(
                        minimum_angle,
                        paint_sweep,
                        0.0,
                        paint_fraction,
                        paint_extension,
                    );
                    if gradient_enabled {
                        let segments = 24;
                        for i in 0..segments {
                            let t0 = i as f64 / segments as f64;
                            let t1 = (i + 1) as f64 / segments as f64;
                            let color = radial_gauge_mix_color(
                                paint_gradient_start,
                                paint_gradient_end,
                                (t0 + t1) * 0.5,
                            );
                            paint_arc_section(
                                window,
                                center,
                                paint_radius,
                                scale_width,
                                start + span * t0,
                                span * (t1 - t0),
                                RadialCap::Flat,
                                color,
                            );
                        }
                        if ring_cap == RadialCap::Round {
                            let half = scale_width * 0.5;
                            for angle in [start, start + span] {
                                let pt = radial_gauge_point_at(
                                    center.0,
                                    center.1,
                                    paint_radius,
                                    angle,
                                );
                                paint_cap_circle(window, pt.0, pt.1, half, paint_gradient_end);
                            }
                        }
                    } else {
                        paint_arc_section(
                            window,
                            center,
                            paint_radius,
                            scale_width,
                            start,
                            span,
                            ring_cap,
                            accent,
                        );
                    }
                } else if scale_mode == RadialScaleMode::Range {
                    for &(first, second, color) in &range_sections {
                        let (start, span) = radial_gauge_section_arc(
                            minimum_angle,
                            paint_sweep,
                            first,
                            second,
                            paint_extension,
                        );
                        paint_arc_section(
                            window,
                            center,
                            paint_radius,
                            scale_width,
                            start,
                            span,
                            ring_cap,
                            color,
                        );
                    }
                }

                // 刻度线：次刻度一批、主刻度一批。
                if major_count >= 2 && (tick_length > 0.0 || major_tick_length > 0.0) {
                    let outer = (paint_radius - tick_padding).max(0.0);
                    if tick_length > 0.0 && minor_count > 0 {
                        let mut b = PathBuilder::stroke(px(tick_width as f32));
                        for interval in 0..major_interval {
                            for minor in 1..=minor_count {
                                let position = minor as f64 / (minor_count + 1) as f64;
                                let logical =
                                    (interval as f64 + position) / major_interval as f64;
                                let visual = if inverted { 1.0 - logical } else { logical };
                                let angle =
                                    radial_gauge_tick_angle(minimum_angle, paint_sweep, visual);
                                let inner = (outer - tick_length).max(0.0);
                                let a = radial_gauge_point_at(center.0, center.1, inner, angle);
                                let bpt = radial_gauge_point_at(center.0, center.1, outer, angle);
                                b.move_to(point(px(a.0 as f32), px(a.1 as f32)));
                                b.line_to(point(px(bpt.0 as f32), px(bpt.1 as f32)));
                            }
                        }
                        if let Ok(path) = b.build() {
                            window.paint_path(path, paint_tick);
                        }
                    }
                    if major_tick_length > 0.0 {
                        let mut b = PathBuilder::stroke(px(major_tick_width as f32));
                        for index in 0..major_count {
                            let logical = index as f64 / major_interval as f64;
                            let visual = if inverted { 1.0 - logical } else { logical };
                            let angle =
                                radial_gauge_tick_angle(minimum_angle, paint_sweep, visual);
                            let inner = (outer - major_tick_length).max(0.0);
                            let a = radial_gauge_point_at(center.0, center.1, inner, angle);
                            let bpt = radial_gauge_point_at(center.0, center.1, outer, angle);
                            b.move_to(point(px(a.0 as f32), px(a.1 as f32)));
                            b.line_to(point(px(bpt.0 as f32), px(bpt.1 as f32)));
                        }
                        if let Ok(path) = b.build() {
                            window.paint_path(path, paint_tick);
                        }
                    }
                }

                // 指针。
                let needle_angle = minimum_angle + paint_sweep * paint_fraction;
                let radians = needle_angle.to_radians();
                let direction = (radians.sin(), -radians.cos());
                let normal = (-direction.1, direction.0);
                match needle_style {
                    RadialNeedleStyle::Line => {
                        let tip =
                            radial_gauge_point_at(center.0, center.1, paint_radius * needle_length, needle_angle);
                        let mut b = PathBuilder::stroke(px(needle_width as f32));
                        b.move_to(point(px(center.0 as f32), px(center.1 as f32)));
                        b.line_to(point(px(tip.0 as f32), px(tip.1 as f32)));
                        if let Ok(path) = b.build() {
                            window.paint_path(path, paint_needle);
                        }
                        let half = needle_width * 0.5;
                        paint_cap_circle(window, center.0, center.1, half, paint_needle);
                        paint_cap_circle(window, tip.0, tip.1, half, paint_needle);
                    }
                    RadialNeedleStyle::Triangle => {
                        let tip =
                            radial_gauge_point_at(center.0, center.1, paint_radius * needle_length, needle_angle);
                        let tail_dist = needle_width.max(2.0);
                        let tail = (
                            center.0 - direction.0 * tail_dist,
                            center.1 - direction.1 * tail_dist,
                        );
                        let half = needle_width * 0.5;
                        let poly = vec![
                            tip,
                            (center.0 + normal.0 * half, center.1 + normal.1 * half),
                            tail,
                            (center.0 - normal.0 * half, center.1 - normal.1 * half),
                        ];
                        paint_polygon(window, &poly, paint_needle);
                    }
                    RadialNeedleStyle::None => {}
                }

                // 轴心。
                if needle_style != RadialNeedleStyle::None && hub_visible && hub_radius > 0.0 {
                    paint_disc(window, center.0, center.1, hub_radius, paint_needle);
                    paint_disc(window, center.0, center.1, hub_radius * 0.38, base_color);
                }
            },
        )
        .absolute()
        .inset_0();

        let label_layers = labels.iter().map(|(x, y, text)| {
            div()
                .absolute()
                .left(px((*x - 20.0) as f32))
                .top(px((*y - 8.0) as f32))
                .w(px(40.0))
                .h(px(16.0))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(label_font as f32))
                .text_color(label_color)
                .child(SharedString::from(text.clone()))
        });

        let value_layer = if value_visible || !title.is_empty() {
            let value_h = value_font * 1.2;
            let value_left = center.0 - radius * 0.62;
            let value_w = radius * 1.24;
            let title_h = title_font * 1.2;
            div()
                .absolute()
                .left(px(value_left as f32))
                .top(px((value_y - value_h * 0.5) as f32))
                .w(px(value_w as f32))
                .h(px(value_h as f32))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(value_font as f32))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(value_color)
                .when(value_visible, |el| el.child(SharedString::from(value_text.clone())))
                .when(!title.is_empty(), |el| {
                    el.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(-(title_h * 0.92) as f32))
                            .w(px(value_w as f32))
                            .h(px(title_h as f32))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(title_font as f32))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(value_color)
                            .child(title.clone()),
                    )
                })
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let id = self.id.clone();
        let a11y_id = a11y::id("radial_gauge", &id.to_string());
        div()
            .id(id)
            .a11y_role(a11y::Role::Slider)
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_RADIAL_GAUGE))
            .aria_numeric_value(st.displayed_value)
            .aria_min_numeric_value(st.minimum as f64)
            .aria_max_numeric_value(st.maximum as f64)
            .relative()
            .w(px(side as f32))
            .h(px(side as f32))
            .flex_shrink_0()
            .child(canvas_layer)
            .child(value_layer)
            .children(label_layers)
    }
}

// ---------------------------------------------------------------------------
// ExMultiRadialGauge（B17 多环径向仪表）
// ---------------------------------------------------------------------------

/// 多环仪表数据项（`ExMultiRadialGaugeItem`）。
#[derive(Clone, Debug, PartialEq)]
pub struct MultiRadialGaugeItem {
    /// 名称。
    pub label: SharedString,
    /// 数值。
    pub value: f64,
    /// 进度弧/指针/徽标颜色（None = 强调色）。
    pub color: Option<Hsla>,
    /// 是否绘制。
    pub visible: bool,
    /// 名称相对半径的中心偏移。
    pub title_offset: (f64, f64),
    /// 数值相对半径的中心偏移。
    pub detail_offset: (f64, f64),
}

impl MultiRadialGaugeItem {
    /// 新建数据项（偏移取真值缺省 (0,0.2)/(0,0.4)）。
    pub fn new(label: impl Into<SharedString>, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
            color: None,
            visible: true,
            title_offset: (0.0, 0.2),
            detail_offset: (0.0, 0.4),
        }
    }

    /// 带颜色。
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// 多环仪表状态（`ExMultiRadialGauge` 属性 + 数据项）。
pub struct MultiRadialGaugeState {
    /// 公共最小值。
    pub minimum: f64,
    /// 公共最大值。
    pub maximum: f64,
    /// 起始角。
    pub minimum_angle: f64,
    /// 结束角。
    pub maximum_angle: f64,
    /// 主刻度数。
    pub major_tick_count: usize,
    /// 次刻度数。
    pub minor_tick_count: usize,
    /// 是否画 Track。
    pub track_visible: bool,
    /// Track 宽。
    pub track_width: f64,
    /// Track 色（None = Mid）。
    pub track_color: Option<Hsla>,
    /// Track 端点样式。
    pub track_cap: RadialCap,
    /// 是否画进度弧。
    pub progress_visible: bool,
    /// 进度弧是否重叠（否则同心错开）。
    pub progress_overlap: bool,
    /// 进度弧宽。
    pub progress_width: f64,
    /// 同心时相邻弧间距。
    pub progress_spacing: f64,
    /// 进度弧端点样式。
    pub progress_cap: RadialCap,
    /// 刻度环与控件外缘间距。
    pub scale_padding: f64,
    /// 次刻度长。
    pub tick_length: f64,
    /// 次刻度宽。
    pub tick_width: f64,
    /// 主刻度长。
    pub major_tick_length: f64,
    /// 主刻度宽。
    pub major_tick_width: f64,
    /// 刻度与刻度环间距。
    pub tick_padding: f64,
    /// 刻线色（None = Text α150）。
    pub tick_color: Option<Hsla>,
    /// 是否显示标签。
    pub labels_visible: bool,
    /// 标签与刻线距离。
    pub label_padding: f64,
    /// 标签字号。
    pub label_font_pixel_size: f64,
    /// 标签色（None = Text α180）。
    pub label_color: Option<Hsla>,
    /// 指针样式。
    pub needle_style: RadialNeedleStyle,
    /// 指针宽。
    pub needle_width: f64,
    /// 指针长（占半径比例）。
    pub needle_length: f64,
    /// 指针/轴心相对半径偏移。
    pub needle_offset: (f64, f64),
    /// 是否画轴心。
    pub hub_visible: bool,
    /// 轴心半径。
    pub hub_radius: f64,
    /// 轴心色（None = 强调色）。
    pub hub_color: Option<Hsla>,
    /// 是否显示名称。
    pub title_visible: bool,
    /// 是否显示数值详情。
    pub detail_visible: bool,
    /// 数值是否用徽标底。
    pub detail_badge_visible: bool,
    /// 名称字号。
    pub title_font_pixel_size: f64,
    /// 数值字号。
    pub detail_font_pixel_size: f64,
    /// 名称色（None = Text）。
    pub title_color: Option<Hsla>,
    /// 徽标内文字色（None = 白）。
    pub detail_text_color: Option<Hsla>,
    /// 徽标水平内边距。
    pub detail_badge_padding: f64,
    /// 数值后缀。
    pub value_suffix: SharedString,
    /// 数值小数位。
    pub value_decimals: usize,
    /// 数值变化动画时长（ms；本仓直接显示目标值，见模块文档）。
    pub value_animation_duration: u64,
    /// 数据项。
    pub items: Vec<MultiRadialGaugeItem>,
}

impl MultiRadialGaugeState {
    /// 缺省构造（ExMultiRadialGauge 属性缺省）。
    pub fn new() -> Self {
        Self {
            minimum: 0.0,
            maximum: 100.0,
            minimum_angle: -135.0,
            maximum_angle: 135.0,
            major_tick_count: 11,
            minor_tick_count: 4,
            track_visible: true,
            track_width: 8.0,
            track_color: None,
            track_cap: RadialCap::Round,
            progress_visible: true,
            progress_overlap: true,
            progress_width: 8.0,
            progress_spacing: 2.0,
            progress_cap: RadialCap::Round,
            scale_padding: 12.0,
            tick_length: 4.0,
            tick_width: 1.0,
            major_tick_length: 8.0,
            major_tick_width: 1.8,
            tick_padding: 8.0,
            tick_color: None,
            labels_visible: true,
            label_padding: 13.0,
            label_font_pixel_size: 10.0,
            label_color: None,
            needle_style: RadialNeedleStyle::Line,
            needle_width: 5.0,
            needle_length: 0.72,
            needle_offset: (0.0, 0.08),
            hub_visible: true,
            hub_radius: 7.0,
            hub_color: None,
            title_visible: true,
            detail_visible: true,
            detail_badge_visible: true,
            title_font_pixel_size: 12.0,
            detail_font_pixel_size: 12.0,
            title_color: None,
            detail_text_color: None,
            detail_badge_padding: 8.0,
            value_suffix: "%".into(),
            value_decimals: 0,
            value_animation_duration: 500,
            items: Vec::new(),
        }
    }

    /// 设量程（min > max 时交换）。
    pub fn set_range(&mut self, minimum: f64, maximum: f64, cx: &mut Context<Self>) {
        if !minimum.is_finite() || !maximum.is_finite() || minimum >= maximum {
            return;
        }
        self.minimum = minimum;
        self.maximum = maximum;
        cx.notify();
    }

    /// 追加数据项。
    pub fn add_item(&mut self, item: MultiRadialGaugeItem, cx: &mut Context<Self>) {
        self.items.push(item);
        cx.notify();
    }

    /// 按名称/数值/颜色追加。
    pub fn add(&mut self, label: impl Into<SharedString>, value: f64, cx: &mut Context<Self>) {
        self.add_item(MultiRadialGaugeItem::new(label, value), cx);
    }

    /// 移除下标。
    pub fn remove_item(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.items.len() {
            self.items.remove(index);
            cx.notify();
        }
    }

    /// 清空。
    pub fn clear_items(&mut self, cx: &mut Context<Self>) {
        self.items.clear();
        cx.notify();
    }
}

impl Default for MultiRadialGaugeState {
    fn default() -> Self {
        Self::new()
    }
}

/// 多环仪表刻度环半径：`max(1, side/2 − padding − max(trackW, progressW)/2 − 1)`。
pub fn multi_radial_scale_radius(
    side: f64,
    scale_padding: f64,
    track_width: f64,
    progress_width: f64,
) -> f64 {
    (side * 0.5 - scale_padding - track_width.max(progress_width) * 0.5 - 1.0).max(1.0)
}

/// 不重叠时第 `index` 条进度弧半径（低于半宽即不再画）。
pub fn multi_radial_item_radius(
    index: usize,
    base_radius: f64,
    progress_width: f64,
    progress_spacing: f64,
) -> f64 {
    base_radius - index as f64 * (progress_width + progress_spacing)
}

/// 重叠模式的绘制顺序：按分数降序，稳定排序（同分保序）。
pub fn multi_radial_progress_order(fractions: &[f64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..fractions.len()).collect();
    order.sort_by(|&a, &b| fractions[b].partial_cmp(&fractions[a]).unwrap_or(std::cmp::Ordering::Equal));
    order
}

/// 刻度外半径：`max(0, radius − maxLineWidth/2 − tickPadding)`。
pub fn multi_radial_tick_outer_radius(
    radius: f64,
    max_line_width: f64,
    tick_padding: f64,
) -> f64 {
    (radius - max_line_width * 0.5 - tick_padding).max(0.0)
}

/// 标签字号：`min(配置, max(1, round(side×0.12)))`。
pub fn multi_radial_label_font_size(configured: f64, side: f64) -> f64 {
    configured.min((side * 0.12).round().max(1.0))
}

/// Qt `QString::number(value, 'g', 4)` 的近似（4 位有效数字，去尾零）。
pub fn multi_radial_short_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let exponent = value.abs().log10().floor() as i32;
    let decimals = (3 - exponent).max(0) as usize;
    let text = format!("{value:.decimals$}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

/// 数值文本：`{value:.decimals}{suffix}`。
pub fn multi_radial_value_text(value: f64, decimals: usize, suffix: &str) -> String {
    format!("{value:.decimals$}{suffix}")
}

/// 指针/轴心中心：`center + offset×radius`。
pub fn multi_radial_needle_center(
    center: (f64, f64),
    radius: f64,
    offset: (f64, f64),
) -> (f64, f64) {
    (
        center.0 + offset.0 * radius,
        center.1 + offset.1 * radius,
    )
}

/// 多环径向仪表（`ExMultiRadialGauge` 语义直译）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct MultiRadialGauge {
    id: ElementId,
    state: Entity<MultiRadialGaugeState>,
    size: f64,
}

impl MultiRadialGauge {
    /// 创建多环仪表（缺省 240×240）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<MultiRadialGaugeState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            size: RADIAL_GAUGE_DEFAULT_SIZE,
        }
    }

    /// 显式边长。
    pub fn size(mut self, size: f64) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for MultiRadialGauge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let st = self.state.read(cx);
        let side = self.size;
        let center = (side * 0.5, side * 0.5);
        let sweep = radial_gauge_sweep_angle(st.minimum_angle, st.maximum_angle);
        let radius = multi_radial_scale_radius(
            side,
            st.scale_padding,
            st.track_width,
            st.progress_width,
        );
        let accent = p.q(ColorGroup::Normal, Role::Highlight).to_hsla();
        let track = st
            .track_color
            .unwrap_or_else(|| p.q(ColorGroup::Normal, Role::Mid).to_hsla());
        let mut tick_color = st
            .tick_color
            .unwrap_or_else(|| p.q(ColorGroup::Normal, Role::Text).to_hsla());
        if st.tick_color.is_none() {
            tick_color.a = 150.0 / 255.0;
        }
        let mut label_color = st
            .label_color
            .unwrap_or_else(|| p.q(ColorGroup::Normal, Role::Text).to_hsla());
        if st.label_color.is_none() {
            label_color.a = 180.0 / 255.0;
        }
        let title_color = st
            .title_color
            .unwrap_or_else(|| p.q(ColorGroup::Normal, Role::Text).to_hsla());
        let hub_color = st.hub_color.unwrap_or(accent);

        let minimum = st.minimum;
        let maximum = st.maximum;
        let fractions: Vec<f64> = st
            .items
            .iter()
            .map(|item| radial_gauge_value_fraction(item.value, minimum, maximum, false))
            .collect();
        let item_colors: Vec<Hsla> = st.items.iter().map(|i| i.color.unwrap_or(accent)).collect();
        let visible: Vec<bool> = st.items.iter().map(|i| i.visible).collect();
        let order = multi_radial_progress_order(&fractions);
        let paint_item_colors = item_colors.clone();

        let major_count = st.major_tick_count.clamp(2, RADIAL_GAUGE_MAX_MAJOR_TICKS);
        let major_interval = major_count - 1;
        let minor_count = st
            .minor_tick_count
            .min((RADIAL_GAUGE_MAX_TICKS / major_interval).saturating_sub(1));
        let max_line_width = st.track_width.max(st.progress_width);
        let tick_outer = multi_radial_tick_outer_radius(radius, max_line_width, st.tick_padding);
        let label_radius = (tick_outer - st.major_tick_length - st.label_padding).max(0.0);
        let labels: Vec<(f64, f64, String)> = if st.labels_visible {
            (0..major_count)
                .map(|index| {
                    let fraction = index as f64 / major_interval as f64;
                    let value = minimum + (maximum - minimum) * fraction;
                    let angle = radial_gauge_tick_angle(st.minimum_angle, sweep, fraction);
                    let (x, y) = radial_gauge_point_at(center.0, center.1, label_radius, angle);
                    (x, y, multi_radial_short_number(value))
                })
                .collect()
        } else {
            Vec::new()
        };

        let track_visible = st.track_visible;
        let track_width = st.track_width;
        let track_cap = st.track_cap;
        let progress_visible = st.progress_visible;
        let progress_overlap = st.progress_overlap;
        let progress_width = st.progress_width;
        let progress_spacing = st.progress_spacing;
        let progress_cap = st.progress_cap;
        let minimum_angle = st.minimum_angle;
        let needle_style = st.needle_style;
        let needle_width = st.needle_width;
        let needle_length = st.needle_length;
        let needle_center = multi_radial_needle_center(center, radius, st.needle_offset);
        let hub_visible = st.hub_visible;
        let hub_radius = st.hub_radius;
        let tick_length = st.tick_length;
        let tick_width = st.tick_width;
        let major_tick_length = st.major_tick_length;
        let major_tick_width = st.major_tick_width;

        let canvas_layer = canvas(
            |_, _, _| (),
            move |bounds, _, window, _cx| {
                let ox = f32::from(bounds.origin.x) as f64;
                let oy = f32::from(bounds.origin.y) as f64;
                let center = (ox + center.0, oy + center.1);
                let needle_center = (ox + needle_center.0, oy + needle_center.1);

                if track_visible {
                    paint_arc_section(
                        window,
                        center,
                        radius,
                        track_width,
                        minimum_angle,
                        sweep,
                        track_cap,
                        track,
                    );
                }

                if progress_visible {
                    let draw = |window: &mut Window, index: usize, item_radius: f64| {
                        if !visible[index] || fractions[index] <= 0.0
                            || item_radius <= progress_width * 0.5
                        {
                            return;
                        }
                        paint_arc_section(
                            window,
                            center,
                            item_radius,
                            progress_width,
                            minimum_angle,
                            sweep * fractions[index],
                            progress_cap,
                            paint_item_colors[index],
                        );
                    };
                    if progress_overlap {
                        for &index in &order {
                            draw(window, index, radius);
                        }
                    } else {
                        for index in 0..fractions.len() {
                            draw(
                                window,
                                index,
                                multi_radial_item_radius(
                                    index,
                                    radius,
                                    progress_width,
                                    progress_spacing,
                                ),
                            );
                        }
                    }
                }

                // 刻度线。
                let mut minor_path = PathBuilder::stroke(px(tick_width as f32));
                if tick_length > 0.0 && minor_count > 0 {
                    for interval in 0..major_interval {
                        for minor in 1..=minor_count {
                            let position = minor as f64 / (minor_count + 1) as f64;
                            let fraction = (interval as f64 + position) / major_interval as f64;
                            let angle = minimum_angle + sweep * fraction;
                            let inner = (tick_outer - tick_length).max(0.0);
                            let a = radial_gauge_point_at(center.0, center.1, inner, angle);
                            let b = radial_gauge_point_at(center.0, center.1, tick_outer, angle);
                            minor_path.move_to(point(px(a.0 as f32), px(a.1 as f32)));
                            minor_path.line_to(point(px(b.0 as f32), px(b.1 as f32)));
                        }
                    }
                    if let Ok(path) = minor_path.build() {
                        window.paint_path(path, tick_color);
                    }
                }
                if major_tick_length > 0.0 {
                    let mut b = PathBuilder::stroke(px(major_tick_width as f32));
                    for index in 0..major_count {
                        let fraction = index as f64 / major_interval as f64;
                        let angle = minimum_angle + sweep * fraction;
                        let inner = (tick_outer - major_tick_length).max(0.0);
                        let a = radial_gauge_point_at(center.0, center.1, inner, angle);
                        let c = radial_gauge_point_at(center.0, center.1, tick_outer, angle);
                        b.move_to(point(px(a.0 as f32), px(a.1 as f32)));
                        b.line_to(point(px(c.0 as f32), px(c.1 as f32)));
                    }
                    if let Ok(path) = b.build() {
                        window.paint_path(path, tick_color);
                    }
                }

                // 指针（每项一条）。
                for index in 0..fractions.len() {
                    if !visible[index] {
                        continue;
                    }
                    let angle = minimum_angle + sweep * fractions[index];
                    let radians = angle.to_radians();
                    let direction = (radians.sin(), -radians.cos());
                    let normal = (-direction.1, direction.0);
                    let tip = (
                        needle_center.0 + direction.0 * radius * needle_length,
                        needle_center.1 + direction.1 * radius * needle_length,
                    );
                    let color = paint_item_colors[index];
                    match needle_style {
                        RadialNeedleStyle::Line => {
                            let tail_dist = (needle_width * 1.8).max(2.0);
                            let tail = (
                                needle_center.0 - direction.0 * tail_dist,
                                needle_center.1 - direction.1 * tail_dist,
                            );
                            let mut b = PathBuilder::stroke(px(needle_width as f32));
                            b.move_to(point(px(tail.0 as f32), px(tail.1 as f32)));
                            b.line_to(point(px(tip.0 as f32), px(tip.1 as f32)));
                            if let Ok(path) = b.build() {
                                window.paint_path(path, color);
                            }
                            let half = needle_width * 0.5;
                            paint_cap_circle(window, tip.0, tip.1, half, color);
                            paint_cap_circle(window, tail.0, tail.1, half, color);
                        }
                        RadialNeedleStyle::Triangle => {
                            let tail_dist = needle_width.max(2.0);
                            let tail = (
                                needle_center.0 - direction.0 * tail_dist,
                                needle_center.1 - direction.1 * tail_dist,
                            );
                            let half = needle_width * 0.5;
                            let poly = vec![
                                tip,
                                (needle_center.0 + normal.0 * half, needle_center.1 + normal.1 * half),
                                tail,
                                (needle_center.0 - normal.0 * half, needle_center.1 - normal.1 * half),
                            ];
                            paint_polygon(window, &poly, color);
                        }
                        RadialNeedleStyle::None => {}
                    }
                }

                if hub_visible && hub_radius > 0.0 {
                    paint_disc(window, needle_center.0, needle_center.1, hub_radius, hub_color);
                }
            },
        )
        .absolute()
        .inset_0();

        // 文本层：每项名称 + 数值徽标。
        let title_font = multi_radial_label_font_size(st.title_font_pixel_size, side);
        let detail_font = multi_radial_label_font_size(st.detail_font_pixel_size, side);
        let title_visible = st.title_visible;
        let detail_visible = st.detail_visible;
        let badge_visible = st.detail_badge_visible;
        let badge_padding = st.detail_badge_padding;
        let suffix = st.value_suffix.clone();
        let decimals = st.value_decimals;
        let detail_text_color = st.detail_text_color;
        let text_layers: Vec<AnyElement> = st
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.visible)
            .flat_map(|(index, item)| {
                let color = item_colors[index];
                let title_center = (
                    center.0 + item.title_offset.0 * radius,
                    center.1 + item.title_offset.1 * radius,
                );
                let detail_center = (
                    center.0 + item.detail_offset.0 * radius,
                    center.1 + item.detail_offset.1 * radius,
                );
                let value_text = multi_radial_value_text(item.value, decimals, &suffix);
                let badge_width =
                    value_text.chars().count() as f64 * detail_font * 0.62 + badge_padding * 2.0;
                let badge_height = detail_font * 1.2 + 2.0;
                let mut layers = Vec::new();
                if title_visible && !item.label.is_empty() {
                    layers.push(
                        div()
                            .absolute()
                            .left(px((title_center.0 - 40.0) as f32))
                            .top(px((title_center.1 - title_font * 0.6) as f32))
                            .w(px(80.0))
                            .h(px((title_font * 1.2) as f32))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(title_font as f32))
                            .text_color(title_color)
                            .child(item.label.clone())
                            .into_any_element(),
                    );
                }
                if detail_visible {
                    let detail_text = detail_text_color.unwrap_or_else(|| {
                        if badge_visible {
                            Hsla { h: 0.0, s: 0.0, l: 1.0, a: 1.0 }
                        } else {
                            color
                        }
                    });
                    layers.push(
                        div()
                            .absolute()
                            .left(px((detail_center.0 - badge_width * 0.5) as f32))
                            .top(px((detail_center.1 - badge_height * 0.5) as f32))
                            .w(px(badge_width as f32))
                            .h(px(badge_height as f32))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(3.0))
                            .when(badge_visible, |el| el.bg(color))
                            .text_size(px(detail_font as f32))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(detail_text)
                            .child(SharedString::from(value_text))
                            .into_any_element(),
                    );
                }
                layers
            })
            .collect();

        let id = self.id.clone();
        let a11y_id = a11y::id("multi_radial_gauge", &id.to_string());
        div()
            .id(id)
            .a11y_role(a11y::Role::Group)
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_MULTI_RADIAL_GAUGE))
            .relative()
            .w(px(side as f32))
            .h(px(side as f32))
            .flex_shrink_0()
            .child(canvas_layer)
            .children(labels.iter().map(|(x, y, text)| {
                div()
                    .absolute()
                    .left(px((*x - 20.0) as f32))
                    .top(px((*y - 8.0) as f32))
                    .w(px(40.0))
                    .h(px(16.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(
                        multi_radial_label_font_size(st.label_font_pixel_size, side) as f32
                    ))
                    .text_color(label_color)
                    .child(SharedString::from(text.clone()))
            }))
            .children(text_layers)
    }
}

// ---------------------------------------------------------------------------
// 单测
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, eps: f64) {
        assert!((a - b).abs() <= eps, "{a} ≈ {b} (±{eps})");
    }

    #[test]
    fn sweep_wraps() {
        assert_eq!(radial_gauge_sweep_angle(-135.0, 135.0), 270.0);
        assert_eq!(radial_gauge_sweep_angle(0.0, 360.0), 360.0);
        assert_eq!(radial_gauge_sweep_angle(0.0, 0.0), 360.0);
        assert_eq!(radial_gauge_sweep_angle(100.0, 40.0), 300.0);
    }

    #[test]
    fn fractions_clamp_and_invert() {
        assert_eq!(radial_gauge_value_fraction(-5.0, 0.0, 100.0, false), 0.0);
        assert_eq!(radial_gauge_value_fraction(50.0, 0.0, 100.0, false), 0.5);
        assert_eq!(radial_gauge_value_fraction(120.0, 0.0, 100.0, false), 1.0);
        assert_eq!(radial_gauge_value_fraction(25.0, 0.0, 100.0, true), 0.75);
        assert_eq!(radial_gauge_value_fraction(5.0, 10.0, 10.0, false), 0.0);
    }

    #[test]
    fn point_at_angle_qt_convention() {
        let (x, y) = radial_gauge_point_at(0.0, 0.0, 10.0, 0.0);
        approx(x, 0.0, 1e-12);
        approx(y, -10.0, 1e-12);
        let (x, y) = radial_gauge_point_at(0.0, 0.0, 10.0, 90.0);
        approx(x, 10.0, 1e-12);
        approx(y, 0.0, 1e-12);
        let (x, y) = radial_gauge_point_at(5.0, 5.0, 10.0, 180.0);
        approx(x, 5.0, 1e-12);
        approx(y, 15.0, 1e-12);
    }

    #[test]
    fn scale_radius_matches_qt() {
        approx(radial_gauge_scale_radius(240.0, 12.0, 8.0), 103.0, 1e-12);
        assert_eq!(radial_gauge_scale_radius(10.0, 100.0, 100.0), 1.0);
    }

    #[test]
    fn endpoint_extension_only_for_partial_circle() {
        assert_eq!(radial_gauge_endpoint_extension(270.0), 1.0);
        assert_eq!(radial_gauge_endpoint_extension(360.0), 0.0);
        assert_eq!(radial_gauge_endpoint_extension(359.9999), 0.0);
    }

    #[test]
    fn major_and_minor_tick_counts() {
        assert_eq!(radial_gauge_major_tick_count(0, 11), 0);
        assert_eq!(radial_gauge_major_tick_count(100, 11), 11);
        assert_eq!(radial_gauge_major_tick_count(3, 11), 4);
        assert_eq!(radial_gauge_major_tick_count(1000, 250), 180);
        // 11 主刻度 → 间隔 10 → 最多 720/10−1 = 71 次刻度。
        assert_eq!(radial_gauge_minor_tick_count(4, 11), 4);
        assert_eq!(radial_gauge_minor_tick_count(100, 11), 71);
        assert_eq!(radial_gauge_minor_tick_count(4, 2), 4);
    }

    #[test]
    fn label_values_cover_endpoints() {
        assert_eq!(radial_gauge_label_value(0, 100, 0.0, false), 0);
        assert_eq!(radial_gauge_label_value(0, 100, 0.5, false), 50);
        assert_eq!(radial_gauge_label_value(0, 100, 1.0, true), 100);
        assert_eq!(radial_gauge_label_value(-20, 80, 0.25, false), 5);
    }

    #[test]
    fn section_arc_applies_endpoint_extension() {
        let (start, span) = radial_gauge_section_arc(-135.0, 270.0, 0.0, 0.5, 1.0);
        approx(start, -136.0, 1e-12);
        approx(span, 136.0, 1e-12);
        let (start, span) = radial_gauge_section_arc(-135.0, 270.0, 0.5, 1.0, 1.0);
        approx(start, 0.0, 1e-12);
        approx(span, 136.0, 1e-12);
        let (start, span) = radial_gauge_section_arc(0.0, 360.0, 0.0, 1.0, 0.0);
        approx(start, 0.0, 1e-12);
        approx(span, 360.0, 1e-12);
        // 逆序自动交换。
        let (start, span) = radial_gauge_section_arc(-135.0, 270.0, 0.8, 0.2, 0.0);
        approx(start, -135.0 + 270.0 * 0.2, 1e-12);
        approx(span, 270.0 * 0.6, 1e-12);
    }

    #[test]
    fn font_sizes_match_formulas() {
        assert_eq!(radial_gauge_value_font_size(240.0, 0.0), 29.0); // 28.8 → 29
        assert_eq!(radial_gauge_value_font_size(100.0, 0.0), 14.0); // 12 → 下限
        assert_eq!(radial_gauge_value_font_size(400.0, 0.0), 38.0); // 48 → 上限
        assert_eq!(radial_gauge_value_font_size(240.0, 20.0), 20.0);
        assert_eq!(radial_gauge_title_font_size(29.0), 14.0); // 13.92 → 14
        assert_eq!(radial_gauge_title_font_size(10.0), 8.0); // 4.8 → 下限
        assert_eq!(radial_gauge_label_font_size(11.0, 240.0), 11.0);
        assert_eq!(radial_gauge_label_font_size(40.0, 240.0), 29.0);
    }

    #[test]
    fn value_text_and_position() {
        assert_eq!(radial_gauge_value_text(42, ""), "42");
        assert_eq!(radial_gauge_value_text(42, "dB"), "42 dB");
        approx(
            radial_gauge_value_center_y(100.0, 50.0, RadialValuePosition::Bottom, 3.0),
            139.0,
            1e-12,
        );
        approx(
            radial_gauge_value_center_y(100.0, 50.0, RadialValuePosition::Center, 0.0),
            119.0,
            1e-12,
        );
        approx(radial_gauge_title_offset("", 29.0), 0.0, 1e-12);
        approx(radial_gauge_title_offset("t", 29.0), 3.48, 1e-12);
    }

    #[test]
    fn position_from_point_maps_angles() {
        // 正上方 = 0°：min −135..max 135 → fraction 0.5 → 50。
        assert_eq!(
            radial_gauge_position_from_point(0.0, -10.0, 0.0, 0.0, -135.0, 135.0, false, 0, 100, 0.5),
            50
        );
        // 正右方 = 90° → fraction (90+135)/270 → 83。
        assert_eq!(
            radial_gauge_position_from_point(10.0, 0.0, 0.0, 0.0, -135.0, 135.0, false, 0, 100, 0.5),
            83
        );
        // 左下方向 atan2(−10, −10) = −135° → 正好在起点 → 0。
        assert_eq!(
            radial_gauge_position_from_point(-10.0, 10.0, 0.0, 0.0, -135.0, 135.0, false, 0, 100, 0.5),
            0
        );
        // 中心点：保持当前分数。
        assert_eq!(
            radial_gauge_position_from_point(0.0, 0.0, 0.0, 0.0, -135.0, 135.0, false, 0, 100, 0.25),
            25
        );
    }

    #[test]
    fn state_values_and_ranges() {
        let mut s = RadialGaugeState::new();
        assert_eq!(s.minimum, 0);
        assert_eq!(s.maximum, 100);
        assert_eq!(s.displayed_value, 0.0);
        assert!(!s.is_value_animating());
        s.ranges.push(RadialGaugeRange::new(10, 40, None));
        assert_eq!(s.ranges.len(), 1);
    }

    #[test]
    fn multi_item_radius_steps_inward() {
        assert_eq!(multi_radial_item_radius(0, 100.0, 8.0, 2.0), 100.0);
        assert_eq!(multi_radial_item_radius(3, 100.0, 8.0, 2.0), 70.0);
    }

    #[test]
    fn multi_progress_order_is_stable_desc() {
        assert_eq!(
            multi_radial_progress_order(&[0.2, 0.9, 0.2, 0.5]),
            vec![1, 3, 0, 2]
        );
    }

    #[test]
    fn multi_scale_and_tick_radii() {
        assert_eq!(multi_radial_scale_radius(240.0, 12.0, 8.0, 8.0), 103.0);
        assert_eq!(multi_radial_scale_radius(240.0, 12.0, 4.0, 10.0), 102.0);
        assert_eq!(multi_radial_tick_outer_radius(100.0, 8.0, 8.0), 88.0);
        assert_eq!(multi_radial_tick_outer_radius(1.0, 8.0, 8.0), 0.0);
    }

    #[test]
    fn multi_short_number_four_significant_digits() {
        assert_eq!(multi_radial_short_number(0.0), "0");
        assert_eq!(multi_radial_short_number(12.3456), "12.35");
        assert_eq!(multi_radial_short_number(1234.0), "1234");
        assert_eq!(multi_radial_short_number(0.00123), "0.00123");
        assert_eq!(multi_radial_short_number(100.0), "100");
    }

    #[test]
    fn multi_value_text_and_needle_center() {
        assert_eq!(multi_radial_value_text(42.5, 1, "%"), "42.5%");
        assert_eq!(multi_radial_value_text(42.0, 0, ""), "42");
        let c = multi_radial_needle_center((100.0, 100.0), 50.0, (0.0, 0.08));
        approx(c.0, 100.0, 1e-12);
        approx(c.1, 104.0, 1e-12);
    }

    #[test]
    fn multi_label_font_clamps() {
        assert_eq!(multi_radial_label_font_size(12.0, 240.0), 12.0);
        assert_eq!(multi_radial_label_font_size(99.0, 240.0), 29.0);
        assert_eq!(multi_radial_label_font_size(12.0, 10.0), 1.0);
    }

    #[test]
    fn multi_state_items() {
        let mut s = MultiRadialGaugeState::new();
        assert!(s.items.is_empty());
        s.items.push(MultiRadialGaugeItem::new("CPU", 42.0));
        assert_eq!(s.items[0].label, "CPU");
        assert_eq!(s.items[0].title_offset, (0.0, 0.2));
        assert_eq!(s.items[0].detail_offset, (0.0, 0.4));
    }

    #[test]
    fn mix_color_interpolates() {
        let a = Hsla { h: 0.0, s: 0.2, l: 0.2, a: 1.0 };
        let b = Hsla { h: 0.5, s: 0.4, l: 0.6, a: 0.5 };
        let m = radial_gauge_mix_color(a, b, 0.5);
        approx(m.h as f64, 0.25, 1e-6);
        approx(m.s as f64, 0.3, 1e-6);
        approx(m.l as f64, 0.4, 1e-6);
        approx(m.a as f64, 0.75, 1e-6);
    }
}
