//! 实时音频频谱 SpectrumWidget（B18 `ExSpectrumWidget` 语义直译）。
//!
//! 真值来源：`ExWidgets/media/exspectrumwidget.{h,cpp}`（1013 行，全自绘）。
//!
//! - **输入契约**：外界只推原始 16-bit PCM（`push_pcm_i16` / LE 字节流），
//!   FFT、频带分割、动力学滤波全在控件内。多声道按样本平均下混为单声道，
//!   归一化到 [-1, 1] 环形滑动窗口（上限 8×FFT 窗口）。
//! - **DSP 管线**：2048 点汉宁窗 → 实数 FFT → 对数频带映射（连续浮点 Bin
//!   线性插值；宽频带 RMS 能量积分 + 峰值融合）→ 等响度频倾补偿（+3 dB/oct，
//!   钳 [-6, +9] dB）→ 声学分贝标尺（-54 dBFS ~ -3 dBFS）归一。
//! - **动力学**：瞬态冲刺（上升 `dt×28` 比例逼近）、重力自由落体（`gravity`
//!   可调）、浮动峰值帽（柱顶顶起 → 悬停 `peakCapHoldMs` → 二次曲线飘落）。
//!   帧步长 = 实测 dt 钳 [0.004, 0.050] s（60–144Hz 自适应）。
//! - **绘制**：圆角柱体 + 峰值帽 + 水波倒影（线性 α 渐变，镜像峰值帽）+
//!   中线分隔；彩虹模式色相 0→285（左红右紫，不回绕），否则跟随强调色。
//!
//! 本仓差异（语义等价，记录在案）：
//! 1. FFT 用自带 radix-2 Cooley–Tukey（无 kissfft 依赖），2048 点；
//! 2. Qt 的跨线程 PCM 互斥队列对应 gpui 单线程模型：`push_*` 在 Entity 上
//!    调用即可（后台线程经 `Entity::update` 回到主线程）；
//! 3. Qt 的 16ms `QTimer` 对应 Entity 内按需启停的 tick 循环（静止不耗帧，
//!    与 AudioLevelMeter/TimerDial 同款节拍）；
//! 4. 倒影渐变用 gpui `linear_gradient`（progress.rs 的逐像素列铺实色只用于
//!    需要逐位像素锚定的渐变；此处为装饰性 α 渐变）。

use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    div, linear_color_stop, linear_gradient, px, App, Context, ElementId, Entity, Hsla,
    IntoElement, RenderOnce, Rgba, Window,
};

use theme::color::DtkColor;
use theme::palette::{ColorGroup, Role};
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};
use crate::colorpicker::{hsv_from_rgba, rgba_from_hsv};

// ---------------------------------------------------------------------------
// 规格常量（ExSpectrumWidget 头文件默认值）
// ---------------------------------------------------------------------------

/// FFT 窗口点数（`DefaultFftSize`）。
pub const SPECTRUM_FFT_SIZE: usize = 2048;
/// 默认柱数（`DefaultBarCount`）。
pub const SPECTRUM_DEFAULT_BAR_COUNT: usize = 64;
/// 默认刷新间隔（ms）。
pub const SPECTRUM_DEFAULT_REFRESH_MS: u64 = 16;
/// 默认声道数。
pub const SPECTRUM_DEFAULT_CHANNEL_COUNT: usize = 1;
/// 默认柱间距（px）。
pub const SPECTRUM_DEFAULT_BAR_GAP: f64 = 2.0;
/// 默认柱圆角（px）。
pub const SPECTRUM_DEFAULT_BAR_RADIUS: f64 = 3.0;
/// 默认最低频率（Hz）。
pub const SPECTRUM_DEFAULT_MIN_FREQUENCY: f64 = 60.0;
/// 默认最高频率（Hz）。
pub const SPECTRUM_DEFAULT_MAX_FREQUENCY: f64 = 16000.0;
/// 默认倒影透明度。
pub const SPECTRUM_DEFAULT_REFLECTION_OPACITY: f64 = 0.58;
/// 默认峰值帽悬停（ms）。
pub const SPECTRUM_DEFAULT_PEAK_HOLD_MS: u64 = 200;
/// 默认峰值帽高度（px）。
pub const SPECTRUM_DEFAULT_PEAK_HEIGHT: f64 = 2.0;
/// 默认重力加速度。
pub const SPECTRUM_DEFAULT_GRAVITY: f64 = 4.2;
/// 默认开启彩虹色（`DefaultRainbowEnabled`）。
pub const SPECTRUM_DEFAULT_RAINBOW: bool = true;
/// 柱体最小显示高度（`kMinDisplayLevel`）。
pub const SPECTRUM_MIN_DISPLAY_LEVEL: f64 = 0.02;
/// dBFS 标尺下限（`kMinDbDbfs`）。
pub const SPECTRUM_MIN_DB: f64 = -54.0;
/// dBFS 标尺上限（`kMaxDbDbfs`）。
pub const SPECTRUM_MAX_DB: f64 = -3.0;
/// sizeHint。
pub const SPECTRUM_DEFAULT_WIDTH: f64 = 640.0;
/// sizeHint。
pub const SPECTRUM_DEFAULT_HEIGHT: f64 = 160.0;
/// minimumSizeHint。
pub const SPECTRUM_MIN_WIDTH: f64 = 200.0;
/// minimumSizeHint。
pub const SPECTRUM_MIN_HEIGHT: f64 = 80.0;
/// 冲刺响应速率（`barAttackSpeed`）。
pub const SPECTRUM_ATTACK_SPEED: f64 = 28.0;
/// 峰值帽飘落重力系数（`peakDropGravity = gravity × 0.35`）。
pub const SPECTRUM_PEAK_DROP_FACTOR: f64 = 0.35;
/// 连续两帧空数据视为停止的帧数（约 64ms）。
pub const SPECTRUM_EMPTY_CHUNKS: u32 = 4;
/// 窗口缓冲上限 = 8×FFT。
pub const SPECTRUM_MAX_BUFFER: usize = SPECTRUM_FFT_SIZE * 8;

// ---------------------------------------------------------------------------
// 属性钳制（Qt setter 逐式）
// ---------------------------------------------------------------------------

/// `sampleRate = max(8000, v)`。
pub fn spectrum_clamp_sample_rate(value: i32) -> i32 {
    value.max(8000)
}

/// `channelCount = qBound(1, v, 8)`。
pub fn spectrum_clamp_channel_count(value: usize) -> usize {
    value.clamp(1, 8)
}

/// `barCount = qBound(8, v, 256)`。
pub fn spectrum_clamp_bar_count(value: usize) -> usize {
    value.clamp(8, 256)
}

/// `refreshIntervalMs = qBound(8, v, 1000)`。
pub fn spectrum_clamp_refresh_ms(value: u64) -> u64 {
    value.clamp(8, 1000)
}

/// `barGap = qBound(0, v, 20)`。
pub fn spectrum_clamp_bar_gap(value: f64) -> f64 {
    value.clamp(0.0, 20.0)
}

/// `barRadius = qBound(0, v, 16)`。
pub fn spectrum_clamp_bar_radius(value: f64) -> f64 {
    value.clamp(0.0, 16.0)
}

/// `minFrequency = qBound(10, v, max(10, maxFrequency−100))`。
pub fn spectrum_clamp_min_frequency(value: f64, max_frequency: f64) -> f64 {
    let upper = (max_frequency - 100.0).max(10.0);
    value.clamp(10.0, upper)
}

/// `maxFrequency = max(minFrequency + 100, v)`。
pub fn spectrum_clamp_max_frequency(value: f64, min_frequency: f64) -> f64 {
    value.max(min_frequency + 100.0)
}

/// `reflectionOpacity = qBound(0, v, 1)`。
pub fn spectrum_clamp_reflection_opacity(value: f64) -> f64 {
    value.clamp(0.0, 1.0)
}

/// `peakCapHoldMs = qBound(0, v, 2000)`。
pub fn spectrum_clamp_peak_hold_ms(value: u64) -> u64 {
    value.min(2000)
}

/// `peakCapHeight = qBound(1, v, 16)`。
pub fn spectrum_clamp_peak_height(value: f64) -> f64 {
    value.clamp(1.0, 16.0)
}

/// `gravity = qBound(0.5, v, 50)`。
pub fn spectrum_clamp_gravity(value: f64) -> f64 {
    value.clamp(0.5, 50.0)
}

// ---------------------------------------------------------------------------
// 纯 DSP 真值（单测锚点）
// ---------------------------------------------------------------------------

/// 汉宁窗：`0.5 × (1 − cos(2πi/(n−1)))`；`n ≤ 1` 时唯一样本为 1。
pub fn spectrum_hann_window(size: usize) -> Vec<f64> {
    if size <= 1 {
        return vec![1.0; size];
    }
    (0..size)
        .map(|i| {
            0.5 * (1.0 - (2.0 * std::f64::consts::PI * i as f64 / (size - 1) as f64).cos())
        })
        .collect()
}

#[derive(Clone, Copy, Default)]
struct Complex {
    re: f64,
    im: f64,
}

/// 原地 radix-2 Cooley–Tukey FFT（`len` 必须为 2 的幂）。
fn spectrum_fft_in_place(buf: &mut [Complex]) {
    let n = buf.len();
    debug_assert!(n.is_power_of_two());
    // 位反转置换。
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            buf.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * std::f64::consts::PI / len as f64;
        let (wr, wi) = (angle.cos(), angle.sin());
        let mut start = 0;
        while start < n {
            let (mut cur_r, mut cur_i) = (1.0_f64, 0.0_f64);
            for k in 0..len / 2 {
                let even = buf[start + k];
                let odd = buf[start + k + len / 2];
                let t_r = odd.re * cur_r - odd.im * cur_i;
                let t_i = odd.re * cur_i + odd.im * cur_r;
                buf[start + k] = Complex {
                    re: even.re + t_r,
                    im: even.im + t_i,
                };
                buf[start + k + len / 2] = Complex {
                    re: even.re - t_r,
                    im: even.im - t_i,
                };
                let next_r = cur_r * wr - cur_i * wi;
                cur_i = cur_r * wi + cur_i * wr;
                cur_r = next_r;
            }
            start += len;
        }
        len <<= 1;
    }
}

/// 实数输入的幅度谱 `|X[k]|`（k = 0..=n/2）。`n` 向上补齐到 2 的幂。
pub fn spectrum_fft_magnitudes(input: &[f64]) -> Vec<f64> {
    let n = input.len().max(1).next_power_of_two();
    let mut buf: Vec<Complex> = input
        .iter()
        .map(|&x| Complex { re: x, im: 0.0 })
        .chain(std::iter::repeat(Complex::default()))
        .take(n)
        .collect();
    spectrum_fft_in_place(&mut buf);
    buf[..=n / 2]
        .iter()
        .map(|c| (c.re * c.re + c.im * c.im).sqrt())
        .collect()
}

/// 一个对数频带的定义（低/高 Bin 边界、中心频率、频倾增益）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpectrumBand {
    /// 几何中心频率（Hz）。
    pub center_hz: f64,
    /// 频带下边界（浮点 Bin）。
    pub low_bin: f64,
    /// 频带上边界（浮点 Bin）。
    pub high_bin: f64,
    /// 等响度/粉噪频倾补偿线性增益。
    pub tilt_gain: f64,
}

/// 频倾增益：每倍频程 +3 dB（相对 1kHz），钳 [-6, +9] dB。
pub fn spectrum_band_tilt_gain(center_hz: f64) -> f64 {
    let octaves_from_1k = (center_hz.max(100.0) / 1000.0).ln() / 2.0_f64.ln();
    let tilt_db = (octaves_from_1k * 3.0).clamp(-6.0, 9.0);
    10.0_f64.powf(tilt_db / 20.0)
}

/// 对数频带映射表（`rebuildLogBinMap` 直译）。
pub fn spectrum_band_definitions(
    bar_count: usize,
    sample_rate: i32,
    min_frequency: f64,
    max_frequency: f64,
) -> Vec<SpectrumBand> {
    if bar_count == 0 {
        return Vec::new();
    }
    let nyquist = sample_rate as f64 * 0.5;
    let mut max_freq = max_frequency.min(nyquist * 0.95);
    let min_freq = min_frequency.clamp(10.0, (max_freq - 100.0).max(10.0));
    if max_freq <= min_freq {
        max_freq = min_freq + 100.0;
    }
    let log_min = min_freq.ln();
    let log_max = (log_min + 0.1).max(max_freq.ln());
    (0..bar_count)
        .map(|bar| {
            let t0 = bar as f64 / bar_count as f64;
            let t1 = (bar + 1) as f64 / bar_count as f64;
            let f0 = (log_min + (log_max - log_min) * t0).exp();
            let f1 = (log_min + (log_max - log_min) * t1).exp();
            let center = (f0 * f1).sqrt();
            SpectrumBand {
                center_hz: center,
                low_bin: f0 * SPECTRUM_FFT_SIZE as f64 / sample_rate as f64,
                high_bin: f1 * SPECTRUM_FFT_SIZE as f64 / sample_rate as f64,
                tilt_gain: spectrum_band_tilt_gain(center),
            }
        })
        .collect()
}

/// 连续 Bin 幅值线性插值（`getInterpolatedMag`：索引钳 [1, maxBin−2]）。
pub fn spectrum_interpolated_mag(mags: &[f64], max_bin: usize, bin_index: f64) -> f64 {
    if mags.len() < 2 || max_bin < 3 {
        return 0.0;
    }
    let hi = (max_bin as i64 - 2).max(1);
    let idx = (bin_index as i64).clamp(1, hi) as usize;
    let frac = (bin_index - idx as f64).clamp(0.0, 1.0);
    let m0 = mags.get(idx).copied().unwrap_or(0.0);
    let m1 = mags.get(idx + 1).copied().unwrap_or(0.0);
    m0 * (1.0 - frac) + m1 * frac
}

/// 频带能量（窄带三点插值 / 宽带 RMS+峰值融合）。
pub fn spectrum_band_energy(mags: &[f64], band: &SpectrumBand, max_bin: usize) -> f64 {
    if band.high_bin - band.low_bin < 1.5 {
        let low = spectrum_interpolated_mag(mags, max_bin, band.low_bin);
        let center = spectrum_interpolated_mag(mags, max_bin, (band.low_bin + band.high_bin) * 0.5);
        let high = spectrum_interpolated_mag(mags, max_bin, band.high_bin);
        low * 0.25 + center * 0.50 + high * 0.25
    } else {
        let start = (band.low_bin.floor() as i64).clamp(1, max_bin as i64 - 1) as usize;
        let end = (band.high_bin.ceil() as i64).clamp(start as i64 + 1, max_bin as i64) as usize;
        let mut sum_sq = 0.0;
        let mut peak = 0.0f64;
        let mut count = 0usize;
        for bin in start..end.min(mags.len()) {
            let m = mags[bin];
            sum_sq += m * m;
            peak = peak.max(m);
            count += 1;
        }
        let rms = if count > 0 {
            (sum_sq / count as f64).sqrt()
        } else {
            0.0
        };
        let peak_weight = (band.center_hz / 4000.0).clamp(0.30, 0.70);
        rms * (1.0 - peak_weight) + peak * peak_weight
    }
}

/// 线性增益 → 显示高度（dBFS 标尺归一，下限 `kMinDisplayLevel`）。
pub fn spectrum_level_from_gain(raw_gain: f64) -> f64 {
    let db = if raw_gain > 1e-5 {
        20.0 * raw_gain.log10()
    } else {
        SPECTRUM_MIN_DB
    };
    let normalized = ((db - SPECTRUM_MIN_DB) / (SPECTRUM_MAX_DB - SPECTRUM_MIN_DB)).clamp(0.0, 1.0);
    normalized.max(SPECTRUM_MIN_DISPLAY_LEVEL)
}

/// 多声道一帧平均下混并归一（`sum/channels/32768`）。
pub fn spectrum_downmix_frame(frame: &[i16]) -> f64 {
    if frame.is_empty() {
        return 0.0;
    }
    let sum: i32 = frame.iter().map(|&s| i32::from(s)).sum();
    (f64::from(sum) / frame.len() as f64) / 32768.0
}

/// 彩虹柱色：色相 0→285（左红右紫），S=220 V=250（8-bit）。
pub fn spectrum_rainbow_color(index: usize, count: usize) -> Hsla {
    let span = if count <= 1 {
        0.0
    } else {
        index as f64 / (count - 1) as f64
    };
    let hue = (span * 285.0).round().clamp(0.0, 285.0);
    spectrum_hsv_color(hue, 220.0, 250.0)
}

fn spectrum_hsv_color(hue_deg: f64, sat_8bit: f64, val_8bit: f64) -> Hsla {
    let rgba = rgba_from_hsv(
        hue_deg / 360.0,
        sat_8bit / 255.0,
        val_8bit / 255.0,
        1.0,
    );
    DtkColor::from_rgba8(rgba[0], rgba[1], rgba[2], 255).to_hsla()
}

/// Qt `QColor::lighter(factor)`（`factor` 为百分比；HSV value × factor/100）。
pub fn spectrum_lighter(color: Hsla, factor: f64) -> Hsla {
    spectrum_scale_value(color, factor / 100.0)
}

/// Qt `QColor::darker(factor)`（`factor` 为百分比；HSV value × 100/factor）。
pub fn spectrum_darker(color: Hsla, factor: f64) -> Hsla {
    spectrum_scale_value(color, 100.0 / factor)
}

fn spectrum_scale_value(color: Hsla, factor: f64) -> Hsla {
    let rgba = Rgba::from(color);
    let to8 = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    let hsv = hsv_from_rgba([to8(rgba.r), to8(rgba.g), to8(rgba.b), to8(rgba.a)]);
    let out = rgba_from_hsv(
        hsv.h,
        hsv.s,
        (hsv.v * factor).clamp(0.0, 1.0),
        hsv.a,
    );
    DtkColor::from_rgba8(out[0], out[1], out[2], 255).to_hsla()
}

/// 峰值帽色：彩虹 = 同色相低饱和高亮；否则浅色主题加深、深色主题提亮。
pub fn spectrum_peak_color(index: usize, count: usize, rainbow: bool, dark: bool, bar: Hsla) -> Hsla {
    if rainbow {
        let span = if count <= 1 {
            0.0
        } else {
            index as f64 / (count - 1) as f64
        };
        let hue = (span * 285.0).round().clamp(0.0, 285.0);
        spectrum_hsv_color(hue, 130.0, 255.0)
    } else if dark {
        spectrum_lighter(bar, 135.0)
    } else {
        spectrum_darker(bar, 115.0)
    }
}

/// 柱体布局（paintEvent 逐式：整数宽度/居中偏移/水位线）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpectrumBarLayout {
    /// 水位线（倒影开 = 高/2，否则 高−2）。
    pub water_y: f64,
    /// 单柱宽（整数，至少 1）。
    pub bar_width: f64,
    /// 整体水平居中偏移。
    pub x_offset: f64,
    /// 柱体最大高度。
    pub max_bar_height: f64,
}

/// 布局计算：`barWidth = max(1, (w − gap×(n−1)) / n)`（整数除法语义）。
pub fn spectrum_bar_layout(
    width: f64,
    height: f64,
    bar_count: usize,
    bar_gap: f64,
    reflection: bool,
) -> SpectrumBarLayout {
    let count = bar_count.max(1);
    let water_y = if reflection {
        (height / 2.0).floor()
    } else {
        height - 2.0
    };
    let total_gap = bar_gap * (count.saturating_sub(1)) as f64;
    let bar_width = ((width - total_gap) / count as f64).floor().max(1.0);
    let used = bar_width * count as f64 + total_gap;
    let x_offset = ((width - used) / 2.0).floor();
    let max_bar_height = if reflection {
        (water_y - 10.0).max(8.0)
    } else {
        (height - 4.0).max(8.0)
    };
    SpectrumBarLayout {
        water_y,
        bar_width,
        x_offset,
        max_bar_height,
    }
}

/// 柱体显示高度：`max(2, int(value × max))`。
pub fn spectrum_bar_height(value: f64, max_bar_height: f64) -> f64 {
    (value * max_bar_height).floor().max(2.0)
}

/// 峰值帽帧数：`max(1, int(holdMs / (dt×1000)))`。
pub fn spectrum_peak_hold_frames(hold_ms: u64, dt: f64) -> u32 {
    ((hold_ms as f64 / (dt * 1000.0)) as u32).max(1)
}

/// 单柱动力学状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpectrumBarPhysics {
    /// 当前柱高（0..1）。
    pub height: f64,
    /// 下落速度。
    pub velocity: f64,
    /// 峰值帽高度。
    pub peak_height: f64,
    /// 峰值帽下落速度。
    pub peak_velocity: f64,
    /// 峰值帽剩余悬停帧数。
    pub peak_hold_frames: u32,
}

impl Default for SpectrumBarPhysics {
    /// Qt `BarPhysicsState` 成员缺省：柱高/峰值帽 = `kMinDisplayLevel`。
    fn default() -> Self {
        Self {
            height: SPECTRUM_MIN_DISPLAY_LEVEL,
            velocity: 0.0,
            peak_height: SPECTRUM_MIN_DISPLAY_LEVEL,
            peak_velocity: 0.0,
            peak_hold_frames: 0,
        }
    }
}

/// 动力学一步（`stepPhysics` 直译）；返回柱高是否有可感知变化。
pub fn spectrum_physics_step(
    physics: &mut [SpectrumBarPhysics],
    targets: &[f64],
    bars: &mut [f64],
    peak_caps: &mut [f64],
    dt: f64,
    gravity: f64,
    peak_cap_enabled: bool,
    hold_frames: u32,
) -> bool {
    let mut changed = false;
    let factor = (dt * SPECTRUM_ATTACK_SPEED).clamp(0.0, 1.0);
    let peak_drop_gravity = gravity * SPECTRUM_PEAK_DROP_FACTOR;

    for (i, p) in physics.iter_mut().enumerate() {
        let target = targets.get(i).copied().unwrap_or(SPECTRUM_MIN_DISPLAY_LEVEL);

        // 1. 柱体：上升冲刺 / 下降自由落体。
        if target > p.height {
            p.height += (target - p.height) * factor;
            p.velocity = 0.0;
        } else {
            p.velocity += gravity * dt;
            p.height -= p.velocity * dt;
            if p.height < target {
                p.height = target;
                p.velocity = 0.0;
            }
        }
        p.height = p.height.clamp(SPECTRUM_MIN_DISPLAY_LEVEL, 1.0);

        // 2. 浮动峰值帽。
        if peak_cap_enabled {
            if p.height >= p.peak_height {
                p.peak_height = p.height;
                p.peak_hold_frames = hold_frames;
                p.peak_velocity = 0.0;
            } else if p.peak_hold_frames > 0 {
                p.peak_hold_frames -= 1;
            } else {
                p.peak_velocity += peak_drop_gravity * dt;
                p.peak_height -= p.peak_velocity * dt;
                if p.peak_height < p.height {
                    p.peak_height = p.height;
                    p.peak_velocity = 0.0;
                }
            }
            p.peak_height = p.peak_height.clamp(SPECTRUM_MIN_DISPLAY_LEVEL, 1.0);
            if let Some(cap) = peak_caps.get_mut(i) {
                *cap = p.peak_height;
            }
        }

        if let Some(bar) = bars.get_mut(i) {
            if (p.height - *bar).abs() > 0.0005 {
                *bar = p.height;
                changed = true;
            }
        }
    }
    changed
}

/// 演示信号（gallery 用）：谐波 + 拍频 + 缓慢扫频 + 鼓点包络。
pub fn spectrum_demo_chunk(frame: u64, sample_rate: i32, dt: f64) -> Vec<i16> {
    let rate = spectrum_clamp_sample_rate(sample_rate) as f64;
    let count = (rate * dt).max(1.0) as usize;
    let t0 = frame as f64 * dt;
    (0..count)
        .map(|i| {
            let t = t0 + i as f64 / rate;
            let sweep = 220.0 + 180.0 * (t * 0.35).sin();
            let mut sample = 0.0;
            sample += 0.35 * (std::f64::consts::TAU * sweep * t).sin();
            sample += 0.22
                * (std::f64::consts::TAU * (sweep * 2.01) * t).sin()
                * (0.5 + 0.5 * (t * 1.7).sin());
            sample += 0.18
                * (std::f64::consts::TAU * 880.0 * t).sin()
                * (0.5 + 0.5 * (t * 3.1).sin()).max(0.0);
            sample += 0.10 * (std::f64::consts::TAU * 2400.0 * t).sin();
            let beat = (t * 2.0).fract();
            sample += (-beat * 12.0).exp() * 0.5 * (std::f64::consts::TAU * 60.0 * t).sin();
            (sample.clamp(-1.0, 1.0) * 32767.0) as i16
        })
        .collect()
}

// ---------------------------------------------------------------------------
// 状态实体
// ---------------------------------------------------------------------------

/// 频谱状态（配置 + PCM 窗口 + 频带 + 动力学）。
pub struct SpectrumState {
    /// 采样率（≥ 8000）。
    pub sample_rate: i32,
    /// 声道数（1..=8）。
    pub channel_count: usize,
    /// 柱数（8..=256）。
    pub bar_count: usize,
    /// 刷新间隔（ms）。
    pub refresh_interval_ms: u64,
    /// 倒影开关。
    pub reflection_enabled: bool,
    /// 倒影透明度（0..1）。
    pub reflection_opacity: f64,
    /// 柱间距（px）。
    pub bar_gap: f64,
    /// 柱圆角（px）。
    pub bar_radius: f64,
    /// 最低频率（Hz）。
    pub min_frequency: f64,
    /// 最高频率（Hz）。
    pub max_frequency: f64,
    /// 显式强调色（None = 跟随主题 Highlight）。
    pub accent_color: Option<Hsla>,
    /// 彩虹模式。
    pub rainbow_enabled: bool,
    /// 峰值帽开关。
    pub peak_cap_enabled: bool,
    /// 峰值帽悬停（ms）。
    pub peak_cap_hold_ms: u64,
    /// 峰值帽高度（px）。
    pub peak_cap_height: f64,
    /// 重力加速度。
    pub gravity: f64,

    pcm_samples: Vec<f64>,
    window: Vec<f64>,
    bands: Vec<SpectrumBand>,
    targets: Vec<f64>,
    bars: Vec<f64>,
    peak_caps: Vec<f64>,
    physics: Vec<SpectrumBarPhysics>,
    empty_chunks: u32,
    last_tick: Option<Instant>,
    running: bool,
    epoch: u64,
}

impl SpectrumState {
    /// 缺省构造（ExSpectrumWidget 构造器逐字）。
    pub fn new() -> Self {
        let bar_count = SPECTRUM_DEFAULT_BAR_COUNT;
        let mut state = Self {
            sample_rate: 44100,
            channel_count: SPECTRUM_DEFAULT_CHANNEL_COUNT,
            bar_count,
            refresh_interval_ms: SPECTRUM_DEFAULT_REFRESH_MS,
            reflection_enabled: true,
            reflection_opacity: SPECTRUM_DEFAULT_REFLECTION_OPACITY,
            bar_gap: SPECTRUM_DEFAULT_BAR_GAP,
            bar_radius: SPECTRUM_DEFAULT_BAR_RADIUS,
            min_frequency: SPECTRUM_DEFAULT_MIN_FREQUENCY,
            max_frequency: SPECTRUM_DEFAULT_MAX_FREQUENCY,
            accent_color: None,
            rainbow_enabled: SPECTRUM_DEFAULT_RAINBOW,
            peak_cap_enabled: true,
            peak_cap_hold_ms: SPECTRUM_DEFAULT_PEAK_HOLD_MS,
            peak_cap_height: SPECTRUM_DEFAULT_PEAK_HEIGHT,
            gravity: SPECTRUM_DEFAULT_GRAVITY,
            pcm_samples: Vec::new(),
            window: spectrum_hann_window(SPECTRUM_FFT_SIZE),
            bands: Vec::new(),
            targets: vec![SPECTRUM_MIN_DISPLAY_LEVEL; bar_count],
            bars: vec![SPECTRUM_MIN_DISPLAY_LEVEL; bar_count],
            peak_caps: vec![SPECTRUM_MIN_DISPLAY_LEVEL; bar_count],
            physics: vec![SpectrumBarPhysics::default(); bar_count],
            empty_chunks: 0,
            last_tick: None,
            running: false,
            epoch: 0,
        };
        state.rebuild_bands();
        state
    }

    // —— 读取（Qt bars()/peakCaps()）——

    /// 当前平滑后的柱高（0..1）。
    pub fn bars(&self) -> &[f64] {
        &self.bars
    }

    /// 当前峰值帽高度（0..1）。
    pub fn peak_caps(&self) -> &[f64] {
        &self.peak_caps
    }

    /// tick 循环是否在跑。
    pub fn is_running(&self) -> bool {
        self.running
    }

    // —— 配置 setter（钳制 + 重建 + notify）——

    /// 采样率（≥ 8000）。
    pub fn set_sample_rate(&mut self, value: i32, cx: &mut Context<Self>) {
        let value = spectrum_clamp_sample_rate(value);
        if self.sample_rate == value {
            return;
        }
        self.sample_rate = value;
        self.rebuild_bands();
        cx.notify();
    }

    /// 声道数（1..=8）。
    pub fn set_channel_count(&mut self, value: usize, cx: &mut Context<Self>) {
        let value = spectrum_clamp_channel_count(value);
        if self.channel_count == value {
            return;
        }
        self.channel_count = value;
        cx.notify();
    }

    /// 柱数（8..=256；重建存储与频带）。
    pub fn set_bar_count(&mut self, value: usize, cx: &mut Context<Self>) {
        let value = spectrum_clamp_bar_count(value);
        if self.bar_count == value {
            return;
        }
        self.bar_count = value;
        self.targets = vec![SPECTRUM_MIN_DISPLAY_LEVEL; value];
        self.bars = vec![SPECTRUM_MIN_DISPLAY_LEVEL; value];
        self.peak_caps = vec![SPECTRUM_MIN_DISPLAY_LEVEL; value];
        self.physics = vec![SpectrumBarPhysics::default(); value];
        self.rebuild_bands();
        cx.notify();
    }

    /// 刷新间隔（8..=1000 ms）。
    pub fn set_refresh_interval_ms(&mut self, value: u64, cx: &mut Context<Self>) {
        let value = spectrum_clamp_refresh_ms(value);
        if self.refresh_interval_ms == value {
            return;
        }
        self.refresh_interval_ms = value;
        cx.notify();
    }

    /// 倒影开关。
    pub fn set_reflection_enabled(&mut self, value: bool, cx: &mut Context<Self>) {
        if self.reflection_enabled == value {
            return;
        }
        self.reflection_enabled = value;
        cx.notify();
    }

    /// 倒影透明度（0..1）。
    pub fn set_reflection_opacity(&mut self, value: f64, cx: &mut Context<Self>) {
        if !value.is_finite() {
            return;
        }
        let value = spectrum_clamp_reflection_opacity(value);
        if self.reflection_opacity == value {
            return;
        }
        self.reflection_opacity = value;
        cx.notify();
    }

    /// 柱间距（0..20 px）。
    pub fn set_bar_gap(&mut self, value: f64, cx: &mut Context<Self>) {
        if !value.is_finite() {
            return;
        }
        let value = spectrum_clamp_bar_gap(value);
        if self.bar_gap == value {
            return;
        }
        self.bar_gap = value;
        cx.notify();
    }

    /// 柱圆角（0..16 px）。
    pub fn set_bar_radius(&mut self, value: f64, cx: &mut Context<Self>) {
        if !value.is_finite() {
            return;
        }
        let value = spectrum_clamp_bar_radius(value);
        if self.bar_radius == value {
            return;
        }
        self.bar_radius = value;
        cx.notify();
    }

    /// 最低频率（钳到 [10, max−100]）。
    pub fn set_min_frequency(&mut self, value: f64, cx: &mut Context<Self>) {
        if !value.is_finite() {
            return;
        }
        let value = spectrum_clamp_min_frequency(value, self.max_frequency);
        if self.min_frequency == value {
            return;
        }
        self.min_frequency = value;
        self.rebuild_bands();
        cx.notify();
    }

    /// 最高频率（≥ min+100）。
    pub fn set_max_frequency(&mut self, value: f64, cx: &mut Context<Self>) {
        if !value.is_finite() {
            return;
        }
        let value = spectrum_clamp_max_frequency(value, self.min_frequency);
        if self.max_frequency == value {
            return;
        }
        self.max_frequency = value;
        self.rebuild_bands();
        cx.notify();
    }

    /// 显式强调色（None = 跟随主题）。
    pub fn set_accent_color(&mut self, value: Option<Hsla>, cx: &mut Context<Self>) {
        if self.accent_color == value {
            return;
        }
        self.accent_color = value;
        cx.notify();
    }

    /// 彩虹模式。
    pub fn set_rainbow_enabled(&mut self, value: bool, cx: &mut Context<Self>) {
        if self.rainbow_enabled == value {
            return;
        }
        self.rainbow_enabled = value;
        cx.notify();
    }

    /// 峰值帽开关。
    pub fn set_peak_cap_enabled(&mut self, value: bool, cx: &mut Context<Self>) {
        if self.peak_cap_enabled == value {
            return;
        }
        self.peak_cap_enabled = value;
        cx.notify();
    }

    /// 峰值帽悬停（0..2000 ms）。
    pub fn set_peak_cap_hold_ms(&mut self, value: u64, cx: &mut Context<Self>) {
        let value = spectrum_clamp_peak_hold_ms(value);
        if self.peak_cap_hold_ms == value {
            return;
        }
        self.peak_cap_hold_ms = value;
        cx.notify();
    }

    /// 峰值帽高度（1..16 px）。
    pub fn set_peak_cap_height(&mut self, value: f64, cx: &mut Context<Self>) {
        if !value.is_finite() {
            return;
        }
        let value = spectrum_clamp_peak_height(value);
        if self.peak_cap_height == value {
            return;
        }
        self.peak_cap_height = value;
        cx.notify();
    }

    /// 重力（0.5..50）。
    pub fn set_gravity(&mut self, value: f64, cx: &mut Context<Self>) {
        if !value.is_finite() {
            return;
        }
        let value = spectrum_clamp_gravity(value);
        if self.gravity == value {
            return;
        }
        self.gravity = value;
        cx.notify();
    }

    // —— 输入与运行 ——

    /// 推送 16-bit PCM（按 `channels` 帧交错；>0 且不同则更新声道数）。
    pub fn push_pcm_i16(&mut self, samples: &[i16], channels: usize, cx: &mut Context<Self>) {
        if channels > 0 && channels != self.channel_count {
            self.channel_count = spectrum_clamp_channel_count(channels);
        }
        let channels = self.channel_count.max(1);
        for frame in samples.chunks_exact(channels) {
            self.pcm_samples.push(spectrum_downmix_frame(frame));
        }
        if self.pcm_samples.len() > SPECTRUM_MAX_BUFFER {
            let excess = self.pcm_samples.len() - SPECTRUM_MAX_BUFFER;
            self.pcm_samples.drain(..excess);
        }
        self.empty_chunks = 0;
        self.ensure_tick(cx);
    }

    /// 推送小端 16-bit PCM 字节流（Qt `pushAudioData(QByteArray)` 对应口）。
    pub fn push_pcm_le_bytes(&mut self, bytes: &[u8], channels: usize, cx: &mut Context<Self>) {
        let samples: Vec<i16> = bytes
            .chunks_exact(2)
            .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        self.push_pcm_i16(&samples, channels, cx);
    }

    /// 清空缓冲与显示（`clear()`）。
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.pcm_samples.clear();
        self.empty_chunks = 0;
        self.targets.fill(SPECTRUM_MIN_DISPLAY_LEVEL);
        self.bars.fill(SPECTRUM_MIN_DISPLAY_LEVEL);
        self.peak_caps.fill(SPECTRUM_MIN_DISPLAY_LEVEL);
        self.physics.fill(SpectrumBarPhysics::default());
        cx.notify();
    }

    /// 一次刷新（`updateSpectrum` 直译）。
    fn update_spectrum(&mut self) {
        if self.pcm_samples.is_empty() {
            self.empty_chunks += 1;
            if self.empty_chunks >= SPECTRUM_EMPTY_CHUNKS {
                if self.empty_chunks == SPECTRUM_EMPTY_CHUNKS {
                    self.pcm_samples.clear();
                }
                self.targets.fill(SPECTRUM_MIN_DISPLAY_LEVEL);
                return;
            }
        }
        if self.pcm_samples.len() < SPECTRUM_FFT_SIZE {
            self.targets.fill(SPECTRUM_MIN_DISPLAY_LEVEL);
            return;
        }
        let start = self.pcm_samples.len() - SPECTRUM_FFT_SIZE;
        let windowed: Vec<f64> = self
            .pcm_samples
            .iter()
            .skip(start)
            .zip(self.window.iter())
            .map(|(sample, w)| sample * w)
            .collect();
        let mags = spectrum_fft_magnitudes(&windowed);
        let max_bin = SPECTRUM_FFT_SIZE / 2;
        for (bar, band) in self.bands.iter().enumerate() {
            if bar >= self.targets.len() {
                break;
            }
            let blended = spectrum_band_energy(&mags, band, max_bin);
            let amplitude = blended * 2.0 / SPECTRUM_FFT_SIZE as f64;
            self.targets[bar] = spectrum_level_from_gain(amplitude * band.tilt_gain);
        }
    }

    fn has_motion(&self) -> bool {
        self.physics.iter().zip(self.targets.iter()).any(|(p, target)| {
            (p.height - target).abs() > 0.0005
                || p.peak_hold_frames > 0
                || p.peak_velocity.abs() > 0.0005
        })
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let dt = match self.last_tick {
            Some(last) => (now.duration_since(last).as_secs_f64()).clamp(0.004, 0.050),
            None => 0.016,
        };
        self.last_tick = Some(now);

        self.update_spectrum();
        let hold_frames = spectrum_peak_hold_frames(self.peak_cap_hold_ms, dt);
        spectrum_physics_step(
            &mut self.physics,
            &self.targets,
            &mut self.bars,
            &mut self.peak_caps,
            dt,
            self.gravity,
            self.peak_cap_enabled,
            hold_frames,
        );
        self.running = self.has_motion() || !self.pcm_samples.is_empty();
        cx.notify();
    }

    /// 按需启动 tick 循环（静止不耗帧）。
    fn ensure_tick(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        self.running = true;
        self.last_tick = None;
        self.epoch = self.epoch.wrapping_add(1);
        let epoch = self.epoch;
        cx.spawn(async move |this, cx| {
            loop {
                let interval = match this.read_with(cx, |s: &SpectrumState, _| s.refresh_interval_ms) {
                    Ok(ms) => ms,
                    Err(_) => break,
                };
                cx.background_executor()
                    .timer(Duration::from_millis(interval))
                    .await;
                let keep = this.update(cx, |s, cx| {
                    if s.epoch != epoch {
                        return false;
                    }
                    s.tick(cx);
                    s.running && s.epoch == epoch
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn rebuild_bands(&mut self) {
        self.bands = spectrum_band_definitions(
            self.bar_count,
            self.sample_rate,
            self.min_frequency,
            self.max_frequency,
        );
    }
}

impl Default for SpectrumState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// 元素
// ---------------------------------------------------------------------------

/// 只读频谱控件（ExSpectrumWidget 语义直译）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct SpectrumWidget {
    id: ElementId,
    state: Entity<SpectrumState>,
    width: Option<f64>,
    height: Option<f64>,
}

impl SpectrumWidget {
    /// 创建频谱控件（缺省尺寸 = sizeHint 640×160）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<SpectrumState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            width: None,
            height: None,
        }
    }

    /// 显式尺寸（逻辑 px）。
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }
}

impl RenderOnce for SpectrumWidget {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_theme().color_type().is_dark();
        let st = self.state.read(cx);

        let accent = st
            .accent_color
            .unwrap_or_else(|| p.q(ColorGroup::Normal, Role::Highlight).to_hsla());
        let background = p.q(ColorGroup::Normal, Role::Window).to_hsla();
        let text = p.q(ColorGroup::Normal, Role::WindowText);

        let bar_count = st.bar_count;
        let bars = st.bars.clone();
        let peak_caps = st.peak_caps.clone();
        let (bar_gap, bar_radius) = (st.bar_gap, st.bar_radius);
        let reflection = st.reflection_enabled;
        let reflection_opacity = st.reflection_opacity;
        let rainbow = st.rainbow_enabled;
        let peak_enabled = st.peak_cap_enabled;
        let peak_height = st.peak_cap_height;

        let width = self.width.unwrap_or(SPECTRUM_DEFAULT_WIDTH);
        let height = self.height.unwrap_or(SPECTRUM_DEFAULT_HEIGHT);
        let layout = spectrum_bar_layout(width, height, bar_count, bar_gap, reflection);
        let cap_h = peak_height.clamp(1.0, 4.0);
        let divider = Hsla {
            a: if dark { 20.0 / 255.0 } else { 30.0 / 255.0 },
            ..text.to_hsla()
        };

        let bars_layer = (0..bar_count).map(|i| {
            let x = layout.x_offset + i as f64 * (layout.bar_width + bar_gap);
            let value = bars.get(i).copied().unwrap_or(SPECTRUM_MIN_DISPLAY_LEVEL);
            let bar_height = spectrum_bar_height(value, layout.max_bar_height);
            let top = layout.water_y - bar_height;
            let bar_color = if rainbow {
                spectrum_rainbow_color(i, bar_count)
            } else {
                accent
            };
            let peak_color = spectrum_peak_color(i, bar_count, rainbow, dark, bar_color);
            let peak_value = peak_caps.get(i).copied().unwrap_or(SPECTRUM_MIN_DISPLAY_LEVEL);
            let peak_y = layout.water_y - (peak_value * layout.max_bar_height).floor();
            let reflect_height = (bar_height * 0.92).floor().max(2.0);

            let mut cell = div()
                .absolute()
                .left(px(x as f32))
                .top(px(top as f32))
                .w(px(layout.bar_width as f32))
                .h(px(bar_height as f32))
                .rounded(px(bar_radius as f32))
                .bg(bar_color);

            if peak_enabled && peak_y <= layout.water_y - bar_height - cap_h {
                cell = cell.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px((peak_y - top) as f32))
                        .w(px(layout.bar_width as f32))
                        .h(px(cap_h as f32))
                        .rounded(px(1.0))
                        .bg(peak_color),
                );
            }

            if reflection && reflection_opacity > 0.001 {
                let top_alpha = Hsla {
                    a: reflection_opacity.clamp(0.0, 1.0) as f32,
                    ..bar_color
                };
                let bottom_alpha = Hsla {
                    a: 0.0,
                    ..bar_color
                };
                let mirror = div()
                    .absolute()
                    .left(px(x as f32))
                    .top(px((layout.water_y + 1.0) as f32))
                    .w(px(layout.bar_width as f32))
                    .h(px(reflect_height as f32))
                    .rounded(px(bar_radius as f32))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(top_alpha, 0.0),
                        linear_color_stop(bottom_alpha, 1.0),
                    ));
                cell = cell.child(mirror);

                let peak_reflect_y = layout.water_y
                    + 1.0
                    + (peak_value * layout.max_bar_height * 0.92).floor();
                if peak_enabled && peak_reflect_y >= layout.water_y + 1.0 + reflect_height + cap_h {
                    let cap_mirror = Hsla {
                        a: (reflection_opacity * 180.0 / 255.0).clamp(0.0, 1.0) as f32,
                        ..peak_color
                    };
                    cell = cell.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px((peak_reflect_y - top) as f32))
                            .w(px(layout.bar_width as f32))
                            .h(px(cap_h as f32))
                            .rounded(px(1.0))
                            .bg(cap_mirror),
                    );
                }
            }
            cell
        });

        let id = self.id.clone();
        let a11y_id = a11y::id("spectrum", &id.to_string());
        div()
            .id(id)
            .a11y_role(a11y::Role::Image)
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_SPECTRUM))
            .relative()
            .overflow_hidden()
            .w(px(width as f32))
            .h(px(height as f32))
            .flex_shrink_0()
            .bg(background)
            .children(bars_layer)
            .when(reflection, |el| {
                el.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(layout.water_y as f32))
                        .w(px(width as f32))
                        .h(px(1.0))
                        .bg(divider),
                )
            })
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
    fn clamps_match_qt_setters() {
        assert_eq!(spectrum_clamp_sample_rate(100), 8000);
        assert_eq!(spectrum_clamp_sample_rate(48000), 48000);
        assert_eq!(spectrum_clamp_channel_count(0), 1);
        assert_eq!(spectrum_clamp_channel_count(9), 8);
        assert_eq!(spectrum_clamp_bar_count(1), 8);
        assert_eq!(spectrum_clamp_bar_count(999), 256);
        assert_eq!(spectrum_clamp_refresh_ms(1), 8);
        assert_eq!(spectrum_clamp_refresh_ms(5000), 1000);
        assert_eq!(spectrum_clamp_bar_gap(-1.0), 0.0);
        assert_eq!(spectrum_clamp_bar_gap(99.0), 20.0);
        assert_eq!(spectrum_clamp_bar_radius(99.0), 16.0);
        assert_eq!(spectrum_clamp_min_frequency(5.0, 16000.0), 10.0);
        assert_eq!(spectrum_clamp_min_frequency(15950.0, 16000.0), 15900.0);
        assert_eq!(spectrum_clamp_max_frequency(10.0, 60.0), 160.0);
        assert_eq!(spectrum_clamp_reflection_opacity(2.0), 1.0);
        assert_eq!(spectrum_clamp_peak_hold_ms(9000), 2000);
        assert_eq!(spectrum_clamp_peak_height(0.0), 1.0);
        assert_eq!(spectrum_clamp_gravity(0.0), 0.5);
        assert_eq!(spectrum_clamp_gravity(100.0), 50.0);
    }

    #[test]
    fn hann_window_shape() {
        let w = spectrum_hann_window(5);
        assert_eq!(w.len(), 5);
        approx(w[0], 0.0, 1e-12);
        approx(w[2], 1.0, 1e-12);
        approx(w[4], 0.0, 1e-12);
        approx(w[1], w[3], 1e-12);
        assert_eq!(spectrum_hann_window(1), vec![1.0]);
    }

    #[test]
    fn fft_impulse_is_flat() {
        let mut input = vec![0.0; 64];
        input[0] = 1.0;
        let mags = spectrum_fft_magnitudes(&input);
        assert_eq!(mags.len(), 33);
        for m in mags {
            approx(m, 1.0, 1e-9);
        }
    }

    #[test]
    fn fft_sine_peaks_at_bin() {
        let n = 64;
        let bin = 4;
        let input: Vec<f64> = (0..n)
            .map(|i| (std::f64::consts::TAU * bin as f64 * i as f64 / n as f64).sin())
            .collect();
        let mags = spectrum_fft_magnitudes(&input);
        approx(mags[bin], n as f64 / 2.0, 1e-9);
        approx(mags[bin + 1], 0.0, 1e-9);
    }

    #[test]
    fn fft_pads_to_power_of_two() {
        let mags = spectrum_fft_magnitudes(&[1.0, 0.0, 0.0]);
        assert_eq!(mags.len(), 3); // n = 4 → 0..=2
        approx(mags[0], 1.0, 1e-9);
    }

    #[test]
    fn band_definitions_are_log_spaced_and_tilted() {
        let bands = spectrum_band_definitions(64, 44100, 60.0, 16000.0);
        assert_eq!(bands.len(), 64);
        approx(bands[0].center_hz, (60.0f64 * 60.0 * (16000.0 / 60.0f64).powf(1.0 / 64.0)).sqrt(), 1e-6);
        assert!(bands.windows(2).all(|w| w[0].center_hz < w[1].center_hz));
        assert!(bands.iter().all(|b| b.low_bin < b.high_bin));
        // 窄低频带 < 1.5 bin。
        assert!(bands[0].high_bin - bands[0].low_bin < 1.5);
        // 1kHz 处频倾 0 dB。
        approx(spectrum_band_tilt_gain(1000.0), 1.0, 1e-12);
        // 上限 +9 dB = 2.82x，下限 −6 dB。
        approx(spectrum_band_tilt_gain(16000.0), 10.0f64.powf(9.0 / 20.0), 1e-9);
        approx(spectrum_band_tilt_gain(100.0), 10.0f64.powf(-6.0 / 20.0), 1e-9);
    }

    #[test]
    fn interpolated_magnitude_is_linear() {
        let mags = vec![0.0, 10.0, 20.0, 30.0];
        approx(spectrum_interpolated_mag(&mags, 3, 1.0), 10.0, 1e-12);
        approx(spectrum_interpolated_mag(&mags, 3, 1.5), 15.0, 1e-12);
        approx(spectrum_interpolated_mag(&mags, 3, 0.0), 10.0, 1e-12); // 钳到 1
    }

    #[test]
    fn band_energy_uses_rms_and_peak() {
        let mags = vec![0.0, 3.0, 4.0, 0.0];
        let band = SpectrumBand {
            center_hz: 1000.0,
            low_bin: 1.0,
            high_bin: 3.0,
            tilt_gain: 1.0,
        };
        let energy = spectrum_band_energy(&mags, &band, 3);
        let rms = (25.0f64 / 2.0).sqrt();
        let peak_weight = (1000.0f64 / 4000.0).clamp(0.30, 0.70);
        approx(energy, rms * (1.0 - peak_weight) + 4.0 * peak_weight, 1e-12);
    }

    #[test]
    fn level_uses_dbfs_scale() {
        approx(spectrum_level_from_gain(0.1), (-20.0 + 54.0) / 51.0, 1e-12);
        approx(spectrum_level_from_gain(1.0), 1.0, 1e-12);
        approx(spectrum_level_from_gain(1e-9), SPECTRUM_MIN_DISPLAY_LEVEL, 1e-12);
    }

    #[test]
    fn downmix_averages_channels() {
        approx(spectrum_downmix_frame(&[16384, -16384]), 0.0, 1e-12);
        approx(spectrum_downmix_frame(&[32767]), 32767.0 / 32768.0, 1e-12);
        approx(spectrum_downmix_frame(&[]), 0.0, 1e-12);
    }

    #[test]
    fn rainbow_hue_stops_at_285() {
        let first = spectrum_rainbow_color(0, 64);
        let last = spectrum_rainbow_color(63, 64);
        let mid = spectrum_rainbow_color(32, 64);
        approx(mid.h as f64, (32.0f64 / 63.0 * 285.0).round() / 360.0, 1e-6);
        assert!(last.h > first.h);
        assert!(last.h <= 285.0 / 360.0 + 1e-6);
        let single = spectrum_rainbow_color(0, 1);
        approx(single.h as f64, 0.0, 1e-9);
    }

    #[test]
    fn peak_color_branches() {
        let bar = spectrum_rainbow_color(10, 64);
        let rainbow = spectrum_peak_color(10, 64, true, true, bar);
        // 同色相，但 8-bit RGB 量化后再取 HSV 会有一个量化步的偏差。
        approx(rainbow.h as f64, bar.h as f64, 1e-3);
        let light_theme = spectrum_peak_color(10, 64, false, false, bar);
        let dark_theme = spectrum_peak_color(10, 64, false, true, bar);
        assert!(light_theme.l < bar.l);
        assert!(dark_theme.l > bar.l);
    }

    #[test]
    fn bar_layout_matches_qt_integer_math() {
        let with_reflection = spectrum_bar_layout(640.0, 160.0, 64, 2.0, true);
        assert_eq!(with_reflection.water_y, 80.0);
        assert_eq!(with_reflection.bar_width, 8.0);
        assert_eq!(with_reflection.x_offset, 1.0);
        assert_eq!(with_reflection.max_bar_height, 70.0);

        let without = spectrum_bar_layout(640.0, 160.0, 64, 2.0, false);
        assert_eq!(without.water_y, 158.0);
        assert_eq!(without.max_bar_height, 156.0);

        let tiny = spectrum_bar_layout(10.0, 80.0, 64, 2.0, true);
        assert_eq!(tiny.bar_width, 1.0);
        assert_eq!(tiny.max_bar_height, 30.0);
    }

    #[test]
    fn bar_height_has_minimum_two() {
        assert_eq!(spectrum_bar_height(0.0, 70.0), 2.0);
        assert_eq!(spectrum_bar_height(0.5, 70.0), 35.0);
        assert_eq!(spectrum_bar_height(1.0, 70.0), 70.0);
    }

    #[test]
    fn peak_hold_frames_from_ms() {
        assert_eq!(spectrum_peak_hold_frames(200, 0.016), 12);
        assert_eq!(spectrum_peak_hold_frames(0, 0.016), 1);
        assert_eq!(spectrum_peak_hold_frames(200, 0.050), 4);
    }

    #[test]
    fn physics_attacks_toward_target() {
        let mut physics = vec![SpectrumBarPhysics::default()];
        let targets = vec![1.0];
        let mut bars = vec![SPECTRUM_MIN_DISPLAY_LEVEL];
        let mut caps = vec![SPECTRUM_MIN_DISPLAY_LEVEL];
        let changed = spectrum_physics_step(
            &mut physics,
            &targets,
            &mut bars,
            &mut caps,
            0.016,
            4.2,
            false,
            1,
        );
        assert!(changed);
        let expected = SPECTRUM_MIN_DISPLAY_LEVEL + (1.0 - SPECTRUM_MIN_DISPLAY_LEVEL) * 0.448;
        approx(physics[0].height, expected, 1e-12);
        approx(bars[0], expected, 1e-12);
    }

    #[test]
    fn physics_falls_with_gravity() {
        let mut physics = vec![SpectrumBarPhysics {
            height: 1.0,
            ..Default::default()
        }];
        let targets = vec![0.0];
        let mut bars = vec![1.0];
        let mut caps = vec![1.0];
        for _ in 0..200 {
            spectrum_physics_step(
                &mut physics,
                &targets,
                &mut bars,
                &mut caps,
                0.016,
                4.2,
                false,
                1,
            );
        }
        approx(physics[0].height, SPECTRUM_MIN_DISPLAY_LEVEL, 1e-12);
    }

    #[test]
    fn physics_peak_cap_holds_then_drops() {
        let mut physics = vec![SpectrumBarPhysics {
            height: 0.3,
            peak_height: 0.5,
            peak_hold_frames: 2,
            ..Default::default()
        }];
        let targets = vec![0.0];
        let mut bars = vec![0.3];
        let mut caps = vec![0.5];
        // 悬停期：peak 不变。
        spectrum_physics_step(&mut physics, &targets, &mut bars, &mut caps, 0.016, 4.2, true, 2);
        approx(physics[0].peak_height, 0.5, 1e-12);
        assert_eq!(physics[0].peak_hold_frames, 1);
        // 悬停结束：hold 归零这一步仍不落，下一帧才飘落。
        spectrum_physics_step(&mut physics, &targets, &mut bars, &mut caps, 0.016, 4.2, true, 2);
        assert_eq!(physics[0].peak_hold_frames, 0);
        approx(physics[0].peak_height, 0.5, 1e-12);
        spectrum_physics_step(&mut physics, &targets, &mut bars, &mut caps, 0.016, 4.2, true, 2);
        assert!(physics[0].peak_height < 0.5);
        approx(caps[0], physics[0].peak_height, 1e-12);
    }

    #[test]
    fn demo_chunk_is_bounded_and_audible() {
        let chunk = spectrum_demo_chunk(10, 44100, 0.016);
        assert_eq!(chunk.len(), 705);
        assert!(chunk.iter().any(|&s| s.abs() > 1000));
        assert!(chunk.iter().all(|&s| s > i16::MIN && s < i16::MAX));
    }
}
