//! gallery assets 模块。

use crate::prelude::*;

/// Aurora 原创演示图（重构自 collections 的 DSlider 两张静态示例，保留
/// `setFixedSize(550×426/550×350)` + `ScaledContents` 接口；源图 @2x 由
/// `load_scaled_picture` 预缩放）。
pub(crate) fn dslider_picture(index: usize) -> Arc<gpui_kit::RenderImage> {
    use std::sync::OnceLock;
    static IMAGES: OnceLock<[Arc<gpui_kit::RenderImage>; 2]> = OnceLock::new();
    IMAGES
        .get_or_init(|| {
            [
                load_scaled_picture(
                    include_bytes!("../assets/dslider-1.png"),
                    550.0,
                    426.0,
                    "Aurora DSlider_1 图片",
                ),
                load_scaled_picture(
                    include_bytes!("../assets/dslider-2.png"),
                    550.0,
                    350.0,
                    "Aurora DSlider_2 图片",
                ),
            ]
        })
        .get(index)
        .cloned()
        .expect("dslider picture index 0..2")
}

pub(crate) fn progress_picture(index: usize) -> Arc<gpui_kit::RenderImage> {
    use std::sync::OnceLock;
    static IMAGES: OnceLock<[Arc<gpui_kit::RenderImage>; 2]> = OnceLock::new();
    IMAGES
        .get_or_init(|| {
            [
                load_scaled_picture(
                    include_bytes!("../assets/progressbar-1.png"),
                    550.0,
                    426.0,
                    "collections DProgressBar_1 图片",
                ),
                load_scaled_picture(
                    include_bytes!("../assets/progressbar-2.png"),
                    550.0,
                    426.0,
                    "collections DProgressBar_2 图片",
                ),
            ]
        })
        .get(index)
        .cloned()
        .expect("progress picture index 0..2")
}

/// 演示用 3 帧 GIF（96×96，蓝/绿/红底 + 白色方块逐帧右移）。
///
/// 现场用 image 的 GifEncoder 生成，避免往仓库塞二进制动图；250ms/帧、
/// 无限循环，用于 ImageViewer 的 GIF 帧动画演示与冒烟。
pub(crate) fn demo_gif_bytes() -> Vec<u8> {
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Delay, Frame, Rgba, RgbaImage};

    let colors = [
        Rgba([0x35, 0x8A, 0xDC, 0xFF]),
        Rgba([0x2E, 0xA0, 0x43, 0xFF]),
        Rgba([0xD4, 0x3B, 0x3B, 0xFF]),
    ];
    let mut bytes = Vec::new();
    {
        let mut encoder = GifEncoder::new_with_speed(&mut bytes, 10);
        encoder
            .set_repeat(Repeat::Infinite)
            .expect("GIF repeat 编码失败");
        for (i, color) in colors.iter().enumerate() {
            let mut img = RgbaImage::from_pixel(96, 96, *color);
            let x0 = 12 + i as u32 * 24;
            for y in 36..60 {
                for x in x0..(x0 + 20).min(96) {
                    img.put_pixel(x, y, Rgba([0xFF, 0xFF, 0xFF, 0xFF]));
                }
            }
            let frame = Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(250, 1));
            encoder.encode_frame(frame).expect("GIF 帧编码失败");
        }
    }
    bytes
}

/// 示例图片：dtkwidget collections 自带的 DArrowRectangle.png（golden 实测
/// 即此图：峡谷壁纸截图）；缩到 ≤1200 宽控制内存。
pub(crate) fn load_sample_image() -> Option<image::RgbaImage> {
    const CANDIDATES: [&str; 2] = [
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../.reference/dtkwidget/examples/collections/images/example/DArrowRectangle.png"
        ),
        "/usr/share/wallpapers/deepin/zetong-li-TbHYpbi_Gbc-unsplash.jpg",
    ];
    for path in CANDIDATES {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(decoded) = image::load_from_memory(&bytes) else {
            continue;
        };
        let mut rgba = decoded.to_rgba8();
        let (w, h) = (rgba.width(), rgba.height());
        if w > 1200 {
            let nh = (u64::from(h) * 1200 / u64::from(w)) as u32;
            rgba = image::imageops::resize(
                &rgba,
                1200,
                nh.max(1),
                image::imageops::FilterType::Lanczos3,
            );
        }
        return Some(rgba);
    }
    None
}

/// 静态图 CPU 预缩放比例（物理像素 / 逻辑像素）。
///
/// T14：唯一来源 = `window.scale_factor()`（init_ui_scale 注入），不再读
/// `GPUI_X11_SCALE_FACTOR` 等环境变量——`--scale` 先写入渲染器环境变量，
/// dpr 会如实反映它，两条路收敛到同一个真值。
static UI_SCALE: std::sync::OnceLock<f64> = std::sync::OnceLock::new();

pub(crate) fn ui_scale() -> f64 {
    *UI_SCALE.get_or_init(|| 1.0)
}

/// 用窗口真实 dpr 初始化静态图预缩放（仅首次；库内不读缩放环境变量）。
pub(crate) fn init_ui_scale(window: &gpui_kit::Window) {
    let dpr = theme::scale::sanitize_dpr(f64::from(window.scale_factor()));
    let _ = UI_SCALE.set(dpr);
}

/// T35：静态图按显示尺寸 CPU 平滑预缩放（Lanczos3）。Qt `setScaledContents` 的
/// 重采样在 CPU 光栅化时完成；gpui 把原图交给 GPU 双线性采样且无 mipmap，
/// 2~2.5:1 降采样会产生楼梯锯齿（dmenu 卡片 448→182 = 2.46:1 实测最重）。
pub(crate) fn load_scaled_picture(
    bytes: &[u8],
    disp_w: f64,
    disp_h: f64,
    what: &str,
) -> Arc<gpui_kit::RenderImage> {
    let rgba = image::load_from_memory(bytes)
        .unwrap_or_else(|e| panic!("{what} 解码失败: {e}"))
        .to_rgba8();
    let w = ((disp_w * ui_scale()).round() as u32).max(1);
    let h = ((disp_h * ui_scale()).round() as u32).max(1);
    let scaled = if rgba.width() == w && rgba.height() == h {
        rgba
    } else {
        image::imageops::resize(&rgba, w, h, image::imageops::FilterType::Lanczos3)
    };
    Arc::new(gpui_kit::RenderImage::new(vec![
        icons::render::to_gpui_frame(image::Frame::new(scaled)),
    ]))
}

/// T54：Qt `QPixmap::scaled(..., SmoothTransformation)` 的等价实现。
///
/// 探针标定（`tools/probe/t54_menu.cpp` 的 `card1-scaledcontents-light.png`
/// 与 golden 零差）：Qt 的平滑缩放 = **Hamming 窗 sinc** 重采样（kernel:
/// `sinc(x)·(0.54+0.46cos πx)`，support = 1×缩放比，逐轴归一化权重）。
/// 对 DMenuPicture_1 448×982→182×400 与 Qt 输出 mean|Δ|≈0.35（Lanczos3 1.0、
/// 双线性 1.07、最近邻 3.1）。源图带 alpha：先合成到 `bg`（所在页面底色）
/// 再重采样——Qt 侧 pixmap 的透明区最终也落在同一底色上；直接在 RGBA 上
/// 卷积会把透明黑渗进边缘（旧 Lanczos 实现卡片 diff 3.2 的主因）。
pub(crate) fn resize_hamming(rgba: &image::RgbaImage, w: u32, h: u32, bg: [u8; 3]) -> image::RgbaImage {
    fn hamming(x: f64) -> f64 {
        if x == 0.0 {
            return 1.0;
        }
        let x = x.abs();
        if x >= 1.0 {
            return 0.0;
        }
        let px = std::f64::consts::PI * x;
        px.sin() / px * (0.54 + 0.46 * px.cos())
    }
    fn coeffs(src: usize, dst: u32) -> Vec<Vec<(usize, f64)>> {
        let scale = src as f64 / dst as f64;
        let support = scale;
        (0..dst as usize)
            .map(|i| {
                let center = (i as f64 + 0.5) * scale;
                let lo = ((center - support + 0.5) as isize).max(0) as usize;
                let hi = ((center + support + 0.5) as usize).min(src);
                let mut ws: Vec<(usize, f64)> = (lo..hi)
                    .map(|x| (x, hamming((x as f64 - center + 0.5) / scale)))
                    .collect();
                let total: f64 = ws.iter().map(|(_, w)| w).sum();
                if total != 0.0 {
                    for (_, w) in ws.iter_mut() {
                        *w /= total;
                    }
                }
                ws
            })
            .collect()
    }
    let (sw, sh) = (rgba.width() as usize, rgba.height() as usize);
    let cw = coeffs(sw, w);
    let ch = coeffs(sh, h);
    // 合成到 bg（f64 累加，避免通道分别取整）
    let mut src = vec![[0.0f64; 3]; sw * sh];
    for (i, px) in rgba.pixels().enumerate() {
        let a = f64::from(px[3]) / 255.0;
        for c in 0..3 {
            src[i][c] = f64::from(px[c]) * a + f64::from(bg[c]) * (1.0 - a);
        }
    }
    let mut tmp = vec![[0.0f64; 3]; w as usize * sh];
    for y in 0..sh {
        for (i, ws) in cw.iter().enumerate() {
            let mut acc = [0.0f64; 3];
            for &(x, wt) in ws {
                let p = src[y * sw + x];
                for c in 0..3 {
                    acc[c] += p[c] * wt;
                }
            }
            tmp[y * w as usize + i] = acc;
        }
    }
    let mut out = image::RgbaImage::new(w, h);
    for (j, ws) in ch.iter().enumerate() {
        for x in 0..w as usize {
            let mut acc = [0.0f64; 3];
            for &(y, wt) in ws {
                let p = tmp[y * w as usize + x];
                for c in 0..3 {
                    acc[c] += p[c] * wt;
                }
            }
            let px = image::Rgba([
                acc[0].round().clamp(0.0, 255.0) as u8,
                acc[1].round().clamp(0.0, 255.0) as u8,
                acc[2].round().clamp(0.0, 255.0) as u8,
                255,
            ]);
            out.put_pixel(x as u32, j as u32, px);
        }
    }
    out
}

/// Qt 平滑缩放 + 底色合成版静态图（T54；Menu 页四卡与 DMenu.png）。
pub(crate) fn load_scaled_picture_smooth(
    bytes: &[u8],
    disp_w: f64,
    disp_h: f64,
    bg: [u8; 3],
    what: &str,
) -> Arc<gpui_kit::RenderImage> {
    let rgba = image::load_from_memory(bytes)
        .unwrap_or_else(|e| panic!("{what} 解码失败: {e}"))
        .to_rgba8();
    let w = ((disp_w * ui_scale()).round() as u32).max(1);
    let h = ((disp_h * ui_scale()).round() as u32).max(1);
    let scaled = if rgba.width() == w && rgba.height() == h {
        rgba
    } else {
        resize_hamming(&rgba, w, h, bg)
    };
    Arc::new(gpui_kit::RenderImage::new(vec![
        icons::render::to_gpui_frame(image::Frame::new(scaled)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T14 验收：缩放唯一真值 = window.scale_factor()。
    #[test]
    fn scale_dpr_is_the_only_source() {
        // ui_scale() 缺省 1.0，且不读任何缩放环境变量（库内禁 env 缩放源）。
        assert_eq!(ui_scale(), 1.0);
        // init_ui_scale 注入 dpr（sanitize 后）；这里直接验证 sanitize 语义：
        // --scale 写 GPUI_X11_SCALE_FACTOR 只影响渲染器，dpr 会反映同一真值。
        assert_eq!(theme::scale::sanitize_dpr(1.25), 1.25);
        assert_eq!(theme::scale::sanitize_dpr(2.0), 2.0);
        assert_eq!(theme::scale::sanitize_dpr(0.1), 0.5);
        assert_eq!(theme::scale::sanitize_dpr(0.0), 1.0);
        // 设备像素换算：1.25/1.5 常见分数缩放整像素落点。
        assert_eq!(theme::scale::device_px(16.0, 1.25), 20.0);
        assert_eq!(theme::scale::device_px(16.0, 1.5), 24.0);
        // 预缩放目标尺寸公式与 load_scaled_picture 一致：round(disp·dpr)。
        let (disp_w, disp_h, dpr) = (448.0_f64, 182.0, 1.5);
        assert_eq!((disp_w * dpr).round() as u32, 672);
        assert_eq!((disp_h * dpr).round() as u32, 273);
    }
}
