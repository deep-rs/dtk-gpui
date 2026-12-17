//! lcdnumber 页（控件陈列）。

use crate::prelude::*;
use crate::lcd_raster;
use crate::assets::{ui_scale, load_scaled_picture};

/// DLCDNumber 示例图片（1136×888 @2x，显示 568×444；`setScaledContents` →
/// `ObjectFit::Fill`）。本仓自绘的 Aurora「时间和日期」设置页插画。
fn dlcdnumber_picture() -> Arc<gpui_kit::RenderImage> {
    use std::sync::OnceLock;
    static IMAGE: OnceLock<Arc<gpui_kit::RenderImage>> = OnceLock::new();
    IMAGE
        .get_or_init(|| {
            // 568×444 显示（T33），1136×888 @2x 源图预缩放（T35，精确 2:1）
            load_scaled_picture(
                include_bytes!("../../assets/dlcdnumber.png"),
                568.0,
                444.0,
                "collections DLCDNumber 图片",
            )
        })
        .clone()
}

/// QLCDNumber 的绘制几何（`QLCDNumberPrivate::drawString`，整数除法照抄 Qt；
/// 82×64 / 2 位 → segLen 26、段厚 5、步进 31、偏移 (12,6)）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LcdMetrics {
    /// 单段跨度（段表里 `LINETO(segLen - 1, …)` 的基准）。
    seg_len: i32,
    /// 段厚 = segLen/5。
    width: i32,
    /// 数字步进 = segLen*(5+digitSpace)/5。
    advance: i32,
    x_offset: i32,
    y_offset: i32,
}

fn lcd_metrics(w: i32, h: i32, ndigits: usize, small_point: bool) -> LcdMetrics {
    let digit_space = if small_point { 2 } else { 1 };
    let nd = ndigits as i32;
    let x_seg_len = w * 5 / (nd * (5 + digit_space) + digit_space);
    let y_seg_len = h * 5 / 12;
    let seg_len = x_seg_len.min(y_seg_len);
    let advance = seg_len * (5 + digit_space) / 5;
    LcdMetrics {
        seg_len,
        width: seg_len / 5,
        advance,
        x_offset: (w - nd * advance + seg_len / 5) / 2,
        y_offset: (h - seg_len * 2) / 2,
    }
}

/// `getSegments`（qlcdnumber.cpp）：段 0=上横、1=左上竖、2=右上竖、3=中横、
/// 4=左下竖、5=右下竖、6=下横。未列出的字符（含空格）没有段。
fn lcd_segments(ch: char) -> [bool; 7] {
    let segs: &[usize] = match ch {
        '0' | 'O' => &[0, 1, 2, 4, 5, 6],
        '1' => &[2, 5],
        '2' => &[0, 2, 3, 4, 6],
        '3' => &[0, 2, 3, 5, 6],
        '4' => &[1, 2, 3, 5],
        '5' | 'S' | 's' => &[0, 1, 3, 5, 6],
        '6' => &[0, 1, 3, 4, 5, 6],
        '7' => &[0, 2, 5],
        '8' => &[0, 1, 2, 3, 4, 5, 6],
        '9' | 'g' => &[0, 1, 2, 3, 5, 6],
        '-' => &[3],
        'A' | 'a' => &[0, 1, 2, 3, 4, 5],
        'B' | 'b' => &[1, 3, 4, 5, 6],
        'C' | 'c' => &[0, 1, 4, 6],
        'D' | 'd' => &[2, 3, 4, 5, 6],
        'E' | 'e' => &[0, 1, 3, 4, 6],
        'F' | 'f' => &[0, 1, 3, 4],
        'H' => &[1, 2, 3, 4, 5],
        'h' => &[1, 3, 4, 5],
        'L' | 'l' => &[1, 4, 6],
        'o' => &[3, 4, 5, 6],
        'P' | 'p' => &[0, 1, 2, 3, 4],
        'r' | 'R' => &[3, 4],
        'u' => &[4, 5, 6],
        'U' => &[1, 2, 4, 5, 6],
        'Y' => &[1, 2, 3, 5, 6],
        _ => &[],
    };
    let mut on = [false; 7];
    for &s in segs {
        on[s] = true;
    }
    on
}

/// 段填充多边形（`drawSegment` 的 fill 分支；坐标相对数字原点，整数运算照抄）。
/// 段 3（中横）在段厚为奇数时 Qt 有专门的 `width & 1` 修正。
fn lcd_segment_polygon(seg: usize, seg_len: i32, width: i32) -> Vec<(f64, f64)> {
    let l = seg_len;
    let w = width;
    let p = |x: i32, y: i32| (x as f64, y as f64);
    match seg {
        0 => vec![p(0, 0), p(l - 1, 0), p(l - w - 1, w), p(w, w)],
        1 => vec![
            p(0, 1),
            p(w, 1 + w),
            p(w, 1 + l - w / 2 - 2),
            p(0, 1 + l - 2),
        ],
        2 => vec![
            p(l - 1, 1),
            p(l - 1, 1 + l - 2),
            p(l - 1 - w, 1 + l - w / 2 - 2),
            p(l - 1 - w, 1 + w),
        ],
        3 => {
            let mut v = vec![p(0, l), p(w, l - w / 2), p(l - w - 1, l - w / 2), p(l - 1, l)];
            if w & 1 == 1 {
                v.push(p(l - w - 3, l + w / 2 + 1));
                v.push(p(w + 2, l + w / 2 + 1));
            } else {
                v.push(p(l - w - 1, l + w / 2));
                v.push(p(w, l + w / 2));
            }
            v
        }
        4 => vec![
            p(0, l + 1),
            p(w, l + 1 + w / 2),
            p(w, l + 1 + l - w - 2),
            p(0, l + 1 + l - 2),
        ],
        5 => vec![
            p(l - 1, l + 1),
            p(l - 1, l + 1 + l - 2),
            p(l - 1 - w, l + 1 + l - w - 2),
            p(l - 1 - w, l + 1 + w / 2),
        ],
        6 => vec![
            p(0, l * 2),
            p(w, l * 2 - w),
            p(l - w - 1, l * 2 - w),
            p(l - 1, l * 2),
        ],
        _ => Vec::new(),
    }
}

/// 段的 1px 浮雕描边（`drawSegment` 的 shadow 分支）：`(是否浅色, 折线)`。
/// 浅色 = QPalette::Light（light 表 `#E6E6E6`）、深色 = QPalette::Dark
/// （`#E3E3E3`）；Filled 样式（默认）两者都画，golden 实测字内是
/// 前景填充 + 这两条近白色描边，而不是「空心段」。
fn lcd_segment_bevel(seg: usize, seg_len: i32, width: i32) -> Vec<(bool, Vec<(f64, f64)>)> {
    let l = seg_len;
    let w = width;
    let p = |x: i32, y: i32| (x as f64, y as f64);
    match seg {
        0 => vec![
            (true, vec![p(0, 0), p(l - 1, 0)]),
            (
                false,
                vec![p(l - 1, 0), p(l - w - 1, w), p(w, w), p(0, 0)],
            ),
        ],
        1 => vec![
            (true, vec![p(0, 1), p(w, 1 + w)]),
            (
                false,
                vec![p(w, 1 + w), p(w, 1 + l - w / 2 - 2), p(0, 1 + l - 2)],
            ),
            (true, vec![p(0, 1 + l - 2), p(0, 1)]),
        ],
        2 => vec![
            (
                false,
                vec![p(l - 1, 1), p(l - 1, 1 + l - 2), p(l - 1 - w, 1 + l - w / 2 - 2)],
            ),
            (
                true,
                vec![p(l - 1 - w, 1 + l - w / 2 - 2), p(l - 1 - w, 1 + w), p(l - 1, 1)],
            ),
        ],
        3 => {
            let mut v = vec![
                (
                    true,
                    vec![p(0, l), p(w, l - w / 2), p(l - w - 1, l - w / 2), p(l - 1, l)],
                ),
            ];
            if w & 1 == 1 {
                v.push((
                    false,
                    vec![p(l - 1, l), p(l - w - 3, l + w / 2 + 1), p(w + 2, l + w / 2 + 1), p(0, l)],
                ));
            } else {
                v.push((
                    false,
                    vec![p(l - 1, l), p(l - w - 1, l + w / 2), p(w, l + w / 2), p(0, l)],
                ));
            }
            v
        }
        4 => vec![
            (true, vec![p(0, l + 1), p(w, l + 1 + w / 2)]),
            (
                false,
                vec![p(w, l + 1 + w / 2), p(w, l + 1 + l - w - 2), p(0, l + 1 + l - 2)],
            ),
            (true, vec![p(0, l + 1 + l - 2), p(0, l + 1)]),
        ],
        5 => vec![
            (
                false,
                vec![p(l - 1, l + 1), p(l - 1, l + 1 + l - 2), p(l - 1 - w, l + 1 + l - w - 2)],
            ),
            (
                true,
                vec![p(l - 1 - w, l + 1 + l - w - 2), p(l - 1 - w, l + 1 + w / 2), p(l - 1, l + 1)],
            ),
        ],
        6 => vec![
            (
                true,
                vec![p(0, l * 2), p(w, l * 2 - w), p(l - w - 1, l * 2 - w), p(l - 1, l * 2)],
            ),
            (false, vec![p(l - 1, l * 2), p(0, l * 2)]),
        ],
        _ => Vec::new(),
    }
}

/// QLCDNumber 等价控件（Filled 段样式，无边框）。
///
/// T60：改为 **CPU 光栅 + 位图**——QPainter 的 cosmetic 1px 笔在 45° 斜边上按
/// `QCosmeticStroker::drawLineAA` 分摊 0.5/0.5 覆盖率，gpui 的 Slug 路径按几何
/// 面积会给出 0.35/0.7/0.35 的三像素带（33 个 >40 差值）。位图路径见
/// [`lcd_raster`]：填充 = 每像素多边形裁剪面积，浮雕 = 逐边 DDA 移植。
fn lcd_number(
    display: &str,
    width: f64,
    height: f64,
    p: &theme::Palette,
) -> gpui_kit::AnyElement {
    let ndigits = display.chars().count();
    let m = lcd_metrics(width as i32, height as i32, ndigits, false);
    // 「填充多边形 + 浮雕折线」（数字局部坐标，未加 +0.5；光栅器负责半像素）。
    let mut shapes: Vec<lcd_raster::Shape> = Vec::new();
    for (i, ch) in display.chars().enumerate() {
        let dx = (m.x_offset + m.advance * i as i32) as f64;
        let dy = m.y_offset as f64;
        let shift = |pts: &[(f64, f64)]| -> Vec<(f64, f64)> {
            pts.iter().map(|&(x, y)| (x + dx, y + dy)).collect()
        };
        for (seg, on) in lcd_segments(ch).iter().enumerate() {
            if !on {
                continue;
            }
            let poly = shift(&lcd_segment_polygon(seg, m.seg_len, m.width));
            let bevels = lcd_segment_bevel(seg, m.seg_len, m.width)
                .into_iter()
                .map(|(light, pts)| (light, shift(&pts)))
                .collect();
            shapes.push((poly, bevels));
        }
    }
    lcd_raster_element(&shapes, display, width as i32, height as i32, p)
}

/// 位图渲染 + 缓存。`Gallery::render` 每帧重建页面，`img()` 的贴图若每帧新
/// `Arc` 会反复上传/驻留；按（文案、尺寸、缩放、四种颜色）哈希缓存同一张图。
fn lcd_raster_element(
    shapes: &[lcd_raster::Shape],
    display: &str,
    width: i32,
    height: i32,
    p: &theme::Palette,
) -> gpui_kit::AnyElement {
    use gpui_kit::{img, px, IntoElement, ObjectFit, Styled};
    use std::collections::HashMap;
    use std::hash::{Hash, Hasher};
    use std::sync::{Mutex, OnceLock};

    static CACHE: OnceLock<Mutex<HashMap<u64, Arc<gpui_kit::RenderImage>>>> = OnceLock::new();

    let scale = ui_scale();
    let bg = p.base();
    let fg = p.window_text();
    let light = p.q(theme::ColorGroup::Normal, theme::Role::Light);
    let dark = p.q(theme::ColorGroup::Normal, theme::Role::Dark);
    let style = lcd_raster::LcdStyle {
        bg: [bg.r * 255.0, bg.g * 255.0, bg.b * 255.0],
        fg: [fg.r * 255.0, fg.g * 255.0, fg.b * 255.0],
        fg_alpha: fg.a,
        light: [light.r * 255.0, light.g * 255.0, light.b * 255.0],
        dark: [dark.r * 255.0, dark.g * 255.0, dark.b * 255.0],
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    display.hash(&mut hasher);
    width.hash(&mut hasher);
    height.hash(&mut hasher);
    scale.to_bits().hash(&mut hasher);
    for c in [bg, fg, light, dark] {
        for v in [c.r, c.g, c.b, c.a] {
            v.to_bits().hash(&mut hasher);
        }
    }
    let key = hasher.finish();

    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let picture = {
        let mut map = cache.lock().unwrap();
        map.entry(key)
            .or_insert_with(|| {
                let raster = lcd_raster::render(shapes, width, height, scale, &style);
                let rgba = image::RgbaImage::from_raw(raster.width, raster.height, raster.rgba)
                    .expect("LCD 位图尺寸一致");
                Arc::new(gpui_kit::RenderImage::new(vec![
                    icons::render::to_gpui_frame(image::Frame::new(rgba)),
                ]))
            })
            .clone()
    };

    img(picture)
        .w(px(width as f32))
        .h(px(height as f32))
        .object_fit(ObjectFit::Fill)
        .into_any_element()
}

/// LCDNumber 页：QLCDNumber（82×64、Dec、2 位、显示「08」、NoFrame）+
/// `DLCDNumber.png` 568×444（T33）。
///
/// 对照 Qt collections 的 LCDNumber 页（golden/14-LCDNumber.png）：
/// - `lcdnumberexample.cpp`：VBox = LCDNumber + spacing 30 + 568×444 图 +
///   底部 20；两项都水平居中（golden 实测 LCD 中心 1284、图中心 1284）。
/// - Qt 的 DFrame 固定高 630，QVBoxLayout 把多出的 72px 分给两个单元格，
///   golden 里 LCD→图间距实测 53（不是 30）；gallery 按示例代码的 spacing
///   30 排布，页面级垂直偏移与 Qt 的 frame 余量不同（已记 known-issues）。
/// - 82×64 / 2 位的整数几何：segLen 26、段厚 5、步进 31、偏移 (12,6)，
///   与 golden 的八字段位置逐像素对齐（1255/1287 起，宽 26，高 53）。
pub(crate) fn build_lcdnumber_page(p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, img, px, IntoElement, ObjectFit, Styled};

    const LCD_W: f64 = 82.0;
    const LCD_H: f64 = 64.0;
    const IMG_W: f64 = 568.0;
    const IMG_H: f64 = 444.0;

    let panel = div()
        .flex()
        .flex_col()
        .items_center()
        .flex_shrink_0()
        .rounded(px(8.))
        .border_1()
        .border_color(p.frame_border().to_hsla())
        .bg(p.base().to_hsla())
        .p(px(10.))
        .child(lcd_number("08", LCD_W, LCD_H, p))
        .child(div().h(px(30.)).flex_shrink_0())
        .child(
            img(dlcdnumber_picture())
                .flex_shrink_0()
                .w(px(IMG_W as f32))
                .h(px(IMG_H as f32))
                .object_fit(ObjectFit::Fill),
        );

    div()
        .id("lcdnumber-page")
        .h_full()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_col()
        .p(px(16.))
        .overflow_y_scroll()
        .child(
            div()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("DLCDNumber"),
        )
        .child(
            div()
                .mt(px(4.))
                .max_w(px(760.))
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(p.text_tips().to_hsla())
                .child("需要用到电子数字的地方。"),
        )
        .child(
            div()
                .mt(px(2.))
                .max_w(px(760.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "QLCDNumber（Dec 模式、2 位、显示 08、无边框）：Filled 段样式 = \
                     前景填充 + QPalette Light/Dark 1px 浮雕；本示例不接收输入。",
                ),
        )
        .child(
            div()
                .mt(px(10.))
                .w_full()
                .flex()
                .justify_center()
                .child(panel),
        )
        .into_any_element()
}

#[cfg(test)]
mod lcd_page_tests {
    use super::{lcd_metrics, lcd_segment_bevel, lcd_segment_polygon, lcd_segments};

    #[test]
    fn metrics_match_qt_integer_math() {
        // 82×64 / 2 位（smallPoint=false）：与 golden 实测逐像素对齐。
        // xSeg=82*5/13=31，ySeg=64*5/12=26 → segLen=26；段厚 5、步进 31、
        // xOffset=(82-62+5)/2=12、yOffset=(64-52)/2=6。
        let m = lcd_metrics(82, 64, 2, false);
        assert_eq!(
            (m.seg_len, m.width, m.advance, m.x_offset, m.y_offset),
            (26, 5, 31, 12, 6)
        );
        // 3 位：xSeg=82*5/19=21 → segLen=21、段厚 4、步进 25、偏移 (5,11)。
        let m3 = lcd_metrics(82, 64, 3, false);
        assert_eq!(
            (m3.seg_len, m3.width, m3.advance, m3.x_offset, m3.y_offset),
            (21, 4, 25, 5, 11)
        );
        // smallPoint 的 digitSpace=2（Qt drawString 的分支）：
        // xSeg=82*5/16=25 → segLen 25、步进 25*7/5=35、xOffset=(82-70+5)/2=8。
        let ms = lcd_metrics(82, 64, 2, true);
        assert_eq!((ms.seg_len, ms.advance, ms.x_offset), (25, 35, 8));
    }

    #[test]
    fn segment_table_matches_get_segments() {
        let on = |segs: &[usize]| {
            let mut v = [false; 7];
            for &s in segs {
                v[s] = true;
            }
            v
        };
        assert_eq!(lcd_segments('0'), on(&[0, 1, 2, 4, 5, 6]));
        assert_eq!(lcd_segments('1'), on(&[2, 5]));
        assert_eq!(lcd_segments('2'), on(&[0, 2, 3, 4, 6]));
        assert_eq!(lcd_segments('3'), on(&[0, 2, 3, 5, 6]));
        assert_eq!(lcd_segments('4'), on(&[1, 2, 3, 5]));
        assert_eq!(lcd_segments('5'), on(&[0, 1, 3, 5, 6]));
        assert_eq!(lcd_segments('6'), on(&[0, 1, 3, 4, 5, 6]));
        assert_eq!(lcd_segments('7'), on(&[0, 2, 5]));
        assert_eq!(lcd_segments('8'), on(&[0, 1, 2, 3, 4, 5, 6]));
        assert_eq!(lcd_segments('9'), on(&[0, 1, 2, 3, 5, 6]));
        // 示例用的两位：中间段在 0 上熄灭、在 8 上点亮。
        assert!(!lcd_segments('0')[3]);
        assert!(lcd_segments('8')[3]);
        assert_eq!(lcd_segments(' '), [false; 7]);
        assert_eq!(lcd_segments('?'), [false; 7]);
    }

    #[test]
    fn segment_polygons_match_qt_geometry() {
        // 26/5：上横段 (0,0)→(25,0)→(20,5)→(5,5)。
        assert_eq!(
            lcd_segment_polygon(0, 26, 5),
            vec![(0., 0.), (25., 0.), (20., 5.), (5., 5.)]
        );
        // 左上竖：起点 (0,1)，内缘 x=5、止于 1+l-w/2-2 = 23，外缘止于 25。
        assert_eq!(
            lcd_segment_polygon(1, 26, 5),
            vec![(0., 1.), (5., 6.), (5., 23.), (0., 25.)]
        );
        // 中横（段厚奇数）：Qt 的 width&1 修正把内缘放宽到 7..18、y=29。
        assert_eq!(
            lcd_segment_polygon(3, 26, 5),
            vec![
                (0., 26.),
                (5., 24.),
                (20., 24.),
                (25., 26.),
                (18., 29.),
                (7., 29.)
            ]
        );
        // 下横：从 (0,52) 起，内缘 y=47。
        assert_eq!(
            lcd_segment_polygon(6, 26, 5),
            vec![(0., 52.), (5., 47.), (20., 47.), (25., 52.)]
        );
        // 偶数段厚走另一分支：中横内缘 = l±w/2。
        assert_eq!(
            lcd_segment_polygon(3, 21, 4),
            vec![
                (0., 21.),
                (4., 19.),
                (16., 19.),
                (20., 21.),
                (16., 23.),
                (4., 23.)
            ]
        );
    }

    #[test]
    fn bevel_runs_switch_light_and_dark() {
        // 上横：上缘 Light 一条、下缘+两侧 Dark 一条（Qt drawSegment 的
        // LIGHT/DARK 切换）；顺序即绘制顺序。
        let b0 = lcd_segment_bevel(0, 26, 5);
        assert_eq!(b0.len(), 2);
        assert_eq!(b0[0].0, true);
        assert_eq!(b0[0].1, vec![(0., 0.), (25., 0.)]);
        assert_eq!(b0[1].0, false);
        assert_eq!(
            b0[1].1,
            vec![(25., 0.), (20., 5.), (5., 5.), (0., 0.)]
        );
        // 左上竖是三段：Light 起边、Dark 内缘、Light 收边（外缘回程）。
        let b1 = lcd_segment_bevel(1, 26, 5);
        assert_eq!(b1.len(), 3);
        assert_eq!(
            b1.iter().map(|(l, _)| *l).collect::<Vec<_>>(),
            vec![true, false, true]
        );
        assert_eq!(b1[2].1, vec![(0., 25.), (0., 1.)]);
        // 每段都至少有一条浮雕折线，且首点是 Qt 的 ppt。
        for seg in 0..7 {
            let runs = lcd_segment_bevel(seg, 26, 5);
            assert!(!runs.is_empty(), "段 {seg} 应有浮雕折线");
            assert!(runs.iter().all(|(_, pts)| pts.len() >= 2));
        }
    }

    /// T60：整幅光栅结果对 Qt 探针（`tools/probe/t60_lcdnumber.cpp`，Filled/亮）。
    /// 斜边按 Qt 的 cosmetic 笔模型 = 两像素各约 0.5（152/198/214 的过渡相位），
    /// 逐点容差 ±1（gpui 贴图管线再引入 ≤1 级舍入）。
    #[test]
    fn full_render_matches_qt_probe_samples() {
        use crate::lcd_raster::{self, LcdStyle};
        let m = lcd_metrics(82, 64, 2, false);
        let mut shapes: Vec<lcd_raster::Shape> = Vec::new();
        for (i, ch) in "08".chars().enumerate() {
            let dx = (m.x_offset + m.advance * i as i32) as f64;
            let dy = m.y_offset as f64;
            let shift = |pts: &[(f64, f64)]| -> Vec<(f64, f64)> {
                pts.iter().map(|&(x, y)| (x + dx, y + dy)).collect()
            };
            for (seg, on) in lcd_segments(ch).iter().enumerate() {
                if !on {
                    continue;
                }
                shapes.push((
                    shift(&lcd_segment_polygon(seg, m.seg_len, m.width)),
                    lcd_segment_bevel(seg, m.seg_len, m.width)
                        .into_iter()
                        .map(|(light, pts)| (light, shift(&pts)))
                        .collect(),
                ));
            }
        }
        let style = LcdStyle {
            bg: [255.0; 3],
            fg: [0.0; 3],
            fg_alpha: 178.0 / 255.0,
            light: [230.0; 3],
            dark: [227.0; 3],
        };
        let r = lcd_raster::render(&shapes, 82, 64, 1.0, &style);
        assert_eq!((r.width, r.height), (82, 64));
        let px = |x: usize, y: usize| r.rgba[(y * 82 + x) * 4] as i32;
        // 采样点 = 探针真值（上横左端斜边 / 左竖对角 / 中横 / 垂直浮雕行 / 下横）。
        for &(x, y, want) in &[
            (12, 6, 230),
            (13, 6, 228),
            (13, 7, 214),
            (14, 7, 152),
            (13, 8, 198),
            (14, 8, 214),
            (15, 8, 152),
            (13, 9, 77),
            (14, 9, 198),
            (15, 9, 214),
            (16, 9, 152),
            (12, 20, 230),
            (13, 20, 77),
            (16, 20, 77),
            (17, 20, 227),
            (14, 30, 188),
            (12, 31, 230),
            (66, 32, 77),
        ] {
            let got = px(x, y);
            assert!((got - want).abs() <= 1, "({x},{y}) got {got} want {want}");
        }
    }
}
