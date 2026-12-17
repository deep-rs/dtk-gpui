//! edit 页（控件陈列）。

use crate::prelude::*;
use crate::app::Gallery;
use widgets::a11y;

/// Edit 页：输入族 6 件陈列（T11）。
pub(crate) fn build_edit_page(
    g: &mut Gallery,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
    p: &theme::Palette,
) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    let noop = |_: &gpui_kit::ClickEvent, _: &mut gpui_kit::Window, _: &mut gpui_kit::App| {};

    let cell = |w: gpui_kit::AnyElement, name: &str| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .w(px(320.))
            .child(w)
            .child(label_caption(name, p))
    };

    let row_line = cell(
        widgets::line_edit_with(
            &g.line_state,
            "edit-line",
            a11y::label(a11y::KEY_INPUT_TEXT),
            window,
            cx,
        )
        .into_any_element(),
        "DLineEdit",
    );
    // A8/T8：下划线模式（聚焦 Accent 线从中心展开）；独立 InputState
    //（一态一可见编辑器，T6 教训）。
    let row_line_underline = cell(
        widgets::line_edit_underline_with(
            &g.underline_state,
            "edit-line-underline",
            a11y::label(a11y::KEY_INPUT_TEXT),
            window,
            cx,
        ),
        "DLineEdit 下划线模式（聚焦 Accent 线从中心展开，A8）",
    );
    let row_password = cell(
        widgets::password_edit_with(
            &g.password_state,
            &g.password_echo,
            "edit-password",
            a11y::label(a11y::KEY_INPUT_PASSWORD),
            window,
            cx,
        )
        .into_any_element(),
        "DPasswordEdit（眼钮切换显隐）",
    );
    let row_search = cell(
        widgets::search_edit_with(
            &g.search_state,
            "edit-search",
            a11y::label(a11y::KEY_INPUT_SEARCH),
            window,
            cx,
        )
        .into_any_element(),
        "DSearchEdit",
    );
    let row_chooser = cell(
        widgets::file_chooser_edit_with(
            "chooser",
            a11y::label(a11y::KEY_INPUT_FILE),
            &g.chooser_state,
            window,
            cx,
            noop,
        )
        .into_any_element(),
        "DFileChooserEdit",
    );
    // T6 A6：四种加减钮排布（Fluent spinBoxButtonLayout）；内核实体各自独立
    // （同一 focus handle 挂多个编辑器会触发 a11y set_focus panic）。
    let row_spin = cell(
        widgets::SpinBox::new("edit-spin", &g.spin_v_state)
            .arrangement(widgets::SpinBoxArrangement::Vertical)
            .into_any_element(),
        "DSpinBox · 垂直步进（缺省，↑ 上 / ↓ 下）",
    );
    let row_spin_sides = cell(
        widgets::SpinBox::new("edit-spin-sides", &g.spin_sides_state)
            .arrangement(widgets::SpinBoxArrangement::Horizontal)
            .range(0, 10)
            .into_any_element(),
        "DSpinBox · 两侧箭头（↓ 左 / ↑ 右，range 0..10）",
    );
    let row_spin_right = cell(
        widgets::SpinBox::new("edit-spin-right", &g.spin_right_state)
            .arrangement(widgets::SpinBoxArrangement::Right)
            .width(160.0)
            .into_any_element(),
        "DSpinBox · 右侧并排（↓ 左 / ↑ 右）",
    );
    let row_spin_plus_minus = cell(
        widgets::SpinBox::new("edit-spin-plus-minus", &g.spin_pm_state)
            .arrangement(widgets::SpinBoxArrangement::PlusMinus)
            .width(160.0)
            .into_any_element(),
        "DSpinBox · 加减号（− 左 / + 右）",
    );
    let row_text = cell(
        div()
            .h(px(96.))
            .child(gpui_kit::Styled::h(
                widgets::text_edit_with(
                    &g.text_state,
                    "edit-text",
                    a11y::label(a11y::KEY_INPUT_TEXTAREA),
                    cx,
                ),
                px(96.),
            ))
            .into_any_element(),
        "DTextEdit",
    );

    // 告警控制（T19）：告警底色 + 下方浮动提示；按钮演示 3s 定时消失。
    let alert_cell = |w: gpui_kit::AnyElement, name: &str| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .w(px(320.))
            // 预留浮层高度（输入 36 + 间距 3 + 提示约 22）
            .child(div().h(px(72.)).child(w))
            .child(label_caption(name, p))
    };
    let row_alert_line = alert_cell(
        widgets::alert_line_edit(
            "edit-alert-line",
            &g.alert_line_state,
            &g.alert_line,
            320.0,
            window,
            cx,
        )
        .into_any_element(),
        "DLineEdit + DAlertControl（告警底色 #F7DBDA / 浮动提示 TextWarning）",
    );
    let row_alert_spin = alert_cell(
        widgets::alert_spin_box(
            "edit-alert-spin",
            &g.spin_state,
            &g.alert_spin,
            320.0,
            cx,
        )
        .into_any_element(),
        "DSpinBox + DAlertControl（setAlert / showAlertMessage 转发内部 DLineEdit）",
    );
    let alert_show = {
        let line = g.alert_line.clone();
        let spin = g.alert_spin.clone();
        widgets::PushButton::new("alert-show", "显示告警（3s 自动消失）").on_click(
            move |_, _, cx| {
                widgets::show_alert_message(&line, "日期格式不正确，请重新输入", 3000, cx);
                widgets::show_alert_message(&spin, "数值超出允许范围", 3000, cx);
            },
        )
    };
    let alert_hide = {
        let line = g.alert_line.clone();
        let spin = g.alert_spin.clone();
        widgets::PushButton::new("alert-hide", "隐藏提示").on_click(move |_, _, cx| {
            widgets::hide_alert_message(&line, cx);
            widgets::hide_alert_message(&spin, cx);
        })
    };

    div()
        .id("edit-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("Edit"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("输入内核为 gpui-kit Input（theme_json 已映射 DTK 底/边/圆角）；特征装饰按 DTK 规格。"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(row_line)
                .child(row_line_underline)
                .child(row_password)
                .child(row_search)
                .child(row_chooser)
                .child(row_spin)
                .child(row_spin_sides)
                .child(row_spin_right)
                .child(row_spin_plus_minus)
                .child(row_text),
        )
        .child(
            div()
                .flex()
                .gap(px(16.))
                .child(row_alert_line)
                .child(row_alert_spin),
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(alert_show)
                .child(alert_hide),
        )
        .into_any_element()
}
