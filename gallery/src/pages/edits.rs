//! edits 页（控件陈列）。

use crate::prelude::*;
use crate::app::Gallery;

/// Edits 页：DCrumbEdit 面包屑 / DKeySequenceEdit 快捷键录制 /
/// DIpv4LineEdit 四段输入（T24）。
pub(crate) fn build_edits_page(
    g: &mut Gallery,
    cx: &gpui_kit::App,
    p: &theme::Palette,
) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    let section = |title: &str, hint: &str| {
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(16.))
                    .text_color(p.text_title().to_hsla())
                    .child(title.to_string()),
            )
            .child(
                div()
                    .max_w(px(760.))
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(p.text_tips().to_hsla())
                    .child(hint.to_string()),
            )
    };
    let caption = |text: String| {
        div()
            .text_size(px(12.))
            .text_color(p.text_tips().to_hsla())
            .child(text)
    };

    // ---- DCrumbEdit：可编辑路径面包屑 --------------------------------------
    let crumb_add = PushButton::new("edits-crumb-add", "追加标签")
        .stretch()
        .on_click({
            let st = g.crumb_state.clone();
            move |_, _, cx| {
                st.update(cx, |s, cx| {
                    let n = s.crumbs().len() + 1;
                    s.append_crumb(format!("标签{n}"));
                    cx.notify();
                });
            }
        });
    let crumb_clear = PushButton::new("edits-crumb-clear", "清空")
        .stretch()
        .on_click({
            let st = g.crumb_state.clone();
            move |_, _, cx| {
                st.update(cx, |s, cx| {
                    s.clear();
                    cx.notify();
                });
            }
        });
    let crumb_edit = CrumbEdit::new("edits-crumb", &g.crumb_state).height(96.);
    let crumb_tag = CrumbEdit::new("edits-crumb-tag", &g.crumb_tag_state).height(66.);

    // ---- DKeySequenceEdit：录制 / 清空 ------------------------------------
    let seq_text = g
        .keyseq_state
        .read(cx)
        .key_sequence()
        .unwrap_or("未设置")
        .to_string();
    let key_clear = PushButton::new("edits-key-clear", "清空")
        .stretch()
        .on_click({
            let st = g.keyseq_state.clone();
            move |_, _, cx| {
                st.update(cx, |s, cx| {
                    s.clear();
                    cx.notify();
                });
            }
        });
    let key_record = PushButton::new("edits-key-record", "录制")
        .stretch()
        .on_click({
            let st = g.keyseq_state.clone();
            move |_, window, cx| widgets::key_sequence_start_recording(&st, window, cx)
        });
    let keyseq = KeySequenceEdit::new("edits-keyseq", &g.keyseq_state);

    // ---- DIpv4LineEdit：四段 + 掩码显示开关 --------------------------------
    let ip_text = g.ipv4_state.read(cx).text();
    let ip_masked = g.ipv4_state.read(cx).is_masked();
    let ip_mask = SwitchButton::new("edits-ipv4-mask")
        .checked(ip_masked)
        .on_change({
            let st = g.ipv4_state.clone();
            move |checked, _, cx| widgets::set_ipv4_masked(&st, *checked, cx)
        });
    let ip_reset = PushButton::new("edits-ipv4-reset", "重置")
        .stretch()
        .on_click({
            let st = g.ipv4_state.clone();
            move |_, _, cx| {
                st.update(cx, |s, cx| {
                    s.set_text("192.168.1.10");
                    cx.notify();
                });
            }
        });
    let ipv4 = Ipv4LineEdit::new("edits-ipv4", &g.ipv4_state);

    let crumb_buttons = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(div().flex().w(px(88.)).child(crumb_add))
        .child(div().flex().w(px(88.)).child(crumb_clear));

    div()
        .id("edits-page")
        .flex_1()
        // 显式高度：gpui 的 scroll 容器在 auto 交叉轴高度下不产生可滚动区域。
        .h_full()
        .w_full()
        .min_h_0()
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .p(px(16.))
                .flex_shrink_0()
                .child(
                    div()
                        .text_size(px(20.))
                        .text_color(p.text_title().to_hsla())
                        .child("Edits"),
                )
                .child(
                    div()
                        .max_w(px(760.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(p.text_tips().to_hsla())
                        .child(
                            "DCrumbEdit：面包屑编辑框（渐变胶囊 + 白字，回车按分隔符拆分，",
                        ),
                )
                .child(section(
                    "DCrumbEdit（面包屑 / 标签）",
                    "标签 = 圆角 6/8 渐变胶囊（12 组渐变、白字、可选 tagColor 圆点）；\
                     回车把缓冲按分隔符拆分追加（按文本去重）；双击标签可再次编辑；\
                     Backspace 先退字符、缓冲空后退标签。",
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(div().w(px(520.)).child(crumb_edit))
                        .child(div().w(px(520.)).child(crumb_tag))
                        .child(crumb_buttons)
                        .child(caption(
                            "标签 = 圆角 6/8 渐变胶囊（12 组渐变、白字、可选 tagColor 圆点）；"
                                .to_string(),
                        )),
                )
                .child(section(
                    "DKeySequenceEdit（快捷键录制）",
                    "未录制时显示「Enter a new shortcut」提示；点击控件或「录制」后按键，\
                     生成 Ctrl+Shift+S 形态的序列（PgUp→PageUp / PgDown→PageDown / \
                     Return→Enter / Meta→Super，最多 4 键）；失焦后保持键标签。",
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(div().w(px(320.)).child(keyseq))
                        .child(caption(format!("当前快捷键：{seq_text}")))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(div().flex().w(px(88.)).child(key_record))
                                .child(div().flex().w(px(88.)).child(key_clear)),
                        ),
                )
                .child(section(
                    "DIpv4LineEdit（四段 IP 输入）",
                    "外层 LineEdit + 内嵌 Button 底 DFrame（内缩 radius/2），四段居中；\
                     段校验 ^(2[0-4]\\d|25[0-5]|[01]?\\d\\d?)?$；方向键跨段、句点/空格跳段、\
                     段尾追加溢出（25+6）自动跳到下一个空段。",
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(div().w(px(320.)).child(ipv4))
                        .child(caption(format!("当前值：{ip_text}")))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(ip_mask)
                                        .child(caption("掩码显示".to_string())),
                                )
                                .child(div().flex().w(px(88.)).child(ip_reset)),
                        ),
                )
                .into_any_element(),
        )
        .into_any_element()
}
