//! moments 页（M14）：参考 UI Moments 的互动动效陈列。

use crate::app::Gallery;
use crate::prelude::*;

/// 一张演示卡：标题 + 交互舞台 + 说明。
fn demo_card(
    title: &str,
    hint: &str,
    body: gpui_kit::AnyElement,
    p: &theme::Palette,
) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    div()
        .w(px(364.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(16.))
        .rounded(px(14.))
        .bg(p.base().to_hsla())
        .border_1()
        .border_color(p.frame_border().to_hsla())
        .child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(p.text_title().to_hsla())
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(p.text_tips().to_hsla())
                        .child(hint.to_string()),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(196.))
                .flex()
                .items_center()
                .justify_center()
                .child(body),
        )
        .into_any_element()
}

/// Moments 页：n 个 ui-moments 风格互动动效 + 全局开关状态。
pub(crate) fn build_moments_page(
    g: &mut Gallery,
    _window: &mut gpui_kit::Window,
    _cx: &mut gpui_kit::Context<Gallery>,
    p: &theme::Palette,
) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    let motion_on = g.motion_enabled;
    let switch = SwitchButton::new("moments-motion-switch")
        .label("全局动效")
        .checked(motion_on)
        .on_change({
            let h = g.handle.clone();
            move |on, _, cx| {
                let on = *on;
                let _ = h.update(cx, |g, cx| g.set_motion_enabled(on, cx));
            }
        });
    let status_text = if motion_on {
        "动效已开启：标题栏菜单「动效」或下方开关可随时关闭。"
    } else {
        "动效已关闭：所有互动效果直接渲染终态，不排帧。"
    };

    let header = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("Moments"),
        )
        .child(
            div()
                .max_w(px(780.))
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "参考 UI Moments 的原创互动微动效：墨滴开关、点赞爆发、复制按钮、\
                     长按确认、涟漪画板、潮汐进度。其中的按压水墨、勾选爆发、切换墨晕\
                     已接入基础控件（按钮族 / 复选 / 单选 / 开关）；弹簧可中断，静止即停帧，\
                     受全局开关与 reduce_motion 双重约束。",
                ),
        )
        .child(
            div()
                .mt(px(6.))
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.text().to_hsla())
                        .child("全局动效"),
                )
                .child(switch)
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(if motion_on {
                            p.text_tips().to_hsla()
                        } else {
                            p.text_warning().to_hsla()
                        })
                        .child(status_text),
                ),
        );

    let (ink, like, copy, hold, ripple, tide) = (
        widgets::InkSwitch::new("moments-ink"),
        widgets::LikeBurst::new("moments-like"),
        widgets::CopyButton::new("moments-copy"),
        widgets::HoldConfirm::new("moments-hold"),
        widgets::RipplePad::new("moments-ripple"),
        widgets::TideProgress::new("moments-tide"),
    );

    let cards = div()
        .flex()
        .flex_wrap()
        .gap(px(16.))
        .child(demo_card(
            "墨滴开关",
            "Ink Switch",
            ink.into_any_element(),
            p,
        ))
        .child(demo_card(
            "点赞爆发",
            "Like Burst",
            like.into_any_element(),
            p,
        ))
        .child(demo_card(
            "复制按钮",
            "Copy Button",
            copy.into_any_element(),
            p,
        ))
        .child(demo_card(
            "长按确认",
            "Hold to Confirm",
            hold.into_any_element(),
            p,
        ))
        .child(demo_card(
            "涟漪画板",
            "Ripple Pad",
            ripple.into_any_element(),
            p,
        ))
        .child(demo_card(
            "潮汐进度",
            "Tide Progress",
            tide.into_any_element(),
            p,
        ));

    div()
        .id("moments-page")
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .w_full()
        .min_h_0()
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .p(px(16.))
                .flex_shrink_0()
                .child(header)
                .child(cards),
        )
        .into_any_element()
}
