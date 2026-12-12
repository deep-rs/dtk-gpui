//! tableview 页（控件陈列）——TableView（T13/A10）。

use crate::app::Gallery;
use crate::prelude::*;

/// 主表演示数据（文件清单；排序由 on_sort 回调在页内重排——Qt model re-sort 语义）。
pub(crate) fn demo_table_rows() -> Vec<Vec<SharedString>> {
    [
        [
            "报告.docx",
            "128 KB",
            "文档",
            "2026-12-01",
            "仅本机",
            "李四",
        ],
        ["预算.xlsx", "96 KB", "表格", "2026-11-28", "已同步", "王五"],
        ["logo.svg", "12 KB", "图像", "2026-12-05", "仅本机", "赵六"],
        ["演示.key", "2048 KB", "演示", "2026-10-15", "云端", "钱七"],
        ["notes.txt", "3 KB", "文本", "2026-12-10", "已同步", "孙八"],
    ]
    .iter()
    .map(|r| r.iter().map(|s| SharedString::from(*s)).collect())
    .collect()
}

/// TableView 页：基本列表格 / 交互主表（排序+列宽+行选中）/ 无网格无行号 / 宽表滚动。
///
/// 真值：网格线 = palette Mid 1px（SH_Table_GridLineColor，画在选中之上）、
/// cell rect = 段宽−1/行高−1、选中 = 整格 Highlight 直角满格（drawTableViewItem
/// 圆角属性缺省关）、行高 32、表头段高 32（与 treeview::HeaderView 同源复用）、
/// 排序箭头 12×12 右距 8 = 双反转净效果升序 ⌃、QTableView 无 hover 底。
pub(crate) fn build_tableview_page(g: &mut Gallery, p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::{div, px, IntoElement, Styled};

    // ---- ① 基本列表格（静态：只读选中第 2 行，无交互状态） ----
    let basic = widgets::TableView::new(
        "table-basic",
        vec!["名称".into(), "大小".into(), "类型".into()],
        vec![
            vec!["报告.docx".into(), "128 KB".into(), "文档".into()],
            vec!["预算.xlsx".into(), "96 KB".into(), "表格".into()],
            vec!["logo.svg".into(), "12 KB".into(), "图像".into()],
            vec!["notes.txt".into(), "3 KB".into(), "文本".into()],
        ],
    )
    .width(widgets::TABLE_VHEADER_WIDTH + 3.0 * widgets::TABLE_DEFAULT_COL_WIDTH)
    .selected(Some(1));

    // ---- ② 交互主表（sortable + 行选中 + 列宽拖拽；数据/排序在 Gallery） ----
    let handle = g.handle.clone();
    let handle_sel = g.handle.clone();
    let handle_rz = g.handle.clone();
    let columns: Vec<SharedString> = ["名称", "大小", "类型"]
        .iter()
        .map(|s| SharedString::from(*s))
        .collect();
    let main = {
        let rows = g.table_rows.clone();
        widgets::TableView::new("table-main", columns, rows)
            .width(widgets::TABLE_VHEADER_WIDTH + 3.0 * widgets::TABLE_DEFAULT_COL_WIDTH)
            .state(&g.table_state)
            .sortable(true)
            .on_sort(move |(col, order), _, cx| {
                let _ = handle.update(cx, |g, cx| {
                    // Qt model re-sort：按列文本字典序重排（稳定，符合演示语义）
                    g.table_rows.sort_by(|a, b| {
                        let av = a.get(*col).map(|s| s.as_ref()).unwrap_or("");
                        let bv = b.get(*col).map(|s| s.as_ref()).unwrap_or("");
                        let ord = av.cmp(bv);
                        if *order == widgets::SortOrder::Ascending {
                            ord
                        } else {
                            ord.reverse()
                        }
                    });
                    let (c, o) = sort_text(*col, *order);
                    g.table_last = Some(format!("排序：{}（{}）", c, o).into());
                    cx.notify();
                });
            })
            .on_row_select(move |row, _, cx| {
                let _ = handle_sel.update(cx, |g, cx| {
                    let name = g
                        .table_rows
                        .get(*row)
                        .and_then(|r| r.first())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| "—".into());
                    g.table_last = Some(format!("选中：第 {} 行（{}）", row + 1, name).into());
                    cx.notify();
                });
            })
            .on_col_resize(move |(col, w), _, cx| {
                let _ = handle_rz.update(cx, |g, cx| {
                    let _ = (col, w);
                    g.table_last = Some(format!("列宽：第 {} 列 → {:.0}px", col + 1, w).into());
                    cx.notify();
                });
            })
    };

    // ---- ③ 无网格 + 无行号（setShowGrid(false) / setVerticalHeaderHidden） ----
    let bare = widgets::TableView::new(
        "table-bare",
        vec!["服务".into(), "状态".into()],
        vec![
            vec!["networkd".into(), "运行中".into()],
            vec!["sshd".into(), "已停止".into()],
            vec!["cups".into(), "运行中".into()],
            vec!["cron".into(), "运行中".into()],
        ],
    )
    .width(widgets::TABLE_VHEADER_WIDTH + 2.0 * widgets::TABLE_DEFAULT_COL_WIDTH)
    .show_grid(false)
    .vheader_visible(false)
    .selected(Some(2));

    // ---- ④ 宽表滚动（6 列 × 30 行，view_height 200，独立滚动状态） ----
    let wide_columns: Vec<SharedString> = ["列 A", "列 B", "列 C", "列 D", "列 E", "列 F"]
        .iter()
        .map(|s| SharedString::from(*s))
        .collect();
    let wide_rows: Vec<Vec<SharedString>> = (0..30)
        .map(|r| {
            (0..6)
                .map(|c| SharedString::from(format!("r{}c{}", r + 1, c + 1)))
                .collect()
        })
        .collect();
    let handle_wide = g.handle.clone();
    let wide = widgets::TableView::new("table-wide", wide_columns, wide_rows)
        .width(widgets::TABLE_VHEADER_WIDTH + 6.0 * widgets::TABLE_DEFAULT_COL_WIDTH)
        .view_height(200.0)
        .state(&g.table_scroll)
        .on_row_select(move |row, _, cx| {
            let _ = handle_wide.update(cx, |g, cx| {
                g.table_last = Some(format!("宽表选中：第 {} 行", row + 1).into());
                cx.notify();
            });
        });

    let last = match &g.table_last {
        Some(text) => text.to_string(),
        None => "点击行选中 / 点击表头排序 / 拖拽表头分隔调列宽".to_string(),
    };

    div()
        .id("tableview-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(div().text_size(px(20.)).text_color(p.text_title().to_hsla()).child("TableView"))
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("列表格：网格线 = 中间色 1px（画在选中之上、只覆盖模型区）；单元格 = 段宽−1/行高−1；行选中 = 整格强调色直角满格；行高 32、表头段高 32，与树视图表头一致；排序箭头 12×12 右距 8，升序显示 ⌃；无边距悬停底；列宽可拖段间边界（最小 56）。"),
        )
        .child(crate::ui::section(
            "TableView · 基本（静态选中第 2 行，网格线 + 行号列）",
            vec![basic.into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "TableView · 交互（点行选中 / 表头排序 / 拖拽调列宽）",
            vec![main.into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "TableView · 无网格线 + 无行号（setShowGrid/setVerticalHeaderHidden）",
            vec![bare.into_any_element()],
            p,
        ))
        .child(crate::ui::section(
            "TableView · 宽表滚动（6 列 × 30 行，滚轮自管 offset，无回弹）",
            vec![wide.into_any_element()],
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

/// 排序回调的中文描述（名称 升序/降序）。
fn sort_text(col: usize, order: widgets::SortOrder) -> (String, &'static str) {
    let name = match col {
        0 => "名称",
        1 => "大小",
        2 => "类型",
        _ => "列",
    };
    (
        name.to_string(),
        match order {
            widgets::SortOrder::Ascending => "升序 ⌃",
            widgets::SortOrder::Descending => "降序 ⌄",
        },
    )
}
