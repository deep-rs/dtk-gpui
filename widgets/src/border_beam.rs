//! 边框光束 BorderBeam / BorderBeamButton（B2 `ExBorderBeam` 语义直译）。
//!
//! 真值来源：`ExWidgets/controls/exborderbeam.{h,cpp}`（139+514 行）与
//! `exborderbeambutton.{h,cpp}`（102+522 行，同一绘制逻辑的 QPushButton 版）。
//!
//! - **边框路径**：`inset = beamWidth/2 + 0.5` 的圆角矩形，半径
//!   `clamp(cornerRadius − inset, 0, min(w,h)/2)`；路径长度 = 圆角矩形周长。
//! - **光束**：`visibleLength = min(beamLength, borderLength×0.95)`；沿路径分
//!   `clamp(ceil(visible/2.5), 12, 160)` 段，每段取相邻两点画线；头部位置 =
//!   `frac(progress + i/beamCount) × borderLength`，顺时针时尾部在头后，
//!   逆时针时在头前；颜色 = from→to 按段进度混合，再乘尾部淡入
//!   `min(1, 段进度×4)` 的 α。
//! - **推进**：16ms 帧，`progress = fmod(progress ± elapsed/duration, 1)`，
//!   负值折回 [0,1)。
//! - **主题**：Auto 跟随调色板明暗；Light = 底 #F9F9F9 / 边 #E5E5E5 /
//!   起 #005FB8 / 止 #60CDFF；Dark = #272727 / #454545 / #60CDFF / #A5E5FF。
//!   显式颜色优先于主题；终止色缺省 = `start.lighter(145)`。
//!
//! 本仓差异（记录在案）：段线端点用平头（gpui PathBuilder 无 cap 配置），
//! Qt 为 RoundCap/RoundJoin；段与段颜色本就不连续，视觉差异仅在光束首尾。

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, point, px, AnyElement, App, ClickEvent, Context, ElementId, Entity, FontWeight,
    Hsla, IntoElement, PathBuilder, RenderOnce, SharedString, Window,
};

use theme::color::DtkColor;
use theme::palette::{ColorGroup, Palette, Role};
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};

/// `beamLength` 缺省值。
pub const BORDER_BEAM_DEFAULT_LENGTH: f64 = 60.0;
/// `beamWidth` 缺省值。
pub const BORDER_BEAM_DEFAULT_WIDTH: f64 = 2.0;
/// `cornerRadius` 缺省值。
pub const BORDER_BEAM_DEFAULT_RADIUS: f64 = 8.0;
/// `animationDuration` 缺省值（ms）。
pub const BORDER_BEAM_DEFAULT_DURATION_MS: u64 = 6000;
/// 动画帧间隔（`AnimationFrameInterval`）。
pub const BORDER_BEAM_FRAME_MS: u64 = 16;
/// `sizeHint()` 宽。
pub const BORDER_BEAM_DEFAULT_SIZE_WIDTH: f64 = 320.0;
/// `sizeHint()` 高。
pub const BORDER_BEAM_DEFAULT_SIZE_HEIGHT: f64 = 180.0;
/// `minimumSizeHint()`。
pub const BORDER_BEAM_MIN_SIZE: f64 = 40.0;
/// BorderBeamButton `sizeHint()` 最小宽。
pub const BORDER_BEAM_BUTTON_MIN_WIDTH: f64 = 120.0;
/// BorderBeamButton `sizeHint()` 最小高。
pub const BORDER_BEAM_BUTTON_MIN_HEIGHT: f64 = 40.0;
/// 光束分段的目标像素长度（`visibleLength / 2.5`）。
pub const BORDER_BEAM_SEGMENT_PX: f64 = 2.5;
/// 同时显示的光束上限（setter 钳 1..8）。
pub const BORDER_BEAM_MAX_BEAMS: usize = 8;
/// 禁用态显式颜色 α 系数。
pub const BORDER_BEAM_DISABLED_ALPHA: f64 = 0.46;

/// 光束运动方向（`ExBorderBeam::Direction`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BorderBeamDirection {
    /// 顺时针（缺省）。
    #[default]
    Clockwise,
    /// 逆时针。
    CounterClockwise,
}

/// 明暗主题模式（`ExBorderBeam::ThemeMode`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BorderBeamThemeMode {
    /// 跟随调色板（缺省）。
    #[default]
    Auto,
    /// 强制浅色配置。
    Light,
    /// 强制深色配置。
    Dark,
}

/// 主题配置（`ExBorderBeam::ThemeConfig`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderBeamTheme {
    /// 背景色。
    pub background: Hsla,
    /// 边框色。
    pub border: Hsla,
    /// 光束尾色。
    pub start: Hsla,
    /// 光束头色。
    pub end: Hsla,
}

impl BorderBeamTheme {
    /// 由当前调色板派生缺省主题：背景 = Window、边框 = Mid、
    /// 光束尾 = Highlight、光束头 = 尾色提亮 145%。
    ///
    /// 全部走角色色而非字面色，切换/自定义主题时随调色板一起变化。
    pub fn from_palette(p: &Palette) -> Self {
        let start = p.q(ColorGroup::Normal, Role::Highlight).to_hsla();
        Self {
            background: p.q(ColorGroup::Normal, Role::Window).to_hsla(),
            border: p.q(ColorGroup::Normal, Role::Mid).to_hsla(),
            start,
            end: border_beam_lighter(start, 145.0),
        }
    }
}

// ---------------------------------------------------------------------------
// 纯几何真值（单测锚点）
// ---------------------------------------------------------------------------

/// 光束路径内缩：`beamWidth/2 + 0.5`。
pub fn border_beam_inset(beam_width: f64) -> f64 {
    beam_width * 0.5 + 0.5
}

/// 光束路径圆角半径：`clamp(cornerRadius − inset, 0, min(w,h)/2)`。
pub fn border_beam_radius(
    corner_radius: f64,
    bounds_width: f64,
    bounds_height: f64,
    inset: f64,
) -> f64 {
    (corner_radius - inset).clamp(0.0, bounds_width.min(bounds_height) * 0.5)
}

/// 圆角矩形周长：`2(w−2r) + 2(h−2r) + 2πr`。
pub fn border_beam_round_rect_length(width: f64, height: f64, radius: f64) -> f64 {
    let r = radius.clamp(0.0, width.min(height) * 0.5);
    2.0 * (width - 2.0 * r).max(0.0)
        + 2.0 * (height - 2.0 * r).max(0.0)
        + 2.0 * std::f64::consts::PI * r
}

/// 圆角矩形路径上距起点 `distance` 处的点（Qt `addRoundedRect` 同序：
/// 起点 = 上边左端 `(r,0)`，顺时针）。
pub fn border_beam_point_at(distance: f64, width: f64, height: f64, radius: f64) -> (f64, f64) {
    if width <= 0.0 || height <= 0.0 {
        return (0.0, 0.0);
    }
    let r = radius.clamp(0.0, width.min(height) * 0.5);
    let total = border_beam_round_rect_length(width, height, r);
    if total <= 0.0 {
        return (0.0, 0.0);
    }
    let mut d = distance % total;
    if d < 0.0 {
        d += total;
    }
    let horizontal = (width - 2.0 * r).max(0.0);
    let vertical = (height - 2.0 * r).max(0.0);
    let arc = std::f64::consts::FRAC_PI_2 * r;
    // (段长, 段类型)
    let segments = [
        (horizontal, 0),
        (arc, 1),
        (vertical, 2),
        (arc, 3),
        (horizontal, 4),
        (arc, 5),
        (vertical, 6),
        (arc, 7),
    ];
    for (length, kind) in segments {
        if d < length || (length == 0.0 && d == 0.0) {
            return match kind {
                0 => (r + d, 0.0),
                1 => {
                    let a = -std::f64::consts::FRAC_PI_2 + d / r.max(f64::EPSILON);
                    (width - r + r * a.cos(), r + r * a.sin())
                }
                2 => (width, r + d),
                3 => {
                    let a = d / r.max(f64::EPSILON);
                    (width - r + r * a.cos(), height - r + r * a.sin())
                }
                4 => (width - r - d, height),
                5 => {
                    let a = std::f64::consts::FRAC_PI_2 + d / r.max(f64::EPSILON);
                    (r + r * a.cos(), height - r + r * a.sin())
                }
                6 => (0.0, height - r - d),
                _ => {
                    let a = std::f64::consts::PI + d / r.max(f64::EPSILON);
                    (r + r * a.cos(), r + r * a.sin())
                }
            };
        }
        d -= length;
    }
    (r, 0.0)
}

/// 相位推进：`fmod(progress ± elapsed/duration, 1)`，负值折回 [0,1)。
pub fn border_beam_progress_step(
    progress: f64,
    elapsed_ms: f64,
    duration_ms: f64,
    direction: BorderBeamDirection,
) -> f64 {
    if duration_ms <= 0.0 {
        return progress;
    }
    let dir = match direction {
        BorderBeamDirection::Clockwise => 1.0,
        BorderBeamDirection::CounterClockwise => -1.0,
    };
    let mut next = (progress + dir * elapsed_ms / duration_ms) % 1.0;
    if next < 0.0 {
        next += 1.0;
    }
    next
}

/// 可见光束长：`min(beamLength, borderLength×0.95)`。
pub fn border_beam_visible_length(beam_length: f64, border_length: f64) -> f64 {
    beam_length.min(border_length * 0.95)
}

/// 分段数：`clamp(ceil(visible/2.5), 12, 160)`。
pub fn border_beam_segment_count(visible_length: f64) -> usize {
    ((visible_length / BORDER_BEAM_SEGMENT_PX).ceil() as usize).clamp(12, 160)
}

/// 光束的一段（沿路径的起止距离 + 颜色进度）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderBeamSegment {
    /// 段起点距离。
    pub start_distance: f64,
    /// 段终点距离。
    pub end_distance: f64,
    /// 段末端进度（0 = 尾，1 = 头；颜色与淡入用）。
    pub color_fraction: f64,
}

/// 第 `beam_index` 束光的分段几何（`paintEvent` 逐式）。
#[allow(clippy::too_many_arguments)]
pub fn border_beam_segments(
    progress: f64,
    beam_index: usize,
    beam_count: usize,
    border_length: f64,
    visible_length: f64,
    direction: BorderBeamDirection,
) -> Vec<BorderBeamSegment> {
    let count = border_beam_segment_count(visible_length);
    let mut beam_progress = progress + beam_index as f64 / beam_count.max(1) as f64;
    beam_progress -= beam_progress.floor();
    let head = beam_progress * border_length;
    (0..count)
        .map(|segment| {
            let first = segment as f64 / count as f64;
            let second = (segment + 1) as f64 / count as f64;
            let (start_distance, end_distance) = match direction {
                BorderBeamDirection::Clockwise => (
                    head - visible_length + visible_length * first,
                    head - visible_length + visible_length * second,
                ),
                BorderBeamDirection::CounterClockwise => (
                    head + visible_length - visible_length * first,
                    head + visible_length - visible_length * second,
                ),
            };
            BorderBeamSegment {
                start_distance,
                end_distance,
                color_fraction: second,
            }
        })
        .collect()
}

/// 颜色线性混合（RGBA 逐分量，Qt `mixedColor` 语义）。
pub fn border_beam_mix_color(from: Hsla, to: Hsla, progress: f64) -> Hsla {
    let t = progress.clamp(0.0, 1.0) as f32;
    Hsla {
        h: from.h + (to.h - from.h) * t,
        s: from.s + (to.s - from.s) * t,
        l: from.l + (to.l - from.l) * t,
        a: from.a + (to.a - from.a) * t,
    }
}

/// 段颜色：from→to 按进度混合，α 再乘尾部淡入 `min(1, 进度×4)`。
pub fn border_beam_segment_color(from: Hsla, to: Hsla, color_fraction: f64) -> Hsla {
    let mut color = border_beam_mix_color(from, to, color_fraction);
    let fade = (color_fraction * 4.0).min(1.0) as f32;
    color.a *= fade;
    color
}

/// Qt `QColor::lighter(factor)`（百分比；HSV value × factor/100，经 8-bit 量化）。
pub fn border_beam_lighter(color: Hsla, factor: f64) -> Hsla {
    let rgba = gpui_kit::Rgba::from(color);
    let to8 = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    let hsv = crate::colorpicker::hsv_from_rgba([to8(rgba.r), to8(rgba.g), to8(rgba.b), to8(rgba.a)]);
    let out = crate::colorpicker::rgba_from_hsv(
        hsv.h,
        hsv.s,
        (hsv.v * factor / 100.0).clamp(0.0, 1.0),
        hsv.a,
    );
    DtkColor::from_rgba8(out[0], out[1], out[2], 255).to_hsla()
}

// ---------------------------------------------------------------------------
// 状态实体
// ---------------------------------------------------------------------------

/// 边框光束状态（ExBorderBeam 属性 + 相位节拍）。
pub struct BorderBeamState {
    /// 光束长度（px，0..10000）。
    pub beam_length: f64,
    /// 光束线宽（0.5..32）。
    pub beam_width: f64,
    /// 外边框圆角（0..1000）。
    pub corner_radius: f64,
    /// 背景色（None = 主题配置）。
    pub background_color: Option<Hsla>,
    /// 边框色（None = 主题配置）。
    pub border_color: Option<Hsla>,
    /// 光束尾色（None = 主题配置）。
    pub start_color: Option<Hsla>,
    /// 光束头色（None = 主题配置，再缺省 = 尾色提亮 145%）。
    pub end_color: Option<Hsla>,
    /// 绕行一周时长（100..600000 ms）。
    pub animation_duration: u64,
    /// 初始相位（0..1）。
    pub initial_progress: f64,
    /// 运动方向。
    pub direction: BorderBeamDirection,
    /// 光束数量（1..8）。
    pub beam_count: usize,
    /// 是否播放。
    pub animation_enabled: bool,
    /// 明暗主题模式。
    pub theme_mode: BorderBeamThemeMode,
    /// 浅色主题配置（None = 由当前调色板派生）。
    pub light_theme: Option<BorderBeamTheme>,
    /// 深色主题配置（None = 由当前调色板派生）。
    pub dark_theme: Option<BorderBeamTheme>,
    /// 当前相位。
    pub progress: f64,

    running: bool,
    last_frame: Option<Instant>,
    epoch: u64,
}

impl BorderBeamState {
    /// 缺省构造（ExBorderBeam 属性缺省）。
    pub fn new() -> Self {
        Self {
            beam_length: BORDER_BEAM_DEFAULT_LENGTH,
            beam_width: BORDER_BEAM_DEFAULT_WIDTH,
            corner_radius: BORDER_BEAM_DEFAULT_RADIUS,
            background_color: None,
            border_color: None,
            start_color: None,
            end_color: None,
            animation_duration: BORDER_BEAM_DEFAULT_DURATION_MS,
            initial_progress: 0.0,
            direction: BorderBeamDirection::Clockwise,
            beam_count: 1,
            animation_enabled: true,
            theme_mode: BorderBeamThemeMode::Auto,
            light_theme: None,
            dark_theme: None,
            progress: 0.0,
            running: false,
            last_frame: None,
            epoch: 0,
        }
    }

    /// 是否在播放。
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// 显式主题配置（Auto 时按明暗）；None = 由调色板派生。
    pub fn active_theme(&self, dark: bool) -> Option<BorderBeamTheme> {
        match self.theme_mode {
            BorderBeamThemeMode::Light => self.light_theme,
            BorderBeamThemeMode::Dark => self.dark_theme,
            BorderBeamThemeMode::Auto => {
                if dark {
                    self.dark_theme
                } else {
                    self.light_theme
                }
            }
        }
    }

    /// 设置浅色主题配置（None 恢复调色板派生）。
    pub fn set_light_theme(
        &mut self,
        theme: Option<BorderBeamTheme>,
        cx: &mut Context<Self>,
    ) {
        self.light_theme = theme;
        cx.notify();
    }

    /// 设置深色主题配置（None 恢复调色板派生）。
    pub fn set_dark_theme(
        &mut self,
        theme: Option<BorderBeamTheme>,
        cx: &mut Context<Self>,
    ) {
        self.dark_theme = theme;
        cx.notify();
    }

    /// 重置到初始相位。
    pub fn restart_animation(&mut self, cx: &mut Context<Self>) {
        self.progress = self.initial_progress;
        self.last_frame = None;
        cx.notify();
    }

    /// 设置光束长度（0..10000）。
    pub fn set_beam_length(&mut self, length: f64, cx: &mut Context<Self>) {
        if !length.is_finite() {
            return;
        }
        self.beam_length = length.clamp(0.0, 10000.0);
        cx.notify();
    }

    /// 设置光束宽度（0.5..32）。
    pub fn set_beam_width(&mut self, width: f64, cx: &mut Context<Self>) {
        if !width.is_finite() {
            return;
        }
        self.beam_width = width.clamp(0.5, 32.0);
        cx.notify();
    }

    /// 设置圆角（0..1000）。
    pub fn set_corner_radius(&mut self, radius: f64, cx: &mut Context<Self>) {
        if !radius.is_finite() {
            return;
        }
        self.corner_radius = radius.clamp(0.0, 1000.0);
        cx.notify();
    }

    /// 设置时长（100..600000 ms）。
    pub fn set_animation_duration(&mut self, duration: u64, cx: &mut Context<Self>) {
        self.animation_duration = duration.clamp(100, 600_000);
        cx.notify();
    }

    /// 设置初始相位（0..1）。
    pub fn set_initial_progress(&mut self, progress: f64, cx: &mut Context<Self>) {
        if !progress.is_finite() {
            return;
        }
        self.initial_progress = progress.clamp(0.0, 1.0);
        self.progress = self.initial_progress;
        cx.notify();
    }

    /// 设置方向。
    pub fn set_direction(&mut self, direction: BorderBeamDirection, cx: &mut Context<Self>) {
        self.direction = direction;
        cx.notify();
    }

    /// 设置光束数（1..8）。
    pub fn set_beam_count(&mut self, count: usize, cx: &mut Context<Self>) {
        self.beam_count = count.clamp(1, BORDER_BEAM_MAX_BEAMS);
        cx.notify();
    }

    /// 设置主题模式。
    pub fn set_theme_mode(&mut self, mode: BorderBeamThemeMode, cx: &mut Context<Self>) {
        self.theme_mode = mode;
        cx.notify();
    }

    /// 一帧：按实测时间推进相位。
    fn tick(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let elapsed = self
            .last_frame
            .map(|last| now.duration_since(last).as_millis() as f64)
            .unwrap_or(0.0)
            .max(0.0);
        self.last_frame = Some(now);
        self.progress = border_beam_progress_step(
            self.progress,
            elapsed,
            self.animation_duration as f64,
            self.direction,
        );
        cx.notify();
    }
}

impl Default for BorderBeamState {
    fn default() -> Self {
        Self::new()
    }
}

/// 启停光束动画（16ms 帧；`animationEnabled && beamLength > 0` 时运行）。
pub fn set_border_beam_playing(
    state: &Entity<BorderBeamState>,
    playing: bool,
    cx: &mut App,
) {
    let should_run = state.update(cx, |s, cx| {
        s.animation_enabled = playing;
        s.epoch = s.epoch.wrapping_add(1);
        let run = playing && s.beam_length > 0.0;
        s.running = run;
        s.last_frame = None;
        cx.notify();
        run
    });
    if !should_run {
        return;
    }
    let epoch = state.read(cx).epoch;
    let state = state.clone();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(BORDER_BEAM_FRAME_MS))
                .await;
            let keep = state.update(cx, |s, cx| {
                if !s.running || s.epoch != epoch {
                    return false;
                }
                s.tick(cx);
                true
            });
            if !keep {
                break;
            }
        }
    })
    .detach();
}

// ---------------------------------------------------------------------------
// 绘制
// ---------------------------------------------------------------------------

/// 渲染快照（render 期预算，paint 闭包零 cx/window 依赖）。
struct BorderBeamPaint {
    width: f64,
    height: f64,
    corner_radius: f64,
    beam_width: f64,
    progress: f64,
    beam_count: usize,
    direction: BorderBeamDirection,
    from: Hsla,
    to: Hsla,
    background: Hsla,
    border: Hsla,
    beam_length: f64,
}

fn border_beam_paint_snapshot(
    state: &BorderBeamState,
    width: f64,
    height: f64,
    dark: bool,
    p: &Palette,
) -> BorderBeamPaint {
    let theme = state
        .active_theme(dark)
        .unwrap_or_else(|| BorderBeamTheme::from_palette(p));
    let start = state.start_color.unwrap_or(theme.start);
    let end = state.end_color.unwrap_or_else(|| {
        if theme.end.a > 0.0 {
            theme.end
        } else {
            border_beam_lighter(start, 145.0)
        }
    });
    BorderBeamPaint {
        width,
        height,
        corner_radius: state.corner_radius,
        beam_width: state.beam_width,
        progress: state.progress,
        beam_count: state.beam_count,
        direction: state.direction,
        from: start,
        to: end,
        background: state.background_color.unwrap_or(theme.background),
        border: state.border_color.unwrap_or(theme.border),
        beam_length: state.beam_length,
    }
}

/// 圆角矩形路径。
fn push_rounded_rect(
    b: &mut PathBuilder,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    radius: f64,
) {
    let r = radius.clamp(0.0, w.min(h) * 0.5);
    if r <= 0.0 {
        b.move_to(point(px(x as f32), px(y as f32)));
        b.line_to(point(px((x + w) as f32), px(y as f32)));
        b.line_to(point(px((x + w) as f32), px((y + h) as f32)));
        b.line_to(point(px(x as f32), px((y + h) as f32)));
        b.close();
        return;
    }
    b.move_to(point(px((x + r) as f32), px(y as f32)));
    b.line_to(point(px((x + w - r) as f32), px(y as f32)));
    b.arc_to(
        point(px(r as f32), px(r as f32)),
        px(0.),
        false,
        true,
        point(px((x + w) as f32), px((y + r) as f32)),
    );
    b.line_to(point(px((x + w) as f32), px((y + h - r) as f32)));
    b.arc_to(
        point(px(r as f32), px(r as f32)),
        px(0.),
        false,
        true,
        point(px((x + w - r) as f32), px((y + h) as f32)),
    );
    b.line_to(point(px((x + r) as f32), px((y + h) as f32)));
    b.arc_to(
        point(px(r as f32), px(r as f32)),
        px(0.),
        false,
        true,
        point(px(x as f32), px((y + h - r) as f32)),
    );
    b.line_to(point(px(x as f32), px((y + r) as f32)));
    b.arc_to(
        point(px(r as f32), px(r as f32)),
        px(0.),
        false,
        true,
        point(px((x + r) as f32), px(y as f32)),
    );
    b.close();
}

/// 绘制背景 + 边框 + 光束。
fn paint_border_beam(window: &mut Window, ox: f64, oy: f64, paint: &BorderBeamPaint) {
    let (w, h) = (paint.width, paint.height);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    // 背景 + 1px 边框（borderRect 内缩 0.5）。
    let border_rect = (0.5, 0.5, (w - 1.0).max(0.0), (h - 1.0).max(0.0));
    let border_radius = paint.corner_radius.min(border_rect.2.min(border_rect.3) * 0.5);
    let mut bg = PathBuilder::fill();
    push_rounded_rect(&mut bg, ox + border_rect.0, oy + border_rect.1, border_rect.2, border_rect.3, border_radius);
    if let Ok(path) = bg.build() {
        window.paint_path(path, paint.background);
    }
    let mut border = PathBuilder::stroke(px(1.0));
    push_rounded_rect(&mut border, ox + border_rect.0, oy + border_rect.1, border_rect.2, border_rect.3, border_radius);
    if let Ok(path) = border.build() {
        window.paint_path(path, paint.border);
    }

    if paint.beam_length <= 0.0 || paint.beam_width <= 0.0 {
        return;
    }
    let inset = border_beam_inset(paint.beam_width);
    let (bw, bh) = (w - inset * 2.0, h - inset * 2.0);
    if bw <= 0.0 || bh <= 0.0 {
        return;
    }
    let radius = border_beam_radius(paint.corner_radius, bw, bh, inset);
    let border_length = border_beam_round_rect_length(bw, bh, radius);
    if border_length <= 0.0 {
        return;
    }
    let visible = border_beam_visible_length(paint.beam_length, border_length);

    for beam_index in 0..paint.beam_count {
        let segments = border_beam_segments(
            paint.progress,
            beam_index,
            paint.beam_count,
            border_length,
            visible,
            paint.direction,
        );
        for segment in segments {
            let color = border_beam_segment_color(paint.from, paint.to, segment.color_fraction);
            if color.a <= 0.0 {
                continue;
            }
            let start = border_beam_point_at(segment.start_distance, bw, bh, radius);
            let end = border_beam_point_at(segment.end_distance, bw, bh, radius);
            let mut b = PathBuilder::stroke(px(paint.beam_width as f32));
            b.move_to(point(px((ox + inset + start.0) as f32), px((oy + inset + start.1) as f32)));
            b.line_to(point(px((ox + inset + end.0) as f32), px((oy + inset + end.1) as f32)));
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 元素
// ---------------------------------------------------------------------------

/// 边框光束容器（`ExBorderBeam`，可包一个子元素）。
#[derive(gpui_kit::IntoElement)]
pub struct BorderBeam {
    id: ElementId,
    state: Entity<BorderBeamState>,
    width: f64,
    height: f64,
    child: Option<AnyElement>,
}

impl BorderBeam {
    /// 创建光束容器（缺省 sizeHint 320×180）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<BorderBeamState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            width: BORDER_BEAM_DEFAULT_SIZE_WIDTH,
            height: BORDER_BEAM_DEFAULT_SIZE_HEIGHT,
            child: None,
        }
    }

    /// 显式尺寸。
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// 内容子元素（居中叠放在光束框内）。
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.child = Some(child.into_any_element());
        self
    }
}

impl RenderOnce for BorderBeam {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_theme().color_type().is_dark();
        let paint =
            border_beam_paint_snapshot(self.state.read(cx), self.width, self.height, dark, &p);
        let id = self.id.clone();
        let a11y_id = a11y::id("border_beam", &id.to_string());
        div()
            .id(id)
            .a11y_role(a11y::Role::Group)
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_BORDER_BEAM))
            .relative()
            .w(px(self.width as f32))
            .h(px(self.height as f32))
            .flex_shrink_0()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _cx| {
                        let ox = f32::from(bounds.origin.x) as f64;
                        let oy = f32::from(bounds.origin.y) as f64;
                        paint_border_beam(window, ox, oy, &paint);
                    },
                )
                .absolute()
                .inset_0(),
            )
            .when_some(self.child, |el, child| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(child),
                )
            })
    }
}

/// 边框光束按钮（`ExBorderBeamButton`：同一光束绘制的按钮）。
#[derive(gpui_kit::IntoElement)]
pub struct BorderBeamButton {
    id: ElementId,
    state: Entity<BorderBeamState>,
    label: SharedString,
    width: f64,
    height: f64,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
}

impl BorderBeamButton {
    /// 创建按钮（最小 120×40）。
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        state: &Entity<BorderBeamState>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: label.into(),
            width: BORDER_BEAM_BUTTON_MIN_WIDTH,
            height: BORDER_BEAM_BUTTON_MIN_HEIGHT,
            on_click: None,
        }
    }

    /// 显式尺寸。
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// 点击回调。
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for BorderBeamButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_theme().color_type().is_dark();
        let text = p.q(ColorGroup::Normal, Role::Text).to_hsla();
        let paint =
            border_beam_paint_snapshot(self.state.read(cx), self.width, self.height, dark, &p);
        let id = self.id.clone();
        let a11y_id = a11y::id("border_beam_button", &id.to_string());
        let label = self.label.clone();
        div()
            .id(id)
            .a11y_role(a11y::Role::Button)
            .a11y_id(a11y_id)
            .a11y_label(label.clone())
            .relative()
            .w(px(self.width as f32))
            .h(px(self.height as f32))
            .flex_shrink_0()
            .when_some(self.on_click, |d, cb| d.on_click(move |e, w, cx| cb(e, w, cx)))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _cx| {
                        let ox = f32::from(bounds.origin.x) as f64;
                        let oy = f32::from(bounds.origin.y) as f64;
                        paint_border_beam(window, ox, oy, &paint);
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(text)
                    .child(label),
            )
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
    fn beam_inset_and_radius() {
        assert_eq!(border_beam_inset(2.0), 1.5);
        assert_eq!(border_beam_inset(10.0), 5.5);
        // 8 − 1.5 = 6.5，上限 min(100,50)/2 = 25。
        assert_eq!(border_beam_radius(8.0, 100.0, 50.0, 1.5), 6.5);
        assert_eq!(border_beam_radius(100.0, 40.0, 20.0, 1.5), 10.0);
        assert_eq!(border_beam_radius(0.0, 40.0, 20.0, 1.5), 0.0);
    }

    #[test]
    fn round_rect_length_matches_formula() {
        // r=0 → 2(w+h)。
        approx(border_beam_round_rect_length(100.0, 60.0, 0.0), 320.0, 1e-12);
        // r=10 → 2(80)+2(40)+20π。
        approx(
            border_beam_round_rect_length(100.0, 60.0, 10.0),
            160.0 + 80.0 + 20.0 * std::f64::consts::PI,
            1e-9,
        );
        // 半径钳到短边一半。
        approx(
            border_beam_round_rect_length(100.0, 60.0, 999.0),
            border_beam_round_rect_length(100.0, 60.0, 30.0),
            1e-12,
        );
    }

    #[test]
    fn point_at_walks_clockwise_from_top_left() {
        // r=10、100×60：起点 (10,0)。
        let start = border_beam_point_at(0.0, 100.0, 60.0, 10.0);
        approx(start.0, 10.0, 1e-12);
        approx(start.1, 0.0, 1e-12);
        // 上边走到 (90,0)。
        let top = border_beam_point_at(80.0, 100.0, 60.0, 10.0);
        approx(top.0, 90.0, 1e-9);
        approx(top.1, 0.0, 1e-9);
        // 右上角后到右边 (100,10)。
        let right = border_beam_point_at(80.0 + std::f64::consts::FRAC_PI_2 * 10.0, 100.0, 60.0, 10.0);
        approx(right.0, 100.0, 1e-9);
        approx(right.1, 10.0, 1e-9);
        // 一整圈回到起点。
        let total = border_beam_round_rect_length(100.0, 60.0, 10.0);
        let wrap = border_beam_point_at(total + 5.0, 100.0, 60.0, 10.0);
        let plain = border_beam_point_at(5.0, 100.0, 60.0, 10.0);
        approx(wrap.0, plain.0, 1e-9);
        approx(wrap.1, plain.1, 1e-9);
    }

    #[test]
    fn progress_step_wraps_both_directions() {
        approx(
            border_beam_progress_step(0.9, 600.0, 6000.0, BorderBeamDirection::Clockwise),
            0.0,
            1e-12,
        );
        approx(
            border_beam_progress_step(0.1, 600.0, 6000.0, BorderBeamDirection::CounterClockwise),
            0.0,
            1e-12,
        );
        approx(
            border_beam_progress_step(0.0, 100.0, 0.0, BorderBeamDirection::Clockwise),
            0.0,
            1e-12,
        );
    }

    #[test]
    fn visible_length_and_segments() {
        approx(border_beam_visible_length(60.0, 1000.0), 60.0, 1e-12);
        approx(border_beam_visible_length(2000.0, 1000.0), 950.0, 1e-12);
        // 60/2.5 = 24 段。
        assert_eq!(border_beam_segment_count(60.0), 24);
        // 极短 → 下限 12；极长 → 上限 160。
        assert_eq!(border_beam_segment_count(1.0), 12);
        assert_eq!(border_beam_segment_count(10000.0), 160);
    }

    #[test]
    fn segments_span_visible_beam_behind_head() {
        let segments = border_beam_segments(0.5, 0, 1, 1000.0, 100.0, BorderBeamDirection::Clockwise);
        assert_eq!(segments.len(), 40); // 100/2.5
        // 头部 = 500；尾段起点 = 400，末段终点 = 500。
        approx(segments[0].start_distance, 400.0, 1e-9);
        approx(segments[segments.len() - 1].end_distance, 500.0, 1e-9);
        // 逆时针：头部在前，尾段向头部方向收敛。
        let reverse = border_beam_segments(0.5, 0, 1, 1000.0, 100.0, BorderBeamDirection::CounterClockwise);
        approx(reverse[0].start_distance, 600.0, 1e-9);
        approx(reverse[reverse.len() - 1].end_distance, 500.0, 1e-9);
    }

    #[test]
    fn multiple_beams_are_evenly_spaced() {
        let a = border_beam_segments(0.0, 0, 4, 1000.0, 100.0, BorderBeamDirection::Clockwise);
        let b = border_beam_segments(0.0, 1, 4, 1000.0, 100.0, BorderBeamDirection::Clockwise);
        approx(b[0].start_distance - a[0].start_distance, 250.0, 1e-9);
    }

    #[test]
    fn segment_color_fades_tail() {
        let from = Hsla { h: 0.0, s: 0.0, l: 0.0, a: 1.0 };
        let to = Hsla { h: 0.0, s: 0.0, l: 1.0, a: 1.0 };
        let tail = border_beam_segment_color(from, to, 0.0);
        approx(tail.a as f64, 0.0, 1e-9);
        let quarter = border_beam_segment_color(from, to, 0.25);
        approx(quarter.a as f64, 1.0, 1e-9);
        let head = border_beam_segment_color(from, to, 1.0);
        approx(head.l as f64, 1.0, 1e-6);
        approx(head.a as f64, 1.0, 1e-9);
    }

    #[test]
    fn theme_derives_from_palette() {
        use theme::palette::standard_palette;
        use theme::ColorType;
        let p = standard_palette(ColorType::Light);
        let theme = BorderBeamTheme::from_palette(&p);
        assert_eq!(
            theme.background,
            p.q(ColorGroup::Normal, Role::Window).to_hsla()
        );
        assert_eq!(theme.border, p.q(ColorGroup::Normal, Role::Mid).to_hsla());
        assert_eq!(
            theme.start,
            p.q(ColorGroup::Normal, Role::Highlight).to_hsla()
        );
        // 头色 = 尾色提亮，亮暗两套调色板都随主题走。
        let dark_p = standard_palette(ColorType::Dark);
        let dark_theme = BorderBeamTheme::from_palette(&dark_p);
        assert_ne!(theme.background, dark_theme.background);
        assert_eq!(
            dark_theme.start,
            dark_p.q(ColorGroup::Normal, Role::Highlight).to_hsla()
        );
    }

    #[test]
    fn state_defaults_and_theme_selection() {
        let mut s = BorderBeamState::new();
        assert_eq!(s.beam_length, 60.0);
        assert_eq!(s.beam_width, 2.0);
        assert_eq!(s.corner_radius, 8.0);
        assert_eq!(s.animation_duration, 6000);
        assert_eq!(s.beam_count, 1);
        assert_eq!(s.direction, BorderBeamDirection::Clockwise);
        assert!(!s.is_running());
        // 缺省无显式配置 → 由调色板派生。
        assert_eq!(s.active_theme(false), None);
        assert_eq!(s.active_theme(true), None);
        let custom = BorderBeamTheme {
            background: Hsla { h: 0.1, s: 0.2, l: 0.3, a: 1.0 },
            border: Hsla { h: 0.2, s: 0.3, l: 0.4, a: 1.0 },
            start: Hsla { h: 0.3, s: 0.4, l: 0.5, a: 1.0 },
            end: Hsla { h: 0.4, s: 0.5, l: 0.6, a: 1.0 },
        };
        s.light_theme = Some(custom);
        assert_eq!(s.active_theme(false), Some(custom));
        assert_eq!(s.active_theme(true), None);
        s.theme_mode = BorderBeamThemeMode::Light;
        assert_eq!(s.active_theme(true), Some(custom));
    }
}
