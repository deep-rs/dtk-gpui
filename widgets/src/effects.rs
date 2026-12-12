//! DTK 进度特效族（T23）——DWaterProgress / DTickEffect。
//!
//! 真值来源：
//! - 水波进度：`dtkwidget/src/widgets/dwaterprogress.cpp`
//!   - 最小尺寸 100×100；水波贴图尺寸 = 500% 宽 × 110% 高（`resizePixmap`）；
//!     贴图资源 `water_front/water_back` = 同一波峰路径（383×115），
//!     浅色 #01C4FF / #007DFF，深色 #0172FF / #0031A7（builtin 图标主题）。
//!   - 33ms 定时器：front 左移 40%/s、back 右移 60%/s；front 越过 −4w 重置到 w，
//!     back 越过 5w 重置到 0 → 周期 12.5s / 8.33s（最小公倍数 25s）。
//!   - 水面 y = (100 − value − 10)% × h（value=50 时水面在 40% 高）；
//!     水位以上画竖直线性渐变圆（#1F08FF 不透明 → #50FFF7 alpha 0.28），
//!     之后叠加 back/front 波层（各两份横向平铺）。
//!   - 气泡 3 个：size 7/8/11、xSpeed −1.8/1.2/0.8、ySpeed 0.6/1.0/1.6；
//!     y 方向 25×ySpeed %/s 上浮，越过 value 归零；x = sin(y/100·2π)·18·xSpeed+50；
//!     仅 value > 30 绘制，白色 30% 椭圆。
//!   - 文本白色：value==100 时字号 35% h、水平居中；否则字号 40% h，
//!     数字框左缘 22.5% w、宽 max(文本, 45% w)，`%` 字号减半、贴数字框右侧。
//!     整体再做圆形（椭圆）遮罩；控件自带 (0,6) blur 12 的 #0199F8 alpha .25 投影。
//! - 圆环进度：已迁 [`crate::progress`]（T4 增强：title/format/center/
//!   文本样式；几何/绘制真值原样保留在该模块文档）。
//! - 跑马灯：`dtickeffect.cpp`——QGraphicsEffect 把控件快照画两份，
//!   位置 (p, p−size)；动画 p 从 (x,y) 线性到 (±w, y)/(x, ±h)，
//!   时长 = int(内容长 / fixPixel) × 1000ms（默认 30px/s），无限循环；
//!   play/stop/pause/resume 对应动画状态；方向四向见 [`TickDirection`]。
//!
//! gpui 侧差异（记录在案）：
//! - 无 QPainter 合成：水波用 canvas 路径直接绘制，并按椭圆边界逐列交集
//!   （等价于 Qt 的圆形遮罩），不依赖 overflow 圆角裁切。
//! - 水波贴图 SVG 路径在编译期采样为 [`WAVE_Y_TABLE`]（0.5 单位步长），
//!   运行时线性插值——避免引入 SVG 解析/栅格化依赖。
//! - 圆环按 Qt 的 QRect 怪癖计算椭圆几何（非正方形时 Qt 也是椭圆）。
//! - 跑马灯用 `with_animation` 位移两份内容副本；内容构造器会被调用两次，
//!   因此内容应为无状态、无 ElementId 的元素（否则两份副本 id 冲突）。

use std::f64::consts::PI;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, point, px, Animation, AnimationExt as _, AnyElement, App, ElementId, Entity,
    FontWeight, Hsla, IntoElement, PathBuilder, RenderOnce, SharedString, Window,
};

use crate::a11y::{self, A11yExt as _};
use theme::color::DtkColor;
use theme::palette::{ColorGroup, Role};
use theme::ActiveDtkTheme;

// ---------------------------------------------------------------------------
// DWaterProgress 规格
// ---------------------------------------------------------------------------

/// `DWaterProgress` 最小尺寸（`setMinimumSize(100, 100)`）。
pub const WATER_MIN_SIZE: f64 = 100.0;

/// 水波贴图宽度 = 控件宽的 500%（`waterWidth = 500 * w / 100`）。
pub const WATER_IMAGE_WIDTH_RATIO: f64 = 5.0;

/// 水波贴图高度 = 控件高的 110%（`waterHeight = 110 * h / 100`）。
pub const WATER_IMAGE_HEIGHT_RATIO: f64 = 1.1;

/// 定时器间隔（`interval = 33`）。
pub const WATER_TIMER_MS: f64 = 33.0;

/// front 波层每秒左移的比例（`40.0 / (1000.0 / interval)` → 40%/s）。
pub const WATER_FRONT_SPEED: f64 = 0.40;

/// back 波层每秒右移的比例（90%/s 注释，实际 `60.0 / (1000.0 / interval)` → 60%/s）。
pub const WATER_BACK_SPEED: f64 = 0.60;

/// 气泡上浮速度（%/s，`speed = 25 / (1000.0 / interval)`）。
pub const WATER_POP_SPEED: f64 = 25.0;

/// 水波动画共同周期（s）：front 12.5s、back 25/3s 的最小公倍数。
pub const WATER_ANIMATION_CYCLE_S: f64 = 25.0;

/// 水波 SVG 原始宽（viewBox 0 0 383 115）。
pub const WATER_SVG_WIDTH: f64 = 383.0;

/// 水波 SVG 原始高。
pub const WATER_SVG_HEIGHT: f64 = 115.0;

/// 气泡定义（顺序与 `DWaterProgressPrivate` 构造一致）。
pub const WATER_POPS: [(f64, f64, f64); 3] = [
    (7.0, -1.8, 0.6),
    (8.0, 1.2, 1.0),
    (11.0, 0.8, 1.6),
];

/// 渐变圆起点色 `#1F08FF`（不透明）。
pub fn water_gradient_start() -> DtkColor {
    DtkColor::from_hex("#1F08FF").expect("valid hex")
}

/// 渐变圆终点色 `#50FFF7`（alpha 0.28）。
pub fn water_gradient_end() -> DtkColor {
    let mut c = DtkColor::from_hex("#50FFF7").expect("valid hex");
    c.a = 0.28;
    c
}

/// 波层颜色：浅色 front #01C4FF / back #007DFF；深色 front #0172FF / back #0031A7。
pub fn water_wave_color(dark: bool, front: bool) -> DtkColor {
    match (dark, front) {
        (false, true) => DtkColor::from_hex("#01C4FF").expect("valid hex"),
        (false, false) => DtkColor::from_hex("#007DFF").expect("valid hex"),
        (true, true) => DtkColor::from_hex("#0172FF").expect("valid hex"),
        (true, false) => DtkColor::from_hex("#0031A7").expect("valid hex"),
    }
}

/// 水波投影：`QGraphicsDropShadowEffect` offset (0,6)、blur 12、
/// `QColor(1, 153, 248, 255*5/20)`。
pub fn water_box_shadow() -> gpui_kit::BoxShadow {
    gpui_kit::BoxShadow {
        color: DtkColor::from_rgba8(1, 153, 248, 64).to_hsla(),
        offset: point(px(0.), px(6.)),
        // Qt blurRadius 12 的阴影在底边处浓度 ≈0.92、约 15px 衰减到背景；
        // gpui 的 blur 核更宽，取 4 才与 oracle 的浓度/衰减范围一致（T23 实测）。
        blur_radius: px(4.),
        spread_radius: px(0.),
        inset: false,
    }
}

/// 水面 y（控件局部坐标，整数像素）：`(100 − value − 10) * h / 100`
/// （dwaterprogress.cpp 是 int 运算，负数向零截断：h=120/value=99 → −10，不是 −10.8）。
pub fn water_level_y(h: f64, value: i32) -> f64 {
    (((100 - value - 10) * h as i32) / 100) as f64
}

/// 水波贴图尺寸（500% 宽 × 110% 高）。
pub fn water_image_size(w: f64, h: f64) -> (f64, f64) {
    (w * WATER_IMAGE_WIDTH_RATIO, h * WATER_IMAGE_HEIGHT_RATIO)
}

/// front 波层左侧偏移（t 为秒）。从 w 起左移 0.4w/s，越过 −4w 回到 w，
/// 值域 (−4w, w]。
pub fn water_front_offset(t: f64, w: f64) -> f64 {
    let period = w * WATER_IMAGE_WIDTH_RATIO;
    let travelled = (WATER_FRONT_SPEED * w * t) % period;
    w - travelled
}

/// back 波层左侧偏移（t 为秒）。从 0 起右移 0.6w/s，越过 5w 回到 0，
/// 值域 [0, 5w)。
pub fn water_back_offset(t: f64, w: f64) -> f64 {
    let period = w * WATER_IMAGE_WIDTH_RATIO;
    (WATER_BACK_SPEED * w * t) % period
}

/// 气泡 y 偏移（百分比，0..value）。Qt 定时器每次 tick：
/// `yOffset += speed·ySpeed; if (yOffset > value) yOffset = 0;`
/// （不是取模——越过 value 时直接清零，会丢掉溢出量）。速度 = 25 /(1000/33) %/tick。
pub fn water_pop_y(t: f64, value: i32, y_speed: f64) -> f64 {
    if value <= 0 {
        return 0.0;
    }
    let inc = WATER_POP_SPEED / (1000.0 / WATER_TIMER_MS) * y_speed;
    // elapsed 恒为 33ms 的整数倍；round 避免 2.046s×1000/33 = 61.999… 的浮点截断。
    let ticks = ((t * 1000.0) / WATER_TIMER_MS).round().max(0.0) as u64;
    // 找到第一次清零的 tick 数（此后从 0 精确重复），再取 ticks 的余数。
    let mut y = 0.0;
    let mut period = 0u64;
    loop {
        y += inc;
        period += 1;
        if y > value as f64 {
            break;
        }
        if period > 1_000_000 {
            // 防御：value 极大时（不现实）退化为直接累加。
            break;
        }
    }
    let n = if period > 0 { ticks % period } else { ticks };
    let mut y = 0.0;
    for _ in 0..n {
        y += inc;
        if y > value as f64 {
            y = 0.0;
        }
    }
    y
}

/// 气泡 x 偏移（百分比）：`qSin((y/100)·2·3.14)·18·xSpeed + 50`。
/// 注意 Qt 源码写死的是 **3.14**（不是 M_PI）——虽只差 0.05%，仍按原值复刻。
pub fn water_pop_x(y_offset: f64, x_speed: f64) -> f64 {
    ((y_offset / 100.0) * 2.0 * 3.14).sin() * 18.0 * x_speed + 50.0
}

/// 气泡颜色：`QColor(255, 255, 255, 255 * 0.3)`（int alpha 截断为 76）。
pub fn water_pop_color() -> DtkColor {
    DtkColor::from_rgba8(255, 255, 255, 76)
}

/// 数字字号：value==100 → `h*35/100`，否则 `h*40/100`（Qt int 运算）。
pub fn water_text_font(h: f64, value: i32) -> f64 {
    let hi = h as i32;
    if value == 100 {
        ((hi * 35) / 100) as f64
    } else {
        ((hi * 40) / 100) as f64
    }
}

/// `%` 字号：数字字号的整数一半（`font.pixelSize() / 2`）。
pub fn water_percent_font(h: f64, value: i32) -> f64 {
    (water_text_font(h, value) as i32 / 2) as f64
}

/// 数字行高（Qt `QFontMetrics::size(TextSingleLine)` 的高度）。
/// Noto Sans CJK SC 实测：px60→88、px48→70、px35→52（≈ 1.46em）。
fn water_line_height(px: f64) -> f64 {
    (px * 1.46).round()
}

/// 字体 descent（Noto Sans CJK SC 实测 ≈ 0.29em：px60→17、px48→14、px30→9）。
fn water_descent(px: f64) -> f64 {
    (px * 0.29).round()
}

// ---------------------------------------------------------------------------
// 水波路径采样表（water_front.svg 顶边，x = 0..383，步长 0.5）
// ---------------------------------------------------------------------------

/// SVG 顶边 y 值表（x = index × 0.5；取自 `water_front.svg` 的 18 段三次曲线，
/// 逐段二分反解采样）。[`wave_y_at`] 做线性插值。
pub const WAVE_Y_TABLE: [f32; 767] = [
    13.846, 13.882, 13.911, 13.933, 13.948, 13.956, 13.957, 13.949, 13.934, 13.911,
    13.879, 13.839, 13.789, 13.730, 13.661, 13.582, 13.492, 13.392, 13.280, 13.157,
    13.022, 12.875, 12.715, 12.541, 12.355, 12.154, 11.940, 11.711, 11.467, 11.209,
    10.937, 10.649, 10.348, 10.032, 9.703, 9.361, 9.008, 8.645, 8.273, 7.894,
    7.510, 7.124, 6.738, 6.354, 5.976, 5.605, 5.245, 4.897, 4.564, 4.248,
    3.950, 3.671, 3.412, 3.174, 2.958, 2.762, 2.588, 2.435, 2.302, 2.190,
    2.097, 2.023, 1.967, 1.929, 1.907, 1.902, 1.912, 1.937, 1.975, 2.025,
    2.086, 2.160, 2.244, 2.340, 2.447, 2.564, 2.692, 2.830, 2.977, 3.133,
    3.298, 3.471, 3.652, 3.839, 4.033, 4.233, 4.437, 4.646, 4.858, 5.074,
    5.291, 5.509, 5.728, 5.947, 6.164, 6.380, 6.593, 6.803, 7.008, 7.209,
    7.404, 7.592, 7.774, 7.948, 8.115, 8.272, 8.421, 8.560, 8.688, 8.807,
    8.914, 9.011, 9.096, 9.169, 9.231, 9.280, 9.318, 9.343, 9.355, 9.352,
    9.333, 9.300, 9.251, 9.189, 9.112, 9.022, 8.919, 8.803, 8.675, 8.536,
    8.386, 8.225, 8.055, 7.874, 7.685, 7.488, 7.283, 7.071, 6.852, 6.627,
    6.397, 6.162, 5.923, 5.681, 5.436, 5.188, 4.939, 4.689, 4.439, 4.189,
    3.940, 3.693, 3.448, 3.206, 2.968, 2.735, 2.507, 2.284, 2.068, 1.859,
    1.657, 1.464, 1.280, 1.106, 0.942, 0.789, 0.648, 0.519, 0.403, 0.300,
    0.212, 0.138, 0.079, 0.036, 0.010, 0.000, 0.008, 0.034, 0.078, 0.142,
    0.225, 0.327, 0.444, 0.577, 0.724, 0.884, 1.058, 1.243, 1.439, 1.645,
    1.858, 2.078, 2.303, 2.530, 2.759, 2.986, 3.211, 3.431, 3.645, 3.851,
    4.048, 4.235, 4.413, 4.582, 4.743, 4.896, 5.040, 5.177, 5.307, 5.429,
    5.544, 5.653, 5.754, 5.849, 5.938, 6.020, 6.096, 6.166, 6.229, 6.287,
    6.338, 6.384, 6.424, 6.458, 6.486, 6.508, 6.524, 6.535, 6.540, 6.540,
    6.533, 6.521, 6.503, 6.479, 6.449, 6.413, 6.371, 6.323, 6.269, 6.209,
    6.142, 6.069, 5.990, 5.904, 5.811, 5.711, 5.604, 5.489, 5.369, 5.248,
    5.124, 5.000, 4.876, 4.751, 4.626, 4.502, 4.379, 4.258, 4.138, 4.021,
    3.906, 3.795, 3.687, 3.584, 3.485, 3.391, 3.302, 3.219, 3.142, 3.071,
    3.007, 2.950, 2.901, 2.859, 2.825, 2.799, 2.781, 2.771, 2.770, 2.777,
    2.793, 2.818, 2.852, 2.894, 2.947, 3.016, 3.099, 3.195, 3.304, 3.423,
    3.553, 3.692, 3.838, 3.992, 4.152, 4.317, 4.486, 4.658, 4.832, 5.007,
    5.182, 5.355, 5.528, 5.704, 5.884, 6.067, 6.252, 6.440, 6.630, 6.822,
    7.015, 7.209, 7.403, 7.598, 7.793, 7.987, 8.180, 8.372, 8.561, 8.748,
    8.933, 9.114, 9.291, 9.464, 9.633, 9.796, 9.954, 10.107, 10.253, 10.392,
    10.525, 10.650, 10.768, 10.878, 10.981, 11.075, 11.160, 11.237, 11.305, 11.364,
    11.415, 11.456, 11.488, 11.511, 11.525, 11.529, 11.524, 11.510, 11.487, 11.455,
    11.414, 11.364, 11.305, 11.237, 11.160, 11.075, 10.981, 10.879, 10.768, 10.650,
    10.523, 10.388, 10.246, 10.096, 9.938, 9.774, 9.601, 9.422, 9.236, 9.043,
    8.843, 8.637, 8.442, 8.269, 8.113, 7.973, 7.845, 7.730, 7.625, 7.529,
    7.442, 7.364, 7.293, 7.229, 7.171, 7.121, 7.076, 7.037, 7.004, 6.976,
    6.954, 6.937, 6.925, 6.918, 6.916, 6.919, 6.928, 6.941, 6.959, 6.983,
    7.012, 7.045, 7.085, 7.129, 7.180, 7.236, 7.298, 7.367, 7.442, 7.524,
    7.613, 7.710, 7.815, 7.930, 8.054, 8.189, 8.335, 8.494, 8.658, 8.828,
    9.001, 9.179, 9.359, 9.543, 9.729, 9.917, 10.107, 10.296, 10.485, 10.673,
    10.859, 11.042, 11.221, 11.396, 11.565, 11.728, 11.885, 12.034, 12.176, 12.310,
    12.435, 12.552, 12.661, 12.761, 12.852, 12.935, 13.010, 13.076, 13.134, 13.185,
    13.228, 13.263, 13.292, 13.313, 13.328, 13.337, 13.339, 13.336, 13.327, 13.306,
    13.271, 13.222, 13.161, 13.088, 13.004, 12.909, 12.804, 12.690, 12.567, 12.437,
    12.300, 12.156, 12.007, 11.854, 11.697, 11.537, 11.374, 11.210, 11.046, 10.882,
    10.718, 10.557, 10.398, 10.243, 10.092, 9.947, 9.807, 9.673, 9.547, 9.429,
    9.320, 9.221, 9.132, 9.054, 8.988, 8.934, 8.893, 8.866, 8.850, 8.841,
    8.839, 8.844, 8.857, 8.877, 8.904, 8.938, 8.981, 9.030, 9.087, 9.151,
    9.222, 9.299, 9.383, 9.473, 9.568, 9.668, 9.771, 9.878, 9.987, 10.098,
    10.209, 10.320, 10.429, 10.536, 10.639, 10.738, 10.832, 10.920, 11.002, 11.076,
    11.143, 11.202, 11.253, 11.295, 11.329, 11.354, 11.371, 11.380, 11.382, 11.377,
    11.364, 11.344, 11.318, 11.285, 11.246, 11.201, 11.151, 11.094, 11.033, 10.966,
    10.895, 10.820, 10.741, 10.658, 10.572, 10.483, 10.391, 10.297, 10.201, 10.104,
    10.005, 9.906, 9.806, 9.706, 9.606, 9.507, 9.410, 9.313, 9.218, 9.125,
    9.035, 8.947, 8.863, 8.782, 8.704, 8.631, 8.562, 8.498, 8.438, 8.384,
    8.335, 8.292, 8.255, 8.224, 8.199, 8.181, 8.169, 8.163, 8.159, 8.156,
    8.154, 8.155, 8.157, 8.162, 8.169, 8.178, 8.191, 8.206, 8.224, 8.246,
    8.272, 8.301, 8.334, 8.372, 8.413, 8.460, 8.512, 8.569, 8.631, 8.699,
    8.772, 8.852, 8.938, 9.031, 9.131, 9.238, 9.352, 9.474, 9.604, 9.742,
    9.889, 10.044, 10.208, 10.381, 10.549, 10.706, 10.855, 10.994, 11.125, 11.249,
    11.365, 11.474, 11.577, 11.673, 11.763, 11.847, 11.926, 11.999, 12.066, 12.129,
    12.186, 12.239, 12.286, 12.329, 12.367, 12.401, 12.429, 12.454, 12.473, 12.489,
    12.499, 12.505, 12.507, 12.504, 12.497, 12.484, 12.467, 12.446, 12.419, 12.388,
    12.352, 12.310, 12.263, 12.210, 12.152, 12.088, 12.018, 11.945, 11.872, 11.800,
    11.728, 11.656, 11.585, 11.514, 11.443, 11.374, 11.305, 11.237, 11.170, 11.104,
    11.039, 10.976, 10.915, 10.855, 10.797, 10.741, 10.687, 10.636, 10.586, 10.540,
    10.495, 10.454, 10.414, 10.378, 10.344, 10.313, 10.284, 10.258, 10.234, 10.213,
    10.193, 10.177, 10.162, 10.149, 10.138, 10.129, 10.122, 10.116, 10.112, 10.110,
    10.109, 10.109, 10.110, 10.113, 10.117, 10.121, 10.129, 10.143, 10.164, 10.192,
    10.225, 10.263, 10.306, 10.354, 10.406, 10.462, 10.521, 10.585, 10.652, 10.723,
    10.797, 10.875, 10.956, 11.040, 11.127, 11.218, 11.312, 11.409, 11.510, 11.614,
    11.721, 11.833, 11.948, 12.068, 12.192, 12.321, 12.455, 12.591, 12.723, 12.851,
    12.974, 13.093, 13.207, 13.316, 13.419, 13.518, 13.610, 13.697, 13.777, 13.851,
    13.919, 13.979, 14.033, 14.079, 14.117, 14.147, 14.169,
];

/// 按 SVG x（0..383）取波峰 y；表外 clamp，线性插值。
pub fn wave_y_at(svg_x: f64) -> f64 {
    let x = svg_x.clamp(0.0, WATER_SVG_WIDTH);
    let pos = x * 2.0;
    let i = pos.floor() as usize;
    if i + 1 >= WAVE_Y_TABLE.len() {
        return WAVE_Y_TABLE[WAVE_Y_TABLE.len() - 1] as f64;
    }
    let f = pos - i as f64;
    let a = WAVE_Y_TABLE[i] as f64;
    let b = WAVE_Y_TABLE[i + 1] as f64;
    a + (b - a) * f
}

// ---------------------------------------------------------------------------
// DCircleProgress 规格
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
    (left + width / 2.0, top + height / 2.0, width / 2.0, height / 2.0)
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

// ---------------------------------------------------------------------------
// DTickEffect 规格
// ---------------------------------------------------------------------------

/// 默认每像素移动耗时基准（`fixPixel = 30`，即 30px/s）。
pub const TICK_DEFAULT_SPEED: f64 = 30.0;

/// 滚动方向（`DTickEffect::Direction`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickDirection {
    LeftToRight,
    RightToLeft,
    TopToBottom,
    BottomToTop,
}

impl TickDirection {
    /// 下一方向（演示用循环切换）。
    pub fn next(self) -> Self {
        match self {
            Self::LeftToRight => Self::RightToLeft,
            Self::RightToLeft => Self::TopToBottom,
            Self::TopToBottom => Self::BottomToTop,
            Self::BottomToTop => Self::LeftToRight,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::LeftToRight => "LeftToRight",
            Self::RightToLeft => "RightToLeft",
            Self::TopToBottom => "TopToBottom",
            Self::BottomToTop => "BottomToTop",
        }
    }

    pub fn is_horizontal(self) -> bool {
        matches!(self, Self::LeftToRight | Self::RightToLeft)
    }

    /// 正向（+1）或反向（-1）平移。
    pub fn sign(self) -> f64 {
        match self {
            Self::LeftToRight | Self::TopToBottom => 1.0,
            Self::RightToLeft | Self::BottomToTop => -1.0,
        }
    }
}

/// 动画时长：Qt `(content->width() / fixPixel) * 1000`（整数除法，ms）。
pub fn tick_duration_ms(len_px: f64, speed_px_s: f64) -> u64 {
    if speed_px_s <= 0.0 {
        return 1;
    }
    let seconds = (len_px / speed_px_s).floor();
    ((seconds * 1000.0) as u64).max(1)
}

/// 两份内容副本在 t∈[0,1] 时的平移量（主副本, 副副本）。
///
/// 主副本从 0 平移到 ±len，副副本恒比主副本落后一个 len
/// （Qt `drawPixmap(p, pixmap)` + `drawPixmap(offset, pixmap)`）。
pub fn tick_offsets(direction: TickDirection, len: f64, t: f64) -> (f64, f64) {
    let t = t.clamp(0.0, 1.0);
    let sign = direction.sign();
    let primary = sign * t * len;
    (primary, primary - sign * len)
}

/// 一帧的实际整数位移（主副本, 副副本）。Qt 的动画值是 QPoint：每帧
/// `qRound` 吸附到整数像素，副副本恒落后一个 len（整数值）。
pub fn tick_frame_offsets(direction: TickDirection, len: f64, t: f64) -> (f64, f64) {
    let (p, _) = tick_offsets(direction, len, t);
    let p = p.round();
    (p, p - direction.sign() * len)
}

// ---------------------------------------------------------------------------
// 水波绘制
// ---------------------------------------------------------------------------

/// 某一波层（back 或 front）在控件 x 处的水面 y；两份贴图取较低者
/// （同一颜色，重叠区等效）。贴图范围外返回 f64::INFINITY。
fn water_surface_y(
    x: f64,
    layer_x: f64,
    wave_w: f64,
    wave_h: f64,
    level_y: f64,
) -> f64 {
    let copy = |copy_x: f64| -> f64 {
        let u = (x - copy_x) / wave_w;
        if !(0.0..=1.0).contains(&u) {
            return f64::INFINITY;
        }
        level_y + wave_y_at(u * WATER_SVG_WIDTH) / WATER_SVG_HEIGHT * wave_h
    };
    copy(layer_x).min(copy(layer_x - wave_w))
}

/// 把一层水波按椭圆边界逐列求交后追加到路径（绝对坐标）。
#[allow(clippy::too_many_arguments)]
fn push_water_layer(
    b: &mut PathBuilder,
    ox: f64,
    oy: f64,
    w: f64,
    h: f64,
    layer_x: f64,
    wave_w: f64,
    wave_h: f64,
    level_y: f64,
) {
    let (cx, cy, rx, ry) = (w / 2.0, h / 2.0, w / 2.0, h / 2.0);
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let step = 1.5;
    let mut x = -rx;
    let mut first = true;
    while x < rx {
        let half = ry * (1.0 - (x / rx).powi(2)).max(0.0).sqrt();
        // 顶边同时钳到椭圆**纵范围** [cy−half, cy+half]：水面低于椭圆下缘时
        // （低值，如 0% 的 level_y=0.9h），边缘列的水面 y 超出椭圆——此前只钳
        // 上界，多边形顶边伸到圆外，水色漏在圆框左下/右下角外。钳到 cy+half
        // 后这些列的截面积退化成 0，与下缘弧线重合，不再外漏。
        let top = (cy - half)
            .max(water_surface_y(cx + x, layer_x, wave_w, wave_h, level_y))
            .min(cy + half);
        let p = point(px((ox + cx + x) as f32), px((oy + top) as f32));
        if first {
            b.move_to(p);
            first = false;
        } else {
            b.line_to(p);
        }
        x += step;
    }
    // 右端点 + 下半椭圆回到左端点。
    let right = point(px((ox + w) as f32), px((oy + cy) as f32));
    b.line_to(right);
    b.arc_to(
        point(px(rx as f32), px(ry as f32)),
        px(0.),
        false,
        true,
        point(px((ox + cx - rx) as f32), px((oy + cy) as f32)),
    );
    b.close();
}

/// 追加一个气泡（椭圆多边形，逐点夹到椭圆边界内，等效圆形遮罩）。
fn push_pop(
    b: &mut PathBuilder,
    ox: f64,
    oy: f64,
    w: f64,
    h: f64,
    center: (f64, f64),
    radii: (f64, f64),
) {
    let (cx, cy, rx, ry) = (w / 2.0, h / 2.0, w / 2.0, h / 2.0);
    let steps = 24;
    for i in 0..steps {
        let a = i as f64 / steps as f64 * 2.0 * PI;
        let mut x = center.0 + radii.0 * a.cos();
        let y = center.1 + radii.1 * a.sin();
        // 夹到水波椭圆的水平弦内。
        let half = if ry > 0.0 {
            rx * (1.0 - ((y - cy) / ry).powi(2)).max(0.0).sqrt()
        } else {
            0.0
        };
        x = x.clamp(cx - half, cx + half);
        let p = point(px((ox + x) as f32), px((oy + y) as f32));
        if i == 0 {
            b.move_to(p);
        } else {
            b.line_to(p);
        }
    }
    b.close();
}

/// 水波渐变底：Qt 的 `QLinearGradient((w/2,0)→(w/2,h))` #1F08FF(α1) → #50FFF7(α0.28)，
/// 端点按**预乘**插值；这里逐 2px 带算出「渐变合成到窗口底」的不透明实色并填满椭圆
/// （后续水波层覆盖其下半部）。逐带实色同时避开 gpui 渐变着色器的色彩空间 bug。
fn paint_water_gradient(window: &mut Window, ox: f64, oy: f64, w: f64, h: f64, bg: Hsla) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let rgb = bg.to_rgb();
    let (bg_r, bg_g, bg_b) = (rgb.r as f64 * 255.0, rgb.g as f64 * 255.0, rgb.b as f64 * 255.0);
    let (cx, cy) = (w / 2.0, h / 2.0);
    let (rx, ry) = (w / 2.0, h / 2.0);
    let half_width = |y: f64| -> f64 {
        let dy = (y - cy) / ry;
        rx * (1.0 - dy * dy).max(0.0).sqrt()
    };
    let band = 2.0;
    let mut y0 = 0.0;
    while y0 < h {
        let y1 = (y0 + band).min(h);
        let t = (((y0 + y1) / 2.0) / h).clamp(0.0, 1.0);
        let a = 1.0 - 0.72 * t;
        let (r, g, b) = (
            31.0 - 8.6 * t + bg_r * (1.0 - a),
            8.0 + 63.4 * t + bg_g * (1.0 - a),
            255.0 - 185.84 * t + bg_b * (1.0 - a),
        );
        let color = DtkColor::from_rgba8(r.round() as u8, g.round() as u8, b.round() as u8, 255).to_hsla();
        let (h0, h1) = (half_width(y0), half_width(y1));
        let mut path = PathBuilder::fill();
        path.move_to(point(px((ox + cx - h0) as f32), px((oy + y0) as f32)));
        path.line_to(point(px((ox + cx + h0) as f32), px((oy + y0) as f32)));
        path.line_to(point(px((ox + cx + h1) as f32), px((oy + y1) as f32)));
        path.line_to(point(px((ox + cx - h1) as f32), px((oy + y1) as f32)));
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
        y0 = y1;
    }
}

/// `WaterProgressState`：水波进度状态（value / 文本可见 / 是否运行 / 已运行毫秒）。
pub struct WaterProgressState {
    value: i32,
    text_visible: bool,
    playing: bool,
    elapsed_ms: f64,
    epoch: u64,
}

impl WaterProgressState {
    /// 默认与 `DWaterProgress` 一致：value = −1（未设置）、文本可见、未启动。
    pub fn new() -> Self {
        Self {
            value: -1,
            text_visible: true,
            playing: false,
            elapsed_ms: 0.0,
            epoch: 0,
        }
    }

    /// 设置初始值（链式）。
    pub fn with_value(mut self, value: i32) -> Self {
        self.value = value;
        self
    }

    /// 固定动画相位（毫秒），用于静态陈列/可复现截图；不会自行推进。
    pub fn with_elapsed_ms(mut self, ms: f64) -> Self {
        self.elapsed_ms = ms;
        self
    }

    pub fn value(&self) -> i32 {
        self.value
    }

    pub fn text_visible(&self) -> bool {
        self.text_visible
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn elapsed_ms(&self) -> f64 {
        self.elapsed_ms
    }

    /// `setValue`：只改值（Qt 里还会 `update()`，由调用方 `cx.notify()`）。
    pub fn set_value(&mut self, value: i32) {
        self.value = value;
    }

    pub fn set_text_visible(&mut self, visible: bool) {
        self.text_visible = visible;
    }
}

impl Default for WaterProgressState {
    fn default() -> Self {
        Self::new()
    }
}

/// `DWaterProgress::start()`：按 33ms 推进相位并刷新。
pub fn start_water_progress(state: &Entity<WaterProgressState>, cx: &mut App) {
    let epoch = state.update(cx, |s, cx| {
        s.playing = true;
        s.epoch = s.epoch.wrapping_add(1);
        cx.notify();
        s.epoch
    });
    let state = state.clone();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(WATER_TIMER_MS as u64))
                .await;
            let keep = state.update(cx, |s, cx| {
                if !s.playing || s.epoch != epoch {
                    return false;
                }
                s.elapsed_ms += WATER_TIMER_MS;
                cx.notify();
                true
            });
            if !keep {
                break;
            }
        }
    })
    .detach();
}

/// `DWaterProgress::stop()`：冻结当前相位。
pub fn stop_water_progress(state: &Entity<WaterProgressState>, cx: &mut App) {
    state.update(cx, |s, cx| {
        s.playing = false;
        s.epoch = s.epoch.wrapping_add(1);
        cx.notify();
    });
}

/// 水波进度控件（`DWaterProgress`）：渐变圆 + back/front 波层 + 气泡 + 文本，
/// 整体按椭圆遮罩（逐列求交）。
///
/// 尺寸需调用方显式给定（gpui 无 sizeHint；Qt 最小 100×100）。
pub fn water_progress(
    state: &Entity<WaterProgressState>,
    width: f64,
    height: f64,
    cx: &App,
) -> AnyElement {
    let dark = cx.dtk_is_dark();
    let s = state.read(cx);
    let value = s.value;
    let elapsed = s.elapsed_ms / 1000.0;
    let text_visible = s.text_visible;
    // Qt 的绘制全在 int 尺寸的 QImage 上进行（devicePixelRatio=1）。
    let (wi, hi) = (width as i32, height as i32);
    let (wf, hf) = (wi as f64, hi as f64);

    let (wave_w, wave_h) = water_image_size(wf, hf);
    let level_y = water_level_y(hf, value);
    // Qt `drawImage(static_cast<int>(offset), yOffset, …)`：向零截断。
    let front_x = water_front_offset(elapsed, wf).trunc();
    let back_x = water_back_offset(elapsed, wf).trunc();
    let show_text = text_visible && value >= 0;

    let pops: Vec<(f64, f64, f64, f64)> = if value > 30 {
        WATER_POPS
            .iter()
            .map(|&(size, xs, ys)| {
                let y = water_pop_y(elapsed, value, ys);
                let x = water_pop_x(y, xs);
                // Qt `addEllipse(xOffset·w/100, (100−yOffset)·h/100, size·w/100, size·h/100)`
                // 的 x/y 是**左上角** → 中心各加 size/2。
                let center_x = (x + size / 2.0) / 100.0 * wf;
                let center_y = (100.0 - y + size / 2.0) / 100.0 * hf;
                (
                    center_x,
                    center_y,
                    size / 200.0 * wf,
                    size / 200.0 * hf,
                )
            })
            .collect()
    } else {
        Vec::new()
    };

    let back_color = water_wave_color(dark, false).to_hsla();
    let front_color = water_wave_color(dark, true).to_hsla();
    let pop_color = water_pop_color().to_hsla();

    // 数字与 %：复刻 dwaterprogress.cpp 的 QRect 盒（含 QRect 整数中心语义——
    // 四周夹到椭圆内的文本布局）。
    let font = water_text_font(hf, value);
    let percent_font = water_percent_font(hf, value);
    let text_color = Hsla::from(gpui_kit::white());
    let window_bg = cx.dtk_palette().window().to_hsla();
    let text_layer = if show_text {
        let label = value.to_string();
        let (num_w, num_h, num_left, num_top) = if value == 100 {
            // actual_width = max(fontTextSize.width(), 60% w)，actual_height = max(h, 35% h)
            let w_box = ((wi * 60) / 100).max((font * 0.56 * label.len() as f64).round() as i32);
            let h_box = water_line_height(font).max(((hi * 35) / 100) as f64) as i32;
            (
                w_box,
                h_box,
                wi / 2 - (w_box - 1) / 2,
                hi / 2 - (h_box - 1) / 2,
            )
        } else {
            // rectValue.moveLeft(rect.left() + rect.width()*0.45*0.5)（int 截断）
            let w_box = ((wi * 45) / 100).max((font * 0.56 * label.len() as f64).round() as i32);
            let h_box = water_line_height(font).max(((hi * 40) / 100) as f64) as i32;
            (w_box, h_box, (wi as f64 * 0.225) as i32, hi / 2 - (h_box - 1) / 2)
        };
        let pct = if value == 100 {
            div().into_any_element()
        } else {
            let ratio_px = percent_font;
            let box_w = (wi * 20) / 100 + 1;
            let box_h = water_line_height(ratio_px).max(((hi * 20) / 100) as f64) as i32;
            let desc_diff = water_descent(font) - water_descent(ratio_px);
            let num_bottom = num_top + num_h - 1;
            let left = num_left + num_w - 1;
            let top = num_bottom - desc_diff as i32 - box_h;
            div()
                .absolute()
                .left(px(left as f32))
                .top(px(top as f32))
                .w(px(box_w as f32))
                .h(px(box_h as f32))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(ratio_px as f32))
                .text_color(text_color)
                .child(SharedString::from("%"))
                .into_any_element()
        };
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .absolute()
                    .left(px(num_left as f32))
                    .top(px(num_top as f32))
                    .w(px(num_w as f32))
                    .h(px(num_h as f32))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(font as f32))
                    .text_color(text_color)
                    .child(SharedString::from(label)),
            )
            .child(pct)
            .into_any_element()
    } else {
        div().into_any_element()
    };

    let size = (wf, hf);
    div()
        .relative()
        .w(px(wf as f32))
        .h(px(hf as f32))
        .flex_shrink_0()
        .rounded_full()
        .shadow(vec![water_box_shadow()])
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _cx| {
                    let ox = f32::from(bounds.origin.x) as f64;
                    let oy = f32::from(bounds.origin.y) as f64;
                    let (w, h) = size;

                    // 渐变底：Qt 的 QLinearGradient 对半透明端点按**预乘**插值
                    // （T53 实测 y=20 → (53,40,254)），且整张水波图只被椭圆遮罩
                    // 裁切一次。这里用逐带实色（合成到窗口底色）复刻：单一路径
                    // 光栅化 = 单一 AA，避免 div 圆角 + 遮罩路径双重 AA。
                    paint_water_gradient(window, ox, oy, w, h, window_bg);

                    let mut back = PathBuilder::fill();
                    push_water_layer(&mut back, ox, oy, w, h, back_x, wave_w, wave_h, level_y);
                    if let Ok(path) = back.build() {
                        window.paint_path(path, back_color);
                    }

                    let mut front = PathBuilder::fill();
                    push_water_layer(&mut front, ox, oy, w, h, front_x, wave_w, wave_h, level_y);
                    if let Ok(path) = front.build() {
                        window.paint_path(path, front_color);
                    }

                    for &(cx_px, cy_px, rw, rh) in &pops {
                        let mut pop = PathBuilder::fill();
                        // rw/rh 已是半径（size/200·w）。
                        push_pop(&mut pop, ox, oy, w, h, (cx_px, cy_px), (rw, rh));
                        if let Ok(path) = pop.build() {
                            window.paint_path(path, pop_color);
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(text_layer)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// 跑马灯
// ---------------------------------------------------------------------------

/// `DTickEffect`：把内容视图画两份并平移（跑马灯/擦除滚动特效）。
///
/// `content` 构造器每帧调用两次（两份副本），请传入无状态、无 ElementId 的元素。
#[derive(gpui_kit::IntoElement)]
pub struct TickEffect<F: Fn() -> AnyElement + 'static> {
    id: ElementId,
    width: f64,
    height: f64,
    direction: TickDirection,
    speed: f64,
    playing: bool,
    phase: Option<f64>,
    content_length: Option<f64>,
    content: F,
}

impl<F: Fn() -> AnyElement + 'static> TickEffect<F> {
    pub fn new(id: impl Into<ElementId>, content: F) -> Self {
        Self {
            id: id.into(),
            width: 200.0,
            height: 24.0,
            direction: TickDirection::LeftToRight,
            speed: TICK_DEFAULT_SPEED,
            playing: true,
            phase: None,
            content_length: None,
            content,
        }
    }

    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    pub fn direction(mut self, direction: TickDirection) -> Self {
        self.direction = direction;
        self
    }

    /// 每像素耗时基准（px/s，默认 30）。
    pub fn speed(mut self, speed: f64) -> Self {
        self.speed = speed;
        self
    }

    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = playing;
        self
    }

    /// 固定相位 `t∈[0,1]`（不播放动画），用于可复现回归截图。
    pub fn phase(mut self, t: f64) -> Self {
        self.phase = Some(t);
        self
    }

    /// 内容沿滚动轴的自然长度（Qt `content->width()/height()`）。
    ///
    /// DTK 的 DTickEffect 作用于内容 widget：动画从 0 走到内容长度，两份
    /// 内容快照相距一个内容长度。内容比视口宽时必须显式给出（如 MPRIS
    /// 长标题），否则会按视口宽度截断、两份副本在接缝处重叠；缺省 = 视口长。
    pub fn content_length(mut self, len: f64) -> Self {
        self.content_length = Some(len);
        self
    }
}

impl<F: Fn() -> AnyElement + 'static> RenderOnce for TickEffect<F> {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let TickEffect { id, width: w, height: h, direction: dir, speed, playing, phase,
            content_length, content } = self;
        // Qt 动画长度 = 内容 widget 的自然尺寸（可能比视口长）。
        let len = content_length.unwrap_or(if dir.is_horizontal() { w } else { h });
        let duration = tick_duration_ms(len, speed);
        let horizontal = dir.is_horizontal();
        let animate = playing && phase.is_none();
        let copy_id = id.clone();

        let copy = |index: usize| -> AnyElement {
            let content = content();
            let (cw, ch) = if horizontal { (len, h) } else { (w, len) };
            let mut d = div()
                .absolute()
                .w(px(cw as f32))
                .h(px(ch as f32))
                .child(content);
            // 静态相位（截图为可复现）：与动画帧同样按整数吸附。
            let (p, p_prev) = tick_frame_offsets(dir, len, phase.unwrap_or(0.0));
            let offset = if index == 0 { p } else { p_prev };
            if horizontal {
                d = d.top_0().left(px(offset as f32));
            } else {
                d = d.left_0().top(px(offset as f32));
            }
            let d = if animate {
                d.with_animation(
                    ElementId::from((
                        copy_id.clone(),
                        SharedString::from(format!("copy-{index}")),
                    )),
                    Animation::new(Duration::from_millis(duration)).repeat(),
                    move |el, t| {
                        // Qt 的动画值是 QPoint：`p1 + (p2−p1)·progress` 每帧 qRound
                        // 成整数，副副本 = p − len。分数位移会让快照文本逐帧重采样
                        //（发虚/抖动），必须按整数吸附。
                        let (p, p_prev) = tick_frame_offsets(dir, len, t as f64);
                        let off = if index == 0 { p } else { p_prev };
                        if horizontal {
                            el.left(px(off as f32))
                        } else {
                            el.top(px(off as f32))
                        }
                    },
                )
                .into_any_element()
            } else {
                d.into_any_element()
            };
            d
        };

        div()
            .id(id)
            .relative()
            .w(px(w as f32))
            .h(px(h as f32))
            .overflow_hidden()
            .child(copy(0))
            .child(copy(1))
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// ExLiquidGauge（T33/B14）——水波图参数化
//
// 真值来源：`ExWidgets/gauges/exliquidgauge.{h,cpp}`（115+482 行）。与上方
// DWaterProgress 是**两个不同控件**：本控件的水波按正弦解析式生成（非贴图），
// 外轮廓四形状（圆/矩形/图钉/三角），双层波（后层不透明度可调），中心文本
// 分「干燥/浸没」两色，并以外轮廓裁剪。
// ---------------------------------------------------------------------------

/// 外轮廓形状（`ExLiquidGauge::Shape`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LiquidGaugeShape {
    /// 圆形（缺省）。
    #[default]
    Circle,
    /// 矩形。
    Rect,
    /// 图钉形（上圆下尖）。
    Pin,
    /// 三角形。
    Triangle,
}


/// `sizeHint()`：180×180。
pub const LIQUID_GAUGE_DEFAULT_SIZE: f64 = 180.0;
/// `minimumSizeHint()`：56×56。
pub const LIQUID_GAUGE_MIN_SIZE: f64 = 56.0;
/// `waveAmplitude` 缺省值。
pub const LIQUID_GAUGE_DEFAULT_AMPLITUDE: f64 = 6.0;
/// `waveCount` 缺省值。
pub const LIQUID_GAUGE_DEFAULT_WAVE_COUNT: usize = 3;
/// `waveAnimationDuration` 缺省值（ms）。
pub const LIQUID_GAUGE_DEFAULT_DURATION_MS: u64 = 2400;
/// `secondaryWaveOpacity` 缺省值。
pub const LIQUID_GAUGE_DEFAULT_SECONDARY_OPACITY: f64 = 0.45;
/// `outlineWidth` 缺省值。
pub const LIQUID_GAUGE_DEFAULT_OUTLINE_WIDTH: f64 = 2.0;
/// `outlineDistance` 缺省值。
pub const LIQUID_GAUGE_DEFAULT_OUTLINE_DISTANCE: f64 = 3.0;
/// 动画帧间隔（`AnimationFrameInterval`）。
pub const LIQUID_GAUGE_FRAME_MS: u64 = 16;
/// 禁用态显式颜色的 α 系数（`setAlphaF(alphaF * 0.46)`）。
pub const LIQUID_GAUGE_DISABLED_ALPHA: f64 = 0.46;
/// 波峰相对内区高度上限（`innerBounds.height() * 0.14`）。
pub const LIQUID_GAUGE_WAVE_HEIGHT_RATIO: f64 = 0.14;

/// f64 矩形（Qt `QRectF` 语义：左上角 + 宽高）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiquidGaugeRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LiquidGaugeRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }
    pub fn left(&self) -> f64 {
        self.x
    }
    pub fn right(&self) -> f64 {
        self.x + self.width
    }
    pub fn top(&self) -> f64 {
        self.y
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }
    pub fn center_x(&self) -> f64 {
        self.x + self.width * 0.5
    }
    pub fn center_y(&self) -> f64 {
        self.y + self.height * 0.5
    }
    /// `QRectF::adjusted(dx1, dy1, dx2, dy2)`。
    pub fn adjusted(&self, dx1: f64, dy1: f64, dx2: f64, dy2: f64) -> Self {
        Self {
            x: self.x + dx1,
            y: self.y + dy1,
            width: self.width + dx2 - dx1,
            height: self.height + dy2 - dy1,
        }
    }
}

/// `valueFraction()`：`(value−min)/(max−min)` 钳 [0,1]；range ≤ 0 或 value<min → 0。
pub fn liquid_gauge_value_fraction(value: f64, minimum: f64, maximum: f64) -> f64 {
    let range = maximum - minimum;
    if range <= 0.0 || value < minimum {
        return 0.0;
    }
    ((value - minimum) / range).clamp(0.0, 1.0)
}

/// 外轮廓矩形：在控件中心取边长 `min(w,h)` 的正方形，内缩
/// `max(1, outlineWidth/2 + 1)`。
pub fn liquid_gauge_outer_bounds(
    width: f64,
    height: f64,
    outline_width: f64,
) -> LiquidGaugeRect {
    let side = width.min(height);
    let inset = (outline_width * 0.5 + 1.0).max(1.0);
    LiquidGaugeRect::new(
        width * 0.5 - side * 0.5 + inset,
        height * 0.5 - side * 0.5 + inset,
        side - inset * 2.0,
        side - inset * 2.0,
    )
}

/// 内区矩形：外轮廓再内缩 `outlineWidth/2 + outlineDistance`。
pub fn liquid_gauge_inner_bounds(
    outer: LiquidGaugeRect,
    outline_width: f64,
    outline_distance: f64,
) -> LiquidGaugeRect {
    let inset = outline_width * 0.5 + outline_distance;
    outer.adjusted(inset, inset, -inset, -inset)
}

/// 液面基线：`inner.bottom − fraction × inner.height`。
pub fn liquid_gauge_baseline(inner: LiquidGaugeRect, fraction: f64) -> f64 {
    inner.bottom() - fraction.clamp(0.0, 1.0) * inner.height
}

/// 边缘衰减：`sin(fraction × π)`（空/满时波幅归零）。
pub fn liquid_gauge_edge_attenuation(fraction: f64) -> f64 {
    (fraction.clamp(0.0, 1.0) * std::f64::consts::PI).sin()
}

/// 有效波幅：`min(configured, inner.height × 0.14) × attenuation`。
pub fn liquid_gauge_amplitude(
    configured: f64,
    inner_height: f64,
    fraction: f64,
) -> f64 {
    configured
        .min(inner_height * LIQUID_GAUGE_WAVE_HEIGHT_RATIO)
        * liquid_gauge_edge_attenuation(fraction)
}

/// 波长：`width / max(1, waveCount)`。
pub fn liquid_gauge_wavelength(width: f64, wave_count: usize) -> f64 {
    width / wave_count.max(1) as f64
}

/// 相位推进：`fmod(phase + elapsed/duration, 1)`（负值折回 [0,1)）。
pub fn liquid_gauge_phase_step(phase: f64, elapsed_ms: f64, duration_ms: f64) -> f64 {
    if duration_ms <= 0.0 {
        return phase;
    }
    let next = (phase + elapsed_ms / duration_ms) % 1.0;
    if next < 0.0 {
        next + 1.0
    } else {
        next
    }
}

/// 中心文字像素字号：显式 > 0 用之，否则 `max(10, round(side × (pin ? 0.14 : 0.18)))`。
pub fn liquid_gauge_text_pixel_size(
    side: f64,
    shape: LiquidGaugeShape,
    configured: f64,
) -> f64 {
    if configured > 0.0 {
        return configured;
    }
    let ratio = if shape == LiquidGaugeShape::Pin {
        0.14
    } else {
        0.18
    };
    (side * ratio).round().max(10.0)
}

/// 三次贝塞尔单点（t ∈ [0,1]）。
fn liquid_cubic_point(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    t: f64,
) -> (f64, f64) {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
        a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
    )
}

/// 外轮廓折线采样（`shapePath` 直译；圆/矩形/三角为解析点，图钉为四段
/// 三次贝塞尔采样）。`samples` 控制每段精度。
pub fn liquid_shape_points(
    shape: LiquidGaugeShape,
    bounds: LiquidGaugeRect,
    samples: usize,
) -> Vec<(f64, f64)> {
    let samples = samples.max(8);
    match shape {
        LiquidGaugeShape::Rect => vec![
            (bounds.left(), bounds.top()),
            (bounds.right(), bounds.top()),
            (bounds.right(), bounds.bottom()),
            (bounds.left(), bounds.bottom()),
        ],
        LiquidGaugeShape::Triangle => vec![
            (bounds.center_x(), bounds.top()),
            (bounds.right(), bounds.bottom()),
            (bounds.left(), bounds.bottom()),
        ],
        LiquidGaugeShape::Circle => {
            let (rx, ry) = (bounds.width * 0.5, bounds.height * 0.5);
            let (cx, cy) = (bounds.center_x(), bounds.center_y());
            (0..samples)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / samples as f64;
                    (cx + rx * a.cos(), cy + ry * a.sin())
                })
                .collect()
        }
        LiquidGaugeShape::Pin => {
            let cx = bounds.center_x();
            let top = bounds.top();
            let bottom = bounds.bottom();
            let left = bounds.left() + bounds.width * 0.08;
            let right = bounds.right() - bounds.width * 0.08;
            let h = bounds.height;
            let w = bounds.width;
            let segments = [
                // moveTo(cx, bottom) 之后的三段 cubicTo。
                (
                    (cx, bottom),
                    (cx - w * 0.08, bottom - h * 0.16),
                    (left, top + h * 0.58),
                    (left, top + h * 0.37),
                ),
                (
                    (left, top + h * 0.37),
                    (left, top + h * 0.16),
                    (cx - w * 0.2, top),
                    (cx, top),
                ),
                (
                    (cx, top),
                    (cx + w * 0.2, top),
                    (right, top + h * 0.16),
                    (right, top + h * 0.37),
                ),
                (
                    (right, top + h * 0.37),
                    (right, top + h * 0.58),
                    (cx + w * 0.08, bottom - h * 0.16),
                    (cx, bottom),
                ),
            ];
            let per_segment = (samples / 4).max(4);
            let mut points = vec![(cx, bottom)];
            for (p0, p1, p2, p3) in segments {
                for i in 1..=per_segment {
                    points.push(liquid_cubic_point(p0, p1, p2, p3, i as f64 / per_segment as f64));
                }
            }
            points
        }
    }
}

/// 竖直线 x 与多边形交集的 y 区间 `(top, bottom)`；无交集 → None。
pub fn liquid_shape_span_at(points: &[(f64, f64)], x: f64) -> Option<(f64, f64)> {
    if points.len() < 3 {
        return None;
    }
    let mut ys: Vec<f64> = Vec::new();
    for i in 0..points.len() {
        let (x1, y1) = points[i];
        let (x2, y2) = points[(i + 1) % points.len()];
        if (x1 - x) * (x2 - x) <= 0.0 && (x1 != x2 || x1 == x) {
            if (x1 - x2).abs() < f64::EPSILON {
                // 竖直边：x 恰在边上时两端点都算。
                if (x1 - x).abs() < 1e-9 {
                    ys.push(y1);
                    ys.push(y2);
                }
            } else {
                let t = (x - x1) / (x2 - x1);
                ys.push(y1 + t * (y2 - y1));
            }
        }
    }
    if ys.is_empty() {
        return None;
    }
    let top = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let bottom = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    Some((top, bottom))
}

/// 正弦波 y：`baseline + amplitude × sin((x − left)/wavelength × 2π + phase)`。
pub fn liquid_wave_y(
    x: f64,
    left: f64,
    wavelength: f64,
    baseline: f64,
    amplitude: f64,
    phase: f64,
) -> f64 {
    if wavelength <= 0.0 {
        return baseline;
    }
    baseline
        + amplitude
            * (((x - left) / wavelength) * std::f64::consts::TAU + phase).sin()
}

/// 水波填充多边形：逐列采样正弦曲线，并钳进外轮廓的 y 区间后沿轮廓底边闭合。
///
/// 返回闭合多边形（首点 = 左边底，随后是曲线点，末点 = 右边底）。
pub fn liquid_wave_polygon(
    shape_points: &[(f64, f64)],
    inner: LiquidGaugeRect,
    baseline: f64,
    amplitude: f64,
    phase: f64,
    wave_count: usize,
    step: f64,
) -> Vec<(f64, f64)> {
    let wavelength = liquid_gauge_wavelength(inner.width, wave_count);
    let step = step.max(0.5);
    let mut curve: Vec<(f64, f64, f64)> = Vec::new();
    let mut x = inner.left();
    while x <= inner.right() + 1e-9 {
        if let Some((top, bottom)) = liquid_shape_span_at(shape_points, x) {
            let y = liquid_wave_y(x, inner.left(), wavelength, baseline, amplitude, phase)
                .clamp(top, bottom);
            curve.push((x, y, bottom));
        }
        x += step;
    }
    if curve.is_empty() {
        return Vec::new();
    }
    let mut polygon = Vec::with_capacity(curve.len() + 2);
    polygon.push((curve[0].0, curve[0].2));
    polygon.extend(curve.iter().map(|&(x, y, _)| (x, y)));
    let last = curve[curve.len() - 1];
    polygon.push((last.0, last.2));
    polygon
}

/// 进度条文本（`QProgressBar::text()` 的 %p/%v/%m 替换，整数百分比）。
pub fn liquid_gauge_display_text(format: &str, value: f64, minimum: f64, maximum: f64) -> String {
    let total = maximum - minimum;
    let progress = if total > 0.0 {
        (((value - minimum) * 100.0) / total) as i64
    } else {
        0
    };
    format
        .replace("%p", &progress.to_string())
        .replace("%v", &(value as i64).to_string())
        .replace("%m", &(maximum as i64).to_string())
}

/// 水波图状态（配置 + 相位 + 动画节拍）。
pub struct LiquidGaugeState {
    /// 当前值。
    pub value: f64,
    /// 量程下限。
    pub minimum: f64,
    /// 量程上限。
    pub maximum: f64,
    /// 外轮廓形状。
    pub shape: LiquidGaugeShape,
    /// 波幅（逻辑 px，0..100）。
    pub wave_amplitude: f64,
    /// 控件宽度内的完整波形数（1..20）。
    pub wave_count: usize,
    /// 一个完整周期的时长（ms，100..60000）。
    pub wave_animation_duration: u64,
    /// 是否播放横向移动动画。
    pub animation_enabled: bool,
    /// 后层波不透明度（0..1）。
    pub secondary_wave_opacity: f64,
    /// 外轮廓线宽（0 = 不画）。
    pub outline_width: f64,
    /// 外轮廓与液体区的间距。
    pub outline_distance: f64,
    /// 主波颜色（None = 强调色）。
    pub wave_color: Option<Hsla>,
    /// 未填充区颜色（None = QPalette::Base）。
    pub background_color: Option<Hsla>,
    /// 外轮廓颜色（None = 主波色）。
    pub outline_color: Option<Hsla>,
    /// 未浸没文字色（None = QPalette::Text）。
    pub text_color: Option<Hsla>,
    /// 浸没文字色（None = QPalette::HighlightedText）。
    pub submerged_text_color: Option<Hsla>,
    /// 中心文字字号（0 = 自动）。
    pub content_font_pixel_size: f64,
    /// 显示文本（QProgressBar::text()；构造时由值生成）。
    pub text: SharedString,
    /// 文本是否可见。
    pub text_visible: bool,

    phase: f64,
    running: bool,
    epoch: u64,
}

impl LiquidGaugeState {
    /// 缺省构造（ExLiquidGauge 构造器 + 属性缺省值）。
    pub fn new() -> Self {
        Self {
            value: 0.0,
            minimum: 0.0,
            maximum: 100.0,
            shape: LiquidGaugeShape::Circle,
            wave_amplitude: LIQUID_GAUGE_DEFAULT_AMPLITUDE,
            wave_count: LIQUID_GAUGE_DEFAULT_WAVE_COUNT,
            wave_animation_duration: LIQUID_GAUGE_DEFAULT_DURATION_MS,
            animation_enabled: true,
            secondary_wave_opacity: LIQUID_GAUGE_DEFAULT_SECONDARY_OPACITY,
            outline_width: LIQUID_GAUGE_DEFAULT_OUTLINE_WIDTH,
            outline_distance: LIQUID_GAUGE_DEFAULT_OUTLINE_DISTANCE,
            wave_color: None,
            background_color: None,
            outline_color: None,
            text_color: None,
            submerged_text_color: None,
            content_font_pixel_size: 0.0,
            text: SharedString::default(),
            text_visible: true,
            phase: 0.0,
            running: false,
            epoch: 0,
        }
    }

    /// 当前相位（0..1）。
    pub fn phase(&self) -> f64 {
        self.phase
    }

    /// 动画是否在跑。
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// 固定相位（静态陈列/可复现截图）。
    pub fn with_phase(mut self, phase: f64) -> Self {
        self.phase = phase.rem_euclid(1.0);
        self
    }

    /// 设值（Qt `setValue`；文本按 %p/%v/%m 模板同步重算）。
    pub fn set_value(&mut self, value: f64, cx: &mut Context<Self>) {
        let value = value.clamp(self.minimum, self.maximum);
        if (self.value - value).abs() < f64::EPSILON {
            return;
        }
        self.value = value;
        self.text = liquid_gauge_display_text("%p%", value, self.minimum, self.maximum).into();
        cx.notify();
    }

    /// 设量程（Qt setRange 语义：min > max 时 max = min + 1）。
    pub fn set_range(&mut self, minimum: f64, maximum: f64, cx: &mut Context<Self>) {
        if !minimum.is_finite() || !maximum.is_finite() {
            return;
        }
        let maximum = if maximum < minimum {
            minimum + 1.0
        } else {
            maximum
        };
        self.minimum = minimum;
        self.maximum = maximum;
        self.value = self.value.clamp(minimum, maximum);
        self.text = liquid_gauge_display_text("%p%", self.value, minimum, maximum).into();
        cx.notify();
    }

    /// 外轮廓形状。
    pub fn set_shape(&mut self, shape: LiquidGaugeShape, cx: &mut Context<Self>) {
        if self.shape == shape {
            return;
        }
        self.shape = shape;
        cx.notify();
    }

    /// 波幅（0..100）。
    pub fn set_wave_amplitude(&mut self, amplitude: f64, cx: &mut Context<Self>) {
        if !amplitude.is_finite() {
            return;
        }
        let amplitude = amplitude.clamp(0.0, 100.0);
        if (self.wave_amplitude - amplitude).abs() < f64::EPSILON {
            return;
        }
        self.wave_amplitude = amplitude;
        cx.notify();
    }

    /// 波形数（1..20）。
    pub fn set_wave_count(&mut self, count: usize, cx: &mut Context<Self>) {
        let count = count.clamp(1, 20);
        if self.wave_count == count {
            return;
        }
        self.wave_count = count;
        cx.notify();
    }

    /// 周期时长（100..60000 ms）。
    pub fn set_wave_animation_duration(&mut self, duration: u64, cx: &mut Context<Self>) {
        let duration = duration.clamp(100, 60000);
        if self.wave_animation_duration == duration {
            return;
        }
        self.wave_animation_duration = duration;
        cx.notify();
    }

    /// 动画开关。
    pub fn set_animation_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.animation_enabled == enabled {
            return;
        }
        self.animation_enabled = enabled;
        cx.notify();
    }

    /// 后层波不透明度（0..1）。
    pub fn set_secondary_wave_opacity(&mut self, opacity: f64, cx: &mut Context<Self>) {
        if !opacity.is_finite() {
            return;
        }
        let opacity = opacity.clamp(0.0, 1.0);
        if (self.secondary_wave_opacity - opacity).abs() < f64::EPSILON {
            return;
        }
        self.secondary_wave_opacity = opacity;
        cx.notify();
    }

    /// 外轮廓线宽（0..100）。
    pub fn set_outline_width(&mut self, width: f64, cx: &mut Context<Self>) {
        if !width.is_finite() {
            return;
        }
        let width = width.clamp(0.0, 100.0);
        if (self.outline_width - width).abs() < f64::EPSILON {
            return;
        }
        self.outline_width = width;
        cx.notify();
    }

    /// 外轮廓间距（0..100）。
    pub fn set_outline_distance(&mut self, distance: f64, cx: &mut Context<Self>) {
        if !distance.is_finite() {
            return;
        }
        let distance = distance.clamp(0.0, 100.0);
        if (self.outline_distance - distance).abs() < f64::EPSILON {
            return;
        }
        self.outline_distance = distance;
        cx.notify();
    }

    /// 主波颜色（None = 强调色）。
    pub fn set_wave_color(&mut self, color: Option<Hsla>, cx: &mut Context<Self>) {
        if self.wave_color == color {
            return;
        }
        self.wave_color = color;
        cx.notify();
    }

    /// 未填充区颜色（None = Base）。
    pub fn set_background_color(&mut self, color: Option<Hsla>, cx: &mut Context<Self>) {
        if self.background_color == color {
            return;
        }
        self.background_color = color;
        cx.notify();
    }

    /// 外轮廓颜色（None = 主波色）。
    pub fn set_outline_color(&mut self, color: Option<Hsla>, cx: &mut Context<Self>) {
        if self.outline_color == color {
            return;
        }
        self.outline_color = color;
        cx.notify();
    }

    /// 未浸没文字色（None = Text）。
    pub fn set_text_color(&mut self, color: Option<Hsla>, cx: &mut Context<Self>) {
        if self.text_color == color {
            return;
        }
        self.text_color = color;
        cx.notify();
    }

    /// 浸没文字色（None = HighlightedText）。
    pub fn set_submerged_text_color(&mut self, color: Option<Hsla>, cx: &mut Context<Self>) {
        if self.submerged_text_color == color {
            return;
        }
        self.submerged_text_color = color;
        cx.notify();
    }

    /// 中心文字字号（0 = 自动；0..200）。
    pub fn set_content_font_pixel_size(&mut self, size: f64, cx: &mut Context<Self>) {
        if !size.is_finite() {
            return;
        }
        let size = size.clamp(0.0, 200.0);
        if (self.content_font_pixel_size - size).abs() < f64::EPSILON {
            return;
        }
        self.content_font_pixel_size = size;
        cx.notify();
    }

    /// 文本可见性。
    pub fn set_text_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.text_visible == visible {
            return;
        }
        self.text_visible = visible;
        cx.notify();
    }

    /// 显示文本。
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        if self.text == text {
            return;
        }
        self.text = text;
        cx.notify();
    }

    /// 推进一帧相位（dt 毫秒）。
    pub fn advance(&mut self, elapsed_ms: f64) {
        self.phase = liquid_gauge_phase_step(
            self.phase,
            elapsed_ms,
            self.wave_animation_duration as f64,
        );
    }
}

impl Default for LiquidGaugeState {
    fn default() -> Self {
        Self::new()
    }
}

/// 启停水波动画（16ms 帧；`animationEnabled && amplitude > 0` 时运行）。
pub fn set_liquid_gauge_playing(
    state: &Entity<LiquidGaugeState>,
    playing: bool,
    cx: &mut App,
) {
    let (should_run, epoch) = state.update(cx, |s, cx| {
        s.running = playing && s.animation_enabled && s.wave_amplitude > 0.0;
        s.epoch = s.epoch.wrapping_add(1);
        cx.notify();
        (s.running, s.epoch)
    });
    if !should_run {
        return;
    }
    let state = state.clone();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(LIQUID_GAUGE_FRAME_MS))
                .await;
            let keep = state.update(cx, |s, cx| {
                if !s.running || s.epoch != epoch {
                    return false;
                }
                s.advance(LIQUID_GAUGE_FRAME_MS as f64);
                cx.notify();
                true
            });
            if !keep {
                break;
            }
        }
    })
    .detach();
}

/// 绘制多边形到窗口。
fn paint_liquid_polygon(
    window: &mut Window,
    points: &[(f64, f64)],
    ox: f64,
    oy: f64,
    color: Hsla,
) {
    if points.len() < 3 {
        return;
    }
    let mut b = PathBuilder::fill();
    b.move_to(point(px((ox + points[0].0) as f32), px((oy + points[0].1) as f32)));
    for &(x, y) in &points[1..] {
        b.line_to(point(px((ox + x) as f32), px((oy + y) as f32)));
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 绘制外轮廓描边。
fn paint_liquid_outline(
    window: &mut Window,
    points: &[(f64, f64)],
    ox: f64,
    oy: f64,
    width: f64,
    color: Hsla,
) {
    if points.len() < 2 || width <= 0.0 {
        return;
    }
    let mut b = PathBuilder::stroke(px(width as f32));
    b.move_to(point(px((ox + points[0].0) as f32), px((oy + points[0].1) as f32)));
    for &(x, y) in &points[1..] {
        b.line_to(point(px((ox + x) as f32), px((oy + y) as f32)));
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 水波图控件（`ExLiquidGauge`）：四形状轮廓 + 双层正弦水波 + 中心双色文本。
///
/// 尺寸需调用方显式给定（gpui 无 sizeHint；Qt 最小 56×56、建议 180×180）。
pub fn liquid_gauge(
    id: impl Into<ElementId>,
    state: &Entity<LiquidGaugeState>,
    width: f64,
    height: f64,
    cx: &App,
) -> AnyElement {
    let id = id.into();
    let s = state.read(cx);
    let p = cx.dtk_palette().clone();

    let side = width.min(height);
    let fraction = liquid_gauge_value_fraction(s.value, s.minimum, s.maximum);
    let shape = s.shape;
    let outer = liquid_gauge_outer_bounds(width, height, s.outline_width);
    let inner = liquid_gauge_inner_bounds(outer, s.outline_width, s.outline_distance);
    let amplitude =
        liquid_gauge_amplitude(s.wave_amplitude, inner.height, fraction);
    let baseline = liquid_gauge_baseline(inner, fraction);
    let phase = s.phase * std::f64::consts::TAU;

    // 颜色：显式 > 调色板回退（Normal 组；禁用态的显式色由调用方先乘 α）。
    let group = ColorGroup::Normal;
    let wave = s
        .wave_color
        .unwrap_or_else(|| p.q(group, Role::Highlight).to_hsla());
    let background = s
        .background_color
        .unwrap_or_else(|| p.q(group, Role::Base).to_hsla());
    let outline = s
        .outline_color
        .unwrap_or(wave);
    let dry_text = s
        .text_color
        .unwrap_or_else(|| p.q(group, Role::Text).to_hsla());
    let wet_text = s
        .submerged_text_color
        .unwrap_or_else(|| p.q(group, Role::HighlightedText).to_hsla());
    let rear_wave = Hsla {
        a: wave.a * s.secondary_wave_opacity as f32,
        ..wave
    };

    let shape_outer = liquid_shape_points(shape, outer, 96);
    let shape_inner = liquid_shape_points(shape, inner, 96);

    let rear_phase = -phase * 0.78 + std::f64::consts::PI * 0.55;
    let rear_baseline = baseline + amplitude * 0.18;
    let rear_amplitude = amplitude * 0.82;
    let wave_count = s.wave_count;
    let inner_copy = inner;
    let rear_poly = liquid_wave_polygon(
        &shape_inner,
        inner_copy,
        rear_baseline,
        rear_amplitude,
        rear_phase,
        wave_count,
        2.0,
    );
    let front_poly = liquid_wave_polygon(
        &shape_inner,
        inner_copy,
        baseline,
        amplitude,
        phase,
        wave_count,
        2.0,
    );

    let outline_width = s.outline_width;
    let secondary_opacity = s.secondary_wave_opacity;
    let font_px = liquid_gauge_text_pixel_size(side, shape, s.content_font_pixel_size);
    let text = s.text.clone();
    let text_visible = s.text_visible && !text.is_empty();

    // 文本：干燥层整区；浸没层用「下移容器 + overflow_hidden」近似 Qt 的波路径裁剪
    // （波形近似水平，交界误差 < 一个波幅；已在模块文档记录）。
    let text_box = inner.adjusted(4.0, 4.0, -4.0, -4.0);
    let dry_layer = div()
        .absolute()
        .left(px(text_box.left() as f32))
        .top(px(text_box.top() as f32))
        .w(px(text_box.width as f32))
        .h(px(text_box.height as f32))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(font_px as f32))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(dry_text)
        .child(text.clone());

    let wet_layer_at = |top: f64, color: Hsla| -> AnyElement {
        let clip_h = (inner.bottom() - top).max(0.0);
        div()
            .absolute()
            .left(px(text_box.left() as f32))
            .top(px(top as f32))
            .w(px(text_box.width as f32))
            .h(px(clip_h as f32))
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px((text_box.top() - top) as f32))
                    .w(px(text_box.width as f32))
                    .h(px(text_box.height as f32))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(font_px as f32))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color)
                    .child(text.clone()),
            )
            .into_any_element()
    };

    let canvas_layer = canvas(
        |_, _, _| (),
        move |bounds, _, window, _cx| {
            let ox = f32::from(bounds.origin.x) as f64;
            let oy = f32::from(bounds.origin.y) as f64;
            paint_liquid_polygon(window, &shape_inner, ox, oy, background);
            if secondary_opacity > 0.0 {
                paint_liquid_polygon(window, &rear_poly, ox, oy, rear_wave);
            }
            paint_liquid_polygon(window, &front_poly, ox, oy, wave);
            paint_liquid_outline(window, &shape_outer, ox, oy, outline_width, outline);
        },
    )
    .absolute()
    .inset_0();

    let a11y_id = a11y::id("liquid_gauge", &id.to_string());
    div()
        .id(id)
        .a11y_role(a11y::Role::ProgressIndicator)
        .a11y_id(a11y_id)
        .a11y_label(a11y::label(a11y::KEY_LIQUID_GAUGE))
        .aria_numeric_value(s.value)
        .aria_min_numeric_value(s.minimum)
        .aria_max_numeric_value(s.maximum)
        .relative()
        .w(px(width as f32))
        .h(px(height as f32))
        .flex_shrink_0()
        .child(canvas_layer)
        .when(text_visible, |el| {
            el.child(dry_layer).child(wet_layer_at(baseline, wet_text))
                .when(secondary_opacity > 0.0, |el| {
                    let rear_text = Hsla {
                        a: wet_text.a * secondary_opacity as f32,
                        ..wet_text
                    };
                    el.child(wet_layer_at(rear_baseline, rear_text))
                })
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_water_image_size_is_five_and_110_percent() {
        let (w, h) = water_image_size(100.0, 100.0);
        assert!((w - 500.0).abs() < 1e-9 && (h - 110.0).abs() < 1e-9);
        let (w, h) = water_image_size(200.0, 100.0);
        assert!((w - 1000.0).abs() < 1e-9 && (h - 110.0).abs() < 1e-9);
    }

    #[test]
    fn effects_water_level_follows_dtk_formula() {
        // (100 - value - 10)% × h
        assert_eq!(water_level_y(200.0, 50), 80.0);
        assert_eq!(water_level_y(200.0, 0), 180.0);
        assert_eq!(water_level_y(200.0, 100), -20.0);
        // Qt int 运算向零截断：−9×98/100 = −8（不是 −8.82）。
        assert_eq!(water_level_y(98.0, 99), -8.0);
    }

    #[test]
    fn effects_water_front_offset_wraps_at_12_5s() {
        let w = 200.0;
        assert!((water_front_offset(0.0, w) - w).abs() < 1e-9);
        // 12.5s 恰好走完 5w 回到起点。
        assert!((water_front_offset(12.5, w) - w).abs() < 1e-6);
        // 中途递减且值域 (−4w, w]。
        let mid = water_front_offset(6.25, w);
        assert!(mid < w && mid > -4.0 * w);
        assert!((mid - (w - 0.4 * w * 6.25)).abs() < 1e-6);
    }

    #[test]
    fn effects_water_back_offset_wraps_at_25_over_3s() {
        let w = 100.0;
        assert_eq!(water_back_offset(0.0, w), 0.0);
        assert!((water_back_offset(25.0 / 3.0, w) - 0.0).abs() < 1e-6);
        let v = water_back_offset(1.0, w);
        assert!((v - 60.0).abs() < 1e-6 && v < 5.0 * w);
    }

    #[test]
    fn effects_water_animation_cycle_is_common_multiple() {
        // 25s 时 front 走 2 圈、back 走 3 圈，都回到 0 相位。
        for w in [100.0, 200.0] {
            assert!((water_front_offset(WATER_ANIMATION_CYCLE_S, w) - w).abs() < 1e-6);
            assert!(water_back_offset(WATER_ANIMATION_CYCLE_S, w).abs() < 1e-6);
        }
    }

    #[test]
    fn effects_water_pop_resets_past_value() {
        // ySpeed 1.0 → 每次 tick 0.825；value 50 在第 61 tick 越过 50 → 清零。
        assert!((water_pop_y(0.0, 50, 1.0) - 0.0).abs() < 1e-9);
        assert!((water_pop_y(30.0 * WATER_TIMER_MS / 1000.0, 50, 1.0) - 24.75).abs() < 1e-9);
        assert!((water_pop_y(60.0 * WATER_TIMER_MS / 1000.0, 50, 1.0) - 49.5).abs() < 1e-9);
        // 第 61 tick（2.013s）：49.5+0.825 越过 50 → 归零（不是取模的 0.325）。
        assert_eq!(water_pop_y(61.0 * WATER_TIMER_MS / 1000.0, 50, 1.0), 0.0);
        // 清零后从 0 重新累加：第 62 tick = 0.825。
        assert!((water_pop_y(62.0 * WATER_TIMER_MS / 1000.0, 50, 1.0) - 0.825).abs() < 1e-12);
        assert_eq!(water_pop_y(3.0, 0, 1.0), 0.0);
    }

    #[test]
    fn effects_water_pop_x_matches_sine_formula() {
        // Qt 源码用字面量 3.14：y=25 → sin(1.57)≈1；xSpeed=1.2 → 50+21.6=71.6。
        assert!((water_pop_x(25.0, 1.2) - 71.6).abs() < 1e-4);
        // y=0 → 50。
        assert!((water_pop_x(0.0, -1.8) - 50.0).abs() < 1e-9);
        // y=25、xSpeed=−1.8 → sin(1.57)≈1 → 50−32.4；y=75 方向相反。
        assert!((water_pop_x(25.0, -1.8) - 17.6).abs() < 1e-4);
        assert!((water_pop_x(75.0, -1.8) - 82.4).abs() < 1e-4);
    }

    #[test]
    fn effects_water_text_font_sizes() {
        assert_eq!(water_text_font(100.0, 50), 40.0);
        assert_eq!(water_text_font(100.0, 100), 35.0);
        assert_eq!(water_percent_font(100.0, 50), 20.0);
        // Qt `font.pixelSize()/2` 是整数除法：35/2 = 17。
        assert_eq!(water_percent_font(100.0, 100), 17.0);
    }

    #[test]
    fn effects_water_wave_colors_match_theme_assets() {
        assert_eq!(water_wave_color(false, true).to_hex(), "#01C4FF");
        assert_eq!(water_wave_color(false, false).to_hex(), "#007DFF");
        assert_eq!(water_wave_color(true, true).to_hex(), "#0172FF");
        assert_eq!(water_wave_color(true, false).to_hex(), "#0031A7");
    }

    #[test]
    fn effects_wave_table_endpoints_and_crest() {
        // SVG 顶边：左端 13.846（y=0 竖边起点）、右端 14.169；波谷贴近 0。
        assert!((wave_y_at(0.0) - 13.846).abs() < 0.01);
        assert!((wave_y_at(383.0) - 14.169).abs() < 0.01);
        let crest = (0..=766).map(|i| wave_y_at(i as f64 * 0.5)).fold(f64::MAX, f64::min);
        assert!(crest < 0.05, "crest {crest}");
        // 插值：0.25 处位于两端之间。
        let a = wave_y_at(10.0);
        let b = wave_y_at(10.5);
        let m = wave_y_at(10.25);
        assert!(m >= a.min(b) - 1e-6 && m <= a.max(b) + 1e-6);
        // 表外 clamp。
        assert_eq!(wave_y_at(-5.0), wave_y_at(0.0));
        assert_eq!(wave_y_at(999.0), wave_y_at(383.0));
    }

    #[test]
    fn effects_tick_duration_uses_integer_division() {
        // Qt：int(content->width() / fixPixel) * 1000
        assert_eq!(tick_duration_ms(200.0, 30.0), 6000);
        assert_eq!(tick_duration_ms(300.0, 30.0), 10000);
        // 长度不足 1s 时 Qt 得 0ms；gpui 动画用 0 会异常，这里夹到 1ms。
        assert_eq!(tick_duration_ms(29.0, 30.0), 1);
        assert_eq!(tick_duration_ms(0.0, 30.0), 1);
    }

    #[test]
    fn effects_tick_frame_snaps_to_integers_like_qt() {
        // 360px / 30px/s = 12s；t=0.25 → 90px 整；t=0.333 → 119.88 → qRound 120。
        assert_eq!(tick_frame_offsets(TickDirection::LeftToRight, 360.0, 0.25), (90.0, -270.0));
        assert_eq!(tick_frame_offsets(TickDirection::LeftToRight, 360.0, 0.333), (120.0, -240.0));
        assert_eq!(tick_frame_offsets(TickDirection::RightToLeft, 360.0, 0.25), (-90.0, 270.0));
        assert_eq!(tick_frame_offsets(TickDirection::TopToBottom, 32.0, 0.5), (16.0, -16.0));
        assert_eq!(tick_frame_offsets(TickDirection::BottomToTop, 32.0, 0.5), (-16.0, 16.0));
    }

    #[test]
    fn effects_tick_offsets_page_in_next_copy() {
        // LeftToRight：主副本 0→len，副副本比它落后 len。
        assert_eq!(tick_offsets(TickDirection::LeftToRight, 200.0, 0.0), (0.0, -200.0));
        assert_eq!(tick_offsets(TickDirection::LeftToRight, 200.0, 0.5), (100.0, -100.0));
        assert_eq!(tick_offsets(TickDirection::LeftToRight, 200.0, 1.0), (200.0, 0.0));
        // RightToLeft：主副本 0→−len。
        assert_eq!(tick_offsets(TickDirection::RightToLeft, 200.0, 0.5), (-100.0, 100.0));
        // 纵向同理。
        assert_eq!(tick_offsets(TickDirection::TopToBottom, 24.0, 1.0), (24.0, 0.0));
        assert_eq!(tick_offsets(TickDirection::BottomToTop, 24.0, 0.5), (-12.0, 12.0));
    }

    #[test]
    fn effects_tick_direction_cycle_and_axis() {
        use TickDirection::*;
        assert_eq!(LeftToRight.next(), RightToLeft);
        assert_eq!(RightToLeft.next(), TopToBottom);
        assert_eq!(TopToBottom.next(), BottomToTop);
        assert_eq!(BottomToTop.next(), LeftToRight);
        assert!(LeftToRight.is_horizontal() && RightToLeft.is_horizontal());
        assert!(!TopToBottom.is_horizontal() && !BottomToTop.is_horizontal());
        assert_eq!(LeftToRight.sign(), 1.0);
        assert_eq!(BottomToTop.sign(), -1.0);
    }

    #[test]
    fn effects_water_state_tracks_value_and_phase() {
        let mut s = WaterProgressState::new();
        assert_eq!(s.value(), -1);
        assert!(s.text_visible());
        assert!(!s.is_playing());
        s.set_value(60);
        s.set_text_visible(false);
        assert_eq!(s.value(), 60);
        assert!(!s.text_visible());
        let s = WaterProgressState::new().with_value(99).with_elapsed_ms(1500.0);
        assert_eq!(s.value(), 99);
        assert_eq!(s.elapsed_ms(), 1500.0);
    }

    #[test]
    fn liquid_gauge_fraction_and_baseline() {
        assert_eq!(liquid_gauge_value_fraction(-1.0, 0.0, 100.0), 0.0);
        assert_eq!(liquid_gauge_value_fraction(50.0, 0.0, 100.0), 0.5);
        assert_eq!(liquid_gauge_value_fraction(120.0, 0.0, 100.0), 1.0);
        assert_eq!(liquid_gauge_value_fraction(5.0, 10.0, 10.0), 0.0);
        let inner = LiquidGaugeRect::new(0.0, 0.0, 100.0, 100.0);
        assert_eq!(liquid_gauge_baseline(inner, 0.0), 100.0);
        assert_eq!(liquid_gauge_baseline(inner, 0.25), 75.0);
        assert_eq!(liquid_gauge_baseline(inner, 1.0), 0.0);
    }

    #[test]
    fn liquid_gauge_bounds_inset_by_outline() {
        // 180×180、outline 2：outerInset = max(1, 2) = 2 → outer 176×176 @ (2,2)。
        let outer = liquid_gauge_outer_bounds(180.0, 180.0, 2.0);
        assert_eq!(outer, LiquidGaugeRect::new(2.0, 2.0, 176.0, 176.0));
        // innerInset = 1 + 3 = 4 → 168×168 @ (6,6)。
        let inner = liquid_gauge_inner_bounds(outer, 2.0, 3.0);
        assert_eq!(inner, LiquidGaugeRect::new(6.0, 6.0, 168.0, 168.0));
        // 非正方形：正方形按 min 边居中。
        let wide = liquid_gauge_outer_bounds(300.0, 100.0, 2.0);
        assert_eq!(wide.width, 96.0);
        assert_eq!(wide.center_x(), 150.0);
    }

    #[test]
    fn liquid_gauge_amplitude_attenuates_at_edges() {
        assert_eq!(liquid_gauge_edge_attenuation(0.0), 0.0);
        assert!((liquid_gauge_edge_attenuation(0.5) - 1.0).abs() < 1e-12);
        assert!((liquid_gauge_amplitude(50.0, 100.0, 0.5) - 14.0).abs() < 1e-12); // min(50, 14)
        assert_eq!(liquid_gauge_amplitude(6.0, 100.0, 0.0), 0.0);
        assert_eq!(liquid_gauge_amplitude(6.0, 100.0, 0.5), 6.0);
    }

    #[test]
    fn liquid_gauge_phase_wraps() {
        assert!((liquid_gauge_phase_step(0.5, 1200.0, 2400.0) - 0.0).abs() < 1e-12);
        assert!((liquid_gauge_phase_step(0.9, 1200.0, 2400.0) - 0.4).abs() < 1e-12);
        assert!((liquid_gauge_phase_step(0.5, -600.0, 2400.0) - 0.25).abs() < 1e-12);
        assert_eq!(liquid_gauge_phase_step(0.5, 100.0, 0.0), 0.5);
    }

    #[test]
    fn liquid_gauge_text_size_and_format() {
        assert_eq!(liquid_gauge_text_pixel_size(180.0, LiquidGaugeShape::Circle, 0.0), 32.0);
        assert_eq!(liquid_gauge_text_pixel_size(180.0, LiquidGaugeShape::Pin, 0.0), 25.0);
        assert_eq!(liquid_gauge_text_pixel_size(180.0, LiquidGaugeShape::Circle, 12.0), 12.0);
        assert_eq!(liquid_gauge_text_pixel_size(10.0, LiquidGaugeShape::Circle, 0.0), 10.0);
        assert_eq!(liquid_gauge_display_text("%p%", 50.0, 0.0, 100.0), "50%");
        assert_eq!(liquid_gauge_display_text("%v/%m", 30.0, 0.0, 200.0), "30/200");
        assert_eq!(liquid_gauge_display_text("%p", 1.0, 0.0, 3.0), "33");
        assert_eq!(liquid_gauge_display_text("%p", 5.0, 5.0, 5.0), "0");
    }

    #[test]
    fn liquid_shape_points_and_spans() {
        let bounds = LiquidGaugeRect::new(0.0, 0.0, 100.0, 100.0);
        let rect = liquid_shape_points(LiquidGaugeShape::Rect, bounds, 16);
        assert_eq!(liquid_shape_span_at(&rect, 50.0), Some((0.0, 100.0)));
        assert_eq!(liquid_shape_span_at(&rect, -1.0), None);

        let tri = liquid_shape_points(LiquidGaugeShape::Triangle, bounds, 16);
        assert_eq!(tri.len(), 3);
        let (top, bottom) = liquid_shape_span_at(&tri, 25.0).unwrap();
        assert!((top - 50.0).abs() < 1e-12);
        assert!((bottom - 100.0).abs() < 1e-12);

        let circle = liquid_shape_points(LiquidGaugeShape::Circle, bounds, 64);
        let (ct, cb) = liquid_shape_span_at(&circle, 50.0).unwrap();
        assert!((ct - 0.0).abs() < 1.0);
        assert!((cb - 100.0).abs() < 1.0);

        let pin = liquid_shape_points(LiquidGaugeShape::Pin, bounds, 64);
        assert!(pin.len() > 40);
        assert!(liquid_shape_span_at(&pin, 50.0).is_some());
    }

    #[test]
    fn liquid_wave_polygon_clips_to_shape() {
        let bounds = LiquidGaugeRect::new(0.0, 0.0, 100.0, 100.0);
        let shape = liquid_shape_points(LiquidGaugeShape::Rect, bounds, 16);
        let poly = liquid_wave_polygon(&shape, bounds, 50.0, 0.0, 0.0, 3, 10.0);
        assert_eq!(poly.first(), Some(&(0.0, 100.0)));
        assert_eq!(poly.last(), Some(&(100.0, 100.0)));
        assert!(poly
            .iter()
            .all(|&(x, y)| (0.0..=100.0).contains(&x) && (0.0..=100.0).contains(&y)));
        // 无振幅时曲线贴基线。
        let inner: Vec<f64> = poly[1..poly.len() - 1].iter().map(|p| p.1).collect();
        assert!(inner.iter().all(|&y| (y - 50.0).abs() < 1e-12));
        // 振幅被形状钳住：基线 5 + 振幅 50 → y 不下于 0。
        let poly = liquid_wave_polygon(&shape, bounds, 5.0, 50.0, 0.0, 1, 1.0);
        assert!(poly.iter().all(|&(_, y)| y >= -1e-12));
    }

    #[test]
    fn liquid_gauge_state_advances_phase() {
        let mut s = LiquidGaugeState::new();
        assert_eq!(s.wave_amplitude, 6.0);
        assert_eq!(s.wave_count, 3);
        assert_eq!(s.shape, LiquidGaugeShape::Circle);
        assert!(!s.is_running());
        s.advance(1200.0);
        assert!((s.phase() - 0.5).abs() < 1e-12);
        s.advance(1200.0);
        assert!(s.phase() < 1e-12);
        let fixed = LiquidGaugeState::new().with_phase(1.25);
        assert!((fixed.phase() - 0.25).abs() < 1e-12);
    }
}
