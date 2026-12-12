//! 音频电平表 AudioLevelMeter（T25/B3）——FluentUI3Style `ExAudioLevelMeter`
//! 的 GPUI 移植（只读控件：dBFS 刻度、峰值保持与回落、电平衰减、输入超时
//! 归零、单/立体声/多声道 1..=8）。
//!
//! 真值来源（FluentUIStyle master @ 616cb092，只读克隆
//! `~/.cache/FluentUIStyle-investigate/ExWidgets/media/exaudiolevelmeter.{h,cpp}`，
//! 全自绘控件、fluentui3style.cpp 零覆写——源码即真值，无探针）：
//! - **布局**（paintEvent 逐式直译）：内容区 = 控件内缩 10/上下 scaleEdgeMargin
//!   （NoScale=10，否则 max(10, 字高×0.5+1)）/底部再让声道标签高（可见时
//!   字高+6）；刻度宽 = 标签最大 advance + tickSpace（短刻度线时 length+4）
//!   + 4；CenterScale 只服务双声道（左右等宽、刻度居中），非双声道回退
//!   RightScale；刻度标签恒画在 content 坐标 `y = bottom − ratio×高` 处
//!   （字号盒 = 字高，垂直居中），labelsOnRight = 生效方位 ≠ Left。
//! - **分段**：visible = min(segmentCount, max(2, floor(声道高/2)))；间距 =
//!   min(segmentSpacing, 声道高×0.45/(visible−1))；segment 0 在最底、电平
//!   自底向上点亮（segmentRatio = (i+1)/visible ≤ 显示比率时按该段 dB 取
//!   激活色，否则未激活色）；峰值标记 = 高 max(1, min(2, 段高)) 的胶囊
//!   横条，中心对齐 `y = bottom − peakRatio×声道高`。
//! - **状态机**（QTimer 16ms PreciseTimer → gpui 侧 = Entity 内按需启停的
//!   后台 tick 循环，静止不耗帧）：输入即时上升不回落；回落 = displayed −
//!   decayRate×dt（钳 target）；峰值 = 保持 peakHoldDuration 后按
//!   peakDecayRate 回落（不低于 displayed，跟随上升重置保持）；输入超时
//!   inputTimeout 把输入电平重置到 min（一次性），显示值随后独立回落；
//!   帧步长 = 实测 ms 钳 [0,100]。
//! - **主题缺省色** = 参照字面 hex（浅/深）：背景 #F4F4F4/#111111、激活
//!   #C85D00/#FF9F2D、警告 #A15C00/#FFD166、过载 #C42B1C/#FF5A5F、峰值
//!   #202020/#FFFFFF；未激活 = Text α0.14、刻度 = Text α0.58（Qt palette
//!   QPalette::Text → DTK window_text）；**禁用 = α×0.45（withDisabledAlpha）**
//!   ——Qt 只作用于分段/峰值/刻度笔，**声道标签笔不乘**（paintEvent 逐字）。
//! - **刻度三模式**：Interval（自 max 步进 −interval、末值钳 min、缺 min 补
//!   min）/ FixedTickCount（量程内均匀 tickCount 个含两端）/ Custom（设置
//!   时过滤非有限+降序排序+ε1e-4 去重，绘制时过滤量程外，空则回退
//!   Interval）。标签 = `{:.*}` 定点 + |v|<0.5×10⁻ᵖ 归零，unit 可选附加。
//! - **色三模式**：Single 恒 active；Threshold（≥clip→clip、≥warning→
//!   warning、否则 active）；Gradient（[min,warning] active→warning、
//!   [warning,clip] warning→clip 连续插值，QColor::setRgbF 线性混合）。
//! - 线性幅度 → 20·log10(|a|)（峰值幅度口径，0 → −160 dB 字面）。
//! - Qt sizeHint 首行 return minimumSizeHint 后为死代码——移植按
//!   minimumSizeHint（单声道 64×140、其余 (48+n×24)×140）。
//!
//! 简化在案（有意偏差/口径）：
//! - 跨线程输入排队（`QMetaObject::invokeMethod` QueuedConnection）不建模
//!   ——gpui 侧调用方在主线程提交；worker 数据经 channel/AsyncApp 转交后
//!   调 `set_levels`（Qt 文档口径：硬实时回调写无锁状态、普通线程提交）。
//! - visible/enabled 门控只保留 animation_enabled：状态实体不知可见性；
//!   禁用态视觉（α×0.45）在元素 `disabled()` 上。
//! - levelsChanged/peakLevelsChanged/runningChanged 信号不建模为回调——
//!   gpui 惯例经 Entity observe（notify 已驱动重渲染）观察电平。
//! - 刻度/声道标签字体 ≈14px（QLabel 缺省假设，T23 口径）；标签定点格式
//!   `{:.*}` 与 `QString::number('f')` 在舍入边界可能差 1 ULP。
//! - reduce_motion 不适用：衰减/保持是数据呈现不是 UI 过渡（静止后不耗帧
//!   的契约由 tick 循环收敛停机保证）。

use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Corners, Edges, ElementId, Entity, Hsla, Pixels, RenderOnce,
    SharedString, TextAlign, TextRun, Window, canvas, div, font, hsla, px, quad, size, point,
};

use theme::ActiveDtkTheme as _;
use theme::color::DtkColor;
use theme::font::DtkThemeFontExt as _;
use theme::palette::{ColorGroup, Role};

use crate::a11y::{self, A11yExt as _};

// ---------------------------------------------------------------------------
// 常量（EXWIDGETS_DECLARE_PROPERTY 缺省列；纯常量即单测锚点）
// ---------------------------------------------------------------------------

/// 动画节拍（`AnimationInterval` 16ms，Qt::PreciseTimer）。
pub const AUDIO_METER_TICK_MS: u64 = 16;
/// 帧步长上限（`qBound<qint64>(0, restart, 100)`）。
pub const AUDIO_METER_TICK_MAX_MS: f64 = 100.0;

pub const AUDIO_METER_MIN_DB: f64 = -60.0;
pub const AUDIO_METER_MAX_DB: f64 = 0.0;
pub const AUDIO_METER_WARNING_DB: f64 = -12.0;
pub const AUDIO_METER_CLIP_DB: f64 = -3.0;
pub const AUDIO_METER_SEGMENT_COUNT: usize = 30;
pub const AUDIO_METER_SEGMENT_SPACING: f64 = 3.0;
pub const AUDIO_METER_SEGMENT_RADIUS: f64 = 2.0;
pub const AUDIO_METER_CHANNEL_SPACING: f64 = 8.0;
pub const AUDIO_METER_SCALE_INTERVAL: f64 = 10.0;
pub const AUDIO_METER_SCALE_TICK_COUNT: usize = 7;
pub const AUDIO_METER_SCALE_TICK_LENGTH: f64 = 4.0;
pub const AUDIO_METER_PEAK_HOLD_MS: u32 = 1000;
/// 主电平回落速度（dB/s）。
pub const AUDIO_METER_DECAY_RATE: f64 = 36.0;
/// 峰值回落速度（dB/s）。
pub const AUDIO_METER_PEAK_DECAY_RATE: f64 = 18.0;
/// 输入超时（ms；0 = 禁用）。
pub const AUDIO_METER_INPUT_TIMEOUT_MS: u32 = 120;
/// 声道数上限。
pub const AUDIO_METER_MAX_CHANNELS: usize = 8;
/// 刻度/声道标签字号（QLabel 缺省 ≈14px 假设，T23 口径）。
pub const AUDIO_METER_LABEL_FONT_SIZE: f64 = 14.0;

// ---------------------------------------------------------------------------
// 枚举（Qt ScalePosition/ScaleMode/ColorMode）
// ---------------------------------------------------------------------------

/// 刻度位置（`ExAudioLevelMeter::ScalePosition`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AudioMeterScalePosition {
    /// 不绘制刻度。
    NoScale,
    /// 所有声道左侧。
    LeftScale,
    /// 所有声道右侧。
    #[default]
    RightScale,
    /// 两声道之间（非双声道按 RightScale 绘制）。
    CenterScale,
}

/// 刻度数值生成方式（`ExAudioLevelMeter::ScaleMode`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AudioMeterScaleMode {
    /// 自 maximumDecibels 按 scaleInterval 步进。
    #[default]
    IntervalScale,
    /// 量程内均匀 scaleTickCount 个刻度（含两端）。
    FixedTickCount,
    /// customScaleValues 中位于量程内的数值（空则回退 IntervalScale）。
    CustomScale,
}

/// 激活分段配色方式（`ExAudioLevelMeter::ColorMode`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AudioMeterColorMode {
    /// 所有激活分段 activeColor。
    #[default]
    SingleColor,
    /// 按 warningDecibels/clipDecibels 切换颜色。
    ThresholdColors,
    /// active→warning→clip 连续插值。
    GradientColors,
}

// ---------------------------------------------------------------------------
// 纯函数（Qt 语义逐式直译，单测锚点）
// ---------------------------------------------------------------------------

/// 输入电平钳制（`boundedLevel`：非有限 → min，其余钳 [min, max]）。
pub fn audio_meter_bounded_level(value: f64, min_db: f64, max_db: f64) -> f64 {
    if !value.is_finite() {
        return min_db;
    }
    value.clamp(min_db, max_db)
}

/// 电平 → 0..1 显示比率（`levelRatio`：先 bounded 再归一钳 [0,1]）。
pub fn audio_meter_level_ratio(value: f64, min_db: f64, max_db: f64) -> f64 {
    let bounded = audio_meter_bounded_level(value, min_db, max_db);
    ((bounded - min_db) / (max_db - min_db)).clamp(0.0, 1.0)
}

/// 线性峰值幅度 → dBFS（20·log10(|a|)；0 → −160 字面）。
pub fn audio_meter_linear_to_db(amplitude: f64) -> f64 {
    let magnitude = amplitude.abs();
    if magnitude > 0.0 {
        20.0 * magnitude.log10()
    } else {
        -160.0
    }
}

/// qFuzzyCompare（相对 1e-12；0==0 为真）。
fn q_fuzzy(p1: f64, p2: f64) -> bool {
    (p1 - p2).abs() * 10000000000000.0 <= p1.abs().min(p2.abs())
}

/// Qt `qFuzzyCompare(v+1.0, w+1.0)` 惯用式（处理 0 附近）。
fn q_fuzzy_offset(a: f64, b: f64) -> bool {
    q_fuzzy(a + 1.0, b + 1.0)
}

/// CustomScale 规范化（`setCustomScaleValues`：过滤非有限、降序排序、
/// ε1e-4 去重；量程过滤留在绘制时，改量程后量程外值可自动恢复）。
pub fn audio_meter_normalize_custom_scale(values: &[f64]) -> Vec<f64> {
    let mut v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    v.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    v.dedup_by(|a, b| (*a - *b).abs() < 0.0001);
    v
}

/// 刻度数值序列（`scaleValues` 三模式；Custom 空则回退 Interval）。
pub fn audio_meter_scale_values(
    mode: AudioMeterScaleMode,
    min_db: f64,
    max_db: f64,
    interval: f64,
    tick_count: usize,
    custom: &[f64],
) -> Vec<f64> {
    if mode == AudioMeterScaleMode::CustomScale {
        let values: Vec<f64> = custom
            .iter()
            .copied()
            .filter(|v| *v >= min_db && *v <= max_db)
            .collect();
        if !values.is_empty() {
            return values;
        }
    }
    if mode == AudioMeterScaleMode::FixedTickCount {
        let step = (max_db - min_db) / (tick_count - 1) as f64;
        return (0..tick_count)
            .map(|i| {
                if i + 1 == tick_count {
                    min_db
                } else {
                    max_db - i as f64 * step
                }
            })
            .collect();
    }
    // IntervalScale（含 Custom 回退）：自 max 步进 −interval，末值钳 min。
    let mut values = Vec::new();
    let mut value = max_db;
    while value >= min_db - 0.001 {
        values.push(value.max(min_db));
        value -= interval;
    }
    if values.is_empty() || *values.last().expect("非空") > min_db + 0.001 {
        values.push(min_db);
    }
    values
}

/// 刻度标签（`scaleLabel`：|v| < 0.5×10⁻ᵖ 归零、定点 p 位、可选单位）。
pub fn audio_meter_scale_label(value: f64, precision: usize, unit: &str, unit_visible: bool) -> String {
    let zero_threshold = 0.5 * 10f64.powi(-(precision as i32));
    let value = if value.abs() < zero_threshold { 0.0 } else { value };
    let mut label = format!("{value:.precision$}");
    if unit_visible && !unit.is_empty() {
        label.push(' ');
        label.push_str(unit);
    }
    label
}

/// 分段几何（`paintEvent` 段循环前奏）：
/// 返回 (visible_segments, spacing, segment_height)。
pub fn audio_meter_segment_geometry(
    channel_h: f64,
    segment_count: usize,
    segment_spacing: f64,
) -> (usize, f64, f64) {
    let visible = segment_count
        .min((channel_h / 2.0).floor() as usize)
        .max(2);
    let spacing = segment_spacing.min(channel_h * 0.45 / (visible - 1) as f64);
    let segment_h = (channel_h - spacing * (visible - 1) as f64) / visible as f64;
    (visible, spacing, segment_h)
}

/// minimumSizeHint（sizeHint 缺省 = 它；Qt 死代码分支不移植）。
pub fn audio_meter_minimum_size(channel_count: usize) -> (f64, f64) {
    let width = if channel_count == 1 { 64.0 } else { 48.0 + channel_count as f64 * 24.0 };
    (width, 140.0)
}

/// 矩形（f64 布局域；paint 期加 bounds 原点偏移）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AudioMeterRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl AudioMeterRect {
    fn right(&self) -> f64 {
        self.x + self.w
    }
    fn bottom(&self) -> f64 {
        self.y + self.h
    }
}

/// 布局（paintEvent 的 MeterLayout + labelsOnRight）。
#[derive(Clone, Debug, Default)]
pub struct AudioMeterLayout {
    /// 有效内容区（content）。
    pub content: AudioMeterRect,
    /// 刻度区（NoScale / 几何退化时 None）。
    pub scale: Option<AudioMeterRect>,
    /// 刻度标签对齐：true=左对齐（画右侧）、false=右对齐（画左侧）。
    /// Qt `labelsOnRight = scalePosition != LeftScale`（Center→Right 回退后取值）。
    pub scale_labels_on_right: bool,
    /// 声道区（几何退化时为空 = paintEvent 早退）。
    pub channels: Vec<AudioMeterRect>,
}

/// 布局计算（`paintEvent` 前半逐式直译）。
///
/// `label_height` = 声道标签可见 ? 字高+6 : 0；`scale_width` = 刻度标签最大
/// advance + tickSpace + 4（NoScale 传 0）；`font_height` = 字高。
pub fn audio_meter_layout(
    width: f64,
    height: f64,
    scale_position: AudioMeterScalePosition,
    channel_count: usize,
    channel_spacing: f64,
    scale_width: f64,
    label_height: f64,
    font_height: f64,
) -> AudioMeterLayout {
    let no_scale = scale_position == AudioMeterScalePosition::NoScale;
    let scale_edge_margin = if no_scale {
        10.0
    } else {
        (font_height * 0.5 + 1.0).max(10.0)
    };
    let content = AudioMeterRect {
        x: 10.0,
        y: scale_edge_margin,
        w: width - 20.0,
        h: height - scale_edge_margin - scale_edge_margin - label_height,
    };
    let mut layout = AudioMeterLayout {
        content,
        scale: None,
        scale_labels_on_right: true,
        channels: Vec::new(),
    };
    if content.w <= 0.0 || content.h < 4.0 {
        return layout;
    }

    // CenterScale 只服务立体声；非双声道按 RightScale。
    let position = if scale_position == AudioMeterScalePosition::CenterScale && channel_count != 2
    {
        AudioMeterScalePosition::RightScale
    } else {
        scale_position
    };
    layout.scale_labels_on_right = position != AudioMeterScalePosition::LeftScale;

    let mut meter_area = content;
    match position {
        AudioMeterScalePosition::LeftScale => {
            let scale = AudioMeterRect { x: content.x, y: content.y, w: scale_width, h: content.h };
            meter_area.x = scale.right() + channel_spacing;
            meter_area.w = content.right() - meter_area.x;
            layout.scale = Some(scale);
        }
        AudioMeterScalePosition::RightScale => {
            let scale = AudioMeterRect {
                x: content.right() - scale_width,
                y: content.y,
                w: scale_width,
                h: content.h,
            };
            meter_area.w = scale.x - channel_spacing - content.x;
            layout.scale = Some(scale);
        }
        _ => {}
    }

    if position == AudioMeterScalePosition::CenterScale {
        // 左右声道等宽，刻度固定置于中间。
        let meter_width = (content.w - scale_width - 2.0 * channel_spacing) * 0.5;
        if meter_width <= 0.0 {
            return layout;
        }
        layout.channels.push(AudioMeterRect {
            x: content.x,
            y: content.y,
            w: meter_width,
            h: content.h,
        });
        let scale = AudioMeterRect {
            x: content.x + meter_width + channel_spacing,
            y: content.y,
            w: scale_width,
            h: content.h,
        };
        layout.channels.push(AudioMeterRect {
            x: scale.right() + channel_spacing,
            y: content.y,
            w: meter_width,
            h: content.h,
        });
        layout.scale = Some(scale);
    } else {
        let total_spacing = channel_spacing * (channel_count - 1) as f64;
        let channel_width = (meter_area.w - total_spacing) / channel_count as f64;
        if channel_width <= 0.0 {
            return layout;
        }
        for channel in 0..channel_count {
            layout.channels.push(AudioMeterRect {
                x: meter_area.x + channel as f64 * (channel_width + channel_spacing),
                y: meter_area.y,
                w: channel_width,
                h: meter_area.h,
            });
        }
    }
    layout
}

/// 单声道是否仍有运动（`updateAnimationState` hasMotion 逐式；速率 0 =
/// 保持，不算运动）。
pub fn audio_meter_has_motion(
    displayed: f64,
    peak: f64,
    hold_ms: u32,
    target: f64,
    decay_rate: f64,
    peak_hold_enabled: bool,
    peak_decay_rate: f64,
) -> bool {
    let level_can_decay = decay_rate > 0.0 && displayed > target + 0.001;
    let peak_can_decay = peak_hold_enabled
        && peak > displayed + 0.001
        && (hold_ms > 0 || peak_decay_rate > 0.0);
    level_can_decay || peak_can_decay
}

/// 输入提交的单声道推进（`applyLevels` 循环体逐分支）。
///
/// 返回 (displayed, peak, hold_remaining_ms)。即时上升不回落；禁用动画时
/// 峰值保持也不能继续计时（否则峰值永久停在历史最大值）。
pub fn audio_meter_apply_input(
    displayed: f64,
    peak: f64,
    hold_ms: u32,
    value: f64,
    animation_enabled: bool,
    peak_hold_enabled: bool,
    peak_hold_duration_ms: u32,
) -> (f64, f64, u32) {
    if !animation_enabled {
        return (value, value, 0);
    }
    let displayed = if value >= displayed { value } else { displayed };
    if !peak_hold_enabled {
        return (displayed, displayed, 0);
    }
    if value >= peak {
        (displayed, value, peak_hold_duration_ms)
    } else {
        (displayed, peak, hold_ms)
    }
}

/// 动画帧的单声道推进（`updateAnimationFrame` 循环体逐分支）。
///
/// `dt_ms` 为实测帧间隔（调用方钳 [0,100]）；超时时 target=min。
/// 返回 (displayed, peak, hold_remaining_ms)。
pub fn audio_meter_decay_step(
    displayed: f64,
    peak: f64,
    hold_ms: u32,
    target: f64,
    dt_ms: f64,
    decay_rate: f64,
    peak_decay_rate: f64,
    peak_hold_enabled: bool,
    peak_hold_duration_ms: u32,
) -> (f64, f64, u32) {
    let dt = dt_ms / 1000.0;
    let displayed = if target >= displayed {
        target
    } else {
        (displayed - decay_rate * dt).max(target)
    };
    if !peak_hold_enabled {
        return (displayed, displayed, 0);
    }
    if displayed > peak + 0.001 {
        // 显示值越过峰值：跟随上升并重置保持。
        (displayed, displayed, peak_hold_duration_ms)
    } else if hold_ms > 0 {
        (displayed, peak, hold_ms.saturating_sub(dt_ms as u32))
    } else {
        let peak = (peak - peak_decay_rate * dt).max(displayed);
        (displayed, peak, 0)
    }
}

/// 主题缺省色（themedColor 字面表；inactive/scale 由 palette Text 派生）。
#[derive(Clone, Copy, Debug)]
pub struct AudioMeterThemeColors {
    pub background: DtkColor,
    pub active: DtkColor,
    pub warning: DtkColor,
    pub clip: DtkColor,
    pub peak: DtkColor,
}

/// 浅/深主题缺省色（paintEvent themedColor 字面 hex）。
pub fn audio_meter_theme_colors(dark: bool) -> AudioMeterThemeColors {
    let hex = |s| DtkColor::from_hex(s).expect("字面 hex 恒可解析");
    if dark {
        AudioMeterThemeColors {
            background: hex("#111111"),
            active: hex("#FF9F2D"),
            warning: hex("#FFD166"),
            clip: hex("#FF5A5F"),
            peak: hex("#FFFFFF"),
        }
    } else {
        AudioMeterThemeColors {
            background: hex("#F4F4F4"),
            active: hex("#C85D00"),
            warning: hex("#A15C00"),
            clip: hex("#C42B1C"),
            peak: hex("#202020"),
        }
    }
}

/// 线性混合（`mixedColor`：QColor::setRgbF 逐分量插值，p 钳 [0,1]）。
pub fn audio_meter_mix_color(from: DtkColor, to: DtkColor, progress: f64) -> DtkColor {
    let p = progress.clamp(0.0, 1.0);
    DtkColor {
        r: from.r + (to.r - from.r) * p,
        g: from.g + (to.g - from.g) * p,
        b: from.b + (to.b - from.b) * p,
        a: from.a + (to.a - from.a) * p,
    }
}

/// 分段激活色（`colorForLevel` 三模式逐分支）。
pub fn audio_meter_color_for_level(
    decibels: f64,
    mode: AudioMeterColorMode,
    min_db: f64,
    warning_db: f64,
    clip_db: f64,
    active: DtkColor,
    warning: DtkColor,
    clip: DtkColor,
) -> DtkColor {
    match mode {
        AudioMeterColorMode::SingleColor => active,
        AudioMeterColorMode::GradientColors => {
            if decibels <= warning_db {
                let range = warning_db - min_db;
                let progress = if range > 0.0 { (decibels - min_db) / range } else { 1.0 };
                audio_meter_mix_color(active, warning, progress)
            } else if decibels <= clip_db {
                let range = clip_db - warning_db;
                let progress = if range > 0.0 { (decibels - warning_db) / range } else { 1.0 };
                audio_meter_mix_color(warning, clip, progress)
            } else {
                clip
            }
        }
        AudioMeterColorMode::ThresholdColors => {
            if decibels >= clip_db {
                clip
            } else if decibels >= warning_db {
                warning
            } else {
                active
            }
        }
    }
}

/// 禁用降透明（`withDisabledAlpha`：α×0.45）。
pub fn audio_meter_disabled_alpha(color: DtkColor, enabled: bool) -> DtkColor {
    if enabled {
        color
    } else {
        DtkColor { a: color.a * 0.45, ..color }
    }
}

// ---------------------------------------------------------------------------
// 状态（调用方以 cx.new 持有；setter 语义逐字含钳制）
// ---------------------------------------------------------------------------

/// 自定义色覆盖（None = 主题缺省/派生；对应 QColor 无效值）。
#[derive(Clone, Debug, Default)]
pub struct AudioMeterCustomColors {
    pub background: Option<DtkColor>,
    pub active: Option<DtkColor>,
    pub inactive: Option<DtkColor>,
    pub warning: Option<DtkColor>,
    pub clip: Option<DtkColor>,
    pub peak: Option<DtkColor>,
    pub scale: Option<DtkColor>,
}

/// 电平表状态（配置 + levels/displayed/peaks/hold 四组存储 + 模拟循环）。
pub struct AudioMeterState {
    // —— 配置（pub 直读；写经 setter 以走钳制/状态机）——
    pub channel_count: usize,
    pub min_db: f64,
    pub max_db: f64,
    pub warning_db: f64,
    pub clip_db: f64,
    pub segment_count: usize,
    pub segment_spacing: f64,
    pub segment_radius: f64,
    pub channel_spacing: f64,
    pub scale_position: AudioMeterScalePosition,
    pub scale_mode: AudioMeterScaleMode,
    pub scale_interval: f64,
    pub scale_tick_count: usize,
    pub scale_unit: SharedString,
    pub scale_unit_visible: bool,
    pub scale_precision: usize,
    pub scale_tick_marks_visible: bool,
    pub scale_tick_length: f64,
    pub channel_labels_visible: bool,
    pub channel_labels: Vec<SharedString>,
    pub peak_hold_enabled: bool,
    pub peak_hold_duration_ms: u32,
    pub decay_rate: f64,
    pub peak_decay_rate: f64,
    pub input_timeout_ms: u32,
    pub animation_enabled: bool,
    pub color_mode: AudioMeterColorMode,
    pub custom_colors: AudioMeterCustomColors,
    pub custom_scale_values: Vec<f64>,

    // —— 运行时（qt m_levels/m_displayedLevels/m_peakLevels/m_peakHoldRemaining）——
    levels: Vec<f64>,
    displayed: Vec<f64>,
    peaks: Vec<f64>,
    hold_remaining: Vec<u32>,
    /// 最近一次输入时刻（m_inputElapsed；None = invalidate）。
    input_at: Option<Instant>,
    /// 帧起点（m_frameElapsed.restart 每帧重置）。
    frame_at: Option<Instant>,
    /// 模拟循环在跑（m_animationTimer->isActive）。
    sim_running: bool,
    /// 循环纪元（作废旧 tick 闭包，tabwidget 先例）。
    sim_epoch: u64,
}

impl AudioMeterState {
    /// 缺省双声道表（Qt 构造器缺省列逐字）。
    pub fn new() -> Self {
        let mut s = Self {
            channel_count: 2,
            min_db: AUDIO_METER_MIN_DB,
            max_db: AUDIO_METER_MAX_DB,
            warning_db: AUDIO_METER_WARNING_DB,
            clip_db: AUDIO_METER_CLIP_DB,
            segment_count: AUDIO_METER_SEGMENT_COUNT,
            segment_spacing: AUDIO_METER_SEGMENT_SPACING,
            segment_radius: AUDIO_METER_SEGMENT_RADIUS,
            channel_spacing: AUDIO_METER_CHANNEL_SPACING,
            scale_position: AudioMeterScalePosition::RightScale,
            scale_mode: AudioMeterScaleMode::IntervalScale,
            scale_interval: AUDIO_METER_SCALE_INTERVAL,
            scale_tick_count: AUDIO_METER_SCALE_TICK_COUNT,
            scale_unit: "dB".into(),
            scale_unit_visible: false,
            scale_precision: 0,
            scale_tick_marks_visible: false,
            scale_tick_length: AUDIO_METER_SCALE_TICK_LENGTH,
            channel_labels_visible: true,
            channel_labels: Vec::new(),
            peak_hold_enabled: true,
            peak_hold_duration_ms: AUDIO_METER_PEAK_HOLD_MS,
            decay_rate: AUDIO_METER_DECAY_RATE,
            peak_decay_rate: AUDIO_METER_PEAK_DECAY_RATE,
            input_timeout_ms: AUDIO_METER_INPUT_TIMEOUT_MS,
            animation_enabled: true,
            color_mode: AudioMeterColorMode::SingleColor,
            custom_colors: AudioMeterCustomColors::default(),
            custom_scale_values: Vec::new(),
            levels: Vec::new(),
            displayed: Vec::new(),
            peaks: Vec::new(),
            hold_remaining: Vec::new(),
            input_at: None,
            frame_at: None,
            sim_running: false,
            sim_epoch: 0,
        };
        s.resize_level_storage();
        s
    }

    // —— 读取（Qt level()/displayedLevel()/peakLevel()：越界回 min）——

    /// 最近一次输入电平（dBFS）。
    pub fn levels(&self) -> Vec<f64> {
        self.levels.clone()
    }
    /// 当前画面使用的衰减后电平。
    pub fn displayed_levels(&self) -> Vec<f64> {
        self.displayed.clone()
    }
    /// 当前峰值标记电平。
    pub fn peak_levels(&self) -> Vec<f64> {
        self.peaks.clone()
    }
    /// 指定声道最近输入（越界回 min）。
    pub fn level(&self, channel: usize) -> f64 {
        self.levels.get(channel).copied().unwrap_or(self.min_db)
    }
    /// 指定声道当前显示电平（越界回 min）。
    pub fn displayed_level(&self, channel: usize) -> f64 {
        self.displayed.get(channel).copied().unwrap_or(self.min_db)
    }
    /// 指定声道峰值电平（越界回 min）。
    pub fn peak_level(&self, channel: usize) -> f64 {
        self.peaks.get(channel).copied().unwrap_or(self.min_db)
    }
    /// 模拟循环是否在跑（`isRunning`）。
    pub fn is_running(&self) -> bool {
        self.sim_running
    }

    // —— 量程 ——

    /// 一次设置显示量程（`setRange`：−160..24 dB、至少差 1 dB；警告/过载/
    /// 现有电平自动钳到新量程）。
    pub fn set_range(&mut self, min_db: f64, max_db: f64, cx: &mut Context<Self>) {
        if !min_db.is_finite() || !max_db.is_finite() || min_db >= max_db {
            return;
        }
        let min_db = min_db.clamp(-160.0, 23.0);
        let max_db = max_db.clamp(min_db + 1.0, 24.0);
        let min_changed = !q_fuzzy_offset(self.min_db, min_db);
        let max_changed = !q_fuzzy_offset(self.max_db, max_db);
        if !min_changed && !max_changed {
            return;
        }
        self.min_db = min_db;
        self.max_db = max_db;
        self.warning_db = self.warning_db.clamp(self.min_db, self.max_db);
        self.clip_db = self.clip_db.clamp(self.warning_db, self.max_db);
        self.resize_level_storage();
        self.update_animation_state(cx);
        cx.notify();
    }

    /// 量程下限（−160..max−1）。
    pub fn set_minimum_decibels(&mut self, value: f64, cx: &mut Context<Self>) {
        if !value.is_finite() {
            return;
        }
        let v = value.clamp(-160.0, self.max_db - 1.0);
        self.set_range(v, self.max_db, cx);
    }

    /// 量程上限（min+1..24）。
    pub fn set_maximum_decibels(&mut self, value: f64, cx: &mut Context<Self>) {
        if !value.is_finite() {
            return;
        }
        let v = value.clamp(self.min_db + 1.0, 24.0);
        self.set_range(self.min_db, v, cx);
    }

    /// 警告色起点（钳 [min, clip]）。
    pub fn set_warning_decibels(&mut self, value: f64, cx: &mut Context<Self>) {
        if !value.is_finite() {
            return;
        }
        let v = value.clamp(self.min_db, self.clip_db);
        if q_fuzzy_offset(self.warning_db, v) {
            return;
        }
        self.warning_db = v;
        cx.notify();
    }

    /// 过载色起点（钳 [warning, max]）。
    pub fn set_clip_decibels(&mut self, value: f64, cx: &mut Context<Self>) {
        if !value.is_finite() {
            return;
        }
        let v = value.clamp(self.warning_db, self.max_db);
        if q_fuzzy_offset(self.clip_db, v) {
            return;
        }
        self.clip_db = v;
        cx.notify();
    }

    // —— 声道 ——

    /// 声道数（钳 1..=8；保留旧声道值，新声道回 min）。
    pub fn set_channel_count(&mut self, count: usize, cx: &mut Context<Self>) {
        let count = count.clamp(1, AUDIO_METER_MAX_CHANNELS);
        if self.channel_count == count {
            return;
        }
        self.channel_count = count;
        self.resize_level_storage();
        self.update_animation_state(cx);
        cx.notify();
    }

    /// 声道标签（缺失项自动用 L/R 或声道编号；数量可少于 channelCount）。
    pub fn set_channel_labels(&mut self, labels: Vec<SharedString>, cx: &mut Context<Self>) {
        if self.channel_labels == labels {
            return;
        }
        self.channel_labels = labels;
        cx.notify();
    }

    /// 解析声道标签（`resolvedChannelLabel`：自定义非空 → L/R → 编号）。
    pub fn resolved_channel_label(&self, channel: usize) -> String {
        if let Some(label) = self.channel_labels.get(channel)
            && !label.is_empty()
        {
            return label.to_string();
        }
        if self.channel_count == 2 {
            return if channel == 0 { "L".into() } else { "R".into() };
        }
        (channel + 1).to_string()
    }

    // —— 分段/间距（值域钳制逐字）——

    pub fn set_segment_count(&mut self, count: usize, cx: &mut Context<Self>) {
        let count = count.clamp(2, 120);
        if self.segment_count == count {
            return;
        }
        self.segment_count = count;
        cx.notify();
    }

    pub fn set_segment_spacing(&mut self, spacing: f64, cx: &mut Context<Self>) {
        if !spacing.is_finite() {
            return;
        }
        let v = spacing.clamp(0.0, 20.0);
        if q_fuzzy_offset(self.segment_spacing, v) {
            return;
        }
        self.segment_spacing = v;
        cx.notify();
    }

    pub fn set_segment_radius(&mut self, radius: f64, cx: &mut Context<Self>) {
        if !radius.is_finite() {
            return;
        }
        let v = radius.clamp(0.0, 20.0);
        if q_fuzzy_offset(self.segment_radius, v) {
            return;
        }
        self.segment_radius = v;
        cx.notify();
    }

    pub fn set_channel_spacing(&mut self, spacing: f64, cx: &mut Context<Self>) {
        if !spacing.is_finite() {
            return;
        }
        let v = spacing.clamp(0.0, 40.0);
        if q_fuzzy_offset(self.channel_spacing, v) {
            return;
        }
        self.channel_spacing = v;
        cx.notify();
    }

    // —— 刻度 ——

    pub fn set_scale_position(&mut self, position: AudioMeterScalePosition, cx: &mut Context<Self>) {
        if self.scale_position == position {
            return;
        }
        self.scale_position = position;
        cx.notify();
    }

    pub fn set_scale_mode(&mut self, mode: AudioMeterScaleMode, cx: &mut Context<Self>) {
        if self.scale_mode == mode {
            return;
        }
        self.scale_mode = mode;
        cx.notify();
    }

    pub fn set_scale_interval(&mut self, interval: f64, cx: &mut Context<Self>) {
        if !interval.is_finite() {
            return;
        }
        let v = interval.clamp(1.0, 60.0);
        if q_fuzzy(self.scale_interval, v) {
            return;
        }
        self.scale_interval = v;
        cx.notify();
    }

    pub fn set_scale_tick_count(&mut self, count: usize, cx: &mut Context<Self>) {
        let count = count.clamp(2, 64);
        if self.scale_tick_count == count {
            return;
        }
        self.scale_tick_count = count;
        cx.notify();
    }

    pub fn set_scale_unit(&mut self, unit: impl Into<SharedString>, cx: &mut Context<Self>) {
        let unit = unit.into();
        if self.scale_unit == unit {
            return;
        }
        self.scale_unit = unit;
        cx.notify();
    }

    pub fn set_scale_unit_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.scale_unit_visible == visible {
            return;
        }
        self.scale_unit_visible = visible;
        cx.notify();
    }

    pub fn set_scale_precision(&mut self, precision: usize, cx: &mut Context<Self>) {
        let precision = precision.clamp(0, 3);
        if self.scale_precision == precision {
            return;
        }
        self.scale_precision = precision;
        cx.notify();
    }

    pub fn set_scale_tick_marks_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.scale_tick_marks_visible == visible {
            return;
        }
        self.scale_tick_marks_visible = visible;
        cx.notify();
    }

    pub fn set_scale_tick_length(&mut self, length: f64, cx: &mut Context<Self>) {
        if !length.is_finite() {
            return;
        }
        let v = length.clamp(1.0, 20.0);
        if q_fuzzy(self.scale_tick_length, v) {
            return;
        }
        self.scale_tick_length = v;
        cx.notify();
    }

    pub fn set_channel_labels_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.channel_labels_visible == visible {
            return;
        }
        self.channel_labels_visible = visible;
        cx.notify();
    }

    /// CustomScale 刻度值（规范化保全文：过滤非有限/降序/ε1e-4 去重）。
    pub fn set_custom_scale_values(&mut self, values: &[f64], cx: &mut Context<Self>) {
        let normalized = audio_meter_normalize_custom_scale(values);
        if self.custom_scale_values == normalized {
            return;
        }
        self.custom_scale_values = normalized;
        cx.notify();
    }

    // —— 动画 ——

    /// 峰值保持开关（关 = 峰值同步 displayed；开 = 重置保持计时）。
    pub fn set_peak_hold_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.peak_hold_enabled == enabled {
            return;
        }
        self.peak_hold_enabled = enabled;
        if !enabled {
            self.peaks = self.displayed.clone();
            self.hold_remaining = vec![0; self.channel_count];
        } else {
            self.hold_remaining = vec![self.peak_hold_duration_ms; self.channel_count];
        }
        self.update_animation_state(cx);
        cx.notify();
    }

    /// 保持时长（0..=10000ms；剩余计时取 min 收缩）。
    pub fn set_peak_hold_duration(&mut self, duration: u32, cx: &mut Context<Self>) {
        let duration = duration.clamp(0, 10000);
        if self.peak_hold_duration_ms == duration {
            return;
        }
        self.peak_hold_duration_ms = duration;
        for hold in &mut self.hold_remaining {
            *hold = (*hold).min(duration);
        }
        self.update_animation_state(cx);
        cx.notify();
    }

    /// 主电平回落速度（0..=1000 dB/s；0 = 保持）。
    pub fn set_decay_rate(&mut self, rate: f64, cx: &mut Context<Self>) {
        if !rate.is_finite() {
            return;
        }
        let v = rate.clamp(0.0, 1000.0);
        if q_fuzzy_offset(self.decay_rate, v) {
            return;
        }
        self.decay_rate = v;
        self.update_animation_state(cx);
        cx.notify();
    }

    /// 峰值回落速度（0..=1000 dB/s；0 = 峰值不自动回落）。
    pub fn set_peak_decay_rate(&mut self, rate: f64, cx: &mut Context<Self>) {
        if !rate.is_finite() {
            return;
        }
        let v = rate.clamp(0.0, 1000.0);
        if q_fuzzy_offset(self.peak_decay_rate, v) {
            return;
        }
        self.peak_decay_rate = v;
        self.update_animation_state(cx);
        cx.notify();
    }

    /// 输入超时（0..=10000ms；0 = 禁用）。
    pub fn set_input_timeout(&mut self, timeout: u32, cx: &mut Context<Self>) {
        let timeout = timeout.clamp(0, 10000);
        if self.input_timeout_ms == timeout {
            return;
        }
        self.input_timeout_ms = timeout;
        self.update_animation_state(cx);
        cx.notify();
    }

    /// 动画开关（关 = 显示/峰值立即同步输入；开 = 重置保持计时）。
    pub fn set_animation_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.animation_enabled == enabled {
            return;
        }
        self.animation_enabled = enabled;
        if !enabled {
            self.displayed = self.levels.clone();
            self.peaks = self.levels.clone();
            self.hold_remaining = vec![0; self.channel_count];
        } else if self.peak_hold_enabled {
            self.hold_remaining = vec![self.peak_hold_duration_ms; self.channel_count];
        }
        self.update_animation_state(cx);
        cx.notify();
    }

    // —— 颜色 ——（None = 主题缺省/派生）

    pub fn set_background_color(&mut self, color: Option<DtkColor>, cx: &mut Context<Self>) {
        self.custom_colors.background = color;
        cx.notify();
    }
    pub fn set_active_color(&mut self, color: Option<DtkColor>, cx: &mut Context<Self>) {
        self.custom_colors.active = color;
        cx.notify();
    }
    pub fn set_inactive_color(&mut self, color: Option<DtkColor>, cx: &mut Context<Self>) {
        self.custom_colors.inactive = color;
        cx.notify();
    }
    pub fn set_warning_color(&mut self, color: Option<DtkColor>, cx: &mut Context<Self>) {
        self.custom_colors.warning = color;
        cx.notify();
    }
    pub fn set_clip_color(&mut self, color: Option<DtkColor>, cx: &mut Context<Self>) {
        self.custom_colors.clip = color;
        cx.notify();
    }
    pub fn set_peak_color(&mut self, color: Option<DtkColor>, cx: &mut Context<Self>) {
        self.custom_colors.peak = color;
        cx.notify();
    }
    pub fn set_scale_color(&mut self, color: Option<DtkColor>, cx: &mut Context<Self>) {
        self.custom_colors.scale = color;
        cx.notify();
    }

    pub fn set_color_mode(&mut self, mode: AudioMeterColorMode, cx: &mut Context<Self>) {
        if self.color_mode == mode {
            return;
        }
        self.color_mode = mode;
        cx.notify();
    }

    // —— 输入 ——

    /// 提交一个声道的 dBFS，并自动切换为单声道。
    pub fn set_level(&mut self, decibels: f64, cx: &mut Context<Self>) {
        self.set_levels(&[decibels], cx);
    }

    /// 提交左右声道 dBFS，并自动切换为双声道。
    pub fn set_stereo_levels(&mut self, left: f64, right: f64, cx: &mut Context<Self>) {
        self.set_levels(&[left, right], cx);
    }

    /// 提交各声道 dBFS（`setLevels`：数量≠声道数自动调整（钳 1..=8）；
    /// 空数组等同 clear()；NaN/无穷按 min 处理）。
    pub fn set_levels(&mut self, decibels: &[f64], cx: &mut Context<Self>) {
        if decibels.is_empty() {
            self.clear(cx);
            return;
        }
        if decibels.len() != self.channel_count {
            self.set_channel_count(decibels.len(), cx);
        }
        for channel in 0..self.channel_count {
            let value = audio_meter_bounded_level(
                decibels.get(channel).copied().unwrap_or(self.min_db),
                self.min_db,
                self.max_db,
            );
            self.levels[channel] = value;
            let (displayed, peak, hold) = audio_meter_apply_input(
                self.displayed[channel],
                self.peaks[channel],
                self.hold_remaining[channel],
                value,
                self.animation_enabled,
                self.peak_hold_enabled,
                self.peak_hold_duration_ms,
            );
            self.displayed[channel] = displayed;
            self.peaks[channel] = peak;
            self.hold_remaining[channel] = hold;
        }
        self.input_at = Some(Instant::now());
        self.update_animation_state(cx);
        cx.notify();
    }

    /// 提交一个声道的线性峰值幅度（自动切单声道）。
    pub fn set_linear_level(&mut self, amplitude: f64, cx: &mut Context<Self>) {
        self.set_linear_levels(&[amplitude], cx);
    }

    /// 提交各声道线性峰值幅度（20·log10(|a|)）。
    pub fn set_linear_levels(&mut self, amplitudes: &[f64], cx: &mut Context<Self>) {
        let decibels: Vec<f64> = amplitudes.iter().copied().map(audio_meter_linear_to_db).collect();
        self.set_levels(&decibels, cx);
    }

    /// 峰值重置到当前显示电平并重新开始保持计时。
    pub fn reset_peaks(&mut self, cx: &mut Context<Self>) {
        self.peaks = self.displayed.clone();
        self.hold_remaining = vec![self.peak_hold_duration_ms; self.channel_count];
        self.update_animation_state(cx);
        cx.notify();
    }

    /// 清除输入/显示/峰值（`clear`）。
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.levels = vec![self.min_db; self.channel_count];
        self.displayed = vec![self.min_db; self.channel_count];
        self.peaks = vec![self.min_db; self.channel_count];
        self.hold_remaining = vec![0; self.channel_count];
        self.input_at = None;
        self.update_animation_state(cx);
        cx.notify();
    }

    // —— 内部 ——

    /// 存储重整（`resizeLevelStorage`：保留旧声道值并重钳，新声道回 min）。
    fn resize_level_storage(&mut self) {
        let old = self.levels.len();
        self.levels.resize(self.channel_count, self.min_db);
        self.displayed.resize(self.channel_count, self.min_db);
        self.peaks.resize(self.channel_count, self.min_db);
        self.hold_remaining.resize(self.channel_count, 0);
        for channel in 0..self.channel_count {
            if channel < old {
                self.levels[channel] =
                    audio_meter_bounded_level(self.levels[channel], self.min_db, self.max_db);
                self.displayed[channel] =
                    audio_meter_bounded_level(self.displayed[channel], self.min_db, self.max_db);
                self.peaks[channel] =
                    audio_meter_bounded_level(self.peaks[channel], self.min_db, self.max_db);
            }
            self.hold_remaining[channel] = self.hold_remaining[channel].max(0);
        }
    }

    /// 单帧推进（`updateAnimationFrame`；dt = 实测 ms 钳 [0,100]）。
    fn sim_frame(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let dt_ms = match self.frame_at {
            Some(t) => now.duration_since(t).as_millis() as f64,
            None => 0.0,
        };
        self.frame_at = Some(now);
        let dt_ms = dt_ms.clamp(0.0, AUDIO_METER_TICK_MAX_MS);
        let input_elapsed = self
            .input_at
            .map(|t| now.duration_since(t).as_millis() as u32);
        let timed_out = self.input_timeout_ms > 0
            && matches!(input_elapsed, Some(e) if e >= self.input_timeout_ms);

        for channel in 0..self.channel_count {
            let target = if timed_out { self.min_db } else { self.levels[channel] };
            let (displayed, peak, hold) = audio_meter_decay_step(
                self.displayed[channel],
                self.peaks[channel],
                self.hold_remaining[channel],
                target,
                dt_ms,
                self.decay_rate,
                self.peak_decay_rate,
                self.peak_hold_enabled,
                self.peak_hold_duration_ms,
            );
            self.displayed[channel] = displayed;
            self.peaks[channel] = peak;
            self.hold_remaining[channel] = hold;
        }
        if timed_out {
            // 超时只处理一次：输入归零，显示值随后按 decayRate 独立回落。
            self.levels = vec![self.min_db; self.channel_count];
            self.input_at = None;
        }
        self.update_animation_state(cx);
    }

    /// 启停模拟循环（`updateAnimationState` 逐式；shouldRun = 动画开 &&
    /// （有运动 || 等待超时 || 已超时）——visible/enabled 门控简化在案）。
    fn update_animation_state(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let input_elapsed = self
            .input_at
            .map(|t| now.duration_since(t).as_millis() as u32);
        let waiting_for_timeout = self.input_timeout_ms > 0
            && matches!(input_elapsed, Some(e) if e < self.input_timeout_ms);
        let timed_out = self.input_timeout_ms > 0 && input_elapsed.is_some() && !waiting_for_timeout;

        let mut has_motion = false;
        for channel in 0..self.channel_count {
            let target = if timed_out { self.min_db } else { self.levels[channel] };
            if audio_meter_has_motion(
                self.displayed[channel],
                self.peaks[channel],
                self.hold_remaining[channel],
                target,
                self.decay_rate,
                self.peak_hold_enabled,
                self.peak_decay_rate,
            ) {
                has_motion = true;
                break;
            }
        }
        let should_run =
            self.animation_enabled && (has_motion || waiting_for_timeout || timed_out);

        if should_run && !self.sim_running {
            self.sim_running = true;
            self.frame_at = Some(now);
            self.sim_epoch = self.sim_epoch.wrapping_add(1);
            let epoch = self.sim_epoch;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(AUDIO_METER_TICK_MS))
                        .await;
                    let keep = this.update(cx, |s, cx| {
                        if !s.sim_running || s.sim_epoch != epoch {
                            return false;
                        }
                        s.sim_frame(cx);
                        s.sim_running && s.sim_epoch == epoch
                    });
                    if !matches!(keep, Ok(true)) {
                        break;
                    }
                }
            })
            .detach();
        } else if !should_run && self.sim_running {
            self.sim_running = false;
        }
    }
}

// ---------------------------------------------------------------------------
// 元素
// ---------------------------------------------------------------------------

/// 绘制快照（render 期预算，paint 闭包零 cx/window 依赖——T24 判例）。
struct AudioMeterPaint {
    layout: AudioMeterLayout,
    ticks: Vec<f64>,
    tick_marks_visible: bool,
    tick_length: f64,
    min_db: f64,
    max_db: f64,
    warning_db: f64,
    clip_db: f64,
    color_mode: AudioMeterColorMode,
    segment_count: usize,
    segment_spacing: f64,
    segment_radius: f64,
    enabled: bool,
    /// 背景（不乘禁用 α——Qt fillRect 同）。
    background: Hsla,
    /// 峰值标记（Qt 在 setup 期已乘禁用 α）。
    peak: Hsla,
    /// 刻度线色（随刻度笔乘禁用 α）。
    scale: Hsla,
    /// 未激活分段（乘禁用 α）。
    inactive: DtkColor,
    /// 激活三色（raw；paint 期先混色再乘禁用 α——Qt 顺序）。
    active: DtkColor,
    warning: DtkColor,
    clip: DtkColor,
    displayed_ratio: Vec<f64>,
    /// 峰值标记可见 = peakHoldEnabled && peak > min。
    peak_visible: Vec<bool>,
    peak_ratio: Vec<f64>,
}

/// 只读音频电平表（ExAudioLevelMeter 语义直译）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct AudioLevelMeter {
    id: ElementId,
    state: Entity<AudioMeterState>,
    width: Option<f64>,
    height: Option<f64>,
    disabled: bool,
}

impl AudioLevelMeter {
    /// 创建电平表（缺省尺寸 = minimumSizeHint（随声道数），demo 用 `.size` 固定）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<AudioMeterState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            width: None,
            height: None,
            disabled: false,
        }
    }

    /// 显式尺寸（逻辑 px；Qt demo 固定 105×330 / 190×330 / 220..300×390）。
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    /// 禁用态（分段/峰值/刻度 α×0.45；声道标签不乘——Qt 逐字）。
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// 标签度量（宽 = shape_line advance；高 = Qt metrics.height ≈ ascent+descent）。
fn measure_label(window: &mut Window, text: &str, family: &str) -> (f64, f64) {
    if text.is_empty() {
        return (0.0, 0.0);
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
        px(AUDIO_METER_LABEL_FONT_SIZE as f32),
        &[run],
        None,
    );
    (f64::from(line.width()), f64::from(line.ascent) + f64::from(line.descent))
}

impl RenderOnce for AudioLevelMeter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_theme().color_type().is_dark();
        let family = cx.dtk_font().effective_family().to_string();
        let st = self.state.read(cx);

        let group = if self.disabled {
            ColorGroup::Disabled
        } else {
            ColorGroup::Normal
        };
        // Text → window_text（QPalette::Text 的 DTK 映射，dial 同口径）。
        let text_dtk = p.q(group, Role::WindowText);
        let theme = audio_meter_theme_colors(dark);
        let resolve = |custom: Option<DtkColor>, default: DtkColor| custom.unwrap_or(default);
        let raw_active = resolve(st.custom_colors.active, theme.active);
        let raw_warning = resolve(st.custom_colors.warning, theme.warning);
        let raw_clip = resolve(st.custom_colors.clip, theme.clip);
        let raw_inactive = resolve(
            st.custom_colors.inactive,
            DtkColor { r: text_dtk.r, g: text_dtk.g, b: text_dtk.b, a: 0.14 },
        );
        let scale_color = resolve(
            st.custom_colors.scale,
            DtkColor { r: text_dtk.r, g: text_dtk.g, b: text_dtk.b, a: 0.58 },
        );

        // 快照配置（Entity 借用在此结束）。
        let (min_db, max_db, warning_db, clip_db) = (st.min_db, st.max_db, st.warning_db, st.clip_db);
        let (segment_count, segment_radius) = (st.segment_count, st.segment_radius);
        let segment_spacing = st.segment_spacing;
        let (channel_count, channel_spacing) = (st.channel_count, st.channel_spacing);
        let (scale_position, scale_mode, scale_interval, scale_tick_count) =
            (st.scale_position, st.scale_mode, st.scale_interval, st.scale_tick_count);
        let (scale_unit, scale_unit_visible, scale_precision) =
            (st.scale_unit.clone(), st.scale_unit_visible, st.scale_precision);
        let (tick_marks, tick_length) = (st.scale_tick_marks_visible, st.scale_tick_length);
        let labels_visible = st.channel_labels_visible;
        let peak_hold_enabled = st.peak_hold_enabled;
        let color_mode = st.color_mode;
        let custom_scale = st.custom_scale_values.clone();
        let displayed: Vec<f64> = st.displayed.clone();
        let peaks: Vec<f64> = st.peaks.clone();
        let colors_custom = st.custom_colors.clone();

        let (default_w, default_h) = audio_meter_minimum_size(channel_count);
        let w = self.width.unwrap_or(default_w);
        let h = self.height.unwrap_or(default_h);

        // —— 布局（render 期：尺寸显式 + 刻度文本度量均在 render 可得）——
        let ticks = audio_meter_scale_values(
            scale_mode,
            min_db,
            max_db,
            scale_interval,
            scale_tick_count,
            &custom_scale,
        );
        let mut scale_label_width = 0.0_f64;
        for value in &ticks {
            let (w, _) = measure_label(
                window,
                &audio_meter_scale_label(*value, scale_precision, &scale_unit, scale_unit_visible),
                &family,
            );
            scale_label_width = scale_label_width.max(w);
        }
        let tick_space = if tick_marks { tick_length + 4.0 } else { 0.0 };
        let scale_width = if scale_position == AudioMeterScalePosition::NoScale {
            0.0
        } else {
            scale_label_width + tick_space + 4.0
        };
        let (font_w, font_h) = measure_label(window, "0", &family);
        let _ = font_w;
        let label_height = if labels_visible { font_h + 6.0 } else { 0.0 };
        let layout = audio_meter_layout(
            w,
            h,
            scale_position,
            channel_count,
            channel_spacing,
            scale_width,
            label_height,
            font_h,
        );

        // —— 绘制快照（禁用 α 按 Qt 作用点：peak/setup、scale/笔、分段/paint 期）——
        let peak_raw = resolve(colors_custom.peak, theme.peak);
        let paint = AudioMeterPaint {
            layout: layout.clone(),
            tick_marks_visible: tick_marks,
            tick_length,
            ticks,
            min_db,
            max_db,
            warning_db,
            clip_db,
            color_mode,
            segment_count,
            segment_spacing,
            segment_radius,
            enabled: !self.disabled,
            background: resolve(colors_custom.background, theme.background).to_hsla(),
            peak: audio_meter_disabled_alpha(peak_raw, !self.disabled).to_hsla(),
            scale: audio_meter_disabled_alpha(scale_color, !self.disabled).to_hsla(),
            inactive: audio_meter_disabled_alpha(raw_inactive, !self.disabled),
            active: raw_active,
            warning: raw_warning,
            clip: raw_clip,
            displayed_ratio: displayed
                .iter()
                .map(|v| audio_meter_level_ratio(*v, min_db, max_db))
                .collect(),
            peak_visible: peaks
                .iter()
                .map(|v| peak_hold_enabled && *v > min_db)
                .collect(),
            peak_ratio: peaks
                .iter()
                .map(|v| audio_meter_level_ratio(*v, min_db, max_db))
                .collect(),
        };

        // —— 文本层（刻度标签 + 声道标签；绝对定位于内层 w×h 盒）——
        let scale_label_color = paint.scale;
        // Qt quirk：声道标签笔 = resolvedScaleColor() 不乘禁用 α。
        let channel_label_color = scale_color.to_hsla();
        let mut text_children: Vec<gpui_kit::AnyElement> = Vec::new();
        if paint.layout.channels.is_empty() {
            // 几何退化：Qt paintEvent 在背景后早退，无文本。
        } else {
            if let Some(scale) = layout.scale {
                let tx = scale.x
                    + if tick_marks && layout.scale_labels_on_right {
                        tick_space
                    } else {
                        0.0
                    };
                let tw = scale.w - if tick_marks { tick_space } else { 0.0 };
                for value in &paint.ticks {
                    let y = layout.content.bottom()
                        - audio_meter_level_ratio(*value, min_db, max_db) * layout.content.h;
                    let ty = y - font_h * 0.5;
                    let text = audio_meter_scale_label(
                        *value,
                        scale_precision,
                        &scale_unit,
                        scale_unit_visible,
                    );
                    text_children.push(
                        div()
                            .absolute()
                            .left(px(tx as f32))
                            .top(px(ty as f32))
                            .w(px(tw as f32))
                            .h(px(font_h as f32))
                            .text_size(px(AUDIO_METER_LABEL_FONT_SIZE as f32))
                            .text_color(scale_label_color)
                            .text_align(if layout.scale_labels_on_right {
                                TextAlign::Left
                            } else {
                                TextAlign::Right
                            })
                            .child(text)
                            .into_any_element(),
                    );
                }
            }
            if labels_visible {
                for (channel, ch) in layout.channels.iter().enumerate() {
                    let text = {
                        let st = self.state.read(cx);
                        st.resolved_channel_label(channel)
                    };
                    text_children.push(
                        div()
                            .absolute()
                            .left(px(ch.x as f32))
                            .top(px((layout.content.bottom() + 4.0) as f32))
                            .w(px(ch.w as f32))
                            .h(px(label_height as f32))
                            .text_size(px(AUDIO_METER_LABEL_FONT_SIZE as f32))
                            .text_color(channel_label_color)
                            .text_align(TextAlign::Center)
                            .child(text)
                            .into_any_element(),
                    );
                }
            }
        }

        // —— 绘制层 ——
        let canvas_layer = canvas(
            move |_: Bounds<Pixels>, _, _| {},
            move |bounds, _, window, _| paint_audio_meter(window, bounds, &paint),
        )
        .absolute()
        .inset_0();

        let id = self.id.clone();
        let a11y_id = a11y::id("audio_meter", &id.to_string());
        let aria_value = displayed.first().copied().unwrap_or(min_db);

        div()
            .id(id)
            .a11y_role(a11y::Role::Meter)
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_AUDIO_METER))
            .aria_numeric_value(aria_value)
            .aria_min_numeric_value(min_db)
            .aria_max_numeric_value(max_db)
            .relative()
            .overflow_hidden()
            .w(px(w as f32))
            .h(px(h as f32))
            .flex_shrink_0()
            .child(canvas_layer)
            .children(text_children)
    }
}

/// 绘制总入口（paintEvent 直译；坐标 = bounds 原点 + 布局局部坐标）。
fn paint_audio_meter(window: &mut Window, bounds: Bounds<Pixels>, paint: &AudioMeterPaint) {
    let ox = f64::from(bounds.origin.x);
    let oy = f64::from(bounds.origin.y);
    let w = f64::from(bounds.size.width);
    let h = f64::from(bounds.size.height);
    // 背景（Qt fillRect 在任何早退之前）。
    fill_rect(window, ox, oy, w, h, 0.0, paint.background);

    let layout = &paint.layout;
    if layout.channels.is_empty() {
        return;
    }

    for (channel, ch) in layout.channels.iter().enumerate() {
        let (visible, spacing, segment_h) =
            audio_meter_segment_geometry(ch.h, paint.segment_count, paint.segment_spacing);
        let displayed_ratio = paint.displayed_ratio.get(channel).copied().unwrap_or(0.0);
        for segment in 0..visible {
            // segment == 0 是最底部的分段，电平由下向上点亮。
            let segment_ratio = (segment + 1) as f64 / visible as f64;
            let segment_db = paint.min_db + segment_ratio * (paint.max_db - paint.min_db);
            let y = ch.bottom() - (segment + 1) as f64 * segment_h - segment as f64 * spacing;
            let raw = if segment_ratio <= displayed_ratio {
                audio_meter_color_for_level(
                    segment_db,
                    paint.color_mode,
                    paint.min_db,
                    paint.warning_db,
                    paint.clip_db,
                    paint.active,
                    paint.warning,
                    paint.clip,
                )
            } else {
                paint.inactive
            };
            let color = audio_meter_disabled_alpha(raw, paint.enabled).to_hsla();
            fill_rect(
                window,
                ox + ch.x,
                oy + y,
                ch.w,
                segment_h,
                paint.segment_radius,
                color,
            );
        }

        if paint.peak_visible.get(channel).copied().unwrap_or(false) {
            let peak_ratio = paint.peak_ratio.get(channel).copied().unwrap_or(0.0);
            let y = ch.bottom() - peak_ratio * ch.h;
            let marker_h = 1.0_f64.max(2.0_f64.min(segment_h));
            fill_rect(
                window,
                ox + ch.x,
                oy + y - marker_h * 0.5,
                ch.w,
                marker_h,
                marker_h * 0.5,
                paint.peak,
            );
        }
    }

    // 短刻度线（横向线段——gpui 横向 stroke 不渲染，T18 判例 → 1px quad）。
    if let Some(scale) = layout.scale
        && paint.tick_marks_visible
    {
        for value in &paint.ticks {
            let y =
                layout.content.bottom() - audio_meter_level_ratio(*value, paint.min_db, paint.max_db)
                    * layout.content.h;
            if layout.scale_labels_on_right {
                fill_rect(window, ox + scale.x, oy + y - 0.5, paint.tick_length, 1.0, 0.0, paint.scale);
            } else {
                fill_rect(
                    window,
                    ox + scale.right() - paint.tick_length,
                    oy + y - 0.5,
                    paint.tick_length,
                    1.0,
                    0.0,
                    paint.scale,
                );
            }
        }
    }
}

fn fill_rect(window: &mut Window, x: f64, y: f64, w: f64, h: f64, radius: f64, color: Hsla) {
    if w <= 0.0 || h <= 0.0 || color.a <= 0.001 {
        return;
    }
    window.paint_quad(quad(
        Bounds::new(point(px(x as f32), px(y as f32)), size(px(w as f32), px(h as f32))),
        Corners::all(px(radius.max(0.0) as f32)),
        color,
        Edges::all(px(0.0)),
        Hsla::default(),
        gpui_kit::BorderStyle::default(),
    ));
}

// ---------------------------------------------------------------------------
// 单测（纯函数锚点；状态机经纯函数覆盖，绘制与实机在 gallery 冒烟）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    #[test]
    fn audio_meter_defaults_match_qt_property_table() {
        let s = AudioMeterState::new();
        assert_eq!(s.channel_count, 2);
        assert_eq!((s.min_db, s.max_db), (-60.0, 0.0));
        assert_eq!((s.warning_db, s.clip_db), (-12.0, -3.0));
        assert_eq!(s.segment_count, 30);
        assert_eq!((s.segment_spacing, s.segment_radius), (3.0, 2.0));
        assert_eq!(s.channel_spacing, 8.0);
        assert_eq!(s.scale_position, AudioMeterScalePosition::RightScale);
        assert_eq!(s.scale_mode, AudioMeterScaleMode::IntervalScale);
        assert_eq!((s.scale_interval, s.scale_tick_count), (10.0, 7));
        assert_eq!(s.scale_unit, "dB");
        assert!(!s.scale_unit_visible);
        assert_eq!(s.scale_precision, 0);
        assert!(!s.scale_tick_marks_visible);
        assert_eq!(s.scale_tick_length, 4.0);
        assert!(s.channel_labels_visible);
        assert!(s.peak_hold_enabled);
        assert_eq!(s.peak_hold_duration_ms, 1000);
        assert_eq!((s.decay_rate, s.peak_decay_rate), (36.0, 18.0));
        assert_eq!(s.input_timeout_ms, 120);
        assert!(s.animation_enabled);
        assert_eq!(s.color_mode, AudioMeterColorMode::SingleColor);
        assert_eq!(s.displayed_levels(), vec![-60.0, -60.0]);
    }

    #[test]
    fn audio_meter_bounded_level_and_ratio() {
        // 非有限 → min；钳 [min, max]；比率端点。
        assert_eq!(audio_meter_bounded_level(f64::NAN, -60.0, 0.0), -60.0);
        assert_eq!(audio_meter_bounded_level(f64::INFINITY, -60.0, 0.0), -60.0);
        assert_eq!(audio_meter_bounded_level(-100.0, -60.0, 0.0), -60.0);
        assert_eq!(audio_meter_level_ratio(-60.0, -60.0, 0.0), 0.0);
        assert_eq!(audio_meter_level_ratio(0.0, -60.0, 0.0), 1.0);
        assert_eq!(audio_meter_level_ratio(-30.0, -60.0, 0.0), 0.5);
        assert_eq!(audio_meter_level_ratio(5.0, -60.0, 0.0), 1.0);
    }

    #[test]
    fn audio_meter_linear_to_db_matches_20log10() {
        // 峰值幅度口径：20·log10(|a|)；0 → −160 字面。
        assert_eq!(audio_meter_linear_to_db(1.0), 0.0);
        assert!((audio_meter_linear_to_db(0.1) + 20.0).abs() < 1e-9);
        assert!((audio_meter_linear_to_db(-0.5) + 6.020_599_9).abs() < 1e-6);
        assert_eq!(audio_meter_linear_to_db(0.0), -160.0);
        assert!((audio_meter_linear_to_db(-2.0) - 6.020_599_9).abs() < 1e-6);
    }

    #[test]
    fn audio_meter_scale_values_interval() {
        // [-60,0] 步 10：0..-60 恰 13 个，末端 == min 不重复补。
        let v = audio_meter_scale_values(
            AudioMeterScaleMode::IntervalScale,
            -60.0,
            0.0,
            10.0,
            7,
            &[],
        );
        assert_eq!(v.len(), 7);
        assert_eq!(v[0], 0.0);
        assert_eq!(*v.last().unwrap(), -60.0);
        // 不整除：末端值钳 min 且补 min 只一次。
        let v = audio_meter_scale_values(
            AudioMeterScaleMode::IntervalScale,
            -60.0,
            0.0,
            16.0,
            7,
            &[],
        );
        assert_eq!(v, vec![0.0, -16.0, -32.0, -48.0, -60.0]);
        // 量程窄于一步：仅 [max, min]。
        let v = audio_meter_scale_values(
            AudioMeterScaleMode::IntervalScale,
            -3.0,
            0.0,
            10.0,
            7,
            &[],
        );
        assert_eq!(v, vec![0.0, -3.0]);
    }

    #[test]
    fn audio_meter_scale_values_fixed_count() {
        // 均匀 7 个含两端、降序（末 index 恒 min）。
        let v = audio_meter_scale_values(
            AudioMeterScaleMode::FixedTickCount,
            -60.0,
            0.0,
            10.0,
            7,
            &[],
        );
        assert_eq!(v, vec![0.0, -10.0, -20.0, -30.0, -40.0, -50.0, -60.0]);
        // n=2：[max, min]。
        let v = audio_meter_scale_values(
            AudioMeterScaleMode::FixedTickCount,
            -60.0,
            0.0,
            10.0,
            2,
            &[],
        );
        assert_eq!(v, vec![0.0, -60.0]);
    }

    #[test]
    fn audio_meter_scale_values_custom() {
        // 量程内过滤、保持降序；量程外保留在配置里（绘制时忽略）。
        let custom = audio_meter_normalize_custom_scale(&[0.0, -3.0, -6.0, -12.0, -24.0, -36.0, -48.0, -60.0]);
        let v = audio_meter_scale_values(
            AudioMeterScaleMode::CustomScale,
            -60.0,
            0.0,
            10.0,
            7,
            &custom,
        );
        assert_eq!(v, custom);
        // 全部在量程外 → 回退 Interval。
        let v = audio_meter_scale_values(
            AudioMeterScaleMode::CustomScale,
            -20.0,
            -10.0,
            5.0,
            7,
            &audio_meter_normalize_custom_scale(&[0.0, -60.0]),
        );
        assert_eq!(v, vec![-10.0, -15.0, -20.0]);
    }

    #[test]
    fn audio_meter_normalize_custom_scale_dedups() {
        // 非有限过滤、降序、ε1e-4 去重。
        assert_eq!(
            audio_meter_normalize_custom_scale(&[-6.0, 0.0, -6.00005, f64::NAN, -12.0, -6.0]),
            vec![0.0, -6.0, -12.0]
        );
    }

    #[test]
    fn audio_meter_scale_label_zero_and_unit() {
        // p=0：|v|<0.5 归零；单位可附加。
        assert_eq!(audio_meter_scale_label(-0.4, 0, "dB", false), "0");
        assert_eq!(audio_meter_scale_label(-10.0, 0, "dB", false), "-10");
        assert_eq!(audio_meter_scale_label(-12.0, 2, "", false), "-12.00");
        assert_eq!(audio_meter_scale_label(0.0, 0, "dBFS", true), "0 dBFS");
        // p=2：零阈 0.005。
        assert_eq!(audio_meter_scale_label(-0.004, 2, "", false), "0.00");
        assert_eq!(audio_meter_scale_label(-0.006, 2, "", false), "-0.01");
    }

    #[test]
    fn audio_meter_segment_geometry_clamps() {
        // 330px 高 30 段：spacing 3 不钳、段高 9.6。
        let (visible, spacing, seg_h) = audio_meter_segment_geometry(330.0, 30, 3.0);
        assert_eq!(visible, 30);
        assert_eq!(spacing, 3.0);
        assert!((seg_h - 8.1).abs() < EPS);
        // 矮声道：visible = floor(20/2) = 10、spacing 钳到 20×0.45/9、段高 1.1。
        let (visible, spacing, seg_h) = audio_meter_segment_geometry(20.0, 30, 3.0);
        assert_eq!(visible, 10);
        assert!((spacing - 1.0).abs() < EPS);
        assert!((seg_h - 1.1).abs() < EPS);
        // 极矮：下限 2 段。
        let (visible, _, seg_h) = audio_meter_segment_geometry(2.0, 30, 3.0);
        assert_eq!(visible, 2);
        assert!((seg_h - 0.55).abs() < EPS);
    }

    #[test]
    fn audio_meter_minimum_size_table() {
        assert_eq!(audio_meter_minimum_size(1), (64.0, 140.0));
        assert_eq!(audio_meter_minimum_size(2), (96.0, 140.0));
        assert_eq!(audio_meter_minimum_size(8), (240.0, 140.0));
    }

    #[test]
    fn audio_meter_layout_no_scale_mono() {
        // mono demo：105×330、NoScale、无标签 → margin 10、单声道满宽。
        let l = audio_meter_layout(105.0, 330.0, AudioMeterScalePosition::NoScale, 1, 8.0, 0.0, 0.0, 17.0);
        assert_eq!(l.content, AudioMeterRect { x: 10.0, y: 10.0, w: 85.0, h: 310.0 });
        assert!(l.scale.is_none());
        assert_eq!(l.channels, vec![AudioMeterRect { x: 10.0, y: 10.0, w: 85.0, h: 310.0 }]);
        assert!(l.scale_labels_on_right);
    }

    #[test]
    fn audio_meter_layout_right_scale_stereo() {
        // stereo demo：190×330、Right、带标签；刻度宽 = 标签 + 4（无刻度线）。
        let label_h = 17.0 + 6.0;
        let l = audio_meter_layout(190.0, 330.0, AudioMeterScalePosition::RightScale, 2, 8.0, 24.0, label_h, 17.0);
        assert_eq!(l.content, AudioMeterRect { x: 10.0, y: 10.0, w: 170.0, h: 330.0 - 20.0 - label_h });
        let scale = l.scale.unwrap();
        assert_eq!(scale, AudioMeterRect { x: 180.0 - 24.0, y: 10.0, w: 24.0, h: l.content.h });
        // meter_area = content 右缘让刻度+spacing：宽 170−24−8=138；声道 (138−8)/2=65。
        assert_eq!(l.channels[0], AudioMeterRect { x: 10.0, y: 10.0, w: 65.0, h: l.content.h });
        assert_eq!(l.channels[1], AudioMeterRect { x: 83.0, y: 10.0, w: 65.0, h: l.content.h });
        assert!(l.scale_labels_on_right);
    }

    #[test]
    fn audio_meter_layout_center_scale_is_stereo_only() {
        let label_h = 0.0;
        // Center：左右等宽 65、刻度居中。
        let l = audio_meter_layout(190.0, 330.0, AudioMeterScalePosition::CenterScale, 2, 8.0, 24.0, label_h, 17.0);
        let scale = l.scale.unwrap();
        assert_eq!(l.channels[0], AudioMeterRect { x: 10.0, y: 10.0, w: 65.0, h: l.content.h });
        assert_eq!(scale, AudioMeterRect { x: 83.0, y: 10.0, w: 24.0, h: l.content.h });
        assert_eq!(l.channels[1], AudioMeterRect { x: 115.0, y: 10.0, w: 65.0, h: l.content.h });
        assert!(l.scale_labels_on_right);
        // 非双声道 → Right 回退（scale 移到右缘）。
        let l = audio_meter_layout(190.0, 330.0, AudioMeterScalePosition::CenterScale, 3, 8.0, 24.0, label_h, 17.0);
        let scale = l.scale.unwrap();
        assert_eq!(scale.x + scale.w, 180.0);
        assert_eq!(l.channels.len(), 3);
        assert!(l.scale_labels_on_right);
    }

    #[test]
    fn audio_meter_layout_left_scale_labels_align_left() {
        let l = audio_meter_layout(190.0, 330.0, AudioMeterScalePosition::LeftScale, 2, 8.0, 24.0, 0.0, 17.0);
        let scale = l.scale.unwrap();
        assert_eq!(scale, AudioMeterRect { x: 10.0, y: 10.0, w: 24.0, h: l.content.h });
        // meter_area 左缘 = scale.right + spacing = 42。
        assert_eq!(l.channels[0].x, 42.0);
        assert!(!l.scale_labels_on_right);
    }

    #[test]
    fn audio_meter_layout_degenerate() {
        // 内容高 <4 或声道宽 ≤0 → 空布局（paintEvent 早退）。
        let l = audio_meter_layout(30.0, 12.0, AudioMeterScalePosition::RightScale, 2, 8.0, 24.0, 20.0, 17.0);
        assert!(l.channels.is_empty());
        let l = audio_meter_layout(40.0, 330.0, AudioMeterScalePosition::RightScale, 2, 8.0, 24.0, 0.0, 17.0);
        assert!(l.channels.is_empty());
    }

    #[test]
    fn audio_meter_apply_input_branches() {
        // 即时上升；回落不动 displayed。
        let (d, p, h) = audio_meter_apply_input(-30.0, -20.0, 500, -10.0, true, true, 1000);
        assert_eq!((d, p, h), (-10.0, -10.0, 1000));
        let (d, p, h) = audio_meter_apply_input(-30.0, -20.0, 500, -40.0, true, true, 1000);
        assert_eq!((d, p, h), (-30.0, -20.0, 500));
        // 关峰值保持：峰值同步 displayed、hold 清零。
        let (d, p, h) = audio_meter_apply_input(-30.0, -20.0, 500, -40.0, true, false, 1000);
        assert_eq!((d, p, h), (-30.0, -30.0, 0));
        // 禁用动画：displayed/peak 恒 = value。
        let (d, p, h) = audio_meter_apply_input(-30.0, -20.0, 500, -40.0, false, true, 1000);
        assert_eq!((d, p, h), (-40.0, -40.0, 0));
    }

    #[test]
    fn audio_meter_decay_step_falls_and_holds() {
        // 回落：36 dB/s × 0.1s = 3.6 dB；钳 target。
        let (d, _, _) = audio_meter_decay_step(-10.0, -10.0, 0, -40.0, 100.0, 36.0, 18.0, true, 1000);
        assert!((d + 13.6).abs() < 1e-9);
        let (d, _, _) = audio_meter_decay_step(-10.0, -10.0, 0, -12.0, 100.0, 36.0, 18.0, true, 1000);
        assert_eq!(d, -12.0);
        // 保持期：峰值不动、hold 递减。
        let (d, p, h) = audio_meter_decay_step(-20.0, -10.0, 1000, -40.0, 100.0, 36.0, 18.0, true, 1000);
        assert_eq!((d, p, h), (-23.6, -10.0, 900));
        // hold 耗尽后按 peakDecayRate 回落且不低于 displayed。
        let (d, p, _) = audio_meter_decay_step(-20.0, -10.0, 0, -40.0, 100.0, 36.0, 18.0, true, 1000);
        assert!((d + 23.6).abs() < 1e-9);
        assert!((p + 11.8).abs() < 1e-9);
        // 峰值回落恒 ≥ displayed：dt=1s 时 displayed 已落 −40，峰值 −19.99−18 = −37.99。
        let (d, p, _) = audio_meter_decay_step(-20.0, -19.99, 0, -40.0, 1000.0, 36.0, 18.0, true, 1000);
        assert_eq!(d, -40.0);
        assert!((p + 37.99).abs() < 1e-9);
        // 显示值越过峰值 +0.001：峰值跟随并重置保持。
        let (d, p, h) = audio_meter_decay_step(-20.0, -30.0, 0, -10.0, 100.0, 36.0, 18.0, true, 1000);
        assert_eq!((d, p, h), (-10.0, -10.0, 1000));
        // 关峰值保持：峰值恒 = displayed。
        let (d, p, h) = audio_meter_decay_step(-20.0, -10.0, 500, -40.0, 100.0, 36.0, 18.0, false, 1000);
        assert_eq!((d, p, h), (-23.6, -23.6, 0));
        // target >= displayed：即时上升（Qt 帧 idem 分支）。
        let (d, _, _) = audio_meter_decay_step(-30.0, -30.0, 0, -10.0, 100.0, 36.0, 18.0, true, 1000);
        assert_eq!(d, -10.0);
    }

    #[test]
    fn audio_meter_has_motion_matrix() {
        // displayed 在 target 之上且 decay>0 → 动。
        assert!(audio_meter_has_motion(-20.0, -20.0, 0, -40.0, 36.0, true, 18.0));
        // decay=0：displayed 不算运动。
        assert!(!audio_meter_has_motion(-20.0, -20.0, 0, -40.0, 0.0, true, 18.0));
        // 峰值高于 displayed：hold>0 或 peakDecay>0 才动。
        assert!(audio_meter_has_motion(-20.0, -10.0, 500, -40.0, 0.0, true, 18.0));
        assert!(audio_meter_has_motion(-20.0, -10.0, 0, -40.0, 0.0, true, 18.0));
        assert!(!audio_meter_has_motion(-20.0, -10.0, 0, -40.0, 0.0, true, 0.0));
        // 峰值保持关闭：峰值差不算运动。
        assert!(!audio_meter_has_motion(-20.0, -10.0, 500, -40.0, 0.0, false, 18.0));
        // 收敛：全静止。
        assert!(!audio_meter_has_motion(-40.0, -40.0, 0, -40.0, 36.0, true, 18.0));
    }

    #[test]
    fn audio_meter_color_modes() {
        let active = DtkColor::from_hex("#C85D00").unwrap();
        let warning = DtkColor::from_hex("#A15C00").unwrap();
        let clip = DtkColor::from_hex("#C42B1C").unwrap();
        let (min, warn, clip_db) = (-60.0, -12.0, -3.0);
        // Threshold：三段边界（≥ 判据）。
        let c = |db, mode| {
            audio_meter_color_for_level(db, mode, min, warn, clip_db, active, warning, clip)
        };
        assert_eq!(c(-60.0, AudioMeterColorMode::ThresholdColors), active);
        assert_eq!(c(-12.0, AudioMeterColorMode::ThresholdColors), warning);
        assert_eq!(c(-3.0, AudioMeterColorMode::ThresholdColors), clip);
        // Gradient：端点 == 端色、warning 点连续、中点线性。
        assert_eq!(c(min, AudioMeterColorMode::GradientColors), active);
        assert_eq!(c(warn, AudioMeterColorMode::GradientColors), warning);
        assert_eq!(c(clip_db, AudioMeterColorMode::GradientColors), clip);
        let mid = c(-36.0, AudioMeterColorMode::GradientColors);
        let expect = audio_meter_mix_color(active, warning, 0.5);
        assert_eq!(mid, expect);
        // Single 恒 active。
        assert_eq!(c(0.0, AudioMeterColorMode::SingleColor), active);
    }

    #[test]
    fn audio_meter_mix_and_disabled_alpha() {
        let a = DtkColor::from_rgba8(0, 0, 0, 255);
        let b = DtkColor::from_rgba8(255, 255, 255, 255);
        let mid = audio_meter_mix_color(a, b, 0.5);
        assert!((mid.r - 0.5).abs() < 1e-9);
        // p 钳 [0,1]。
        assert_eq!(audio_meter_mix_color(a, b, 2.0), b);
        assert_eq!(audio_meter_mix_color(a, b, -1.0), a);
        // 禁用 α×0.45；启用原样。
        let dim = audio_meter_disabled_alpha(b, false);
        assert!((dim.a - 0.45).abs() < 1e-6);
        assert_eq!(audio_meter_disabled_alpha(b, true), b);
    }

    #[test]
    fn audio_meter_theme_colors_parse() {
        let light = audio_meter_theme_colors(false);
        let dark = audio_meter_theme_colors(true);
        assert_eq!(light.background.to_hex(), "#F4F4F4");
        assert_eq!(light.active.to_hex(), "#C85D00");
        assert_eq!(light.warning.to_hex(), "#A15C00");
        assert_eq!(light.clip.to_hex(), "#C42B1C");
        assert_eq!(light.peak.to_hex(), "#202020");
        assert_eq!(dark.background.to_hex(), "#111111");
        assert_eq!(dark.active.to_hex(), "#FF9F2D");
        assert_eq!(dark.warning.to_hex(), "#FFD166");
        assert_eq!(dark.clip.to_hex(), "#FF5A5F");
        assert_eq!(dark.peak.to_hex(), "#FFFFFF");
    }
}
