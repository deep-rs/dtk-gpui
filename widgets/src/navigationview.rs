//! Fluent ExWinUINavigationView（WinUI 3 NavigationView 语义直译，T18/B19）——
//! 主导航 + 页脚导航 + 汉堡折叠按钮的侧栏窗格。
//!
//! 真值来源：参照克隆 `ExWidgets/navigation/exwinuinavigationview.{h,cpp}` +
//! `exnavtreewidget.{h,cpp}`（master @ 616cb092，2026-12-09；容器为普通
//! QWidget 组装——源码即真值）+ 选中指示器/条目底色为 fluentui3style.cpp
//! QProxyStyle 路径（`drawNavigationViewIndicator` ≈L5336、`CE_ItemViewItem`
//! 导航分支 ≈L6876、`PE_PanelItemViewRow` 装饰列分支 ≈L3265；
//! `navigationViewIndicator`/`navigationDirection` 两属性驱动）。
//!
//! 结构（源码常量）：
//! - **容器**：垂直 [main 容器 stretch][QFrame HLine Sunken][footer 容器]，
//!   外边距 0 间距 0；main 容器边距 (6,6,6,0) 间距 4 = [汉堡钮 AlignLeft
//!   44×38][主导航 stretch]；footer 容器边距 (6,0,6,6) 间距 0 = [页脚导航]；
//!   页脚 `autoHeightByItems` = 条目数×38 固定高。
//! - **窗格**（ExNavTreeWidget，两实例）：行高 38（`ItemHeight` 属性）、字号
//!   13px、缩进 20、图标 20×20、表头隐藏、ElideRight、根不画分支符；紧凑宽
//!   44、展开宽 200；宽度动画 280ms OutCubic，逐帧
//!   `updateNavigationViewByWidth`：**文字切换阈值** =
//!   compact+(expanded−compact)×2/3 = 148（width≥148 显示文字与子级，否则
//!   图标模式：文字清空、分支折叠、仅顶层可见、无分支箭头）。
//! - **条目内容**（viewItemLayout Left + textMargin = PM_FocusFrameHMargin+1
//!   = 2）：图标槽 24（20 图标 + 两侧 margin 2），文本起 x+26（无图标 x+2）；
//!   分支箭头 = ChevronDownMed 字形画在 `[right−22, right−6]`×行高 盒内居中，
//!   **收起朝下/展开旋转 180° 朝上**（QNumberStyleAnimation 200ms 线性、按行
//!   y 键控；页脚 `setAnimated(false)` → 无动画）。
//! - **条目底色**（PE_PanelItemViewRow 装饰列 + CE_ItemViewItem 双调用拼合）：
//!   缩进行选中卡 = 左段（isFirst 圆角）+ 右段（isLast 圆角）拼合 → **通宽**
//!   卡片（缩进只移内容不移卡）：内缩 2、圆角 4（secondLevelRoundingRadius）；
//!   选中 = subtlePressedColor（黑 α5.5%/白 α4.19%）、hover = subtleHighlight
//!   Color（黑 α4%/白 α6.05%）；**文字恒 QPalette::Text 不反色**（WinUI
//!   subtle 选中语义）。
//! - **选中指示器**（drawNavigationViewIndicator）：宽 2 圆角 2、accent =
//!   Highlight；x = 条目格左 + 3.5（随缩进）；竖直 inset = 行高/3.5
//!   （38 → 10.857，条高 16.29）；**550ms QNumberStyleAnimation 线性
//!   progress**（缓动覆写在案）+ 绘制侧 lambda：同项 smoothStep 插值；跨项
//!   两段式（前半 p<0.5 画在 from 项：t=(2p)² 向行缘伸展；后半 p≥0.5 画在
//!   to 项：t=p'(2−p') 自缘收缩落位；x 在 p=0.5 切换）；**跨窗格行进方向**
//!   （navigationDirection）：激活页脚 → 主区 "down"/页脚 "up"（主区指示器
//!   向下滑出、页脚自顶部落位），反之相反；首次选中无动画（seed 原地出现）。
//! - **汉堡折叠钮**（NavPaneToggleButton，autoRaise）：44×38（compactWidth ×
//!   ItemHeight）；hover subtleHighlight/按下 subtlePressed，绘制区自钮面内缩
//!   2 圆角 4；三根细线（rest 14 / 按下 9 / 间距 5 / 粗 1.15，中线 y =
//!   floor(h/2)+0.5），按下线长向中心收缩 + 线色 α×0.72；press
//!   QVariantAnimation OutCubic 100ms / release 160ms——gpui 落 with_spring
//!   重定向（T5/T9 先例，时长近似在案）；tooltip 语义 = tr("折叠导航"/
//!   "展开导航")（a11y 名 key 化）。
//! - **图标模式选中迁移**（WasSelectedItemRole 直译）：进入图标模式时若选中
//!   为深层项 → 在顶层祖先暂存并改选顶层；退回展开模式恢复子项选中。
//!   **分支展开暂存**（WasExpandedRole）：进入图标模式折叠全部分支并暂存，
//!   退出恢复。
//! - **点击语义**（ExNavTreeWidget::mousePressEvent 直译）：点击任意处先
//!   `setCurrentIndex`（选中 + pageIndexChanged）；展开模式分支行右缘 30px
//!   生成区 → 再切换展开/收起；图标模式整行即选中（无箭头不拦截）。
//!
//! 复用面：树模型走 `flatten_nav`（treeview.rs `flatten_tree` 同款前序编号、
//! 展开/收起 id 不漂移）——复用其编号语义而非 TreeView 渲染（导航项渲染为
//! WinUI 口径，与 DTK 树的 Midlight/Highlight 完全不同源）。
//!
//! 与 Qt 的差异（在案）：
//! - ExFontIcon 不在移植范围（计划排除项）：`icon` 为可选文本字形
//!   （SharedString，15px 画 24×38 槽内居中；ExFontIcon 是 25px 字形缩到
//!   20×20——语义等价的文本近似）；缺省无图标（compact 模式该行为空行，
//!   与 Qt 无图标行为一致）。
//! - stackedWidget 联动（ExStackedWidget 页面切换动画）属 T19 StackWidget
//!   范围，本组件只发 `on_page_change(page)` + `select_page(page)`。
//! - QTreeWidget 内建键盘导航（Up/Down/Left/Right 层级移动）未接线（Qt 侧
//!   无自定义代码、纯基类行为）；点击选择 + 箭头区展开/收起已直译。
//! - 宽度动画中断语义：Qt 从当前宽度续播，gpui with_animation 重放式（epoch
//!   换 key 重播）——快速连点近似在案（T16 判例）；汉堡按压动效以 spring
//!   重定向近似（可中断，时长近似）；分支箭头中途反向重播近似（T16 同案）。
//! - 无滚动条（QTreeWidget 带竖滚条；条目数少 + `overflow_hidden` 裁剪，
//!   滚动窗格化不在本任务范围）。

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, point, px, Animation, AnimationExt as _, AnyElement, App, Canvas, Div,
    ElementId, Entity, Hsla, IntoElement, MouseButton, PathBuilder, RenderOnce, SharedString,
    Window,
};
use theme::color::{blend_color, DtkColor};
use theme::palette::Palette;
use theme::{ActiveDtkTheme, ColorType};

use crate::a11y::{self, A11yExt as _};
use crate::buttons::child_id;
use crate::flags::{read_flag, set_flag};
use crate::motion::ease_out_cubic;

// ---------------------------------------------------------------------------
// 常量（源码真值）
// ---------------------------------------------------------------------------

/// `navigationCompactWidth` 缺省 44。
pub const NAV_COMPACT_WIDTH: f64 = 44.0;
/// `navigationExpandedWidth` 缺省 200。
pub const NAV_EXPANDED_WIDTH: f64 = 200.0;
/// `ItemHeight` 属性（行高；汉堡钮同高）。
pub const NAV_ROW_HEIGHT: f64 = 38.0;
/// `setIndentation(20)`。
pub const NAV_INDENT: f64 = 20.0;
/// 字号（`font.setPixelSize(13)`）。
pub const NAV_FONT_SIZE: f64 = 13.0;
/// `setIconSize(20,20)`。
pub const NAV_ICON_SIZE: f64 = 20.0;
/// 图标槽宽 = 20 + 2×pixmapMargin（margin = PM_FocusFrameHMargin+1 = 2）。
pub const NAV_ICON_SLOT_W: f64 = NAV_ICON_SIZE + 4.0;
/// 文本左内距（无图标：display + textMargin）。
pub const NAV_TEXT_INSET: f64 = 2.0;
/// 文本左内距（有图标：图标槽 24 + textMargin 2）。
pub const NAV_TEXT_LEFT_ICON: f64 = NAV_ICON_SLOT_W + NAV_TEXT_INSET;
/// 分支行文本区右让（箭头盒左偏 = rect.width−22）。
pub const NAV_ARROW_RESERVE: f64 = 22.0;
/// 箭头盒宽（adjusted(width−22, 0, −6, 0)）。
pub const NAV_ARROW_BOX_W: f64 = 16.0;
/// 箭头盒右距（cell 右缘内缩 6）。
pub const NAV_ARROW_RIGHT_INSET: f64 = 6.0;
/// 箭头点击生成区（mousePressEvent 注释「generous click zone of 30 pixels」）。
pub const NAV_ARROW_ZONE: f64 = 30.0;
/// 汉堡线静息长（kRestLength）。
pub const NAV_HAMBURGER_REST: f64 = 14.0;
/// 汉堡线按下长（kPressedLength）。
pub const NAV_HAMBURGER_PRESSED: f64 = 9.0;
/// 汉堡线间距（kLineGap，中线 ±5）。
pub const NAV_HAMBURGER_GAP: f64 = 5.0;
/// 汉堡线粗（kLineThickness）。
pub const NAV_HAMBURGER_THICKNESS: f64 = 1.15;
/// 按下线色 α 系数（`alphaF * 0.72`）。
pub const NAV_HAMBURGER_PRESS_ALPHA: f64 = 0.72;
/// 指示器宽（selectionIndicatorWidth）。
pub const NAV_INDICATOR_W: f64 = 2.0;
/// 指示器圆角（selectionIndicatorRadius）。
pub const NAV_INDICATOR_RADIUS: f64 = 2.0;
/// 指示器 x 偏移（`rect.left() + 3.5`）。
pub const NAV_INDICATOR_X: f64 = 3.5;
/// 指示器竖直 inset 除数（`rect.height() / 3.5`）。
pub const NAV_INDICATOR_INSET_DIV: f64 = 3.5;
/// 指示器滑动动画时长（QNumberStyleAnimation 550ms，线性）。
pub const NAV_INDICATOR_MS: u64 = 550;
/// 窗格宽度动画时长（280ms OutCubic）。
pub const NAV_WIDTH_MS: u64 = 280;
/// 汉堡按压动画时长（mousePress → animatePress(1.0, 100)）。
pub const NAV_TOGGLE_PRESS_MS: u64 = 100;
/// 汉堡释放动画时长（release/leave → animatePress(0.0, 160)）。
pub const NAV_TOGGLE_RELEASE_MS: u64 = 160;
/// 分支箭头旋转动画时长（QNumberStyleAnimation 200ms，线性）。
pub const NAV_BRANCH_MS: u64 = 200;
/// 条目卡内缩（marginsRemoved(2,2,2,2)）。
pub const NAV_CARD_INSET: f64 = 2.0;
/// 条目卡圆角（secondLevelRoundingRadius 缺省 4）。
pub const NAV_CARD_RADIUS: f64 = 4.0;
/// main 容器边距 (6,6,6,0)。
pub const NAV_MAIN_MARGINS: (f64, f64, f64, f64) = (6.0, 6.0, 6.0, 0.0);
/// main 容器间距（汉堡钮与主导航）。
pub const NAV_MAIN_SPACING: f64 = 4.0;
/// footer 容器边距 (6,0,6,6)。
pub const NAV_FOOTER_MARGINS: (f64, f64, f64, f64) = (6.0, 0.0, 6.0, 6.0);
/// chevron 字形半幅（Segoe ChevronDownMed @15px ≈ 10×5 包盒，crate 折线惯例）。
pub const NAV_ARROW_GLYPH_HW: f64 = 5.0;
pub const NAV_ARROW_GLYPH_HH: f64 = 2.5;

// ---------------------------------------------------------------------------
// 色板
// ---------------------------------------------------------------------------

/// subtleHighlightColor（hover 卡底：黑 α4% / 白 α6.05%，percentToAlpha 取整）。
pub fn nav_subtle_hover(p: &Palette) -> DtkColor {
    match p.color_type {
        ColorType::Dark => DtkColor::from_rgba8(255, 255, 255, 15),
        _ => DtkColor::from_rgba8(0, 0, 0, 10),
    }
}

/// subtlePressedColor（选中卡底：黑 α5.5% / 白 α4.19%）。
pub fn nav_subtle_pressed(p: &Palette) -> DtkColor {
    match p.color_type {
        ColorType::Dark => DtkColor::from_rgba8(255, 255, 255, 11),
        _ => DtkColor::from_rgba8(0, 0, 0, 14),
    }
}

/// 汉堡线色 = QPalette::ButtonText（→ window_text），按下 α×0.72。
pub fn nav_hamburger_color(p: &Palette, pressed: bool) -> DtkColor {
    let c = p.window_text();
    if pressed {
        blend_color(
            c,
            DtkColor::from_rgba8(0, 0, 0, ((1.0 - NAV_HAMBURGER_PRESS_ALPHA) * 255.0) as u8),
        )
    } else {
        c
    }
}

// ---------------------------------------------------------------------------
// 树模型（treeview::flatten_tree 同构；前序编号 pane 内独立）
// ---------------------------------------------------------------------------

/// 导航条目（text + pageIndex + 可选字形 + 子级）。
#[derive(Clone, Debug)]
pub struct NavItem {
    pub text: SharedString,
    pub page: i32,
    pub icon: Option<SharedString>,
    pub children: Vec<NavItem>,
}

impl NavItem {
    pub fn new(text: impl Into<SharedString>, page: i32) -> Self {
        Self { text: text.into(), page, icon: None, children: Vec::new() }
    }

    /// 文本字形图标（ExFontIcon iconCode 的文本近似，在案）。
    pub fn with_icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn with_children(mut self, children: Vec<NavItem>) -> Self {
        self.children = children;
        self
    }
}

/// 展平后的可见行（前序遍历稳定编号，展开集合为键——与 `treeview::FlatRow`
/// 同一编号语义）。
#[derive(Clone, Debug, PartialEq)]
pub struct NavRow {
    pub id: usize,
    pub depth: usize,
    pub is_branch: bool,
    pub text: SharedString,
    pub page: i32,
    pub icon: Option<SharedString>,
}

/// 导航树展平（前序 id 对全部节点分配、与展开状态无关；仅可见链路入行）。
pub fn flatten_nav(items: &[NavItem], expanded: &HashSet<usize>) -> Vec<NavRow> {
    let mut rows = Vec::new();
    let mut counter = 0usize;
    walk(items, 0, true, expanded, &mut counter, &mut rows);
    rows
}

fn walk(
    nodes: &[NavItem],
    depth: usize,
    visible: bool,
    expanded: &HashSet<usize>,
    counter: &mut usize,
    rows: &mut Vec<NavRow>,
) {
    for n in nodes {
        let id = *counter;
        *counter += 1;
        let is_branch = !n.children.is_empty();
        let open = is_branch && expanded.contains(&id);
        if visible {
            rows.push(NavRow {
                id,
                depth,
                is_branch,
                text: n.text.clone(),
                page: n.page,
                icon: n.icon.clone(),
            });
        }
        walk(&n.children, depth + 1, visible && open, expanded, counter, rows);
    }
}

/// 条目所在顶层祖先 id（前序编号；顶层项返回自身）。
pub fn nav_top_ancestor(items: &[NavItem], id: usize) -> usize {
    let mut counter = 0usize;
    let mut best = 0usize;
    walk_ancestor(items, id, 0, &mut counter, &mut best);
    best
}

fn walk_ancestor(
    nodes: &[NavItem],
    id: usize,
    top: usize,
    counter: &mut usize,
    best: &mut usize,
) -> bool {
    for n in nodes {
        let i = *counter;
        *counter += 1;
        if i == id {
            *best = top;
            return true;
        }
        if !n.children.is_empty() && walk_ancestor(&n.children, id, i, counter, best) {
            return true;
        }
    }
    false
}

/// 页号 → 条目 id（前序首个匹配）。
pub fn nav_find_page(items: &[NavItem], page: i32) -> Option<usize> {
    let mut counter = 0usize;
    walk_page(items, page, &mut counter)
}

fn walk_page(nodes: &[NavItem], page: i32, counter: &mut usize) -> Option<usize> {
    for n in nodes {
        let i = *counter;
        *counter += 1;
        if n.page == page {
            return Some(i);
        }
        if let Some(found) = walk_page(&n.children, page, counter) {
            return Some(found);
        }
    }
    None
}

/// 条目 id → 页号。
pub fn nav_find_id(items: &[NavItem], id: usize) -> Option<i32> {
    let mut counter = 0usize;
    walk_id(items, id, &mut counter)
}

fn walk_id(nodes: &[NavItem], id: usize, counter: &mut usize) -> Option<i32> {
    for n in nodes {
        let i = *counter;
        *counter += 1;
        if i == id {
            return Some(n.page);
        }
        if let Some(found) = walk_id(&n.children, id, counter) {
            return Some(found);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 纯函数（单测锚点）
// ---------------------------------------------------------------------------

/// smoothStep（绘制侧缓动 lambda：`t*t*(3−2t)`，钳 [0,1]）。
pub fn smooth_step(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 文字切换阈值：`compact + (expanded−compact)*2/3`（Qt 整数除法语义取整）。
/// 44/200 → 148；width ≥ 阈值显示文字与子级。
pub fn nav_text_switch_width(compact: f64, expanded: f64) -> f64 {
    compact + ((expanded - compact) * 2.0 / 3.0).floor()
}

/// 指示器竖直 inset = 行高/3.5（38 → 10.857，条高 = 行高 − 2×inset）。
pub fn nav_indicator_inset(row_h: f64) -> f64 {
    row_h / NAV_INDICATOR_INSET_DIV
}

/// 汉堡线长 = 14 + (9−14)×press（按下向中心收缩）。
pub fn nav_hamburger_length(press: f32) -> f64 {
    NAV_HAMBURGER_REST
        + (NAV_HAMBURGER_PRESSED - NAV_HAMBURGER_REST) * press.clamp(0.0, 1.0) as f64
}

/// 分支箭头角度：展开中 `180t`、收起中 `180(1−t)`（0° 朝下 / 180° 朝上）。
pub fn nav_arrow_angle(open: bool, t: f32) -> f64 {
    let t = t.clamp(0.0, 1.0) as f64;
    if open {
        180.0 * t
    } else {
        180.0 * (1.0 - t)
    }
}

/// 箭头区命中（展开模式：点击 x > 格右缘 − 30；RTL 分支不移植恒 LTR）。
pub fn nav_arrow_zone_hit(click_x: f64, cell_right: f64) -> bool {
    click_x > cell_right - NAV_ARROW_ZONE
}

/// 文本左内距（有图标 26 / 无图标 2）。
pub fn nav_text_left(has_icon: bool) -> f64 {
    if has_icon {
        NAV_TEXT_LEFT_ICON
    } else {
        NAV_TEXT_INSET
    }
}

/// 下箭头折线三点绕 (cx,cy) 旋转 angle 度（0° = 朝下，180° = 朝上）。
pub fn nav_chevron_points(hw: f64, hh: f64, angle_deg: f64, cx: f64, cy: f64) -> [(f64, f64); 3] {
    let rad = angle_deg.to_radians();
    let (s, c) = rad.sin_cos();
    [(-hw, -hh), (hw, -hh), (0.0, hh)].map(|(x, y)| (cx + x * c - y * s, cy + x * s + y * c))
}

/// 指示器绘制段（x、top、h）——`drawNavigationViewIndicator` 几何直译。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavSeg {
    pub x: f64,
    pub top: f64,
    pub h: f64,
}

impl NavSeg {
    pub fn new(x: f64, top: f64, h: f64) -> Self {
        Self { x, top, h }
    }

    /// 行几何 → 稳态段（x = 格左+3.5 随缩进，竖直 inset = h/3.5）。
    pub fn for_row(row_x: f64, row_top: f64, row_h: f64) -> Self {
        let inset = nav_indicator_inset(row_h);
        Self::new(row_x + NAV_INDICATOR_X, row_top + inset, row_h - inset * 2.0)
    }
}

/// 指示器动画相位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavIndicatorPhase {
    /// 同窗格换选（两段式滑移）。
    Slide,
    /// 新入场（自行缘落位，仅后半段）。
    Entering,
    /// 离场（向行缘收缩，仅前半段）。
    Exiting,
}

/// 窗格行进方向（`navigationDirection` 属性；None = 缺省向下行进）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavDirection {
    Up,
    Down,
}

/// 指示器绘制段序列（Qt 逐条目裁剪两段式在容器层的等价输出）。
///
/// - `None` 相位：稳态（原地出现，无动画——seed 分支）。
/// - 同项（|Δtop| < 0.5）：smoothStep 单段插值。
/// - 跨项两段式：前半 (p<0.5) 画在 from 项（t=(2p)² 自项缘伸展），后半
///   (p≥0.5) 画在 to 项（t=p'(2−p') 收缩落位）；`Entering` 只画后半、
///   `Exiting` 只画前半。
pub fn nav_indicator_segments(
    from: NavSeg,
    to: NavSeg,
    inset: f64,
    phase: Option<NavIndicatorPhase>,
    p: f32,
) -> Vec<NavSeg> {
    let Some(phase) = phase else {
        return vec![to];
    };
    let p = p.clamp(0.0, 1.0) as f64;
    let draw_first = phase != NavIndicatorPhase::Entering;
    let draw_second = phase != NavIndicatorPhase::Exiting;
    let moving_down = to.top >= from.top;
    let x = if p < 0.5 { from.x } else { to.x };

    if (to.top - from.top).abs() < 0.5 {
        let t = smooth_step(p as f32) as f64;
        let top = from.top + (to.top - from.top) * t;
        let from_bottom = from.top + from.h;
        let bottom = from_bottom + (to.top + to.h - from_bottom) * t;
        return vec![NavSeg { x, top, h: bottom - top }];
    }

    let from_bottom = from.top + from.h;
    let to_bottom = to.top + to.h;
    let from_item_bottom = from_bottom + inset;
    let from_item_top = from.top - inset;
    let to_item_top = to.top - inset;
    let to_item_bottom = to_bottom + inset;

    if p < 0.5 && draw_first {
        let t = (p / 0.5) * (p / 0.5);
        if moving_down {
            let bottom = from_bottom + (from_item_bottom - from_bottom) * t;
            vec![NavSeg { x, top: from.top, h: bottom - from.top }]
        } else {
            let top = from.top + (from_item_top - from.top) * t;
            vec![NavSeg { x, top, h: from_bottom - top }]
        }
    } else if p >= 0.5 && draw_second {
        let pn = (p - 0.5) / 0.5;
        let t = pn * (2.0 - pn);
        if moving_down {
            let top = to_item_top + (to.top - to_item_top) * t;
            vec![NavSeg { x, top, h: to_bottom - top }]
        } else {
            let bottom = to_item_bottom + (to_bottom - to_item_bottom) * t;
            vec![NavSeg { x, top: to.top, h: bottom - to.top }]
        }
    } else {
        Vec::new()
    }
}

/// 图标模式进/出的选中迁移（`NavigationWasSelectedItemRole` 直译）：
/// 进入图标模式：选中为深层项 → 改选顶层祖先并在 `(top, child)` 暂存；
/// 退回展开模式：选中顶层且暂存匹配 → 恢复子项选中并清暂存。
pub fn nav_flip_selection(
    items: &[NavItem],
    selected: Option<usize>,
    saved: Option<(usize, usize)>,
    entering_icon: bool,
) -> (Option<usize>, Option<(usize, usize)>) {
    match (entering_icon, selected) {
        (true, Some(sel)) => {
            let top = nav_top_ancestor(items, sel);
            if top != sel {
                (Some(top), Some((top, sel)))
            } else {
                (selected, saved)
            }
        }
        (false, Some(top)) => match saved {
            Some((saved_top, child)) if saved_top == top => (Some(child), None),
            _ => (selected, saved),
        },
        _ => (selected, saved),
    }
}

// ---------------------------------------------------------------------------
// 状态（调用方持有；两窗格 + 折叠态 + 指示器）
// ---------------------------------------------------------------------------

/// 单窗格状态（Qt ExNavTreeWidget 的选择/展开模型）。
#[derive(Clone, Debug, Default)]
pub struct NavPaneState {
    /// 当前选中条目 id（None = 无选中）。
    pub selected: Option<usize>,
    /// 展开的分支 id。
    pub expanded: HashSet<usize>,
    /// 图标模式暂存的分支展开集（`NavigationWasExpandedRole`）。
    pub saved_expanded: Option<HashSet<usize>>,
    /// 图标模式暂存的选中迁移 (top, child)（`NavigationWasSelectedItemRole`）。
    pub saved_child: Option<(usize, usize)>,
    /// 分支箭头动画代次：id → (gen, opening)。
    pub expand_gen: HashMap<usize, (u64, bool)>,
    /// 选中指示器动画状态。
    pub indicator: NavIndicatorState,
}

/// 指示器动画状态（viewport 属性 `_q_tree_indicator_*` + `_q_nav_phase` 直译）。
#[derive(Clone, Debug, Default)]
pub struct NavIndicatorState {
    pub from: Option<usize>,
    pub to: Option<usize>,
    pub phase: Option<NavIndicatorPhase>,
    pub direction: Option<NavDirection>,
    /// 动画代次（with_animation 换 key 重播）。
    pub epoch: u64,
}

/// NavigationView 状态（调用方持有，两窗格共用）。
#[derive(Clone, Debug, Default)]
pub struct NavigationViewState {
    pub main: NavPaneState,
    pub footer: NavPaneState,
    /// 是否展开宽模式（navigationExpanded）。
    pub expanded_wide: bool,
    /// 宽度动画代次（with_animation 换 key 重播）。
    pub width_epoch: u64,
    /// 汉堡按压动画代次（每次 press/release 自增；0 = 初始静止）。
    pub toggle_press_gen: u64,
    /// 汉堡按压目标（true = 按下中）。
    pub toggle_press: bool,
    /// 宽度动画起点（toggle 前的宽模式；Qt setStartValue(currentWidth)）。
    pub width_from_wide: bool,
}

impl NavigationViewState {
    /// 选中条目（`currentItemChanged` + `handleCrossViewSelection` 直译）。
    /// 同项重复选中 no-op（Qt currentItem 不变不发信号）。返回是否迁移。
    pub fn select(&mut self, footer: bool, id: usize) -> bool {
        if self.pane(footer).selected == Some(id) {
            return false;
        }
        let prior = self.pane(footer).selected;
        let (dir_self, dir_peer) = if footer {
            (NavDirection::Up, NavDirection::Down)
        } else {
            (NavDirection::Down, NavDirection::Up)
        };
        {
            let a = self.pane_mut(footer);
            a.selected = Some(id);
            a.indicator.epoch += 1;
            match prior {
                Some(from) if from != id => {
                    a.indicator.from = Some(from);
                    a.indicator.to = Some(id);
                    a.indicator.phase = Some(NavIndicatorPhase::Slide);
                }
                _ => {
                    // seed：原地出现（from=to、无相位 → 稳态直画）。
                    a.indicator.from = Some(id);
                    a.indicator.to = Some(id);
                    a.indicator.phase = None;
                }
            }
        }
        // 跨窗格清选（handleCrossViewSelection 仅在 peer 有选中时触发；
        // navigationDirection 两窗格同时置位）。
        let peer_had = self.pane(!footer).selected.is_some();
        if peer_had {
            let peer_sel = self.pane_mut(!footer).selected.take();
            let peer = self.pane_mut(!footer);
            peer.indicator.epoch += 1;
            peer.indicator.from = peer_sel;
            peer.indicator.to = None;
            peer.indicator.phase = Some(NavIndicatorPhase::Exiting);
            peer.indicator.direction = Some(dir_peer);
            self.pane_mut(footer).indicator.direction = Some(dir_self);
        }
        true
    }

    /// 按页号选中（`setSelectedPageIndex`：先主区后页脚首个匹配）。
    /// 返回是否命中（命中即已迁移选中）。
    pub fn select_page(&mut self, main: &[NavItem], footer: &[NavItem], page: i32) -> bool {
        if let Some(id) = nav_find_page(main, page) {
            return self.select(false, id);
        }
        if let Some(id) = nav_find_page(footer, page) {
            return self.select(true, id);
        }
        false
    }

    /// 展开/收起窗格（`setNavigationExpanded` 直译）：两窗格同镜像（宽度动画
    /// 由渲染层按 width_epoch 重放）；图标模式迁移 = 展开集暂存/恢复 + 选中
    /// 迁移（Slide 动画）。返回选中是否变化（调用方据此发页切换）。
    pub fn toggle_wide(&mut self, main: &[NavItem], footer: &[NavItem]) -> bool {
        self.width_from_wide = self.expanded_wide;
        self.expanded_wide = !self.expanded_wide;
        self.width_epoch += 1;
        let entering_icon = !self.expanded_wide;
        let mut changed = false;
        for (pane, tree) in [(&mut self.main, main), (&mut self.footer, footer)] {
            if entering_icon {
                let saved = std::mem::take(&mut pane.expanded);
                pane.saved_expanded = Some(saved);
            } else if let Some(saved) = pane.saved_expanded.take() {
                pane.expanded = saved;
            }
            let prior = pane.selected;
            let (new_sel, saved_child) =
                nav_flip_selection(tree, pane.selected, pane.saved_child, entering_icon);
            pane.selected = new_sel;
            pane.saved_child = saved_child;
            if prior != new_sel {
                changed = true;
                if let (Some(from), Some(to)) = (prior, new_sel) {
                    pane.indicator.epoch += 1;
                    pane.indicator.from = Some(from);
                    pane.indicator.to = Some(to);
                    pane.indicator.phase = Some(NavIndicatorPhase::Slide);
                }
            }
        }
        changed
    }

    /// 汉堡按压动画触发（NavPaneToggleButton mousePress/Release）。
    pub fn toggle_press_event(&mut self, down: bool) {
        self.toggle_press_gen += 1;
        self.toggle_press = down;
    }

    /// 展开/收起分支（箭头区点击；`expand_gen` 换 key 重播旋转动画）。
    pub fn toggle_branch(&mut self, footer: bool, id: usize) {
        let pane = self.pane_mut(footer);
        let opening = !pane.expanded.remove(&id);
        if opening {
            pane.expanded.insert(id);
        }
        let entry = pane.expand_gen.entry(id).or_default();
        entry.0 += 1;
        entry.1 = opening;
    }

    fn pane(&self, footer: bool) -> &NavPaneState {
        if footer {
            &self.footer
        } else {
            &self.main
        }
    }

    fn pane_mut(&mut self, footer: bool) -> &mut NavPaneState {
        if footer {
            &mut self.footer
        } else {
            &mut self.main
        }
    }
}

// ---------------------------------------------------------------------------
// 元素
// ---------------------------------------------------------------------------

/// `ExWinUINavigationView`：主导航 + 页脚导航 + 汉堡折叠钮。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct NavigationView {
    id: ElementId,
    main: Vec<NavItem>,
    footer: Vec<NavItem>,
    state: Entity<NavigationViewState>,
    on_page_change: Option<Rc<dyn Fn(i32, &mut Window, &mut App) + 'static>>,
}

impl NavigationView {
    pub fn new(
        id: impl Into<ElementId>,
        main: Vec<NavItem>,
        footer: Vec<NavItem>,
        state: &Entity<NavigationViewState>,
    ) -> Self {
        Self {
            id: id.into(),
            main,
            footer,
            state: state.clone(),
            on_page_change: None,
        }
    }

    /// 页切换（`pageIndexChanged`；图标模式选中迁移同样触发）。
    pub fn on_page_change(
        mut self,
        handler: impl Fn(i32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_page_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for NavigationView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        // 快照 + 状态实体双通道：渲染值（行/指示器/flag）在 render 期读出
        // 捕获进动画闭包（animator 无 cx）；事件闭包持 Entity 于事件期
        // update。flag 变化经 refresh → 重渲染 → 新闭包，动画态按 key 延续。
        let st = self.state.read(cx);
        let main_pane = st.main.clone();
        let footer_pane = st.footer.clone();
        let expanded_wide = st.expanded_wide;
        let width_epoch = st.width_epoch;
        let toggle_id = child_id(&self.id, "pane-toggle");
        let toggle_pressed = read_flag(&toggle_id, "pressed", cx);
        let toggle_hover = read_flag(&toggle_id, "hover", cx);
        let toggle_press_gen = st.toggle_press_gen;
        let toggle_press = st.toggle_press;

        let to_w = if expanded_wide { NAV_EXPANDED_WIDTH } else { NAV_COMPACT_WIDTH };
        let from_w = if st.width_from_wide { NAV_EXPANDED_WIDTH } else { NAV_COMPACT_WIDTH };
        let id = self.id.clone();
        let main = self.main;
        let footer = self.footer;
        let on_page = self.on_page_change.clone();
        let state = self.state.clone();
        let a11y_id = a11y::id("nav", &format!("view-{}", self.id));
        let switch_w = nav_text_switch_width(NAV_COMPACT_WIDTH, NAV_EXPANDED_WIDTH);
        let hover_bg = nav_subtle_hover(&p).to_hsla();
        let press_bg = nav_subtle_pressed(&p).to_hsla();
        let hamburger = nav_hamburger_color(&p, toggle_pressed).to_hsla();
        let text_color = p.window_text().to_hsla();
        let accent = p.highlight().to_hsla();
        let line_dark =
            p.q(theme::palette::ColorGroup::Normal, theme::palette::Role::Dark).to_hsla();
        let line_light =
            p.q(theme::palette::ColorGroup::Normal, theme::palette::Role::Light).to_hsla();

        let root = div()
            .id(id.clone())
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_NAV_PANE))
            .flex()
            .flex_col()
            .h_full()
            .overflow_hidden();
        // 宽度动画（280ms OutCubic，epoch 换 key 重播；epoch 0 = 初始无动画
        // ——crate 惯例，首挂不播入场）。逐帧 updateNavigationViewByWidth：
        // 宽度取整 + 阈值切图标模式（文字/子级/箭头随 w(t) 翻转）。
        if width_epoch == 0 {
            let w = to_w.round();
            let icon_mode = w < switch_w;
            root.child(build_pane(PaneArgs {
                id,
                state,
                main: &main,
                footer: &footer,
                main_pane: &main_pane,
                footer_pane: &footer_pane,
                on_page,
                w,
                icon_mode,
                toggle_pressed,
                toggle_hover,
                toggle_press_gen,
                toggle_press,
                expanded_wide,
                hover_bg,
                press_bg,
                hamburger,
                text_color,
                accent,
                line_dark,
                line_light,
            }))
            .into_any_element()
        } else {
            root.with_animation(
                child_id(&id, format!("width-{}", width_epoch)),
                Animation::new(Duration::from_millis(NAV_WIDTH_MS)).with_easing(ease_out_cubic),
                move |el, t| {
                    let w =
                        from_w + (to_w - from_w) * ease_out_cubic(t) as f64;
                    let w = w.round();
                    let icon_mode = w < switch_w;
                    el.child(build_pane(PaneArgs {
                        id: id.clone(),
                        state: state.clone(),
                        main: &main,
                        footer: &footer,
                        main_pane: &main_pane,
                        footer_pane: &footer_pane,
                        on_page: on_page.clone(),
                        w,
                        icon_mode,
                        toggle_pressed,
                        toggle_hover,
                        toggle_press_gen,
                        toggle_press,
                        expanded_wide,
                        hover_bg,
                        press_bg,
                        hamburger,
                        text_color,
                        accent,
                        line_dark,
                        line_light,
                    }))
                },
            )
            .into_any_element()
        }
    }
}

/// 窗格构建参数（快照 + 状态实体；animator 闭包无 cx，逐帧重建从快照出发）。
struct PaneArgs<'a> {
    id: ElementId,
    state: Entity<NavigationViewState>,
    main: &'a [NavItem],
    footer: &'a [NavItem],
    main_pane: &'a NavPaneState,
    footer_pane: &'a NavPaneState,
    on_page: Option<Rc<dyn Fn(i32, &mut Window, &mut App)>>,
    w: f64,
    icon_mode: bool,
    toggle_pressed: bool,
    toggle_hover: bool,
    toggle_press_gen: u64,
    toggle_press: bool,
    expanded_wide: bool,
    hover_bg: Hsla,
    press_bg: Hsla,
    hamburger: Hsla,
    text_color: Hsla,
    accent: Hsla,
    line_dark: Hsla,
    line_light: Hsla,
}

fn build_pane(a: PaneArgs<'_>) -> Div {
    let (ml, mt, mr, _mb0) = NAV_MAIN_MARGINS;
    let (fl, ft, fr, fb) = NAV_FOOTER_MARGINS;

    let toggle = build_toggle(
        &a.id,
        a.state.clone(),
        a.toggle_pressed,
        a.toggle_hover,
        a.toggle_press_gen,
        a.toggle_press,
        a.expanded_wide,
        a.main,
        a.footer,
        a.main_pane,
        a.footer_pane,
        a.on_page.clone(),
        a.hover_bg,
        a.press_bg,
        a.hamburger,
    );

    let main_list = build_nav_list(
        &a.id,
        a.state.clone(),
        a.main,
        a.main_pane,
        false,
        a.on_page.clone(),
        a.icon_mode,
        true,
        a.press_bg,
        a.hover_bg,
        a.text_color,
        a.accent,
    );
    let footer_list = build_nav_list(
        &a.id,
        a.state.clone(),
        a.footer,
        a.footer_pane,
        true,
        a.on_page.clone(),
        a.icon_mode,
        false,
        a.press_bg,
        a.hover_bg,
        a.text_color,
        a.accent,
    );

    div()
        .flex()
        .flex_col()
        .w(px(a.w as f32))
        .h_full()
        .child(
            // main 容器：边距 (6,6,6,0) 间距 4
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .gap(px(NAV_MAIN_SPACING as f32))
                .pl(px(ml as f32))
                .pt(px(mt as f32))
                .pr(px(mr as f32))
                .child(toggle)
                .child(main_list),
        )
        .child(
            // QFrame HLine Sunken（qDrawShadeLine：Dark 1px 上 + Light 1px 下）
            div()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .child(div().w_full().h(px(1.)).bg(a.line_dark))
                .child(div().w_full().h(px(1.)).bg(a.line_light)),
        )
        .child(
            // footer 容器：边距 (6,0,6,6)
            div()
                .flex()
                .flex_col()
                .pl(px(fl as f32))
                .pt(px(ft as f32))
                .pr(px(fr as f32))
                .pb(px(fb as f32))
                .child(footer_list),
        )
}

#[allow(clippy::too_many_arguments)]
fn build_toggle(
    base: &ElementId,
    state: Entity<NavigationViewState>,
    pressed: bool,
    hover: bool,
    press_gen: u64,
    press_target: bool,
    expanded_wide: bool,
    main: &[NavItem],
    footer: &[NavItem],
    main_pane: &NavPaneState,
    footer_pane: &NavPaneState,
    on_page: Option<Rc<dyn Fn(i32, &mut Window, &mut App)>>,
    hover_bg: Hsla,
    press_bg: Hsla,
    hamburger_color: Hsla,
) -> gpui_kit::Stateful<Div> {
    let id = child_id(base, "pane-toggle");
    let tip_key = if expanded_wide { a11y::KEY_NAV_COLLAPSE } else { a11y::KEY_NAV_EXPAND };
    let main = main.to_vec();
    let footer = footer.to_vec();
    let main_pane = main_pane.clone();
    let footer_pane = footer_pane.clone();

    div()
        .id(id.clone())
        .a11y_role(a11y::Role::Button)
        .a11y_id(a11y::id("nav", "pane-toggle"))
        .a11y_label(a11y::label(tip_key))
        .cursor_pointer()
        .relative()
        .flex_shrink_0()
        .w(px(NAV_COMPACT_WIDTH as f32))
        .h(px(NAV_ROW_HEIGHT as f32))
        // 钮面底：内缩 2 圆角 4（PE_PanelButtonTool AutoRaise 分支）；仅
        // hover/按下出现；按下优先（Sunken 分支先判）。
        .when(pressed, |d| d.child(card_inset_bg(press_bg)))
        .when(hover && !pressed, |d| d.child(card_inset_bg(hover_bg)))
        .on_hover({
            let id = id.clone();
            move |over, window, cx| set_flag(&id, "hover", *over, window, cx)
        })
        .on_mouse_down(MouseButton::Left, {
            let id = id.clone();
            let state = state.clone();
            move |_, window, cx| {
                set_flag(&id, "pressed", true, window, cx);
                state.update(cx, |s, cx| {
                    s.toggle_press_event(true);
                    cx.notify();
                });
            }
        })
        .on_mouse_up(MouseButton::Left, {
            let id = id.clone();
            let state = state.clone();
            move |_, window, cx| {
                set_flag(&id, "pressed", false, window, cx);
                state.update(cx, |s, cx| {
                    s.toggle_press_event(false);
                    cx.notify();
                });
            }
        })
        .on_mouse_up_out(MouseButton::Left, {
            let id = id.clone();
            let state = state.clone();
            move |_, window, cx| {
                set_flag(&id, "pressed", false, window, cx);
                state.update(cx, |s, cx| {
                    s.toggle_press_event(false);
                    cx.notify();
                });
            }
        })
        .on_click(move |_, window, cx| {
            // 迁移前后页号比较（图标模式选中迁移会发 pageIndexChanged）
            let before = selected_page_of(&main_pane, &main, &footer_pane, &footer);
            let mut changed = false;
            state.update(cx, |s, cx| {
                changed = s.toggle_wide(&main, &footer);
                cx.notify();
            });
            if changed
                && before != {
                    let s = state.read(cx);
                    selected_page_of(&s.main, &main, &s.footer, &footer)
                }
                && let (Some(page), Some(cb)) = (
                    {
                        let s = state.read(cx);
                        selected_page_of(&s.main, &main, &s.footer, &footer)
                    },
                    on_page.as_ref(),
                )
            {
                cb(page, window, cx);
            }
        })
        // 三根细线：线长随按压进度收缩（rest 14 → 9），线色 α×0.72 由快照的
        // pressed 决定。动画 = QVariantAnimation OutCubic 100ms（press）/
        // 160ms（release）——QNumberStyleAnimation 覆写不涉及（纯动画类，缓动
        // 有效），落 with_animation epoch 重播 + gen 0 静态兜底（T16 判例；
        // Qt 从当前进度续播以重放近似，在案。with_spring 内 canvas 本环境
        // 实测不渲染，with_animation+canvas 为 arrows 实证可用组合）。
        .child({
            let base_el = div().absolute().inset_0();
            if press_gen == 0 {
                base_el
                    .child(hamburger_lines(0.0, pressed, hamburger_color))
                    .into_any_element()
            } else {
                base_el
                    .with_animation(
                        child_id(&id, format!("hamburger-{}", press_gen)),
                        Animation::new(Duration::from_millis(if press_target {
                            NAV_TOGGLE_PRESS_MS
                        } else {
                            NAV_TOGGLE_RELEASE_MS
                        }))
                        .with_easing(ease_out_cubic),
                        move |el, t: f32| {
                            let progress = if press_target { t } else { 1.0 - t };
                            el.child(hamburger_lines(progress, pressed, hamburger_color))
                        },
                    )
                    .into_any_element()
            }
        })
}

/// 钮面/条目卡内缩 2 圆角 4 底。
fn card_inset_bg(color: Hsla) -> Div {
    div()
        .absolute()
        .left(px(NAV_CARD_INSET as f32))
        .right(px(NAV_CARD_INSET as f32))
        .top(px(NAV_CARD_INSET as f32))
        .bottom(px(NAV_CARD_INSET as f32))
        .rounded(px(NAV_CARD_RADIUS as f32))
        .bg(color)
}

fn selected_page_of(
    main_pane: &NavPaneState,
    main: &[NavItem],
    footer_pane: &NavPaneState,
    footer: &[NavItem],
) -> Option<i32> {
    main_pane
        .selected
        .and_then(|sid| nav_find_id(main, sid))
        .or_else(|| footer_pane.selected.and_then(|sid| nav_find_id(footer, sid)))
}

/// 汉堡三线（中心 y = floor(h/2)+0.5，线长随 press 收缩；线粗 1.15）。
/// 以绝对定位 div 落地——canvas paint_path 横向线段本环境实测不渲染
/// （crate 内横向线均为 fill-quad/div 先例：水波 quad、指示器 div），在案。
fn hamburger_lines(press: f32, physical_press: bool, color: Hsla) -> Div {
    let color = if physical_press {
        let mut c = color;
        c.a *= NAV_HAMBURGER_PRESS_ALPHA as f32;
        c
    } else {
        color
    };
    let len = nav_hamburger_length(press);
    let mut el = div().absolute().inset_0();
    for dy in [-NAV_HAMBURGER_GAP, 0.0, NAV_HAMBURGER_GAP] {
        el = el.child(
            div()
                .absolute()
                .left(px((NAV_COMPACT_WIDTH / 2.0 - len / 2.0) as f32))
                .top(px(((NAV_ROW_HEIGHT / 2.0).floor() + 0.5 + dy - NAV_HAMBURGER_THICKNESS / 2.0)
                    as f32))
                .w(px(len as f32))
                .h(px(NAV_HAMBURGER_THICKNESS as f32))
                .rounded(px(NAV_HAMBURGER_THICKNESS as f32 / 2.0))
                .bg(color),
        );
    }
    el
}

/// 行列表 + 指示器（单窗格）。
#[allow(clippy::too_many_arguments)]
fn build_nav_list(
    base: &ElementId,
    state: Entity<NavigationViewState>,
    items: &[NavItem],
    pane: &NavPaneState,
    footer: bool,
    on_page: Option<Rc<dyn Fn(i32, &mut Window, &mut App)>>,
    icon_mode: bool,
    stretch: bool,
    press_bg: Hsla,
    hover_bg: Hsla,
    text_color: Hsla,
    accent: Hsla,
) -> gpui_kit::Stateful<Div> {
    // 图标模式：全部折叠（状态已随 toggle_wide 迁移，这里按空集展平 = 仅顶层）
    let empty = HashSet::new();
    let expanded_set = if icon_mode { &empty } else { &pane.expanded };
    let rows = flatten_nav(items, expanded_set);
    let selected = pane.selected;
    let pane_tag = if footer { "footer" } else { "main" };

    let mut list = div()
        .id(child_id(base, format!("list-{}", pane_tag)))
        .a11y_role(a11y::Role::Tree)
        .a11y_id(a11y::id("nav", &format!("{}-list", pane_tag)))
        .a11y_label(a11y::label(a11y::KEY_NAV_PANE))
        .relative()
        .flex()
        .flex_col();
    if stretch {
        list = list.flex_1().min_h(px(0.)).overflow_hidden();
    } else {
        // 页脚 autoHeightByItems：条目数×38 固定高
        let h = rows.len() as f32 * NAV_ROW_HEIGHT as f32;
        list = list.h(px(h)).overflow_hidden();
    }

    for row in &rows {
        list = list.child(nav_row_element(
            base,
            state.clone(),
            footer,
            row,
            icon_mode,
            selected == Some(row.id),
            expanded_set.contains(&row.id),
            pane.expand_gen.get(&row.id).copied(),
            &on_page,
            press_bg,
            hover_bg,
            text_color,
        ));
    }

    list.child(build_indicator(
        child_id(base, format!("ind-{}", pane_tag)),
        &rows,
        &pane.indicator,
        selected,
        accent,
    ))
}

/// 选中指示器（容器层 overlay：Qt 逐条目裁剪两段式的等价输出）。
fn build_indicator(
    key: ElementId,
    rows: &[NavRow],
    indicator: &NavIndicatorState,
    selected: Option<usize>,
    accent: Hsla,
) -> AnyElement {
    // 行几何：y = 可见序×38；x = 缩进 + 3.5
    let seg_of = |id: usize| -> Option<NavSeg> {
        rows.iter().position(|r| r.id == id).map(|i| {
            NavSeg::for_row(
                rows[i].depth as f64 * NAV_INDENT,
                i as f64 * NAV_ROW_HEIGHT,
                NAV_ROW_HEIGHT,
            )
        })
    };
    let none = || div().absolute().inset_0().into_any_element();

    // 归一化：有选中但指示器未跟踪（调用方直设初始态）→ 稳态；
    // Exiting（无选中）→ 动画离场；其余（from/to/phase 齐备且目标匹配）→ 动画。
    let (from_seg, to_seg, phase) =
        if let (Some(from), Some(to), Some(ph)) = (indicator.from, indicator.to, indicator.phase)
        {
            if selected == Some(to) || (ph == NavIndicatorPhase::Exiting && selected.is_none()) {
                match (seg_of(from), seg_of(to)) {
                    (Some(f), Some(t)) => (f, t, Some(ph)),
                    _ => return none(),
                }
            } else {
                return none();
            }
        } else if let Some(sel) = selected {
            match seg_of(sel) {
                Some(s) => (s, s, None),
                None => return none(),
            }
        } else {
            return none();
        };

    let inset = nav_indicator_inset(NAV_ROW_HEIGHT);
    // Entering/Exiting 的行缘端点（direction：up = 顶缘、down/None = 底缘）。
    let dir = indicator.direction.unwrap_or(NavDirection::Down);
    let (from_seg, to_seg, phase) = match phase {
        Some(NavIndicatorPhase::Entering) => {
            let edge_top = if dir == NavDirection::Up {
                to_seg.top
            } else {
                to_seg.top + to_seg.h
            };
            (NavSeg::new(to_seg.x, edge_top, 0.0), to_seg, phase)
        }
        Some(NavIndicatorPhase::Exiting) => {
            let from_bottom = from_seg.top + from_seg.h;
            let edge_top = if dir == NavDirection::Up {
                from_seg.top - inset
            } else {
                from_bottom + inset
            };
            (from_seg, NavSeg::new(from_seg.x, edge_top, 0.0), phase)
        }
        other => (from_seg, to_seg, other),
    };

    match phase {
        None => {
            // 稳态：原地出现（seed），无动画
            let segs = nav_indicator_segments(from_seg, to_seg, inset, None, 1.0);
            let mut el = div().absolute().inset_0();
            for s in &segs {
                el = el.child(seg_div(s, accent));
            }
            el.into_any_element()
        }
        Some(ph) => div()
            .absolute()
            .inset_0()
            .with_animation(
                child_id(&key, format!("anim-{}", indicator.epoch)),
                Animation::new(Duration::from_millis(NAV_INDICATOR_MS)),
                move |el, t: f32| {
                    let segs = nav_indicator_segments(from_seg, to_seg, inset, Some(ph), t);
                    let mut el = el;
                    for s in &segs {
                        el = el.child(seg_div(s, accent));
                    }
                    el
                },
            )
            .into_any_element(),
    }
}

fn seg_div(s: &NavSeg, accent: Hsla) -> Div {
    div()
        .absolute()
        .left(px(s.x as f32))
        .top(px(s.top as f32))
        .w(px(NAV_INDICATOR_W as f32))
        .h(px(s.h.max(0.0) as f32))
        .rounded(px(NAV_INDICATOR_RADIUS as f32))
        .bg(accent)
}

/// 单行（条目卡 + 图标槽 + 文本 + 分支箭头 + 箭头生成区）。
#[allow(clippy::too_many_arguments)]
fn nav_row_element(
    base: &ElementId,
    state: Entity<NavigationViewState>,
    footer: bool,
    row: &NavRow,
    icon_mode: bool,
    is_sel: bool,
    is_open: bool,
    arrow_gen: Option<(u64, bool)>,
    on_page: &Option<Rc<dyn Fn(i32, &mut Window, &mut App)>>,
    press_bg: Hsla,
    hover_bg: Hsla,
    text_color: Hsla,
) -> AnyElement {
    let pane_tag = if footer { "footer" } else { "main" };
    let id = child_id(base, format!("{}-row-{}", pane_tag, row.id));
    let group_name = SharedString::from(format!("{}-{}-row-{}", base, pane_tag, row.id));
    let is_branch = row.is_branch;
    let show_arrow = is_branch && !icon_mode;
    let on_page2 = on_page.clone();
    let row_id = row.id;
    let page = row.page;
    let is_footer = footer;

    let mut row_el = div()
        .id(id.clone())
        .a11y_role(a11y::Role::TreeItem)
        .a11y_id(a11y::id("nav", &format!("{}-item-{}", pane_tag, row.id)))
        .a11y_label(row.text.clone())
        .a11y_selected(is_sel)
        .aria_level(row.depth + 1)
        .when(is_branch, |d| d.a11y_expanded(is_open))
        .group(group_name.clone())
        .relative()
        .flex_shrink_0()
        .w_full()
        .h(px(NAV_ROW_HEIGHT as f32))
        .cursor_pointer()
        // 选中卡：通宽内缩 2 圆角 4（缩进行 = 装饰列左段 + 条目右段拼合，
        // 缩进只移内容）；文字恒 Text 色不反色（WinUI subtle 选中语义）。
        .when(is_sel, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(NAV_CARD_INSET as f32))
                    .right(px(NAV_CARD_INSET as f32))
                    .top(px(NAV_CARD_INSET as f32))
                    .bottom(px(NAV_CARD_INSET as f32))
                    .rounded(px(NAV_CARD_RADIUS as f32))
                    .bg(press_bg),
            )
        })
        .when(!is_sel, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(NAV_CARD_INSET as f32))
                    .right(px(NAV_CARD_INSET as f32))
                    .top(px(NAV_CARD_INSET as f32))
                    .bottom(px(NAV_CARD_INSET as f32))
                    .rounded(px(NAV_CARD_RADIUS as f32))
                    .bg(hover_bg)
                    .opacity(0.)
                    .group_hover(group_name.clone(), |s| s.opacity(1.)),
            )
        })
        // 显式行高 38 不参与压缩（T11 判例：缺省 flex-shrink=1 会把溢出窗格的
        // 行等比压扁 → 指示器 38px 网格模型错位）；溢出由窗格 overflow_hidden 裁剪。
        // 点击任意处先选中（mousePressEvent setCurrentIndex 直译）；
        // pageIndexChanged → on_page_change。
        .on_click({
            let state = state.clone();
            let on_page = on_page2.clone();
            move |_, window, cx| {
                let mut changed = false;
                state.update(cx, |s, cx| {
                    changed = s.select(is_footer, row_id);
                    cx.notify();
                });
                if changed
                    && let Some(cb) = &on_page
                {
                    cb(page, window, cx);
                }
            }
        });

    // 内容：缩进 = depth×20；图标槽 24（15px 字形居中）+ 文本（13px，
    // ElideRight）。图标模式文字清空（Qt setText("") 直译）。
    let content = div()
        .absolute()
        .left(px((row.depth as f64 * NAV_INDENT) as f32))
        .top(px(0.))
        .bottom(px(0.))
        .right(px(0.))
        .flex()
        .flex_row()
        .items_center()
        .overflow_hidden();
    let content = if !icon_mode {
        let text = div()
            .ml(px(NAV_TEXT_INSET as f32))
            .flex_1()
            .min_w_0()
            .text_size(px(NAV_FONT_SIZE as f32))
            .text_color(text_color)
            .child(div().truncate().child(row.text.clone()));
        match &row.icon {
            Some(icon) => content
                .child(
                    div()
                        .w(px(NAV_ICON_SLOT_W as f32))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .text_size(px(15.))
                        .text_color(text_color)
                        .child(icon.clone()),
                )
                .child(text),
            None => content.child(text),
        }
    } else {
        match &row.icon {
            Some(icon) => content.child(
                div()
                    .w(px(NAV_ICON_SLOT_W as f32))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .text_size(px(15.))
                    .text_color(text_color)
                    .child(icon.clone()),
            ),
            None => content,
        }
    };
    row_el = row_el.child(content);

    // 分支箭头（ChevronDownMed：收起朝下、展开旋转 180° 朝上；200ms 线性换
    // key 重播；从未切换过的分支画静态角；图标模式无箭头）+ 右缘 30px 生成
    // 区（点击切换展开/收起——setCurrentIndex 已由行 on_click 承担，两 handler
    // 幂等叠加 = Qt「先选中再拦截」语义）。
    if show_arrow {
        let arrow_inner: AnyElement = match arrow_gen {
            Some((agen, opening)) => div()
                .absolute()
                .inset_0()
                .with_animation(
                    child_id(&id, format!("arrow-{}", agen)),
                    Animation::new(Duration::from_millis(NAV_BRANCH_MS)),
                    move |el, t: f32| {
                        el.child(branch_arrow_canvas(nav_arrow_angle(opening, t), text_color))
                    },
                )
                .into_any_element(),
            None => div()
                .absolute()
                .inset_0()
                .child(branch_arrow_canvas(nav_arrow_angle(is_open, 1.0), text_color))
                .into_any_element(),
        };
        let arrow = div()
            .absolute()
            .right(px(NAV_ARROW_RIGHT_INSET as f32))
            .top(px(0.))
            .bottom(px(0.))
            .w(px(NAV_ARROW_BOX_W as f32))
            .flex()
            .items_center()
            .justify_center()
            .child(arrow_inner);
        row_el = row_el
            .child(arrow)
            .child(
                div()
                    .id(child_id(&id, format!("{}-arrow-zone", pane_tag)))
                    .absolute()
                    .right(px(0.))
                    .top(px(0.))
                    .bottom(px(0.))
                    .w(px(NAV_ARROW_ZONE as f32))
                    .on_mouse_down(
                        MouseButton::Left,
                        {
                            let state = state.clone();
                            move |_, _window, cx| {
                                state.update(cx, |s, cx| {
                                    s.toggle_branch(is_footer, row_id);
                                    cx.notify();
                                });
                            }
                        },
                    ),
            );
    }

    row_el.into_any_element()
}

/// 分支箭头 canvas（折线随 angle 旋转，绕盒中心；canvas 坐标 = 盒内 + origin）。
fn branch_arrow_canvas(angle_deg: f64, color: Hsla) -> Canvas<()> {
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let w = f64::from(bounds.size.width);
            let h = f64::from(bounds.size.height);
            let pts =
                nav_chevron_points(NAV_ARROW_GLYPH_HW, NAV_ARROW_GLYPH_HH, angle_deg, w / 2.0, h / 2.0);
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let mut b = PathBuilder::stroke(px(1.5));
            b.move_to(point(px(pts[0].0 as f32 + ox), px(pts[0].1 as f32 + oy)));
            b.line_to(point(px(pts[1].0 as f32 + ox), px(pts[1].1 as f32 + oy)));
            b.line_to(point(px(pts[2].0 as f32 + ox), px(pts[2].1 as f32 + oy)));
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .inset_0()
}

// ---------------------------------------------------------------------------
// 单测
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn demo_tree() -> Vec<NavItem> {
        vec![
            NavItem::new("主页", 0),
            NavItem::new("项目", 1).with_children(vec![
                NavItem::new("概览", 2),
                NavItem::new("文件", 3),
                NavItem::new("历史", 4),
            ]),
            NavItem::new("仓库", 5),
            NavItem::new("标签", 6),
        ]
    }

    #[test]
    fn test_flatten_nav_preorder_and_visibility() {
        let tree = demo_tree();
        let mut expanded = HashSet::new();
        // 全收起：仅顶层入行；前序编号对全部节点分配（隐藏子级也占号）
        // → 顶层 id = 0/1/5/6
        let rows = flatten_nav(&tree, &expanded);
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![0, 1, 5, 6]);
        assert_eq!(rows[1].is_branch, true);
        assert_eq!(rows[0].is_branch, false);
        assert_eq!(rows[1].text, "项目");
        assert_eq!(rows[1].page, 1);
        // 展开分支 1：子级 2/3/4 依次入行（depth 1），顶层 id 不漂移
        expanded.insert(1);
        let rows = flatten_nav(&tree, &expanded);
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(rows[2].depth, 1);
        assert_eq!(rows[2].page, 2);
    }

    #[test]
    fn test_text_switch_width() {
        // Qt 整数除法：44 + (200−44)*2/3 = 44 + 104 = 148
        assert_eq!(nav_text_switch_width(NAV_COMPACT_WIDTH, NAV_EXPANDED_WIDTH), 148.0);
        // width ≥ 148 显示文字（首帧 280ms 动画中段翻转）
        assert!(148.0 >= nav_text_switch_width(NAV_COMPACT_WIDTH, NAV_EXPANDED_WIDTH));
        assert!(147.0 < nav_text_switch_width(NAV_COMPACT_WIDTH, NAV_EXPANDED_WIDTH));
    }

    #[test]
    fn test_indicator_inset() {
        // rect.height()/3.5 = 38/3.5 = 10.857…；条高 16.286
        let inset = nav_indicator_inset(NAV_ROW_HEIGHT);
        assert!((inset - 10.857_142_857).abs() < 1e-6);
        let seg = NavSeg::for_row(0.0, 0.0, NAV_ROW_HEIGHT);
        assert!((seg.h - (NAV_ROW_HEIGHT - inset * 2.0)).abs() < 1e-9);
        assert!((seg.h - 16.285_714).abs() < 1e-4);
        assert!((seg.x - NAV_INDICATOR_X).abs() < 1e-12);
    }

    #[test]
    fn test_segments_steady_and_same_row() {
        let a = NavSeg::new(3.5, 10.857, 16.286);
        let b = NavSeg::new(23.5, 48.857, 16.286);
        let inset = nav_indicator_inset(NAV_ROW_HEIGHT);
        // 稳态（None）：直画目标段
        assert_eq!(nav_indicator_segments(a, b, inset, None, 0.0), vec![b]);
        // 同项（|Δtop|<0.5）：smoothStep 单段插值；p=0.5 → 中点
        let same_from = NavSeg::new(3.5, 10.0, 16.0);
        let same_to = NavSeg::new(3.5, 10.4, 16.0);
        let mid = nav_indicator_segments(same_from, same_to, inset, Some(NavIndicatorPhase::Slide), 0.5);
        let t = smooth_step(0.5) as f64; // 0.5
        assert!((mid[0].top - (10.0 + 0.4 * t)).abs() < 1e-9);
        assert_eq!(mid[0].x, 3.5);
    }

    #[test]
    fn test_segments_slide_two_halves() {
        let inset = nav_indicator_inset(NAV_ROW_HEIGHT); // ≈10.857
        let from = NavSeg::new(3.5, 0.0 * NAV_ROW_HEIGHT + inset, NAV_ROW_HEIGHT - inset * 2.0);
        let to = NavSeg::new(3.5, 1.0 * NAV_ROW_HEIGHT + inset, NAV_ROW_HEIGHT - inset * 2.0);
        // p=0：只在 from 项，静止态（t=0 → 原段）
        let s0 = nav_indicator_segments(from, to, inset, Some(NavIndicatorPhase::Slide), 0.0);
        assert_eq!(s0.len(), 1);
        assert!((s0[0].top - from.top).abs() < 1e-9);
        assert!((s0[0].h - from.h).abs() < 1e-9);
        // p=0.25（前半）：向下伸展越过 from 行底缘（h > from.h）
        let s25 = nav_indicator_segments(from, to, inset, Some(NavIndicatorPhase::Slide), 0.25);
        assert!(s25[0].h > from.h);
        assert!((s25[0].top - from.top).abs() < 1e-9);
        // p=0.5 切 x（此处 x 相同）；p=0.75（后半）：自 to 行上缘外收缩（h > to.h）
        let s75 = nav_indicator_segments(from, to, inset, Some(NavIndicatorPhase::Slide), 0.75);
        assert!(s75[0].h > to.h);
        assert!((s75[0].top + s75[0].h - (to.top + to.h)).abs() < 1e-9);
        // p=1：落位 to 段
        let s100 = nav_indicator_segments(from, to, inset, Some(NavIndicatorPhase::Slide), 1.0);
        assert_eq!(s100.len(), 1);
        assert!((s100[0].top - to.top).abs() < 1e-9);
        assert!((s100[0].h - to.h).abs() < 1e-9);
    }

    #[test]
    fn test_segments_entering_exiting_halves() {
        let inset = nav_indicator_inset(NAV_ROW_HEIGHT);
        let to = NavSeg::new(23.5, NAV_ROW_HEIGHT + inset, NAV_ROW_HEIGHT - inset * 2.0);
        // Entering：来源 = to 行底缘（direction 缺省 down → fromTop = to.top+to.h，
        // moving_up），只画后半；p<0.5 空、p=1 落位
        let from_edge = NavSeg::new(to.x, to.top + to.h, 0.0);
        let e0 = nav_indicator_segments(from_edge, to, inset, Some(NavIndicatorPhase::Entering), 0.0);
        assert!(e0.is_empty());
        let e75 = nav_indicator_segments(from_edge, to, inset, Some(NavIndicatorPhase::Entering), 0.75);
        assert_eq!(e75.len(), 1);
        assert!((e75[0].top - to.top).abs() < 1e-9);
        assert!(e75[0].h > to.h); // 自下缘外（to_item_bottom）收缩中
        let e1 = nav_indicator_segments(from_edge, to, inset, Some(NavIndicatorPhase::Entering), 1.0);
        assert!((e1[0].h - to.h).abs() < 1e-9);
        // Exiting：目标 = from 行下缘外（toH = 0），只画前半；p=1 无段（离场完成）
        let from = NavSeg::new(3.5, inset, NAV_ROW_HEIGHT - inset * 2.0);
        let to_edge = NavSeg::new(3.5, from.top + from.h + inset, 0.0);
        let x50 = nav_indicator_segments(from, to_edge, inset, Some(NavIndicatorPhase::Exiting), 0.5);
        assert!(x50.is_empty()); // p≥0.5 且 draw_second=false
        let x100 = nav_indicator_segments(from, to_edge, inset, Some(NavIndicatorPhase::Exiting), 1.0);
        assert!(x100.is_empty());
        let x25 = nav_indicator_segments(from, to_edge, inset, Some(NavIndicatorPhase::Exiting), 0.25);
        assert_eq!(x25.len(), 1);
        assert!(x25[0].h > from.h); // 向下缘外伸展中
    }

    #[test]
    fn test_top_ancestor_and_flip_selection() {
        let tree = demo_tree();
        // 顶层祖先：3（文件）→ 1（项目）；顶层项自身
        assert_eq!(nav_top_ancestor(&tree, 3), 1);
        assert_eq!(nav_top_ancestor(&tree, 2), 1);
        assert_eq!(nav_top_ancestor(&tree, 0), 0);
        // 进入图标模式：深层选中迁到顶层并暂存
        let (sel, saved) = nav_flip_selection(&tree, Some(3), None, true);
        assert_eq!(sel, Some(1));
        assert_eq!(saved, Some((1, 3)));
        // 顶层选中进入：不变
        let (sel, saved) = nav_flip_selection(&tree, Some(0), None, true);
        assert_eq!(sel, Some(0));
        assert_eq!(saved, None);
        // 退回展开模式：恢复暂存子项
        let (sel, saved) = nav_flip_selection(&tree, Some(1), Some((1, 3)), false);
        assert_eq!(sel, Some(3));
        assert_eq!(saved, None);
        // 暂存不匹配：不变
        let (sel, saved) = nav_flip_selection(&tree, Some(2), Some((1, 3)), false);
        assert_eq!(sel, Some(2));
        assert_eq!(saved, Some((1, 3)));
    }

    #[test]
    fn test_find_page_and_id() {
        let tree = demo_tree();
        assert_eq!(nav_find_page(&tree, 4), Some(4)); // 历史
        assert_eq!(nav_find_page(&tree, 0), Some(0));
        assert_eq!(nav_find_page(&tree, 99), None);
        assert_eq!(nav_find_id(&tree, 3), Some(3));
        assert_eq!(nav_find_id(&tree, 1), Some(1));
    }

    #[test]
    fn test_hamburger_and_arrow() {
        // 线长端点 14/9、中点插值
        assert_eq!(nav_hamburger_length(0.0), NAV_HAMBURGER_REST);
        assert_eq!(nav_hamburger_length(1.0), NAV_HAMBURGER_PRESSED);
        assert!((nav_hamburger_length(0.5) - 11.5).abs() < 1e-9);
        // 箭头角度：收起 0（朝下）/展开 180（朝上）；动画反向
        assert_eq!(nav_arrow_angle(false, 1.0), 0.0);
        assert_eq!(nav_arrow_angle(true, 1.0), 180.0);
        assert_eq!(nav_arrow_angle(true, 0.0), 0.0);
        assert_eq!(nav_arrow_angle(false, 0.0), 180.0);
        // 箭头生成区：格右缘 30px 内（click_x > right−30）
        assert!(nav_arrow_zone_hit(69.0, 100.0) == false);
        assert!(nav_arrow_zone_hit(70.0, 100.0) == false);
        assert!(nav_arrow_zone_hit(70.5, 100.0));
        // 旋转几何：0° 朝下（顶点向下）；180° 朝上
        let pts0 = nav_chevron_points(5.0, 2.5, 0.0, 0.0, 0.0);
        assert!((pts0[2].1 - 2.5).abs() < 1e-9);
        let pts180 = nav_chevron_points(5.0, 2.5, 180.0, 0.0, 0.0);
        assert!((pts180[2].1 + 2.5).abs() < 1e-9);
    }

    #[test]
    fn test_text_left_inset() {
        assert_eq!(nav_text_left(true), NAV_TEXT_LEFT_ICON);
        assert_eq!(nav_text_left(false), NAV_TEXT_INSET);
        assert_eq!(nav_text_left(true), 26.0);
        assert_eq!(nav_text_left(false), 2.0);
    }

    #[test]
    fn test_subtle_colors() {
        let light = theme::palette::standard_palette(ColorType::Light);
        let dark = theme::palette::standard_palette(ColorType::Dark);
        // 黑 α4%（10）/α5.5%（14）；白 α6.05%（15）/α4.19%（11）
        assert_eq!(nav_subtle_hover(&light).to_hex(), "#0000000A");
        assert_eq!(nav_subtle_pressed(&light).to_hex(), "#0000000E");
        assert_eq!(nav_subtle_hover(&dark).to_hex(), "#FFFFFF0F");
        assert_eq!(nav_subtle_pressed(&dark).to_hex(), "#FFFFFF0B");
    }
}
