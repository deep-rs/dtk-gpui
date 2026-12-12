//! tooltip 页（控件陈列）。

use crate::prelude::*;
use crate::app::Gallery;

/// ToolTip 页：DToolTip 提示 + DArrowRectangle 四向/圆角箭头（T20）。
///
/// 对照 Qt collections 的 ToolTip 页（golden/06-ToolTip.png）：
/// - DToolTip 区：两个「悬停显示ToolTip」按钮（DTK 文档：约 2s 延迟出现）
///   + 一条常显提示（截图可见）；
/// - DArrowRectangle 区：四向默认箭头（Top 12×8 / Left 16×16）+ 圆角箭头
///   `深度音乐`（radius 8）+ `图标列表` 大卡片（radius 8，圆角箭头 Bottom）。
///   箭头放在 Base 底色的「舞台」上，与 collections 的白色内容区一致，
///   body 的 Window 底色（#F8F8F8/#252525）才看得见。
pub(crate) fn build_tooltip_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, relative, IntoElement, Styled};

    let caption = |text: &str| label_caption(text, p);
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
                    .max_w(px(740.))
                    .text_size(px(12.))
                    .line_height(relative(1.4))
                    .text_color(p.text_tips().to_hsla())
                    .child(hint.to_string()),
            )
    };
    let stage = || div().rounded(px(8.)).bg(p.base().to_hsla()).p(px(10.));

    // ---- DToolTip：悬停 2s 显示 + 常显样例 --------------------------------
    let hover_btn = |id: &'static str, target_id: &'static str, label: &'static str, text: &'static str, g: &Gallery| {
        widgets::HoverToolTip::new(
            id,
            widgets::PushButton::new(target_id, label),
            g.tooltip_state.clone(),
            text,
        )
        .target_height(36.0)
    };
    let tip_row = div()
        .flex()
        .items_start()
        .gap(px(24.))
        .child(hover_btn("tooltip-hover-1", "tooltip-target-1", "悬停显示ToolTip", "返回上一级", g))
        .child(hover_btn("tooltip-hover-2", "tooltip-target-2", "悬停显示ToolTip", "点击搜索或输入地址", g))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(stage().child(widgets::ToolTip::new("这是常显的 DToolTip 提示文本 ToolTip")))
                .child(caption("提示框 · 16px · 次要文字色 60% · 宽 = 文本+6、高 = 行高+4")),
        );

    // ---- DArrowRectangle：四向默认箭头 -----------------------------------
    let arrow_cell = |id: &'static str, dir: widgets::ArrowDirection, name: &'static str| {
        let text = match dir {
            widgets::ArrowDirection::Left => "Left 16×16",
            widgets::ArrowDirection::Right => "Right 16×16",
            widgets::ArrowDirection::Top => "Top 12×8",
            widgets::ArrowDirection::Bottom => "Bottom 12×8",
        };
        let content = div()
            .w(px(88.))
            .h(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.))
            .text_color(p.text().to_hsla())
            .child(text);
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.))
            .child(
                widgets::ArrowRectangle::new(id, dir, widgets::ArrowSpec::for_direction(dir))
                    .content(content),
            )
            .child(caption(name))
    };
    let arrow_row = div()
        .flex()
        .items_start()
        .gap(px(28.))
        .child(arrow_cell("arrow-dir-left", widgets::ArrowDirection::Left, "ArrowLeft"))
        .child(arrow_cell("arrow-dir-right", widgets::ArrowDirection::Right, "ArrowRight"))
        .child(arrow_cell("arrow-dir-top", widgets::ArrowDirection::Top, "ArrowTop"))
        .child(arrow_cell("arrow-dir-bottom", widgets::ArrowDirection::Bottom, "ArrowBottom"));

    // ---- 圆角箭头：深度音乐（radius 8） ----------------------------------
    let music = widgets::ArrowRectangle::new(
        "arrow-music",
        widgets::ArrowDirection::Bottom,
        widgets::ArrowSpec::for_direction(widgets::ArrowDirection::Bottom)
            .with_rounded_arrow(true)
            .with_radius(8.0),
    )
    .content(
        div()
            .w(px(90.))
            .h(px(40.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(14.))
            .text_color(p.text().to_hsla())
            .child("深度音乐"),
    );

    // ---- 图标列表大卡片（300×300，圆角箭头） ------------------------------
    // collections：标题高 46/20px、DHorizontalLine、四行 64 高（图标 36、
    // 标题 14、容量 12、3px 进度条、行尾圆环）。
    let bar = |ratio: f32| {
        div()
            .h(px(3.))
            .w_full()
            .rounded_full()
            .bg(p.obvious_background().to_hsla())
            .child(
                div()
                    .h_full()
                    .w(relative(ratio))
                    .rounded_full()
                    .bg(p.highlight().to_hsla()),
            )
    };
    let disk_row = |icon: &'static str, name: &'static str, used: f32| {
        div()
            .h(px(62.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(DtkIcon::from_theme(icon).size(px(36.)))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(p.text().to_hsla())
                            .child(name),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.text_tips().to_hsla())
                            .child("23/48G"),
                    )
                    .child(bar(used)),
            )
            .child(
                div()
                    .size(px(16.))
                    .rounded_full()
                    .border_1()
                    .border_color(p.text_tips().to_hsla()),
            )
    };
    let card_content = div()
        .w(px(300.))
        .h(px(300.))
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(44.))
                .px(px(20.))
                .flex()
                .items_center()
                .child(
                    div()
                        .text_size(px(20.))
                        .text_color(p.text().to_hsla())
                        .child("图标列表"),
                ),
        )
        .child(HorizontalLine::new("arrow-card-line"))
        .child(disk_row("drive-harddisk", "我的磁盘", 0.6))
        .child(disk_row("drive-harddisk-deepin", "文档", 0.45))
        .child(disk_row("drive-removable-media", "可移动磁盘", 0.3))
        .child(disk_row("media-optical", "SD卡", 0.12));
    let card = widgets::ArrowRectangle::new(
        "arrow-card",
        widgets::ArrowDirection::Bottom,
        widgets::ArrowSpec::for_direction(widgets::ArrowDirection::Bottom)
            .with_rounded_arrow(true)
            .with_radius(8.0),
    )
    .content(card_content);

    // 外层滚动容器 + 内层列（flex_shrink_0 保证内容不被压缩，滚动才成立）。
    div()
        .id("tooltip-page")
        .flex_1()
        // 显式高度：gpui 的 scroll 容器在 auto 交叉轴高度下不产生可滚动区域。
        // 值 = 窗口 760 − 标题栏 34（gallery 窗口固定 1000×760）。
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
                        .child("ToolTip"),
                )
        .child(
            div()
                .max_w(px(760.))
                .text_size(px(13.))
                .line_height(relative(1.4))
                .text_color(p.text_tips().to_hsla())
                .child("DToolTip：应用字体 16px、次要文字色 60%、宽 = 文本宽 + 6、高 = 行高 + 4，圆角 8/6、1px 半透明黑描边、平台阴影，约 2s 延迟出现。DArrowRectangle：四向尖角弹出框，圆角 3、箭头 12×8/16×16、圆角箭头 40×24、1px 描边、阴影模糊 20 偏移 (0,5)。"),
        )
        .child(section("DToolTip", "悬停按钮 2s 后出现提示（与 collections 的 setToolTip 行为一致）；右侧为常显样例。"))
        .child(tip_row)
        .child(section("DArrowRectangle · 四向箭头", "默认规格：radius 3、margin 5、Top/Bottom 箭头 12×8、Left/Right 16×16。"))
        .child(stage().child(arrow_row))
        .child(section("DArrowRectangle · 圆角箭头（setRadiusArrowStyleEnable + setRadius(8)）", "箭头 40×24、三段贝塞尔圆角；对应 collections 的「深度音乐」与「图标列表」卡片。"))
        .child(
            stage().child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(48.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(music)
                            .child(caption("深度音乐（90×40 内容）")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(card)
                            .child(caption("图标列表（300×300 内容）")),
                    ),
            ),
        )
        )
        .into_any_element()
}
