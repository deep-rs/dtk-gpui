//! DCI 图层渲染：webp 解码（含动图逐帧）、alpha8 蒙版、DDciIconPalette 着色。
//!
//! 对照 `ddciicon.cpp` 的 `readImageData` + `DDciIconPrivate::paint`：
//! - 缩放：`scaledSize = round(pixmapScale * max(w,h))`，KeepAspectRatio
//! - alpha8：解码后取 alpha 通道为蒙版（C++ 把位图重解释为 Format_Alpha8）
//! - 着色：role != NoPalette 且调色板提供该角色色 →
//!   `adjustColor(角色色, 层 8 项微调)` → SourceIn 填充
//!   （结果 rgb = 填充色，alpha = 蒙版 alpha × 填充色 alpha）
//! - role == NoPalette 或角色色无效：保留原始像素

use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder as _, ImageFormat, RgbaImage};

use theme::{adjust_color, DtkColor};

use crate::layout::{Layer, PaletteRole};

/// 图标调色板（`DDciIconPalette`，None 对应 Qt 的 Invalid 色 → 该层不着色）。
#[derive(Clone, Debug, Default)]
pub struct DciIconPalette {
    pub foreground: Option<DtkColor>,
    pub background: Option<DtkColor>,
    pub highlight_foreground: Option<DtkColor>,
    pub highlight: Option<DtkColor>,
}

impl DciIconPalette {
    fn color_for(&self, role: PaletteRole) -> Option<DtkColor> {
        match role {
            PaletteRole::Foreground => self.foreground,
            PaletteRole::Background => self.background,
            PaletteRole::HighlightForeground => self.highlight_foreground,
            PaletteRole::Highlight => self.highlight,
            PaletteRole::NoPalette => None,
        }
    }
}

/// 单帧（动图一帧或静态图）。
#[derive(Clone, Debug)]
pub struct Frame {
    pub image: RgbaImage,
    pub delay_ms: u32,
}

#[derive(Debug)]
pub enum RenderError {
    Decode(String),
    Io(String),
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Decode(m) => write!(f, "decode failed: {m}"),
            Self::Io(m) => write!(f, "io failed: {m}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// 转成 gpui `RenderImage` 可用的帧：交换 R/B 通道。
///
/// gpui 的 `RenderImage` 按 **BGRA** 解释字节（gpui-pre `assets.rs`：
/// "A cached and processed image, in BGRA format"），而 image crate 解码与
/// resvg 栅格化都产出 RGBA；直接上传会导致红蓝互换（橙 #F5AB00 显示成
/// 蓝 #00ABF5）。alpha 保持原位。
pub fn to_gpui_frame(mut frame: image::Frame) -> image::Frame {
    for pixel in frame.buffer_mut().chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    frame
}

/// 缩放到目标尺寸：与 Qt `QImage::scaled(..., Qt::SmoothTransformation)` 像素等价
/// （T58 探针实测 Qt 6.8 qimagescale.cpp 的 Imlib2 语义）。
///
/// - **缩小 = 面积平均**（盒式核，含边缘分数覆盖）——不是 Lanczos：T58 对
///   288px DCI 层缩到 32px 的实测 meanΔ（合成后）：面积平均 0.39、Hamming 1.29、
///   Lanczos 3.57、双线性 2.56（Qt 参考帧 = DDciIcon::pixmap）。
/// - **放大 = 双线性**（Qt `qimageCalcApoints` 的分数插值）。
/// - 两遍可分离、在**预乘 alpha** 空间累加（与 Qt AARGBA 路径一致），最后还原直通 alpha。
///
/// 尺寸已一致时克隆返回。
pub fn resize_rgba(img: &image::RgbaImage, w: u32, h: u32) -> image::RgbaImage {
    let (sw, sh) = (img.width(), img.height());
    let (dw, dh) = (w.max(1), h.max(1));
    if sw == dw && sh == dh {
        return img.clone();
    }
    let wx = axis_weights(sw, dw);
    let wy = axis_weights(sh, dh);

    // 预乘 alpha 展开（f64 累加）
    let mut src = vec![[0f64; 4]; (sw as usize) * (sh as usize)];
    for (i, px) in img.pixels().enumerate() {
        let a = f64::from(px[3]) / 255.0;
        src[i] = [
            f64::from(px[0]) * a,
            f64::from(px[1]) * a,
            f64::from(px[2]) * a,
            f64::from(px[3]),
        ];
    }

    // 水平遍
    let mut tmp = vec![[0f64; 4]; (dw as usize) * (sh as usize)];
    for y in 0..sh as usize {
        for x in 0..dw as usize {
            let mut acc = [0f64; 4];
            for &(sx, wt) in &wx[x] {
                let p = src[y * sw as usize + sx];
                for c in 0..4 {
                    acc[c] += p[c] * wt;
                }
            }
            tmp[y * dw as usize + x] = acc;
        }
    }

    // 垂直遍 + 还原直通 alpha
    let mut out = image::RgbaImage::new(dw, dh);
    for y in 0..dh as usize {
        for x in 0..dw as usize {
            let mut acc = [0f64; 4];
            for &(sy, wt) in &wy[y] {
                let p = tmp[sy * dw as usize + x];
                for c in 0..4 {
                    acc[c] += p[c] * wt;
                }
            }
            let a = acc[3].clamp(0.0, 255.0).round();
            let (r, g, b) = if a <= 0.0 {
                (0, 0, 0)
            } else {
                let inv = 255.0 / a;
                (
                    (acc[0] * inv).clamp(0.0, 255.0).round() as u8,
                    (acc[1] * inv).clamp(0.0, 255.0).round() as u8,
                    (acc[2] * inv).clamp(0.0, 255.0).round() as u8,
                )
            };
            out.put_pixel(x as u32, y as u32, image::Rgba([r, g, b, a as u8]));
        }
    }
    out
}

/// 单轴滤波权重（Qt qimagescale：缩小=面积平均，放大=双线性）。
fn axis_weights(src: u32, dst: u32) -> Vec<Vec<(usize, f64)>> {
    let (src, dst) = (src.max(1), dst.max(1));
    if dst == src {
        return (0..dst as usize).map(|i| vec![(i, 1.0)]).collect();
    }
    if dst < src {
        let scale = src as f64 / dst as f64;
        (0..dst as usize)
            .map(|i| {
                let start = i as f64 * scale;
                let end = start + scale;
                let mut ws = Vec::new();
                let first = start.floor() as isize;
                let last = end.ceil() as isize;
                for x in first..last {
                    if x < 0 || x >= src as isize {
                        continue;
                    }
                    let lo = (x as f64).max(start);
                    let hi = ((x + 1) as f64).min(end);
                    if hi > lo {
                        ws.push((x as usize, (hi - lo) / scale));
                    }
                }
                ws
            })
            .collect()
    } else {
        let scale = src as f64 / dst as f64;
        (0..dst as usize)
            .map(|i| {
                let center = (i as f64 + 0.5) * scale - 0.5;
                if center <= 0.0 {
                    return vec![(0usize, 1.0)];
                }
                if center >= (src - 1) as f64 {
                    return vec![((src - 1) as usize, 1.0)];
                }
                let x0 = center.floor() as usize;
                let frac = center - x0 as f64;
                let mut ws = vec![(x0, 1.0 - frac)];
                if frac > 0.0 {
                    ws.push((x0 + 1, frac));
                }
                ws
            })
            .collect()
    }
}

/// 解码图像数据为帧序列（webp，含动图）。
pub fn decode_frames(
    data: &[u8],
    is_alpha8: bool,
    pixmap_scale: f64,
) -> Result<Vec<Frame>, RenderError> {
    // 动图走 into_frames；静态/失败回退普通解码
    let animated: Option<Vec<(RgbaImage, u32)>> = (|| {
        let decoder = WebPDecoder::new(std::io::Cursor::new(data)).ok()?;
        let frames = decoder
            .into_frames()
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        if frames.is_empty() {
            return None;
        }
        Some(
            frames
                .into_iter()
                .map(|f| {
                    let (num, den) = f.delay().numer_denom_ms();
                    let delay_ms = if den == 0 { 0 } else { (num / den) as u32 };
                    (f.into_buffer(), delay_ms)
                })
                .collect(),
        )
    })();

    let frames = match animated {
        Some(fs) => fs,
        None => vec![(
            image::load_from_memory_with_format(data, ImageFormat::WebP)
                .map_err(|e| RenderError::Decode(e.to_string()))?
                .to_rgba8(),
            0,
        )],
    };

    let mut out: Vec<Frame> = frames
        .into_iter()
        .map(|(image, delay_ms)| Frame { image, delay_ms })
        .collect();
    for f in &mut out {
        apply_scale(&mut f.image, is_alpha8, pixmap_scale);
    }
    Ok(out)
}

/// `readImageData` 的缩放语义：scaledSize = round(pixmapScale * max(w,h))，
/// KeepAspectRatio；alpha8 层同样缩放。
fn apply_scale(img: &mut RgbaImage, is_alpha8: bool, pixmap_scale: f64) {
    if (pixmap_scale - 1.0).abs() < f64::EPSILON {
        return;
    }
    let (w, h) = (img.width(), img.height());
    let max_dim = w.max(h) as f64;
    let scaled = (pixmap_scale * max_dim).round();
    if scaled <= 0.0 {
        return;
    }
    let ratio = scaled / max_dim;
    let (nw, nh) = if w >= h {
        (scaled.max(1.0) as u32, ((h as f64) * ratio).round().max(1.0) as u32)
    } else {
        (((w as f64) * ratio).round().max(1.0) as u32, scaled.max(1.0) as u32)
    };
    let _ = is_alpha8;
    *img = image::imageops::resize(img, nw, nh, image::imageops::FilterType::Lanczos3);
}

/// `DDciIconPrivate::paint` 的图层等价物：解码 + 角色着色。
pub fn paint_layer(
    layer: &Layer,
    palette: Option<&DciIconPalette>,
    pixmap_scale: f64,
) -> Result<Vec<Frame>, RenderError> {
    let mut frames = decode_frames(&layer.data, layer.is_alpha8, pixmap_scale)?;

    let fill = palette
        .and_then(|p| p.color_for(layer.role))
        .map(|base| {
            adjust_color(
                base,
                layer.hue,
                layer.saturation,
                layer.lightness,
                layer.red,
                layer.green,
                layer.blue,
                layer.alpha,
            )
        });

    for frame in &mut frames {
        for px in frame.image.pixels_mut() {
            // alpha8：alpha 通道即蒙版
            if layer.is_alpha8 {
                let a = px.0[3];
                px.0 = [255, 255, 255, a];
            }
            if let Some(c) = fill {
                let mask_a = px.0[3] as f64 / 255.0;
                let out_a = mask_a * c.a;
                px.0 = [
                    (c.r * 255.0).round() as u8,
                    (c.g * 255.0).round() as u8,
                    (c.b * 255.0).round() as u8,
                    (out_a * 255.0).round() as u8,
                ];
            }
        }
    }
    Ok(frames)
}

/// XDG SVG 栅格化（usvg + resvg，与 gpui-pre 同版本 0.46）。
///
/// 复刻 `xdgiconproxyengine.cpp` 的 ColorScheme 处理（**替换**而不是追加样式表）：
/// 仅当 SVG 含 `<style id="current-color-scheme">` 时，把该元素内容整段替换为
/// DTK 的 STYLE（`.ColorScheme-Text, .ColorScheme-NeutralText{color:#RRGGBBAA;}` +
/// `.ColorScheme-Highlight{color:#RRGGBBAA;}`，alpha 按 QColor::alpha 十六进制）。
/// 没有该 style 元素的 SVG 原样渲染（C++ invalidBuffers 分支）。
///
/// **本机真值**：T58 探针实测 DTK 6.7.47 的 XdgIconLoader::followColorScheme=false，
/// 因此 Qt 对 XDG SVG 走 `renderSvgWithLibrsvg` 原样渲染（search.svg 亮/暗都是内嵌
/// #536076）；本函数默认 `scheme=None` 保持原色，只有显式换色时才传入 scheme。
pub fn rasterize_svg(
    bytes: &[u8],
    scheme: Option<(&DtkColor, &DtkColor)>,
    target_px: u32,
) -> Option<image::Frame> {
    let patched: Vec<u8> = match scheme {
        Some((text, highlight)) => {
            apply_color_scheme(bytes, text, highlight).unwrap_or_else(|| bytes.to_vec())
        }
        None => bytes.to_vec(),
    };
    let tree = usvg::Tree::from_data(&patched, &usvg::Options::default()).ok()?;
    let size = tree.size();
    let max_dim = size.width().max(size.height()).max(1.0);
    let s = target_px as f32 / max_dim;
    let (w, h) = ((size.width() * s).round().max(1.0) as u32, (size.height() * s).round().max(1.0) as u32);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(s, s),
        &mut pixmap.as_mut(),
    );
    // tiny-skia：premultiplied RGBA → straight RGBA
    let mut img = image::RgbaImage::new(w, h);
    for (dst, src) in img.pixels_mut().zip(pixmap.data().chunks_exact(4)) {
        let a = src[3] as u32;
        let un = |v: u8| -> u8 {
            if a == 0 {
                0
            } else {
                (((v as u32) * 255 + a / 2) / a).min(255) as u8
            }
        };
        *dst = image::Rgba([un(src[0]), un(src[1]), un(src[2]), src[3]]);
    }
    Some(image::Frame::new(img))
}

/// 换色总入口：优先替换 DTK ColorScheme style；否则替换 `currentColor`
/// （线性 stroke 图标的着色约定）。两者都没有时返回 `None`（保持原文件）。
fn apply_color_scheme(bytes: &[u8], text: &DtkColor, highlight: &DtkColor) -> Option<Vec<u8>> {
    if let Some(patched) = replace_color_scheme(bytes, text, highlight) {
        return Some(patched);
    }
    let s = std::str::from_utf8(bytes).ok()?;
    s.contains("currentColor")
        .then(|| s.replace("currentColor", &hex_css_rgb(text)).into_bytes())
}

/// 把 `<style id="current-color-scheme">` 的内容替换为 DTK STYLE。
/// SVG 不含该元素时返回 `None`（保持原文件）。
fn replace_color_scheme(bytes: &[u8], text: &DtkColor, highlight: &DtkColor) -> Option<Vec<u8>> {
    let s = std::str::from_utf8(bytes).ok()?;
    let id_pos = s
        .find("id=\"current-color-scheme\"")
        .or_else(|| s.find("id='current-color-scheme'"))?;
    let style_start = s[..id_pos].rfind("<style")?;
    let open_end = style_start + s[style_start..].find('>')? + 1;
    let close = open_end + s[open_end..].find("</style>")?;
    let style = format!(
        ".ColorScheme-Text, .ColorScheme-NeutralText{{color:{}}}\n.ColorScheme-Highlight{{color:{}}}",
        hex_css_rgba(text),
        hex_css_rgba(highlight),
    );
    let mut out = Vec::with_capacity(s.len() + style.len());
    out.extend_from_slice(&bytes[..open_end]);
    out.extend_from_slice(style.as_bytes());
    out.extend_from_slice(&bytes[close..]);
    Some(out)
}

/// QColor::name(HexRgb)：`#rrggbb`（用于 stroke/fill 的 currentColor 替换）。
fn hex_css_rgb(c: &DtkColor) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

/// QColor::name(HexRgb) + 2 位十六进制 alpha（C++ `rgba()` 的等价物）。
fn hex_css_rgba(c: &DtkColor) -> String {
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dci::DciFile;
    use crate::layout::IconSet;

    #[test]
    fn resize_downscale_is_area_average() {
        // 2×2 → 1×1 面积平均（Qt QImage::scaled SmoothTransformation 语义）。
        let mut img = image::RgbaImage::new(2, 2);
        img.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
        img.put_pixel(1, 0, image::Rgba([0, 255, 0, 255]));
        img.put_pixel(0, 1, image::Rgba([0, 0, 255, 255]));
        img.put_pixel(1, 1, image::Rgba([255, 255, 255, 255]));
        let one = resize_rgba(&img, 1, 1);
        let p = one.get_pixel(0, 0).0;
        // 四色均值 ≈ (128,128,128)，alpha 255
        assert_eq!(p[3], 255);
        for c in &p[..3] {
            assert!((127..=128).contains(c), "均值应≈128，实际 {p:?}");
        }
    }

    #[test]
    fn resize_downscale_is_alpha_aware() {
        // 预乘空间滤波：不透明红 + 全透明绿 → 结果红不褪色，alpha 减半。
        let mut img = image::RgbaImage::new(2, 1);
        img.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
        img.put_pixel(1, 0, image::Rgba([0, 255, 0, 0]));
        let one = resize_rgba(&img, 1, 1);
        let p = one.get_pixel(0, 0).0;
        assert_eq!(p[3], 128, "alpha 应为 127.5 取整");
        assert!(p[0] >= 253, "红通道应保持 ≈255（alpha 感知），实际 {p:?}");
        assert!(p[1] <= 2, "透明绿不应渗入颜色，实际 {p:?}");
    }

    #[test]
    fn resize_upscale_is_bilinear() {
        // 1×2 → 1×4：中间行应为双线性过渡（Qt 放大路径）。
        let mut img = image::RgbaImage::new(1, 2);
        img.put_pixel(0, 0, image::Rgba([0, 0, 0, 255]));
        img.put_pixel(0, 1, image::Rgba([255, 255, 255, 255]));
        let up = resize_rgba(&img, 1, 4);
        let ys: Vec<u8> = (0..4).map(|y| up.get_pixel(0, y).0[0]).collect();
        assert_eq!(ys[0], 0);
        assert_eq!(ys[3], 255);
        assert!(ys[1] > 0 && ys[1] < 150, "应出现 1/4 处灰度，实际 {ys:?}");
        assert!(ys[2] > 100 && ys[2] < 255, "应出现 3/4 处灰度，实际 {ys:?}");
    }

    #[test]
    fn color_scheme_style_is_replaced() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16">
<style id="current-color-scheme" type="text/css">.ColorScheme-Text { color:#123456; }</style>
<path style="fill:currentColor" class="ColorScheme-Text" d="M0,0h16v16H0z"/></svg>"#;
        let text = DtkColor::from_rgba8(0, 0, 0, 179);
        let highlight = DtkColor::from_rgba8(31, 110, 231, 255);
        // 原色：#123456
        let raw = rasterize_svg(svg, None, 16).unwrap();
        let p = raw.buffer().get_pixel(8, 8).0;
        assert_eq!((p[0], p[1], p[2]), (0x12, 0x34, 0x56));
        // 换色：#000000b3 + highlight
        let tinted = rasterize_svg(svg, Some((&text, &highlight)), 16).unwrap();
        let p = tinted.buffer().get_pixel(8, 8).0;
        assert_eq!((p[0], p[1], p[2]), (0, 0, 0));
        assert!((177..=180).contains(&p[3]), "alpha 应≈179，实际 {}", p[3]);
        // 无 style 元素的 SVG 不替换（C++ invalidBuffers 分支）
        let plain = br##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><path fill="#00ff00" d="M0,0h4v4H0z"/></svg>"##;
        assert!(replace_color_scheme(plain, &text, &highlight).is_none());
    }

    #[test]
    fn current_color_is_replaced_for_stroke_svg() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" fill="none" stroke="currentColor"><path d="M0 0h16v16H0z"/></svg>"#;
        let text = DtkColor::from_rgba8(0xff, 0xff, 0xff, 255);
        let highlight = DtkColor::from_rgba8(31, 110, 231, 255);
        let out = apply_color_scheme(svg, &text, &highlight).expect("currentColor 应被替换");
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("#ffffff"), "{s}");
        assert!(!s.contains("currentColor"), "{s}");
        // 纯 fill 原色 SVG（无 currentColor / ColorScheme）保持原样。
        let plain = br##"<svg xmlns="http://www.w3.org/2000/svg"><path fill="#00ff00" d="M0,0h4v4H0z"/></svg>"##;
        assert!(apply_color_scheme(plain, &text, &highlight).is_none());
    }

    #[test]
    fn palette_maps_all_four_roles() {
        let p = DciIconPalette {
            foreground: Some(DtkColor::from_rgba8(1, 2, 3, 255)),
            background: Some(DtkColor::from_rgba8(4, 5, 6, 255)),
            highlight_foreground: Some(DtkColor::from_rgba8(7, 8, 9, 255)),
            highlight: Some(DtkColor::from_rgba8(10, 11, 12, 255)),
        };
        let c = |r| p.color_for(r).map(|c| (c.r * 255.0).round() as u8);
        assert_eq!(c(PaletteRole::Foreground), Some(1));
        assert_eq!(c(PaletteRole::Background), Some(4));
        assert_eq!(c(PaletteRole::HighlightForeground), Some(7));
        assert_eq!(c(PaletteRole::Highlight), Some(10));
        assert_eq!(c(PaletteRole::NoPalette), None);
    }

    #[test]
    fn gpui_frame_swaps_red_and_blue() {
        // gpui RenderImage 按 BGRA 解释字节；上传前须把 RGBA 的 R/B 互换。
        let rgba = image::RgbaImage::from_raw(1, 1, vec![245, 171, 0, 255]).unwrap();
        let frame = to_gpui_frame(image::Frame::new(rgba));
        assert_eq!(frame.buffer().as_raw(), &[0, 171, 245, 255]);
    }


    /// 无 bloom 的机器（CI ubuntu/macos/windows、非 deepin 环境）跳过真实系统
    /// 图标测试：跨平台一致性由内嵌包测试（bundled_manifest 等）覆盖，
    /// deepin 开发机不受影响仍全量跑。返回 true = 应跳过。
    fn skip_without_system_bloom() -> bool {
        fn has_dci(p: &std::path::Path) -> bool {
            // 目录存在且含 .dci（空目录/半安装状态同样按未安装处理）
            std::fs::read_dir(p)
                .map(|mut rd| rd.any(|e| e.ok().is_some_and(|e| e.path().extension().map(|x| x == "dci").unwrap_or(false))))
                .unwrap_or(false)
        }
        let ok = has_dci(std::path::Path::new("/usr/share/dsg/icons/bloom"))
            || std::fs::read_dir("/usr/share/icons/bloom")
                .map(|rd| rd.count() > 0)
                .unwrap_or(false);
        if !ok {
            eprintln!("skip: 系统未安装 bloom（真实图标链测试跳过）");
        }
        !ok
    }

    fn first_system_dci() -> Option<DciFile> {
        let mut v: Vec<_> = std::fs::read_dir("/usr/share/dsg/icons/bloom")
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().map(|x| x == "dci").unwrap_or(false))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        v.sort();
        v.first()
            .map(|p| DciFile::from_file(p).expect("系统 .dci 必须可解析"))
    }

    #[test]
    fn paint_real_webp_layer() {
        if skip_without_system_bloom() {
            return;
        }
        let Some(dci) = first_system_dci() else {
            return;
        };
        let set = IconSet::from_dci(&dci);
        let node = &set.nodes[0];
        let entry = node
            .entries
            .iter()
            .find(|e| e.mode == crate::layout::Mode::Normal)
            .unwrap();
        let scale = &entry.scalable_layers[0];
        let layer = scale.layers.values().next().unwrap();
        assert_eq!(layer.format.to_lowercase(), "webp", "bloom 图层应为 webp");

        let frames = paint_layer(layer, None, 1.0).expect("webp 解码");
        assert!(!frames.is_empty());
        let img = &frames[0].image;
        assert!(img.width() > 0 && img.height() > 0);
        // 存在非透明像素（图标本体）
        assert!(
            img.pixels().any(|p| p.0[3] > 0),
            "图层应有可见像素"
        );
    }

    #[test]
    fn role_fill_colors_mask() {
        if skip_without_system_bloom() {
            return;
        }
        let Some(dci) = first_system_dci() else {
            return;
        };
        let set = IconSet::from_dci(&dci);
        let node = &set.nodes[0];
        let entry = node
            .entries
            .iter()
            .find(|e| e.mode == crate::layout::Mode::Normal)
            .unwrap();
        let layer = entry.scalable_layers[0].layers.values().next().unwrap();

        let red = DtkColor::rgb(1.0, 0.0, 0.0);
        let palette = DciIconPalette {
            foreground: Some(red),
            ..Default::default()
        };
        let mut l = layer.clone();
        l.role = PaletteRole::Foreground;
        // 层微调清零，确保填充色 = 角色色原值
        l.hue = 0;
        l.saturation = 0;
        l.lightness = 0;
        l.red = 0;
        l.green = 0;
        l.blue = 0;
        l.alpha = 0;

        let frames = paint_layer(&l, Some(&palette), 1.0).unwrap();
        let img = &frames[0].image;
        // 所有非透明像素应为红色
        let colored = img
            .pixels()
            .filter(|p| p.0[3] > 0)
            .map(|p| (p.0[0], p.0[1], p.0[2], p.0[3]))
            .collect::<Vec<_>>();
        assert!(!colored.is_empty());
        for (r, g, b, _) in &colored {
            assert_eq!(*r, 255);
            assert_eq!(*g, 0);
            assert_eq!(*b, 0);
        }
    }

    #[test]
    fn rasterize_real_xdg_svg() {
        if !std::path::Path::new("/usr/share/icons/bloom/actions/16/search.svg").is_file() {
            // is_file 判定对真实缺失/半安装都成立，保持不变
            eprintln!("skip: 系统未安装 bloom（真实图标链测试跳过）");
            return;
        }
        let bytes = std::fs::read("/usr/share/icons/bloom/actions/16/search.svg")
            .expect("bloom XDG search.svg 应存在");
        let black = DtkColor::rgb(0.0, 0.0, 0.0);
        let blue = DtkColor::rgb(0.0, 0.51, 1.0);
        match rasterize_svg(&bytes, Some((&black, &blue)), 32) {
            Some(frame) => {
                let (w, h) = frame.buffer().dimensions();
                assert!(w > 0 && h > 0);
                let visible = frame.buffer().pixels().filter(|p| p.0[3] > 0).count();
                assert!(visible > 50, "search 放大镜应有大量可见像素，实际 {visible}");
                println!("rasterized {w}x{h}, visible={visible}");
            }
            None => panic!("rasterize_svg 失败（usvg 解析错误？）"),
        }
    }

    #[test]
    fn layer_tweaks_apply_to_fill() {
        // 层微调：lightness -100 → 黑色填充
        if skip_without_system_bloom() {
            return;
        }
        let Some(dci) = first_system_dci() else {
            return;
        };
        let set = IconSet::from_dci(&dci);
        let entry = set.nodes[0]
            .entries
            .iter()
            .find(|e| e.mode == crate::layout::Mode::Normal)
            .unwrap();
        let layer = entry.scalable_layers[0].layers.values().next().unwrap();

        let mut l = layer.clone();
        l.role = PaletteRole::Highlight;
        l.lightness = -100;
        let palette = DciIconPalette {
            highlight: Some(DtkColor::rgb(0.0, 0.51, 1.0)),
            ..Default::default()
        };
        let frames = paint_layer(&l, Some(&palette), 1.0).unwrap();
        let img = &frames[0].image;
        let black = img
            .pixels()
            .filter(|p| p.0[3] > 0)
            .all(|p| p.0[0] == 0 && p.0[1] == 0 && p.0[2] == 0);
        assert!(black, "L-100 微调后填充应为黑色");
    }
}
