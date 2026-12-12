//! widget 页（控件陈列）——DCalendarWidget。

use crate::app::Gallery;
use crate::assets::load_scaled_picture;
use crate::prelude::*;

fn dcalendarwidget_picture() -> Arc<gpui_kit::RenderImage> {
    use std::sync::OnceLock;
    static IMAGE: OnceLock<Arc<gpui_kit::RenderImage>> = OnceLock::new();
    IMAGE
        .get_or_init(|| {
            // 550×406 显示（T32），1140×852 源图预缩放（T35）
            load_scaled_picture(
                include_bytes!("../../assets/dcalendarwidget.png"),
                550.0,
                406.0,
                "collections DCalendarWidget 图片",
            )
        })
        .clone()
}

/// Widget 页：日历 + `DCalendarWidget.png` 550×406。
///
/// 日历统一用 widgets 库的 [`Calendar`]（与 Calendar 页同一实现，不再在
/// gallery 内重复手绘）；下方静态图展示原始 collections 外观。
pub(crate) fn build_widget_page(g: &Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, img, px, IntoElement, ObjectFit, Styled};

    const IMG_W: f64 = 550.0;
    const IMG_H: f64 = 406.0;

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
        .child(Calendar::new("widget-calendar", &g.widget_calendar))
        .child(div().h(px(50.)).flex_shrink_0())
        .child(
            img(dcalendarwidget_picture())
                .flex_shrink_0()
                .w(px(IMG_W as f32))
                .h(px(IMG_H as f32))
                .object_fit(ObjectFit::Fill),
        );

    div()
        .id("widget-page")
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .overflow_y_scroll()
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .p(px(16.))
                .child(
                    div()
                        .text_size(px(20.))
                        .text_color(p.text_title().to_hsla())
                        .child("Calendar"),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .max_w(px(760.))
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(p.text_tips().to_hsla())
                        .child("日历：◀/▶ 换月，点月名/年号切换或编辑，点日期选中；键盘方向键移动、Enter 选中。"),
                )
                .child(
                    div()
                        .mt(px(10.))
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(panel),
                ),
        )
        .into_any_element()
}
