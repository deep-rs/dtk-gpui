//! stack 页（控件陈列）——StackWidget 水平/垂直滑动切换 + 在途排队语义
//! （T19/B21，ExStackedWidget / DTK DStackWidget）。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{div, px, IntoElement, Styled};

/// demo 页面板：居中的大页号 + 条目文本（滑动动画的视觉锚点）。
fn stack_page_panel(page: usize, text: &str, icon: &str, p: &theme::Palette) -> gpui_kit::AnyElement {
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
    .map(|(i, (text, icon))| stack_page_panel(i, text, icon, p))
    .collect()
}

/// demo2 页面集（3 页，垂直滑动）。
fn vertical_pages(p: &theme::Palette) -> Vec<gpui_kit::AnyElement> {
    [("上升", "↑"), ("持平", "→"), ("下降", "↓")]
        .into_iter()
        .enumerate()
        .map(|(i, (text, icon))| stack_page_panel(i, text, icon, p))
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

/// StackWidget 页：水平基础（滑动 + 速度档 + 在途排队）/ 垂直模式。
pub(crate) fn build_stack_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    // demo1 按钮行：上一页 / 下一页 / 转到第 3 页（Qt setCurrentIndex 语义）。
    let h_basic = g.handle.clone();
    let prev_btn = PushButton::new("stack-prev", "上一页").on_click(move |_, _window, cx| {
        let _ = h_basic.update(cx, |g, cx| {
            g.stack_basic.update(cx, |s, cx| {
                let target = s.current_index().saturating_sub(1);
                s.set_current_index(target, cx);
            });
            g.stack_last = Some("setCurrentIndex(current − 1)".into());
            cx.notify();
        });
    });
    let h_next = g.handle.clone();
    let next_btn = PushButton::new("stack-next", "下一页").on_click(move |_, _window, cx| {
        let _ = h_next.update(cx, |g, cx| {
            g.stack_basic.update(cx, |s, cx| {
                let target = (s.current_index() + 1).min(3);
                s.set_current_index(target, cx);
            });
            g.stack_last = Some("setCurrentIndex(current + 1)".into());
            cx.notify();
        });
    });
    let h_goto = g.handle.clone();
    let goto_btn = PushButton::new("stack-goto", "setCurrentIndex(2)").on_click(
        move |_, _window, cx| {
            let _ = h_goto.update(cx, |g, cx| {
                g.stack_basic.update(cx, |s, cx| {
                    s.set_current_index(2, cx);
                });
                g.stack_last = Some("setCurrentIndex(2)".into());
                cx.notify();
            });
        },
    );

    // 速度档：setSpeed(0) = 直接切换（Qt m_duration <= 0 早退分支）。
    let h_sp = g.handle.clone();
    let sp0_btn = PushButton::new("stack-speed-0", "速度 0（直接切换）").on_click(
        move |_, _window, cx| {
            let _ = h_sp.update(cx, |g, cx| {
                g.stack_basic.update(cx, |s, _cx| s.set_speed(0));
                g.stack_last = Some("setSpeed(0)".into());
                cx.notify();
            });
        },
    );
    let h_sp2 = g.handle.clone();
    let sp250_btn = PushButton::new("stack-speed-250", "速度 250（缺省）").on_click(
        move |_, _window, cx| {
            let _ = h_sp2.update(cx, |g, cx| {
                g.stack_basic.update(cx, |s, _cx| s.set_speed(250));
                g.stack_last = Some("setSpeed(250)".into());
                cx.notify();
            });
        },
    );
    let h_sp3 = g.handle.clone();
    let sp600_btn = PushButton::new("stack-speed-600", "速度 600").on_click(
        move |_, _window, cx| {
            let _ = h_sp3.update(cx, |g, cx| {
                g.stack_basic.update(cx, |s, _cx| s.set_speed(600));
                g.stack_last = Some("setSpeed(600)".into());
                cx.notify();
            });
        },
    );

    // demo2 按钮：上/下（垂直滑动方向演示）。
    let h_up = g.handle.clone();
    let up_btn = PushButton::new("stack-v-up", "上一页（上入）").on_click(move |_, _window, cx| {
        let _ = h_up.update(cx, |g, cx| {
            g.stack_vertical.update(cx, |s, cx| {
                let target = s.current_index().saturating_sub(1);
                s.set_current_index(target, cx);
            });
            g.stack_last = Some("垂直 → setCurrentIndex(current − 1)".into());
            cx.notify();
        });
    });
    let h_down = g.handle.clone();
    let down_btn = PushButton::new("stack-v-down", "下一页（下入）").on_click(
        move |_, _window, cx| {
            let _ = h_down.update(cx, |g, cx| {
                g.stack_vertical.update(cx, |s, cx| {
                    let target = (s.current_index() + 1).min(2);
                    s.set_current_index(target, cx);
                });
                g.stack_last = Some("垂直 → setCurrentIndex(current + 1)".into());
                cx.notify();
            });
        },
    );

    // demo1 主体：currentChanged 在动画完成时点回调（Qt finishAnimation 语义）。
    let h_basic_change = g.handle.clone();
    let basic = StackWidget::new("stack-basic", &g.stack_basic, basic_pages(p))
        .on_current_change(move |idx, cx| {
            let _ = h_basic_change.update(cx, |g, cx| {
                g.stack_last = Some(format!("currentChanged → {idx}").into());
                cx.notify();
            });
        });

    let vertical = StackWidget::new("stack-vertical", &g.stack_vertical, vertical_pages(p));

    div()
        .id("stack-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("Stack"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("页面堆叠：切换时两层页面沿滑动方向平移（水平前进 = 当前页左出、新页右入；垂直前进 = 上出下入），250ms 平滑缓动；动画途中再切换 = 排队最新目的地（与在途目的地相同则清空队列，不打断在途动画），动画完成后才回调 currentChanged；速度为 0 时直接切换；系统开启「减少动态效果」时直接落位。"),
        )
        .child(crate::ui::section(
            "StackWidget · 水平滑动（在途排队 / 速度档 / currentChanged）",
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
                    .child(sp600_btn)
                    .into_any_element(),
            ],
            p,
        ))
        .child(crate::ui::section(
            "StackWidget · 垂直模式（setVerticalMode）",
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
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(format!(
                    "最近交互：{}",
                    g.stack_last
                        .as_ref()
                        .map(|s| s.as_ref())
                        .unwrap_or("点按钮切换页面；动画期间快速连点会排队（完成后逐个补播）")
                )),
        )
        .into_any_element()
}
