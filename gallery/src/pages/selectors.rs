//! selectors 页（控件陈列）。

use crate::prelude::*;
use crate::app::Gallery;
use crate::assets::{dslider_picture};

/// Slider 页：选择器族四控件全状态 + DSlider 全形态（T12/T39 逐控件校准）。
pub(crate) fn build_selectors_page(g: &mut Gallery, cx: &gpui_kit::App, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    let cell = |w: gpui_kit::AnyElement, name: &str| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(w)
            .child(label_caption(name, p))
            .into_any_element()
    };
    let row = |items: Vec<gpui_kit::AnyElement>| {
        div()
            .flex()
            .items_end()
            .gap(px(28.))
            .children(items)
            .into_any_element()
    };

    // 开关：off / on / disabled（轨道 50×24 + 4px focus 预留 = 58×32；柄 25×24）
    let switch = SwitchButton::new("sw1")
        .checked(g.switch_on)
        .on_change({
            let h = g.handle.clone();
            move |_, _, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.switch_on = !g.switch_on;
                    cx.notify();
                });
            }
        });
    let switch_off = SwitchButton::new("sw-off");
    let switch_dis = SwitchButton::new("sw-dis").disabled(true);

    // 复选：未选 / 选中 / 半选 / 禁用（16 指示器，勾选 18×18 图标）
    let check = CheckBox::new("cb1")
        .label("复选框")
        .checked(g.check_on)
        .on_change({
            let h = g.handle.clone();
            move |_, _, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.check_on = !g.check_on;
                    cx.notify();
                });
            }
        });
    let check_on = CheckBox::new("cb-on").label("复选框").checked(true);
    let check_part = CheckBox::new("cb-part")
        .label("复选框")
        .checked(widgets::TriState::PartiallyChecked);
    let check_dis = CheckBox::new("cb-dis").label("复选框").checked(true).disabled(true);

    let radios = (0..3).map(|i| {
        let h = g.handle.clone();
        RadioButton::new(SharedString::from(format!("radio-{i}")))
            .label(format!("选项 {}", i + 1))
            .checked(g.radio_idx == i)
            .on_change(move |_, _, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.radio_idx = i;
                    cx.notify();
                });
            })
    });
    let radio_dis = RadioButton::new("radio-dis").label("选项 4").disabled(true);

    // 分段控件（T10/M14）：等宽三段（源码 Expanding），点击/←→/↑↓ 切换；
    // 高亮滑动由 motion::SelectionIndicator 承载（reduce_motion 直接落位）。
    let segmented = SegmentedControl::new("seg-demo", &g.seg_state).width(320.0);
    let seg_caption = format!(
        "DSegmentedControl 320×36（圆角 4、段间 1px）：当前选中「{}」。点击或 ←/→ 切换。",
        g.seg_state.read(cx).model().selected_label().unwrap_or_default(),
    );

    // DSlider 全形态（对照 collections：水平无刻度 / 左右图标 / 尖角刻度 / 垂直）
    let slider_plain = Slider::new(&g.slider_state).length(300.0);
    let slider_icons = Slider::new(&g.slider_state).length(447.0).icons(true);
    let slider_ticks = Slider::new(&g.slider_state2).length(507.0).ticks(7);
    let slider_vertical = Slider::new(&g.slider_state2).vertical().length(283.0);

    // T5 值气泡 + 手柄 spring：拖动/悬浮时行下方显示气泡（DSlider::setTipValue，
    // 显隐即时）；手柄 hover 放大 / 按下缩小（Fluent sliderInnerRadius 0.55/0.70/
    // 0.40 归一 1.0/1.27/0.73，300ms spring 可中断重定向）；禁用无气泡无动效。
    let slider_tip = Slider::new(&g.slider_state).length(300.0).tip_value(true);
    let slider_tip_pct = Slider::new(&g.slider_state2).length(300.0).tip_value(true)
        .tip_format(|v| format!("{:.0}%", v.round()));
    let slider_tip_vertical = Slider::new(&g.slider_state2).vertical().length(283.0).tip_value(true);
    let slider_tip_disabled = Slider::new(&g.slider_state).length(300.0).tip_value(true).disabled(true);

    // 组合框（T9/M14）：点开下拉；↑/↓ 移动高亮、Home/End 首尾、Enter/空格选中、
    // Esc/F4 收起。弹层是绝对定位绘制，放在页面末尾并预留 180px，展开态不被
    // 后续兄弟节点盖住。
    let combo = ComboBox::new("combo-demo", &g.combo_state)
        .width(240.0)
        .label("DComboBox 演示");
    let combo_model = g.combo_state.read(cx).model();
    let combo_caption = format!(
        "DComboBox 200×36（演示宽 240）：选中「{}」{}。弹层 4px 间距、项高 36、圆角 8。",
        combo_model.selected_text(),
        if combo_model.is_open() { "，当前展开" } else { "" },
    );

    div()
        .id("selectors-page")
        // T34：页面根统一「flex_1()（撑满宽度）+ h(725)（显式高度）+ min_h_0 +
        // overflow_y_scroll」。gpui 的 scroll 容器在 auto 交叉轴高度下不产生可
        // 滚动区域。
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("Slider"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("开关 58×32（轨道 50×24、柄 25×24）、复选/单选 16 指示器（行高 28）、滑条槽高 4/柄 20×24/刻度 7 档。"),
        )
        .child(row(vec![
            cell(switch_off.into_any_element(), "DSwitchButton"),
            cell(switch.into_any_element(), "DSwitchButton（选中）"),
            cell(switch_dis.into_any_element(), "DSwitchButton（禁用）"),
        ]))
        .child(row(vec![
            cell(check.into_any_element(), "DCheckBox"),
            cell(check_on.into_any_element(), "DCheckBox（选中）"),
            cell(check_part.into_any_element(), "DCheckBox（半选）"),
            cell(check_dis.into_any_element(), "DCheckBox（禁用）"),
        ]))
        .child(
            div().flex().flex_col().gap(px(6.))
                .children(
                    radios
                        .map(|r| r.into_any_element())
                        .chain(std::iter::once(radio_dis.into_any_element()))
                        .collect::<Vec<_>>(),
                )
                .into_any_element(),
        )
        .child(cell(segmented.into_any_element(), "DSegmentedControl"))
        .child(label_caption(&seg_caption, p))
        .child(cell(slider_plain.into_any_element(), "DSlider"))
        .child(cell(slider_icons.into_any_element(), "DSlider（左右图标）"))
        .child(cell(slider_ticks.into_any_element(), "DSlider（刻度 / 尖角柄）"))
        .child(cell(slider_vertical.into_any_element(), "DSlider（垂直）"))
        .child(cell(slider_tip.into_any_element(), "DSlider（值气泡：拖动/悬停显示）"))
        .child(cell(slider_tip_pct.into_any_element(), "DSlider（值气泡 + 自定义格式）"))
        .child(cell(slider_tip_vertical.into_any_element(), "DSlider（垂直 + 值气泡）"))
        .child(cell(slider_tip_disabled.into_any_element(), "DSlider（禁用：无气泡/无动效）"))
        .child(label_caption(
            "值气泡：强调色底/反色文本/圆角 8（紧凑 6），位置钳制在轨道内并跟随手柄；手柄 300ms 平滑缩放，悬停 ×1.27、按下 ×0.73。",
            p,
        ))
        .child(
            div().w_full().flex().justify_center().child(
                gpui_kit::img(dslider_picture(0))
                    .w(px(550.))
                    .h(px(426.))
                    .object_fit(gpui_kit::ObjectFit::Fill),
            ),
        )
        .child(
            div().w_full().flex().justify_center().child(
                gpui_kit::img(dslider_picture(1))
                    .w(px(550.))
                    .h(px(350.))
                    .object_fit(gpui_kit::ObjectFit::Fill),
            ),
        )
        .child(row(vec![cell(combo.into_any_element(), "DComboBox")]))
        .child(label_caption(&combo_caption, p))
        .child(div().h(px(180.)))
        .into_any_element()
}
