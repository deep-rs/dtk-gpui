//! range_slider 页（控件陈列）——双端范围滑块 RangeSlider（T21/B1，
//! ExRangeSlider / Qt Quick RangeSlider：双端手柄 + snap/tick/tracking）。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{div, px, IntoElement, Styled};

/// Range 页：基本/气泡/禁用 · snap/tick · tracking/垂直/程序化 setValues。
///
/// 交互：按下未命中手柄即跳值；拖动实时落值（tracking 关时松手才落）；
/// SnapAlways 途中吸附、SnapOnRelease 仅松手吸附；滚轮/键盘对活动手柄
/// ±step（Up/Down 水平切换手柄）；手柄 hover/press 内圆半径 spring 动效。
pub(crate) fn build_range_slider_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    let cell = |w: gpui_kit::AnyElement, name: &str| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .child(w)
            .child(label_caption(name, p))
            .into_any_element()
    };

    // 程序化改值按钮（setValues(10, 90)：换位+钳制语义；程序化路径无回调，
    // 状态行由点击侧直接写）。
    let h_set = g.handle.clone();
    let set_btn = PushButton::new("range-set", "setValues(10, 90)").on_click(
        move |_, _window, cx| {
            let _ = h_set.update(cx, |g, cx| {
                g.range_basic.update(cx, |s, _| s.set_values(10, 90));
                g.range_last = Some("setValues(10, 90)（程序化，无回调）".into());
                cx.notify();
            });
        },
    );
    let h_setmid = g.handle.clone();
    let setmid_btn = PushButton::new("range-set-mid", "setValues(40, 60)").on_click(
        move |_, _window, cx| {
            let _ = h_setmid.update(cx, |g, cx| {
                g.range_basic.update(cx, |s, _| s.set_values(40, 60));
                g.range_last = Some("setValues(40, 60)（程序化，无回调）".into());
                cx.notify();
            });
        },
    );

    // demo1 主体：valuesChanged → 状态行（同步回调，dial 同口径）。
    let h_change = g.handle.clone();
    let basic = RangeSlider::new("range-basic", &g.range_basic)
        .length(200.0)
        .on_values_change(move |l, u, _window, cx| {
            let _ = h_change.update(cx, |g, cx| {
                g.range_last = Some(format!("valuesChanged → [{l}, {u}]").into());
                cx.notify();
            });
        });
    let tip = RangeSlider::new("range-tip", &g.range_tip)
        .length(200.0)
        .value_tip(true);
    let dis = RangeSlider::new("range-dis", &g.range_basic).disabled(true);

    // demo2：snap 两档 + 无刻度对照（刻度间隔只管显示；吸附用 single_step）。
    let snap_always = RangeSlider::new("range-snap", &g.range_snap)
        .length(200.0)
        .snap_mode(RangeSliderSnapMode::SnapAlways)
        .tick_interval(25);
    let snap_release = RangeSlider::new("range-release", &g.range_release)
        .length(200.0)
        .snap_mode(RangeSliderSnapMode::SnapOnRelease)
        .tick_interval(7);
    let plain = RangeSlider::new("range-plain", &g.range_plain).length(200.0).tick_marks(false);

    // demo3：tracking 关（松手才落值）/ 垂直 / 键盘提示行。
    let notrack = RangeSlider::new("range-notrack", &g.range_notrack)
        .length(260.0)
        .tracking(false);
    let vertical = RangeSlider::new("range-vert", &g.range_vert)
        .orientation(RangeSliderOrientation::Vertical)
        .length(200.0);

    let status = g
        .range_last
        .clone()
        .unwrap_or_else(|| "拖动手柄观察 valuesChanged（初值 [20, 80]）".into());

    div()
        .id("range-slider-page")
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
                .child("RangeSlider"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("双端范围滑块：按下未命中手柄即就近跳值、拖动按 (按下点−偏移) 映射；SnapAlways 途中吸附 / SnapOnRelease 仅松手吸附；松手恒落值；滚轮/键盘对活动手柄 ±step（水平 Up/Down 切手柄、Home/End 依端收放）；手柄内圆随悬停/按下平滑缩放。"),
        )
        .child(section(
            "RangeSlider · 基本（刻度 10 + 值气泡 + 禁用）",
            vec![
                cell(basic.into_any_element(), "20–80 · valuesChanged"),
                cell(tip.into_any_element(), "30–70 · 拖动值气泡"),
                cell(dis.into_any_element(), "禁用（随基本态）"),
            ],
            p,
        ))
        .child(section(
            "RangeSlider · snap / tick（吸附用 singleStep，刻度只管显示）",
            vec![
                cell(
                    snap_always.into_any_element(),
                    "SnapAlways · 步 5 · 刻度 25（途中吸附）",
                ),
                cell(
                    snap_release.into_any_element(),
                    "SnapOnRelease · 步 10 · 刻度 7（仅松手吸附）",
                ),
                cell(plain.into_any_element(), "无刻度 · 10–90"),
            ],
            p,
        ))
        .child(section(
            "RangeSlider · tracking / 垂直 / 程序化",
            {
                let row = div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(set_btn)
                    .child(setmid_btn)
                    .child(notrack.into_any_element());
                vec![
                    cell(row.into_any_element(), "tracking 关（松手才落值）"),
                    cell(vertical.into_any_element(), "垂直 · min 在底"),
                ]
            },
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.window_text().to_hsla())
                .child(status),
        )
        .into_any_element()
}
