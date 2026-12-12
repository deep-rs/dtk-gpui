//! carousel 页（T27/B10）——轮播图 ExCarousel：自动播放/循环/指示点/
//! OnHover 切换按钮淡入（160ms）/在途排队 180ms 补播/动态页数钳位。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{AnyElement, IntoElement, SharedString, Styled, div, px};
use theme::DtkColor;
use widgets::{Carousel, CarouselNavTrigger, carousel_image_banner};

/// demo 页面板：纯色底 + 大页号 + 小标注（像素锚点用固定 RGB 底色）。
fn slide_panel(n: usize, rgb: (u8, u8, u8), caption: &str) -> AnyElement {
    div()
        .w_full()
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .bg(DtkColor::from_rgba8(rgb.0, rgb.1, rgb.2, 255).to_hsla())
        .child(
            div()
                .text_size(px(44.))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(gpui_kit::hsla(0.0, 0.0, 1.0, 0.92))
                .child(format!("{n}")),
        )
        .child(
            div()
                .text_size(px(14.))
                .text_color(gpui_kit::hsla(0.0, 0.0, 1.0, 0.75))
                .child(caption.to_string()),
        )
        .into_any_element()
}

/// demo3 页面板：纯色底 + 图片页遮罩助手（CarouselImageSlide 真值）。
fn banner_slide(n: usize, rgb: (u8, u8, u8)) -> AnyElement {
    div()
        .w_full()
        .h_full()
        .relative()
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .bg(DtkColor::from_rgba8(rgb.0, rgb.1, rgb.2, 255).to_hsla())
        .child(
            div()
                .text_size(px(40.))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(gpui_kit::hsla(0.0, 0.0, 1.0, 0.9))
                .child(format!("{n}")),
        )
        .child(carousel_image_banner(
            SharedString::from(format!("风景画报 {n}")),
            Some(SharedString::from(format!(
                "第 {n} 期 · 底部渐变遮罩与白字"
            ))),
        ))
        .into_any_element()
}

/// 演示盒（铺满型 demo 显式宽度——T12 判例）。
fn demo_box(inner: AnyElement, h: f32, p: &theme::Palette) -> AnyElement {
    div()
        .w(px(560.))
        .h(px(h))
        .border_1()
        .border_color(
            p.q(
                theme::palette::ColorGroup::Normal,
                theme::palette::Role::Dark,
            )
            .to_hsla(),
        )
        .rounded(px(8.))
        .overflow_hidden()
        .flex_shrink_0()
        .child(inner)
        .into_any_element()
}

fn btn(
    id: &'static str,
    label: &str,
    h: &gpui_kit::WeakEntity<Gallery>,
    f: impl Fn(&mut Gallery, &mut gpui_kit::App) + 'static,
) -> AnyElement {
    let h = h.clone();
    PushButton::new(id, label)
        .on_click(move |_, _, cx| {
            let _ = h.update(cx, |g, cx| {
                f(g, cx);
                cx.notify();
            });
        })
        .into_any_element()
}

/// Carousel 页：自动播放/循环 · OnHover 淡入 + 无循环 · 点击/动态页数。
pub(crate) fn build_carousel_page(g: &mut Gallery, p: &theme::Palette) -> AnyElement {
    let h = g.handle.clone();

    // demo1 控件行（回调写 carousel_last 状态行）。
    let prev_btn = btn("carousel-prev", "上一张", &h, |g, cx| {
        g.carousel_basic.update(cx, |s, cx| s.previous(cx));
        g.carousel_last = Some("previous()".into());
    });
    let next_btn = btn("carousel-next", "下一张", &h, |g, cx| {
        g.carousel_basic.update(cx, |s, cx| s.next(cx));
        g.carousel_last = Some("next()".into());
    });
    let goto_btn = btn("carousel-goto", "setCurrentIndex(2)", &h, |g, cx| {
        g.carousel_basic
            .update(cx, |s, cx| s.set_current_index(2, cx));
        g.carousel_last = Some("setCurrentIndex(2)".into());
    });
    let toggle_play = btn(
        "carousel-toggle-play",
        "自动播放 开/关",
        &h,
        |g, cx| {
            g.carousel_basic.update(cx, |s, cx| {
                s.set_auto_play(!s.auto_play, cx);
            });
            g.carousel_last = Some("setAutoPlay 切换".into());
        },
    );
    let fast_btn = btn("carousel-fast", "间隔 1200", &h, |g, cx| {
        g.carousel_basic.update(cx, |s, cx| {
            s.set_interval(1200, cx);
        });
        g.carousel_last = Some("setInterval(1200)".into());
    });
    let slow_btn = btn("carousel-slow", "间隔 4000（缺省）", &h, |g, cx| {
        g.carousel_basic.update(cx, |s, cx| {
            s.set_interval(4000, cx);
        });
        g.carousel_last = Some("setInterval(4000)".into());
    });
    let d0_btn = btn("carousel-dur-0", "时长 0（直切）", &h, |g, cx| {
        g.carousel_basic.update(cx, |s, _| {
            s.set_animation_duration(0);
        });
        g.carousel_last = Some("setAnimationDuration(0)".into());
    });
    let d550_btn = btn("carousel-dur-550", "时长 550（缺省）", &h, |g, cx| {
        g.carousel_basic.update(cx, |s, _| {
            s.set_animation_duration(550);
        });
        g.carousel_last = Some("setAnimationDuration(550)".into());
    });
    let pause_btn = btn(
        "carousel-pause-hover",
        "悬停暂停 开/关",
        &h,
        |g, cx| {
            g.carousel_basic.update(cx, |s, cx| {
                s.set_pause_on_hover(!s.pause_on_hover, cx);
            });
            g.carousel_last = Some("setPauseOnHover 切换".into());
        },
    );

    // demo2 控件行。
    let nav_show_btn = btn("carousel-nav-show", "切换按钮 显/隐", &h, |g, cx| {
        g.carousel_hover.update(cx, |s, _| {
            s.set_show_navigation_buttons(!s.show_navigation_buttons);
        });
        g.carousel_last = Some("setShowNavigationButtons 切换".into());
    });
    let pips_show_btn = btn("carousel-pips-show", "指示点 显/隐", &h, |g, cx| {
        g.carousel_hover.update(cx, |s, _| {
            s.set_show_indicators(!s.show_indicators);
        });
        g.carousel_last = Some("setShowIndicators 切换".into());
    });
    let trigger_btn = btn(
        "carousel-trigger",
        "触发模式 Always/OnHover",
        &h,
        |g, cx| {
            g.carousel_hover.update(cx, |s, _| {
                s.set_nav_trigger(if s.nav_trigger == CarouselNavTrigger::OnHover {
                    CarouselNavTrigger::AlwaysVisible
                } else {
                    CarouselNavTrigger::OnHover
                });
            });
            g.carousel_last = Some("setNavigationButtonTrigger 切换".into());
        },
    );
    let wrap_btn = btn("carousel-wrap", "循环 开/关", &h, |g, cx| {
        g.carousel_hover.update(cx, |s, cx| {
            s.set_wrap(!s.wrap, cx);
        });
        g.carousel_last = Some("setWrap 切换".into());
    });

    // demo1 主体（5 页纯色板；自动播放 + currentChanged 状态行回调）。
    let slide_rgbs: [(u8, u8, u8); 5] = [
        (31, 110, 231), // accent 蓝
        (200, 93, 0),   // 橙
        (15, 123, 15),  // 绿
        (196, 43, 28),  // 红
        (103, 58, 183), // 紫
    ];
    let basic_slides: Vec<AnyElement> = slide_rgbs
        .iter()
        .enumerate()
        .map(|(i, rgb)| slide_panel(i + 1, *rgb, "自动播放 · 1200ms · 循环"))
        .collect();
    let h_basic = h.clone();
    let basic = Carousel::new("carousel-basic", &g.carousel_basic, basic_slides).on_current_change(
        move |idx, cx| {
            let _ = h_basic.update(cx, |g, cx| {
                g.carousel_last = Some(format!("currentIndexChanged → {idx}").into());
                cx.notify();
            });
        },
    );

    // demo2 主体（3 页；OnHover 淡入 + 无循环端点禁用 + 圆角 16）。
    let hover_slides: Vec<AnyElement> = [(232, 165, 31), (21, 165, 21), (179, 37, 206)]
        .iter()
        .enumerate()
        .map(|(i, rgb)| slide_panel(i + 1, *rgb, "OnHover 按钮 · 无循环"))
        .collect();
    let hover = Carousel::new("carousel-hover", &g.carousel_hover, hover_slides);

    // demo3 主体（carousel_count 页 banner 样式；slideClicked + 页数钳位）。
    let n = g.carousel_count;
    let banner_rgbs: [(u8, u8, u8); 5] = [
        (70, 90, 120),
        (90, 70, 120),
        (60, 110, 100),
        (120, 80, 60),
        (80, 80, 80),
    ];
    let dynamic_slides: Vec<AnyElement> = (0..n)
        .map(|i| banner_slide(i + 1, banner_rgbs[i % 5]))
        .collect();
    let h_dyn = h.clone();
    let dynamic = Carousel::new("carousel-dynamic", &g.carousel_dynamic, dynamic_slides)
        .on_slide_click(move |idx, cx| {
            let _ = h_dyn.update(cx, |g, cx| {
                g.carousel_last = Some(format!("slideClicked → {idx}").into());
                cx.notify();
            });
        });

    div()
        .id("carousel-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("Carousel"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("轮播图：550ms 平滑双页平移；自动播放定时满间隔重置（悬停暂停 = 停表、移出重启满间隔）；动画途中再翻页记 pending，完成后以 min(时长,180ms) 补播；循环跨端走短边方向（末→0 恒前进）；OnHover 触发时按钮层淡入淡出（160ms）；指示点选中用强调色、悬停放大、点击整槽命中；滚轮/←→ 翻页；点当前页发 slideClicked。"),
        )
        .child(crate::ui::section(
            "Carousel · 自动播放 + 循环（1200ms 演示节奏）",
            vec![
                demo_box(basic.into_any_element(), 260., p),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(prev_btn)
                    .child(next_btn)
                    .child(goto_btn)
                    .child(toggle_play)
                    .into_any_element(),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(fast_btn)
                    .child(slow_btn)
                    .child(d0_btn)
                    .child(d550_btn)
                    .child(pause_btn)
                    .into_any_element(),
            ],
            p,
        ))
        .child(crate::ui::section(
            "Carousel · OnHover 按钮淡入 + 无循环端点禁用（圆角 16）",
            vec![
                demo_box(hover.into_any_element(), 220., p),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(nav_show_btn)
                    .child(pips_show_btn)
                    .child(trigger_btn)
                    .child(wrap_btn)
                    .into_any_element(),
            ],
            p,
        ))
        .child(crate::ui::section(
            "Carousel · slideClicked + 动态页数（banner 遮罩）",
            vec![
                demo_box(dynamic.into_any_element(), 240., p),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(btn("carousel-add", "+ 一页", &h, |g, _cx| {
                        g.carousel_count = (g.carousel_count + 1).min(5);
                        g.carousel_last =
                            Some(format!("addSlide → {} 页", g.carousel_count).into());
                    }))
                    .child(btn("carousel-remove", "− 一页", &h, |g, _cx| {
                        g.carousel_count = g.carousel_count.saturating_sub(1).max(1);
                        g.carousel_last =
                            Some(format!("removeSlide → {} 页", g.carousel_count).into());
                    }))
                    .into_any_element(),
            ],
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(format!(
                    "最近交互：{}（当前动态页数 {}）",
                    g.carousel_last
                        .as_ref()
                        .map(|s| s.as_ref())
                        .unwrap_or("点按钮翻页；悬停轮播区暂停自动播放并淡入按钮"),
                    g.carousel_count
                )),
        )
        .into_any_element()
}
