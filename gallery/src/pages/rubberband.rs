//! rubberband 页（控件陈列）。

use crate::prelude::*;
use crate::app::Gallery;
use crate::assets::{load_scaled_picture};

/// DRubberBand 示例图片（1140×786，显示 550×356）。
///
/// 本仓自绘的 Aurora Files 插画（对应 collections `rubberbandexample.cpp` 的
/// `setFixedSize(550, 356)` + `ScaledContents`）。图片里的蓝色矩形框是插画
/// 自带的，不是 QRubberBand 控件（控件只在实际拖拽时出现）。
fn drubberband_picture() -> Arc<gpui_kit::RenderImage> {
    use std::sync::OnceLock;
    static IMAGE: OnceLock<Arc<gpui_kit::RenderImage>> = OnceLock::new();
    IMAGE
        .get_or_init(|| {
            // 550×356 显示（T31），1140×786 源图预缩放（T35）
            load_scaled_picture(
                include_bytes!("../../assets/drubberband.png"),
                550.0,
                356.0,
                "collections DRubberBand 图片",
            )
        })
        .clone()
}

/// QRubberBand 几何：`QRect(m_origin, event->pos()).normalized()`。
///
/// 返回 `(x, y, w, h)`：归一化后的左上角 + 像素跨度。Qt 的 QRect 宽高含
/// 右下端点（跨度 + 1），绘制 1px 描边时正好是 `x..x+w` / `y..y+h` 两端。
fn rubberband_rect(origin: (f64, f64), current: (f64, f64)) -> (f64, f64, f64, f64) {
    (
        origin.0.min(current.0),
        origin.1.min(current.1),
        (current.0 - origin.0).abs(),
        (current.1 - origin.1).abs(),
    )
}

/// 框选描边主色（T48 探针 `tools/probe/t48_rubberband.cpp` 受控背景实测）：
/// QRubberBand 只有 1px 描边、无填充；主描边源色 = QPalette::Highlight
///（浅色 = 本机 accent `#1F6EE7`，深色 = 调色板表 `#024CCA`）× α 71/255 ≈ 0.28
///（浅色合成 (187,209,243)、深色 (26,48,82)，逐通道回归）；内侧 1px 再画同色
/// α 26/255 ≈ 0.10 的余晖轮廓（见 `rubberband_glow`）。
fn rubberband_stroke(dark: bool) -> gpui_kit::Hsla {
    let rgb: u32 = if dark { 0x024CCA } else { 0x1F6EE7 };
    gpui_kit::rgba((rgb << 8) | 0x47).into()
}

/// 余晖轮廓色：与主描边同源色，α 26/255 ≈ 0.10（浅色合成 (226,234,246)、
/// 深色 (33,41,53)）。DStyle PE_Frame 在几何矩形内侧 1px 处再画一圈。
fn rubberband_glow(dark: bool) -> gpui_kit::Hsla {
    let rgb: u32 = if dark { 0x024CCA } else { 0x1F6EE7 };
    gpui_kit::rgba((rgb << 8) | 0x1A).into()
}

/// 余晖矩形 = 主矩形内缩 1px。Qt 在 w=1（两竖边重合）时**不画**内线
///（探针 `--thin` 实证：列 201 为纯背景），故跨度 < 2 时不返回。
fn rubberband_inner(
    (x, y, w, h): (f64, f64, f64, f64),
) -> Option<(f64, f64, f64, f64)> {
    (w >= 2.0 && h >= 2.0).then(|| (x + 1.0, y + 1.0, w - 2.0, h - 2.0))
}

/// RubberBand 页：DRubberBand.png 静态图 + 鼠标拖拽矩形框选（T31）。
///
/// 对照 Qt collections 的 RubberBand 页（golden/12-RubberBand.png）：
/// - 示例区垂直布局 = stretch + 550×356 图（水平居中）+ 底部 30
///   （rubberbandexample.cpp）；gallery 内容区仅 799 宽，放不下 Qt 的
///   292 宽描述栏 + 550 图，故沿用 gallery 统一的「标题 + 说明」页头。
/// - 交互：在示例区任意位置按下记录起点并显示，拖动
///   `setGeometry(QRect(origin, pos).normalized())`，释放隐藏；
///   事件坐标为窗口坐标，减去示例区原点换算为局部坐标（T30 同款坑）。
pub(crate) fn build_rubberband_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{
        div, img, point, px, IntoElement, MouseButton, ObjectFit, PathBuilder, Styled,
    };

    const IMG_W: f64 = 550.0;
    const IMG_H: f64 = 356.0;

    // 按下：记录起点（局部坐标），显示零尺寸框（QRubberBand::show）。
    let on_down = {
        let h = g.handle.clone();
        move |event: &gpui_kit::MouseDownEvent,
              _window: &mut gpui_kit::Window,
              cx: &mut gpui_kit::App| {
            let pos = (f64::from(event.position.x), f64::from(event.position.y));
            let _ = h.update(cx, |g, cx| {
                let local = (pos.0 - g.rb_area_origin.0, pos.1 - g.rb_area_origin.1);
                g.rb_dragging = true;
                g.rb_origin = local;
                g.rb_current = local;
                cx.notify();
            });
        }
    };
    // 拖动：仅左键按住期间更新终点（Qt 的 mouseMoveEvent 在按下后连续触发）。
    let on_move = {
        let h = g.handle.clone();
        move |event: &gpui_kit::MouseMoveEvent,
              _window: &mut gpui_kit::Window,
              cx: &mut gpui_kit::App| {
            if !event.dragging() {
                return;
            }
            let pos = (f64::from(event.position.x), f64::from(event.position.y));
            let _ = h.update(cx, |g, cx| {
                if g.rb_dragging {
                    g.rb_current = (pos.0 - g.rb_area_origin.0, pos.1 - g.rb_area_origin.1);
                    cx.notify();
                }
            });
        }
    };
    // 释放：隐藏（Qt mouseReleaseEvent → hide）。mouse_up 与 mouse_up_out
    // 各注册一次（拖出示例区释放也要结束）；闭包捕获 WeakEntity，克隆安全。
    let make_on_up = {
        let h = g.handle.clone();
        move || {
            let h = h.clone();
            move |_: &gpui_kit::MouseUpEvent,
                  _window: &mut gpui_kit::Window,
                  cx: &mut gpui_kit::App| {
                let _ = h.update(cx, |g, cx| {
                    if g.rb_dragging {
                        g.rb_dragging = false;
                        cx.notify();
                    }
                });
            }
        }
    };
    let on_up = make_on_up();
    let on_up_out = make_on_up();

    // 示例区：stretch + 图 + 底部 30；绝对定位的 canvas 记录原点并画框。
    let drag = g.rb_dragging.then_some((g.rb_origin, g.rb_current));
    let dark = g.dark;
    let stroke = rubberband_stroke(dark);
    let glow = rubberband_glow(dark);
    let stage = div()
        .id("rubberband-stage")
        .relative()
        .flex()
        .flex_col()
        .w_full()
        .flex_1()
        .min_h_0()
        .on_mouse_down(MouseButton::Left, on_down)
        .on_mouse_move(on_move)
        .on_mouse_up(MouseButton::Left, on_up)
        .on_mouse_up_out(MouseButton::Left, on_up_out)
        .child(div().flex_1().min_h_0())
        .child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .flex_shrink_0()
                .child(
                    img(drubberband_picture())
                        .flex_shrink_0()
                        .w(px(IMG_W as f32))
                        .h(px(IMG_H as f32))
                        .object_fit(ObjectFit::Fill),
                ),
        )
        .child(div().h(px(30.)).flex_shrink_0())
        .child(
            gpui_kit::canvas(
                {
                    let h = g.handle.clone();
                    move |bounds, _window, cx| {
                        let origin = (f64::from(bounds.origin.x), f64::from(bounds.origin.y));
                        let _ = h.update(cx, |g, _| g.rb_area_origin = origin);
                    }
                },
                move |bounds, _, window, _cx| {
                    let Some(((ox, oy), (cx_pos, cy_pos))) = drag else {
                        return;
                    };
                    let (rx, ry, rw, rh) = rubberband_rect((ox, oy), (cx_pos, cy_pos));
                    let w = f64::from(bounds.size.width);
                    let h = f64::from(bounds.size.height);
                    let x0 = rx.max(0.0).min(w);
                    let y0 = ry.max(0.0).min(h);
                    let x1 = (rx + rw).max(0.0).min(w);
                    let y1 = (ry + rh).max(0.0).min(h);
                    let bx = f64::from(bounds.origin.x);
                    let by = f64::from(bounds.origin.y);
                    // +0.5：1px 描边中心落在像素中点上，得到清晰单行（T48 探针
                    // 实证 Qt 主线在几何边线上、内侧 1px 另有一条余晖轮廓）。
                    let at = |x: f64, y: f64| {
                        point(px((bx + x + 0.5) as f32), px((by + y + 0.5) as f32))
                    };
                    let mut path = PathBuilder::stroke(px(1.));
                    path.move_to(at(x0, y0));
                    path.line_to(at(x1, y0));
                    path.line_to(at(x1, y1));
                    path.line_to(at(x0, y1));
                    path.line_to(at(x0, y0));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, stroke);
                    }
                    // 内侧余晖轮廓（DStyle PE_Frame 实测；w/h < 2 时 Qt 不画内线）
                    if let Some((ix, iy, iw, ih)) =
                        rubberband_inner((rx, ry, rw, rh))
                    {
                        let jx0 = ix.max(0.0).min(w);
                        let jy0 = iy.max(0.0).min(h);
                        let jx1 = (ix + iw).max(0.0).min(w);
                        let jy1 = (iy + ih).max(0.0).min(h);
                        let mut inner = PathBuilder::stroke(px(1.));
                        inner.move_to(at(jx0, jy0));
                        inner.line_to(at(jx1, jy0));
                        inner.line_to(at(jx1, jy1));
                        inner.line_to(at(jx0, jy1));
                        inner.line_to(at(jx0, jy0));
                        if let Ok(path) = inner.build() {
                            window.paint_path(path, glow);
                        }
                    }
                },
            )
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w_full()
            .h_full(),
        );

    div()
        .id("rubberband-page")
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
                .child("DRubberBand"),
        )
        .child(
            div()
                .mt(px(4.))
                .max_w(px(760.))
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(p.text_tips().to_hsla())
                .child("所有用户可以用鼠标拖拽矩形区域进行\n框选的地方,比如文件管理器,桌面."),
        )
        .child(
            div()
                .mt(px(2.))
                .max_w(px(760.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "交互：在示例区按下并拖动框选，释放后隐藏；QRubberBand 为 1px \
                     Highlight 描边（28%）+ 内侧 1px 余晖（10%），无填充。",
                ),
        )
        .child(stage)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Widget 页（T56）：DCalendarWidget（QCalendarWidget typedef）
// ---------------------------------------------------------------------------
//
// 真值：`tools/probe/t56_widget.cpp`（dtk6widget + chameleon；亮/暗两轮）+
// golden `13-Widget.png` 逐像素。探针把日历固定成 golden 的 **392×337** 后
// 与 golden **0 像素差**——所以本页按探针规格复刻。
//
// chameleon 的日历特化（Qt5 源码 + Qt6 运行时探针实测）：
// - Polish 把 view 的 delegate 换成 QStyledItemDelegate；周末前景 =
//   `palette().highlight()`（运行时 accent，**不是** Qt 源码里的 Qt::red）；
// - 导航条 margins = PM_TopLevelWindowRadius/2 = 9；prev/next 最小 36×36
//   （被拉高到 40）、autoRaise；hover 底 = Button 亮度 ∓10，press 底 =
//   adjustColor(Button,−20L,+20S) 混 highlight α0.1、字形改画 Highlight；
// - 月/年按钮是 TextOnly+PopupDelay：文字 advance 盒 + 4 + 18 指示器，整组
//   在导航条里居中；字体 DFontSizeManager T5 = 18px Normal（**不是 Bold**）；
// - 无 vertical header（7 列 ×56）；view 背景与整个日历都是 Base（亮白/暗
//   #282828），周标题行没有额外底色；
// - 周标题下分隔线 = 首末列内缩 9 的 2px 笔，颜色 = FrameBorder 再
//   alpha×0.05（light #F3F3F3 / dark #323232）；
// - 选中格 = 椭圆：cell 矩形取宽=高、moveCenter 后 adjusted(1,1,-1,-1)
//   → 直径 = 行高−2、左上 = cell+(9,1)（抗锯齿）；
// - 年按钮点击 = 原位 QSpinBox（**不是弹层**）：108×40，行编辑 81 + 27
//   按钮列，2px 焦点环 adjustColor(Highlight,−10L)；选中块 x13..、y8..31；
// - 月按钮 InstantPopup：QMenu 162×400，锚点 = 按钮 bottomLeft + (0,1)。

#[cfg(test)]
mod rubberband_page_tests {
    use super::{rubberband_glow, rubberband_inner, rubberband_rect, rubberband_stroke};

    #[test]
    fn rect_normalizes_reverse_drag() {
        let forward = rubberband_rect((40.0, 30.0), (340.0, 180.0));
        let reverse = rubberband_rect((340.0, 180.0), (40.0, 30.0));
        assert_eq!(forward, (40.0, 30.0, 300.0, 150.0));
        assert_eq!(forward, reverse);
        // 混合方向：左上、右下各自归一化（QRect::normalized）。
        assert_eq!(
            rubberband_rect((100.0, 200.0), (20.0, 50.0)),
            (20.0, 50.0, 80.0, 150.0)
        );
    }

    #[test]
    fn rect_handles_axis_only_and_zero_drag() {
        assert_eq!(
            rubberband_rect((10.0, 10.0), (110.0, 10.0)),
            (10.0, 10.0, 100.0, 0.0)
        );
        assert_eq!(
            rubberband_rect((10.0, 10.0), (10.0, 60.0)),
            (10.0, 10.0, 0.0, 50.0)
        );
        // 按下未移动：零尺寸（QRubberBand 以 show 显示一个点）。
        assert_eq!(
            rubberband_rect((5.0, 5.0), (5.0, 5.0)),
            (5.0, 5.0, 0.0, 0.0)
        );
    }

    // T48 探针真值：主描边 Highlight α 71/255 ≈ 0.28（浅 accent #1F6EE7 /
    // 深 #024CCA），内侧余晖同色 α 26/255 ≈ 0.10，跨度 < 2 无内线。
    #[test]
    fn stroke_is_highlight_at_twenty_eight_percent() {
        for (dark, rgb) in [(false, 0x1F6EE7u32), (true, 0x024CCA)] {
            let c = rubberband_stroke(dark);
            assert!((c.a - 71.0 / 255.0).abs() < 0.001, "dark={dark}");
            let g = rubberband_glow(dark);
            assert!((g.a - 26.0 / 255.0).abs() < 0.001, "dark={dark}");
            assert!(
                (c.a - g.a).abs() > 0.1,
                "余晖必须明显淡于主线 dark={dark} rgb={rgb:#x}"
            );
        }
    }

    #[test]
    fn inner_rect_insets_one_pixel_and_skips_degenerate() {
        assert_eq!(rubberband_inner((10.0, 20.0, 300.0, 150.0)), Some((11.0, 21.0, 298.0, 148.0)));
        // w=1 / h=1（Qt 两边重合）：探针 --thin 实证无内线。
        assert_eq!(rubberband_inner((200.0, 300.0, 1.0, 61.0)), None);
        assert_eq!(rubberband_inner((200.0, 300.0, 61.0, 1.0)), None);
        assert_eq!(rubberband_inner((5.0, 5.0, 0.0, 0.0)), None);
        // 跨度恰为 2：内线是零宽轮廓（x+1..x+1），与 Qt w=2 行为同级。
        assert_eq!(rubberband_inner((0.0, 0.0, 2.0, 40.0)), Some((1.0, 1.0, 0.0, 38.0)));
    }
}
