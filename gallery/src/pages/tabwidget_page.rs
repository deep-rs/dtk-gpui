//! tabwidget 页（控件陈列）——TabWidget = TabBar + StackWidget 容器
//! （T20/B22，Fluent ExTabWidget / QTabWidget：真栈即时切换 + 在途中止起新）。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{div, px, IntoElement, Styled};

/// demo 页面板：居中的大页号 + 条目文本（滑动动画的视觉锚点）。
fn tabw_panel(page: usize, text: &str, icon: &str, p: &theme::Palette) -> gpui_kit::AnyElement {
    div()
        .w_full()
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .child(
            div()
                .text_size(px(40.))
                .text_color(p.text_title().to_hsla())
                .child(icon.to_string()),
        )
        .child(
            div()
                .text_size(px(22.))
                .text_color(p.window_text().to_hsla())
                .child(format!("页 {page}：{text}")),
        )
        .into_any_element()
}

/// demo1 页面集（4 页）。
fn basic_pages(p: &theme::Palette) -> Vec<gpui_kit::AnyElement> {
    [
        ("主页", "⌂"),
        ("文档", "▤"),
        ("音乐", "♪"),
        ("图片", "▣"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (text, icon))| tabw_panel(i, text, icon, p))
    .collect()
}

/// demo2 页面集（3 页，垂直滑动）。
fn vertical_pages(p: &theme::Palette) -> Vec<gpui_kit::AnyElement> {
    [("上升", "↑"), ("持平", "→"), ("下降", "↓")]
        .into_iter()
        .enumerate()
        .map(|(i, (text, icon))| tabw_panel(i, text, icon, p))
        .collect()
}

/// demo3 页面集（3 页，Fluent Pill 标签条）。
fn fluent_pages(p: &theme::Palette) -> Vec<gpui_kit::AnyElement> {
    [("概览", "◔"), ("明细", "☰"), ("设置", "⚙")]
        .into_iter()
        .enumerate()
        .map(|(i, (text, icon))| tabw_panel(i, text, icon, p))
        .collect()
}

/// 演示盒（固定尺寸 + 描边；铺满型 demo 显式宽度——T12 判例）。
fn demo_box(inner: gpui_kit::AnyElement, h: f32, p: &theme::Palette) -> gpui_kit::AnyElement {
    div()
        .w(px(560.))
        .h(px(h))
        .border_1()
        .border_color(
            p.q(theme::palette::ColorGroup::Normal, theme::palette::Role::Dark)
                .to_hsla(),
        )
        .rounded(px(8.))
        .overflow_hidden()
        .flex_shrink_0()
        .child(inner)
        .into_any_element()
}

/// TabWidget 页：水平基础（中止起新 + 速度档 + currentChanged）/ 垂直模式 /
/// Fluent Pill 标签条。
pub(crate) fn build_tabwidget_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    // demo1 按钮行：上一页 / 下一页 / setCurrentIndex(2)（QTabWidget 语义）。
    let h_prev = g.handle.clone();
    let prev_btn = PushButton::new("tabw-prev", "上一页").on_click(move |_, _window, cx| {
        let _ = h_prev.update(cx, |g, cx| {
            g.tabw_basic.update(cx, |s, cx| {
                let target = s.current_index(cx).saturating_sub(1);
                s.set_current_index(target, cx);
            });
            g.tabw_last = Some("setCurrentIndex(current − 1)".into());
            cx.notify();
        });
    });
    let h_next = g.handle.clone();
    let next_btn = PushButton::new("tabw-next", "下一页").on_click(move |_, _window, cx| {
        let _ = h_next.update(cx, |g, cx| {
            g.tabw_basic.update(cx, |s, cx| {
                let target = (s.current_index(cx) + 1).min(3);
                s.set_current_index(target, cx);
            });
            g.tabw_last = Some("setCurrentIndex(current + 1)".into());
            cx.notify();
        });
    });
    let h_goto = g.handle.clone();
    let goto_btn = PushButton::new("tabw-goto", "setCurrentIndex(2)").on_click(
        move |_, _window, cx| {
            let _ = h_goto.update(cx, |g, cx| {
                g.tabw_basic.update(cx, |s, cx| {
                    s.set_current_index(2, cx);
                });
                g.tabw_last = Some("setCurrentIndex(2)".into());
                cx.notify();
            });
        },
    );

    // 速度档：setSpeed(0) = 直接切换（m_duration <= 0 早退分支）。
    let h_sp0 = g.handle.clone();
    let sp0_btn = PushButton::new("tabw-speed-0", "速度 0（直接切换）").on_click(
        move |_, _window, cx| {
            let _ = h_sp0.update(cx, |g, cx| {
                g.tabw_basic.update(cx, |s, cx| s.set_speed(0, cx));
                g.tabw_last = Some("setSpeed(0)".into());
                cx.notify();
            });
        },
    );
    let h_sp250 = g.handle.clone();
    let sp250_btn = PushButton::new("tabw-speed-250", "速度 250（缺省）").on_click(
        move |_, _window, cx| {
            let _ = h_sp250.update(cx, |g, cx| {
                g.tabw_basic.update(cx, |s, cx| s.set_speed(250, cx));
                g.tabw_last = Some("setSpeed(250)".into());
                cx.notify();
            });
        },
    );

    // demo2 按钮：上/下（垂直滑动）。
    let h_up = g.handle.clone();
    let up_btn = PushButton::new("tabw-v-up", "上一页（上入）").on_click(move |_, _window, cx| {
        let _ = h_up.update(cx, |g, cx| {
            g.tabw_vertical.update(cx, |s, cx| {
                let target = s.current_index(cx).saturating_sub(1);
                s.set_current_index(target, cx);
            });
            g.tabw_last = Some("垂直 → setCurrentIndex(current − 1)".into());
            cx.notify();
        });
    });
    let h_down = g.handle.clone();
    let down_btn = PushButton::new("tabw-v-down", "下一页（下入）").on_click(
        move |_, _window, cx| {
            let _ = h_down.update(cx, |g, cx| {
                g.tabw_vertical.update(cx, |s, cx| {
                    let target = (s.current_index(cx) + 1).min(2);
                    s.set_current_index(target, cx);
                });
                g.tabw_last = Some("垂直 → setCurrentIndex(current + 1)".into());
                cx.notify();
            });
        },
    );

    // demo1 主体：currentChanged 即刻回调（QTabWidget 真栈切换语义，异步派发）。
    let h_change = g.handle.clone();
    let basic = TabWidget::new("tabw-basic", &g.tabw_basic, basic_pages(p))
        .on_current_change(move |idx, cx| {
            let _ = h_change.update(cx, |g, cx| {
                g.tabw_last = Some(format!("currentChanged → {idx}").into());
                cx.notify();
            });
        });

    let vertical = TabWidget::new("tabw-vertical", &g.tabw_vertical, vertical_pages(p));
    let fluent = TabWidget::new("tabw-fluent", &g.tabw_fluent, fluent_pages(p))
        .bar_style(TabBarStyle::Pill);

    div()
        .id("tabwidget-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("TabWidget"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("标签页容器：点击标签或 setCurrentIndex 即刻切换页面并回调 currentChanged（切换即时生效），滑动动画作为视效盖在其上——水平前进 = 当前页左出、新页右入，垂直前进 = 上出下入，250ms 平滑缓动；切换途中再次切换 = 中止当前动画并以当前位置为起点滑向新页（不排队）；点中动画目标页 = 立即定格；速度为 0 时直接切换；窗格 = 窗口底色 + 1px 深色边框、页区内缩 2；系统开启「减少动态效果」时直接落位。"),
        )
        .child(crate::ui::section(
            "TabWidget · 水平滑动（中止起新 / 速度档 / currentChanged）",
            vec![
                demo_box(basic.into_any_element(), 240., p),
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(prev_btn)
                    .child(next_btn)
                    .child(goto_btn)
                    .into_any_element(),
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(sp0_btn)
                    .child(sp250_btn)
                    .into_any_element(),
            ],
            p,
        ))
        .child(crate::ui::section(
            "TabWidget · 垂直模式（setVerticalMode）",
            vec![
                demo_box(vertical.into_any_element(), 220., p),
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(up_btn)
                    .child(down_btn)
                    .into_any_element(),
            ],
            p,
        ))
        .child(crate::ui::section(
            "TabWidget · 胶囊标签条（九种样式可切换）",
            vec![demo_box(fluent.into_any_element(), 220., p)],
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(format!(
                    "最近交互：{}",
                    g.tabw_last
                        .as_ref()
                        .map(|s| s.as_ref())
                        .unwrap_or("点标签/按钮切换页面；动画期间快速点其它标签 = 中止在途、从其目标起新滑动")
                )),
        )
        .into_any_element()
}
