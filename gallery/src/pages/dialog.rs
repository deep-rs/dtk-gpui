//! dialog 页（控件陈列）。

use crate::prelude::*;
use crate::app::Gallery;
use widgets::a11y;

/// T26 许可演示数据（与 oracle 相同的三组件；正文为节选，便于滚动演示）。
pub(crate) fn demo_license_info() -> LicenseInfo {
    LicenseInfo::parse(
        r#"[
            {"name":"dtkwidget","version":"6.7.47","copyright":"Copyright (C) 2015-2026 UnionTech Software Technology Co., Ltd.","license":"LGPL-3.0-or-later"},
            {"name":"dtkcore","version":"6.7.47","copyright":"Copyright (C) 2015-2026 UnionTech Software Technology Co., Ltd.","license":"LGPL-3.0-or-later"},
            {"name":"Qt","version":"6.8.3","copyright":"Copyright (C) 2016 The Qt Company Ltd.","license":"LGPL-3.0-only"}
        ]"#,
    )
    .expect("static license json")
}

/// 与 `demo_license_info` 同序的许可正文（真实 DTK 从
/// `/usr/share/spdx-license/<license>.txt` 读取，demo 用内嵌节选）。
pub(crate) fn demo_license_texts() -> Vec<SharedString> {
    let lgpl = "GNU LESSER GENERAL PUBLIC LICENSE\nVersion 3, 29 June 2007\n\nCopyright (C) 2007 Free Software Foundation, Inc.\nEveryone is permitted to copy and distribute verbatim copies of this license document, but changing it is not allowed.\n\nThis version of the GNU Lesser General Public License incorporates the terms and conditions of version 3 of the GNU General Public License, supplemented by the additional permissions listed below.\n\n0. Additional Definitions.\n\nAs used herein, \"this License\" refers to version 3 of the GNU Lesser General Public License, and the \"GNU GPL\" refers to version 3 of the GNU General Public License.\n\n\"The Library\" refers to a covered work governed by this License, other than an Application or a Combined Work as defined below.";
    vec![
        SharedString::from(lgpl),
        SharedString::from(lgpl),
        SharedString::from(
            "GNU LESSER GENERAL PUBLIC LICENSE\nVersion 3, 29 June 2007\n\nCopyright (C) 2007 Free Software Foundation, Inc.\nEveryone is permitted to copy and distribute verbatim copies of this license document, but changing it is not allowed.\n\nThis version of the GNU Lesser General Public License incorporates the terms and conditions of version 3 of the GNU General Public License.",
        ),
    ]
}

/// Dialog 页：DDialog（图标/内容/三按钮类型）+ DInputDialog（T14）+
/// DAboutDialog / DLicenseDialog（T26）。
pub(crate) fn build_dialog_page(
    g: &Gallery,
    window: &mut gpui_kit::Window,
    cx: &gpui_kit::App,
    p: &theme::Palette,
) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    let card = |caption: &str, dialog: gpui_kit::AnyElement, p: &theme::Palette| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            // 对话窗口在真实 DTK 中是带模糊/阴影的独立顶窗（M4）；此处用 10% 墨色
            // 背板把 Window 底色的卡面衬出来，便于逐项对照。
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(12.))
                    .bg(p.obvious_background().to_hsla())
                    .child(dialog),
            )
            .child(label_caption(caption, p))
    };

    let restore = Dialog::new("dialog-restore")
        .icon(DtkIcon::from_theme("dialog-warning"))
        .title("还原当前系统需要管理员权限")
        .content_gap(10.0)
        .content(widgets::password_edit_with(
            &g.password_state,
            &g.password_echo,
            "dialog-password",
            a11y::label(a11y::KEY_INPUT_PASSWORD),
            window,
            cx,
        ))
        .button(DialogButton::new("dialog-restore-cancel", "取消"))
        .button(DialogButton::recommend("dialog-restore-ok", "授权").default_button())
        .into_any_element();

    let input = InputDialog::new("dialog-input", g.line_state.clone())
        .title("重命名")
        .message("请输入新的名称：")
        .into_any_element();

    let kinds = Dialog::new("dialog-kinds")
        .title("按钮类型 · Normal / Warning / Recommend")
        .button(DialogButton::new("dialog-kind-normal", "普通"))
        .button(DialogButton::warning("dialog-kind-warning", "警告"))
        .button(DialogButton::recommend("dialog-kind-recommend", "推荐").default_button())
        .into_any_element();

    // ---- T10：MessageBox（QMessageBox + DStyle）——标准按钮组合 + 图标级别。
    // 交互：点击任一标准按钮记录到 msgbox_last（交互冒烟）。
    let h_mb = g.handle.clone();
    let mb_save = MessageBox::new("mb-save")
        .icon(MessageBoxIcon::Question)
        .title("提示")
        .text("是否保存当前文档？")
        .informative_text("关闭后将丢失未保存的修改。")
        .width(273.0)
        .buttons(StandardButtons::OK | StandardButtons::CANCEL)
        .default_button(StandardButton::Ok)
        .on_click(move |button, _, _window, cx| {
            let _ = h_mb.update(cx, |g, cx| {
                g.msgbox_last = Some(button.text_key().to_string().into());
                cx.notify();
            });
        })
        .into_any_element();

    let h_mb2 = g.handle.clone();
    let mb_overwrite = MessageBox::new("mb-overwrite")
        .icon(MessageBoxIcon::Warning)
        .title("警告")
        .text("检测到同名文件，是否覆盖？")
        .width(273.0)
        .buttons(StandardButtons::YES | StandardButtons::NO | StandardButtons::CANCEL)
        .on_click(move |button, _, _window, cx| {
            let _ = h_mb2.update(cx, |g, cx| {
                g.msgbox_last = Some(button.text_key().to_string().into());
                cx.notify();
            });
        })
        .into_any_element();

    let mb_fail = MessageBox::new("mb-fail")
        .icon(MessageBoxIcon::Critical)
        .title("错误")
        .text("无法连接到服务器。")
        .width(302.0)
        .buttons(StandardButtons::ABORT | StandardButtons::RETRY | StandardButtons::IGNORE)
        .into_any_element();

    let mb_done = MessageBox::new("mb-done")
        .icon(MessageBoxIcon::Information)
        .title("信息")
        .text("操作已完成。")
        .buttons(StandardButtons::OK)
        .into_any_element();

    let mb_noicon = MessageBox::new("mb-noicon")
        .text("没有图标的消息框。")
        .buttons(StandardButtons::OK | StandardButtons::CANCEL)
        .into_any_element();

    let msgbox_status = g.msgbox_last.clone().map(|key| {
        format!(
            "上次点击：{}（{}）",
            widgets::i18n::t(&key),
            key
        )
    });

    // ---- T15：ContentDialog（ExWidgets ExContentDialog → WinUI 3）——自定义
    // 内容区 + 默认按钮 accent。交互：结果记录到 content_dlg_last。
    let (h_cd, h_cd_esc) = (g.handle.clone(), g.handle.clone());
    let cd_confirm = ContentDialog::new("cd-confirm")
        .title("删除项目")
        .content_text("此操作不可撤销，确定要删除所选的 3 个项目吗？")
        .secondary_button("取消")
        .primary_button("删除")
        .default_button(ContentDialogButton::Primary)
        .on_click(move |result, _, _window, cx| {
            let _ = h_cd.update(cx, |g, cx| {
                g.content_dlg_last = Some(format!("ContentDialog 结果 = {result:?}").into());
                cx.notify();
            });
        })
        .on_escape(move |_window, cx| {
            let _ = h_cd_esc.update(cx, |g, cx| {
                // keyPressEvent Key_Escape：result None + reject。
                g.content_dlg_last = Some("ContentDialog ESC → 关闭".into());
                cx.notify();
            });
        })
        .into_any_element();

    // 自定义内容区（setContentWidget）：说明行 + 输入框（独立 InputState——
    // T6 教训：一态一可见编辑器）。
    let (h_cd2, h_cd2_esc) = (g.handle.clone(), g.handle.clone());
    let cd_widget = ContentDialog::new("cd-widget")
        .title("发布新版本")
        .content_widget(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(gpui_kit::relative(1.5))
                        .text_color(p.window_text().to_hsla())
                        .child("版本说明将展示在更新日志中，留空则使用默认文案。"),
                )
                .child(widgets::line_edit_with(
                    &g.cd_input_state,
                    "cd-widget-input",
                    a11y::label(a11y::KEY_INPUT_TEXT),
                    window,
                    cx,
                )),
        )
        .secondary_button("取消")
        .primary_button("发布")
        .on_click(move |result, _, _window, cx| {
            let _ = h_cd2.update(cx, |g, cx| {
                g.content_dlg_last = Some(format!("ContentDialog 结果 = {result:?}").into());
                cx.notify();
            });
        })
        .on_escape(move |_window, cx| {
            let _ = h_cd2_esc.update(cx, |g, cx| {
                g.content_dlg_last = Some("ContentDialog ESC → 关闭".into());
                cx.notify();
            });
        })
        .into_any_element();

    // 默认按钮落点变体：accent 落在 Close（suggest 形态），主按钮禁用。
    let cd_disabled = ContentDialog::new("cd-disabled")
        .title("清理缓存")
        .content_text("共发现 1.2 GB 可清理缓存。")
        .close_button("关闭")
        .secondary_button("仅本次")
        .primary_button("全部清理")
        .primary_enabled(false)
        .default_button(ContentDialogButton::Close)
        .into_any_element();

    let content_status = g.content_dlg_last.clone();

    // ---- T26：DAboutDialog（关于）——关闭后显示重开按钮
    let about_demo = if g.about_open {
        let h = g.handle.clone();
        AboutDialog::new("demo-about")
            .title("关于深度终端")
            .product_icon(DtkIcon::from_theme("terminal").size(px(128.)))
            .product_name("深度终端")
            .version("6.0.19")
            .description(
                "深度终端是深度科技为深度操作系统量身打造的终端模拟器，\
                 支持分屏、远程管理、自定义主题等特性。",
            )
            .website_name("深度科技")
            .website_link("https://www.deepin.org/")
            .license("本程序遵循 GPL-3.0-or-later 授权协议发布。")
            .on_close(move |_, _, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.about_open = false;
                    cx.notify();
                });
            })
            .into_any_element()
    } else {
        let h = g.handle.clone();
        PushButton::new("about-reopen", "重新打开 DAboutDialog")
            .on_click(move |_, _, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.about_open = true;
                    cx.notify();
                });
            })
            .into_any_element()
    };

    // ---- T26 变体：Features 链接 + 红点 + setLicenseEnabled 致谢链接
    let about_variant = AboutDialog::new("demo-about-variant")
        .scale(0.75)
        .title("关于深度音乐")
        .product_icon(DtkIcon::from_theme("music").size(px(96.)))
        .product_name("深度音乐")
        .version("6.0.1")
        .description("演示 Features 链接 / 红点，以及 setLicenseEnabled 后致谢文本中的开源软件链接。")
        .website_name("深度科技")
        .website_link("https://www.deepin.org/")
        .feature("新特性")
        .feature_dot(true)
        .acknowledgement_link(true)
        .license("GPL-3.0-or-later 授权协议")
        .into_any_element();

    // ---- T26：DLicenseDialog（许可）——列表/详情页由 Gallery 状态驱动
    let license_demo = if g.license_open {
        let page = if g.license_detail {
            LicensePage::Detail(g.license_selected)
        } else {
            LicensePage::List
        };
        let h_select = g.handle.clone();
        let h_back = g.handle.clone();
        let h_close = g.handle.clone();
        LicenseDialog::new("demo-license")
            .scale(0.8)
            .components(g.license_info.components().to_vec())
            .texts(g.license_texts.clone())
            .page(page)
            .on_select(move |index, _, cx| {
                let index = *index;
                let _ = h_select.update(cx, |g, cx| {
                    g.license_detail = true;
                    g.license_selected = index;
                    cx.notify();
                });
            })
            .on_back(move |_, _, cx| {
                let _ = h_back.update(cx, |g, cx| {
                    g.license_detail = false;
                    cx.notify();
                });
            })
            .on_close(move |_, _, cx| {
                let _ = h_close.update(cx, |g, cx| {
                    // DLicenseDialog::hideEvent：关闭/隐藏时复位到列表页。
                    g.license_open = false;
                    g.license_detail = false;
                    cx.notify();
                });
            })
            .into_any_element()
    } else {
        let h = g.handle.clone();
        PushButton::new("license-reopen", "重新打开 DLicenseDialog")
            .on_click(move |_, _, cx| {
                let _ = h.update(cx, |g, cx| {
                    g.license_open = true;
                    cx.notify();
                });
            })
            .into_any_element()
    };

    div()
        .id("dialog-page")
        // gpui 滚动容器在 auto 高度下不产生可滚动区域（flex_1 也不行），
        // 显式高度 = 窗口 760 − 标题栏 34 − 上边框 1（与 sidebar 一致）。
        .h_full()
        .flex_1()
        .min_w(px(0.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(16.))
        .overflow_y_scroll()
        .child(
            div()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("Dialog"),
        )
        .when_some(msgbox_status, |d, status| {
            d.child(
                div()
                    .text_size(px(13.))
                    .text_color(p.text_title().to_hsla())
                    .child(status),
            )
        })
        .when_some(content_status, |d, status| {
            d.child(
                div()
                    .text_size(px(13.))
                    .text_color(p.text_title().to_hsla())
                    .child(status),
            )
        })
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(
                    "DDialog：宽 380、标题栏 50（紧凑 40）+ 关闭钮（50 热区 / 12 图标）、\
                     标题 18px α.9 / 正文 16px α.7、按钮等分（间隙 13 = 5+3+5）。\
                     DInputDialog：+10px 间距 + DLineEdit + 取消/确定。\
                     MessageBox：无标题栏（标题走 WM）、图标 32、文本 16px 左对齐、\
                     按钮居中自适应宽 + 5px 间隙 + ✓/× 字形（KdeLayout 角色序）。\
                     ContentDialog：WinUI 3 风、卡面 8 圆角 16 内距、双区底色（内容区 Base / \
                     按钮带 Window）、按钮 [关闭][次][主] 居中 min 120×36、默认按钮 = accent。\
                     DAboutDialog：540×290、左列产品区 200 / 右列信息 300（可滚动）。\
                     DLicenseDialog：900×800、标题栏 50 + 5px 间距、行高 40、详情边距 20。",
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.))
                .child(card(
                    "DDialog · 图标 / 内容 / 取消 + 授权（Recommend）",
                    restore,
                    p,
                ))
                .child(card("DInputDialog · 重命名", input, p))
                .child(card(
                    "MessageBox · Question + OK/Cancel（✓/× 字形、居中自适应宽、左对齐文本）",
                    mb_save,
                    p,
                ))
                .child(card(
                    "MessageBox · Warning + Yes/No/Cancel（KdeLayout 角色序）",
                    mb_overwrite,
                    p,
                ))
                .child(card(
                    "MessageBox · Critical + Abort/Retry/Ignore（→ Retry,Ignore,Abort）",
                    mb_fail,
                    p,
                ))
                .child(card("MessageBox · Information + OK（单钮居中）", mb_done, p))
                .child(card("MessageBox · NoIcon（无图标缩进 20）", mb_noicon, p))
                .child(card(
                    "ContentDialog · 文本内容 + 三按钮（默认按钮 accent、结果冒烟）",
                    cd_confirm,
                    p,
                ))
                .child(card(
                    "ContentDialog · 自定义内容区（setContentWidget：说明行 + 输入框）",
                    cd_widget,
                    p,
                ))
                .child(card(
                    "ContentDialog · 主按钮禁用 + 默认按钮落 Close（accent 变体）",
                    cd_disabled,
                    p,
                ))
                .child(card(
                    "DDialog · Normal / Warning / Recommend",
                    kinds,
                    p,
                ))
                .child(card(
                    "DAboutDialog · 540×290（标题 / 左产品区 / 右可滚动信息列）",
                    about_demo,
                    p,
                ))
                .child(card(
                    "DAboutDialog 变体 · Features 链接 + 红点 / setLicenseEnabled 致谢链接（0.75 预览）",
                    about_variant,
                    p,
                ))
                .child(card(
                    "DLicenseDialog · 900×800（gallery 预览 0.8；列表 → 详情 / 返回）",
                    license_demo,
                    p,
                )),
        )
        .into_any_element()
}
