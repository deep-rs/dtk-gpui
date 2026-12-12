//! radialgauge 页（T31/B17）——ExRadialGauge + ExMultiRadialGauge。
//!
//! 左：单表盘（Progress 模式 + 指针 + 底部数值），按钮切模式/指针样式/加减值；
//! 右：多环仪表（三项重叠进度 + 共用指针/轴心 + 徽标）。属性按钮直接改实体。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{AnyElement, Entity, IntoElement, ParentElement, Styled, div, px};
use widgets::{
    MultiRadialGauge, MultiRadialGaugeState, RadialGauge, RadialGaugeState, RadialNeedleStyle,
    RadialScaleMode,
};

fn radial_mode_button(
    id: &'static str,
    text: &str,
    mode: RadialScaleMode,
    state: &Entity<RadialGaugeState>,
) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| s.set_scale_mode(mode, cx));
        })
        .into_any_element()
}

fn radial_needle_button(
    id: &'static str,
    text: &str,
    style: RadialNeedleStyle,
    state: &Entity<RadialGaugeState>,
) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| s.set_needle_style(style, cx));
        })
        .into_any_element()
}

fn radial_value_button(
    id: &'static str,
    text: &str,
    delta: i32,
    state: &Entity<RadialGaugeState>,
) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| {
                let value = (s.value + delta).clamp(s.minimum, s.maximum);
                s.set_value(value, cx);
            });
        })
        .into_any_element()
}

fn multi_value_button(
    id: &'static str,
    text: &str,
    index: usize,
    delta: f64,
    state: &Entity<MultiRadialGaugeState>,
) -> AnyElement {
    let state = state.clone();
    PushButton::new(id, text)
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| {
                if let Some(item) = s.items.get_mut(index) {
                    item.value = (item.value + delta).clamp(s.minimum, s.maximum);
                    cx.notify();
                }
            });
        })
        .into_any_element()
}

/// RadialGauge 页：单表盘 + 多环仪表 + 属性按钮。
pub(crate) fn build_radialgauge_page(g: &mut Gallery, p: &theme::Palette) -> AnyElement {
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
    let row = |items: Vec<AnyElement>| {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .children(items)
            .into_any_element()
    };

    let gauges_row = div()
        .flex()
        .flex_wrap()
        .items_start()
        .justify_center()
        .gap(px(28.))
        .child(cell(
            RadialGauge::new("radial-main", &g.radial_gauge).size(240.0).into_any_element(),
            "RadialGauge · Progress + 线形指针 + 底部数值",
        ))
        .child(cell(
            MultiRadialGauge::new("multi-main", &g.multi_gauge)
                .size(260.0)
                .into_any_element(),
            "MultiRadialGauge · 三项重叠 + 共用轴心 + 徽标",
        ));

    let mode_row = row(vec![
        radial_mode_button("radial-mode-track", "Track", RadialScaleMode::Track, &g.radial_gauge),
        radial_mode_button("radial-mode-progress", "Progress", RadialScaleMode::Progress, &g.radial_gauge),
        radial_mode_button("radial-mode-range", "Range", RadialScaleMode::Range, &g.radial_gauge),
    ]);
    let needle_row = row(vec![
        radial_needle_button("radial-needle-none", "无指针", RadialNeedleStyle::None, &g.radial_gauge),
        radial_needle_button("radial-needle-line", "线形", RadialNeedleStyle::Line, &g.radial_gauge),
        radial_needle_button("radial-needle-triangle", "三角", RadialNeedleStyle::Triangle, &g.radial_gauge),
    ]);
    let value_row = row(vec![
        radial_value_button("radial-value-minus", "−10", -10, &g.radial_gauge),
        radial_value_button("radial-value-plus", "+10", 10, &g.radial_gauge),
        multi_value_button("multi-a-plus", "A +10", 0, 10.0, &g.multi_gauge),
        multi_value_button("multi-b-plus", "B +10", 1, 10.0, &g.multi_gauge),
        multi_value_button("multi-c-plus", "C +10", 2, 10.0, &g.multi_gauge),
    ]);

    div()
        .id("radialgauge-page")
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
                .child("RadialGauge"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "径向仪表盘（ExRadialGauge）：三种刻度环模式（Track/Progress/Range）、主次刻度、数值标签、线形/三角指针与轴心、扫过扇形与渐变；多环仪表（ExMultiRadialGauge）按数据项绘重叠/同心进度弧、共用指针与徽标。"
                ),
        )
        .child(section("Gauge 陈列", vec![gauges_row], p))
        .child(section("单表盘 · 刻度环模式", vec![mode_row], p))
        .child(section("单表盘 · 指针样式", vec![needle_row], p))
        .child(section("数值", vec![value_row], p))
        .into_any_element()
}
