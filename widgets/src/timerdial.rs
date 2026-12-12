//! 计时表盘 TimerDial（T28/B12）——FluentUI3Style `ExTimerDial` 的 GPUI 移植
//! （剩余时间 HH:MM:SS + 环形进度 + 运行中显示预计完成时刻胶囊）。
//!
//! 真值来源（FluentUIStyle master @ 616cb092，只读克隆
//! `~/.cache/FluentUIStyle-investigate/`）：
//! - **控件本体**（`ExWidgets/gauges/extimerdial.{h,cpp}`，全自绘文本层 +
//!   QProgressBar 环形样式——源码即真值，无探针）：四属性 remaining/
//!   total/running/finishTimeVisible（缺省 60000/60000/false/true）；
//!   sizeHint 260×260、minimumSizeHint 190×190；`setTime` 逐分支
//!   （remaining 钳 ≥0、total 钳 ≥1、逐字段差异检测）。
//! - **环体**（`fluentui3style.cpp drawProgressRing` ≈L5650 +
//!   CE_ProgressBarGroove/Contents 的 Ring 分发 ≈L6185/6236）：track =
//!   palette Mid α105（syncTrackPalette 三组全覆盖）整圆 SquareCap；
//!   前景弧自 12 点顺时针（Qt drawArc start 90°+ 负 span）、扫角 =
//!   360×fillPercentage、RoundCap、色 = accent（Highlight 管线）；禁用 =
//!   WINUI3Colors fillAccentDisabled（亮黑 α55/暗白 α40，
//!   percentToAlpha = qRound(pct×255/100)）。几何：diameter = min(w,h)
//!   （≤5 直接不画）、thickness = max(10, side×0.055)（syncRingThickness）
//!   钳 ≤ max(1, diameter−5)、环心线方 = diameter 方居中外缩
//!   thickness/2+2。**进度值 = 剩余/总量**（syncProgressValue：仅
//!   running || remaining<total 才显示，否则 0——空闲满值环为空），
//!   分辨率 10000（qRound(fraction×10000)）。
//! - **文本层**（paintEvent 逐式直译）：时间字号 =
//!   qBound(28, round(side×0.17), 48)、DemiBold、palette WindowText；
//!   文本盒 = 环心线方、AlignCenter；`formatDuration` = 秒**向上取整**
//!   的 `HH:MM:SS`（逐段 2 位补零，小时可 ≥24）。running &&
//!   finishTimeVisible 时文本上移 12px；胶囊 = 字形槽（RingerSilent
//!   0xE7ED）+ 两空格 + `HH:mm`（QTime::currentTime().addMSecs(remaining
//!   钳 i32::MAX)，跨午夜回绕），字号 12、尺寸 = advance+24 × 30、圆角
//!   15、中心 (w/2, h/2+42)、底色 = palette Button α210、字形/文本 =
//!   palette ButtonText。
//! - **倒计时引擎**（`Examples/Win11Clock timercard.{h,cpp}`——ExTimerDial
//!   本体无内部定时器，示例以 100ms 壁钟 QTimer 驱动并回写 setTime）：
//!   remaining = max(0, startedWith − elapsed)；开始时 remaining≤0 →
//!   重置为 total；暂停先推进到当前值；归零自动停（running=false）。
//!   gpui 侧把引擎并入 [`TimerDialState`]（tick 循环 = 静止收敛停机，
//!   carousel/audio_meter 同口径）。
//!
//! 简化在案（有意偏差/口径）：
//! - ExFontIcon 不移植（字体资产，项目范围排除）——RingerSilent 胶囊字形
//!   以 canvas 折线近似（bell + 斜杠，T13 chevron 同口径），字形槽宽
//!   按 12px 字号 em 宽 ≈12px 计。
//! - "Segoe UI Variable Display" 不存在 → 默认字体（T23/T25 口径）；
//!   Qt advance 与 crate 字形度量天然差，胶囊宽按实际 shape_line 度量。
//! - 信号不建模为回调——remainingMillisecondsChanged/totalMilliseconds
//!   Changed/runningChanged/finishTimeVisibleChanged 经 Entity observe。
//! - 禁用调色按组查询（qwidget.cpp:4348 setEnabled(false) → palette
//!   CurrentColorGroup 切 Disabled，paintEvent 的 palette().color()
//!   即 Disabled 组真值）；胶囊/时间文本随组、环 disabled = 字面
//!   fillAccentDisabled。禁用不阻断引擎（Qt enabled 与计时无关）。
//! - QTime::addMSecs 负毫秒（回退昨日）分支不建模（remaining 恒 ≥0）。
//! - reduce_motion 不适用：倒计时是数据呈现非 UI 过渡（静止不耗帧由
//!   tick 循环停机保证）。

use std::time::{Duration, Instant};

use chrono::NaiveTime;

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, ElementId, Entity, FontWeight, Hsla, PathBuilder, Pixels, RenderOnce,
    SharedString, TextRun, Window, canvas, div, font, hsla, px, point, size,
};

use theme::ActiveDtkTheme as _;
use theme::color::DtkColor;
use theme::font::DtkThemeFontExt as _;
use theme::palette::{ColorGroup, Role};

use crate::a11y::{self, A11yExt as _};

// ---------------------------------------------------------------------------
// 常量（extimerdial.cpp / drawProgressRing 字面值；纯常量即单测锚点）
// ---------------------------------------------------------------------------

/// 进度分辨率（`ProgressResolution`）。
pub const TIMERDIAL_PROGRESS_RESOLUTION: f64 = 10000.0;
/// 轨道 α（`TrackAlpha` 105，syncTrackPalette 覆写 Mid）。
pub const TIMERDIAL_TRACK_ALPHA: f64 = 105.0 / 255.0;
/// 缺省剩余/总量（60s）。
pub const TIMERDIAL_DEFAULT_MS: i64 = 60 * 1000;
/// sizeHint（260×260）。
pub const TIMERDIAL_SIZE: f64 = 260.0;
/// minimumSizeHint（190×190）。
pub const TIMERDIAL_MIN_SIZE: f64 = 190.0;
/// 环最细厚度（syncRingThickness `qMax(10.0, side*0.055)`）。
pub const TIMERDIAL_RING_THICKNESS_MIN: f64 = 10.0;
/// 环厚度比率（`side * 0.055`）。
pub const TIMERDIAL_RING_THICKNESS_RATIO: f64 = 0.055;
/// 环外缩（`outerInset = thickness/2 + 2` 的 +2）。
pub const TIMERDIAL_RING_INSET: f64 = 2.0;
/// 时间文本上移量（`textRect.translate(0, -12)`）。
pub const TIMERDIAL_TEXT_LIFT: f64 = 12.0;
/// 时间字号下限（`qBound(28, …)`）。
pub const TIMERDIAL_TIME_FONT_MIN: f64 = 28.0;
/// 时间字号上限。
pub const TIMERDIAL_TIME_FONT_MAX: f64 = 48.0;
/// 时间字号比率（`side * 0.17`）。
pub const TIMERDIAL_TIME_FONT_RATIO: f64 = 0.17;
/// 胶囊字号（12px）。
pub const TIMERDIAL_PILL_FONT_SIZE: f64 = 12.0;
/// 胶囊高度（30）。
pub const TIMERDIAL_PILL_HEIGHT: f64 = 30.0;
/// 胶囊圆角（15 = 高/2）。
pub const TIMERDIAL_PILL_RADIUS: f64 = 15.0;
/// 胶囊左右补白（advance+24）。
pub const TIMERDIAL_PILL_PADDING: f64 = 24.0;
/// 胶囊中心纵向偏移（`moveCenter(w/2, h/2 + 42)`）。
pub const TIMERDIAL_PILL_CENTER_OFFSET_Y: f64 = 42.0;
/// 胶囊字形槽宽（RingerSilent 12px 字号 em 宽近似；ExFontIcon 不移植）。
pub const TIMERDIAL_PILL_ICON_ADVANCE: f64 = 12.0;
/// 胶囊底 α（`pillColor.setAlpha(210)`）。
pub const TIMERDIAL_PILL_ALPHA: f64 = 210.0 / 255.0;
/// 倒计时节拍（TimerCard QTimer 100ms）。
pub const TIMERDIAL_TICK_MS: u64 = 100;

// ---------------------------------------------------------------------------
// 纯函数（绘制/格式真值，单测锚点）
// ---------------------------------------------------------------------------

/// `formatDuration`：秒**向上取整**的 `HH:MM:SS`（逐段 2 位补零、小时可
/// ≥24；负值按 0）。
pub fn timerdial_format_duration(milliseconds: i64) -> String {
    let safe = milliseconds.max(0);
    let total_seconds = safe / 1000 + i64::from(safe % 1000 != 0);
    let hours = total_seconds / 3600;
    let minutes = (total_seconds / 60) % 60;
    let seconds = total_seconds % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}

/// `setTime` 钳制：remaining ≥0。
pub fn timerdial_clamp_remaining(milliseconds: i64) -> i64 {
    milliseconds.max(0)
}

/// `setTime` 钳制：total ≥1。
pub fn timerdial_clamp_total(milliseconds: i64) -> i64 {
    milliseconds.max(1)
}

/// `syncProgressValue`：是否显示环（`running || remaining < total`）。
pub fn timerdial_show_progress(running: bool, remaining_ms: i64, total_ms: i64) -> bool {
    running || remaining_ms < total_ms
}

/// 环填充比例（`qRound(fraction × 10000) / 10000`，钳 [0,1]；不显示 → 0）。
pub fn timerdial_ring_fraction(running: bool, remaining_ms: i64, total_ms: i64) -> f64 {
    if !timerdial_show_progress(running, remaining_ms, total_ms) {
        return 0.0;
    }
    let fraction = ((remaining_ms as f64) / (total_ms.max(1) as f64)).clamp(0.0, 1.0);
    (fraction * TIMERDIAL_PROGRESS_RESOLUTION).round() / TIMERDIAL_PROGRESS_RESOLUTION
}

/// 环厚度（syncRingThickness：`max(10, side×0.055)`；上限钳在几何函数里）。
pub fn timerdial_ring_thickness(side: f64) -> f64 {
    (side * TIMERDIAL_RING_THICKNESS_RATIO).max(TIMERDIAL_RING_THICKNESS_MIN)
}

/// `drawProgressRing` 环几何：返回 `(cx, cy, 中心线半径, 生效厚度)`；
/// diameter ≤5 或收缩后非正 → None（整环不画）。
pub fn timerdial_ring_geometry(
    w: f64,
    h: f64,
    requested_thickness: f64,
) -> Option<(f64, f64, f64, f64)> {
    let diameter = w.min(h);
    if diameter <= 5.0 {
        return None;
    }
    let max_thickness = (diameter - 5.0).max(1.0);
    let thickness = requested_thickness.max(1.0).min(max_thickness);
    let side = diameter - thickness - 2.0 * TIMERDIAL_RING_INSET;
    if side <= 0.0 {
        return None;
    }
    Some((w / 2.0, h / 2.0, side / 2.0, thickness))
}

/// 时间字号（`qBound(28, round(side×0.17), 48)`）。
pub fn timerdial_time_font_size(side: f64) -> f64 {
    (side * TIMERDIAL_TIME_FONT_RATIO).round().clamp(
        TIMERDIAL_TIME_FONT_MIN,
        TIMERDIAL_TIME_FONT_MAX,
    )
}

/// 预计完成时刻 `HH:mm`（`QTime::currentTime().addMSecs(remaining)`：
/// 跨午夜回绕；remaining 钳 i32::MAX——addMSecs(int) 字面）。
pub fn timerdial_finish_hhmm(now: NaiveTime, remaining_ms: i64) -> String {
    let clamped = remaining_ms.clamp(0, i32::MAX as i64);
    let (time, _) = now.overflowing_add_signed(chrono::TimeDelta::milliseconds(clamped));
    time.format("%H:%M").to_string()
}

/// 胶囊宽（= 图形槽 + 前导双空格 advance + `HH:mm` advance + 24）。
pub fn timerdial_pill_width(icon_advance: f64, gap_advance: f64, text_advance: f64) -> f64 {
    icon_advance + gap_advance + text_advance + TIMERDIAL_PILL_PADDING
}

// ---------------------------------------------------------------------------
// 状态实体（显示四属性 + TimerCard 倒计时引擎）
// ---------------------------------------------------------------------------

/// 计时表盘状态（ExTimerDial 四属性 + 示例 TimerCard 的倒计时引擎）。
///
/// Qt 侧引擎在调用方（示例 100ms 壁钟 QTimer 回写 setTime）；这里并入
/// 状态实体（[`TimerDialState::set_running`] 即 TimerCard::toggleRunning
/// 语义），tick 循环按需启停——静止不耗帧。
pub struct TimerDialState {
    /// 剩余毫秒（`remainingMilliseconds`，钳 ≥0；缺省 60000）。
    pub remaining_ms: i64,
    /// 总量毫秒（`totalMilliseconds`，钳 ≥1；缺省 60000）。
    pub total_ms: i64,
    /// 是否计时中（`running`，缺省 false）。
    pub running: bool,
    /// 运行中是否显示预计完成胶囊（`finishTimeVisible`，缺省 true）。
    pub finish_time_visible: bool,
    /// 引擎基线（本次起跑时的剩余值；TimerCard `m_startedWithRemaining`）。
    pub(crate) started_with_ms: i64,
    /// 引擎起跑时刻（`m_elapsedTimer.restart()` 的 Instant 对应物）。
    pub(crate) started_at: Option<Instant>,
    pub(crate) tick_running: bool,
    pub(crate) tick_epoch: u64,
}

impl TimerDialState {
    pub fn new() -> Self {
        Self {
            remaining_ms: TIMERDIAL_DEFAULT_MS,
            total_ms: TIMERDIAL_DEFAULT_MS,
            running: false,
            finish_time_visible: true,
            started_with_ms: TIMERDIAL_DEFAULT_MS,
            started_at: None,
            tick_running: false,
            tick_epoch: 0,
        }
    }

    /// `setTime`（逐字段差异检测 + 引擎桥接）。
    ///
    /// 引擎桥接（TimerCard 语义，见模块差异区）：false→true 按起跑处理
    /// （remaining≤0 先重置为 total）；运行中外部改 remaining → 以新值
    /// 重定基线（Qt 侧调用方先停再改再开的合成）；true→false 先推进到
    /// 当前值再停（toggleRunning 的 updateRemainingTime() 语义）。
    pub fn set_time(
        &mut self,
        remaining_ms: i64,
        total_ms: i64,
        running: bool,
        cx: &mut Context<Self>,
    ) {
        let new_remaining = timerdial_clamp_remaining(remaining_ms);
        let new_total = timerdial_clamp_total(total_ms);
        let remaining_changed = self.remaining_ms != new_remaining;
        let total_changed = self.total_ms != new_total;
        let state_changed = self.running != running;
        if !remaining_changed && !total_changed && !state_changed {
            return;
        }

        self.remaining_ms = new_remaining;
        self.total_ms = new_total;
        let was_running = self.running;
        self.running = running;

        if running {
            if !was_running {
                // TimerCard::toggleRunning：归零后再开 → 重置为总量。
                if self.remaining_ms <= 0 {
                    self.remaining_ms = self.total_ms;
                }
            }
            self.started_with_ms = self.remaining_ms;
            self.started_at = Some(Instant::now());
        } else {
            if was_running {
                // 暂停先推进（updateRemainingTime）。
                self.advance_now();
            }
            self.started_at = None;
        }
        self.ensure_tick(cx);
        cx.notify();
    }

    /// `setRemainingMilliseconds`。
    pub fn set_remaining_ms(&mut self, milliseconds: i64, cx: &mut Context<Self>) {
        let total = self.total_ms;
        let running = self.running;
        self.set_time(milliseconds, total, running, cx);
    }

    /// `setTotalMilliseconds`。
    pub fn set_total_ms(&mut self, milliseconds: i64, cx: &mut Context<Self>) {
        let remaining = self.remaining_ms;
        let running = self.running;
        self.set_time(remaining, milliseconds, running, cx);
    }

    /// `setRunning`（起跑/暂停 + 引擎桥接语义）。
    pub fn set_running(&mut self, running: bool, cx: &mut Context<Self>) {
        let remaining = self.remaining_ms;
        let total = self.total_ms;
        self.set_time(remaining, total, running, cx);
    }

    /// `setFinishTimeVisible`（同值早退）。
    pub fn set_finish_time_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.finish_time_visible == visible {
            return;
        }
        self.finish_time_visible = visible;
        cx.notify();
    }

    /// TimerCard::resetTimer：停表 + 剩余重置为总量。
    pub fn reset_timer(&mut self, cx: &mut Context<Self>) {
        self.running = false;
        self.started_at = None;
        self.remaining_ms = self.total_ms;
        self.ensure_tick(cx);
        cx.notify();
    }

    /// 引擎推进（TimerCard::updateRemainingTime）：
    /// remaining = max(0, 基线 − 已历)；归零自动停。
    fn advance_now(&mut self) {
        if let Some(started_at) = self.started_at {
            let elapsed_ms = started_at.elapsed().as_millis() as i64;
            self.remaining_ms = (self.started_with_ms - elapsed_ms).max(0);
        }
    }

    /// tick 循环活性（「将有工作」= running；T26 教训口径）。
    fn tick_should_poll(&self) -> bool {
        self.running
    }

    /// 后台节拍（TimerCard 100ms QTimer）：推进 + 归零自动停；无工作停机。
    fn ensure_tick(&mut self, cx: &mut Context<Self>) {
        let should_run = self.tick_should_poll();
        if should_run && !self.tick_running {
            self.tick_running = true;
            self.tick_epoch = self.tick_epoch.wrapping_add(1);
            let epoch = self.tick_epoch;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(TIMERDIAL_TICK_MS))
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
        if self.running {
            self.advance_now();
            if self.remaining_ms == 0 {
                // TimerCard：归零自动停（runningStateChanged 经 observe）。
                self.running = false;
                self.started_at = None;
            }
            cx.notify();
        }
        self.ensure_tick(cx);
    }
}

// ---------------------------------------------------------------------------
// 元素
// ---------------------------------------------------------------------------

/// 计时表盘（ExTimerDial 呈现层）：环形进度（剩余/总量）+ 中心
/// HH:MM:SS + 运行中预计完成胶囊；多实例可共享同一状态实体（只读）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct TimerDial {
    id: ElementId,
    state: Entity<TimerDialState>,
    width: Option<f64>,
    height: Option<f64>,
    disabled: bool,
}

impl TimerDial {
    pub fn new(id: impl Into<ElementId>, state: &Entity<TimerDialState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            width: None,
            height: None,
            disabled: false,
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

    /// 禁用组调色（QWidget enabled 语义：palette CurrentColorGroup 切
    /// Disabled——qwidget.cpp:4348；不阻断引擎，只影响颜色）。
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// 胶囊字形槽宽 = 图形槽 + 前导双空格 advance + `HH:mm` advance 的度量。
fn measure_pill_text(window: &mut Window, text: &str, family: &str) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let run = TextRun {
        len: text.len(),
        font: font(family),
        color: hsla(0.0, 0.0, 0.0, 1.0),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from(text.to_owned()),
        px(TIMERDIAL_PILL_FONT_SIZE as f32),
        &[run],
        None,
    );
    f64::from(line.width())
}

/// WINUI3Colors `fillAccentDisabled`（percentToAlpha = qRound(pct×255/100)）：
/// 亮 = 黑 α55、暗 = 白 α40。
fn timerdial_fill_accent_disabled(dark: bool) -> DtkColor {
    if dark {
        DtkColor::from_rgba8(0xFF, 0xFF, 0xFF, 40)
    } else {
        DtkColor::from_rgba8(0x00, 0x00, 0x00, 55)
    }
}

/// 画布快照（T24 判例：动画/绘制闭包零 cx 依赖）。
struct RingPaint {
    cx: f64,
    cy: f64,
    radius: f64,
    thickness: f64,
    fraction: f64,
    track: Hsla,
    fill: Hsla,
}

/// 把一段圆弧追加到路径（progress.rs push_ellipse_arc 圆形版；正扫角 =
/// 屏幕坐标顺时针，≤180° 分段——满圈也能画）。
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
    let start = point(
        px((cx + r * a0.cos()) as f32),
        px((cy + r * a0.sin()) as f32),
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
            px((cx + r * next.cos()) as f32),
            px((cy + r * next.sin()) as f32),
        );
        b.arc_to(point(px(r as f32), px(r as f32)), px(0.), false, step > 0.0, end);
        a = next;
        remaining -= step;
    }
}

/// 一段环带（中心线半径 r、宽 thickness）：外弧 → 终端 RoundCap 半圆 →
/// 内弧回 → 起端 RoundCap 半圆 → 闭合（drawProgressRing 的 QPen
/// RoundCap 等价路径）；|sweep| ≥ 360−ε 时为整圆环（无帽）。
#[allow(clippy::too_many_arguments)]
fn push_ring_band(
    b: &mut PathBuilder,
    cx: f64,
    cy: f64,
    r: f64,
    thickness: f64,
    start_deg: f64,
    sweep_deg: f64,
) {
    if r <= 0.0 || thickness <= 0.0 {
        return;
    }
    let half = thickness / 2.0;
    let r_outer = r + half;
    let r_inner = (r - half).max(0.0);
    let sweep = sweep_deg.clamp(-360.0, 360.0);
    if sweep.abs() < 1e-6 {
        return;
    }
    let at = |deg: f64, radius: f64| {
        let a = deg.to_radians();
        (cx + radius * a.cos(), cy + radius * a.sin())
    };
    if sweep.abs() >= 360.0 - 1e-6 {
        // 整圆环：外圈/内圈各为独立闭合子路径（gpui-fast fill 缺省
        // EvenOdd，重叠区成孔——T24 判例）；内圈若从外圈终点续画，
        // SVG 弧半径不足会被放大吞掉对侧环带（实机抓出）。
        push_arc(b, cx, cy, r_outer, 0.0, 360.0, true);
        b.close();
        push_arc(b, cx, cy, r_inner, 0.0, 360.0, true);
        b.close();
        return;
    }
    let end_deg = start_deg + sweep;
    // 外弧（顺扫）。
    push_arc(b, cx, cy, r_outer, start_deg, sweep, true);
    // 终端圆帽：中心线端点为圆心、半径 half，自外点经前向鼓包到内点。
    // 必须续在同一子路径上（move_first=false）：move_to 开新子路径会被
    // EvenOdd 填充与环带重叠区相消，顶部出现白色楔形缺口（实机抓出，
    // multiprogress T30 同款修法）。
    let dir = sweep.signum();
    let (ecx, ecy) = at(end_deg, r);
    push_arc(b, ecx, ecy, half, end_deg, 180.0 * dir, false);
    // 内弧（逆扫回起点）。
    push_arc(b, cx, cy, r_inner, end_deg, -sweep, false);
    // 起端圆帽：自内点经后向鼓包回到外点（φ0+180 → φ0+360）。
    let (scx, scy) = at(start_deg, r);
    push_arc(b, scx, scy, half, start_deg + 180.0, 180.0 * dir, false);
    b.close();
}

fn paint_ring(window: &mut Window, bounds: Bounds<Pixels>, paint: &RingPaint) {
    let ox = f32::from(bounds.origin.x) as f64;
    let oy = f32::from(bounds.origin.y) as f64;
    let cx = ox + paint.cx;
    let cy = oy + paint.cy;
    // 轨道：整圆（palette Mid α105，SquareCap 对整圆无视觉差）。
    let mut track = PathBuilder::fill();
    push_ring_band(
        &mut track,
        cx,
        cy,
        paint.radius,
        paint.thickness,
        -90.0,
        360.0,
    );
    if let Ok(path) = track.build() {
        window.paint_path(path, paint.track);
    }
    // 前景：12 点起顺时针扫 fraction×360（Qt drawArc start 90°+ 负 span）。
    let sweep = 360.0 * paint.fraction;
    if sweep > 1e-6 {
        let mut fill = PathBuilder::fill();
        push_ring_band(&mut fill, cx, cy, paint.radius, paint.thickness, -90.0, sweep);
        if let Ok(path) = fill.build() {
            window.paint_path(path, paint.fill);
        }
    }
}

/// RingerSilent（0xE7ED）canvas 近似：钟形 + 底线 + 铃锤 + 斜杠
/// （ExFontIcon 字体资产不移植，T13 chevron 同口径的 honest 近似）。
fn paint_ringer_silent(window: &mut Window, bounds: Bounds<Pixels>, color: Hsla) {
    let ox = f32::from(bounds.origin.x) as f64;
    let oy = f32::from(bounds.origin.y) as f64;
    // 钟身圆顶（带状弧，180°→360° 经顶点）。
    let mut dome = PathBuilder::fill();
    push_ring_band(&mut dome, ox + 6.0, oy + 5.2, 2.9, 1.1, 180.0, 180.0);
    if let Ok(path) = dome.build() {
        window.paint_path(path, color);
    }
    // 底沿横线。
    window.paint_quad(gpui_kit::quad(
        Bounds::new(
            point(px((ox + 1.8) as f32), px((oy + 7.5) as f32)),
            size(px(8.4 as f32), px(1.1 as f32)),
        ),
        gpui_kit::Corners::all(px(0.55)),
        color,
        gpui_kit::Edges::all(px(0.0)),
        Hsla::default(),
        gpui_kit::BorderStyle::default(),
    ));
    // 铃锤小圆。
    let mut clapper = PathBuilder::fill();
    push_ring_band(&mut clapper, ox + 6.0, oy + 9.55, 0.55, 0.9, -90.0, 360.0);
    if let Ok(path) = clapper.build() {
        window.paint_path(path, color);
    }
    // 斜杠（左上→右下，宽 ~1.1 的四边形）。
    let (ax, ay, bx, by): (f64, f64, f64, f64) = (2.1, 1.3, 10.1, 9.9);
    let (dx, dy) = (bx - ax, by - ay);
    let len = (dx * dx + dy * dy).sqrt();
    let (nx, ny) = (-dy / len * 0.55, dx / len * 0.55);
    let mut slash = PathBuilder::fill();
    slash.move_to(point(px((ox + ax + nx) as f32), px((oy + ay + ny) as f32)));
    slash.line_to(point(px((ox + ax - nx) as f32), px((oy + ay - ny) as f32)));
    slash.line_to(point(px((ox + bx - nx) as f32), px((oy + by - ny) as f32)));
    slash.line_to(point(px((ox + bx + nx) as f32), px((oy + by + ny) as f32)));
    slash.close();
    if let Ok(path) = slash.build() {
        window.paint_path(path, color);
    }
}

impl RenderOnce for TimerDial {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_theme().color_type().is_dark();
        let family = cx.dtk_font().effective_family().to_string();
        let st = self.state.read(cx);

        // 快照（Entity 借用在此结束）。
        let (remaining_ms, total_ms, running, finish_visible) = (
            st.remaining_ms,
            st.total_ms,
            st.running,
            st.finish_time_visible,
        );

        let w = self.width.unwrap_or(TIMERDIAL_SIZE);
        let h = self.height.unwrap_or(TIMERDIAL_SIZE);
        let group = if self.disabled {
            ColorGroup::Disabled
        } else {
            ColorGroup::Normal
        };

        // —— 环（drawProgressRing + syncProgressValue/syncRingThickness）——
        let side = w.min(h);
        let thickness = timerdial_ring_thickness(side);
        let ring = timerdial_ring_geometry(w, h, thickness);
        let fraction = timerdial_ring_fraction(running, remaining_ms, total_ms);
        let track_dtk = p.q(group, Role::Mid);
        let track = DtkColor {
            r: track_dtk.r,
            g: track_dtk.g,
            b: track_dtk.b,
            a: TIMERDIAL_TRACK_ALPHA,
        };
        let fill = if self.disabled {
            timerdial_fill_accent_disabled(dark)
        } else {
            p.q(group, Role::Highlight)
        };
        let paint = ring.map(|(rcx, rcy, radius, th)| RingPaint {
            cx: rcx,
            cy: rcy,
            radius,
            thickness: th,
            fraction,
            track: track.to_hsla(),
            fill: fill.to_hsla(),
        });

        // —— 文本层（paintEvent）——
        let time_text = timerdial_format_duration(remaining_ms);
        let time_font_size = timerdial_time_font_size(side);
        let time_color = p.q(group, Role::WindowText).to_hsla();
        let pill_visible = running && finish_visible;
        let text_color = time_color;

        // —— 预计完成胶囊（字形槽 + 双空格 + HH:mm；宽度按度量）——
        let pill = if pill_visible {
            let hhmm = timerdial_finish_hhmm(chrono::Local::now().time(), remaining_ms);
            let gap_advance = measure_pill_text(window, "  ", &family);
            let text_advance = measure_pill_text(window, &hhmm, &family);
            let pill_w = timerdial_pill_width(
                TIMERDIAL_PILL_ICON_ADVANCE,
                gap_advance,
                text_advance,
            );
            let button_dtk = p.q(group, Role::Button);
            let pill_bg = DtkColor {
                r: button_dtk.r,
                g: button_dtk.g,
                b: button_dtk.b,
                a: TIMERDIAL_PILL_ALPHA,
            };
            let pill_text_color = p.q(group, Role::ButtonText).to_hsla();
            // 中心 (w/2, h/2+42) → 左上角。
            let left = w / 2.0 - pill_w / 2.0;
            let top = h / 2.0 + TIMERDIAL_PILL_CENTER_OFFSET_Y - TIMERDIAL_PILL_HEIGHT / 2.0;
            let hhmm_clone = hhmm.clone();
            Some(
                div()
                    .absolute()
                    .left(px(left as f32))
                    .top(px(top as f32))
                    .w(px(pill_w as f32))
                    .h(px(TIMERDIAL_PILL_HEIGHT as f32))
                    .rounded(px(TIMERDIAL_PILL_RADIUS as f32))
                    .bg(pill_bg.to_hsla())
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .child(
                        canvas(
                            move |_, _, _| (),
                            move |bounds, _, window, _| {
                                paint_ringer_silent(window, bounds, pill_text_color)
                            },
                        )
                        .w(px(TIMERDIAL_PILL_ICON_ADVANCE as f32))
                        .h(px(TIMERDIAL_PILL_ICON_ADVANCE as f32))
                        .flex_shrink_0(),
                    )
                    // 前导双空格（drawText "%1  %2" 的字面间距）。
                    .child(div().w(px(gap_advance as f32)).flex_shrink_0())
                    .child(
                        div()
                            .text_size(px(TIMERDIAL_PILL_FONT_SIZE as f32))
                            .text_color(pill_text_color)
                            .child(hhmm_clone),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };

        let id = self.id.clone();
        let a11y_id = a11y::id("timer_dial", &id.to_string());

        let mut base = div()
            .id(id)
            .a11y_role(a11y::Role::Timer)
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_TIMER_DIAL))
            .relative()
            .w(px(w as f32))
            .h(px(h as f32))
            .flex_shrink_0();

        if let Some(paint) = paint {
            base = base.child(
                canvas(
                    move |_, _, _| (),
                    move |bounds, _, window, _| paint_ring(window, bounds, &paint),
                )
                .absolute()
                .inset_0(),
            );
        }

        // 时间文本：AlignCenter 于环心线方（盒中心 = 控件中心）；胶囊可见
        // 时 translate(0,−12) → 居中盒底部补 2×lift 的 padding 等价平移。
        let mut text_layer = div().absolute().inset_0().flex().flex_col();
        text_layer = text_layer.items_center().justify_center();
        if pill_visible {
            text_layer = text_layer.pb(px((TIMERDIAL_TEXT_LIFT * 2.0) as f32));
        }
        base = base.child(
            text_layer.child(
                div()
                    .text_size(px(time_font_size as f32))
                    .font_weight(FontWeight::SEMIBOLD) // QFont::DemiBold
                    .text_color(text_color)
                    .child(time_text),
            ),
        );

        if let Some(pill) = pill {
            base = base.child(pill);
        }

        base.into_any_element()
    }
}

// ---------------------------------------------------------------------------
// 测试（纯函数锚点；状态机经 set_time 桥接语义在 gallery 冒烟）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timerdial_defaults_match_cpp_widget() {
        let s = TimerDialState::new();
        assert_eq!(s.remaining_ms, TIMERDIAL_DEFAULT_MS);
        assert_eq!(s.total_ms, TIMERDIAL_DEFAULT_MS);
        assert_eq!(TIMERDIAL_DEFAULT_MS, 60 * 1000);
        assert!(!s.running);
        assert!(s.finish_time_visible);
        assert_eq!(TIMERDIAL_SIZE, 260.0);
        assert_eq!(TIMERDIAL_MIN_SIZE, 190.0);
        assert_eq!(TIMERDIAL_TRACK_ALPHA, 105.0 / 255.0);
        assert_eq!(TIMERDIAL_PROGRESS_RESOLUTION, 10000.0);
        assert_eq!(TIMERDIAL_TICK_MS, 100);
    }

    #[test]
    fn timerdial_set_time_clamps_match_settime() {
        // remaining ≥0、total ≥1。
        assert_eq!(timerdial_clamp_remaining(-1), 0);
        assert_eq!(timerdial_clamp_remaining(0), 0);
        assert_eq!(timerdial_clamp_remaining(5_000), 5_000);
        assert_eq!(timerdial_clamp_total(0), 1);
        assert_eq!(timerdial_clamp_total(-100), 1);
        assert_eq!(timerdial_clamp_total(90_000), 90_000);
    }

    #[test]
    fn timerdial_format_duration_ceils_and_pads() {
        // 秒向上取整 + 逐段 2 位补零；负值按 0；小时可 ≥24。
        assert_eq!(timerdial_format_duration(0), "00:00:00");
        assert_eq!(timerdial_format_duration(-5), "00:00:00");
        assert_eq!(timerdial_format_duration(1), "00:00:01");
        assert_eq!(timerdial_format_duration(999), "00:00:01");
        assert_eq!(timerdial_format_duration(1000), "00:00:01");
        assert_eq!(timerdial_format_duration(59_999), "00:01:00");
        assert_eq!(timerdial_format_duration(60_000), "00:01:00");
        assert_eq!(timerdial_format_duration(3_599_999), "01:00:00");
        assert_eq!(timerdial_format_duration(3_600_000), "01:00:00");
        assert_eq!(timerdial_format_duration(3_661_000), "01:01:01");
        assert_eq!(timerdial_format_duration(86_400_000), "24:00:00");
        assert_eq!(timerdial_format_duration(90_061_000), "25:01:01");
    }

    #[test]
    fn timerdial_ring_fraction_matches_sync_progress_value() {
        // 空闲满值（未跑过）→ 环为空；running 恒显示；比例 = 剩余/总量。
        assert_eq!(timerdial_ring_fraction(false, 60_000, 60_000), 0.0);
        assert_eq!(timerdial_ring_fraction(true, 60_000, 60_000), 1.0);
        assert_eq!(timerdial_ring_fraction(false, 30_000, 60_000), 0.5);
        assert_eq!(timerdial_ring_fraction(true, 45_000, 60_000), 0.75);
        // 超总量钳 1；1/10000 分辨率量化。
        assert_eq!(timerdial_ring_fraction(true, 70_000, 60_000), 1.0);
        assert_eq!(timerdial_ring_fraction(false, 0, 60_000), 0.0);
        assert_eq!(timerdial_ring_fraction(false, 9_999, 10_000), 0.9999);
        assert_eq!(timerdial_ring_fraction(false, 15_000, 60_000), 0.25);
    }

    #[test]
    fn timerdial_ring_geometry_matches_draw_progress_ring() {
        // 260 表盘：thickness = 14.3、环心线半径 = (260−14.3−4)/2。
        let side = timerdial_ring_thickness(260.0);
        assert!((side - 14.3).abs() < 1e-9);
        let (cx, cy, r, th) = timerdial_ring_geometry(260.0, 260.0, side).unwrap();
        assert_eq!((cx, cy), (130.0, 130.0));
        assert!((th - 14.3).abs() < 1e-9);
        assert!((r - (260.0 - 14.3 - 4.0) / 2.0).abs() < 1e-9);
        // 190 最小：thickness = 10.45。
        let side = timerdial_ring_thickness(190.0);
        assert!((side - 10.45).abs() < 1e-9);
        // 小盘钳上限 max(1, diameter−5)：12px 表盘 thickness=10 → 7。
        let (_, _, r, th) = timerdial_ring_geometry(12.0, 12.0, 10.0).unwrap();
        assert_eq!(th, 7.0);
        assert!((r - 0.5).abs() < 1e-9);
        // diameter ≤5 → 不画；6px 盘 thickness 钳 1 → side=1 的合法微环。
        assert!(timerdial_ring_geometry(5.0, 5.0, 10.0).is_none());
        let (cx, cy, r, th) = timerdial_ring_geometry(6.0, 6.0, 10.0).unwrap();
        assert_eq!((cx, cy), (3.0, 3.0));
        assert_eq!((r, th), (0.5, 1.0));
        // 非方形：diameter 取 min 边、中心取各自半宽。
        let (cx, cy, _, _) = timerdial_ring_geometry(300.0, 260.0, 14.3).unwrap();
        assert_eq!((cx, cy), (150.0, 130.0));
    }

    #[test]
    fn timerdial_time_font_size_bounds() {
        // qBound(28, round(side×0.17), 48)。
        assert_eq!(timerdial_time_font_size(100.0), 28.0);
        assert_eq!(timerdial_time_font_size(190.0), 32.0);
        assert_eq!(timerdial_time_font_size(260.0), 44.0);
        assert_eq!(timerdial_time_font_size(282.0), 48.0);
        assert_eq!(timerdial_time_font_size(400.0), 48.0);
    }

    #[test]
    fn timerdial_finish_hhmm_wraps_midnight() {
        // QTime::addMSecs 跨午夜回绕；HH:mm 截断秒。
        let now = NaiveTime::from_hms_opt(23, 59, 30).unwrap();
        assert_eq!(timerdial_finish_hhmm(now, 120_000), "00:01");
        let now = NaiveTime::from_hms_opt(10, 30, 45).unwrap();
        assert_eq!(timerdial_finish_hhmm(now, 0), "10:30");
        let now = NaiveTime::from_hms_opt(0, 0, 0).unwrap();
        assert_eq!(timerdial_finish_hhmm(now, 30 * 60 * 1000), "00:30");
        // i32::MAX 钳不 panic（约 24.8 天 → 同位回绕合法值）。
        let _ = timerdial_finish_hhmm(now, i64::MAX);
    }

    #[test]
    fn timerdial_pill_layout_constants() {
        // 胶囊宽 = 槽 + 空隙 + 文本 + 24；高 30 圆角 15；中心 +42、文本升 12。
        let w = timerdial_pill_width(12.0, 6.0, 34.0);
        assert!((w - (12.0 + 6.0 + 34.0 + 24.0)).abs() < 1e-9);
        assert_eq!(TIMERDIAL_PILL_HEIGHT, 30.0);
        assert_eq!(TIMERDIAL_PILL_RADIUS, 15.0);
        assert_eq!(TIMERDIAL_PILL_CENTER_OFFSET_Y, 42.0);
        assert_eq!(TIMERDIAL_TEXT_LIFT, 12.0);
        assert_eq!(TIMERDIAL_PILL_PADDING, 24.0);
        // 胶囊顶 = h/2 + 42 − 15 = 157（260 表盘）。
        let top = 260.0 / 2.0 + TIMERDIAL_PILL_CENTER_OFFSET_Y - TIMERDIAL_PILL_HEIGHT / 2.0;
        assert!((top - 157.0).abs() < 1e-9);
    }

    #[test]
    fn timerdial_show_progress_matches_sync() {
        assert!(!timerdial_show_progress(false, 60_000, 60_000));
        assert!(timerdial_show_progress(true, 60_000, 60_000));
        assert!(timerdial_show_progress(false, 59_999, 60_000));
        assert!(timerdial_show_progress(true, 0, 60_000));
    }
}
