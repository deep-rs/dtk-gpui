//! sizemode 页（控件陈列）。

use crate::prelude::*;
use crate::app::Gallery;
use widgets::a11y;

/// Qt collections 对应页的占位（控件本体 T10+ 接入）。
/// SizeMode 页：`DSizeModeHelper` 全表、紧凑/普通实时切换与 HiDPI 取整。
pub(crate) fn build_sizemode_page(
    g: &mut Gallery,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
    p: &theme::Palette,
) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};
    use theme::SizeMode;
    use widgets::sizemode as sm;

    let mode = cx.dtk_theme().size_mode();
    let compact = mode == SizeMode::Compact;
    let device_scale = f64::from(window.scale_factor());
    let (c_mode, n_mode) = (SizeMode::Compact, SizeMode::Normal);

    // ---- 数字格式化（整值不带小数点）
    let num = |v: f64| -> String {
        if (v - v.round()).abs() < 1e-9 { format!("{v:.0}") } else { format!("{v}") }
    };
    let size2 = |w: f64, h: f64| -> String { format!("{}×{}", num(w), num(h)) };
    let slash2 = |a: f64, b: f64| -> String { format!("{}/{}", num(a), num(b)) };
    let wh = |t: (f64, f64)| size2(t.0, t.1);
    let shadow = |m: SizeMode| -> String {
        format!(
            "{}/{}/{}",
            num(sm::floating_widget_shadow_radius(m)),
            num(sm::floating_widget_shadow_offset_y(m)),
            num(sm::floating_widget_shadow_margins(m))
        )
    };

    let switcher = ButtonBox::new(
        "sizemode-switch",
        vec![
            ButtonBoxButton::with_label("sizemode-normal", "普通"),
            ButtonBoxButton::with_label("sizemode-compact", "紧凑"),
        ],
    )
    .selected(if compact { 1 } else { 0 })
    .on_change({
        let h = g.handle.clone();
        move |idx, window, cx| {
            let mode = if *idx == 1 { SizeMode::Compact } else { SizeMode::Normal };
            DtkTheme::set_size_mode(cx, mode);
            window.refresh();
            let _ = h.update(cx, |_, cx| cx.notify());
        }
    });

    // ---- 样例行的当前尺寸标注（与右侧 sizeHint 表同源）
    let button_h = sm::push_button_height(mode, sm::APP_FONT_LINE_HEIGHT);
    let icon_side = sm::icon_button_size(mode, 16.0);
    let switch_wh = wh(sm::switch_button_size(mode));
    let progress_h = sm::progress_bar_height(mode, true);
    let edit_h = sm::line_edit_height(mode, sm::APP_FONT_LINE_HEIGHT);

    // ---- 左表：随模式切换的 PM 指标（T59 探针逐项复核）
    let rows_variant: Vec<(&str, String, String)> = vec![
        (
            "PM_FrameRadius / LayoutMargin",
            num(sm::frame_radius(c_mode)),
            num(sm::frame_radius(n_mode)),
        ),
        (
            "PM_Layout H/V Spacing",
            num(sm::layout_spacing(c_mode)),
            num(sm::layout_spacing(n_mode)),
        ),
        (
            "PM_ButtonMinimizedSize（最小高）",
            num(sm::button_minimized_size(c_mode)),
            num(sm::button_minimized_size(n_mode)),
        ),
        (
            "PM_SwitchButtonHandle（宽×高）",
            wh(sm::switch_button_handle_size(c_mode)),
            wh(sm::switch_button_handle_size(n_mode)),
        ),
        (
            "Switch 轨道（宽×高）",
            wh(sm::switch_button_groove_size(c_mode)),
            wh(sm::switch_button_groove_size(n_mode)),
        ),
        (
            "FloatingWidgetShadow（R/O/M）",
            shadow(c_mode),
            shadow(n_mode),
        ),
        (
            "PM_SliderLength（柄长）",
            num(sm::slider_length(c_mode)),
            num(sm::slider_length(n_mode)),
        ),
        (
            "PM_SliderControlThickness（柄厚）",
            num(sm::slider_control_thickness(c_mode)),
            num(sm::slider_control_thickness(n_mode)),
        ),
        (
            "PM_MenuButtonIndicator",
            num(sm::menu_button_indicator(c_mode)),
            num(sm::menu_button_indicator(n_mode)),
        ),
        (
            "PM_TabBarTabH/VSpace",
            num(sm::tab_bar_h_space(c_mode)),
            num(sm::tab_bar_h_space(n_mode)),
        ),
        (
            "DLineEdit icon / sideBtn",
            slash2(
                sm::line_edit_icon_size(c_mode),
                sm::line_edit_side_button_width(c_mode),
            ),
            slash2(
                sm::line_edit_icon_size(n_mode),
                sm::line_edit_side_button_width(n_mode),
            ),
        ),
        (
            "DTitlebar height / icon",
            slash2(sm::titlebar_height(c_mode), sm::titlebar_icon_size(c_mode)),
            slash2(sm::titlebar_height(n_mode), sm::titlebar_icon_size(n_mode)),
        ),
        (
            "DDialog 按钮竖线高",
            num(sm::dialog_button_line_height(c_mode)),
            num(sm::dialog_button_line_height(n_mode)),
        ),
        (
            "DKeyLabel minHeight",
            num(sm::key_label_min_height(c_mode)),
            num(sm::key_label_min_height(n_mode)),
        ),
        (
            "DFloatingMessage icon / close",
            slash2(
                sm::message_icon_size(c_mode),
                sm::message_close_size(c_mode),
            ),
            slash2(
                sm::message_icon_size(n_mode),
                sm::message_close_size(n_mode),
            ),
        ),
        (
            "DToolTip 圆角（=FrameRadius）",
            num(sm::tooltip_frame_radius(c_mode)),
            num(sm::tooltip_frame_radius(n_mode)),
        ),
    ];

    // ---- 右表：控件 sizeHint 实测（t59_sizemode 探针，DTK 6.7.47 + 12pt 字体）
    let rows_widget: Vec<(&str, String, String)> = vec![
        ("按钮 \"OK\"", "48×28".into(), "52×36".into()),
        ("DIconButton（icon 16）", "28×28".into(), "36×36".into()),
        ("DLineEdit（text）", "152×30".into(), "152×36".into()),
        ("DSwitchButton", "48×28".into(), "58×32".into()),
        ("进度条（200 宽）", "200×36".into(), "200×40".into()),
        ("DSpinBox", "129×34".into(), "141×40".into()),
        ("DSlider（200 宽）", "200×28".into(), "200×32".into()),
        ("DTitlebar", "118×40".into(), "144×50".into()),
        ("DTabBar（2 标签）", "217×28".into(), "237×36".into()),
        ("DMenu（长项）", "180×114".into(), "188×114".into()),
    ];

    // ---- 表格构建：三列（指标 / 紧凑 / 普通），当前模式列整列高亮。
    let build_table = |title: &'static str, name_w: f32, rows: &[(&str, String, String)]| {
        let tips = p.text_tips().to_hsla();
        let accent = p.highlight().to_hsla();
        let head = div()
            .flex()
            .flex_row()
            .items_center()
            .h(px(26.))
            .border_b_1()
            .border_color(p.frame_border().to_hsla())
            .text_size(px(12.))
            .child(
                div()
                    .w(px(name_w))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(p.text().to_hsla())
                    .child(title),
            )
            .child(div().w(px(80.)).text_color(if compact { accent } else { tips }).child("紧凑"))
            .child(div().w(px(80.)).text_color(if compact { tips } else { accent }).child("普通"));
        let body = rows.iter().map(move |(name, compact_v, normal_v)| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .h(px(20.))
                .border_b_1()
                .border_color(p.frame_border().to_hsla())
                .text_size(px(12.))
                .text_color(p.text().to_hsla())
                .child(div().w(px(name_w)).child((*name).to_string()))
                .child(
                    div()
                        .w(px(80.))
                        .when(compact, |d| d.text_color(accent))
                        .child(compact_v.clone()),
                )
                .child(
                    div()
                        .w(px(80.))
                        .when(!compact, |d| d.text_color(accent))
                        .child(normal_v.clone()),
                )
        });
        div().flex().flex_col().child(head).children(body).into_any_element()
    };
    let tables = div()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(16.))
        .child(div().w(px(384.)).child(build_table("PM 指标（随模式切换）", 224., &rows_variant)))
        .child(div().w(px(340.)).child(build_table("控件 sizeHint", 180., &rows_widget)));

    let constants = div()
        .w(px(724.))
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(p.text_tips().to_hsla())
        .child(
            "固定值（与模式无关）：TopLevelWindowRadius 18、ContentsMargins/Spacing 10、\
             FocusBorder 2、FrameMargins 1、Shadow 0/0/1、Indicator 16、TickmarkOffset 14、\
             ScrollBarSliderMin 36、LineEditIcon 20（+3）、Small/Button/ListView·Large/\
             IconView/ToolBar icon 14/16/24/32/16、ButtonMargin 8、MenuBar 6/10/6、\
             MenuHMargin 0 / MenuVMargin 8、TabBarBase 1 / Overlap 0、ToolTip 300。",
        );

    let noop = |_: &gpui_kit::ClickEvent, _: &mut gpui_kit::Window, _: &mut gpui_kit::App| {};
    let caption = move |text: String| {
        div()
            .mt(px(3.))
            .text_size(px(11.))
            .text_color(p.text_tips().to_hsla())
            .child(text)
    };
    let samples = div()
        .flex()
        .flex_row()
        .items_end()
        .gap(px(18.))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(PushButton::new("sm-push", "DTK 按钮").on_click(noop))
                .child(caption(format!("{} 高", num(button_h)))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(
                    IconButton::new("sm-icon", DtkIcon::from_theme("search"))
                        .flat(false)
                        .circle(false),
                )
                .child(caption(size2(icon_side, icon_side))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(SwitchButton::new("sm-switch").checked(true))
                .child(caption(switch_wh)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(ProgressBar::new("sm-progress").value(45.).format("45%").width(200.))
                .child(caption(format!("{} 高", num(progress_h)))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(div().w(px(220.)).child(widgets::line_edit_with(
                    &g.line_state,
                    "sizemode-line",
                    a11y::label(a11y::KEY_INPUT_TEXT),
                    window,
                    cx,
                )))
                .child(caption(format!("{} 高", num(edit_h)))),
        );

    let hidpi_text = format!(
        "device_scale = {device_scale:.2}x；1px 分隔线 → {} 设备像素（对齐 {:.3} 逻辑 px）；\
         16px DCI 图标 → {} px 位图（层比例 ceil(dpr) = {}）",
        sm::device_pixels(1.0, device_scale),
        sm::snap_to_device(1.0, device_scale),
        sm::icon_pixel_size(16.0, device_scale),
        sm::icon_layer_ratio(device_scale)
    );

    let mode_text = if compact { "紧凑" } else { "普通" };
    let note = div()
        .w(px(748.))
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(p.text_tips().to_hsla())
        .child(format!(
            "当前 {mode_text}模式：切换后全局生效（圆角/按钮/输入框/开关/滑条/标签条/对话框/\
             消息/标题栏/输入框图标等按 DSizeModeHelper::element 取值）。T59 探针复核：\
             PM_ButtonMinimizedSize 24/36 只是最小高，实际按钮 28/36、输入框 30/36。"
        ))
        .child(div().mt(px(2.)).child(hidpi_text));

    div()
        .id("sizemode-page")
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(20.))
        .h_full()
        .overflow_y_scroll()
        .child(
            div()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("SizeMode"),
        )
        .child(note)
        .child(samples)
        .child(switcher)
        .child(tables)
        .child(constants)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Menu 页（T30）
// ---------------------------------------------------------------------------
