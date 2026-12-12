//! tour 页（T24/B8）——漫游引导 Tour（全屏遮罩 + 聚光灯镂空 + 分步气泡）。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{AnyElement, Entity, IntoElement, ParentElement, Styled, div, px};
use widgets::{Tour, TourState};

/// 目标按钮：prepaint 回写目标 bounds（两份 tour 共用键名注册）。
fn tour_target(
    key: &'static str,
    wrap_id: &'static str,
    btn_id: &'static str,
    label: &'static str,
    tours: &[&Entity<TourState>],
) -> AnyElement {
    let captures: Vec<Entity<TourState>> = tours.iter().map(|t| (*t).clone()).collect();
    div()
        .on_children_prepainted(move |bounds, _window, cx| {
            if let Some(b) = bounds.first() {
                for t in &captures {
                    t.update(cx, |s, cx_| s.register_target(key, *b, cx_));
                }
            }
        })
        .id(wrap_id)
        .child(PushButton::new(btn_id, label))
        .into_any_element()
}

/// Tour 页：三步主引导（Auto / preferred Right / preferred Left）+
/// 轻关闭·无动画变体。步进/完成/取消路径写状态行。
pub(crate) fn build_tour_page(g: &mut Gallery, p: &theme::Palette) -> AnyElement {
    let status = g
        .tour_last
        .clone()
        .unwrap_or_else(|| "点击「开始引导」；步进/完成/取消会写此状态行".into());

    let start_main = g.tour_main.clone();
    let start_main_step2 = g.tour_main.clone();
    let start_mask = g.tour_mask.clone();

    let cell = |w: AnyElement, name: &str| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .child(w)
            .child(label_caption(name, p))
            .into_any_element()
    };

    let tours = vec![&g.tour_main, &g.tour_mask];
    let targets_box = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .w(px(560.))
        .rounded(px(6.))
        .border_1()
        .border_color(p.frame_border().to_hsla())
        .p(px(20.))
        .child(tour_target(
            "tour-target-a",
            "tour-wrap-a",
            "tour-btn-a",
            "目标 A",
            &tours,
        ))
        .child(tour_target(
            "tour-target-b",
            "tour-wrap-b",
            "tour-btn-b",
            "目标 B",
            &tours,
        ))
        .child(tour_target(
            "tour-target-c",
            "tour-wrap-c",
            "tour-btn-c",
            "目标 C",
            &tours,
        ));

    div()
        .id("tour-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(
            div()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("Tour"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("漫游引导（ExTour）：全屏半透明遮罩聚光目标 + 分步气泡（宽 500、四向智能换边、260ms OutCubic 补间、圆点步骤指示、箭头过半换向）；Esc/→/↓/Enter = 下一步、←/↑ = 上一步；目标经 prepaint 注册窗口 bounds，未注册步自动跳过。"),
        )
        .child(section("Tour · 引导目标（聚光对象）", vec![targets_box], p))
        .child(section(
            "Tour · 启动",
            vec![
                cell(
                    PushButton::suggest("tour-start", "开始引导")
                        .on_click(move |_, window, cx| {
                            start_main.update(cx, |s, cx_| s.start(0, window, cx_));
                        })
                        .into_any_element(),
                    "三步 · Auto/Right/Left",
                ),
                cell(
                    PushButton::new("tour-start-step2", "跳到第 3 步")
                        .on_click(move |_, window, cx| {
                            start_main_step2.update(cx, |s, cx_| s.start(2, window, cx_));
                        })
                        .into_any_element(),
                    "start(2) · 下一步即完成",
                ),
                cell(
                    PushButton::new("tour-start-mask", "轻关闭变体")
                        .on_click(move |_, window, cx| {
                            start_mask.update(cx, |s, cx_| s.start(0, window, cx_));
                        })
                        .into_any_element(),
                    "closeOnMaskClick · 无动画",
                ),
            ],
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.window_text().to_hsla())
                .child(status),
        )
        // 层挂载（运行时经 deferred(anchored) 铺满视口）。
        .child(Tour::new("tour-layer-main", &g.tour_main))
        .child(Tour::new("tour-layer-mask", &g.tour_mask))
        .into_any_element()
}
