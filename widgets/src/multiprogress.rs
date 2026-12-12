//! 多环进度（B16 `ExMultiProgressRing` 语义直译）。
//!
//! 真值来源：`ExWidgets/gauges/exmultiprogressring.{h,cpp}`（803 行）。
//!
//! - **环几何**：中心 = 控件矩形中心；`outerRadius = min(w,h)/2 − ringPadding
//!   − ringWidth/2 − 1`；第 i 环 `radius = outerRadius − i×(ringWidth+ringSpacing)`；
//!   `radius <= ringWidth/2` 即停止绘制（内环放不下时不再画）。
//! - **角度**：Qt `drawArc` 的 `painterStartAngle = 90 − startAngle`、span 取负
//!   （顺时针）。本仓屏幕系（y 向下、角度顺时针为正）等价于
//!   `start = startAngle − 90`、`sweep = +sweepAngle×fraction`。
//! - **比例**：`fraction = clamp((value − minimum) / (maximum − minimum), 0, 1)`；
//!   `range <= 0` 时为 0。
//! - **中央详情**：字号自动 `clamp(round(side×0.045), 9, 13)`（标签/数值同），
//!   数值 DemiBold；行高 = 标签���高 + 2 + 徽标高（数值行高 + 2）；行距
//!   `max(3, side×0.012)`；内容半宽 `max(16, innermostRadius − ringWidth/2 − 8)`；
//!   徽标宽 `min(2×半宽, 文本宽 + 16)`、1.5px 描边、全圆角。
//! - **颜色**：环色 = 条目色，无效时回退强调色（Highlight）；Track = Mid；
//!   标签 = Text。
//! - **动效**：Qt 为 500ms `QVariantAnimation` 驱动 displayedValue。本仓按
//!   `docs/motion.md` 契约改用每个条目一条 spring（可中断、reduce_motion 落终态、
//!   静止不耗帧）；时长语义为观感近似，非逐像素 oracle。
//!
//! 文本行高在 Qt 侧是 `QFontMetricsF::height()`；本实现用显式
//! `line_height = 1.2×字号` 并在布局与绘制两处共用同一公式（观感近似，记录为
//! 已知差异）。

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, point, px, AnimationExt as _, App, ElementId, FontWeight, Hsla, IntoElement,
    PathBuilder, RenderOnce, SharedString, SpringAnimation, SpringConfig, Window,
};

use theme::ActiveDtkTheme;
use theme::font::DtkThemeFontExt as _;
use theme::palette::{ColorGroup, Role};

use crate::a11y::{self, A11yExt as _};
use crate::motion::spring_standard;
use crate::tabbar::measure_text_width;

// ---------------------------------------------------------------------------
// 规格常量（ExMultiProgressRing 头文件默认值）
// ---------------------------------------------------------------------------

/// `sizeHint()`：220×220。
pub const MULTI_RING_DEFAULT_SIZE: f64 = 220.0;
/// `minimumSizeHint()`：80×80。
pub const MULTI_RING_MIN_SIZE: f64 = 80.0;
/// `maximum` 默认值。
pub const MULTI_RING_DEFAULT_MAXIMUM: f64 = 100.0;
/// `ringWidth` 默认值。
pub const MULTI_RING_DEFAULT_WIDTH: f64 = 8.0;
/// `ringSpacing` 默认值。
pub const MULTI_RING_DEFAULT_SPACING: f64 = 4.0;
/// `ringPadding` 默认值。
pub const MULTI_RING_DEFAULT_PADDING: f64 = 12.0;
/// `valueAnimationDuration` 默认值（ms）。
pub const MULTI_RING_DEFAULT_ANIMATION_MS: u64 = 500;
/// 文本行高系数（见模块文档「已知差异」）。
pub const MULTI_RING_LINE_HEIGHT: f64 = 1.2;

// ---------------------------------------------------------------------------
// 纯几何/文本真值（单测锚点）
// ---------------------------------------------------------------------------

/// 端点样式（Qt `Qt::PenCapStyle` 的可移植子集）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RingCap {
    /// `Qt::RoundCap`（默认）。
    #[default]
    Round,
    /// `Qt::FlatCap`：端点平齐。
    Flat,
    /// `Qt::SquareCap`：端点外延半个笔宽。
    Square,
}

/// 最外环半径：`min(w,h)/2 − padding − width/2 − 1`。
pub fn ring_outer_radius(side: f64, padding: f64, ring_width: f64) -> f64 {
    side * 0.5 - padding - ring_width * 0.5 - 1.0
}

/// 第 `index` 环半径：`outer − index×(width+spacing)`。
pub fn ring_radius(index: usize, outer: f64, ring_width: f64, spacing: f64) -> f64 {
    outer - index as f64 * (ring_width + spacing)
}

/// 该半径是否仍可绘制（`radius > width/2`）。
pub fn ring_is_visible(radius: f64, ring_width: f64) -> bool {
    radius > ring_width * 0.5
}

/// 条目比例：`clamp((value−min)/(max−min), 0, 1)`；range ≤ 0 → 0。
pub fn ring_fraction(value: f64, minimum: f64, maximum: f64) -> f64 {
    let range = maximum - minimum;
    if range <= 0.0 {
        return 0.0;
    }
    ((value - minimum) / range).clamp(0.0, 1.0)
}

/// 进度弧扫掠角：`sweepAngle × fraction`。
pub fn ring_sweep_deg(sweep_angle: f64, fraction: f64) -> f64 {
    sweep_angle * fraction.clamp(0.0, 1.0)
}

/// 屏幕系起始角（Qt `painterStartAngle = 90 − startAngle` 的 y 向下等价）。
pub fn ring_arc_start_deg(start_angle: f64) -> f64 {
    start_angle - 90.0
}

/// 中央详情的自动字号：`clamp(round(side×0.045), 9, 13)`。
pub fn ring_detail_font_size(side: f64) -> f64 {
    (side * 0.045).round().clamp(9.0, 13.0)
}

/// 行距：`max(3, side×0.012)`。
pub fn ring_row_spacing(side: f64) -> f64 {
    (side * 0.012).max(3.0)
}

/// 内容区半宽：`max(16, innermostRadius − ringWidth/2 − 8)`。
pub fn ring_content_half_width(innermost_radius: f64, ring_width: f64) -> f64 {
    (innermost_radius - ring_width * 0.5 - 8.0).max(16.0)
}

/// 数值文本：`QString::number(value, 'f', decimals) + suffix`。
pub fn ring_value_text(value: f64, decimals: usize, suffix: &str) -> String {
    format!("{:.*}{}", decimals.min(6), value, suffix)
}

/// 徽标宽度：`min(2×半宽, 文本宽 + 16)`。
pub fn ring_badge_width(text_width: f64, content_half_width: f64) -> f64 {
    (text_width + 16.0).min(content_half_width * 2.0)
}

/// 文本行高（显式 line-height 公式，布局/绘制共用）。
pub fn ring_text_height(font_size: f64) -> f64 {
    font_size * MULTI_RING_LINE_HEIGHT
}

/// 单行详情行高：标签行高 + 2 + 徽标高（数值行高 + 2）。
pub fn ring_row_height(label_height: f64, value_height: f64) -> f64 {
    label_height + 2.0 + (value_height + 2.0)
}

/// 详情总高：`n×行高 + (n−1)×行距`（n=0 → 0）。
pub fn ring_details_height(count: usize, row_height: f64, row_spacing: f64) -> f64 {
    if count == 0 {
        return 0.0;
    }
    count as f64 * row_height + (count.saturating_sub(1)) as f64 * row_spacing
}

/// 第 `index` 行的顶部（相对控件）：总高居中后逐行下移。
pub fn ring_row_top(index: usize, count: usize, row_height: f64, row_spacing: f64, side: f64) -> f64 {
    let total = ring_details_height(count, row_height, row_spacing);
    side * 0.5 - total * 0.5 + index as f64 * (row_height + row_spacing)
}

// ---------------------------------------------------------------------------
// 路径：带宽圆弧（Round/Flat/Square 端点）
// ---------------------------------------------------------------------------

/// 把一段圆弧追加到路径（≤180° 分段 `arc_to`；y 向下、角度顺时针）。
fn push_arc(b: &mut PathBuilder, cx: f64, cy: f64, r: f64, start_deg: f64, sweep_deg: f64, move_first: bool) {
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

/// 端点切向偏移（Square 用）：沿扫掠方向 `half`。
fn cap_tangent(deg: f64, dir: f64) -> (f64, f64) {
    let a = deg.to_radians();
    (-a.sin() * dir, a.cos() * dir)
}

/// 追加一条带宽圆弧：外弧 → 端点 → 内弧反向 → 起点端点 → 闭合。
#[allow(clippy::too_many_arguments)]
fn push_ring_band(
    b: &mut PathBuilder,
    cx: f64,
    cy: f64,
    radius: f64,
    width: f64,
    start_deg: f64,
    sweep_deg: f64,
    cap: RingCap,
) {
    let half = width * 0.5;
    let r_out = radius + half;
    let r_in = (radius - half).max(0.0);
    if r_out <= 0.0 || r_in <= 0.0 || sweep_deg.abs() < 1e-6 {
        return;
    }
    let sweep = sweep_deg.clamp(-360.0, 360.0);
    let end = start_deg + sweep;
    let dir = sweep.signum();

    push_arc(b, cx, cy, r_out, start_deg, sweep, true);

    // 终点端点。
    match cap {
        RingCap::Flat => {
            b.line_to(point(
                px((cx + r_in * end.to_radians().cos()) as f32),
                px((cy + r_in * end.to_radians().sin()) as f32),
            ));
        }
        RingCap::Square => {
            let a = end.to_radians();
            let (tx, ty) = cap_tangent(end, dir);
            b.line_to(point(
                px((cx + r_out * a.cos() + tx * half) as f32),
                px((cy + r_out * a.sin() + ty * half) as f32),
            ));
            b.line_to(point(
                px((cx + r_in * a.cos() + tx * half) as f32),
                px((cy + r_in * a.sin() + ty * half) as f32),
            ));
            b.line_to(point(px((cx + r_in * a.cos()) as f32), px((cy + r_in * a.sin()) as f32)));
        }
        RingCap::Round => {
            let ccx = cx + radius * end.to_radians().cos();
            let ccy = cy + radius * end.to_radians().sin();
            push_arc(b, ccx, ccy, half, end, 180.0 * dir, false);
        }
    }

    push_arc(b, cx, cy, r_in, end, -sweep, false);

    // 起点端点。
    match cap {
        RingCap::Flat => {
            b.line_to(point(
                px((cx + r_out * start_deg.to_radians().cos()) as f32),
                px((cy + r_out * start_deg.to_radians().sin()) as f32),
            ));
        }
        RingCap::Square => {
            let a = start_deg.to_radians();
            let (tx, ty) = cap_tangent(start_deg, -dir);
            b.line_to(point(
                px((cx + r_in * a.cos() + tx * half) as f32),
                px((cy + r_in * a.sin() + ty * half) as f32),
            ));
            b.line_to(point(
                px((cx + r_out * a.cos() + tx * half) as f32),
                px((cy + r_out * a.sin() + ty * half) as f32),
            ));
            b.line_to(point(px((cx + r_out * a.cos()) as f32), px((cy + r_out * a.sin()) as f32)));
        }
        RingCap::Round => {
            let ccx = cx + radius * start_deg.to_radians().cos();
            let ccy = cy + radius * start_deg.to_radians().sin();
            push_arc(b, ccx, ccy, half, start_deg + 180.0, 180.0 * dir, false);
        }
    }
    b.close();
}

// ---------------------------------------------------------------------------
// 数据项与控件
// ---------------------------------------------------------------------------

/// 一条环的数据：名称（中央详情）、数值、可选前景色。
#[derive(Clone, Debug, PartialEq)]
pub struct MultiProgressRingItem {
    pub label: SharedString,
    pub value: f64,
    pub color: Option<Hsla>,
}

impl MultiProgressRingItem {
    pub fn new(label: impl Into<SharedString>, value: f64) -> Self {
        Self { label: label.into(), value, color: None }
    }

    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

/// 多环嵌套进度 + 中央详情。
#[derive(gpui_kit::IntoElement)]
pub struct MultiProgressRing {
    id: ElementId,
    size: f64,
    minimum: f64,
    maximum: f64,
    start_angle: f64,
    sweep_angle: f64,
    ring_width: f64,
    ring_spacing: f64,
    ring_padding: f64,
    cap: RingCap,
    track_visible: bool,
    track_color: Option<Hsla>,
    details_visible: bool,
    value_badge_visible: bool,
    label_color: Option<Hsla>,
    value_suffix: SharedString,
    value_decimals: usize,
    label_font_size: Option<f64>,
    value_font_size: Option<f64>,
    animation_ms: u64,
    disabled: bool,
    items: Vec<MultiProgressRingItem>,
}

impl MultiProgressRing {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: MULTI_RING_DEFAULT_SIZE,
            minimum: 0.0,
            maximum: MULTI_RING_DEFAULT_MAXIMUM,
            start_angle: 0.0,
            sweep_angle: 360.0,
            ring_width: MULTI_RING_DEFAULT_WIDTH,
            ring_spacing: MULTI_RING_DEFAULT_SPACING,
            ring_padding: MULTI_RING_DEFAULT_PADDING,
            cap: RingCap::Round,
            track_visible: false,
            track_color: None,
            details_visible: true,
            value_badge_visible: true,
            label_color: None,
            value_suffix: "%".into(),
            value_decimals: 0,
            label_font_size: None,
            value_font_size: None,
            animation_ms: MULTI_RING_DEFAULT_ANIMATION_MS,
            disabled: false,
            items: Vec::new(),
        }
    }

    /// 控件边长（正方形；默认 220，最小 80）。
    pub fn size(mut self, size: f64) -> Self {
        self.size = size.max(MULTI_RING_MIN_SIZE);
        self
    }

    pub fn range(mut self, minimum: f64, maximum: f64) -> Self {
        self.minimum = minimum;
        self.maximum = maximum;
        self
    }

    /// 起始角（正上方 0°，顺时针为正；规范化到 0..360）。
    pub fn start_angle(mut self, angle: f64) -> Self {
        self.start_angle = if angle.is_finite() { angle.rem_euclid(360.0) } else { 0.0 };
        self
    }

    /// 扫掠角，钳 0..360。
    pub fn sweep_angle(mut self, angle: f64) -> Self {
        self.sweep_angle = if angle.is_finite() { angle.clamp(0.0, 360.0) } else { 360.0 };
        self
    }

    pub fn ring_width(mut self, width: f64) -> Self {
        self.ring_width = width.max(0.0);
        self
    }

    pub fn ring_spacing(mut self, spacing: f64) -> Self {
        self.ring_spacing = spacing.max(0.0);
        self
    }

    pub fn ring_padding(mut self, padding: f64) -> Self {
        self.ring_padding = padding.max(0.0);
        self
    }

    pub fn cap(mut self, cap: RingCap) -> Self {
        self.cap = cap;
        self
    }

    pub fn track_visible(mut self, visible: bool) -> Self {
        self.track_visible = visible;
        self
    }

    pub fn track_color(mut self, color: impl Into<Hsla>) -> Self {
        self.track_color = Some(color.into());
        self
    }

    pub fn details_visible(mut self, visible: bool) -> Self {
        self.details_visible = visible;
        self
    }

    pub fn value_badge_visible(mut self, visible: bool) -> Self {
        self.value_badge_visible = visible;
        self
    }

    pub fn label_color(mut self, color: impl Into<Hsla>) -> Self {
        self.label_color = Some(color.into());
        self
    }

    pub fn value_suffix(mut self, suffix: impl Into<SharedString>) -> Self {
        self.value_suffix = suffix.into();
        self
    }

    /// 小数位数，钳 0..6。
    pub fn value_decimals(mut self, decimals: usize) -> Self {
        self.value_decimals = decimals.min(6);
        self
    }

    pub fn label_font_size(mut self, size: f64) -> Self {
        self.label_font_size = Some(size.max(0.0));
        self
    }

    pub fn value_font_size(mut self, size: f64) -> Self {
        self.value_font_size = Some(size.max(0.0));
        self
    }

    /// 动效时长（ms，0 = 关闭；motion 契约下为观感近似参数）。
    pub fn animation_ms(mut self, ms: u64) -> Self {
        self.animation_ms = ms;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn item(mut self, item: MultiProgressRingItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = MultiProgressRingItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// 环数与当前可见内环半径（供调用方布局/测试）。
    pub fn ring_layout(&self) -> (usize, f64) {
        let outer = ring_outer_radius(self.size, self.ring_padding, self.ring_width);
        let mut innermost = outer;
        let mut count = 0;
        for i in 0..self.items.len() {
            let r = ring_radius(i, outer, self.ring_width, self.ring_spacing);
            if !ring_is_visible(r, self.ring_width) {
                break;
            }
            innermost = r;
            count += 1;
        }
        (count, innermost)
    }
}

impl RenderOnce for MultiProgressRing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.dtk_palette().clone();
        let group = if self.disabled { ColorGroup::Disabled } else { ColorGroup::Normal };
        let accent = palette.q(group, Role::Highlight).to_hsla();
        let track = self.track_color.unwrap_or_else(|| palette.q(group, Role::Mid).to_hsla());
        let label_color = self.label_color.unwrap_or_else(|| palette.q(group, Role::Text).to_hsla());
        let family = cx.dtk_font().effective_family();

        let side = self.size;
        let outer = ring_outer_radius(side, self.ring_padding, self.ring_width);
        let (_, innermost) = self.ring_layout();
        let content_half = ring_content_half_width(innermost, self.ring_width);

        let label_px = self.label_font_size.unwrap_or_else(|| ring_detail_font_size(side));
        let value_px = self.value_font_size.unwrap_or_else(|| ring_detail_font_size(side));
        let label_h = ring_text_height(label_px);
        let value_h = ring_text_height(value_px);
        let badge_h = value_h + 2.0;
        let row_h = ring_row_height(label_h, value_h);
        let row_spacing = ring_row_spacing(side);
        let count = self.items.len();

        let start = ring_arc_start_deg(self.start_angle);
        let sweep = self.sweep_angle;
        let width = self.ring_width;
        let cap = self.cap;
        let id = self.id.clone();
        let suffix = self.value_suffix.clone();
        let decimals = self.value_decimals;
        let minimum = self.minimum;
        let maximum = self.maximum;
        let track_visible = self.track_visible;
        let details_visible = self.details_visible;
        let badge_visible = self.value_badge_visible;
        let animation_ms = self.animation_ms;
        let items = self.items;

        let mut root = div()
            .id(id.clone())
            .a11y_role(a11y::Role::ProgressIndicator)
            .a11y_id(a11y::id("multi-progress-ring", &format!("{:?}", id)))
            .a11y_label(a11y::label(a11y::KEY_MULTI_PROGRESS_RING))
            .relative()
            .w(px(side as f32))
            .h(px(side as f32))
            .flex_shrink_0();

        for (index, item) in items.into_iter().enumerate() {
            let radius = ring_radius(index, outer, width, self.ring_spacing);
            let value_text = ring_value_text(item.value, decimals, &suffix);
            let text_w = measure_text_width(window, &value_text, &family, value_px);
            let badge_w = ring_badge_width(text_w, content_half);
            let ring_color = item.color.unwrap_or(accent);
            let label = item.label.clone();
            let target = px(item.value as f32);

            let spring_config = if animation_ms == 0 {
                // 0ms = 关闭动画：极硬弹簧，观感即时到位（motion 契约下仍可中断、
                // reduce_motion 落终态）。时长不是 oracle，见模块文档。
                SpringConfig::new(100_000.0, 632.45, 1.0)
            } else {
                spring_standard()
            };
            let spring = SpringAnimation::new(spring_config).to(target).from(target);
            let anim_id = ElementId::from((id.clone(), SharedString::from(format!("ring-{index}"))));
            let row_top = ring_row_top(index, count, row_h, row_spacing, side);

            root = root.child(
                div().absolute().inset_0().with_spring(anim_id, spring, move |el, animated| {
                    let value = f64::from(f32::from(animated));
                    let fraction = ring_fraction(value, minimum, maximum);
                    let mut el = el.child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let ox = f32::from(bounds.origin.x) as f64;
                                let oy = f32::from(bounds.origin.y) as f64;
                                let cx = ox + side * 0.5;
                                let cy = oy + side * 0.5;
                                if track_visible && sweep > 0.0 {
                                    let mut b = PathBuilder::fill();
                                    push_ring_band(&mut b, cx, cy, radius, width, start, sweep, cap);
                                    if let Ok(path) = b.build() {
                                        window.paint_path(path, track);
                                    }
                                }
                                let progress = ring_sweep_deg(sweep, fraction);
                                if progress > 0.0 {
                                    let mut b = PathBuilder::fill();
                                    push_ring_band(&mut b, cx, cy, radius, width, start, progress, cap);
                                    if let Ok(path) = b.build() {
                                        window.paint_path(path, ring_color);
                                    }
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    );
                    if !details_visible {
                        return el;
                    }
                    let label_el = div()
                        .absolute()
                        .left(px((side * 0.5 - content_half) as f32))
                        .top(px(row_top as f32))
                        .w(px((content_half * 2.0) as f32))
                        .h(px(label_h as f32))
                        .flex()
                        .justify_center()
                        .overflow_hidden()
                        .child(
                            div()
                                .max_w(px((content_half * 2.0) as f32))
                                .truncate()
                                .line_height(px(label_h as f32))
                                .text_size(px(label_px as f32))
                                .text_color(label_color)
                                .child(label),
                        );
                    el = el.child(label_el);
                    let value_top = row_top + label_h + 2.0;
                    let value_el = if badge_visible {
                        div()
                            .absolute()
                            .left(px((side * 0.5 - badge_w * 0.5) as f32))
                            .top(px(value_top as f32))
                            .w(px(badge_w as f32))
                            .h(px(badge_h as f32))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px((badge_h * 0.5) as f32))
                            .border_1()
                            .border_color(ring_color)
                            .text_size(px(value_px as f32))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(value_h as f32))
                            .text_color(ring_color)
                            .child(value_text)
                    } else {
                        div()
                            .absolute()
                            .left(px((side * 0.5 - content_half) as f32))
                            .top(px(value_top as f32))
                            .w(px((content_half * 2.0) as f32))
                            .h(px(badge_h as f32))
                            .flex()
                            .justify_center()
                            .overflow_hidden()
                            .text_size(px(value_px as f32))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(value_h as f32))
                            .text_color(ring_color)
                            .child(value_text)
                    };
                    el.child(value_el)
                }),
            );
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outer_radius_matches_fluent_default() {
        // 220/2 − 12 − 8/2 − 1 = 93
        assert_eq!(ring_outer_radius(220.0, 12.0, 8.0), 93.0);
        assert_eq!(ring_outer_radius(80.0, 12.0, 8.0), 23.0);
    }

    #[test]
    fn ring_radii_shrink_by_width_plus_spacing() {
        assert_eq!(ring_radius(0, 93.0, 8.0, 4.0), 93.0);
        assert_eq!(ring_radius(1, 93.0, 8.0, 4.0), 81.0);
        assert_eq!(ring_radius(7, 93.0, 8.0, 4.0), 9.0);
        assert!(ring_is_visible(9.0, 8.0));
        assert!(!ring_is_visible(4.0, 8.0));
        assert!(!ring_is_visible(3.9, 8.0));
    }

    #[test]
    fn fraction_clamps_and_handles_empty_range() {
        assert_eq!(ring_fraction(50.0, 0.0, 100.0), 0.5);
        assert_eq!(ring_fraction(-5.0, 0.0, 100.0), 0.0);
        assert_eq!(ring_fraction(150.0, 0.0, 100.0), 1.0);
        assert_eq!(ring_fraction(5.0, 10.0, 10.0), 0.0);
        assert_eq!(ring_fraction(5.0, 10.0, 0.0), 0.0);
    }

    #[test]
    fn sweep_and_start_angle_follow_screen_convention() {
        assert_eq!(ring_sweep_deg(360.0, 0.5), 180.0);
        assert_eq!(ring_sweep_deg(270.0, 1.5), 270.0);
        assert_eq!(ring_arc_start_deg(0.0), -90.0);
        assert_eq!(ring_arc_start_deg(90.0), 0.0);
        assert_eq!(ring_arc_start_deg(180.0), 90.0);
    }

    #[test]
    fn detail_font_size_and_spacing() {
        assert_eq!(ring_detail_font_size(80.0), 9.0);
        assert_eq!(ring_detail_font_size(220.0), 10.0);
        assert_eq!(ring_detail_font_size(400.0), 13.0);
        assert_eq!(ring_row_spacing(220.0), 3.0);
        assert_eq!(ring_row_spacing(400.0), 4.8);
    }

    #[test]
    fn content_half_width_has_16px_floor() {
        assert_eq!(ring_content_half_width(40.0, 8.0), 28.0);
        assert_eq!(ring_content_half_width(20.0, 8.0), 16.0);
        assert_eq!(ring_content_half_width(10.0, 8.0), 16.0);
    }

    #[test]
    fn value_text_and_badge_width() {
        assert_eq!(ring_value_text(68.0, 0, "%"), "68%");
        assert_eq!(ring_value_text(1.2345, 2, ""), "1.23");
        assert_eq!(ring_value_text(1.2345, 9, " s"), "1.234500 s");
        assert_eq!(ring_badge_width(30.0, 50.0), 46.0);
        assert_eq!(ring_badge_width(90.0, 50.0), 100.0);
    }

    #[test]
    fn text_and_row_metrics() {
        assert_eq!(ring_text_height(10.0), 12.0);
        assert_eq!(ring_row_height(12.0, 12.0), 28.0);
        assert_eq!(ring_details_height(0, 28.0, 3.0), 0.0);
        assert_eq!(ring_details_height(3, 28.0, 3.0), 90.0);
        // 3 行总高 90 → 首行顶 = 110 − 45 = 65
        assert_eq!(ring_row_top(0, 3, 28.0, 3.0, 220.0), 65.0);
        assert_eq!(ring_row_top(1, 3, 28.0, 3.0, 220.0), 96.0);
        assert_eq!(ring_row_top(2, 3, 28.0, 3.0, 220.0), 127.0);
    }
}
