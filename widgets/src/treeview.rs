//! DTK 树视图族（T16，T45 逐控件校准）——DBackgroundGroup / DGroupBox /
//! DTreeView / DHeaderView。
//!
//! 真值来源（T45 探针 `tools/probe/t45_tree.cpp` 逐像素实测 + dtkwidget 源码）：
//! - DBackgroundGroup（dbackgroundgroup.cpp）：容器把子项位置分四态
//!   OnlyOne/Beginning/Middle/End，逐项绘 PE_ItemBackground（dstyle.cpp L1089）——
//!   垂直布局首项上圆角、末项下圆角、中项直角；水平布局首项左圆角、末项右圆角；
//!   背景色 = palette Base（构造 setBackgroundRole(Base) 且 useWidgetBackground=true
//!   把 Base 刷入 DPalette::ItemBackground）；子项背景矩形外扩 itemMargins
//!   （实测 8），布局间距 = margins 左+右（水平）/上+下（垂直）
//!   + PM_Layout*Spacing（普通 5/紧凑 2，DSizeModeHelper）→ 相邻背景间净距 5，
//!   探针实测（light 白底/dark #282828，gap 5px，圆角 8）。
//! - DGroupBox = QGroupBox（dwidgetstype.h typedef）：背景 = ItemBackground
//!   （light #00000007/dark #FFFFFF0C）合成在 Window 上（实测 light #F1F1F1/
//!   dark #2F2F2F）、radius 8、无描边；背景矩形 y = label.height/2 起
//!   （label 高 24 → y12，探针 frame=(0,12,280,88)）；标签 x=10、行高 24、
//!   文本 16px windowText 垂直居中；内容顶 y=25（=label.height+1）。
//! - DTreeView = QTreeView（typedef）+ 示例所用 plain QStyledItemDelegate
//!   （T63 复核：collections 示例 DTreeViewExample 即普通 delegate + 行 sizeHint 36；
//!   官方示例 6.7.52 实机 + 逐像素探针复核）：itemRect = visualRect，x 从
//!   (depth+1)*缩进 起（QTreeView 分支格占 depth*缩进）、宽 = 视口宽−缩进×层；
//!   委托文本区 = chameleon SE_ItemViewItemText = itemRect ± FrameRadius
//!   （普通 8/紧凑 6），displayAlignment 默认 Left|VCenter（探针 129）→ 文本
//!   左对齐 pen = item.x + radius；垂直居中。
//!   行背景（PE_PanelItemViewRow/PE_PanelItemViewItem QTreeView 分支）：常态
//!   无背景（模型 BackgroundRole 由 plain delegate 渲染为不可见——示例中
//!   friend 项设了 AlternateBase 也无灰带，实机像素证实）；hover = Midlight
//!   （light #E5E5E5）全行宽全行高圆角 8；选中 = 全行宽全行高圆角 8
//!   Highlight（视图有焦点 = Active 组 light #1F6EE7/dark #024CCA；无焦点 =
//!   Inactive 组 light #75A5ED/dark #173466；裸会话回落 #0081FF/#63B0FC 实测）。
//!   分支指示 QCommonStyle PE_IndicatorBranch：无折叠线、仅箭头（1px
//!   windowText 折线，选中反白 HighlightedText）——收起 ›（包盒 7×10）/
//!   展开 ⌄（包盒 9×4），居中于 缩进×行高 分支格（实测 › glyph 中心 =
//!   depth*缩进 + 缩进/2）。
//!   DTreeView 默认 StyledPanel 1px 边框（palette Dark：light #E3E3E3/
//!   dark #414141）；示例 setFrameShape(NoFrame) → gallery 页走无边框。
//! - DHeaderView = QHeaderView（typedef）：自然段高 32（sizeHint 实测）、段底
//!   色 = Base（light #FFFFFF/dark #202020 像素真值）、hover/pressed **无底色
//!   变化**；段间分隔 1px（light #E5E5E5/dark #333333）y6..28、整行底线 1px
//!   同色 y31；文本 16px windowText **居中**（带箭头段在「段宽-25」区内居中，
//!   实测 sec0 label=0..125 内 ink 47..78）；排序箭头 12×11 右缘距段右 8、
//!   垂直居中，**不反画：SortUp→⌃、SortDown→⌄**（dstyle.cpp PE_Indicator-
//!   HeaderArrow 的反画注释在 QCommonStyle CE_HeaderLabel 实绘路径中未生效，
//!   SortUp/SortDown 双向 grab 实证）。

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, point, px, AnyElement, App, ClickEvent, ElementId, Entity, Hsla, IntoElement,
    PathBuilder, RenderOnce, SharedString, Window,
};

use theme::color::DtkColor;
use theme::state::SizeMode;
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};
use crate::buttons::{child_id, frame_radius_for};
use crate::listview::{CornerRadii, ItemPosition};
use crate::motion::{IndicatorRect, SelectionIndicator};

// ---------------------------------------------------------------------------
// 真值纯函数（单测锚点）
// ---------------------------------------------------------------------------

/// 树缩进/级（QTreeView 默认 indentation；分支格宽 = 缩进）。
pub const TREE_INDENT: f64 = 20.0;
/// 树行高（DStyledItemDelegate 默认 sizeHint 实测 40；collections 示例对
/// 全部项显式 setSizeHint(_, 36)）。
pub const TREE_ROW_HEIGHT: f64 = 40.0;
/// 委托文本区内缩（chameleon SE_ItemViewItemText = itemRect ± PM_FrameRadius：
/// 普通 8/紧凑 6；displayAlignment 默认 Left|VCenter → pen = item.x + inset，
/// 官方示例实机 ink 复核 depth0 = item.x+10（8+字形侧承）、depth1 同规律）。
pub const TREE_TEXT_INSET: f64 = 8.0;
/// 分支箭头半幅（chameleon PE_IndicatorBranch 折线实测：› 路径 4×6 → 墨迹 5×8、
/// ⌄ 路径 8×4 → 墨迹 10×6，1px 折线居中于 20×40 分支格）。
pub const BRANCH_ARROW_HW_RIGHT: f64 = 2.0;
pub const BRANCH_ARROW_HH_RIGHT: f64 = 3.0;
pub const BRANCH_ARROW_HW_DOWN: f64 = 4.0;
pub const BRANCH_ARROW_HH_DOWN: f64 = 2.0;
/// 表头段高（QHeaderView sizeHint 自然高实测 32，非旧基线 36）。
pub const HEADER_SECTION_HEIGHT: f64 = 32.0;
/// 表头文本标签区（QCommonStyle SE_HeaderLabel：rect 四边内缩 PM_HeaderMargin=4；
/// 有排序箭头时再减 `h/2 + 2*margin = 24` → 标签宽 w−32、中心 w/2−12。
/// PM_HeaderMargin 在 DTK 为 4（QCommonStyle 默认 2）。
pub const HEADER_LABEL_MARGIN: f64 = 4.0;
pub const HEADER_ARROW_ZONE: f64 = 24.0;
/// 排序箭头包盒（chameleon SE_HeaderArrow 实测 12×12，右缘距段右 PM_HeaderMargin*2=8，
/// 垂直居中 y=10；盒内折线半幅 5×3 → 墨迹 11×6，apex y=655.5 / 臂 y=661.5 @段顶 643）。
pub const HEADER_ARROW_W: f64 = 12.0;
pub const HEADER_ARROW_H: f64 = 12.0;
pub const HEADER_ARROW_MARGIN: f64 = 8.0;
/// 段间分隔线：y6..25（高 20，上距 6 下距 6 含底线）；底线 1px（y31）、
/// 只铺到段尾（段宽总和，不铺满容器余白）。
pub const HEADER_SEPARATOR_TOP: f64 = 6.0;
pub const HEADER_SEPARATOR_H: f64 = 20.0;
/// 分隔/底线像素真值（QCommonStyle 段绘制，非 FrameBorder：light #E5E5E5/
/// dark #333333）。
pub const HEADER_SEPARATOR_LIGHT: &str = "#E5E5E5";
pub const HEADER_SEPARATOR_DARK: &str = "#333333";
/// 表头段底像素真值（light = Base #FFFFFF；dark #202020 非 Base #282828）。
pub const HEADER_SECTION_BG_DARK: &str = "#202020";
/// GroupBox 圆角（= PM_FrameRadius）。
pub const GROUPBOX_RADIUS: f64 = 8.0;
/// GroupBox 标签 x（探针 ink x10..41 → pen x=10）。
pub const GROUPBOX_LABEL_X: f64 = 10.0;
/// GroupBox 标签行高（SC_GroupBoxLabel 高 24，背景 y = 24/2 = 12）。
pub const GROUPBOX_LABEL_HEIGHT: f64 = 24.0;

/// 布局间距（PM_Layout*Spacing：DSizeModeHelper 普通 5/紧凑 2）。
pub fn layout_spacing_for(mode: SizeMode) -> f64 {
    crate::sizemode::layout_spacing(mode)
}

/// 背景组默认 itemMargins（layout contentsMargins = PM_Layout*Margin = FrameRadius）。
pub fn group_margins_default(mode: SizeMode) -> (f64, f64, f64, f64) {
    let r = frame_radius_for(mode);
    (r, r, r, r)
}

/// 背景组布局间距（updateLayoutSpacing：margins 左+右/上+下 + PM_Layout*Spacing）。
pub fn group_item_spacing(margins: (f64, f64, f64, f64), horizontal: bool, mode: SizeMode) -> f64 {
    let (l, t, r, b) = margins;
    let s = layout_spacing_for(mode);
    if horizontal {
        l + r + s
    } else {
        t + b + s
    }
}

/// 背景组四角圆角（PE_ItemBackground 分段：垂直首上/末下；水平首左/末右；中项直角）。
pub fn group_corner_radii(pos: ItemPosition, horizontal: bool, mode: SizeMode) -> CornerRadii {
    let r = frame_radius_for(mode);
    match pos {
        ItemPosition::OnlyOne => CornerRadii { tl: r, tr: r, br: r, bl: r },
        ItemPosition::Beginning => {
            if horizontal {
                CornerRadii { tl: r, tr: 0.0, br: 0.0, bl: r }
            } else {
                CornerRadii { tl: r, tr: r, br: 0.0, bl: 0.0 }
            }
        }
        ItemPosition::Middle => CornerRadii::default(),
        ItemPosition::End => {
            if horizontal {
                CornerRadii { tl: 0.0, tr: r, br: r, bl: 0.0 }
            } else {
                CornerRadii { tl: 0.0, tr: 0.0, br: r, bl: r }
            }
        }
    }
}

/// GroupBox 内容顶 y（SC_GroupBoxContents 实测 25 = label.height + 1）。
pub fn groupbox_top_padding(has_title: bool) -> f64 {
    if has_title {
        GROUPBOX_LABEL_HEIGHT + 1.0
    } else {
        0.0
    }
}

/// GroupBox 背景起点 y（= label.height / 2，探针 frame=(0,12,280,88)）。
pub fn groupbox_background_y(has_title: bool) -> f64 {
    if has_title {
        GROUPBOX_LABEL_HEIGHT / 2.0
    } else {
        0.0
    }
}

/// 排序指示（QStyleOptionHeader::SortState 语义化）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortIndicator {
    #[default]
    None,
    /// SortUp（升序）
    Up,
    /// SortDown（降序）
    Down,
}

/// 分支/排序折线方向（PE_IndicatorArrowUp/Down/Right 同名语义）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChevronDir {
    Up,
    Down,
    Left,
    Right,
}

/// 排序箭头方向（T45 实测**不反画**：QCommonStyle CE_HeaderLabel 直绘
/// PE_IndicatorArrowUp/Down，dstyle PE_IndicatorHeaderArrow 的反画分支在该
/// 路径未生效——SortUp 画 ⌃、SortDown 画 ⌄；None 不画）。
pub fn header_sort_arrow(sort: SortIndicator) -> Option<ChevronDir> {
    match sort {
        SortIndicator::None => None,
        SortIndicator::Up => Some(ChevronDir::Up),
        SortIndicator::Down => Some(ChevronDir::Down),
    }
}

/// 折线三点（1px 折线；以中心 (cx,cy) 与半幅 (hw,hh) 参数化，几何来自
/// T45 探针包盒实测：分支 › 7×10 / ⌄ 9×4，表头 12×11 矩形半幅绘制）。
pub fn chevron_points(dir: ChevronDir, cx: f64, cy: f64, hw: f64, hh: f64) -> [(f64, f64); 3] {
    match dir {
        // ⌃：臂在下、尖朝上
        ChevronDir::Up => [(cx - hw, cy + hh), (cx, cy - hh), (cx + hw, cy + hh)],
        // v：臂在上、尖朝下
        ChevronDir::Down => [(cx - hw, cy - hh), (cx, cy + hh), (cx + hw, cy - hh)],
        // ›：臂在左、尖朝右
        ChevronDir::Right => [(cx - hw, cy - hh), (cx + hw, cy), (cx - hw, cy + hh)],
        // ‹：臂在右、尖朝左
        ChevronDir::Left => [(cx + hw, cy - hh), (cx - hw, cy), (cx + hw, cy + hh)],
    }
}

/// 分支格（20×40）内箭头参数：收起 › / 展开 ⌄（中心 = 格中心）。
pub fn branch_arrow(dir: ChevronDir, cx: f64, cy: f64) -> [(f64, f64); 3] {
    match dir {
        ChevronDir::Right => {
            chevron_points(dir, cx, cy, BRANCH_ARROW_HW_RIGHT, BRANCH_ARROW_HH_RIGHT)
        }
        _ => chevron_points(dir, cx, cy, BRANCH_ARROW_HW_DOWN, BRANCH_ARROW_HH_DOWN),
    }
}

// ---------------------------------------------------------------------------
// 树模型
// ---------------------------------------------------------------------------

/// 树节点（标签 + 子节点）。
#[derive(Clone, Debug)]
pub struct TreeNode {
    pub label: SharedString,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    pub fn leaf(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), children: Vec::new() }
    }

    pub fn branch(label: impl Into<SharedString>, children: Vec<TreeNode>) -> Self {
        Self { label: label.into(), children }
    }
}

/// 展平后的可见行（前序遍历 id；分支 id 即其编号，展开集合以此为键）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatRow {
    /// 前序遍历稳定编号。
    pub id: usize,
    pub depth: usize,
    pub is_branch: bool,
    pub label: SharedString,
}

/// 树展平（前序遍历 id 对全部节点分配、与展开状态无关——展开/收起后 id 不漂移，
/// 对齐 QPersistentModelIndex 语义；仅可见链路入行）。
pub fn flatten_tree(nodes: &[TreeNode], expanded: &std::collections::HashSet<usize>) -> Vec<FlatRow> {
    let mut rows = Vec::new();
    let mut counter = 0usize;
    walk(nodes, 0, true, expanded, &mut counter, &mut rows);
    rows
}

/// 选中条矩形（相对树内容区：x=0、y=可见行下标×行高、宽=内容宽、高=行高）。
/// 选中 id 不在可见链路（被折叠隐藏）/无选中时返回 `None`（指示器不挂载）。
pub fn tree_selection_rect(
    rows: &[FlatRow],
    selected: Option<usize>,
    row_h: f64,
    width: f64,
) -> Option<IndicatorRect> {
    let index = selected.and_then(|id| rows.iter().position(|r| r.id == id))?;
    Some(IndicatorRect::new(
        0.0,
        index as f32 * row_h as f32,
        width as f32,
        row_h as f32,
    ))
}

fn walk(
    nodes: &[TreeNode],
    depth: usize,
    visible: bool,
    expanded: &std::collections::HashSet<usize>,
    counter: &mut usize,
    rows: &mut Vec<FlatRow>,
) {
    for n in nodes {
        let id = *counter;
        *counter += 1;
        let is_branch = !n.children.is_empty();
        let open = is_branch && expanded.contains(&id);
        if visible {
            rows.push(FlatRow { id, depth, is_branch, label: n.label.clone() });
        }
        walk(&n.children, depth + 1, visible && open, expanded, counter, rows);
    }
}

// ---------------------------------------------------------------------------
// 折线（分支指示 / 排序箭头共用绘制）
// ---------------------------------------------------------------------------

/// 折线绘制：包盒内以 (cx, cy) 为中心画三点折线（cx/cy 为包盒内坐标）。
/// `size` 为 (宽, 高) 包盒，points 已按包盒坐标给出。
fn chevron_at(dir: ChevronDir, box_w: f64, box_h: f64, hw: f64, hh: f64, color: Hsla) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            // Path 用窗口绝对坐标，须加 origin；折线在包盒内居中
            let ox = f32::from(bounds.origin.x) + (f32::from(bounds.size.width) - box_w as f32) / 2.0;
            let oy = f32::from(bounds.origin.y) + (f32::from(bounds.size.height) - box_h as f32) / 2.0;
            let pts = chevron_points(dir, box_w / 2.0, box_h / 2.0, hw, hh);
            let mut b = PathBuilder::stroke(px(1.0));
            b.move_to(point(px(pts[0].0 as f32 + ox), px(pts[0].1 as f32 + oy)));
            b.line_to(point(px(pts[1].0 as f32 + ox), px(pts[1].1 as f32 + oy)));
            b.line_to(point(px(pts[2].0 as f32 + ox), px(pts[2].1 as f32 + oy)));
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size_full()
}

// ---------------------------------------------------------------------------
// DBackgroundGroup
// ---------------------------------------------------------------------------

/// `DBackgroundGroup`：把一组子控件视为整体，逐项绘 PE_ItemBackground 圆角底
/// （垂直/水平分段；背景色 = palette Base，`window_background` 切 Window——
/// collections 示例即 setBackgroundRole(Window)，light #F8F8F8）。子项背景
/// 外扩 itemMargins；`item_spacing` 覆写布局间距（示例 setItemSpacing(1)）。
/// （含 AnyElement 子项，不可 Clone。）
#[derive(gpui_kit::IntoElement)]
pub struct BackgroundGroup {
    id: ElementId,
    direction_h: bool,
    children: Vec<AnyElement>,
    item_margins: (f64, f64, f64, f64),
    item_spacing: Option<f64>,
    window_background: bool,
    width: Option<f64>,
}

impl BackgroundGroup {
    pub fn new(id: impl Into<ElementId>, children: Vec<AnyElement>) -> Self {
        Self {
            id: id.into(),
            direction_h: false,
            children,
            item_margins: (0.0, 0.0, 0.0, 0.0),
            item_spacing: None,
            window_background: false,
            width: None,
        }
    }

    /// 水平布局（默认垂直；QBoxLayout LeftToRight 语义）。
    pub fn horizontal(mut self) -> Self {
        self.direction_h = true;
        self
    }

    /// itemMargins（默认应传 [`group_margins_default`]；Qt 默认取自 layout contentsMargins）。
    pub fn item_margins(mut self, l: f64, t: f64, r: f64, b: f64) -> Self {
        self.item_margins = (l, t, r, b);
        self
    }

    /// setItemSpacing 覆写（<0 语义为按 PM_Layout*Spacing + margins 推导）。
    pub fn item_spacing(mut self, spacing: f64) -> Self {
        self.item_spacing = Some(spacing);
        self
    }

    /// setBackgroundRole(QPalette::Window)（默认 Base）。
    pub fn window_background(mut self) -> Self {
        self.window_background = true;
        self
    }

    pub fn width(mut self, w: f64) -> Self {
        self.width = Some(w);
        self
    }
}

impl RenderOnce for BackgroundGroup {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let mode = cx.dtk_theme().size_mode();
        let id = self.id.clone();
        let n = self.children.len();
        let (ml, mt, mr, mb) = self.item_margins;
        let base = if self.window_background { p.window() } else { p.base() }.to_hsla();
        let gap = self
            .item_spacing
            .unwrap_or_else(|| group_item_spacing(self.item_margins, self.direction_h, mode));

        let items: Vec<gpui_kit::AnyElement> = self
            .children
            .into_iter()
            .enumerate()
            .map(|(i, child)| {
                let pos = crate::listview::item_position(i, n);
                let radii = group_corner_radii(pos, self.direction_h, mode);
                div()
                    .relative()
                    .flex_shrink_0()
                    .child(
                        // 背景外扩 itemMargins（option.rect += QMargins）
                        div()
                            .absolute()
                            .left(px(-(ml as f32)))
                            .top(px(-(mt as f32)))
                            .right(px(-(mr as f32)))
                            .bottom(px(-(mb as f32)))
                            .bg(base)
                            .rounded_tl(px(radii.tl as f32))
                            .rounded_tr(px(radii.tr as f32))
                            .rounded_br(px(radii.br as f32))
                            .rounded_bl(px(radii.bl as f32)),
                    )
                    .child(child)
                    .into_any_element()
            })
            .collect();

        // Qt 布局语义：layout contentsMargins = itemMargins → 子项内缩 margins、
        // 背景矩形（外扩 margins）恰好铺满容器；项间 spacing = margins 相邻和 +
        // PM_Layout*Spacing → 相邻背景净距 = spacing（普通 5/紧凑 2）。
        let mut stack = if self.direction_h {
            div().flex().flex_row()
        } else {
            div().flex().flex_col()
        };
        stack = stack
            .pt(px(mt as f32))
            .pb(px(mb as f32))
            .pl(px(ml as f32))
            .pr(px(mr as f32))
            .gap(px(gap as f32));
        if let Some(w) = self.width {
            stack = stack.w(px(w as f32));
        }
        div()
            .id(id)
            .flex()
            .flex_col()
            .items_start()
            .child(stack.children(items))
    }
}

// ---------------------------------------------------------------------------
// DGroupBox
// ---------------------------------------------------------------------------

/// `DGroupBox`：背景 = ItemBackground 合成 Window（T45 实测 light #F1F1F1/
/// dark #2F2F2F，radius 8 无描边、y = label.height/2 起）+ 标签（x=10、行高 24、
/// 16px windowText）+ 内容（顶 = label.height + 1）。
/// （含 AnyElement 子项，不可 Clone。）
#[derive(gpui_kit::IntoElement)]
pub struct GroupBox {
    id: ElementId,
    title: Option<SharedString>,
    children: Vec<AnyElement>,
    width: f64,
    content_padding: f64,
}

impl GroupBox {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: Some(title.into()),
            children: Vec::new(),
            width: 280.0,
            content_padding: 0.0,
        }
    }

    /// 内容内边距（QML padding=0，此为陈列辅助）。
    pub fn content_padding(mut self, v: f64) -> Self {
        self.content_padding = v;
        self
    }

    pub fn width(mut self, w: f64) -> Self {
        self.width = w;
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }
}

impl RenderOnce for GroupBox {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let id = self.id.clone();
        let has_title = self.title.as_ref().map_or(false, |t| !t.is_empty());
        let bg_y = groupbox_background_y(has_title);
        let top_pad = groupbox_top_padding(has_title);
        // 背景 = ItemBackground（light #00000007/dark #FFFFFF0C）合成在 Window 上
        // （T45 探针实测 light #F1F1F1/dark #2F2F2F，radius 8、无描边）
        let bg = theme::color::blend_color(p.window(), p.item_background()).to_hsla();
        let window_text = p.window_text().to_hsla();
        let title = self.title.unwrap_or_default();
        // Qt QGroupBox sizeHint = 内容矩形(115) + 1（尺寸探测 280×116，SC_GroupBoxContents
        // 顶 25 + 按钮 80 + 底 margin 10 = 115，末尾多 1 行）→ 有标题时底距 +1。
        let bottom_pad = self.content_padding + if has_title { 1.0 } else { 0.0 };

        div()
            .id(id)
            .relative()
            .w(px(self.width as f32))
            .child(
                // 背景：y = label.height/2 起，全宽圆角 8、无描边
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(bg_y as f32))
                    .bottom(px(0.))
                    .w_full()
                    .bg(bg)
                    .rounded(px(GROUPBOX_RADIUS as f32)),
            )
            .when(has_title, |d| {
                d.child(
                    // 标签：x=10、行高 24、16px windowText 垂直居中
                    div()
                        .absolute()
                        .left(px(GROUPBOX_LABEL_X as f32))
                        .top(px(0.))
                        .h(px(GROUPBOX_LABEL_HEIGHT as f32))
                        .flex()
                        .items_center()
                        .text_size(px(16.))
                        .text_color(window_text)
                        .child(title),
                )
            })
            .child(
                // 内容：顶 = label.height + 1（SC_GroupBoxContents 实测 y25）
                div()
                    .relative()
                    .pt(px(top_pad as f32))
                    .px(px(self.content_padding as f32))
                    .pb(px(bottom_pad as f32))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(self.children),
            )
    }
}

// ---------------------------------------------------------------------------
// DTreeView
// ---------------------------------------------------------------------------

/// 树视图状态（调用方持有，滚轮/点击事件写入，与 `ListViewState` 同一模式）。
#[derive(Clone, Debug, Default)]
pub struct TreeViewState {
    /// 展开的分支节点 id（前序遍历编号）。
    pub expanded: std::collections::HashSet<usize>,
    /// 当前选中行 id。
    pub selected: Option<usize>,
    /// 视图是否持有焦点（Qt 点击视图即获焦；选中色随 Active/Inactive 组切换）。
    pub focused: bool,
}

/// `DTreeView`：缩进树（分支 1px 折线指示，收起 ›/展开 ⌄；行走 plain
/// QStyledItemDelegate：hover Midlight 全行圆角 8 / 选中 Highlight 全行
/// 圆角 8，常态无背景——T63 官方示例 + 逐像素复核）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct TreeView {
    id: ElementId,
    tree: Vec<TreeNode>,
    state: Entity<TreeViewState>,
    width: f64,
    row_height: f64,
    frame: bool,
    on_select: Option<Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>>,
}

impl TreeView {
    pub fn new(id: impl Into<ElementId>, tree: Vec<TreeNode>, state: &Entity<TreeViewState>) -> Self {
        Self {
            id: id.into(),
            tree,
            state: state.clone(),
            width: 280.0,
            row_height: TREE_ROW_HEIGHT,
            frame: true,
            on_select: None,
        }
    }

    pub fn width(mut self, w: f64) -> Self {
        self.width = w;
        self
    }

    /// 行高（默认 [`TREE_ROW_HEIGHT`]；collections 示例对各项显式设 36）。
    pub fn row_height(mut self, h: f64) -> Self {
        self.row_height = h;
        self
    }

    /// 是否绘制 StyledPanel 1px 边框（QTreeView 默认有；示例 setFrameShape(NoFrame)）。
    pub fn frame(mut self, frame: bool) -> Self {
        self.frame = frame;
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for TreeView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let mode = cx.dtk_theme().size_mode();
        let id = self.id.clone();
        let st = self.state.read(cx);
        let (expanded, selected, focused) = (st.expanded.clone(), st.selected, st.focused);
        let rows = flatten_tree(&self.tree, &expanded);
        // 选中带两态：视图有焦点 = Active Highlight；无焦点 = Inactive 组
        // （generatePaletteColor 派生，light #1F6EE7→#75A5ED；chameleon 用
        // QPalette::Highlight 刷 cg 组，T63 实测裸会话 #0081FF→#63B0FC 同规律）。
        let highlight = if focused {
            p.highlight().to_hsla()
        } else {
            p.q(theme::palette::ColorGroup::Inactive, theme::palette::Role::Highlight)
                .to_hsla()
        };
        let highlighted_text = p.highlighted_text().to_hsla();
        let text_color = p.window_text().to_hsla();
        // hover = QPalette::Midlight（chameleon PE_PanelItemViewRow QTreeView 分支；
        // T63 实测 light #E5E5E5 全行圆角 8，无顶边内缩）
        let hover_color = p.q(theme::palette::ColorGroup::Normal, theme::palette::Role::Midlight).to_hsla();
        // QTreeView 1px StyledPanel 边框（PE_Frame，palette Dark：light #E3E3E3/dark #414141）
        let frame = p.q(theme::palette::ColorGroup::Normal, theme::palette::Role::Dark).to_hsla();
        let radius = frame_radius_for(mode);
        let on_select = self.on_select.clone();
        let state = self.state.clone();
        let row_h = self.row_height;
        let a11y_id = a11y::id("tree", &id.to_string());
        let a11y_label = a11y::label(a11y::KEY_TREE);

        // 选中条：容器级绝对定位层（行之下），选中变化时四维 spring 滑动
        //（SelectionIndicator；reduce_motion 直接落位、收敛即停帧）。
        // 宽度 = 内容宽（StyledPanel 边框内缩 1px×frame）。
        let content_w = self.width - if self.frame { 2.0 } else { 0.0 };
        let indicator = tree_selection_rect(&rows, selected, row_h, content_w).map(|rect| {
            SelectionIndicator::new(child_id(&id, "selection-indicator"), rect, highlight)
                .radius(radius as f32)
        });

        let rows_el: Vec<gpui_kit::AnyElement> = rows
            .into_iter()
            .map(|row| {
                let is_sel = selected == Some(row.id);
                let row_id = child_id(&id, SharedString::from(format!("row-{}", row.id)));
                let group_name = SharedString::from(format!("{}-row-{}", id, row.id));
                let row_a11y_id = a11y::id("tree_item", &row_id.to_string());
                let row_label = row.label.clone();
                let on_select = on_select.clone();
                let state = state.clone();
                let is_branch = row.is_branch;
                let nid = row.id;
                let dir = if expanded.contains(&row.id) { ChevronDir::Down } else { ChevronDir::Right };
                let (arrow_hw, arrow_hh) = if dir == ChevronDir::Down {
                    (BRANCH_ARROW_HW_DOWN, BRANCH_ARROW_HH_DOWN)
                } else {
                    (BRANCH_ARROW_HW_RIGHT, BRANCH_ARROW_HH_RIGHT)
                };
                // itemRect = visualRect：x = (depth+1)*缩进（分支格占其前 depth*缩进）；
                // 文本区 = chameleon SE_ItemViewItemText = itemRect ± radius，
                // displayAlignment Left|VCenter → pen = item.x + radius（左对齐）。
                let item_left = (row.depth + 1) as f64 * TREE_INDENT;
                let arrow_left = row.depth as f64 * TREE_INDENT;
                let pen_x = item_left + radius;

                div()
                    .id(row_id)
                    .a11y_role(a11y::Role::TreeItem)
                    .a11y_id(row_a11y_id)
                    .a11y_label(row_label)
                    .a11y_selected(is_sel)
                    .aria_level(row.depth + 1)
                    .when(is_branch, |d| d.a11y_expanded(expanded.contains(&row.id)))
                    .group(group_name.clone())
                    .relative()
                    .w_full()
                    .h(px(row_h as f32))
                    .cursor_pointer()
                    .on_click({
                        // 分支行：切换展开（QTreeView expandAll 语义单点版）；
                        // 点击视图即获焦（选中色随之切 Active 组）；同时交给
                        // on_select（Qt 点击分支亦选中）
                        let on_select = on_select.clone();
                        move |_: &ClickEvent, w, cx| {
                            if is_branch {
                                state.update(cx, |s, cx| {
                                    if !s.expanded.remove(&nid) {
                                        s.expanded.insert(nid);
                                    }
                                    s.focused = true;
                                    cx.notify();
                                });
                            } else {
                                state.update(cx, |s, cx| {
                                    s.focused = true;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &on_select {
                                cb(&nid, w, cx);
                            }
                        }
                    })
                    // hover：Midlight 全行圆角 radius（常态无背景带；选中行
                    // hover 为 lighter(120) 混色，交互瞬时态，陈列从简不画）
                    .when(!is_sel, |d| {
                        d.child(
                            div().absolute().left(px(0.)).top(px(0.))
                                .bottom(px(0.)).right(px(0.)).bg(hover_color)
                                .rounded(px(radius as f32))
                                .opacity(0.)
                                .group_hover(group_name.clone(), |s| s.opacity(1.)),
                        )
                    })
                    // 分支格：depth*缩进 起、缩进宽、行高（叶子不画）；选中反白
                    .when(is_branch, |d| {
                        d.child(
                            div().absolute().left(px(arrow_left as f32)).top(px(0.))
                                .w(px(TREE_INDENT as f32)).h_full()
                                .child(chevron_at(
                                    dir, TREE_INDENT, row_h, arrow_hw, arrow_hh,
                                    if is_sel { highlighted_text } else { text_color },
                                )),
                        )
                    })
                    // 文本层：pen = item.x + radius 左对齐、垂直居中（内容矩形
                    // 去 margins(10,8,10,8)）
                    .child(
                        div()
                            .absolute()
                            .left(px(pen_x as f32))
                            .top(px(8.))
                            .bottom(px(8.))
                            .flex()
                            .items_center()
                            .text_size(px(16.))
                            .text_color(if is_sel { highlighted_text } else { text_color })
                            .child(row.label),
                    )
                    .into_any_element()
            })
            .collect();

        let mut tree = div()
            .id(id)
            .a11y_role(a11y::Role::Tree)
            .a11y_id(a11y_id)
            .a11y_label(a11y_label)
            .relative()
            .w(px(self.width as f32))
            .flex()
            .flex_col()
            // 视口底色 = Base（QTreeView viewport 背景；分支格透出 Base，
            // light #FFFFFF / dark #282828）
            .bg(p.base().to_hsla())
            .children(indicator);
        if self.frame {
            tree = tree.border_1().border_color(frame);
        }
        tree.children(rows_el)
    }
}

// ---------------------------------------------------------------------------
// DHeaderView
// ---------------------------------------------------------------------------

/// `DHeaderView`：表头行（段高 36、1px FrameBorder 分隔、排序箭头反画真值；
/// 点击段循环 None→Up→Down，状态由调用方持有）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct HeaderView {
    id: ElementId,
    sections: Vec<(SharedString, f64)>,
    sorts: Vec<SortIndicator>,
    on_section_click: Option<Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>>,
}

impl HeaderView {
    pub fn new(id: impl Into<ElementId>, sections: Vec<(SharedString, f64)>) -> Self {
        let n = sections.len();
        Self {
            id: id.into(),
            sections,
            sorts: vec![SortIndicator::None; n],
            on_section_click: None,
        }
    }

    /// 各段排序指示（长度应与段数一致，缺省 None）。
    pub fn sorts(mut self, sorts: Vec<SortIndicator>) -> Self {
        self.sorts = sorts;
        self
    }

    pub fn on_section_click(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_section_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for HeaderView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let id = self.id.clone();
        let dark = cx.dtk_is_dark();
        let text_color = p.window_text().to_hsla();
        // 段底/分隔线像素真值：段底 light=Base #FFFFFF / dark #202020；
        // 分隔与底线 light #E5E5E5 / dark #333333（非 FrameBorder/非 Button）
        let section_bg = if dark {
            DtkColor::from_hex(HEADER_SECTION_BG_DARK).unwrap().to_hsla()
        } else {
            p.base().to_hsla()
        };
        let sep = DtkColor::from_hex(if dark { HEADER_SEPARATOR_DARK } else { HEADER_SEPARATOR_LIGHT })
            .unwrap()
            .to_hsla();
        let on_click = self.on_section_click.clone();
        let n = self.sections.len();
        let sections_total_w: f64 = self.sections.iter().map(|(_, w)| w).sum();

        let cells: Vec<gpui_kit::AnyElement> = self
            .sections
            .into_iter()
            .enumerate()
            .map(|(i, (label, w))| {
                let sort = self.sorts.get(i).copied().unwrap_or_default();
                let cell_id = child_id(&id, SharedString::from(format!("sec-{i}")));
                let on_click = on_click.clone();
                let has_arrow = header_sort_arrow(sort).is_some();

                // 文本：SE_HeaderLabel = rect 内缩 4；有箭头再减 24（标签中心 = w/2−12）
                let label_w = w - HEADER_LABEL_MARGIN * 2.0
                    - if has_arrow { HEADER_ARROW_ZONE } else { 0.0 };

                let mut cell = div()
                    .id(cell_id)
                    .relative()
                    .h(px(HEADER_SECTION_HEIGHT as f32))
                    .w(px(w as f32))
                    .flex_shrink_0()
                    .bg(section_bg)
                    .when_some(on_click, |d, cb| {
                        d.cursor_pointer().on_click(move |_: &ClickEvent, w, cx| cb(&i, w, cx))
                    })
                    .child(
                        // 标签区（QCommonStyle SE_HeaderLabel 语义）
                        div()
                            .absolute()
                            .left(px(HEADER_LABEL_MARGIN as f32))
                            .top(px(0.))
                            .bottom(px(0.))
                            .w(px(label_w as f32))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(16.))
                            .text_color(text_color)
                            .child(label),
                    );

                // 排序箭头：12×12 包盒、右缘距段右 8、垂直居中（盒顶 9.5 →
                // 折线中心 658.5、apex 655.5/臂 661.5，与探针逐值一致）；不反画
                //（SortUp→⌃ / SortDown→⌄，T45 SortUp/SortDown grab 实证）
                if let Some(dir) = header_sort_arrow(sort) {
                    cell = cell.child(
                        div()
                            .absolute()
                            .right(px(HEADER_ARROW_MARGIN as f32))
                            .top(px(((HEADER_SECTION_HEIGHT - HEADER_ARROW_H) / 2.0 - 0.5) as f32))
                            .w(px(HEADER_ARROW_W as f32))
                            .h(px(HEADER_ARROW_H as f32))
                            .child(chevron_at(dir, HEADER_ARROW_W, HEADER_ARROW_H, 5.0, 3.0, text_color)),
                    );
                }

                // 段间分隔（末段无）：1px、y6..28；整行底线由容器统一画
                let cell = if i + 1 < n {
                    cell.child(
                        div()
                            .absolute()
                            .right(px(0.))
                            .top(px(HEADER_SEPARATOR_TOP as f32))
                            .w(px(1.))
                            .h(px(HEADER_SEPARATOR_H as f32))
                            .bg(sep),
                    )
                } else {
                    cell
                };
                cell.into_any_element()
            })
            .collect();

        div()
            .id(id)
            .relative()
            .flex()
            .flex_row()
            .h(px(HEADER_SECTION_HEIGHT as f32))
            .child(div().flex().flex_row().h_full().children(cells))
            // 底线 1px：只铺段宽总和（QHeaderView length，余白不画）
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .w(px(sections_total_w as f32))
                    .bottom(px(0.))
                    .h(px(1.))
                    .bg(sep),
            )
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use theme::palette::standard_palette;

    fn tree() -> Vec<TreeNode> {
        vec![
            TreeNode::branch(
                "好友",
                vec![
                    TreeNode::leaf("张三"),
                    TreeNode::branch("工作", vec![TreeNode::leaf("Barbara")]),
                ],
            ),
            TreeNode::leaf("群"),
        ]
    }

    #[test]
    fn tree_metrics_truth() {
        // QTreeView 缩进 20；行高默认 40（DStyledItemDelegate 实测），
        // collections 示例显式 36；文本内缩 = PM_FrameRadius 8（SE ±8 左对齐）
        assert_eq!(TREE_INDENT, 20.0);
        assert_eq!(TREE_ROW_HEIGHT, 40.0);
        assert_eq!(TREE_TEXT_INSET, 8.0);
        // 表头：段高 32（sizeHint 自然高）；标签内缩 4、箭头占 24；箭头 12×12 右距 8
        assert_eq!(HEADER_SECTION_HEIGHT, 32.0);
        assert_eq!(HEADER_LABEL_MARGIN, 4.0);
        assert_eq!(HEADER_ARROW_ZONE, 24.0);
        assert_eq!(HEADER_ARROW_W, 12.0);
        assert_eq!(HEADER_ARROW_H, 12.0);
        assert_eq!(HEADER_ARROW_MARGIN, 8.0);
        assert_eq!(HEADER_SEPARATOR_TOP, 6.0);
        assert_eq!(HEADER_SEPARATOR_H, 20.0);
    }

    #[test]
    fn header_sort_arrow_not_inverted_truth() {
        // T45 实测不反画（QCommonStyle CE_HeaderLabel 直绘 ArrowUp/Down）：
        // SortUp→⌃、SortDown→⌄；dstyle PE_IndicatorHeaderArrow 反画注释未生效
        assert_eq!(header_sort_arrow(SortIndicator::Up), Some(ChevronDir::Up));
        assert_eq!(header_sort_arrow(SortIndicator::Down), Some(ChevronDir::Down));
        assert_eq!(header_sort_arrow(SortIndicator::None), None);
    }

    #[test]
    fn chevron_points_shape() {
        // v 形：臂在上、尖朝下（中心±半幅）
        let d = chevron_points(ChevronDir::Down, 10.0, 10.0, 4.0, 2.0);
        assert_eq!(d, [(6.0, 8.0), (10.0, 12.0), (14.0, 8.0)]);
        // › 形：臂在左、尖朝右
        let r = chevron_points(ChevronDir::Right, 10.0, 10.0, 3.0, 5.0);
        assert_eq!(r, [(7.0, 5.0), (13.0, 10.0), (7.0, 15.0)]);
        // 分支格参数：› 路径半幅 2×3（墨迹 5×8）/ ⌄ 4×2（墨迹 10×6），T45 探针实测
        let ba = branch_arrow(ChevronDir::Right, 10.0, 20.0);
        assert_eq!(ba, [(8.0, 17.0), (12.0, 20.0), (8.0, 23.0)]);
        let bd = branch_arrow(ChevronDir::Down, 10.0, 20.0);
        assert_eq!(bd, [(6.0, 18.0), (10.0, 22.0), (14.0, 18.0)]);
    }

    #[test]
    fn group_corner_radii_directional_truth() {
        // 垂直：首上/末下（与 listview ClipCornerBackground 分段一致）
        let v = |pos| group_corner_radii(pos, false, SizeMode::Normal);
        assert_eq!(v(ItemPosition::Beginning).tl, 8.0);
        assert_eq!(v(ItemPosition::Beginning).br, 0.0);
        assert_eq!(v(ItemPosition::End).bl, 8.0);
        assert_eq!(v(ItemPosition::End).tr, 0.0);
        // 水平：首左/末右
        let h = |pos| group_corner_radii(pos, true, SizeMode::Normal);
        assert_eq!(h(ItemPosition::Beginning).tl, 8.0);
        assert_eq!(h(ItemPosition::Beginning).bl, 8.0);
        assert_eq!(h(ItemPosition::Beginning).tr, 0.0);
        assert_eq!(h(ItemPosition::End).tr, 8.0);
        assert_eq!(h(ItemPosition::End).br, 8.0);
        assert_eq!(h(ItemPosition::End).tl, 0.0);
        // 中项直角；OnlyOne 全圆角；紧凑 6
        assert_eq!(v(ItemPosition::Middle), CornerRadii::default());
        assert_eq!(
            v(ItemPosition::OnlyOne),
            CornerRadii { tl: 8.0, tr: 8.0, br: 8.0, bl: 8.0 }
        );
        assert_eq!(group_corner_radii(ItemPosition::OnlyOne, true, SizeMode::Compact).tl, 6.0);
    }

    #[test]
    fn group_spacing_truth() {
        // margins = PM_Layout*Margin = FrameRadius（8 普通/6 紧凑）
        assert_eq!(group_margins_default(SizeMode::Normal), (8.0, 8.0, 8.0, 8.0));
        assert_eq!(group_margins_default(SizeMode::Compact), (6.0, 6.0, 6.0, 6.0));
        // 布局间距 = margins 左+右/上+下 + PM_Layout*Spacing（DSizeModeHelper 5/2）
        assert_eq!(layout_spacing_for(SizeMode::Normal), 5.0);
        assert_eq!(layout_spacing_for(SizeMode::Compact), 2.0);
        let m = group_margins_default(SizeMode::Normal);
        assert_eq!(group_item_spacing(m, false, SizeMode::Normal), 8.0 + 8.0 + 5.0);
        assert_eq!(group_item_spacing(m, true, SizeMode::Normal), 8.0 + 8.0 + 5.0);
        assert_eq!(
            group_item_spacing(group_margins_default(SizeMode::Compact), false, SizeMode::Compact),
            6.0 + 6.0 + 2.0
        );
    }

    #[test]
    fn groupbox_paddings_truth() {
        // 内容顶 = label.height(24) + 1（SC_GroupBoxContents 实测 y25）；背景 y = 12
        assert_eq!(groupbox_top_padding(true), 25.0);
        assert_eq!(groupbox_top_padding(false), 0.0);
        assert_eq!(groupbox_background_y(true), 12.0);
        assert_eq!(groupbox_background_y(false), 0.0);
        assert_eq!(GROUPBOX_LABEL_X, 10.0);
        assert_eq!(GROUPBOX_RADIUS, 8.0);
    }

    #[test]
    fn groupbox_bg_blend_truth() {
        // 背景 = ItemBackground 合成 Window（T45 实测 light #F1F1F1 / dark #2F2F2F）
        let light = theme::color::blend_color(
            standard_palette(theme::ColorType::Light).window(),
            standard_palette(theme::ColorType::Light).item_background(),
        );
        let dark = theme::color::blend_color(
            standard_palette(theme::ColorType::Dark).window(),
            standard_palette(theme::ColorType::Dark).item_background(),
        );
        assert_eq!(light.to_hex(), "#F1F1F1");
        assert_eq!(dark.to_hex(), "#2F2F2F");
    }

    #[test]
    fn flatten_tree_respects_expanded() {
        let nodes = tree();
        // 全序编号（与展开状态无关）：0 好友 / 1 张三 / 2 工作 / 3 Barbara / 4 群
        // 全收起：仅 2 个顶层
        let none = std::collections::HashSet::new();
        let rows = flatten_tree(&nodes, &none);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], FlatRow { id: 0, depth: 0, is_branch: true, label: "好友".into() });
        assert_eq!(rows[1], FlatRow { id: 4, depth: 0, is_branch: false, label: "群".into() });

        // 展开顶层好友：张三 + 工作（Barbara 仍收起）
        let mut ex = std::collections::HashSet::new();
        ex.insert(0usize);
        let rows = flatten_tree(&nodes, &ex);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[1], FlatRow { id: 1, depth: 1, is_branch: false, label: "张三".into() });
        assert_eq!(rows[2], FlatRow { id: 2, depth: 1, is_branch: true, label: "工作".into() });

        // 级联展开工作（id=2）：Barbara 深度 2
        ex.insert(2usize);
        let rows = flatten_tree(&nodes, &ex);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[3], FlatRow { id: 3, depth: 2, is_branch: false, label: "Barbara".into() });
    }

    #[test]
    fn flatten_tree_ids_stable_across_expansion() {
        // id 全序分配，不随展开状态漂移（QPersistentModelIndex 语义回归）
        let nodes = tree();
        let none = flatten_tree(&nodes, &std::collections::HashSet::new());
        let mut ex = std::collections::HashSet::new();
        ex.insert(0usize);
        let open = flatten_tree(&nodes, &ex);
        // "群" 在两种状态下都是 id=4
        assert_eq!(none[1].id, open[3].id);
        assert_eq!(none[1].label, open[3].label);
    }

    #[test]
    fn tree_selection_rect_truth() {
        let nodes = tree();
        // 展开好友（id=0）：可见行 = 好友0 / 张三1 / 工作2 / 群4
        let mut ex = std::collections::HashSet::new();
        ex.insert(0usize);
        let rows = flatten_tree(&nodes, &ex);
        // 选中条 = 可见行下标×行高，全行宽
        let r = tree_selection_rect(&rows, Some(2), 36.0, 278.0).unwrap();
        assert_eq!(r, IndicatorRect::new(0.0, 72.0, 278.0, 36.0));
        // 选中 id 被折叠隐藏（Barbara id=3）/无选中 → 不挂载
        assert_eq!(tree_selection_rect(&rows, Some(3), 36.0, 278.0), None);
        assert_eq!(tree_selection_rect(&rows, None, 36.0, 278.0), None);
        // 展开工作（id=2）后 Barbara 可见：下标 3 → y=108；工作行下标不变
        ex.insert(2usize);
        let rows = flatten_tree(&nodes, &ex);
        assert_eq!(tree_selection_rect(&rows, Some(3), 36.0, 278.0).unwrap().y, 108.0);
        assert_eq!(tree_selection_rect(&rows, Some(2), 36.0, 278.0).unwrap().y, 72.0);
    }

    #[test]
    fn sort_indicator_default_is_none() {
        assert_eq!(SortIndicator::default(), SortIndicator::None);
    }

    #[test]
    fn group_background_is_palette_base() {
        // useWidgetBackground=true（默认）：ItemBackground 刷 = palette Base
        let light = standard_palette(theme::ColorType::Light).base();
        let dark = standard_palette(theme::ColorType::Dark).base();
        assert_eq!(light.to_hex(), "#FFFFFF");
        assert_eq!(dark.to_hex(), "#282828");
    }
}
