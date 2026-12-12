//! calendar 页（控件陈列）——CalendarWidget（T14/A11）。

use crate::app::Gallery;
use crate::prelude::*;

/// Calendar 页：今日主日历（键盘+点选）/ 范围钳制 / 周日首列+预设选中。
///
/// 真值：导航条 Base 底 58（margins 9、[prev 36×40][stretch][月][年][stretch]
/// [next]、月年紧邻组居中）、月/年按钮宽 = 文本宽+22（indicator 12+margin 4+6）、
/// 7×6 网格 56×32 无网格线、日名行底分隔线 FrameBorder α5% 2px（首/末列内缩
/// 10）、墨 = WindowText α0.70、跨月 α0.275、周末整列含日名 = Highlight、
/// 选中 = Highlight 圆（直径 = 行高−2 = 30）+ 白字、今日无特殊标记。
pub(crate) fn build_calendar_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{IntoElement, Styled, div, px};

    // ---- ① 主日历（今日；点选 + 键盘 ←→↑↓/Home/End/PageUp/Down；月菜单/年编辑） ----
    let handle_sel = g.handle.clone();
    let handle_page = g.handle.clone();
    let main = widgets::Calendar::new("cal-main", &g.cal_main)
        .on_selected(move |date, _, cx| {
            let _ = handle_sel.update(cx, |g, cx| {
                g.cal_last = Some(
                    format!(
                        "选中：{}-{:02}-{:02}（{}）",
                        date.0,
                        date.1,
                        date.2,
                        match widgets::day_of_week(date.0, date.1, date.2) {
                            0 => "周一",
                            1 => "周二",
                            2 => "周三",
                            3 => "周四",
                            4 => "周五",
                            5 => "周六",
                            _ => "周日",
                        }
                    )
                    .into(),
                );
                cx.notify();
            });
        })
        .on_page_changed(move |page, _, cx| {
            let _ = handle_page.update(cx, |g, cx| {
                g.cal_last = Some(format!("翻页：{} 年 {} 月", page.0, page.1).into());
                cx.notify();
            });
        });

    // ---- ② 范围钳制（min/max = 2026-12-01..25：界外格 Window 底禁点、
    //      翻页钉住、月菜单超范围灰置） ----
    let range = widgets::Calendar::new("cal-range", &g.cal_range);

    // ---- ③ 周日首列（firstDayOfWeek = Sunday）+ 预设选中 2026-12-31 ----
    let sunday = widgets::Calendar::new("cal-sunday", &g.cal_sunday);

    let last = match &g.cal_last {
        Some(text) => text.to_string(),
        None => "点格选中（跨月格自动切月）/ 键盘 ←→↑↓ Home End PageUp PageDown / 点年份数字改年"
            .to_string(),
    };

    div()
        .id("calendar-page")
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
                .child("Calendar"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("月历（QCalendarWidget 语义）：导航条 Base 底 58（margins 9 = 窗口半径/2、prev/next 36×40、月/年按钮宽 = 文本+22、月年紧邻组居中）；7×6 网格 56×32 无网格线；日名行底分隔线 FrameBorder α5% 2px（首/末列内缩 10）；墨 = WindowText α0.70、跨月 α0.275；周末整列含日名 = Highlight；选中 = Highlight 圆（直径 = 行高−2）+ 白字；今日无特殊标记；点跨月格 = 选中并切月；年点击 = 内联编辑（Enter 提交 / Esc 取消）。"),
        )
        .child(crate::ui::section(
            "Calendar · 今日（点选 + 键盘 + 月菜单 + 年编辑）",
            vec![main.into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "Calendar · 范围钳制（2026-12-01..25：界外格禁点、翻页钉住、月菜单灰置）",
            vec![range.into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "Calendar · 周日首列 + 预设选中 2026-12-31",
            vec![sunday.into_any_element()],
            p,
        ))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child(format!("最近操作：{last}")),
        )
        .into_any_element()
}
