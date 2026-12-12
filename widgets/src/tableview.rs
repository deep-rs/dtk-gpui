//! TableView（QTableView/QHeaderView/QTableCornerButton 语义直译）——列表格（T13/A10）。
//!
//! 真值来源（**DTK6 oracle 探针 `/tmp/probe-tableview/probe.cpp` 亮/暗双跑** +
//! 源码链 dde-qt6integration 6.7.52 chameleonstyle.cpp / dtkwidget 6.7.52
//! dstyle.cpp / 本地 qt5.15 qtableview.cpp、qheaderview.cpp、qcommonstyle.cpp）：
//! - **绘制管线**（qtableview.cpp `drawCell`）：每 cell 先画
//!   `PE_PanelItemViewRow`（chameleon 对非树视图直接落 QCommonStyle——缺省只画
//!   Alternate 底，本移植不启用交替行色）→ 委托 `CE_ItemViewItem` →
//!   `PE_PanelItemViewItem` → chameleon `drawTableViewItem`（**QTableView
//!   专属覆写**，dde-qt6integration nm 实证）：选中 = 整格 Highlight；圆角
//!   属性 `_d_dtk_enable_tableviewitem_radius` 缺省关 → 落 DStyle/QCommonStyle
//!   **直角满格**填充（"所有的item都是非圆角"）。探针：选中底 #1F6EE7/#024CCA
//!   = palette Highlight 逐位、角点即色（直角）、选中文本 = HighlightedText
//!   #FFFFFF/#F1F6FF（亮 228 白像素/暗 0 白像素实证）。
//! - **网格线**：`SH_Table_GridLineColor` = **palette Mid**（QCommonStyle 缺省，
//!   DTK/chameleon 零覆写）→ #E4E4E4/#434343；1px（width 0 cosmetic pen）；
//!   画在 cell 之后（**选中之上**，选带中网格仍可见）；cell rect = 段宽−1/行高−1
//!   （`visualItemRect` 实测 99×31，"1px less space when grid is shown"）；
//!   网格只覆盖模型区——**末行下方/末列右侧空区不画**（探针 #F8F8F8 窗底穿透）。
//! - **表头**（QHeaderView，与 treeview::HeaderView 同源真值，直接复用）：
//!   段高 32（fm24 + 2×PM_HeaderMargin 4）、缺省列宽 100
//!   （PM_HeaderDefaultSectionSizeHorizontal）、行高 32（max(fm24+8,
//!   PM_DefaultVertical 30)）、竖表头宽 18、最小段宽 56（fm.maxWidth+8 探针）；
//!   段间分隔 inset = h/5 整除 = 6..25；标签居中（水平 0x84 Center|VCenter、
//!   竖表头 0x81 Left|VCenter）、有箭头列标签区右让 24
//!   （SH_Header_ArrowAlignment=AlignRight|AlignVCenter → PM_HeaderMarkSize 16
//!   让位，探针标签中心 w/2−12 逐位）；排序箭头 12×12 右距 8 = 1px 描边
//!   chevron；**双反转**：qheaderview `paintSection` 升序传 SortDown 标志 +
//!   dstyle `PE_IndicatorHeaderArrow` SortDown 反画 ArrowUp → 净效果
//!   **升序 ⌃ / 降序 ⌄**；箭头墨 = WindowText α175/255（探针直调
//!   #000000 a=175，亮合成 ≈#5d–73 / 暗 ≈#aeaeae）。
//! - **竖表头**（行号）：CE_HeaderSection 竖分支——每行**通宽底线** + 右缘
//!   通高 1px 线（仅模型行区内；末行下方空区无线，探针实证）；行号从 1 起、
//!   文本左距 4（对齐 0x81）。
//! - **框与角**：QTableView 默认 StyledPanel|Sunken、frameWidth 1
//!   （#E3E3E3/#414141 探针）；左上角 = `QTableCornerButton::Frame` 画
//!   `CE_HeaderSection`（OnlyOneSection）——段底 + 右分隔（inset h/5）+ 底线。
//! - **交互语义**（Qt）：点击列排序——新列升序、同列 Asc↔Desc 切换（Qt6
//!   `sortIndicatorClearable` 缺省关）；行选中 = 点行全行 Highlight（SelectRows）；
//!   列宽 = 段间边界拖拽（Interactive 缺省），最小 56；QTableView 无鼠标跟踪
//!   hover（chameleon 无 hover 分支）→ **无 hover 底**（真值）。
//! - **单元格文本**：`SE_ItemViewItemText` 左内距 10（PM_ContentsMargins，
//!   ink 左 11 实测）、24 行高垂直居中（ink top 10 实测）；无图标列无
//!   LIST_TEXT_INDENT 偏移（与 listview 的 19 不同）。
//! - 调色板：选中/选中文本走 `p.highlight()/highlighted_text()`（accent 管线，
//!   与 listview 同源）。DDE 运行时缺省 accent = #1F6EE7/#024CCA，crate 缺省
//!   #0081FF——accent 属主题级缺省（非本组件职责），在案。
//! - 简化在案：交替行色（alternatingRowColors 缺省关）、currentItem 焦点框、
//!   隐藏列/列拖换位、横向滚动（列宽总和超视图时 Qt 出横向滚动条——本移植
//!   由宿主定宽）、单元格 widget/checkState 不移植；滚动自管 offset（无回弹
//!   ——QTableView 无 bounce，与 DListView 的 DBounceAnimation 区分）；无内建
//!   滚动条视觉（与 listview/treeview 同口径，滚动条本体由 T9 组件承担）。

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, App, ClickEvent, Context, DragMoveEvent, ElementId, Empty, Entity, IntoElement,
    MouseButton, MouseDownEvent, Render, RenderOnce, ScrollDelta, SharedString, Window,
};

use theme::color::DtkColor;
use theme::palette::{ColorGroup, Role};
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};
use crate::buttons::child_id;
use crate::treeview::{
    HeaderView, SortIndicator, HEADER_SECTION_BG_DARK, HEADER_SECTION_HEIGHT,
    HEADER_SEPARATOR_DARK, HEADER_SEPARATOR_LIGHT,
};

// ---------------------------------------------------------------------------
// 真值常量（单测锚点）
// ---------------------------------------------------------------------------

/// 表头段高（fm 24 + 2×PM_HeaderMargin 4；探针 hh->height()=32）。
pub const TABLE_HEADER_HEIGHT: f64 = 32.0;
/// 行高（max(fm.height+2×margin=32, PM_HeaderDefaultSectionSizeVertical 30)）。
pub const TABLE_ROW_HEIGHT: f64 = 32.0;
/// 缺省列宽（PM_HeaderDefaultSectionSizeHorizontal，探针 sections=[100,100,100]）。
pub const TABLE_DEFAULT_COL_WIDTH: f64 = 100.0;
/// 最小段宽（minimumSectionSize 缺省 = fm.maxWidth+8，探针 56）。
pub const TABLE_MIN_COL_WIDTH: f64 = 56.0;
/// 拖拽列宽上限（Qt maximumSectionSize 缺省近无限；取实用上限防失控）。
pub const TABLE_MAX_COL_WIDTH: f64 = 4096.0;
/// 竖表头（行号列）宽（探针 vh->width()=18）。
pub const TABLE_VHEADER_WIDTH: f64 = 18.0;
/// 表格框宽（StyledPanel|Sunken frameWidth 1）。
pub const TABLE_FRAME_WIDTH: f64 = 1.0;
/// 单元格文本左内距（SE_ItemViewItemText，PM_ContentsMargins；ink 左 11）。
pub const TABLE_CELL_TEXT_MARGIN: f64 = 10.0;
/// 文本行高（fm 24；ink top = (31−24)/2 + 6 ≈ 10，探针吻合）。
pub const TABLE_TEXT_LINE_HEIGHT: f64 = 24.0;
/// 表格框像素真值（StyledPanel|Sunken 探针：light #E3E3E3 / dark #414141）。
pub const TABLE_FRAME_LIGHT: &str = "#E3E3E3";
pub const TABLE_FRAME_DARK: &str = "#414141";

// ---------------------------------------------------------------------------
// 纯函数（单测锚点）
// ---------------------------------------------------------------------------

/// 排序方向（Qt::SortOrder 直译）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

/// 段间分隔线几何（CE_HeaderSection：inset = h/5 **整数除法**）→
/// (top, len)；段高 32 → (6, 20)（探针分隔窗口 y7..26 = 段内 6..25）。
pub fn separator_extent(section_h: f64) -> (f64, f64) {
    let inset = (section_h / 5.0).floor();
    (inset, section_h - 2.0 * inset)
}

/// cell 内容矩形（showGrid 时 `visualItemRect` = 段宽−1/行高−1；关闭则全格）。
pub fn cell_content_size(w: f64, h: f64, show_grid: bool) -> (f64, f64) {
    if show_grid {
        (w - 1.0, h - 1.0)
    } else {
        (w, h)
    }
}

/// 表头标签矩形 `(x, w)`（QCommonStyle SE_HeaderLabel 语义）：左内距 4；
/// 有箭头列右让 24（PM_HeaderMarkSize 16 + margin；探针标签中心 w/2−12）。
pub fn header_label_rect(section_w: f64, has_arrow: bool) -> (f64, f64) {
    let x = 4.0;
    let w = section_w - 8.0 - if has_arrow { 24.0 } else { 0.0 };
    (x, w.max(0.0))
}

/// 排序方向 → 表头 chevron 指示（**双反转净效果**：升序 ⌃ / 降序 ⌄）。
pub fn sort_arrow_dir(order: SortOrder) -> SortIndicator {
    match order {
        SortOrder::Ascending => SortIndicator::Up,
        SortOrder::Descending => SortIndicator::Down,
    }
}

/// 各列表头排序指示（仅 sort 列有指示）。
pub fn header_sort_indicators(sort: Option<(usize, SortOrder)>, n: usize) -> Vec<SortIndicator> {
    let mut v = vec![SortIndicator::None; n];
    if let Some((col, order)) = sort {
        if col < n {
            v[col] = sort_arrow_dir(order);
        }
    }
    v
}

/// 点击列后的排序状态（Qt6 缺省不可清除：新列升序、同列 Asc↔Desc 切换）。
pub fn next_sort(cur: Option<(usize, SortOrder)>, col: usize) -> (usize, SortOrder) {
    match cur {
        Some((c, o)) if c == col => (
            col,
            if o == SortOrder::Ascending {
                SortOrder::Descending
            } else {
                SortOrder::Ascending
            },
        ),
        _ => (col, SortOrder::Ascending),
    }
}

/// 列宽钳位（[min, max]，Interactive 模式拖拽）。
pub fn clamp_col_width(w: f64, min: f64, max: f64) -> f64 {
    w.clamp(min.min(max), max)
}

/// 段间边界（grip 中心 x，相对表头条原点；段 i 右缘 = Σw[0..=i]）。
pub fn section_boundaries(widths: &[f64]) -> Vec<f64> {
    let mut acc = 0.0;
    widths
        .iter()
        .map(|w| {
            acc += w;
            acc
        })
        .collect()
}

/// 拖拽 grip 命中：边界 x 距命中点 ≤ tol → 段 i（右缘边界归属段 i）。
pub fn column_at_boundary(widths: &[f64], x: f64, tol: f64) -> Option<usize> {
    section_boundaries(widths)
        .iter()
        .enumerate()
        .find(|(_, bx)| (**bx - x).abs() <= tol)
        .map(|(i, _)| i)
}

/// grip 条 x（相对表头条原点，grip 居中于边界）。
pub fn resize_grip_positions(widths: &[f64], grip_w: f64) -> Vec<f64> {
    section_boundaries(widths)
        .iter()
        .map(|bx| bx - grip_w / 2.0)
        .collect()
}

/// 滚动偏移钳位 [0, max(0, content−view)]（QTableView 无越界回弹）。
pub fn scroll_clamp(offset: f64, content_h: f64, view_h: f64) -> f64 {
    offset.clamp(0.0, (content_h - view_h).max(0.0))
}

/// 可见行窗口 [start, end)（滚动裁剪；空表/视口 ≤ 0 → (0,0)）。
pub fn visible_row_range(offset: f64, view_h: f64, row_h: f64, n: usize) -> (usize, usize) {
    if n == 0 || view_h <= 0.0 || row_h <= 0.0 {
        return (0, 0);
    }
    let start = (offset / row_h).floor().max(0.0) as usize;
    let end = (((offset + view_h) / row_h).ceil() as usize).min(n);
    (start.min(n), end.max(start))
}

// ---------------------------------------------------------------------------
// 状态（调用方持有；与 ListViewState/TreeViewState 同模式）
// ---------------------------------------------------------------------------

/// 表格交互状态：滚动偏移、列宽、排序、选中行、列宽拖拽。
#[derive(Clone, Debug, Default)]
pub struct TableViewState {
    /// 垂直滚动偏移（[`scroll_clamp`]）。
    pub offset: f64,
    /// 列宽（空 = 全缺省 [`TABLE_DEFAULT_COL_WIDTH`]）。
    pub widths: Vec<f64>,
    /// 排序状态（列 + 方向；Qt 缺省无指示）。
    pub sort: Option<(usize, SortOrder)>,
    /// 选中行（模型行号；排序重排数据后行号语义随调用方数据）。
    pub selected: Option<usize>,
    /// 列宽拖拽中 (列, 按下 x, 按下时列宽)。
    pub col_resize: Option<(usize, f64, f64)>,
}

impl TableViewState {
    /// 生效列宽（缺省补全到 n 列）。
    pub fn effective_widths(&self, n: usize) -> Vec<f64> {
        (0..n)
            .map(|i| {
                self.widths
                    .get(i)
                    .copied()
                    .unwrap_or(TABLE_DEFAULT_COL_WIDTH)
            })
            .collect()
    }

    /// 点击列排序（Qt 语义：新列升序、同列切换），返回新状态供回调。
    pub fn toggle_sort(&mut self, col: usize) -> (usize, SortOrder) {
        let next = next_sort(self.sort, col);
        self.sort = Some(next);
        next
    }

    /// 设置列宽（钳位）。
    pub fn resize_col(&mut self, col: usize, w: f64) {
        if col < self.widths.len() {
            self.widths[col] = clamp_col_width(w, TABLE_MIN_COL_WIDTH, TABLE_MAX_COL_WIDTH);
        }
    }

    /// 确保列宽槽位与列数一致（调用方在列数变化时调用；缺省补全）。
    pub fn ensure_widths(&mut self, n: usize) {
        if self.widths.len() < n {
            self.widths = self.effective_widths(n);
        }
    }

    /// 滚轮滚动（钳位）。
    pub fn scroll_by(&mut self, dy: f64, content_h: f64, view_h: f64) {
        self.offset = scroll_clamp(self.offset - dy, content_h, view_h);
    }
}

// ---------------------------------------------------------------------------
// 拖拽载荷（gpui 拖动需要 Render 视图作载荷；id 判别多柄/多实例，T5 教训）
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct TableViewGripDrag(ElementId);

impl Render for TableViewGripDrag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

// ---------------------------------------------------------------------------
// TableView
// ---------------------------------------------------------------------------

/// `QTableView`：表头 + 网格线 + 行选中 + 排序 + 列宽拖拽 + 自管滚动。
///
/// 给定 [`state`] + [`view_height`] 后为可交互表格（排序/选中/列宽拖拽/滚轮）；
/// 两者缺省时为静态平铺（列宽全缺省、无交互）。数据与排序重排由调用方持有
/// （`on_sort` 通知后调用方重排 `rows`——Qt model re-sort 语义）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct TableView {
    id: ElementId,
    columns: Vec<SharedString>,
    rows: Vec<Vec<SharedString>>,
    width: f64,
    view_height: Option<f64>,
    state: Option<Entity<TableViewState>>,
    show_grid: bool,
    vheader_visible: bool,
    sortable: bool,
    selected: Option<usize>,
    on_row_select: Option<Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>>,
    on_sort: Option<Rc<dyn Fn(&(usize, SortOrder), &mut Window, &mut App) + 'static>>,
    on_col_resize: Option<Rc<dyn Fn(&(usize, f64), &mut Window, &mut App) + 'static>>,
}

impl TableView {
    /// `columns`/`rows` 行列等长由调用方保证（短行右侧留空，QTableModel 语义）。
    pub fn new(
        id: impl Into<ElementId>,
        columns: Vec<SharedString>,
        rows: Vec<Vec<SharedString>>,
    ) -> Self {
        let width = TABLE_VHEADER_WIDTH + (columns.len().max(1) as f64 * TABLE_DEFAULT_COL_WIDTH);
        Self {
            id: id.into(),
            columns,
            rows,
            width,
            view_height: None,
            state: None,
            show_grid: true,
            vheader_visible: true,
            sortable: false,
            selected: None,
            on_row_select: None,
            on_sort: None,
            on_col_resize: None,
        }
    }

    /// 表格总宽（含竖表头与框；缺省 = 18 + 列宽和）。
    pub fn width(mut self, w: f64) -> Self {
        self.width = w;
        self
    }

    /// 视口高度（配合 [`TableView::state`] 启用滚动与交互）。
    pub fn view_height(mut self, h: f64) -> Self {
        self.view_height = Some(h);
        self
    }

    /// 交互状态（调用方持有，`TableViewState::default()` 即可）。
    pub fn state(mut self, state: &Entity<TableViewState>) -> Self {
        self.state = Some(state.clone());
        self
    }

    /// 网格线（缺省 true；`setShowGrid(false)` 对应）。
    pub fn show_grid(mut self, v: bool) -> Self {
        self.show_grid = v;
        self
    }

    /// 竖表头（行号列，缺省 true；`setVerticalHeaderHidden(true)` 对应）。
    pub fn vheader_visible(mut self, v: bool) -> Self {
        self.vheader_visible = v;
        self
    }

    /// 允许点击表头排序（缺省 false——QTableWidget 需 setSortingEnabled）。
    pub fn sortable(mut self, v: bool) -> Self {
        self.sortable = v;
        self
    }

    /// 静态选中行（无 [`TableView::state`] 时的只读选中）。
    pub fn selected(mut self, row: Option<usize>) -> Self {
        self.selected = row;
        self
    }

    pub fn on_row_select(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_row_select = Some(Rc::new(handler));
        self
    }

    pub fn on_sort(
        mut self,
        handler: impl Fn(&(usize, SortOrder), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_sort = Some(Rc::new(handler));
        self
    }

    pub fn on_col_resize(
        mut self,
        handler: impl Fn(&(usize, f64), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_col_resize = Some(Rc::new(handler));
        self
    }
}

/// grip 条宽（命中容差：边界 ±3px，QHeaderView grip 手感）。
const GRIP_W: f64 = 6.0;

impl RenderOnce for TableView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let id = self.id.clone();
        let n = self.columns.len();
        let nrows = self.rows.len();

        // ---- 真值色板 ----
        let grid_color = p.q(ColorGroup::Normal, Role::Mid).to_hsla();
        let frame_color = DtkColor::from_hex(if dark {
            TABLE_FRAME_DARK
        } else {
            TABLE_FRAME_LIGHT
        })
        .unwrap()
        .to_hsla();
        let section_bg = if dark {
            DtkColor::from_hex(HEADER_SECTION_BG_DARK)
                .unwrap()
                .to_hsla()
        } else {
            p.base().to_hsla()
        };
        let sep_color = DtkColor::from_hex(if dark {
            HEADER_SEPARATOR_DARK
        } else {
            HEADER_SEPARATOR_LIGHT
        })
        .unwrap()
        .to_hsla();
        let highlight = p.highlight().to_hsla();
        let highlighted_text = p.highlighted_text().to_hsla();
        let text_color = p.window_text().to_hsla();
        let header_text = p.button_text().to_hsla();

        // ---- 状态（state 优先，静态 prop 兜底） ----
        let (widths, sort, selected, offset, interactive) = match &self.state {
            Some(st) => {
                let s = st.read(cx);
                let offset = match self.view_height {
                    Some(vh) => scroll_clamp(s.offset, nrows as f64 * TABLE_ROW_HEIGHT, vh),
                    None => s.offset,
                };
                (s.effective_widths(n), s.sort, s.selected, offset, true)
            }
            None => (
                (0..n).map(|_| TABLE_DEFAULT_COL_WIDTH).collect::<Vec<_>>(),
                None,
                self.selected,
                0.0,
                false,
            ),
        };
        let show_grid = self.show_grid;
        let vheader_w = if self.vheader_visible {
            TABLE_VHEADER_WIDTH
        } else {
            0.0
        };
        let content_w: f64 = widths.iter().sum();
        let content_h = nrows as f64 * TABLE_ROW_HEIGHT;
        let view_h = self.view_height.unwrap_or(content_h);
        let (vis_start, vis_end) = visible_row_range(offset, view_h, TABLE_ROW_HEIGHT, nrows);

        let a11y_id = a11y::id("table", &id.to_string());
        let a11y_label = a11y::label(a11y::KEY_TABLE_VIEW);
        let sortable = self.sortable && interactive;
        let (on_row_select, on_sort, on_col_resize) = (
            self.on_row_select.clone(),
            self.on_sort.clone(),
            self.on_col_resize.clone(),
        );
        let state_ent = self.state.clone();

        // ---- 表头条：corner + 段（复用 treeview::HeaderView 同源真值） ----
        let sorts = header_sort_indicators(sort, n);
        let mut header = HeaderView::new(
            child_id(&id, "header"),
            self.columns
                .iter()
                .cloned()
                .zip(widths.iter().copied())
                .collect(),
        )
        .sorts(sorts);
        if sortable {
            let st_h = state_ent.clone().unwrap();
            let on_sort_h = on_sort.clone();
            header = header.on_section_click(move |i, w, cx| {
                let mut next = next_sort(st_h.read(cx).sort, *i);
                st_h.update(cx, |s, s_cx| {
                    next = s.toggle_sort(*i);
                    s_cx.notify();
                });
                if let Some(cb) = on_sort_h.as_ref() {
                    cb(&next, w, cx);
                }
            });
        }

        let mut strip = div()
            .relative()
            .flex()
            .flex_row()
            .h(px(HEADER_SECTION_HEIGHT as f32));
        if self.vheader_visible {
            // corner：QTableCornerButton::Frame = CE_HeaderSection（OnlyOneSection）
            // = 段底 + 右分隔（inset h/5）+ 底线段。
            let (sep_top, sep_h) = separator_extent(HEADER_SECTION_HEIGHT);
            strip = strip.child(
                div()
                    .relative()
                    .w(px(TABLE_VHEADER_WIDTH as f32))
                    .h_full()
                    .flex_shrink_0()
                    .bg(section_bg)
                    .child(
                        div()
                            .absolute()
                            .right(px(0.))
                            .top(px(sep_top as f32))
                            .w(px(1.))
                            .h(px(sep_h as f32))
                            .bg(sep_color),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .bottom(px(0.))
                            .w_full()
                            .h(px(1.))
                            .bg(sep_color),
                    ),
            );
        }
        strip = strip.child(header);

        // 列宽拖拽 grip（Interactive 边界覆盖；边界 ±3px 命中，拖拽实时改宽）。
        if interactive && n > 0 {
            let grips: Vec<gpui_kit::AnyElement> = resize_grip_positions(&widths, GRIP_W)
                .into_iter()
                .enumerate()
                .map(|(i, gx)| {
                    let grip_id = child_id(&id, SharedString::from(format!("grip-{i}")));
                    let drag_id = grip_id.clone();
                    let drag_id_move = grip_id.clone();
                    let st_down = state_ent.clone().unwrap();
                    let st_move = state_ent.clone().unwrap();
                    let st_up = state_ent.clone().unwrap();
                    let on_resize = on_col_resize.clone();
                    let col = i;
                    div()
                        .id(grip_id)
                        .absolute()
                        .left(px((vheader_w + gx) as f32))
                        .top(px(0.))
                        .w(px(GRIP_W as f32))
                        .h(px(HEADER_SECTION_HEIGHT as f32))
                        .cursor(gpui_kit::CursorStyle::ResizeLeftRight)
                        .on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, _, cx| {
                            let press_x = f64::from(e.position.x);
                            st_down.update(cx, |s, cx| {
                                s.ensure_widths(n);
                                let w = s
                                    .effective_widths(n)
                                    .get(col)
                                    .copied()
                                    .unwrap_or(TABLE_DEFAULT_COL_WIDTH);
                                s.col_resize = Some((col, press_x, w));
                                cx.notify();
                            });
                        })
                        .on_drag(TableViewGripDrag(drag_id.clone()), |drag, _, _, cx| {
                            cx.stop_propagation();
                            cx.new(|_| drag.clone())
                        })
                        .on_drag_move(
                            move |event: &DragMoveEvent<TableViewGripDrag>, window, cx| {
                                if event.drag(cx).0 != drag_id_move {
                                    return;
                                }
                                let press = st_move.read(cx).col_resize;
                                if let Some((c, press_x, w0)) = press {
                                    if c != col {
                                        return;
                                    }
                                    let dx = f64::from(event.event.position.x) - press_x;
                                    st_move.update(cx, |s, cx| {
                                        s.ensure_widths(n);
                                        s.resize_col(col, w0 + dx);
                                        cx.notify();
                                    });
                                    if let Some(cb) = on_resize.as_ref() {
                                        let w = st_move
                                            .read(cx)
                                            .widths
                                            .get(col)
                                            .copied()
                                            .unwrap_or(TABLE_DEFAULT_COL_WIDTH);
                                        cb(&(col, w), window, cx);
                                    }
                                }
                            },
                        )
                        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                            st_up.update(cx, |s, cx| {
                                if s.col_resize.take().is_some() {
                                    cx.notify();
                                }
                            });
                        })
                        .into_any_element()
                })
                .collect();
            strip = strip.children(grips);
        }

        // ---- 竖表头（行号）：仅模型行区内；每行通宽底线 + 右缘通高线 ----
        let mut vheader_cells: Vec<gpui_kit::AnyElement> = Vec::new();
        if self.vheader_visible {
            for r in vis_start..vis_end {
                vheader_cells.push(
                    div()
                        .relative()
                        .h(px(TABLE_ROW_HEIGHT as f32))
                        .w(px(TABLE_VHEADER_WIDTH as f32))
                        .flex_shrink_0()
                        .bg(section_bg)
                        .child(
                            div()
                                .absolute()
                                .left(px(4.))
                                .top(px(0.))
                                .bottom(px(0.))
                                .flex()
                                .items_center()
                                .text_size(px(16.))
                                .line_height(px(TABLE_TEXT_LINE_HEIGHT as f32))
                                .text_color(header_text)
                                .child(SharedString::from(format!("{}", r + 1))),
                        )
                        .child(
                            // 行底线（CE_HeaderSection 竖分支：通宽）
                            div()
                                .absolute()
                                .left(px(0.))
                                .bottom(px(0.))
                                .w_full()
                                .h(px(1.))
                                .bg(sep_color),
                        )
                        .child(
                            // 右缘通高线
                            div()
                                .absolute()
                                .right(px(0.))
                                .top(px(0.))
                                .bottom(px(0.))
                                .w(px(1.))
                                .bg(sep_color),
                        )
                        .into_any_element(),
                );
            }
        }

        // ---- 行（可见窗口内）：行选中 + 网格线 + 单元格文本 ----
        let rows_stack_w = content_w;
        // 窗口化回移：栈顶行 = vis_start 行，需把它放回视口对应位置
        // （shift = vis_start*行高 − offset ∈ (−行高, 0]，滚轮 40px 非整倍也对齐）。
        let vis_shift = vis_start as f64 * TABLE_ROW_HEIGHT - offset;
        let mut row_els: Vec<gpui_kit::AnyElement> = Vec::new();
        for r in vis_start..vis_end {
            let row_id = child_id(&id, SharedString::from(format!("row-{r}")));
            let is_sel = selected == Some(r);
            let on_row_select = on_row_select.clone();
            let cells: Vec<gpui_kit::AnyElement> = (0..n)
                .map(|c| {
                    let cw = widths.get(c).copied().unwrap_or(TABLE_DEFAULT_COL_WIDTH);
                    let (sel_w, sel_h) = cell_content_size(cw, TABLE_ROW_HEIGHT, show_grid);
                    let text = self
                        .rows
                        .get(r)
                        .and_then(|row| row.get(c))
                        .cloned()
                        .unwrap_or_default();
                    div()
                        .relative()
                        .w(px(cw as f32))
                        .h(px(TABLE_ROW_HEIGHT as f32))
                        .flex_shrink_0()
                        // 选中：整格 Highlight 直角满格（drawTableViewItem 真值；
                        // 网格 1px 让位 → cell rect = 段宽−1/行高−1）
                        .when(is_sel, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .top(px(0.))
                                    .left(px(0.))
                                    .w(px(sel_w as f32))
                                    .h(px(sel_h as f32))
                                    .bg(highlight),
                            )
                        })
                        // 文本：左内距 10、24 行高垂直居中、ElideRight 截断
                        .child(
                            div()
                                .absolute()
                                .left(px(TABLE_CELL_TEXT_MARGIN as f32))
                                .top(px(0.))
                                .bottom(px(if show_grid { 1. } else { 0. }))
                                .flex()
                                .items_center()
                                .text_size(px(16.))
                                .line_height(px(TABLE_TEXT_LINE_HEIGHT as f32))
                                .text_color(if is_sel { highlighted_text } else { text_color })
                                .overflow_hidden()
                                .truncate()
                                .child(text),
                        )
                        // 网格线：cell 右 + 底 1px（画在选中之上——QTableView
                        // paintGrid 在 cell 之后；每 cell 右/底，含末列末行）
                        .when(show_grid, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .right(px(0.))
                                    .top(px(0.))
                                    .w(px(1.))
                                    .h_full()
                                    .bg(grid_color),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(0.))
                                    .bottom(px(0.))
                                    .w_full()
                                    .h(px(1.))
                                    .bg(grid_color),
                            )
                        })
                        .into_any_element()
                })
                .collect();
            let mut row = div()
                .id(row_id)
                .relative()
                .h(px(TABLE_ROW_HEIGHT as f32))
                .w(px(rows_stack_w as f32))
                .flex()
                .flex_row()
                .flex_shrink_0()
                .a11y_role(a11y::Role::Row)
                .a11y_id(a11y::id("table_row", &format!("{}/{}", id, r)))
                .a11y_selected(is_sel)
                .aria_position_in_set(r + 1)
                .aria_size_of_set(nrows)
                .children(cells);
            if interactive {
                let idx = r;
                let st_sel = state_ent.clone().unwrap();
                let on_sel = on_row_select.clone();
                row = row.cursor_pointer().on_click(move |_: &ClickEvent, w, cx| {
                    st_sel.update(cx, |s, cx| {
                        s.selected = Some(idx);
                        cx.notify();
                    });
                    if let Some(cb) = on_sel.as_ref() {
                        cb(&idx, w, cx);
                    }
                });
            }
            row_els.push(row.into_any_element());
        }

        let rows_stack = div()
            .flex()
            .flex_col()
            .w(px(rows_stack_w as f32))
            .children(row_els);

        // ---- 视口：自管滚动（无回弹，QTableView 真值）；无 state 静态平铺 ----
        let viewport_content = div().child(div().top(px(vis_shift as f32)).child(rows_stack));
        let viewport = div()
            .id(child_id(&id, "scroller"))
            .relative()
            .overflow_hidden()
            .bg(p.base().to_hsla())
            .when_some(self.view_height, |d, vh| d.h(px(vh as f32)))
            .when(interactive, |d| {
                let st_scroll = state_ent.clone().unwrap();
                d.on_scroll(move |event, _window, cx| {
                    let dy = match event.delta {
                        ScrollDelta::Pixels(pt) => f64::from(pt.y),
                        ScrollDelta::Lines(lines) => f64::from(lines.y) * 40.0,
                    };
                    st_scroll.update(cx, |s, s_cx| {
                        s.scroll_by(dy, nrows as f64 * TABLE_ROW_HEIGHT, view_h);
                        s_cx.notify();
                    });
                })
            })
            .child(viewport_content);

        let body = div()
            .flex()
            .flex_row()
            .when(!vheader_cells.is_empty(), |d| {
                // 行号列与视口同步滚动（同一 vis_shift）；末行下空区 = Window
                //（探针 #F8F8F8 窗底穿透，与视口空区的 Base 区分）。
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(vheader_w as f32))
                        .bg(p.window().to_hsla())
                        .child(
                            div()
                                .top(px(vis_shift as f32))
                                .flex()
                                .flex_col()
                                .children(vheader_cells),
                        ),
                )
            })
            .child(viewport);

        // 外框：StyledPanel|Sunken 1px（QTableView 缺省）；空区（末列右/末行下/
        // 表头段区外）= Window 透出、无网格无线（探针真值）；视口空区 = Base。
        div()
            .id(child_id(&id, "root"))
            .a11y_role(a11y::Role::Table)
            .a11y_id(a11y_id)
            .a11y_label(a11y_label)
            .w(px(self.width as f32))
            .border_1()
            .border_color(frame_color)
            .bg(p.window().to_hsla())
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(strip)
            .child(body)
            .into_any_element()
    }
}

// ---------------------------------------------------------------------------
// 测试（真值锚点）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::treeview::{SortIndicator, HEADER_SECTION_HEIGHT};

    #[test]
    fn tableview_metrics_truth() {
        // 段高 32 / 行高 32 / 缺省列宽 100 / 最小段宽 56 / 竖表头 18（探针）
        assert_eq!(TABLE_HEADER_HEIGHT, HEADER_SECTION_HEIGHT);
        assert_eq!(TABLE_ROW_HEIGHT, 32.0);
        assert_eq!(TABLE_DEFAULT_COL_WIDTH, 100.0);
        assert_eq!(TABLE_MIN_COL_WIDTH, 56.0);
        assert_eq!(TABLE_VHEADER_WIDTH, 18.0);
        assert_eq!(TABLE_FRAME_WIDTH, 1.0);
        assert_eq!(TABLE_CELL_TEXT_MARGIN, 10.0);
        assert_eq!(TABLE_TEXT_LINE_HEIGHT, 24.0);
    }

    #[test]
    fn separator_extent_inset_h_div_5() {
        // CE_HeaderSection：inset = h/5 整数除法；32 → (6, 20)（探针段内 6..25）
        assert_eq!(separator_extent(32.0), (6.0, 20.0));
        assert_eq!(separator_extent(36.0), (7.0, 22.0));
        assert_eq!(separator_extent(5.0), (1.0, 3.0));
    }

    #[test]
    fn cell_rect_minus_grid() {
        // visualItemRect 99×31（探针）；关网格全格
        assert_eq!(cell_content_size(100.0, 32.0, true), (99.0, 31.0));
        assert_eq!(cell_content_size(100.0, 32.0, false), (100.0, 32.0));
    }

    #[test]
    fn header_label_center_truth() {
        // 探针：有箭头列标签中心 w/2−12（[4, w−28)），无箭头正中（[4, w−4)）
        let (x, w) = header_label_rect(100.0, true);
        assert_eq!((x, x + w / 2.0), (4.0, 38.0));
        let (x, w) = header_label_rect(100.0, false);
        assert_eq!((x, x + w / 2.0), (4.0, 50.0));
    }

    #[test]
    fn sort_arrow_net_effect_not_inverted() {
        // 双反转净效果：升序 ⌃（Up）/ 降序 ⌄（Down）
        assert_eq!(sort_arrow_dir(SortOrder::Ascending), SortIndicator::Up);
        assert_eq!(sort_arrow_dir(SortOrder::Descending), SortIndicator::Down);
        assert_eq!(
            header_sort_indicators(Some((1, SortOrder::Descending)), 3),
            vec![
                SortIndicator::None,
                SortIndicator::Down,
                SortIndicator::None
            ]
        );
        assert_eq!(
            header_sort_indicators(None, 2),
            vec![SortIndicator::None; 2]
        );
    }

    #[test]
    fn next_sort_qt_cycle() {
        // Qt6 缺省：新列升序、同列 Asc↔Desc、不清除
        assert_eq!(next_sort(None, 0), (0, SortOrder::Ascending));
        assert_eq!(
            next_sort(Some((0, SortOrder::Ascending)), 0),
            (0, SortOrder::Descending)
        );
        assert_eq!(
            next_sort(Some((0, SortOrder::Descending)), 0),
            (0, SortOrder::Ascending)
        );
        assert_eq!(
            next_sort(Some((0, SortOrder::Descending)), 1),
            (1, SortOrder::Ascending)
        );
    }

    #[test]
    fn boundaries_and_grips() {
        // 边界 = Σw[0..=i]；grip 居中于边界；命中 ±tol
        let w = vec![100.0, 100.0, 100.0];
        assert_eq!(section_boundaries(&w), vec![100.0, 200.0, 300.0]);
        assert_eq!(resize_grip_positions(&w, 6.0), vec![97.0, 197.0, 297.0]);
        assert_eq!(column_at_boundary(&w, 198.0, 3.0), Some(1));
        assert_eq!(column_at_boundary(&w, 210.0, 3.0), None);
        assert_eq!(column_at_boundary(&w, 55.0, 3.0), None);
    }

    #[test]
    fn col_width_clamp() {
        assert_eq!(
            clamp_col_width(20.0, TABLE_MIN_COL_WIDTH, TABLE_MAX_COL_WIDTH),
            56.0
        );
        assert_eq!(
            clamp_col_width(200.0, TABLE_MIN_COL_WIDTH, TABLE_MAX_COL_WIDTH),
            200.0
        );
    }

    #[test]
    fn scroll_and_visible_rows() {
        // 钳位 [0, max(0, c−v)]；QTableView 无越界回弹
        assert_eq!(scroll_clamp(-5.0, 160.0, 100.0), 0.0);
        assert_eq!(scroll_clamp(80.0, 160.0, 100.0), 60.0);
        assert_eq!(scroll_clamp(10.0, 50.0, 100.0), 0.0);
        // 可见窗口：offset 40 → 行 1..=4（视口 100 含 3.125 行 → ceil 4）
        assert_eq!(visible_row_range(40.0, 100.0, 32.0, 10), (1, 5));
        assert_eq!(visible_row_range(0.0, 100.0, 32.0, 2), (0, 2));
        assert_eq!(visible_row_range(100.0, 100.0, 32.0, 0), (0, 0));
    }

    #[test]
    fn state_widths_effective_and_ensure() {
        let mut s = TableViewState::default();
        assert_eq!(s.effective_widths(3), vec![100.0; 3]);
        s.ensure_widths(3);
        s.resize_col(1, 200.0);
        assert_eq!(s.effective_widths(3), vec![100.0, 200.0, 100.0]);
        s.resize_col(1, 10.0); // 钳到最小 56
        assert_eq!(s.widths[1], 56.0);
        s.ensure_widths(4); // 补全新列
        assert_eq!(s.effective_widths(4), vec![100.0, 56.0, 100.0, 100.0]);
    }
}
