//! colorpicker 页（控件陈列）——取色器族 ColorPicker/Button/Dialog（T22/B4，
//! ExColorPicker 族 / WinUI3 CommunityToolkit ColorPicker）。

use crate::app::Gallery;
use crate::prelude::*;
use gpui_kit::{div, px, IntoElement, Styled};

/// ColorPicker 页：对话框 · 内嵌（属性开关）· 飞层按钮。
///
/// 交互：色域拖拽/点击、第三维与 alpha 渐变滑条、色板点击选中、通道滑条与
/// 数值输入（Enter/失焦提交）、RGB↔HSV 下拉、hex 输入（Enter/失焦提交）、
/// 顶部预览条点击；对话框 Enter=确定 / Esc=取消（还原）；按钮飞层外点关闭。
pub(crate) fn build_colorpicker_page(
    g: &mut Gallery,
    cx: &gpui_kit::App,
    p: &theme::Palette,
) -> gpui_kit::AnyElement {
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

    // ---- demo1：对话框（ExColorPickerDialog 用法对齐 pagecolor.cpp：按钮
    // 打开 + 已确认颜色回显）。
    let h_dialog = g.handle.clone();
    let accept = ColorPickerDialog::new("cp-dialog", &g.cp_dialog)
        .on_accept(move |c, _window, cx| {
            let _ = h_dialog.update(cx, |g, cx| {
                g.cp_last = Some(
                    format!("colorSelected → #{:02X}{:02X}{:02X}{:02X}", c[3], c[0], c[1], c[2])
                        .into(),
                );
                cx.notify();
            });
        });
    let h_cancel = g.handle.clone();
    let accept = accept.on_cancel(move |_window, cx| {
        let _ = h_cancel.update(cx, |g, cx| {
            g.cp_last = Some("rejected → 已还原打开时颜色".into());
            cx.notify();
        });
    });

    // ---- demo2：内嵌取色器 + 属性开关（IsAlphaEnabled 等六开关 + 形状）。
    let h_inline = g.handle.clone();
    let inline = ColorPicker::new("cp-inline", &g.cp_inline).on_color_change(
        move |c, _window, cx| {
            let _ = h_inline.update(cx, |g, cx| {
                g.cp_last = Some(
                    format!("colorChanged → #{:02X}{:02X}{:02X}{:02X}", c[3], c[0], c[1], c[2])
                        .into(),
                );
                cx.notify();
            });
        },
    );

    let h_t = g.handle.clone();
    let mk_toggle = |name: &'static str,
                     id: &'static str,
                     getter: fn(&widgets::ColorPickerState) -> bool,
                     setter: fn(&mut widgets::ColorPickerState, bool)| -> gpui_kit::AnyElement {
        let h = h_t.clone();
        let on = getter(&g.cp_inline.read(cx));
        let sw = SwitchButton::new(id)
            .checked(on)
            .on_change(move |v: &bool, _window, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.cp_inline.update(cx, |p, _| setter(p, *v));
                    cx.notify();
                });
            });
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(p.text_tips().to_hsla())
                    .child(name),
            )
            .child(sw)
            .into_any_element()
    };
    let toggles = vec![
        mk_toggle(
            "IsAlphaEnabled",
            "cp-t-alpha",
            |s| s.alpha_enabled,
            |s, v| s.set_alpha_enabled(v),
        ),
        mk_toggle(
            "IsAlphaSliderVisible",
            "cp-t-asv",
            |s| s.alpha_slider_visible,
            |s, v| s.set_alpha_slider_visible(v),
        ),
        mk_toggle(
            "IsColorSliderVisible",
            "cp-t-csv",
            |s| s.color_slider_visible,
            |s, v| s.set_color_slider_visible(v),
        ),
        mk_toggle(
            "IsColorChannelTextInputVisible",
            "cp-t-cti",
            |s| s.channel_text_input_visible,
            |s, v| s.set_channel_text_input_visible(v),
        ),
        mk_toggle(
            "IsColorSpectrumVisible",
            "cp-t-sv",
            |s| s.spectrum_visible,
            |s, v| s.set_spectrum_visible(v),
        ),
        mk_toggle(
            "IsColorPaletteVisible",
            "cp-t-pv",
            |s| s.palette_visible,
            |s, v| s.set_palette_visible(v),
        ),
    ];

    let h_shape = g.handle.clone();
    let ring = g.cp_inline.read(cx).shape == SpectrumShape::Ring;
    let shape_btn = PushButton::new("cp-shape", if ring { "Ring" } else { "Box" }).on_click(
        move |_, _window, cx| {
            let _ = h_shape.update(cx, |g, cx| {
                g.cp_inline.update(cx, |p, _| {
                    let next = if p.shape == SpectrumShape::Ring {
                        SpectrumShape::Box
                    } else {
                        SpectrumShape::Ring
                    };
                    p.set_shape(next);
                });
                cx.notify();
            });
        },
    );

    // ---- demo3：飞层按钮（ExColorPickerButton）。
    let h_btn = g.handle.clone();
    let button = ColorPickerButton::new("cp-button", &g.cp_button).on_change(
        move |c, _window, cx| {
            let _ = h_btn.update(cx, |g, cx| {
                g.cp_last = Some(
                    format!("selectedColorChanged → #{:02X}{:02X}{:02X}{:02X}", c[3], c[0], c[1], c[2])
                        .into(),
                );
                cx.notify();
            });
        },
    );
    let btn_color = g.cp_button.read(cx).output_color();
    let btn_hex = format!("#{0:02X}{1:02X}{2:02X}{3:02X}", btn_color[3], btn_color[0], btn_color[1], btn_color[2]);

    // 程序化改色按钮（set_color：渲染自动跟随，无回调——T21 口径）。
    let h_set = g.handle.clone();
    let set_btn = PushButton::new("cp-set", "setColor(#0081FF)").on_click(
        move |_, window, cx| {
            let _ = h_set.update(cx, |g, cx| {
                g.cp_inline.update(cx, |p, cx| {
                    p.apply_color([0x00, 0x81, 0xFF, 0xCC], false, window, cx)
                });
                g.cp_last = Some("setColor(#0081FFCC)（程序化，无回调）".into());
                cx.notify();
            });
        },
    );

    let inline_color = g.cp_inline.read(cx).output_color();
    let inline_hex = format!(
        "#{0:02X}{1:02X}{2:02X}{3:02X}",
        inline_color[3], inline_color[0], inline_color[1], inline_color[2]
    );
    let status = g
        .cp_last
        .clone()
        .unwrap_or_else(|| "拖色域/点色板/动滑条观察 colorChanged（初值 #FFB900 · #944E9B）".into());

    div()
        .id("colorpicker-page")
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
                .child("ColorPicker"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("取色器族（ExColorPicker / WinUI3 CommunityToolkit）：顶部棋盘预览条（点击应用）、Segmented_WinUI3 三页签（色域/色板/滑块）经 StackedWidget 滑动切换；色域 = Hue×Saturation 逐像素图（Box/Ring）+ 第三维 V/alpha 渐变滑条（fluent CC_Slider 手柄：内圆 0.55/0.70/0.40 spring）；色板 = Fluent 48 标准色（选中 Highlight 环）；滑块页 = RGB/HSV 下拉 + hex 输入 + 4 通道渐变滑条与数值输入（Enter/失焦提交）。"),
        )
        .child(section(
            "ColorPickerDialog · 编辑颜色（Enter=确定 / Esc=取消还原）",
            vec![cell(accept.into_any_element(), "#0078D4 · on_accept/on_cancel")],
            p,
        ))
        .child(section(
            "内嵌 ColorPicker · 属性开关 + 形状 + 程序化 setColor",
            vec![
                cell(inline.into_any_element(), format!("当前 #{}", inline_hex).as_str()),
                cell(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .children(toggles)
                        .into_any_element(),
                    "六面板可见性开关",
                ),
                cell(shape_btn.into_any_element(), "Box/Ring 切换"),
                cell(set_btn.into_any_element(), "程序化改色"),
            ],
            p,
        ))
        .child(section(
            "ColorPickerButton · 飞层（锚点上方 8px，外点关闭，Esc 还原）",
            vec![
                cell(button.into_any_element(), "68×32 · swatch+chevron"),
                cell(
                    div()
                        .text_size(px(11.))
                        .text_color(p.text_tips().to_hsla())
                        .child(format!("选中 {}", btn_hex))
                        .into_any_element(),
                    "selectedColorChanged",
                ),
            ],
            p,
        ))
        .child(
            div()
                .text_size(px(12.))
                .text_color(p.text_tips().to_hsla())
                .child(status),
        )
        .into_any_element()
}
