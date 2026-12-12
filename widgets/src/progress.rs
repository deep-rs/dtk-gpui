//! DTK 进度与加载族（T13）——DProgressBar/DColoredProgressBar/DIndeterminateProgressBar/DSpinner。
//!
//! 真值来源：
//! - 进度条：`dtkdeclarative/src/qml/FlowStyle.qml` progressBar——宽 300×高 36、
//!   圆角 control.radius 8；底色 rgba(0,0,0,.1)（浅深同值，ProgressBarPanel.qml）；
//!   填充 = Highlight → handleGradientColor（Highlight hue(-10) sat(+40) light(+20)）
//!   水平渐变（ProgressBarImpl.qml BoxShadow rotation -90：填充尾段 1/pos 渐变，
//!   QML 三停靠点简化为两停靠点）；填充发光阴影 offset y+4 blur 6、色 Highlight
//!   alpha(-60)；格式文本填充外 ButtonText/填充内 HighlightedText，禁用文本 opacity .4。
//!   （C++ dstyle PE_ProgressBar 为 widgets 代差异，此处取 QML v23 真值。）
//! - 阈值变色（DColoredProgressBar）：dcoloredprogressbar.cpp——按值取不大于它的
//!   最大阈值笔刷替换 Highlight；语义上就是 QProgressBar，故以类型别名暴露。
//! - 不确定进度（DIndeterminateProgressbar）：dindeterminateprogressbar.cpp——
//!   底 rgba(0,0,0,.1)/dark rgba(255,255,255,.1) + 居中 1px 同色描边（T41 探针：
//!   外半被控件矩形裁掉 → 边缘只叠 50% 覆盖），圆角 min(h/2, 8)；
//!   滑块 150×h Highlight 填充，1px 描边 dark L+10 / light L-20 alpha-20
//!   （笔跨滑块边界，内外各 0.5px）；滑块往返 2px/10ms（=200px/s）。
//!   光斑 200 宽 Highlight→adjust(α+30,L+30)→Highlight 水平渐变（动画开启分支）：
//!   本机 DConfig `enableDtkAnimations=false` → ENABLE_ANIMATIONS=0，**光斑不绘制**
//!   （探针 s75 五个 spot 位置逐像素相同），[`IndeterminateProgressBar::spot`]
//!   默认关闭与桌面真值一致；光斑用逐列实色铺（绕开 gpui 渐变着色器 sRGB bug）。
//!   陈列基准 300×35（T41 账本；滑块 150）。
//! - 菊（DSpinner）：dspinner.cpp——3 组圆 × 各 9 档拖尾（alpha 100/30/15/10/5/4/3/2/1%），
//!   r = min(w,h)/2、indicatorRadius = r/4×1.1、轨道半径 r-indicatorRadius；
//!   角度 = rotation - 10°×j + (360/27)°×i；rotation 14°/30ms → 周期 771.43ms；
//!   色为 Highlight；三尺寸 16/32/48（dtkdeclarative exhibition Spinner.qml 16/32/48/64 取前三）。
//!   T41 探针：连续帧相位差恰 14°、圆心拟合残差 mean|Δα| 0.022（27 圆模型）；
//!   [`Spinner::rotation_deg`] 冻结相位供确定性截图/逐像素 diff。
//! - 圆环进度（DCircleProgress，T4 自 effects.rs 迁入增强）：dcircleprogress.cpp
//!   ——默认 value 40、lineWidth 3、chunk Qt::cyan、background Qt::darkCyan；
//!   弧从 90°（12 点）顺时针画 value%、背景弧补足其余；两端 SquareCap
//!   （T53 实测共享端点互相覆盖约一个笔宽）。
//!   文本/中心层借 ExProgressRing（Fluent B17 并入本任务，exprogressring.cpp）：
//!   title（次级文本 α×0.72，自动字号 clamp(round(side×0.09),9,14)）+ 数值
//!   （QProgressBar::text() 的 %p/%v/%m 格式，自动字号 clamp(round(side×0.18),12,32)
//!   + DemiBold，间距 4 钳 0..100）；中心控件占位后不画文本；内容区 =
//!   min 边方形内缩 min(side/2, lineWidth+6)。旧 `text`/`bottom_text` QLabel
//!   路径保持原观感（黄金回放不变）。


use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, hsla, point, quad, Animation, AnimationExt as _, AnyElement, App, BorderStyle,
    Bounds, ClickEvent, Corners, Edges, ElementId, FontWeight, Hsla, IntoElement, PathBuilder,
    Pixels, RenderOnce, SharedString, SpringAnimation, Window, px,
};

use theme::color::{adjust_color, DtkColor};
use theme::palette::{ColorGroup, DRole, Role};
use theme::{ActiveDtkTheme, SizeMode};

use crate::a11y::{self, A11yExt as _};
use crate::motion::spring_standard;

// ---------------------------------------------------------------------------
// 几何/颜色真值（纯函数，单测锚点）
// ---------------------------------------------------------------------------

/// 进度条默认宽度（调用方可覆盖；collections 示例固定 500）。
pub const PROGRESS_WIDTH: f64 = 300.0;
/// 文本态默认高度（DProgressBar::sizeHint = QProgressBar::sizeHint 99×40）。
pub const PROGRESS_HEIGHT: f64 = 40.0;
/// 无文本态默认高度（DProgressBar::sizeHint → sizeFromContents(CT_ProgressBar) 16×16）。
pub const PROGRESS_HEIGHT_NO_TEXT: f64 = 16.0;
/// 无文本态半高（圆角 = 高度/2 = 8，chameleon CE_ProgressBarGroove frameRadius）。
pub const PROGRESS_RADIUS: f64 = 8.0;

/// 默认高度（DProgressBar）：普通模式文本 40 / 无文本 16。
pub fn progress_height(text_visible: bool) -> f64 {
    if text_visible {
        PROGRESS_HEIGHT
    } else {
        PROGRESS_HEIGHT_NO_TEXT
    }
}

/// 尺寸模式版本的默认高度（T59 探针 200 宽：紧凑文本 **36** / 无文本 **12**）。
///
/// 高度整体跟随 `PM_SliderControlThickness`（24/20）减 4；普通模式与
/// [`progress_height`] 一致。
pub fn progress_height_for(mode: SizeMode, text_visible: bool) -> f64 {
    crate::sizemode::progress_bar_height(mode, text_visible)
}

/// 进度槽底色（chameleon CE_ProgressBarGroove：DPalette::ObviousBackground）。
///
/// 探针实测（T40）：light #19000000 → 合成 #E0E0E0；disabled 组按 blendColor 保留
/// substrate alpha（rgba(149,149,149,25) → 合成 #EFEFEF）；dark 白 10%。
pub fn progress_track_color(p: &theme::palette::Palette, disabled: bool) -> DtkColor {
    p.d(if disabled { ColorGroup::Disabled } else { ColorGroup::Normal }, DRole::ObviousBackground)
}

/// 值→填充比例（QProgressBar minimum/maximum 语义，[min,max] 截断）。
pub fn progress_fill_ratio(value: f64, min: f64, max: f64) -> f64 {
    if max <= min {
        return 0.0;
    }
    (value.clamp(min, max) - min) / (max - min)
}

/// 填充渐变尾色（chameleon CE_ProgressBarContents：adjustColor(Highlight, L+30)）。
pub fn progress_gradient_color(highlight: DtkColor) -> DtkColor {
    adjust_color(highlight, 0, 0, 30, 0, 0, 0, 0)
}

/// 填充发光阴影色（FlowStyle progressBar.shadowColor：Highlight opacity(-60)）。
pub fn progress_shadow_color(highlight: DtkColor) -> DtkColor {
    adjust_color(highlight, 0, 0, 0, 0, 0, 0, -60)
}

/// 阈值→当前色（dcoloredprogressbar.cpp：取 ≤value 的最大阈值；无命中返回 None）。
pub fn colored_progress_color(value: f64, thresholds: &[(f64, DtkColor)]) -> Option<DtkColor> {
    thresholds
        .iter()
        .filter(|(t, _)| *t <= value)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, c)| *c)
}

/// 不确定进度条底色（dindeterminateprogressbar.cpp：light 黑 10% / dark 白 10%）。
pub fn indeterminate_track_color(dark: bool) -> DtkColor {
    if dark {
        DtkColor::rgba(1.0, 1.0, 1.0, 0.1)
    } else {
        DtkColor::rgba(0.0, 0.0, 0.0, 0.1)
    }
}

/// 不确定进度条滑块描边色（dark：Highlight L+10；light：L-20 且 alpha-20）。
pub fn indeterminate_block_border_color(highlight: DtkColor, dark: bool) -> DtkColor {
    if dark {
        adjust_color(highlight, 0, 0, 10, 0, 0, 0, 0)
    } else {
        adjust_color(highlight, 0, 0, -20, 0, 0, 0, -20)
    }
}

/// 光斑渐变中点色（adjustColor(Highlight, 0, +30, +30)：alpha+30、L+30）。
pub fn indeterminate_spot_color(highlight: DtkColor) -> DtkColor {
    adjust_color(highlight, 0, 30, 30, 0, 0, 0, 0)
}

/// 不确定进度条圆角（h ≤ 2×PM_FrameRadius 8 → h/2，否则 8）。
pub fn indeterminate_radius(height: f64) -> f64 {
    if height <= 2.0 * PROGRESS_RADIUS {
        height / 2.0
    } else {
        PROGRESS_RADIUS
    }
}

/// 滑块宽度（SPOT 之外另一常量：dindeterminateprogressbar.cpp m_sliderWidget 150）。
pub const INDETERMINATE_BLOCK_WIDTH: f64 = 150.0;
/// 光斑宽度（SPOT_WIDGET_WIDTH 200）。
pub const INDETERMINATE_SPOT_WIDTH: f64 = 200.0;
/// 滑块往返速度（timer 2px/10ms = 200px/s）。
pub const INDETERMINATE_SPEED: f64 = 200.0;
/// 光斑单程时长（QPropertyAnimation duration 3000ms）。
pub const INDETERMINATE_SPOT_MS: f64 = 3000.0;

/// 滑块往返位置（三角波；t∈[0,1) 为一个完整往返周期；宽度不足 150 时停 0）。
pub fn indeterminate_block_x(t: f64, width: f64) -> f64 {
    let travel = (width - INDETERMINATE_BLOCK_WIDTH).max(0.0);
    if travel <= 0.0 {
        return 0.0;
    }
    let phase = (t * 2.0) % 2.0;
    let d = if phase <= 1.0 { phase } else { 2.0 - phase };
    travel * d
}

/// 滑块往返动画周期（一个完整往返的毫秒数）。
pub fn indeterminate_block_cycle_ms(width: f64) -> f64 {
    let travel = (width - INDETERMINATE_BLOCK_WIDTH).max(0.0);
    2.0 * travel / INDETERMINATE_SPEED * 1000.0
}

/// 光斑位置（InQuad：x = -200 + (width-1+200)·t²；终点 = QWidget::rect().right()，
/// 即 w-1（T41 探针：C++ `setEndValue(QPoint(rect().right(), 0))`））。
pub fn indeterminate_spot_x(t: f64, width: f64) -> f64 {
    -INDETERMINATE_SPOT_WIDTH + (width - 1.0 + INDETERMINATE_SPOT_WIDTH) * t * t
}

// -- DSpinner ----------------------------------------------------------------

/// 拖尾透明度档位（createDefaultIndicatorColorList：100/30/15/10/5/4/3/2/1%）。
pub const SPINNER_TRAIL_OPACITIES: [f32; 9] =
    [1.0, 0.30, 0.15, 0.10, 0.05, 0.04, 0.03, 0.02, 0.01];

/// 三尺寸（exhibition Spinner.qml 16/32/48/64 取前三；`.size()` 可自定义）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SpinnerSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl SpinnerSize {
    pub fn px(self) -> f64 {
        match self {
            SpinnerSize::Small => 16.0,
            SpinnerSize::Medium => 32.0,
            SpinnerSize::Large => 48.0,
        }
    }
}

/// 菊几何（dspinner.cpp paintEvent）：（半径, 圆半径, 轨道半径）。
pub fn spinner_geometry(size: f64) -> (f64, f64, f64) {
    let radius = size / 2.0;
    let indicator_radius = radius / 2.0 / 2.0 * 1.1;
    (radius, indicator_radius, radius - indicator_radius)
}

/// 菠萝转一圈的毫秒数（timer 30ms、每次 +14°：360/14×30 = 771.43ms）。
pub fn spinner_cycle_ms() -> f64 {
    30.0 * 360.0 / 14.0
}

/// 27 个拖尾圆的位置（dspinner.cpp：deg = rotation - 10°×j + 120°×i——三组
/// 彗星互成 120°（360/count，count=3 组），组内拖尾每档回退 10°；屏幕坐标 y
/// 向下，角度增大即顺时针）。返回 (圆心 x, 圆心 y, 直径)。
pub fn spinner_circle_positions(size: f64, rotation_deg: f64) -> Vec<(f64, f64, f64)> {
    let (_, indicator_radius, orbit) = spinner_geometry(size);
    let center = size / 2.0;
    let n = SPINNER_TRAIL_OPACITIES.len();
    let delta = 360.0 / 3.0;
    let mut out = Vec::with_capacity(3 * n);
    for i in 0..3usize {
        for (j, _) in SPINNER_TRAIL_OPACITIES.iter().enumerate() {
            let deg = rotation_deg - (j as f64) * 10.0 + (i as f64) * delta;
            let (sin, cos) = (deg.to_radians()).sin_cos();
            let (dx, dy) = (cos, sin);
            out.push((
                center + orbit * dx,
                center + orbit * dy,
                indicator_radius * 2.0,
            ));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// ProgressBar（DProgressBar / DColoredProgressBar）
// ---------------------------------------------------------------------------

/// `DProgressBar`：DTK 进度条（QML v23：300×36 圆角 8、底 rgba(0,0,0,.1)、
/// Highlight→handleGradient 渐变填充 + 发光阴影、可选居中格式文本）。
///
/// `add_threshold` 后即为 `DColoredProgressBar`（别名 [`ColoredProgressBar`]）：
/// 命中阈值时以阈值色替换 Highlight 作为填充基色。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct ProgressBar {
    id: ElementId,
    value: f64,
    min: f64,
    max: f64,
    width: f64,
    height: Option<f64>,
    format_text: Option<SharedString>,
    text_center: bool,
    thresholds: Vec<(f64, DtkColor)>,
    disabled: bool,
}

/// `DColoredProgressBar`：与 [`ProgressBar`] 同体，经 [`ProgressBar::add_threshold`]
/// 注入阈值色（dcoloredprogressbar.cpp 语义）。
pub type ColoredProgressBar = ProgressBar;

impl ProgressBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: 0.0,
            min: 0.0,
            max: 100.0,
            width: PROGRESS_WIDTH,
            height: None,
            format_text: None,
            text_center: false,
            thresholds: Vec::new(),
            disabled: false,
        }
    }

    /// 当前值（[min,max] 域，默认 0–100）。
    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// 值域（QProgressBar minimum/maximum）。
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// 宽度（默认 DTK 300）。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }

    /// 高度（默认按 DProgressBar::sizeHint：文本 40 / 无文本 16）。
    pub fn height(mut self, height: f64) -> Self {
        self.height = Some(height);
        self
    }

    /// 居中格式文本（DProgressBar::setFormat；填充内 HighlightedText/外 ButtonText）。
    pub fn format(mut self, text: impl Into<SharedString>) -> Self {
        self.format_text = Some(text.into());
        self
    }

    /// 文本居中（QProgressBar::setAlignment(Qt::AlignCenter)）。默认左对齐
    /// （Qt QProgressBar 默认 AlignLeft，collections 彩色条未设对齐 → 文本居左）。
    pub fn align_center(mut self) -> Self {
        self.text_center = true;
        self
    }

    /// 追加阈值色（DColoredProgressBar::addThreshold；同值覆盖）。
    pub fn add_threshold(mut self, threshold: f64, color: DtkColor) -> Self {
        if let Some(slot) = self.thresholds.iter_mut().find(|(t, _)| *t == threshold) {
            slot.1 = color;
        } else {
            self.thresholds.push((threshold, color));
        }
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 填充比例。
    fn position(&self) -> f64 {
        progress_fill_ratio(self.value, self.min, self.max)
    }
}

/// 填充列的竖直半高（Qt：pill ∩ 填充矩形 / 填充矩形自身圆角）。
/// `x` 为像素列中心，`w` 为控件宽，`fill_w` 为填充宽，`h` 为控件高；
/// `round_right`：填充右端是否圆角（无文本时 chameleon 直接
/// `drawRoundedRect(fillRect, h/2)`，右端也是圆帽；有文本时画 pill∩fillRect，
/// 右端直边，仅 100% 时圆角）。
pub fn progress_fill_half_height(x: f64, fill_w: f64, w: f64, h: f64, round_right: bool) -> f64 {
    let r = h / 2.0;
    let mut half = r;
    if x < r {
        let dx = r - x;
        half = (r * r - dx * dx).max(0.0).sqrt();
    }
    let right_cap = round_right || fill_w >= w;
    if right_cap && x > fill_w - r {
        let dx = x - (fill_w - r);
        half = half.min((r * r - dx * dx).max(0.0).sqrt());
    }
    half
}

/// 单像素被填充形状覆盖的比例（8×8 子采样，仅圆帽/半列使用）。
/// Qt 的路径光栅器按扫描线累积覆盖率；cap 处像素是**水平与竖直同时**被圆边界
/// 切割的，按列矩形近似会留下阶梯（实测 cap 顶/底 5 行明显偏深）。
fn pill_pixel_coverage(x: f64, y: f64, fill_w: f64, w: f64, h: f64, round_right: bool) -> f64 {
    const N: usize = 16;
    let r = h / 2.0;
    let mut inside = 0u32;
    for sy in 0..N {
        let py = y + (sy as f64 + 0.5) / N as f64;
        for sx in 0..N {
            let px = x + (sx as f64 + 0.5) / N as f64;
            if px >= fill_w {
                continue;
            }
            let half = progress_fill_half_height(px, fill_w, w, h, round_right);
            if (py - r).abs() <= half {
                inside += 1;
            }
        }
    }
    inside as f64 / (N * N) as f64
}

/// 填充绘制：**逐像素列铺实色**复刻 Qt QLinearGradient 的 sRGB 线性插值。
///
/// 不用 gpui 的 `linear_gradient`：gpui-pre-wgpu 的渐变着色器在 sRGB 空间
/// `mix` 后又做一次 `srgb_to_linear`（端点已被 `linear_to_srgba` 双重编码），
/// 中段显著偏暗——实测红条（0→77）中点 G=18，Qt 真值 39，且两停靠点无法
/// 表达这种非线性；实色（tag=Solid）管线无色彩空间变换，逐列铺色与 Qt
/// 逐像素插值一致。圆帽/半列按覆盖率逐像素铺（8×8 子采样）。
fn paint_progress_fill(
    bounds: Bounds<Pixels>,
    fill_w: f64,
    w: f64,
    h: f64,
    base: DtkColor,
    round_right: bool,
    window: &mut Window,
) {
    let o = bounds.origin;
    let r = h / 2.0;
    let end = progress_gradient_color(base);
    let right_cap = round_right || fill_w >= w;
    let paint = |x0: f64, x1: f64, y0: f64, y1: f64, cov: f64, c: DtkColor,
                 window: &mut Window| {
        let color = DtkColor::rgba(c.r, c.g, c.b, c.a * cov);
        window.paint_quad(quad(
            Bounds::new(
                point(o.x + px(x0 as f32), o.y + px(y0 as f32)),
                gpui_kit::size(px((x1 - x0) as f32), px((y1 - y0) as f32)),
            ),
            Corners::all(px(0.)),
            color.to_hsla(),
            Edges::all(px(0.)),
            DtkColor::rgba(0., 0., 0., 0.).to_hsla(),
            BorderStyle::default(),
        ));
    };

    let n = fill_w.ceil() as usize;
    for i in 0..n {
        let x0 = i as f64;
        let x1 = (x0 + 1.0).min(fill_w);
        let xc = 0.5 * (x0 + x1);
        let t = (xc / fill_w).clamp(0.0, 1.0);
        let c = DtkColor::rgba(
            base.r + (end.r - base.r) * t,
            base.g + (end.g - base.g) * t,
            base.b + (end.b - base.b) * t,
            base.a + (end.a - base.a) * t,
        );
        // 整列都在直边内（左右圆帽之间、无半列）→ 一条整高矩形。
        let cap = x0 < r || (right_cap && x1 > fill_w - r) || x1 - x0 < 1.0;
        if !cap {
            paint(x0, x1, 0.0, h, 1.0, c, window);
            continue;
        }
        // 圆帽/半列：逐像素覆盖率；中间全覆盖行合并为一条矩形。
        let rows = h.ceil() as usize;
        let mut full_from: Option<usize> = None;
        let mut full_to = 0usize;
        for j in 0..rows {
            let cov = pill_pixel_coverage(x0, j as f64, fill_w, w, h, right_cap);
            if cov >= 0.996 {
                full_from.get_or_insert(j);
                full_to = j;
            } else if cov > 0.002 {
                paint(x0, x1, j as f64, j as f64 + 1.0, cov, c, window);
            }
        }
        if let Some(f0) = full_from {
            paint(x0, x1, f0 as f64, full_to as f64 + 1.0, 1.0, c, window);
        }
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let disabled = self.disabled;
        let group = if disabled { ColorGroup::Disabled } else { ColorGroup::Normal };
        let highlight = p.q(group, Role::Highlight);
        let position = self.position();
        let id = self.id.clone();
        let (a11y_value, a11y_min, a11y_max) = (self.value, self.min, self.max);
        let a11y_id = a11y::id("progress", &id.to_string());
        let w = self.width;
        let has_text = self.format_text.is_some();
        let h = self
            .height
            .unwrap_or_else(|| progress_height_for(cx.dtk_theme().size_mode(), has_text));
        let radius = (h / 2.0) as f32;
        let fill_w = position * w;
        let base = colored_progress_color(self.value, &self.thresholds).unwrap_or(highlight);
        let track_color = progress_track_color(&p, disabled);
        let button_text = p.q(group, Role::ButtonText).to_hsla();
        let highlighted_text = p.q(group, Role::HighlightedText).to_hsla();
        let text = self.format_text.clone();
        let text_center = self.text_center;

        let mut track = div()
            .id(id.clone())
            .a11y_role(a11y::Role::ProgressIndicator)
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_PROGRESS))
            .aria_numeric_value(a11y_value)
            .aria_min_numeric_value(a11y_min)
            .aria_max_numeric_value(a11y_max)
            .relative()
            .w(px(w as f32))
            .h(px(h as f32))
            .rounded(px(radius))
            .bg(track_color.to_hsla());

        // 填充形状（chameleon CE_ProgressBarContents）：
        // - 有文本：pill ∩ 填充矩形 → 左端圆角、右端直边（100% 时两端圆角）；
        // - 无文本：直接 drawRoundedRect(填充矩形, h/2)（再被 pill 裁切）→ 右端也圆角。
        // 渐变按**填充宽度**铺（QLinearGradient 的 start/end = fillRect 左右缘）。
        //
        // 动效（M13）：填充宽度走 spring——值变化时从当前宽度过渡，可中途改值；
        // 截图 / reduce_motion 下 spring 直接落到目标值，绘制与静态路径逐像素一致。
        let round_right = !has_text;
        let fill_target = px(fill_w as f32);
        let fill_anim_id = ElementId::from((id.clone(), SharedString::from("fill")));
        let fill_text_anim_id =
            ElementId::from((id.clone(), SharedString::from("fill-text")));
        let inside_text = text.clone();
        track = track.child(
            div()
                .absolute()
                .inset_0()
                .with_spring(
                    fill_anim_id,
                    SpringAnimation::new(spring_standard())
                        .to(fill_target)
                        .from(fill_target),
                    move |el, animated| {
                        let fw = f32::from(animated) as f64;
                        el.child(
                            canvas(
                                |_, _, _| (),
                                move |bounds, _, window, _| {
                                    paint_progress_fill(
                                        bounds, fw, w, h, base, round_right, window,
                                    );
                                },
                            )
                            .absolute()
                            .left_0()
                            .top_0()
                            .w(px(w as f32))
                            .h(px(h as f32)),
                        )
                    },
                ),
        );

        // 格式文本：填充内 HighlightedText / 填充外 ButtonText（chameleon CE_ProgressBarLabel
        // 在填充边界处硬切换；两层裁切等价实现）。label 子矩形为 (8,8,w-16,h-16)：
        // 水平内缩 8px（左对齐起点 x=8；居中时仍居中），字号 16px。
        if let Some(t) = text {
            let mut outside = div()
                .absolute()
                .inset_0()
                .px(px(8.))
                .flex()
                .items_center()
                .text_size(px(16.))
                .text_color(button_text);
            if text_center {
                outside = outside.justify_center();
            }
            track = track.child(outside.child(t.clone()));
            // 文本切换点：chameleon 的 drawWidth = val*(labelW + 2*PM_FrameRadius)
            // = val*((w-16)+16) = val*w = 填充右缘；裁切层内保持整条文本布局。
            // 与填充共用同一 spring 参数，收敛轨迹一致（绘制顺序保持在 outside 之后）。
            if position > 0.0 {
                if let Some(t) = inside_text {
                    track = track.child(
                        div()
                            .absolute()
                            .inset_0()
                            .with_spring(
                                fill_text_anim_id,
                                SpringAnimation::new(spring_standard())
                                    .to(fill_target)
                                    .from(fill_target),
                                move |el, animated| {
                                    let split = f32::from(animated).min(w as f32);
                                    let mut inside = div()
                                        .w(px(w as f32))
                                        .h_full()
                                        .px(px(8.))
                                        .flex()
                                        .items_center()
                                        .text_size(px(16.))
                                        .text_color(highlighted_text);
                                    if text_center {
                                        inside = inside.justify_center();
                                    }
                                    el.child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top_0()
                                            .h_full()
                                            .w(px(split))
                                            .overflow_hidden()
                                            .child(inside.child(t)),
                                    )
                                },
                            ),
                    );
                }
            }
        }

        track
    }
}

// ---------------------------------------------------------------------------
// IndeterminateProgressBar（DIndeterminateProgressbar）
// ---------------------------------------------------------------------------

/// `DIndeterminateProgressbar`：模糊进度（dtkwidget C++ 真值：轨道 + 150 滑块
/// 往返；光斑仅 `ENABLE_ANIMATIONS` 开启时绘制，本机发行版默认关闭）。
///
/// 即席冻结：`phase(0..1)` 固定滑块在一个往返周期中的位置；
/// `spot(true)` 打开光斑（DConfig `enableDtkAnimations=true` 分支），`spot_phase`
/// 固定光斑 InQuad 相位。截图/回归用冻结相位保证可复现。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct IndeterminateProgressBar {
    id: ElementId,
    width: f64,
    height: f64,
    running: bool,
    phase: Option<f64>,
    spot: bool,
    spot_phase: Option<f64>,
}

impl IndeterminateProgressBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            width: 500.0,
            height: 35.0,
            running: true,
            phase: None,
            spot: false,
            spot_phase: None,
        }
    }

    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }

    pub fn height(mut self, height: f64) -> Self {
        self.height = height;
        self
    }

    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// 冻结滑块相位（[0,1) 一个往返周期；0.25/0.75 = 行程中点、0.5 = 右端）。
    /// 设置后不再动画。
    pub fn phase(mut self, phase: f64) -> Self {
        self.phase = Some(phase);
        self
    }

    /// 绘制 200px 光斑（C++ 仅在 `ENABLE_ANIMATIONS && ENABLE_ANIMATION_PROGRESSBAR`
    /// 时绘制；本机 `enableDtkAnimations=false` → 默认关闭，与桌面真值一致）。
    pub fn spot(mut self, spot: bool) -> Self {
        self.spot = spot;
        self
    }

    /// 冻结光斑相位（[0,1] InQuad 单程）。设置后光斑不扫掠。
    pub fn spot_phase(mut self, phase: f64) -> Self {
        self.spot_phase = Some(phase);
        self
    }
}

/// 光斑三停靠点渐变（QLinearGradient 0=Highlight / 0.5=adjust(α+30,L+30) / 1=Highlight）。
fn spot_gradient_color(t: f64, highlight: DtkColor, spot: DtkColor) -> DtkColor {
    let (a, b, u) = if t <= 0.5 { (highlight, spot, t * 2.0) } else { (spot, highlight, (t - 0.5) * 2.0) };
    DtkColor::rgba(
        a.r + (b.r - a.r) * u,
        a.g + (b.g - a.g) * u,
        a.b + (b.b - a.b) * u,
        a.a + (b.a - a.a) * u,
    )
}

/// 圆角矩形在设备列 `x`（像素中心）处的纵向可视区间（用于光斑端帽/滑块内裁切）。
fn rounded_column_span(
    x: f64,
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    radius: f64,
) -> (f64, f64) {
    if x < left || x > right || bottom <= top {
        return (bottom, top);
    }
    let r = radius.min((right - left) / 2.0).min((bottom - top) / 2.0);
    let mut dy = 0.0f64;
    if x < left + r {
        let dx = left + r - x;
        dy = dy.max(r - (r * r - dx * dx).max(0.0).sqrt());
    }
    if x > right - r {
        let dx = x - (right - r);
        dy = dy.max(r - (r * r - dx * dx).max(0.0).sqrt());
    }
    (top + dy, bottom - dy)
}

/// 不确定进度条绘制（canvas 一次性铺：轨道/滑块/描边/光斑）。
///
/// 描边几何照 Qt 的 1px 笔（QPen width 1 居中于路径）：
/// - 轨道描边被控件矩形裁掉外半 → 边缘设备行只叠 50% 覆盖；用「外扩 0.5px + 环
///   1px + 父级 overflow_hidden」等价（若平台不裁，视觉差为控件外半像素，可忽略）；
/// - 滑块描边跨在滑块边界上 → 外扩 0.5px 环，内外各 0.5px 覆盖。
fn paint_indeterminate(
    o: gpui_kit::Point<Pixels>,
    w: f64,
    h: f64,
    radius: f64,
    track: DtkColor,
    block: DtkColor,
    block_border: DtkColor,
    block_x: f64,
    spot_on: bool,
    spot_x: f64,
    spot: DtkColor,
    window: &mut Window,
) {
    let clear = DtkColor::rgba(0., 0., 0., 0.).to_hsla();
    let at = |x: f64, y: f64, qw: f64, qh: f64| {
        Bounds::new(
            point(o.x + px(x as f32), o.y + px(y as f32)),
            gpui_kit::size(px(qw as f32), px(qh as f32)),
        )
    };
    let fill = |x: f64, y: f64, qw: f64, qh: f64, r: f64, color: DtkColor, window: &mut Window| {
        window.paint_quad(quad(
            at(x, y, qw, qh),
            Corners::all(px(r as f32)),
            color.to_hsla(),
            Edges::all(px(0.)),
            clear,
            BorderStyle::default(),
        ));
    };
    let ring = |x: f64, y: f64, qw: f64, qh: f64, r: f64, color: DtkColor, window: &mut Window| {
        // T16：1px 描边对齐设备像素栅格——1.25/1.5 分数缩放下物理宽恰为
        // 1px（否则模糊成 2px 或时隐时现）；1x/2x 时退化为 1 逻辑 px 不变。
        let bw = crate::sizemode::snap_to_device(1.0, f64::from(window.scale_factor()));
        window.paint_quad(quad(
            at(x, y, qw, qh),
            Corners::all(px(r as f32)),
            clear,
            Edges::all(px(bw as f32)),
            color.to_hsla(),
            BorderStyle::default(),
        ));
    };

    // 轨道填充 + 内侧 1px 半覆盖描边（Qt 1px 笔居中于边界，外半被控件矩形裁掉）。
    fill(0.0, 0.0, w, h, radius, track, window);
    let track_border = DtkColor::rgba(track.r, track.g, track.b, track.a * 0.5);
    ring(0.0, 0.0, w, h, radius, track_border, window);

    // 滑块填充 + 跨边界 1px 描边：内环 + 外环各 0.5 覆盖（paint_quad 吸附设备像素，
    // 无法画半像素；两条 1px 环叠加等价 Qt 的居中笔——探针 x=74/75 各 0.4 α）。
    let bw = INDETERMINATE_BLOCK_WIDTH;
    fill(block_x, 0.0, bw, h, radius, block, window);
    let half =
        DtkColor::rgba(block_border.r, block_border.g, block_border.b, block_border.a * 0.5);
    ring(block_x, 0.0, bw, h, radius, half, window);
    ring(block_x - 1.0, -1.0, bw + 2.0, h + 2.0, radius + 0.5, half, window);

    // 光斑：逐列实色（gpui-pre 渐变着色器有 sRGB 双重编码 bug，见 T40 决策）。
    if spot_on && INDETERMINATE_BLOCK_WIDTH >= INDETERMINATE_SPOT_WIDTH / 2.0 {
        let sw = INDETERMINATE_SPOT_WIDTH;
        let left = spot_x.max(block_x + 1.0);
        let right = (spot_x + sw).min(block_x + bw - 1.0);
        let c0 = left.floor() as i64;
        let c1 = right.ceil() as i64;
        for col in c0..c1 {
            let xc = col as f64 + 0.5;
            if xc < left || xc > right {
                continue;
            }
            let t = ((xc - spot_x) / (sw - 1.0)).clamp(0.0, 1.0);
            let color = spot_gradient_color(t, block, spot);
            let (sy0, sy1) = rounded_column_span(xc, spot_x, spot_x + sw, 0.0, h, radius);
            let (cy0, cy1) =
                rounded_column_span(xc, block_x + 1.0, block_x + bw - 1.0, 1.0, h - 1.0, radius - 1.0);
            let (y0, y1) = (sy0.max(cy0), sy1.min(cy1));
            if y1 > y0 + 0.002 {
                fill(col as f64, y0, 1.0, y1 - y0, 0.0, color, window);
            }
        }
    }
}

impl RenderOnce for IndeterminateProgressBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let highlight = p.highlight();
        let id = self.id.clone();
        let (w, h, running, spot_on) = (self.width, self.height, self.running, self.spot);
        let radius = indeterminate_radius(h);
        let track = indeterminate_track_color(dark);
        let block = highlight;
        let block_border = indeterminate_block_border_color(highlight, dark);
        let spot = indeterminate_spot_color(highlight);

        // 滑块位置：冻结相位优先，否则三角波往返动画（200px/s）。
        let frozen = self.phase.map(|t| indeterminate_block_x(t, w));
        let spot_x = self
            .spot_phase
            .map(|t| indeterminate_spot_x(t, w))
            .unwrap_or_else(|| indeterminate_spot_x(0.0, w));

        let paint_layer = move |block_x: f64| {
            canvas(
                move |_, _, _| (),
                move |bounds, _, window, _| {
                    paint_indeterminate(
                        bounds.origin,
                        w,
                        h,
                        radius,
                        track,
                        block,
                        block_border,
                        block_x,
                        spot_on,
                        spot_x,
                        spot,
                        window,
                    );
                },
            )
            .absolute()
            .inset_0()
        };

        let root = div()
            .id(id.clone())
            .a11y_role(a11y::Role::ProgressIndicator)
            .a11y_id(a11y::id("progress", &id.to_string()))
            .a11y_label(a11y::label(a11y::KEY_PROGRESS))
            .relative()
            .overflow_hidden()
            .w(px(w as f32))
            .h(px(h as f32));

        if let Some(bx) = frozen {
            return root.child(paint_layer(bx)).into_any_element();
        }
        let cycle = indeterminate_block_cycle_ms(w);
        if !running || cycle <= 0.0 {
            return root.child(paint_layer(0.0)).into_any_element();
        }
        root.child(
            div()
                .absolute()
                .inset_0()
                .with_animation(
                    ElementId::from((id, SharedString::from("indeterminate"))),
                    Animation::new(Duration::from_millis(cycle as u64)).repeat(),
                    move |el, t| el.child(paint_layer(indeterminate_block_x(t as f64, w))),
                ),
        )
        .into_any_element()
    }
}

// ---------------------------------------------------------------------------
// Spinner（DSpinner）
// ---------------------------------------------------------------------------

/// 菊的 27 拖尾圆绘制层（rotation 由外层动画驱动；px 全已知，无 transform 依赖）。
///
/// 圆用**填充路径**（四次三次贝塞尔，k=0.5522848，与 QPainterPath::addEllipse 同构）
/// 而非 quad：gpui 的 `paint_quad` 会把 bounds 吸附到设备像素（window.rs
/// `snap_bounds`），拖尾圆全部落在分数坐标上 → 吸附后圆心抖动、圆变成方块。
/// 路径走 Slug 解析覆盖率（子像素精度），与 Qt AA 观感一致。
/// 拖尾 alpha 取 C++ 的**整数** alpha（`255*op/100` 截断：255/76/38/25/12/10/7/5/2）。
#[derive(Clone, gpui_kit::IntoElement)]
struct SpinnerCircles {
    size: f64,
    color: gpui_kit::Hsla,
    rotation_deg: f32,
}

impl SpinnerCircles {
    fn rotated(mut self, rotation_deg: f32) -> Self {
        self.rotation_deg = rotation_deg;
        self
    }
}

/// 圆的四次三次贝塞尔路径（绝对坐标；canvas paint 内路径坐标是绝对坐标）。
fn circle_path(cx: f32, cy: f32, r: f32) -> gpui_kit::Path {
    let k = r * 0.552_284_8;
    let mut b = gpui_kit::PathBuilder::fill();
    b.move_to(point(px(cx + r), px(cy)));
    b.cubic_bezier_to(
        point(px(cx), px(cy + r)),
        point(px(cx + r), px(cy + k)),
        point(px(cx + k), px(cy + r)),
    );
    b.cubic_bezier_to(
        point(px(cx - r), px(cy)),
        point(px(cx - k), px(cy + r)),
        point(px(cx - r), px(cy + k)),
    );
    b.cubic_bezier_to(
        point(px(cx), px(cy - r)),
        point(px(cx - r), px(cy - k)),
        point(px(cx - k), px(cy - r)),
    );
    b.cubic_bezier_to(
        point(px(cx + r), px(cy)),
        point(px(cx + k), px(cy - r)),
        point(px(cx + r), px(cy - k)),
    );
    b.close();
    b.build().expect("circle path")
}

impl RenderOnce for SpinnerCircles {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let size = self.size;
        let color = self.color;
        let rotation = self.rotation_deg;
        div().size(px(size as f32)).overflow_hidden().child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let o = bounds.origin;
                    let (ox, oy): (f32, f32) = (o.x.into(), o.y.into());
                    for ((x, y, d), op) in spinner_circle_positions(size, f64::from(rotation))
                        .into_iter()
                        .zip(SPINNER_TRAIL_OPACITIES.iter().cycle())
                    {
                        let alpha = (255.0 * op) as u8;
                        let color =
                            hsla(color.h, color.s, color.l, color.a * (alpha as f32 / 255.0));
                        let r = (d / 2.0) as f32;
                        let cx = ox + (x - d / 2.0) as f32 + r;
                        let cy = oy + (y - d / 2.0) as f32 + r;
                        window.paint_path(circle_path(cx, cy, r), color);
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
    }
}

/// `DSpinner`：三拖尾菊（dspinner.cpp 真值；三尺寸 16/32/48）。
///
/// `running(false)` 时静止；reduce_motion 由 gpui 动画层自动退化为首帧。
/// `rotation_deg(deg)` 冻结相位（确定性截图/逐像素 diff；旋转 = 14°×30ms 闸门，
/// 任意角度合法，Qt 每 tick 落在 14° 网格上）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct Spinner {
    id: ElementId,
    size: f64,
    running: bool,
    rotation: Option<f32>,
}

impl Spinner {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: SpinnerSize::default().px(),
            running: true,
            rotation: None,
        }
    }

    /// 尺寸（默认 Medium 32；三尺寸经 [`SpinnerSize`]）。
    pub fn size_class(mut self, size: SpinnerSize) -> Self {
        self.size = size.px();
        self
    }

    /// 自定义边长（exhibition 支持 16–64 任意值）。
    pub fn size(mut self, size: f64) -> Self {
        self.size = size;
        self
    }

    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// 冻结旋转相位（度；屏幕系顺时针）。设置后不再动画。
    pub fn rotation_deg(mut self, deg: f32) -> Self {
        self.rotation = Some(deg);
        self
    }
}

impl RenderOnce for Spinner {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = cx.dtk_palette().highlight().to_hsla();
        let circles = SpinnerCircles { size: self.size, color, rotation_deg: 0.0 };
        if let Some(deg) = self.rotation {
            return circles.rotated(deg).into_any_element();
        }
        if !self.running {
            return circles.into_any_element();
        }
        circles
            .with_animation(
                self.id,
                Animation::new(Duration::from_millis(spinner_cycle_ms() as u64)).repeat(),
                |el, t| el.rotated(t * 360.0),
            )
            .into_any_element()
    }
}

// ---------------------------------------------------------------------------
// CircleProgress（DCircleProgress + 环形文本层；T4 自 effects.rs 迁入增强）
// ---------------------------------------------------------------------------

/// 默认线宽（`m_lineWidth = 3`）。
pub const CIRCLE_DEFAULT_LINE_WIDTH: f64 = 3.0;

/// 默认值（`m_currentValue = 40`）。
pub const CIRCLE_DEFAULT_VALUE: i32 = 40;

/// 默认前景色 `Qt::cyan`。
pub fn circle_default_chunk_color() -> DtkColor {
    DtkColor::from_rgba8(0, 255, 255, 255)
}

/// 默认背景色 `Qt::darkCyan`。
pub fn circle_default_background_color() -> DtkColor {
    DtkColor::from_rgba8(0, 128, 128, 255)
}

/// Qt `DCircleProgressPrivate::paint` 的圆环几何（复刻 QRect
/// `setWidth/setHeight/setTop/setLeft` 的收缩语义）。
///
/// 返回 `(cx, cy, rx, ry)`（椭圆中心与半径；正方形时即圆的中心/半径）。
/// `lineWidth=3, size=100` → 中心 (49,49)、半径 47（路径 span [2,96]）；
/// `lineWidth=8, size=150` → 中心 (71.5,71.5)、半径 64.5。
pub fn circle_progress_geometry(w: f64, h: f64, line_width: f64) -> (f64, f64, f64, f64) {
    let d = ((line_width - 1.0) * 2.0).max(0.0);
    let side = (w.min(h) - d).max(0.0);
    // QRect：right = w-d-1；setTop 保持 bottom → height = side - top；
    // setLeft 保持 right → width = side - left（QRectF span = [left, left+width]）。
    let left = ((w - side) / 2.0).floor();
    let top = ((h - side) / 2.0).floor();
    let width = (side - left).max(0.0);
    let height = (side - top).max(0.0);
    (
        left + width / 2.0,
        top + height / 2.0,
        width / 2.0,
        height / 2.0,
    )
}

/// 进度比例：`value / (maximum − minimum)`，夹到 0..1（Qt 未夹 value，
/// 这里对绘制做保护）。
pub fn circle_progress_ratio(value: i32, maximum: i32, minimum: i32) -> f64 {
    if maximum <= minimum {
        return 0.0;
    }
    ((value - minimum) as f64 / (maximum - minimum) as f64).clamp(0.0, 1.0)
}

/// 前景弧扫过的角度（顺时针，0..360）。
pub fn circle_chunk_sweep_deg(ratio: f64) -> f64 {
    ratio.clamp(0.0, 1.0) * 360.0
}

/// 数值文本（QProgressBar::text() 的格式替换，qprogressbar.cpp L458）：
/// `%m`→总步数、`%v`→当前值、`%p`→`int((value−min)×100/total)`（向零截断）；
/// `max==min==0` 或 `value<min` → 空串；`total==0`（单步）→ `%p=100`。
/// （Qt 另有 `value==INT_MIN && min==INT_MIN` 哨兵分支——Rust 端无「未设值」
/// 语义，略。）替换顺序同 Qt：%m → %v → %p。
pub fn circle_format_text(format: &str, value: i32, minimum: i32, maximum: i32) -> String {
    if (maximum == 0 && minimum == 0) || value < minimum {
        return String::new();
    }
    let total_steps = maximum as i64 - minimum as i64;
    let mut out = format.replace("%m", &total_steps.to_string());
    out = out.replace("%v", &value.to_string());
    let percent = if total_steps == 0 {
        100i64
    } else {
        ((value as i64 - minimum as i64) as f64 * 100.0 / total_steps as f64) as i64
    };
    out.replace("%p", &percent.to_string())
}

/// 标题自动字号（ExProgressRing::resolvedTitleFont：
/// `qBound(9, round(min(w,h)×0.09), 14)`）。
pub fn circle_auto_title_size(side: f64) -> f64 {
    (side * 0.09).round().clamp(9.0, 14.0)
}

/// 数值自动字号（ExProgressRing::resolvedValueFont：
/// `qBound(12, round(min(w,h)×0.18), 32)`；字重 DemiBold 由绘制层加）。
pub fn circle_auto_value_size(side: f64) -> f64 {
    (side * 0.18).round().clamp(12.0, 32.0)
}

/// 中心内容区收缩量（ExProgressRing::centerContentRect：
/// `min(side/2, thickness+6)`；thickness 取本控件 `line_width`）。
pub fn circle_center_inset(side: f64, thickness: f64) -> f64 {
    (side / 2.0).min(thickness + 6.0)
}

/// 标题默认色（ExProgressRing::resolvedTextColor secondary：
/// palette Text `α×0.72`；仅未自定义 titleColor 时）。
pub fn circle_title_text_color(text: DtkColor) -> DtkColor {
    DtkColor::rgba(text.r, text.g, text.b, text.a * 0.72)
}

/// 把一段椭圆弧追加到路径；按 ≤180° 分段调用 `arc_to`（满圈也能画）。
#[allow(clippy::too_many_arguments)]
fn push_ellipse_arc(
    b: &mut PathBuilder,
    ox: f64,
    oy: f64,
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    start_deg: f64,
    sweep_deg: f64,
    move_first: bool,
) {
    if rx <= 0.0 || ry <= 0.0 || sweep_deg.abs() < 1e-6 {
        return;
    }
    let a0 = start_deg.to_radians();
    let start = point(
        px((ox + cx + rx * a0.cos()) as f32),
        px((oy + cy + ry * a0.sin()) as f32),
    );
    if move_first {
        b.move_to(start);
    }
    let mut remaining = sweep_deg;
    let mut a = a0;
    while remaining.abs() > 1e-9 {
        let step = remaining.signum() * remaining.abs().min(180.0);
        let next = a + step.to_radians();
        let end = point(
            px((ox + cx + rx * next.cos()) as f32),
            px((oy + cy + ry * next.sin()) as f32),
        );
        b.arc_to(
            point(px(rx as f32), px(ry as f32)),
            px(0.),
            false,
            step > 0.0,
            end,
        );
        a = next;
        remaining -= step;
    }
}

/// 圆环在某角度处的单位切线（`dir` 为扫掠方向 +1/−1；虚线参数按 rx/ry 求导）。
fn ring_tangent(rx: f64, ry: f64, deg: f64, dir: f64) -> (f64, f64) {
    let a = deg.to_radians();
    let (s, c) = a.sin_cos();
    let (tx, ty) = (-rx * s, ry * c);
    let len = (tx * tx + ty * ty).sqrt();
    if len <= 0.0 {
        return (0.0, 0.0);
    }
    (dir * tx / len, dir * ty / len)
}

/// 追加一个圆环扇区（外弧 → 内弧反向 → 闭合），两端按 Qt `QPen` 默认
/// **SquareCap** 沿切线各伸出 `lineWidth/2`（T53 实测：DCircleProgress 的前景/背景
/// 弧在共享端点处互相覆盖约一个笔宽，形成暗带；平头会让端点少画半笔）。
#[allow(clippy::too_many_arguments)]
fn push_ring(
    b: &mut PathBuilder,
    w: f64,
    h: f64,
    ox: f64,
    oy: f64,
    line_width: f64,
    start_deg: f64,
    sweep_deg: f64,
) {
    let (cx, cy, rx, ry) = circle_progress_geometry(w, h, line_width);
    let half = line_width / 2.0;
    let (rx_o, ry_o) = (rx + half, ry + half);
    let (rx_i, ry_i) = ((rx - half).max(0.0), (ry - half).max(0.0));
    if rx_o <= 0.0 || ry_o <= 0.0 || rx_i <= 0.0 || ry_i <= 0.0 || sweep_deg.abs() < 1e-6 {
        return;
    }
    let sweep = sweep_deg.clamp(-360.0, 360.0);
    let end_deg = start_deg + sweep;
    let dir = sweep.signum();
    let cap = half.max(0.0);
    let outer_at = |deg: f64| {
        let a = deg.to_radians();
        (ox + cx + rx_o * a.cos(), oy + cy + ry_o * a.sin())
    };
    let inner_at = |deg: f64| {
        let a = deg.to_radians();
        (ox + cx + rx_i * a.cos(), oy + cy + ry_i * a.sin())
    };
    push_ellipse_arc(b, ox, oy, cx, cy, rx_o, ry_o, start_deg, sweep, true);
    // 终点方帽：外角 → 内角（沿扫掠方向伸出 half）。
    if cap > 0.0 {
        let (tx, ty) = ring_tangent(rx, ry, end_deg, dir);
        let (x0, y0) = outer_at(end_deg);
        let (x1, y1) = inner_at(end_deg);
        b.line_to(point(
            px((x0 + tx * cap) as f32),
            px((y0 + ty * cap) as f32),
        ));
        b.line_to(point(
            px((x1 + tx * cap) as f32),
            px((y1 + ty * cap) as f32),
        ));
    }
    let (xi, yi) = inner_at(end_deg);
    b.line_to(point(px(xi as f32), px(yi as f32)));
    push_ellipse_arc(b, ox, oy, cx, cy, rx_i, ry_i, end_deg, -sweep, false);
    // 起点方帽：内角 → 外角（沿反向切线伸出 half）。
    if cap > 0.0 {
        let (tx, ty) = ring_tangent(rx, ry, start_deg, -dir);
        let (x0, y0) = inner_at(start_deg);
        let (x1, y1) = outer_at(start_deg);
        b.line_to(point(
            px((x0 + tx * cap) as f32),
            px((y0 + ty * cap) as f32),
        ));
        b.line_to(point(
            px((x1 + tx * cap) as f32),
            px((y1 + ty * cap) as f32),
        ));
    }
    b.close();
}

/// `DCircleProgress`：圆环进度（可点击），含 ExProgressRing 式文本层。
///
/// 文本层三档（优先级从高到低）：
/// 1. [`CircleProgress::center`]——中心控件占位后不画任何文本；
/// 2. [`CircleProgress::title`] + [`CircleProgress::format`]——标题（次级色、
///    自动小字号）+ 数值（`%p/%v/%m` 格式、自动大字号 DemiBold），间距 4；
/// 3. 旧 [`CircleProgress::text`] / [`CircleProgress::bottom_text`]——QLabel
///    语义（默认 16px，保持原观感）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct CircleProgress {
    id: ElementId,
    width: f64,
    height: f64,
    value: i32,
    maximum: i32,
    minimum: i32,
    line_width: f64,
    chunk_color: Hsla,
    background_color: Hsla,
    text: Option<SharedString>,
    bottom_text: Option<SharedString>,
    text_size: f64,
    title: Option<SharedString>,
    title_size: Option<f64>,
    title_color: Option<Hsla>,
    format_text: Option<SharedString>,
    value_size: Option<f64>,
    value_color: Option<Hsla>,
    text_spacing: f64,
    center: Option<std::rc::Rc<dyn Fn() -> AnyElement>>,
    on_click: Option<std::rc::Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

impl CircleProgress {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            width: 100.0,
            height: 100.0,
            value: CIRCLE_DEFAULT_VALUE,
            maximum: 100,
            minimum: 0,
            line_width: CIRCLE_DEFAULT_LINE_WIDTH,
            chunk_color: circle_default_chunk_color().to_hsla(),
            background_color: circle_default_background_color().to_hsla(),
            text: None,
            bottom_text: None,
            text_size: 16.0,
            title: None,
            title_size: None,
            title_color: None,
            format_text: None,
            value_size: None,
            value_color: None,
            text_spacing: 4.0,
            center: None,
            on_click: None,
        }
    }

    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    pub fn value(mut self, value: i32) -> Self {
        self.value = value;
        self
    }

    pub fn range(mut self, minimum: i32, maximum: i32) -> Self {
        self.minimum = minimum;
        self.maximum = maximum;
        self
    }

    pub fn line_width(mut self, width: f64) -> Self {
        self.line_width = width;
        self
    }

    pub fn chunk_color(mut self, color: impl Into<Hsla>) -> Self {
        self.chunk_color = color.into();
        self
    }

    pub fn background_color(mut self, color: impl Into<Hsla>) -> Self {
        self.background_color = color.into();
        self
    }

    /// 顶部文本（DCircleProgress::text → topLabel，QLabel 语义）。
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// 底部文本（DCircleProgress bottomLabel，默认隐藏）。
    pub fn bottom_text(mut self, text: impl Into<SharedString>) -> Self {
        self.bottom_text = Some(text.into());
        self
    }

    /// 文本字号：旧 text/bottom_text 的字号；title/format 层中作两行的统一
    /// 覆盖（否则按边长自动，见 [`circle_auto_title_size`] / [`circle_auto_value_size`]）。
    pub fn text_size(mut self, size: f64) -> Self {
        self.text_size = size;
        self
    }

    /// 上标题（ExProgressRing::title：显示在数值上方，默认次级文本色 α×0.72）。
    pub fn title(mut self, text: impl Into<SharedString>) -> Self {
        self.title = Some(text.into());
        self
    }

    /// 标题字号（默认自动 clamp(round(side×0.09), 9, 14)）。
    pub fn title_size(mut self, size: f64) -> Self {
        self.title_size = Some(size);
        self
    }

    /// 标题颜色（默认 palette Text α×0.72）。
    pub fn title_color(mut self, color: impl Into<Hsla>) -> Self {
        self.title_color = Some(color.into());
        self
    }

    /// 数值格式串（QProgressBar::format：`%p` 百分比 / `%v` 值 / `%m` 总步数，
    /// 如 `"%p%"` → `40%`）。
    pub fn format(mut self, format: impl Into<SharedString>) -> Self {
        self.format_text = Some(format.into());
        self
    }

    /// 数值字号（默认自动 clamp(round(side×0.18), 12, 32)）。
    pub fn value_size(mut self, size: f64) -> Self {
        self.value_size = Some(size);
        self
    }

    /// 数值颜色（默认 palette Text）。
    pub fn value_color(mut self, color: impl Into<Hsla>) -> Self {
        self.value_color = Some(color.into());
        self
    }

    /// 标题与数值的垂直间距（ExProgressRing::textSpacing，默认 4，钳 0..100）。
    pub fn text_spacing(mut self, spacing: f64) -> Self {
        self.text_spacing = spacing.clamp(0.0, 100.0);
        self
    }

    /// 中心控件（ExProgressRing::setCenterWidget：设置后隐藏标题/数值文本）。
    /// 构造器每帧调用一次，请传无状态闭包。
    pub fn center(mut self, content: impl Fn() -> AnyElement + 'static) -> Self {
        self.center = Some(std::rc::Rc::new(content));
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(std::rc::Rc::new(handler));
        self
    }
}

impl RenderOnce for CircleProgress {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text_dtk = cx.dtk_palette().text();
        let text_color = text_dtk.to_hsla();
        let ratio = circle_progress_ratio(self.value, self.maximum, self.minimum);
        let sweep = circle_chunk_sweep_deg(ratio);
        let (w, h, lw) = (self.width, self.height, self.line_width);
        let chunk = self.chunk_color;
        let bg = self.background_color;
        let text_size = self.text_size;
        let text = self.text.clone();
        let bottom = self.bottom_text.clone();

        // 旧文本层（QLabel 语义，inset_0 全区居中）——保持原观感。
        let legacy_labels = div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .when_some(text, |d, t| {
                d.child(
                    div()
                        .text_size(px(text_size as f32))
                        .text_color(text_color)
                        .child(t),
                )
            })
            .when_some(bottom, |d, t| {
                d.child(
                    div()
                        .text_size(px(text_size as f32))
                        .text_color(text_color)
                        .child(t),
                )
            });

        // ExProgressRing 文本/中心层：内容区 = min 边方形（居中）内缩
        // min(side/2, line_width+6)（centerContentRect）。
        let side = w.min(h);
        let inset = circle_center_inset(side, lw);
        let inner = (side - 2.0 * inset).max(0.0);
        let content = div()
            .absolute()
            .left(px(((w - side) / 2.0 + inset) as f32))
            .top(px(((h - side) / 2.0 + inset) as f32))
            .w(px(inner as f32))
            .h(px(inner as f32));

        // 层级：center > title/format > 旧 text/bottom_text（缺省层为空，不画）。
        let overlay: Option<AnyElement> = if let Some(build_center) = &self.center {
            // paintEvent 画完环形后直接返回，不绘制标题/数值。
            Some(content.child((build_center)()).into_any_element())
        } else if self.title.is_some() || self.format_text.is_some() {
            let value_text = self
                .format_text
                .as_ref()
                .map(|f| circle_format_text(f, self.value, self.minimum, self.maximum))
                .filter(|t| !t.is_empty());
            let spacing = if self.title.is_some() && value_text.is_some() {
                self.text_spacing
            } else {
                0.0
            };
            let title_px = self
                .title_size
                .or(Some(text_size))
                .unwrap_or_else(|| circle_auto_title_size(side));
            let value_px = self
                .value_size
                .or(Some(text_size))
                .unwrap_or_else(|| circle_auto_value_size(side));
            let title_color = self
                .title_color
                .unwrap_or_else(|| circle_title_text_color(text_dtk).to_hsla());
            let value_color = self.value_color.unwrap_or(text_color);

            let mut stack = div()
                .w_full()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(spacing as f32));
            if let Some(t) = self.title {
                // drawText(rect, AlignCenter | TextSingleLine, elided)：
                // 行内水平居中、单行、超宽右省略。
                stack = stack.child(
                    div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .overflow_hidden()
                        .child(
                            div()
                                .max_w(px(inner as f32))
                                .truncate()
                                .text_size(px(title_px as f32))
                                .text_color(title_color)
                                .child(t),
                        ),
                );
            }
            if let Some(vt) = value_text {
                stack = stack.child(
                    div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .overflow_hidden()
                        .child(
                            div()
                                .max_w(px(inner as f32))
                                .truncate()
                                .text_size(px(value_px as f32))
                                .text_color(value_color)
                                .font_weight(FontWeight::SEMIBOLD) // QFont::DemiBold
                                .child(vt),
                        ),
                );
            }
            Some(content.child(stack).into_any_element())
        } else {
            None
        };

        let id = self.id.clone();
        let id_str = id.to_string();
        let (a11y_value, a11y_min, a11y_max) =
            (self.value as f64, self.minimum as f64, self.maximum as f64);

        let mut base = div()
            .id(id)
            .a11y_role(a11y::Role::ProgressIndicator)
            .a11y_id(a11y::id("circle-progress", &id_str))
            .a11y_label(a11y::label(a11y::KEY_PROGRESS))
            .aria_numeric_value(a11y_value)
            .aria_min_numeric_value(a11y_min)
            .aria_max_numeric_value(a11y_max)
            .relative()
            .w(px(w as f32))
            .h(px(h as f32))
            .flex_shrink_0()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _cx| {
                        let ox = f32::from(bounds.origin.x) as f64;
                        let oy = f32::from(bounds.origin.y) as f64;
                        // 前景：Qt 从 90°（12 点）顺时针扫 percent×360。
                        if sweep > 0.0 {
                            let mut p = PathBuilder::fill();
                            push_ring(&mut p, w, h, ox, oy, lw, -90.0, sweep);
                            if let Ok(path) = p.build() {
                                window.paint_path(path, chunk);
                            }
                        }
                        // 背景：12 点逆时针补足剩余。
                        let rest = 360.0 - sweep;
                        if rest > 0.0 {
                            let mut p = PathBuilder::fill();
                            push_ring(&mut p, w, h, ox, oy, lw, -90.0, -rest);
                            if let Ok(path) = p.build() {
                                window.paint_path(path, bg);
                            }
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(legacy_labels);

        if let Some(o) = overlay {
            base = base.child(o);
        }

        if let Some(handler) = self.on_click {
            base = base
                .cursor_pointer()
                .on_click(move |event, window, cx| handler(event, window, cx));
        }
        base.into_any_element()
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use theme::palette::standard_palette;

    fn hl(dark: bool) -> DtkColor {
        if dark {
            standard_palette(theme::ColorType::Dark).highlight()
        } else {
            standard_palette(theme::ColorType::Light).highlight()
        }
    }

    #[test]
    fn progress_defaults_match_cpp_widget() {
        // DProgressBar::sizeHint：文本态 99×40、无文本 16×16（T40 探针）
        assert_eq!(PROGRESS_WIDTH, 300.0);
        assert_eq!(PROGRESS_HEIGHT, 40.0);
        assert_eq!(PROGRESS_HEIGHT_NO_TEXT, 16.0);
        assert_eq!(PROGRESS_RADIUS, 8.0);
        assert_eq!(progress_height(true), 40.0);
        assert_eq!(progress_height(false), 16.0);
        assert_eq!(progress_height_for(SizeMode::Compact, true), 36.0);
        assert_eq!(progress_height_for(SizeMode::Compact, false), 12.0);
        assert_eq!(progress_height_for(SizeMode::Normal, true), 40.0);
        assert_eq!(progress_height_for(SizeMode::Normal, false), 16.0);
        let light = standard_palette(theme::ColorType::Light);
        let dark = standard_palette(theme::ColorType::Dark);
        // 轨道 = ObviousBackground：light 黑 10% / dark 白 10%
        assert_eq!(progress_track_color(&light, false).to_hex(), "#00000019");
        assert_eq!(progress_track_color(&dark, false).to_hex(), "#FFFFFF19");
        // Disabled 组：blendColor 保留 substrate alpha（rgba(148,148,148,25)）
        assert_eq!(progress_track_color(&light, true).to_hex(), "#94949419");
    }

    #[test]
    fn progress_fill_ratio_clamps() {
        assert_eq!(progress_fill_ratio(45.0, 0.0, 100.0), 0.45);
        assert_eq!(progress_fill_ratio(-5.0, 0.0, 100.0), 0.0);
        assert_eq!(progress_fill_ratio(150.0, 0.0, 100.0), 1.0);
        // 非 0 起点值域
        assert_eq!(progress_fill_ratio(50.0, 25.0, 75.0), 0.5);
        // 退化区间
        assert_eq!(progress_fill_ratio(10.0, 10.0, 10.0), 0.0);
    }

    #[test]
    fn progress_gradient_derivation() {
        // chameleon CE_ProgressBarContents：Highlight lightness(+30)
        let base = hl(false);
        assert_eq!(base.to_hex(), "#1F6EE7"); // T37：运行时 Highlight = 平台 accent
        let g = progress_gradient_color(base);
        // 亮度必增（lightness +20）
        assert!(g.luminance() > base.luminance());
        // 阴影色只降透明度：alpha 255→102（-60%）
        let shadow = progress_shadow_color(base);
        assert!((shadow.a - 0.4).abs() < 1e-6);
        assert_eq!(shadow.r, base.r);
        assert_eq!(shadow.g, base.g);
        assert_eq!(shadow.b, base.b);
    }

    #[test]
    fn progress_fill_shape_matches_chameleon_paths() {
        // 有文本：pill ∩ fillRect → 左圆帽 + 右直边（仅 100% 右端圆角）。
        let (w, h) = (500.0, 40.0);
        assert_eq!(progress_fill_half_height(0.0, 225.0, w, h, false), 0.0);
        assert!((progress_fill_half_height(20.0, 225.0, w, h, false) - 20.0).abs() < 1e-9);
        assert!((progress_fill_half_height(224.5, 225.0, w, h, false) - 20.0).abs() < 1e-9);
        // 无文本：drawRoundedRect(fillRect, h/2) → 右端也圆角（T40 探针 62% 实测曲边）。
        let (w16, h16) = (500.0, 16.0);
        assert_eq!(progress_fill_half_height(309.5, 310.0, w16, h16, false), 8.0);
        assert!(progress_fill_half_height(309.5, 310.0, w16, h16, true) < 3.0);
        assert!(progress_fill_half_height(305.5, 310.0, w16, h16, true) > 6.9);
        // 100% 有文本：fillRect == 整条 → 两端圆角（最右列仅圆帽顶/底部窄条）。
        let last = progress_fill_half_height(499.5, 500.0, w, h, false);
        assert!(last > 4.0 && last < 5.0);
        // 像素覆盖率：圆帽顶行半覆盖、中心行全覆盖。
        assert!(pill_pixel_coverage(0.0, 0.0, 310.0, 500.0, 16.0, true) < 0.1);
        assert!(pill_pixel_coverage(100.0, 8.0, 310.0, 500.0, 16.0, true) > 0.99);
    }

    #[test]
    fn colored_threshold_lookup() {
        let green = DtkColor::from_hex("#00B44A").unwrap();
        let orange = DtkColor::from_hex("#FFAA00").unwrap();
        let red = DtkColor::from_hex("#F04844").unwrap();
        let th = [(30.0, green), (60.0, orange), (90.0, red)];
        // 低于所有阈值 → 无替换
        assert_eq!(colored_progress_color(0.0, &th), None);
        assert_eq!(colored_progress_color(29.9, &th), None);
        // 命中即替换（≤value 的最大阈值）
        assert_eq!(colored_progress_color(30.0, &th), Some(green));
        assert_eq!(colored_progress_color(59.0, &th), Some(green));
        assert_eq!(colored_progress_color(60.0, &th), Some(orange));
        assert_eq!(colored_progress_color(100.0, &th), Some(red));
        // 无阈值 → 正常 Highlight
        assert_eq!(colored_progress_color(50.0, &[]), None);
    }

    #[test]
    fn indeterminate_colors_truth() {
        // 底：light 黑 10% / dark 白 10%
        assert_eq!(indeterminate_track_color(false).to_hex(), "#0000001A");
        assert_eq!(indeterminate_track_color(true).to_hex(), "#FFFFFF1A");
        // 滑块描边：dark L+10（不变 alpha）；light L-20 且 alpha-20
        let h = hl(false);
        let border_light = indeterminate_block_border_color(h, false);
        assert!(border_light.a < h.a);
        let h_dark = hl(true);
        let border_dark = indeterminate_block_border_color(h_dark, true);
        assert_eq!(border_dark.a, h_dark.a);
        assert!(border_dark.luminance() > h_dark.luminance());
        // 光斑中点：sat(+30)、L(+30)，alpha 不动
        let spot = indeterminate_spot_color(h);
        assert_eq!(spot.a, h.a);
        assert!(spot.luminance() > h.luminance());
    }

    #[test]
    fn indeterminate_geometry() {
        // 圆角：h ≤ 16 → h/2，否则 8（陈列 500×35 → 8）
        assert_eq!(indeterminate_radius(35.0), 8.0);
        assert_eq!(indeterminate_radius(16.0), 8.0);
        assert_eq!(indeterminate_radius(10.0), 5.0);
        assert_eq!(indeterminate_radius(20.0), 8.0);
        assert_eq!(INDETERMINATE_BLOCK_WIDTH, 150.0);
        assert_eq!(INDETERMINATE_SPOT_WIDTH, 200.0);
    }

    #[test]
    fn indeterminate_block_triangle_bounce() {
        // 500 宽 → 行程 350，一个周期内三角往返（200px/s → 周期 3500ms）
        assert_eq!(indeterminate_block_x(0.0, 500.0), 0.0);
        assert_eq!(indeterminate_block_x(0.25, 500.0), 175.0);
        assert_eq!(indeterminate_block_x(0.5, 500.0), 350.0);
        assert_eq!(indeterminate_block_x(0.75, 500.0), 175.0);
        assert_eq!(indeterminate_block_x(1.0, 500.0), 0.0);
        assert_eq!(indeterminate_block_cycle_ms(500.0), 3500.0);
        // 宽度不足 150 → 静止 0
        assert_eq!(indeterminate_block_x(0.5, 150.0), 0.0);
        assert_eq!(indeterminate_block_cycle_ms(150.0), 0.0);
    }

    #[test]
    fn indeterminate_spot_in_quad_sweep() {
        // x = -200 + (w-1+200)t²（终点 = QWidget::rect().right() = w-1）
        assert_eq!(indeterminate_spot_x(0.0, 500.0), -200.0);
        assert_eq!(indeterminate_spot_x(0.5, 500.0), -25.25);
        assert_eq!(indeterminate_spot_x(1.0, 500.0), 499.0);
        assert_eq!(INDETERMINATE_SPOT_MS, 3000.0);
    }

    #[test]
    fn indeterminate_spot_gradient_three_stops() {
        // QLinearGradient 0=Highlight / 0.5=adjust(α+30,L+30) / 1=Highlight
        let h = hl(false);
        let spot = indeterminate_spot_color(h);
        let mid = spot_gradient_color(0.5, h, spot);
        assert_eq!(mid.to_hex(), spot.to_hex());
        assert_eq!(spot_gradient_color(0.0, h, spot).to_hex(), h.to_hex());
        assert_eq!(spot_gradient_color(1.0, h, spot).to_hex(), h.to_hex());
        // 0.25 = Highlight→spot 的中点（sRGB 线性）
        let quarter = spot_gradient_color(0.25, h, spot);
        assert!((quarter.r - (h.r + spot.r) / 2.0).abs() < 1e-6);
    }

    #[test]
    fn indeterminate_block_border_straddles_geometry() {
        // 1px 笔居中于滑块路径：左右各半像素覆盖（探针 light x=74/75 反推）
        let h = hl(false);
        let border = indeterminate_block_border_color(h, false);
        assert!((border.a - 0.8).abs() < 0.01);
        // light L-20 → (20,87,189)
        assert_eq!(border.to_hex(), "#1457BCCC");
        let dark_border = indeterminate_block_border_color(hl(true), true);
        // dark L+10 → (2,90,232)，alpha 不变（探针 x=74 50% 笔覆盖反推）
        assert_eq!(dark_border.to_hex(), "#025AE8");
    }

    #[test]
    fn spinner_geometry_matches_dspinner() {
        // indicatorRadius = r/4×1.1；orbit = r - indicatorRadius（浮点比较）
        let approx = |(a, b, c): (f64, f64, f64), (x, y, z): (f64, f64, f64)| {
            (a - x).abs() < 1e-9 && (b - y).abs() < 1e-9 && (c - z).abs() < 1e-9
        };
        assert!(approx(spinner_geometry(16.0), (8.0, 2.2, 5.8)));
        assert!(approx(spinner_geometry(32.0), (16.0, 4.4, 11.6)));
        assert!(approx(spinner_geometry(48.0), (24.0, 6.6, 17.4)));
    }

    #[test]
    fn spinner_positions_truth() {
        // 3 组 × 9 档 = 27 圆；rotation 0 时首圆在正右方（0°）
        let pos = spinner_circle_positions(32.0, 0.0);
        assert_eq!(pos.len(), 27);
        let (x, y, d) = pos[0];
        assert!((x - (16.0 + 11.6)).abs() < 1e-9);
        assert!((y - 16.0).abs() < 1e-9);
        // 圆直径 = indicatorRadius×2 = 8.8（size 32）
        assert!((d - 8.8).abs() < 1e-9);
        // 组间角距 120°（360/3 组，dspinner.cpp indicatorDegreeDelta）
        let (x1, y1, _) = pos[9]; // i=1 j=0
        let deg = (y1 - 16.0).atan2(x1 - 16.0).to_degrees();
        assert!((deg - 120.0).abs() < 1e-6);
        // 拖尾沿 -10°/档 递推（j 增大逆时针回退）
        let (x2, y2, _) = pos[1]; // i=0 j=1 → -10°
        let deg2 = (y2 - 16.0).atan2(x2 - 16.0).to_degrees();
        assert!((deg2 + 10.0).abs() < 1e-6);
        // 整体旋转：rotation 90 → 首圆到正下方（y 向下屏幕系，顺时针）
        let (xr, yr, _) = spinner_circle_positions(32.0, 90.0)[0];
        assert!((xr - 16.0).abs() < 1e-9);
        assert!((yr - (16.0 + 11.6)).abs() < 1e-9);
    }

    #[test]
    fn spinner_sizes_and_cycle() {
        // 三尺寸 16/32/48；周期 360/14×30 ≈ 771.43ms
        assert_eq!(SpinnerSize::Small.px(), 16.0);
        assert_eq!(SpinnerSize::Medium.px(), 32.0);
        assert_eq!(SpinnerSize::Large.px(), 48.0);
        assert_eq!(SpinnerSize::default(), SpinnerSize::Medium);
        assert!((spinner_cycle_ms() - 771.43).abs() < 0.01);
        // 拖尾档位与 C++ 整数表一致
        let expected = [100, 30, 15, 10, 5, 4, 3, 2, 1];
        for (got, exp) in SPINNER_TRAIL_OPACITIES.iter().zip(expected.iter()) {
            assert!((*got * 100.0 - *exp as f32).abs() < 1e-4);
        }
    }

    #[test]
    fn progress_bar_builder_semantics() {
        // 阈值同值覆盖（addThreshold 语义）；值域/比例
        let green = DtkColor::from_hex("#00B44A").unwrap();
        let red = DtkColor::from_hex("#F04844").unwrap();
        let bar = ProgressBar::new("p")
            .value(45.0)
            .range(0.0, 200.0)
            .add_threshold(30.0, green)
            .add_threshold(30.0, red);
        assert_eq!(bar.thresholds, vec![(30.0, red)]);
        assert_eq!(bar.position(), 0.225);
        // 类型别名即 DColoredProgressBar
        let _: ColoredProgressBar = bar;
    }
    #[test]
    fn circle_defaults_match_dtk() {
        assert_eq!(circle_default_chunk_color().to_hex(), "#00FFFF");
        assert_eq!(circle_default_background_color().to_hex(), "#008080");
        assert_eq!(CIRCLE_DEFAULT_LINE_WIDTH, 3.0);
        assert_eq!(CIRCLE_DEFAULT_VALUE, 40);
    }

    #[test]
    fn circle_geometry_matches_oracle() {
        // lineWidth 3 / 100×100：路径 span [2,96] → 中心 49、半径 47。
        let (cx, cy, rx, ry) = circle_progress_geometry(100.0, 100.0, 3.0);
        assert!((cx - 49.0).abs() < 1e-9);
        assert!((cy - 49.0).abs() < 1e-9);
        assert!((rx - 47.0).abs() < 1e-9);
        assert!((ry - 47.0).abs() < 1e-9);
        // lineWidth 8 / 150×150：span [7,136] → 中心 71.5、半径 64.5。
        let (cx, cy, rx, ry) = circle_progress_geometry(150.0, 150.0, 8.0);
        assert_eq!((cx, cy), (71.5, 71.5));
        assert_eq!((rx, ry), (64.5, 64.5));
    }

    #[test]
    fn circle_geometry_ellipse_for_wide_widget() {
        // 120×100 / lineWidth 3 → Qt QRectF span x [12,96]、y [2,96]：
        // 椭圆中心 (54,49)、半径 (42,47)。
        let (cx, cy, rx, ry) = circle_progress_geometry(120.0, 100.0, 3.0);
        assert_eq!((cx, cy), (54.0, 49.0));
        assert_eq!((rx, ry), (42.0, 47.0));
    }

    #[test]
    fn circle_ratio_and_sweep() {
        assert_eq!(circle_progress_ratio(40, 100, 0), 0.4);
        assert_eq!(circle_progress_ratio(0, 100, 0), 0.0);
        assert_eq!(circle_progress_ratio(100, 100, 0), 1.0);
        // 越界保护。
        assert_eq!(circle_progress_ratio(150, 100, 0), 1.0);
        assert_eq!(circle_progress_ratio(-5, 100, 0), 0.0);
        assert_eq!(circle_progress_ratio(5, 10, 10), 0.0);
        assert_eq!(circle_chunk_sweep_deg(0.4), 144.0);
        assert_eq!(circle_chunk_sweep_deg(0.65), 234.0);
        assert_eq!(circle_chunk_sweep_deg(1.0), 360.0);
    }

    #[test]
    fn circle_format_text_matches_qprogressbar() {
        // 默认格式 "%p%"：40 → "40%"（%p 替换、尾部 % 字面量保留）。
        assert_eq!(circle_format_text("%p%", 40, 0, 100), "40%");
        assert_eq!(circle_format_text("%p%", 0, 0, 100), "0%");
        assert_eq!(circle_format_text("%p%", 100, 0, 100), "100%");
        // %v / %m
        assert_eq!(circle_format_text("%v/%m", 30, 0, 200), "30/200");
        // %p 向零截断：67×100/99 = 67.67 → 67（static_cast<int>）
        assert_eq!(circle_format_text("%p%", 67, 0, 99), "67%");
        // value < minimum → 空串
        assert_eq!(circle_format_text("%p%", -5, 0, 100), "");
        // max==min==0 → 空串（qprogressbar.cpp 走在最前的守卫）
        assert_eq!(circle_format_text("%p%", 0, 0, 0), "");
        // total==0（max==min）但走过守卫 → %p=100（避免除零）；%m=0
        assert_eq!(circle_format_text("%p%", 5, 5, 5), "100%");
        assert_eq!(circle_format_text("%v/%m/%p", 5, 5, 5), "5/0/100");
        // 非 0 起点：min=-100, max=100, v=-50 → 25%
        assert_eq!(circle_format_text("%p%", -50, -100, 100), "25%");
        // 无占位符原样返回
        assert_eq!(circle_format_text("加载中", 40, 0, 100), "加载中");
    }

    #[test]
    fn circle_auto_text_sizes_clamped() {
        // 标题：qBound(9, round(side×0.09), 14)
        assert_eq!(circle_auto_title_size(120.0), 11.0); // 10.8 → 11
        assert_eq!(circle_auto_title_size(48.0), 9.0); // 4.32 → 钳 9
        assert_eq!(circle_auto_title_size(300.0), 14.0); // 27 → 钳 14
        // 数值：qBound(12, round(side×0.18), 32)
        assert_eq!(circle_auto_value_size(120.0), 22.0); // 21.6 → 22
        assert_eq!(circle_auto_value_size(48.0), 12.0); // 8.64 → 钳 12
        assert_eq!(circle_auto_value_size(300.0), 32.0); // 54 → 钳 32
    }

    #[test]
    fn circle_center_inset_and_title_color() {
        // inset = min(side/2, thickness+6)
        assert_eq!(circle_center_inset(120.0, 3.0), 9.0);
        assert_eq!(circle_center_inset(48.0, 3.0), 9.0);
        assert_eq!(circle_center_inset(20.0, 30.0), 10.0); // 钳 side/2
        // 标题色 = Text α×0.72（RGB 不动）
        let t = hl(false);
        let title = circle_title_text_color(t);
        assert_eq!(title.r, t.r);
        assert_eq!(title.g, t.g);
        assert_eq!(title.b, t.b);
        assert!((title.a - t.a * 0.72).abs() < 1e-6);
    }

}
