//! DTabBar 基础（T18）——QTabBar/DTabBar 的 GPUI 移植（closable/movable/
//! 拖入反馈；跨窗拖拽 P2）。
//!
//! 真值来源：`dtkwidget/src/widgets/dtabbar.cpp` + `dde-qt6integration`
//! chameleon 样式（`styleplugins/chameleon/chameleonstyle.cpp`
//! `CE_TabBarTab`/`PE_IndicatorTabClose`/`sizeFromContents(CT_TabBarTab)`）
//! + 本机 DTK 6.7 oracle 实测（DTabBar 40 高、浅/深两套 grab）。
//!
//! 像素规格（oracle 实测 + 样式源码，T46 复核）：
//! - 标签条高 40；tab 命中矩形高 36（上下各 2）；绘制矩形 = 命中矩形左右各内缩
//!   6、上下各内缩 1 → 34 高；圆角 PM_FrameRadius（普通 8 / 紧凑 6）。
//! - 宽度 = 文本宽 + 50（无关闭钮）/ + 60（closable，多出 TabBar_TabMargin 10）；
//!   图标再 +14(PM_SmallIconSize) + 10(Icon_Margins)。实测（16px 字体）：
//!   "标签一" 48→108、"Tab 2" 40→100、"一个比较长的标签名称" 160→220、
//!   带图标 "带图标" 48→132（+24）。
//! - **字号 = 16px（12pt）**：DTabBar 不绑 DFontSizeManager，用应用默认字体
//!   （oracle QFontInfo 实测 Source Han Sans SC 12pt/pixelSize 16/行高 24）。
//!   T18 曾按 T6=14px 实现，导致所有标签窄 6px。
//! - 文本布局（QTabBar + chameleon drawTabBarLabel + DTabBar::paintEvent）：
//!   绘制矩形内的标签区 = 命中矩形左右各内缩 5（chameleon CE_TabBarTab 的
//!   TabBar_TabMargin/2），再左右各内缩 8（PM_TabBarTabHSpace/2 = 2×radius/2）；
//!   paint-local 文本区 = [8 + 图标增量, 宽−7)（drawItemText 的 rect 右移 1、
//!   左移 1 后等价中心 +0.5px）。**DTabBar::paintEvent 强制 rightButtonSize 为空**
//!   → 关闭钮不占文本区（文本始终在整条居中）。有图标时图标盒 14 在 paint-local
//!   (7,9)（14 = PM_SmallIconSize；y = label 矩形整型中心 −7 = 9，比绘制矩形
//!   居中高 1px），文本区左移到 26。以上是默认档；[`TabItem::icon_size`]
//!   可覆盖图标边长（宽度增量、文本区左移量随动），[`TabItem::icon_inline`]
//!   把图标与文本改为整体居中、文本紧跟图标左对齐。
//! - 选中底 Highlight、文字 HighlightedText；未选中底 ItemBackground
//!   （黑 3% / 白 5%），hover 底 ObviousBackground（黑/白 10%）；文字
//!   WindowText（α .7）。
//! - 关闭钮：**仅当前（选中）标签显示**（DTabBar::updateCloseButtonVisible 只
//!   setVisible(i == current)；chameleon 的 visible_close_button 也只认 selected，
//!   hover 不算）。22×22 槽位（PM_TabCloseIndicatorWidth），位于命中矩形右缘
//!   内缩 8（= 绘制矩形右缘内缩 3），居中绘制 17px 圆：浅色白圆 #FFF + 5% 黑
//!   描边 + 5px X #536076；深色圆 #6D6D6D + X #C0C6D4。
//! - 添加钮：DIconButton(SP_IncreaseElement) 36×36（PM_ButtonMinimizedSize）位于
//!   标签末尾 +10（refreshSpacers addBtnL）、条内 y=2；chameleon
//!   PE_PanelButtonCommand = 36×36 圆角 8 的 Light→Dark 竖向渐变
//!   （浅 #E6E6E6→#E3E3E3 / 深 #484848→#414141）+ 1px FrameBorder；加号
//!   button_add DCI 12×12（约 1.4px 笔、浅 α.34 / 深 α.60）。hover/press 不改底色。
//! - 拖入反馈：全条遮罩 maskColor = rgba(0,0,255,125)（DTabBar topFullWidget）；
//!   新插入标签闪烁 flashColor 同色：**填满命中矩形**（tab.rect，36 高、无圆角
//!   ——不是绘制矩形），500ms × 3 次、透明度 1↔0 交替（startTabFlash）。
//! - 移动：拖动超过 startDragDistance(10) 进入拖拽；插入位 = 指针位于 tab 中心
//!   左侧 → 该下标，否则 +1（tabInsertIndexFromMouse）；释放即重排。本实现为
//!   基础版：拖拽期按预览顺序即时让位，不做 Qt 的 floating movingTab 动画。
//!
//! 拖出标签：拖动中指针离开标签条（上下越界或左右超出条宽，见
//! [`drag_out_of_bar`]）后释放 → 回调 [`TabBar::on_drag_out`]，由调用方新建窗口
//! 并接管该标签的页面（原版 `TabBar::handleTabReleased` /
//! `createWindowFromTermPage`）。在条内释放仍按预览顺序重排。
//!
//! 未实现（P2/后续）：跨窗口拖入（需要全局拖拽会话与 MIME，原版
//! `insertFromMimeData*`）、滚动箭头（溢出时 QTabBar 自带滚动条替换为
//! DIconButton 左右钮）、竖直 shape、圆形/三角 tab、双击事件。
//!
//! # Fluent 九种呈现样式（T3/A3）
//!
//! [`TabBar::style`] 可把组件切到 FluentUI3Style 的 `TabBarStyle` 九种呈现
//! （`fluentui3styleproperties.h` 枚举；默认 [`TabBarStyle::Dtk`] 保持上面的
//! DTabBar 观感，标题栏等既有用法不受影响）：
//! Capsule / Pivot_Grow / Pivot_Slide / Pivot_Stretch / PillTabs（Fluent 默认）/
//! Segmented_Slide / Segmented_Fade / Navigation / Segmented_WinUI3。
//!
//! 像素规格（fluentui3style.cpp `drawTabBarTabShape` 分发 + 各 draw*Tab +
//! `sizeFromContents(CT_TabBarTab)`）：
//! - 条高：基础 32；Pivot×3 = max(32, 6 + 文本行高 + 5 + 3 + 4)（本库 16px
//!   DTK 字体行高 24 → 42）；Segmented_Slide/Fade = 32 + 10 = 42；
//!   Capsule 只加宽（+30）不加高；Navigation 纵向条目高 32、相邻间隙 4。
//! - 标签宽：沿用本库 DTK 基数（文本 + 50，`tab_width_for`）——Fluent 上游
//!   继承宿主平台样式的宽度，几何重心在绘制层；Capsule 再 +30。
//! - Pill：tab 矩形左右内缩（首/末 1、中间 2）、上下 2，圆角 2，1px
//!   controlStrokePrimary 描边；底 = 选中 tabBarSelectedBackground（浅
//!   #CECECE / 深 #525254）、hover tabBarHoverBackground（黑 7%/白 12%）、
//!   常态 window()。Navigation 横向即 Pill（上游 `drawNavigationTab`
//!   对非 West/East shape 直接转调 `drawPillTab`）。
//! - Capsule：全矩形圆角 7；选中 =「底部两侧外扩 14px」的盖形
//!   （buildRoundedPolyline 折线圆角化）；hover = 顶圆角块；常态不画、无描边。
//! - Pivot×3：标签无任何底色，仅选中标签底部画 accent 指示条（3 高、圆角
//!   1.5、定长 min(24, 宽−2×内缩) 居中；Grow/Slide 内缩 15、Stretch 20）。
//!   Grow 300ms 从中心展开；Slide 200ms 定宽（min(fromW,toW)）中心
//!   easeOutCubic 滑动；Stretch 450ms 先朝起点外缘拉伸（0.66 前相位）再
//!   easeOutBack 微弹落位。
//! - Segmented_Slide/Fade：tab 矩形左右内缩（首/末 4、中间各 2）、上下 4，
//!   圆角 4（secondLevelRoundingRadius 默认）；非选中 hover/press 用
//!   subtleHighlight/subtlePressed。Slide 的选中填充（tabBarSelectedBackground）
//!   整块 300ms 线性滑动；Fade 新旧选中填充 600ms 交叉淡化。
//! - Segmented_WinUI3：无内缩；非选中 hover/press 内缩 3 的圆角 4 块；选中 =
//!   fillControlDefault（白 70%/白 6%）卡片 + 1px frameColorLight 描边 +
//!   底部 16×2 accent 指示条（圆角 1、底距 3.5）120ms 生长，按下压扁半宽。
//! - Navigation（纵向 West）：条目选中 tabBarSelectedBackground 圆角 4、
//!   hover tabBarHoverBackground；左缘 3px accent 指示条（上下内缩 8）
//!   160ms 从中心竖向生长；文字左对齐（左 5 = 指示条 3 + 间隙 2、右 8）。
//! - 文字：选中/hover = textPrimary（浅 黑 89.56% / 深 白），常态 =
//!   textSecondary（浅 黑 60.63% / 深 白 78.6%），居中。
//!
//! 动效真值：上游 `QNumberStyleAnimation::currentValue` 线性覆写了
//! QVariantAnimation 的缓动，`animationValue` 直接读它——**所有
//! `setEasingCurve(...)` 实际无效**，全部按线性时间推进；复合缓动只存在于
//! Pivot_Stretch/Slide 自己的 lambda（smoothStep/easeOutCubic/easeOutBack）。
//! 本实现按 motion 契约等价重写：`with_animation` 线性推进 + 纯函数缓动
//! （时长与相位照抄），选中变化时推进代次重放（元素 id 携带 generation），
//! reduce_motion 直落终态。未做（P2）：SegmentedSemiRound 胶囊化变体、
//! WinUI3 按下压扁的 120ms 独立动画（现为即时 0.5 系数）。

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt as _, App, ClickEvent, ElementId, Entity, Hsla, IntoElement,
    MouseButton, MouseDownEvent, Pixels, Point, RenderOnce, SharedString, TextRun, Window, div,
    font, hsla, linear_color_stop, linear_gradient, px, rgba,
};

use icons::DtkIcon;
use theme::font::DtkThemeFontExt;
use theme::palette::{ColorGroup, Role};
use theme::{ActiveDtkTheme, SizeMode};

use crate::a11y::{self, A11yExt as _};
use crate::buttons::{child_id, frame_radius_for};
use crate::motion::{IndicatorRect, SelectionIndicator};

// ---------------------------------------------------------------------------
// 规格常量（dtabbar.cpp + chameleonstyle.cpp + oracle 实测）
// ---------------------------------------------------------------------------

/// DTabBar 高度（QTabBar 高 36 + 上下 2）。
pub const TAB_BAR_HEIGHT: f64 = 40.0;
/// 标签命中矩形高（bar 40 - 上下 2）。
pub const TAB_HIT_HEIGHT: f64 = 36.0;
/// 标签最小宽度（原版 `TabBar::setTabItemMinWidth(110)`）。
pub const TAB_ITEM_MIN_WIDTH: f64 = 110.0;
/// 标签最大宽度（原版 `TabBar::setTabItemMaxWidth(450)`）。
pub const TAB_ITEM_MAX_WIDTH: f64 = 450.0;
/// 标签命中矩形顶（bar 内 y）。
pub const TAB_HIT_TOP: f64 = 2.0;
/// 绘制矩形相对命中矩形的左右内缩（TabBar_TabMargin/2 + PM_FrameMargins = 5+1）。
pub const TAB_PAINT_INSET_X: f64 = 6.0;
/// 绘制矩形相对命中矩形的上下内缩（PM_FrameMargins = 1）。
pub const TAB_PAINT_INSET_Y: f64 = 1.0;
/// 无关闭钮标签的宽度基数（CT_PushButton 文本边距 + 2×FrameRadius 等实测锚点）。
pub const TAB_WIDTH_BASE: f64 = 50.0;
/// closable 额外宽度（TabBar_TabMargin = 10）。
pub const TAB_CLOSE_EXTRA: f64 = 10.0;
/// 关闭钮槽位（PM_TabCloseIndicatorWidth = TabBar_TabButtonSize = 22）。
pub const TAB_CLOSE_SIZE: f64 = 22.0;
/// 关闭钮圆直径（window-close_round 图标内圆按 22 槽缩放 ≈ 17）。
pub const TAB_CLOSE_CIRCLE: f64 = 17.0;
/// 关闭钮 X 笔画长度（图标 5×5 装进 17px 圆）。
pub const TAB_CLOSE_X_SIZE: f64 = 4.0;
/// 关闭钮 X 笔画宽度。
pub const TAB_CLOSE_X_STROKE: f64 = 0.9;
/// 关闭钮槽位距绘制矩形右缘。
pub const TAB_CLOSE_RIGHT_MARGIN: f64 = 3.0;
/// 标签图标尺寸（QTabBar 默认 iconSize = PM_SmallIconSize 14）。
pub const TAB_ICON_SIZE: f64 = 14.0;
/// 图标与文本间距（Icon_Margins = 10 用于宽度；标签内排版是 QTabBar 的固定 4）。
pub const TAB_ICON_GAP: f64 = 10.0;
/// 标签内图标与文本的实际间距（QCommonStylePrivate::tabLayout 的 +4）。
pub const TAB_ICON_LABEL_GAP: f64 = 4.0;
/// 图标盒在绘制矩形内的左边距（paint-local）。
pub const TAB_ICON_LEFT: f64 = 7.0;
/// 图标盒顶（paint-local，比垂直居中高 1px —— label 矩形整型中心 35 − 7）。
pub const TAB_ICON_TOP: f64 = 9.0;
/// 文本区左边距（paint-local，含 drawItemText 的 +1px 位移）。
pub const TAB_TEXT_LEFT: f64 = 8.0;
/// 文本区右边距（paint-local，不含 +1px → 与左边不对称，中心较几何中心 +0.5px）。
pub const TAB_TEXT_RIGHT: f64 = 7.0;
/// 添加钮边长（PM_ButtonMinimizedSize = 36）。
pub const TAB_ADD_BUTTON_SIZE: f64 = 36.0;
/// 添加钮前间距（refreshSpacers：addBtnL = 10）。
pub const TAB_ADD_GAP: f64 = 10.0;
/// 添加钮在条内的顶（36 高居中于 40 条）。
pub const TAB_ADD_TOP: f64 = 2.0;
/// 加号边长（DIconButton iconSize 12）。
pub const TAB_ADD_PLUS_SIZE: f64 = 12.0;
/// 加号笔画宽度（DCI button_add ≈1.4px）。
pub const TAB_ADD_PLUS_STROKE: f64 = 1.3;
/// 标签文字字号（应用默认字体 12pt = 16px，oracle QFontInfo 实测）。
pub const TAB_FONT_SIZE: f64 = 16.0;
/// 开始拖拽的位移阈值（QApplication::startDragDistance 典型值 10）。
pub const TAB_DRAG_DISTANCE: f64 = 10.0;
/// 拖出判定：指针离开标签条边缘超过该距离即视为“拖出成新窗口”。
/// 原版在条外释放（`tabDroped` 的 target 为空）就新建窗口；这里留出
/// 10px 余量，避免条内重排时轻微越界被误判为拖出。
pub const TAB_DRAG_OUT_MARGIN: f64 = 10.0;
/// 闪烁单次时长（startTabFlash 500ms × loopCount 3）。
pub const TAB_FLASH_LOOP_MS: u64 = 500;
/// 闪烁总时长。
pub const TAB_FLASH_MS: u64 = TAB_FLASH_LOOP_MS * 3;
/// 旧硬编码字体族（T7 起 deprecated）：库默认改走 `DtkTheme` 的
/// `FontConfig`（系统字体）；常量仅为旧 API 兼容保留，下一里程碑删除。
#[deprecated(note = "改用 DtkTheme FontConfig（cx.dtk_font().effective_family()）；下一里程碑删除")]
pub const TAB_FONT_FAMILY: &str = "Noto Sans CJK SC";

/// 标签溢出滚动按钮宽度（QTabBar 滚动箭头；覆盖在标签条两端）。
pub const TAB_SCROLL_BUTTON_WIDTH: f64 = 16.0;

// ---------------------------------------------------------------------------
// dde-file-manager 标题栏标签条（dfmplugin-titlebar/views/tabbar.cpp 常量）
// ---------------------------------------------------------------------------

/// 标签宽上下限（kTabMinWidth / kTabMaxWidth）：标签宽 = 条宽 / 标签数，夹在此区间。
pub const DFM_TAB_MIN_WIDTH: f64 = 90.0;
pub const DFM_TAB_MAX_WIDTH: f64 = 150.0;
/// 首标签前导内缩（无翻页钮时 kLeadingSelectedInsetWithoutPaging，否则同水平内缩）。
pub const DFM_TAB_LEADING_INSET: f64 = 10.0;
/// 标签水平内缩（kTabHorizontalInset）：其余前导、全部尾随。
pub const DFM_TAB_HORIZONTAL_INSET: f64 = 2.0;
/// 选中 / 悬停底色的顶部内缩（kTabTopInset）。
pub const DFM_TAB_TOP_INSET: f64 = 5.0;
/// 悬停底色的底部内缩（kHoverBottomInset）。
pub const DFM_HOVER_BOTTOM_INSET: f64 = 5.0;
/// 分隔线高（kTabSeparatorHeight）。
pub const DFM_TAB_SEPARATOR_HEIGHT: f64 = 16.0;
/// 选中标签蓝色标记边长与到文字的间距（blueMarkerWidth / blueMarkerMargin）。
pub const DFM_TAB_MARKER: f64 = 6.0;
pub const DFM_TAB_MARKER_MARGIN: f64 = 4.0;
/// 文字居中偏移（tabMargin：文字在视觉矩形内居中后整体右移 tabMargin / 2）。
pub const DFM_TAB_TEXT_MARGIN: f64 = 10.0;
/// 选中文字最小左内边距（kSelectedTabMinLeftPadding）。
pub const DFM_SELECTED_TAB_MIN_LEFT_PADDING: f64 = 3.0;
/// 标签内按钮：边长 / 图标边长 / 与视觉矩形右缘的间距
/// （kItemButtonSize / kItemButtonIconSize / kItemButtonMargin）。
pub const DFM_TAB_BUTTON_SIZE: f64 = 20.0;
pub const DFM_TAB_BUTTON_ICON_SIZE: f64 = 14.0;
pub const DFM_TAB_BUTTON_MARGIN: f64 = 4.0;
/// 标签圆角（kTabCornerRadius = kSelectedTabCornerRadius）。
pub const DFM_TAB_RADIUS: f64 = 8.0;
/// 选中形状在标签条底接缝处向两侧外扩的圆角
/// （titlebarwidget.cpp kSelectedTabBottomOuterRadius）。
pub const DFM_TAB_JOIN_RADIUS: f64 = 13.0;
/// 添加钮边长与左间距（addBtn setFixedSize(30, 30)；DTabBar AddButtonLeftMargin）。
pub const DFM_ADD_BUTTON_SIZE: f64 = 30.0;
pub const DFM_ADD_GAP: f64 = 10.0;
/// 标签文字字号：dde-file-manager 未给 TabBar 设字体，沿用应用默认 14px。
pub const DFM_TAB_FONT_SIZE: f64 = 14.0;

/// 悬停底色（hoverBackgroundColor：黑 8% / 白 4%）。
pub fn dfm_hover_bg(dark: bool) -> Hsla {
    if dark {
        rgba(0xFFFFFF0A).into()
    } else {
        rgba(0x00000014).into()
    }
}

/// 分隔线色（separatorColor：黑 10% / 白 8%）。
pub fn dfm_separator_color(dark: bool) -> Hsla {
    if dark {
        rgba(0xFFFFFF14).into()
    } else {
        rgba(0x0000001A).into()
    }
}

/// 标签视觉矩形相对标签矩形的左右内缩（tabVisualRect）：首标签且无翻页钮时
/// 前导 10，否则 2；尾随恒为 2。
pub fn dfm_tab_insets(index: usize, has_paging: bool) -> (f64, f64) {
    let leading = if index == 0 && !has_paging {
        DFM_TAB_LEADING_INSET
    } else {
        DFM_TAB_HORIZONTAL_INSET
    };
    (leading, DFM_TAB_HORIZONTAL_INSET)
}

/// 悬停标签是否显示分隔线（shouldShowSeparator）：本标签与下一个都不是
/// 选中 / 悬停态，且不是最后一个标签。
pub fn dfm_separator_visible(
    index: usize,
    count: usize,
    selected: Option<usize>,
    hovered: Option<usize>,
) -> bool {
    let highlighted = |i: usize| selected == Some(i) || hovered == Some(i);
    index + 1 < count && !highlighted(index) && !highlighted(index + 1)
}

/// DFM 标签宽（`TabBar::tabSizeHint`）：条宽 / 标签数，夹在上下限内。
pub fn dfm_tab_width(bar_width: f64, count: usize, min: f64, max: f64) -> f64 {
    if count == 0 {
        return min;
    }
    (bar_width.max(0.0) / count as f64).clamp(min, max.max(min))
}

/// 标签文字位置（paintTabLabel）：返回 (文字 x, 省略后的文字)。坐标相对标签矩形。
///
/// - 文字先按「视觉矩形宽 − (tabMargin/2 + 标记)」右省略；
/// - 在视觉矩形内居中并右移 tabMargin/2；选中时标记占住左侧，文字不得
///   越过「视觉矩形左缘 + 3 + 标记」；
/// - hover 关闭钮出现后，文字不得进入按钮区。
///
/// `measure` 给出文本 advance 宽（与绘制同字体）。
pub fn dfm_label_layout(
    text: &str,
    leading: f64,
    visual_width: f64,
    selected: bool,
    button_shown: bool,
    measure: &mut dyn FnMut(&str) -> f64,
) -> (f64, String) {
    let marker = if selected {
        DFM_TAB_MARKER + DFM_TAB_MARKER_MARGIN
    } else {
        0.0
    };
    let left_space = DFM_TAB_TEXT_MARGIN / 2.0 + marker;
    let available = (visual_width.floor() - left_space).max(0.0);
    let mut shown = elide_right(text, available, measure);
    let min_text_x = leading.round() + DFM_SELECTED_TAB_MIN_LEFT_PADDING + marker;
    let centered = leading + (visual_width - measure(&shown) - marker) / 2.0 + marker;
    let text_x = if selected {
        centered.round().max(min_text_x)
    } else {
        centered.round()
    };
    if button_shown {
        let button_start =
            (leading + visual_width).round() - DFM_TAB_BUTTON_MARGIN - DFM_TAB_BUTTON_SIZE;
        if text_x + measure(&shown) > button_start {
            shown = elide_right(text, (button_start - text_x).max(0.0), measure);
        }
    }
    (text_x, shown)
}

/// `QFontMetrics::elidedText(ElideRight)`：取能连「…」一起放进 `width` 的最长
/// 前缀；连「…」都放不下时只返回「…」（由绘制端裁切）。宽度单调，二分前缀。
pub fn elide_right(text: &str, width: f64, measure: &mut dyn FnMut(&str) -> f64) -> String {
    if measure(text) <= width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut low, mut high) = (0usize, chars.len());
    while low < high {
        let mid = (low + high).div_ceil(2);
        let candidate: String = chars[..mid].iter().collect::<String>() + "…";
        if measure(&candidate) <= width {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut out: String = chars[..low].iter().collect();
    out.push('…');
    out
}

/// 选中标签形状（titlebarwidget.cpp paintEvent 的 `selectedPath`，裁到标签条底）：
/// 顶角半径 8、顶部内缩 5，两侧直落到接缝上方 13px 处再向外扩 13px 汇入接缝线。
/// 形状画在所有标签之下（原版由父级 TitleBarWidget 先画）。
fn dfm_selected_shape(
    rect: (f64, f64),
    index: usize,
    has_paging: bool,
    color: Hsla,
) -> gpui_kit::AnyElement {
    let (x, w) = rect;
    let (leading, trailing) = dfm_tab_insets(index, has_paging);
    let top = px(DFM_TAB_TOP_INSET as f32);
    let radius = px(DFM_TAB_RADIUS as f32);
    let flare = px(DFM_TAB_JOIN_RADIUS as f32);
    gpui_kit::canvas(
        move |_, _, _| (),
        move |bounds, _, window, _| {
            let left = bounds.origin.x + px(leading as f32);
            let right = bounds.origin.x + bounds.size.width - px(trailing as f32);
            let top_y = bounds.origin.y + top;
            let join = bounds.origin.y + bounds.size.height;
            let mut path = gpui_kit::PathBuilder::fill();
            path.move_to(gpui_kit::point(left - flare, join));
            path.curve_to(
                gpui_kit::point(left, join - flare),
                gpui_kit::point(left, join),
            );
            path.line_to(gpui_kit::point(left, top_y + radius));
            path.curve_to(
                gpui_kit::point(left + radius, top_y),
                gpui_kit::point(left, top_y),
            );
            path.line_to(gpui_kit::point(right - radius, top_y));
            path.curve_to(
                gpui_kit::point(right, top_y + radius),
                gpui_kit::point(right, top_y),
            );
            path.line_to(gpui_kit::point(right, join - flare));
            path.curve_to(
                gpui_kit::point(right + flare, join),
                gpui_kit::point(right, join),
            );
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .left(px(x as f32))
    .top(px(0.))
    .w(px(w as f32))
    .h_full()
    .into_any_element()
}

/// [`dfm_tab`] 的入参。
struct DfmTab<'a> {
    id: &'a ElementId,
    index: usize,
    count: usize,
    /// 标签矩形 (x, 宽)：相对标签条，已含滚动偏移。
    rect: (f64, f64),
    /// 标签条高。
    bar_height: f64,
    has_paging: bool,
    selected: Option<usize>,
    hovered: Option<usize>,
    dragged: bool,
    label: &'a str,
    /// hover 关闭钮是否可用（条级与标签级 `closable`）。
    closable: bool,
    text_color: Hsla,
    highlight: Hsla,
    separator: Hsla,
    hover_bg: Hsla,
    family: SharedString,
    font_px: f64,
    state: &'a Entity<TabBarState>,
    on_close: Option<&'a Rc<dyn Fn(&usize, &mut Window, &mut App)>>,
}

/// dde-file-manager 标题栏的单个标签（`TabBarPrivate::paintTabBackground` /
/// `paintTabLabel` / `paintTabItemButton`）。选中形状不在这里画（见
/// [`dfm_selected_shape`]）。
fn dfm_tab(t: DfmTab<'_>, window: &mut Window, cx: &mut App) -> gpui_kit::AnyElement {
    let (x, w) = t.rect;
    let is_sel = t.selected == Some(t.index);
    let is_hover = t.hovered == Some(t.index);
    let (leading, trailing) = dfm_tab_insets(t.index, t.has_paging);
    let visual_w = (w - leading - trailing).max(0.0);
    let h = t.bar_height;
    let font_px = t.font_px;
    let family = t.family;
    let mut measure = |text: &str| measure_text_width(window, text, &family, font_px);
    let button_shown = t.closable && is_hover;
    let (text_x, shown) =
        dfm_label_layout(t.label, leading, visual_w, is_sel, button_shown, &mut measure);

    let index = t.index;
    let state_hover = t.state.clone();
    let mut el = div()
        .id(child_id(t.id, SharedString::from(format!("tab-{index}"))))
        .a11y_role(a11y::Role::Tab)
        .a11y_id(a11y::id("tab", &format!("{}-tab-{index}", t.id)))
        .a11y_label(t.label.to_owned())
        .a11y_selected(is_sel)
        .aria_position_in_set(index + 1)
        .aria_size_of_set(t.count)
        .absolute()
        .left(px(x as f32))
        .top(px(0.))
        .w(px(w as f32))
        .h(px(h as f32))
        .cursor_pointer()
        .when(t.dragged, |d| d.opacity(0.65))
        .on_hover(move |hovered_now: &bool, _, cx| {
            state_hover.update(cx, |s, cx| {
                let next = if *hovered_now { Some(index) } else { None };
                let changed = match (s.hovered, next) {
                    (Some(a), Some(b)) => a != b,
                    (None, None) => false,
                    _ => true,
                };
                if changed {
                    s.hovered = next;
                    cx.notify();
                }
            });
        });

    // 悬停底色：视觉矩形 (顶缩 5, 底缩 5)，圆角 8。
    if is_hover && !is_sel {
        let top = DFM_TAB_TOP_INSET;
        el = el.child(
            div()
                .absolute()
                .left(px(leading as f32))
                .top(px(top as f32))
                .w(px(visual_w as f32))
                .h(px((h - top - DFM_HOVER_BOTTOM_INSET).max(0.0) as f32))
                .rounded(px(DFM_TAB_RADIUS as f32))
                .bg(t.hover_bg),
        );
    }

    // 分隔线：标签矩形右缘，垂直居中 16 高。
    if dfm_separator_visible(index, t.count, t.selected, t.hovered) {
        let sep_y = (h - DFM_TAB_SEPARATOR_HEIGHT) / 2.0;
        el = el.child(
            div()
                .absolute()
                .left(px((x + w - 1.0) as f32))
                .top(px(sep_y as f32))
                .w(px(1.))
                .h(px(DFM_TAB_SEPARATOR_HEIGHT as f32))
                .bg(t.separator),
        );
    }

    // 选中标记：文字左侧 6×6 圆角 1 的强调色方块。
    if is_sel {
        let marker_x = text_x - DFM_TAB_MARKER - DFM_TAB_MARKER_MARGIN;
        el = el.child(
            div()
                .absolute()
                .left(px(marker_x as f32))
                .top(px(((h - DFM_TAB_MARKER) / 2.0) as f32))
                .size(px(DFM_TAB_MARKER as f32))
                .rounded(px(1.))
                .bg(t.highlight),
        );
    }

    // 文字：字体行盒在标签矩形内垂直居中。
    el = el.child(
        div()
            .absolute()
            .left(px(text_x as f32))
            .top(px(0.))
            .bottom(px(0.))
            .flex()
            .items_center()
            .whitespace_nowrap()
            .text_size(px(font_px as f32))
            .text_color(t.text_color)
            .child(shown),
    );

    // 关闭钮（`dfm_close`：16 网格上 2.59..13.90 的细叉）：20×20，hover 时
    // 10% 底色圆。
    if button_shown {
        let btn_x = (leading + visual_w).round() - DFM_TAB_BUTTON_MARGIN - DFM_TAB_BUTTON_SIZE;
        let btn_y = (h - DFM_TAB_BUTTON_SIZE) / 2.0;
        let btn_id = child_id(t.id, SharedString::from(format!("close-{index}")));
        let btn_hover_id = btn_id.clone();
        let btn_hovered = crate::flags::read_flag(&btn_id, "hover", cx);
        let circle: Hsla = if cx.dtk_is_dark() {
            rgba(0xFFFFFF1A).into()
        } else {
            rgba(0x0000001A).into()
        };
        let state_close = t.state.clone();
        let on_close = t.on_close.cloned();
        let glyph = px(DFM_TAB_BUTTON_ICON_SIZE as f32);
        let ink = t.text_color;
        el = el.child(
            div()
                .id(btn_id)
                .a11y_role(a11y::Role::Button)
                .a11y_id(a11y::id("tab", &format!("{}-close-{index}", t.id)))
                .a11y_label(a11y::label(a11y::KEY_TAB_CLOSE))
                .absolute()
                .left(px(btn_x as f32))
                .top(px(btn_y as f32))
                .size(px(DFM_TAB_BUTTON_SIZE as f32))
                .rounded_full()
                .when(btn_hovered, |d| d.bg(circle))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_hover(move |entered: &bool, window, cx| {
                    crate::flags::set_flag(&btn_hover_id, "hover", *entered, window, cx);
                })
                .on_click(move |_: &ClickEvent, window, cx| {
                    if let Some(cb) = on_close.as_ref() {
                        cb(&index, window, cx);
                    } else {
                        state_close.update(cx, |s, cx| {
                            s.remove_tab(index);
                            cx.notify();
                        });
                    }
                })
                .child(
                    gpui_kit::canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            // 2.58578644 / 16 × 14 ≈ 2.26；线宽 0.9 × 14 / 16 ≈ 0.79。
                            let inset = px(2.26);
                            let (x0, y0) = (bounds.origin.x + inset, bounds.origin.y + inset);
                            let (x1, y1) = (
                                bounds.origin.x + glyph - inset,
                                bounds.origin.y + glyph - inset,
                            );
                            let mut path = gpui_kit::PathBuilder::stroke(px(0.79));
                            path.move_to(gpui_kit::point(x0, y0));
                            path.line_to(gpui_kit::point(x1, y1));
                            path.move_to(gpui_kit::point(x1, y0));
                            path.line_to(gpui_kit::point(x0, y1));
                            if let Ok(path) = path.build() {
                                window.paint_path(path, ink);
                            }
                        },
                    )
                    .w(glyph)
                    .h(glyph),
                ),
        );
    }
    el.into_any_element()
}

/// 拖入遮罩/闪烁色（dtabbar.cpp maskColor = flashColor = QColor(0,0,255,125)）。
pub fn tab_mask_color() -> Hsla {
    rgba(0x0000FF7D).into()
}

// ---------------------------------------------------------------------------
// Fluent 九种呈现样式（T3；fluentui3styleproperties.h TabBarStyle）
// ---------------------------------------------------------------------------

/// Fluent QTabBar 呈现样式（枚举值序同上游；`Dtk` 为本库扩展的默认档）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabBarStyle {
    /// 既有 DTabBar（chameleon CE_TabBarTab）观感——T18 基础版，默认。
    #[default]
    Dtk,
    /// dde-file-manager 标题栏标签条（dfmplugin-titlebar/views/tabbar.cpp）：
    /// 等宽标签、白底带外扩接缝的选中形状、蓝色方块标记、hover 关闭钮。
    Dfm,
    /// 胶囊（=1）：选中「底部两侧外扩 14px、圆角 7」的盖形，hover 顶圆角块。
    Capsule,
    /// Pivot 生长（=2）：底部 24×3 指示条在新选中处从中心展开（300ms 线性）。
    PivotGrow,
    /// Pivot 滑动（=3）：定宽指示条中心 easeOutCubic 滑动（200ms）。
    PivotSlide,
    /// Pivot 拉伸（=4）：先朝起点外缘拉伸（前 0.66 相位）再 easeOutBack
    /// 微弹落位（450ms）。
    PivotStretch,
    /// 药丸（=5，Fluent 默认）：每标签独立圆角 2 面板 + 1px 描边。
    Pill,
    /// Segmented 滑动（=6）：选中填充整块滑动（300ms 线性）。
    SegmentedSlide,
    /// Segmented 淡入淡出（=7）：新旧选中填充 600ms 交叉淡化。
    SegmentedFade,
    /// Navigation（=8）：纵向导航条目 + 左缘 3px 指示条生长（160ms）；
    /// 上游横向 shape 退化为 Pill。
    Navigation,
    /// Segmented WinUI3（=9）：选中卡片 + 底部 16×2 指示条生长（120ms）。
    SegmentedWinUI3,
}

impl TabBarStyle {
    /// 全部 Fluent 样式（gallery 陈列顺序 = 上游枚举序）。
    pub const ALL: [TabBarStyle; 9] = [
        Self::Capsule,
        Self::PivotGrow,
        Self::PivotSlide,
        Self::PivotStretch,
        Self::Pill,
        Self::SegmentedSlide,
        Self::SegmentedFade,
        Self::Navigation,
        Self::SegmentedWinUI3,
    ];

    /// 是否 Segmented 三变体（共享内缩几何与选中底色）。
    pub fn is_segmented(self) -> bool {
        matches!(
            self,
            Self::SegmentedSlide | Self::SegmentedFade | Self::SegmentedWinUI3
        )
    }

    /// 是否 Pivot 三变体（无标签底色、底部指示条）。
    pub fn is_pivot(self) -> bool {
        matches!(
            self,
            Self::PivotGrow | Self::PivotSlide | Self::PivotStretch
        )
    }
}

/// Fluent QTabBar 基础条高（CT_TabBarTab `setHeight(32)`）。
pub const FLUENT_TAB_HEIGHT: f64 = 32.0;
/// DTK 16px 字体行高（pivot 高度公式里 QFontMetrics.height 的对应物）。
pub const FLUENT_TEXT_LINE_HEIGHT: f64 = 24.0;
/// Pivot 指示条定长（pivotIndicatorPreferredWidth）。
pub const PIVOT_INDICATOR_WIDTH: f64 = 24.0;
/// Pivot 指示条高。
pub const PIVOT_INDICATOR_HEIGHT: f64 = 3.0;
/// Pivot Grow/Slide 指示条左右内缩（indicatorMargin）。
pub const PIVOT_INDICATOR_MARGIN: f64 = 15.0;
/// Pivot Stretch 指示条左右内缩。
pub const PIVOT_STRETCH_INDICATOR_MARGIN: f64 = 20.0;
/// Capsule 绘制圆角。
pub const CAPSULE_RADIUS: f64 = 7.0;
/// Capsule 选中形状底部两侧外扩（bottomArc）。
pub const CAPSULE_BOTTOM_FLARE: f64 = 14.0;
/// Capsule 宽度增量（CT_TabBarTab width + 30）。
pub const CAPSULE_EXTRA_WIDTH: f64 = 30.0;
/// Pill 圆角。
pub const PILL_RADIUS: f64 = 2.0;
/// Segmented 圆角（secondLevelRoundingRadius 静态默认 4）。
pub const SEGMENTED_RADIUS: f64 = 4.0;
/// Segmented 首/末段外缘水平内缩（selectionOuterMarginH）。
pub const SEGMENTED_OUTER_MARGIN_H: f64 = 4.0;
/// Segmented 相邻段每侧内缩（selectionInnerSpacingH / 2）。
pub const SEGMENTED_INNER_HALF: f64 = 2.0;
/// Segmented 上下内缩（selectionMarginV）。
pub const SEGMENTED_MARGIN_V: f64 = 4.0;
/// Segmented Slide/Fade 条高（32 + 10）。
pub const SEGMENTED_BAR_HEIGHT: f64 = FLUENT_TAB_HEIGHT + 10.0;
/// Segmented WinUI3 底部指示条目标宽。
pub const WINUI3_INDICATOR_WIDTH: f64 = 16.0;
/// Segmented WinUI3 底部指示条高。
pub const WINUI3_INDICATOR_HEIGHT: f64 = 2.0;
/// Segmented WinUI3 指示条顶距条目底缘（bottom − 3.5）。
pub const WINUI3_INDICATOR_BOTTOM_GAP: f64 = 3.5;
/// Segmented WinUI3 悬停/按下矩形四边内缩。
pub const WINUI3_HOVER_INSET: f64 = 3.0;
/// Navigation 左缘指示条宽。
pub const NAV_INDICATOR_WIDTH: f64 = 3.0;
/// Navigation 指示条上下内缩（indicatorInset）。
pub const NAV_INDICATOR_INSET: f64 = 8.0;
/// Navigation 纵向条目高（CT_TabBarTab 32）。
pub const NAV_ITEM_HEIGHT: f64 = 32.0;
/// Navigation 纵向相邻条目间隙（navigationSpacingV，各占 2）。
pub const NAV_ITEM_SPACING: f64 = 4.0;
/// Navigation 文字左起点（指示条 3 + 间隙 2）。
pub const NAV_CONTENT_LEADING: f64 = 5.0;
/// Navigation 文字右侧留白。
pub const NAV_CONTENT_TRAILING: f64 = 8.0;
/// 指示器动效时长（ms，QNumberStyleAnimation setDuration；全部线性推进）。
pub const PIVOT_GROW_MS: u64 = 300;
/// Pivot Slide 时长。
pub const PIVOT_SLIDE_MS: u64 = 200;
/// Pivot Stretch 时长。
pub const PIVOT_STRETCH_MS: u64 = 450;
/// Segmented Slide 时长。
pub const SEGMENTED_SLIDE_MS: u64 = 300;
/// Segmented Fade 时长（上游 setEasingCurve(InOutCubic) 被线性覆写，实际线性）。
pub const SEGMENTED_FADE_MS: u64 = 600;
/// Segmented WinUI3 选中指示条时长。
pub const WINUI3_SELECT_MS: u64 = 120;
/// Navigation 指示条时长。
pub const NAV_INDICATOR_MS: u64 = 160;

/// 条高（CT_TabBarTab）：Pivot = max(32, 6+行高+5+3+4)；Segmented_Slide/Fade
/// = 42；其余 32（Navigation 为纵向条目高，另见 [`NAV_ITEM_HEIGHT`]）。
pub fn fluent_bar_height(style: TabBarStyle) -> f64 {
    match style {
        TabBarStyle::PivotGrow | TabBarStyle::PivotSlide | TabBarStyle::PivotStretch => {
            (6.0 + FLUENT_TEXT_LINE_HEIGHT + 5.0 + PIVOT_INDICATOR_HEIGHT + 4.0)
                .max(FLUENT_TAB_HEIGHT)
        }
        TabBarStyle::SegmentedSlide | TabBarStyle::SegmentedFade => SEGMENTED_BAR_HEIGHT,
        _ => FLUENT_TAB_HEIGHT,
    }
}

/// Fluent winUI3 色板中标签条相关色（fluentui3colors.h 浅/深两套实测值）。
#[derive(Clone, Copy, Debug)]
pub struct FluentTabColors {
    /// subtleHighlightColor：非选中悬停底。
    pub subtle_hover: Hsla,
    /// subtlePressedColor：非选中按下底。
    pub subtle_pressed: Hsla,
    /// frameColorLight / controlStrokePrimary：描边（两常量浅深同值）。
    pub stroke: Hsla,
    /// fillControlDefault：WinUI3 选中卡片底。
    pub fill_default: Hsla,
    /// tabBarSelectedBackground：Pill/Segmented/Navigation 选中底。
    pub selected_bg: Hsla,
    /// tabBarHoverBackground：Pill/Capsule/Navigation 悬停底。
    pub hover_bg: Hsla,
    /// textPrimary：选中/hover 文字。
    pub ink_primary: Hsla,
    /// textSecondary：常态文字。
    pub ink_secondary: Hsla,
}

/// 深浅模式对应的标签条色板。
pub fn fluent_tab_colors(dark: bool) -> FluentTabColors {
    if dark {
        FluentTabColors {
            subtle_hover: rgba(0xFFFFFF0F).into(),   // 白 6.05%
            subtle_pressed: rgba(0xFFFFFF0B).into(), // 白 4.19%
            stroke: rgba(0xFFFFFF12).into(),
            fill_default: rgba(0xFFFFFF0F).into(), // 白 6.05%
            selected_bg: rgba(0x525254FF).into(),
            hover_bg: rgba(0xFFFFFF1F).into(), // 白 12%
            ink_primary: rgba(0xFFFFFFFF).into(),
            ink_secondary: rgba(0xFFFFFFC8).into(), // 白 78.6%
        }
    } else {
        FluentTabColors {
            subtle_hover: rgba(0x0000000A).into(),   // 黑 4%
            subtle_pressed: rgba(0x0000000E).into(), // 黑 5.5%
            stroke: rgba(0x0000000F).into(),
            fill_default: rgba(0xFFFFFFB3).into(), // 白 70%
            selected_bg: rgba(0xCECECEFF).into(),
            hover_bg: rgba(0x00000012).into(),      // 黑 18/255
            ink_primary: rgba(0x000000E4).into(),   // 黑 89.56%
            ink_secondary: rgba(0x0000009B).into(), // 黑 60.63%
        }
    }
}

/// Pill 标签绘制矩形（相对条）：左右内缩（首/末 1、中间 2）、上下 2，
/// 高 28（32 − 2×2）。
pub fn pill_tab_rect(hit: (f64, f64), first: bool, last: bool) -> (f64, f64, f64, f64) {
    let left = if first { 1.0 } else { 2.0 };
    let right = if last { 1.0 } else { 2.0 };
    (
        hit.0 + left,
        2.0,
        (hit.1 - left - right).max(0.0),
        FLUENT_TAB_HEIGHT - 4.0,
    )
}

/// Segmented_Slide/Fade 标签绘制矩形（相对条）：左右内缩（首/末 4、中间
/// 各 2）、上下 4（42 高条 → 绘制高 34）。
pub fn segmented_tab_rect(hit: (f64, f64), first: bool, last: bool) -> (f64, f64, f64, f64) {
    let left = if first {
        SEGMENTED_OUTER_MARGIN_H
    } else {
        SEGMENTED_INNER_HALF
    };
    let right = if last {
        SEGMENTED_OUTER_MARGIN_H
    } else {
        SEGMENTED_INNER_HALF
    };
    (
        hit.0 + left,
        SEGMENTED_MARGIN_V,
        (hit.1 - left - right).max(0.0),
        SEGMENTED_BAR_HEIGHT - 2.0 * SEGMENTED_MARGIN_V,
    )
}

/// Navigation 纵向条目矩形：条目高 32，非首条目顶部让 2、非末条目底部让 2
/// （相邻条目间隙 4）；同宽 `item_w` 纵向堆叠。
pub fn navigation_item_rects(count: usize, item_w: f64) -> Vec<IndicatorRect> {
    (0..count)
        .map(|i| {
            let top = if i == 0 { 0.0 } else { NAV_ITEM_SPACING / 2.0 };
            let bottom = if i + 1 == count {
                0.0
            } else {
                NAV_ITEM_SPACING / 2.0
            };
            IndicatorRect::new(
                0.0,
                (i as f64 * NAV_ITEM_HEIGHT + top) as f32,
                item_w as f32,
                (NAV_ITEM_HEIGHT - top - bottom) as f32,
            )
        })
        .collect()
}

/// Pivot 指示条目标矩形（条内坐标）：定长 min(24, 宽−2×内缩) 水平居中，
/// 贴条目底缘、高 3。
pub fn pivot_indicator_target(item: IndicatorRect, margin: f64) -> IndicatorRect {
    let inner = (f64::from(item.width) - 2.0 * margin).max(0.0);
    let w = PIVOT_INDICATOR_WIDTH.min(inner);
    let x = f64::from(item.x) + margin + (inner - w) / 2.0;
    let y = f64::from(item.bottom()) - PIVOT_INDICATOR_HEIGHT;
    IndicatorRect::new(x as f32, y as f32, w as f32, PIVOT_INDICATOR_HEIGHT as f32)
}

/// Pivot_Grow：宽度 `target.width × t`、中心不动地展开。
pub fn pivot_grow_rect(target: IndicatorRect, t: f32) -> IndicatorRect {
    let t = t.clamp(0.0, 1.0);
    let w = target.width * t;
    IndicatorRect::new(
        target.x + (target.width - w) / 2.0,
        target.y,
        w,
        target.height,
    )
}

/// Pivot_Slide：定宽 min(fromW,toW)，中心 easeOutCubic 插值、顶 smoothStep。
pub fn pivot_slide_rect(from: IndicatorRect, to: IndicatorRect, t: f32) -> IndicatorRect {
    let t = t.clamp(0.0, 1.0);
    let bar_w = from.width.min(to.width);
    let center = from.center_x() + (to.center_x() - from.center_x()) * ease_out_cubic(t);
    let top = from.y + (to.y - from.y) * smooth_step(t);
    IndicatorRect::new(center - bar_w / 2.0, top, bar_w, from.height)
}

/// Pivot_Stretch 全相位指示条（drawPivotStretchingTab indicatorRect 逐式移植）：
/// - 两端几乎不动（< 0.5px）：smoothStep 直插；
/// - p < 0.66：朝起点外侧 tab 缘拉伸（releaseProgress，延迟 0.34）；
/// - p ≥ 0.66：settle（延迟 0.04）——回缩 retractSpan = min(toW×0.32, 20)
///   配 easeOutCubic、落位端 easeOutBack 微弹 + 正弦 micro-bounce。
pub fn pivot_stretch_rect(from: IndicatorRect, to: IndicatorRect, t: f32) -> IndicatorRect {
    let p = t.clamp(0.0, 1.0);
    let margin = PIVOT_STRETCH_INDICATOR_MARGIN as f32;
    let start_right = from.right();
    let moving_right = to.x >= from.x;
    let start_tab_left = from.x - margin;
    let start_tab_right = start_right + margin;

    let (mut draw_left, mut draw_right);
    if (to.x - from.x).abs() < 0.5 {
        let s = smooth_step(p);
        draw_left = from.x + (to.x - from.x) * s;
        draw_right = start_right + (to.right() - start_right) * s;
    } else if p < 0.66 {
        let stretch_t = fluent_release_progress(p / 0.66, 0.34);
        if moving_right {
            draw_left = from.x;
            draw_right = start_right + (start_tab_right - start_right) * stretch_t;
        } else {
            draw_left = from.x + (start_tab_left - from.x) * stretch_t;
            draw_right = start_right;
        }
    } else {
        let settle_t = fluent_settle_progress((p - 0.66) / 0.34, 0.04);
        let width_t = ease_out_cubic(settle_t);
        let settle_back_t = ease_out_back(settle_t);
        let retract = (f64::from(to.width) * 0.32).min(20.0) as f32;
        let bounce = (settle_t * std::f32::consts::PI).sin() * (1.0 - settle_t) * 0.9;
        if moving_right {
            draw_left = retract + (to.x - retract) * width_t;
            draw_right = to.right() + bounce * (1.0 - settle_back_t);
        } else {
            draw_left = to.x - bounce * (1.0 - settle_back_t);
            draw_right = to.right() + retract + (to.right() - (to.right() + retract)) * width_t;
        }
    }
    if draw_right < draw_left {
        std::mem::swap(&mut draw_left, &mut draw_right);
    }
    let s = smooth_step(p);
    IndicatorRect::new(
        draw_left,
        from.y + (to.y - from.y) * s,
        (draw_right - draw_left).max(0.0),
        from.height + (to.height - from.height) * s,
    )
}

/// Segmented_WinUI3 底部指示条：宽 16×t×(1 − 0.5×squish) 居中，顶 =
/// 条目底 − 3.5、高 2、圆角 1。
pub fn winui3_indicator_rect(item: IndicatorRect, t: f32, squish: f32) -> IndicatorRect {
    let w =
        WINUI3_INDICATOR_WIDTH as f32 * t.clamp(0.0, 1.0) * (1.0 - 0.5 * squish.clamp(0.0, 1.0));
    let x = item.x + (item.width - w) / 2.0;
    let y = item.bottom() - WINUI3_INDICATOR_BOTTOM_GAP as f32;
    IndicatorRect::new(x, y, w, WINUI3_INDICATOR_HEIGHT as f32)
}

/// Navigation 左缘指示条：宽 3、上下内缩 8，从中心竖向生长（高 × t）。
pub fn navigation_indicator_rect(item: IndicatorRect, t: f32) -> IndicatorRect {
    let full = (item.height - NAV_INDICATOR_INSET as f32 * 2.0).max(0.0);
    let h = full * t.clamp(0.0, 1.0);
    let y = item.y + NAV_INDICATOR_INSET as f32 + (full - h) / 2.0;
    IndicatorRect::new(item.x, y, NAV_INDICATOR_WIDTH as f32, h)
}

/// easeOutCubic（Pivot_Slide / Stretch settle 宽度）。
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    1.0 - inv * inv * inv
}

/// smoothStep（t²(3−2t)；Pivot 顶边 / Stretch 直插分支）。
pub fn smooth_step(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// easeOutBack（s = 1.15；Stretch settle 落位端微弹，中段过冲 > 1）。
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let x = t - 1.0;
    const S: f32 = 1.15;
    1.0 + (S + 1.0) * x * x * x + S * x * x
}

/// Stretch 相位延迟（delayPortion 前恒 0，之后重新归一）。
pub fn fluent_delayed_progress(t: f32, delay_portion: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t <= delay_portion {
        0.0
    } else {
        ((t - delay_portion) / (1.0 - delay_portion)).clamp(0.0, 1.0)
    }
}

/// Stretch 拉伸进度（easeOutCubic(delayed²)）。
pub fn fluent_release_progress(t: f32, delay_portion: f32) -> f32 {
    let d = fluent_delayed_progress(t, delay_portion);
    if d <= 0.0 { 0.0 } else { ease_out_cubic(d * d) }
}

/// Stretch settle 进度（smoothStep(delayed³)）。
pub fn fluent_settle_progress(t: f32, delay_portion: f32) -> f32 {
    let d = fluent_delayed_progress(t, delay_portion);
    if d <= 0.0 {
        0.0
    } else {
        smooth_step(d * d * d)
    }
}

/// 圆角折线的绘图指令（buildRoundedPolyline 的 Rust 版）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathSeg {
    /// 起笔。
    MoveTo(f64, f64),
    /// 直线。
    LineTo(f64, f64),
    /// 三次贝塞尔（quadTo 的等效升阶：c1 = start + ⅔(ctrl−start)、
    /// c2 = end + ⅔(ctrl−end)）。
    CubicTo {
        /// 终点。
        to: (f64, f64),
        /// 控制点 1。
        c1: (f64, f64),
        /// 控制点 2。
        c2: (f64, f64),
    },
}

/// 折线圆角化：相邻边夹角处用二次贝塞尔（升阶为三次）内切圆角，半径
/// 钳到相邻段长的一半；共线点直通；首尾点保持尖角（Qt 语义一致）。
pub fn rounded_polyline(points: &[(f64, f64)], radius: f64) -> Vec<PathSeg> {
    if points.len() < 2 {
        return Vec::new();
    }
    let mut segs = vec![PathSeg::MoveTo(points[0].0, points[0].1)];
    for w in points.windows(3) {
        let (p0, p1, p2) = (w[0], w[1], w[2]);
        let (v1x, v1y) = (p1.0 - p0.0, p1.1 - p0.1);
        let (v2x, v2y) = (p2.0 - p1.0, p2.1 - p1.1);
        let l1 = (v1x * v1x + v1y * v1y).sqrt();
        let l2 = (v2x * v2x + v2y * v2y).sqrt();
        if l1 <= 0.0 || l2 <= 0.0 {
            continue;
        }
        let dot = (v1x * v2x + v1y * v2y) / (l1 * l2);
        if dot > 0.999 {
            segs.push(PathSeg::LineTo(p1.0, p1.1));
            continue;
        }
        let r = radius.min(l1 / 2.0).min(l2 / 2.0).max(0.0);
        let (u1x, u1y, u2x, u2y) = (v1x / l1, v1y / l1, v2x / l2, v2y / l2);
        let before = (p1.0 - r * u1x, p1.1 - r * u1y);
        let after = (p1.0 + r * u2x, p1.1 + r * u2y);
        segs.push(PathSeg::LineTo(before.0, before.1));
        // quadTo(ctrl = p1, to = after) 升阶。
        let c1 = (
            before.0 + (p1.0 - before.0) * 2.0 / 3.0,
            before.1 + (p1.1 - before.1) * 2.0 / 3.0,
        );
        let c2 = (
            after.0 + (p1.0 - after.0) * 2.0 / 3.0,
            after.1 + (p1.1 - after.1) * 2.0 / 3.0,
        );
        segs.push(PathSeg::CubicTo { to: after, c1, c2 });
    }
    segs.push(PathSeg::LineTo(
        points[points.len() - 1].0,
        points[points.len() - 1].1,
    ));
    segs
}

/// Capsule 选中形状的折线点（盖形：底缘两端外扩 [`CAPSULE_BOTTOM_FLARE`]）。
pub fn capsule_selected_points(w: f64, h: f64) -> Vec<(f64, f64)> {
    let flare = CAPSULE_BOTTOM_FLARE;
    vec![
        (-flare, h),
        (0.0, h),
        (0.0, 0.0),
        (w, 0.0),
        (w, h),
        (w + flare, h),
    ]
}

/// Capsule 悬停形状的折线点（顶圆角块：底缘不外扩）。
pub fn capsule_hover_points(w: f64, h: f64) -> Vec<(f64, f64)> {
    vec![(0.0, h), (0.0, 0.0), (w, 0.0), (w, h)]
}

// ---------------------------------------------------------------------------
// 真值纯函数（单测锚点）
// ---------------------------------------------------------------------------

/// 标签宽度：文本宽 + 基数 + closable 增量 + 图标增量。
pub fn tab_width(text_width: f64, closable: bool, icon: bool) -> f64 {
    tab_width_for(SizeMode::Normal, text_width, closable, icon)
}

/// 尺寸模式版本的标签宽度（基数 = `PM_TabBarTabHSpace + 34`：46 / 50）。
pub fn tab_width_for(mode: SizeMode, text_width: f64, closable: bool, icon: bool) -> f64 {
    tab_width_for_icon(mode, text_width, closable, icon.then_some(TAB_ICON_SIZE))
}

/// 带图标边长覆盖的标签宽度：图标增量 = 边长 + [`TAB_ICON_GAP`]。
pub fn tab_width_for_icon(
    mode: SizeMode,
    text_width: f64,
    closable: bool,
    icon_size: Option<f64>,
) -> f64 {
    let mut w = text_width.max(0.0) + crate::sizemode::tab_width_base(mode);
    if closable {
        w += TAB_CLOSE_EXTRA;
    }
    if let Some(size) = icon_size {
        w += size.max(0.0) + TAB_ICON_GAP;
    }
    w.ceil()
}

/// 标签内容的 paint-local 几何（图标盒与文本区）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabContentGeometry {
    /// 图标盒左边（无图标时为 0）。
    pub icon_left: f64,
    /// 图标盒顶边（无图标时为 0）。
    pub icon_top: f64,
    /// 图标盒边长（无图标时为 0）。
    pub icon_size: f64,
    /// 文本区左边。
    pub text_left: f64,
    /// 文本区右边距。
    pub text_right: f64,
    /// 文本在文本区内居中（DTK 原版）还是左对齐（内联图标）。
    pub text_centered: bool,
}

/// 计算标签内图标与文本的布局。
///
/// - 无图标：文本区 = [8, 宽−7)，居中。
/// - 默认（`inline=false`）：图标 14 @ (7,9)，文本区左移到图标右侧 4px，
///   仍在剩余区域居中（DTK 原版）。
/// - `inline=true`：图标与文本作为整体居中；文本紧跟图标左对齐。
pub fn tab_content_geometry(
    paint_w: f64,
    paint_h: f64,
    icon_size: Option<f64>,
    text_width: f64,
    inline: bool,
) -> TabContentGeometry {
    let Some(size) = icon_size else {
        return TabContentGeometry {
            icon_left: 0.0,
            icon_top: 0.0,
            icon_size: 0.0,
            text_left: TAB_TEXT_LEFT,
            text_right: TAB_TEXT_RIGHT,
            text_centered: true,
        };
    };
    let size = size.max(0.0);
    // y = label 矩形整型中心 − size/2，比绘制矩形几何中心高 1px（14px 时 = 9）。
    let icon_top = (paint_h - size) / 2.0 - 1.0;
    if inline {
        let content = size + TAB_ICON_LABEL_GAP + text_width.max(0.0);
        let left = ((paint_w - content) / 2.0).max(TAB_ICON_LEFT);
        TabContentGeometry {
            icon_left: left,
            icon_top,
            icon_size: size,
            text_left: left + size + TAB_ICON_LABEL_GAP,
            text_right: left,
            text_centered: false,
        }
    } else {
        TabContentGeometry {
            icon_left: TAB_ICON_LEFT,
            icon_top,
            icon_size: size,
            text_left: TAB_TEXT_LEFT + size + TAB_ICON_LABEL_GAP,
            text_right: TAB_TEXT_RIGHT,
            text_centered: true,
        }
    }
}

/// 标签命中矩形（x, w）序列：相邻无间隙（QTabBar tabRect 首尾相接）。
pub fn layout_tab_rects(widths: &[f64]) -> Vec<(f64, f64)> {
    let mut x = 0.0;
    widths
        .iter()
        .map(|&w| {
            let rect = (x, w);
            x += w;
            rect
        })
        .collect()
}

/// 命中测试：x 落在哪个标签的命中矩形内。
pub fn tab_index_at(x: f64, rects: &[(f64, f64)]) -> Option<usize> {
    rects.iter().position(|&(rx, rw)| x >= rx && x < rx + rw)
}

/// 标签绘制矩形（相对 bar）：left/top/w/h。
pub fn tab_paint_rect(rect: (f64, f64)) -> (f64, f64, f64, f64) {
    tab_paint_rect_for(SizeMode::Normal, rect)
}

/// 尺寸模式版本的标签绘制矩形（命中高 36 / 28）。
pub fn tab_paint_rect_for(mode: SizeMode, rect: (f64, f64)) -> (f64, f64, f64, f64) {
    tab_paint_rect_for_height(crate::sizemode::tab_bar_height(mode), rect)
}

/// 指定条高的标签绘制矩形（`TabBar::height` 覆写时使用）。
pub fn tab_paint_rect_for_height(bar_height: f64, rect: (f64, f64)) -> (f64, f64, f64, f64) {
    let hit_height = (bar_height - 4.0).max(0.0);
    (
        rect.0 + TAB_PAINT_INSET_X,
        TAB_HIT_TOP + TAB_PAINT_INSET_Y,
        (rect.1 - 2.0 * TAB_PAINT_INSET_X).max(0.0),
        (hit_height - 2.0 * TAB_PAINT_INSET_Y).max(0.0),
    )
}

/// 关闭钮槽位（相对 bar）：left/top/w/h（垂直居中于绘制矩形，右缘内缩 3）。
pub fn tab_close_rect(paint: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let left = paint.0 + paint.2 - TAB_CLOSE_RIGHT_MARGIN - TAB_CLOSE_SIZE;
    let top = paint.1 + (paint.3 - TAB_CLOSE_SIZE) / 2.0;
    (left, top, TAB_CLOSE_SIZE, TAB_CLOSE_SIZE)
}

/// 关闭钮是否显示：DTabBar::updateCloseButtonVisible 只对**当前标签**显示
/// （chameleon 的 visible_close_button 也只认 selected；hover 不算）。
pub fn tab_close_visible(closable: bool, selected: bool, _hovered: bool) -> bool {
    closable && selected
}

/// 拖拽插入位（tabInsertIndexFromMouse）：位于 tab 中心左侧 → 该下标，否则 +1。
/// 超出范围：指针在最右 → count-1；最左/无效 → 0。
pub fn tab_insert_index(x: f64, rects: &[(f64, f64)]) -> usize {
    if rects.is_empty() {
        return 0;
    }
    if let Some(i) = tab_index_at(x, rects) {
        let center = rects[i].0 + rects[i].1 / 2.0;
        if x <= center {
            return i;
        }
        return i + 1;
    }
    if x >= rects.last().map(|r| r.0 + r.1).unwrap_or(0.0) {
        rects.len() - 1
    } else {
        0
    }
}

/// 拖出判定：指针（条内局部坐标）离开标签条超过
/// [`TAB_DRAG_OUT_MARGIN`]。左右以整条宽度、上下以标签条高度为界。
pub fn drag_out_of_bar(x: f64, y: f64, bar_width: f64, mode: SizeMode) -> bool {
    drag_out_of_bar_at_height(x, y, bar_width, crate::sizemode::tab_bar_height(mode))
}

/// 指定条高的拖出判定（`TabBar::height` 覆写时使用）。
pub fn drag_out_of_bar_at_height(x: f64, y: f64, bar_width: f64, height: f64) -> bool {
    x < -TAB_DRAG_OUT_MARGIN
        || x > bar_width + TAB_DRAG_OUT_MARGIN
        || y < -TAB_DRAG_OUT_MARGIN
        || y > height + TAB_DRAG_OUT_MARGIN
}

/// 一次拖动释放的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragEnd {
    /// 没有拖动（普通点击）。
    None,
    /// 条内重排：`from` 落到 `to`。
    Reorder(usize, usize),
    /// 拖出标签条：调用方应新建窗口接管该标签。
    Detach(usize),
}

/// `from` 移到插入位 `insert` 后的目标下标（先移除再插入）。
pub fn moved_tab_index(from: usize, insert: usize, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let insert = insert.min(count);
    if insert > from { insert - 1 } else { insert }.min(count - 1)
}

/// 预览顺序：拖动 `from` 到插入位 `insert` 时的显示顺序。
pub fn drag_preview_order(count: usize, from: usize, insert: usize) -> Vec<usize> {
    if count == 0 || from >= count {
        return (0..count).collect();
    }
    let target = moved_tab_index(from, insert, count);
    let mut order: Vec<usize> = (0..count).filter(|&i| i != from).collect();
    order.insert(target.min(order.len()), from);
    order
}

/// 重排后某原下标的落位（用于选中项跟随）。
pub fn remap_index(index: usize, from: usize, target: usize) -> usize {
    if index == from {
        return target;
    }
    if from < target && index > from && index <= target {
        return index - 1;
    }
    if target < from && index >= target && index < from {
        return index + 1;
    }
    index
}

/// 删除某标签后新的选中下标（selectionBehaviorOnRemove 默认 SelectRightTab）。
pub fn selected_after_remove(selected: usize, removed: usize, count_after: usize) -> usize {
    if count_after == 0 {
        return 0;
    }
    if removed < selected {
        (selected - 1).min(count_after - 1)
    } else if removed == selected {
        selected.min(count_after - 1)
    } else {
        selected.min(count_after - 1)
    }
}

/// 闪烁透明度（startTabFlash：loopCount 3 × 500ms，逐圈 1→0 / 0→1 / 1→0）。
/// t ∈ [0,1] 为 1500ms 归一化时间。
pub fn flash_opacity(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let scaled = t * 3.0;
    let loop_index = (scaled.floor() as usize).min(2);
    let phase = scaled - loop_index as f32;
    if loop_index % 2 == 0 {
        1.0 - phase
    } else {
        phase
    }
}

/// 文字宽度测量（与渲染同字体）；空串返回 0。
pub fn measure_text_width(window: &mut Window, text: &str, family: &str, size: f64) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let run = TextRun {
        len: text.len(),
        font: font(family),
        color: hsla(0.0, 0.0, 0.0, 1.0),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from(text.to_owned()),
        px(size as f32),
        &[run],
        None,
    );
    f64::from(line.width())
}

// ---------------------------------------------------------------------------
// 状态与数据
// ---------------------------------------------------------------------------

/// 标签数据（QTabBar::addTab(icon, text) 等价）。
#[derive(Clone)]
pub struct TabItem {
    pub label: SharedString,
    /// 可选前置图标（默认 14px，选中时跟随 HighlightedText 着色）。
    pub icon: Option<DtkIcon>,
    /// 该标签是否显示关闭钮（默认 true；插件接管的标签为 false）。
    pub closable: bool,
    /// 图标边长覆盖（`None` = [`TAB_ICON_SIZE`] 14）。
    pub icon_size: Option<f64>,
    /// 图标与文本作为整体居中（默认 false = DTK 原版：图标贴左、
    /// 文本在剩余区域居中）。
    pub icon_inline: bool,
}

impl TabItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            closable: true,
            icon_size: None,
            icon_inline: false,
        }
    }

    pub fn icon(mut self, icon: DtkIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// 覆盖图标边长（DTK 默认 14 = PM_SmallIconSize）。
    pub fn icon_size(mut self, size: f64) -> Self {
        self.icon_size = Some(size.max(0.0));
        self
    }

    /// 图标与文本作为整体居中，而不是图标贴左、文本在剩余区域居中。
    pub fn icon_inline(mut self, inline: bool) -> Self {
        self.icon_inline = inline;
        self
    }
}

/// 渲染用的标签快照（从 [`TabItem`] 摘出，避免渲染期借用状态）。
#[derive(Clone)]
struct TabVisual {
    label: SharedString,
    icon: Option<DtkIcon>,
    closable: bool,
    /// 图标边长（无图标为 None）。
    icon_size: Option<f64>,
    /// 图标与文本整体居中。
    inline: bool,
}

/// 一次按下/拖动过程。
#[derive(Clone, Copy, Debug)]
struct PressState {
    index: usize,
    start_x: f64,
    dragging: bool,
    /// 拖动中指针已离开标签条（释放时新建窗口而不是重排）。
    drag_out: bool,
    insert: usize,
}

/// 闪烁记录（代次用于重放动画）。
#[derive(Clone, Copy, Debug)]
struct FlashState {
    index: usize,
    generation: u64,
}

/// DTabBar 状态（调用方持有；标签列表也在此，可编程增删/选中/闪烁）。
#[derive(Clone)]
pub struct TabBarState {
    pub tabs: Vec<TabItem>,
    /// 当前选中（空列表时为 0）。
    pub selected: usize,
    /// hover 的标签下标。
    pub hovered: Option<usize>,
    /// 拖入遮罩（dragingFromOther）。
    pub mask: bool,
    press: Option<PressState>,
    flash: Option<FlashState>,
    generation: u64,
    /// 组件在窗口中的位置（canvas prepaint 写入；鼠标事件坐标换算用）。
    bounds: (f32, f32, f32, f32),
    /// 标签宽度上下限（原版 `minimumTabSizeHint` / `maximumTabSizeHint`；
    /// 由 `TabBar::min_tab_width` / `max_tab_width` 每帧写入）。
    min_tab_width: f64,
    max_tab_width: f64,
    /// DFM 样式：标签等宽（条宽 / 标签数夹在上下限内，`TabBar::tabSizeHint`）。
    equal_tabs: bool,
    /// 标签文字字号（Dtk 16 / DFM 14；由 `TabBar` 每帧写入）。
    font_px: f64,
    /// 标签条高度覆写（`TabBar::height`；None 按尺寸模式 40/32）。
    bar_height_override: Option<f64>,
    /// 标签溢出时的横向滚动偏移（QTabBar `usesScrollButtons`；0=最左）。
    scroll_offset: f64,
    /// 溢出时两端滚动按钮占用的内缩（16px；无溢出为 0）。
    scroll_inset: f64,
    /// Fluent 样式（T3）：指示器动画起点下标（旧选中；None = 无动画直落终态）。
    fluent_anim_from: Option<usize>,
    /// Fluent 样式：指示器动画终点下标（= 当前选中）。
    fluent_anim_to: Option<usize>,
    /// Fluent 样式：指示器动画代次（选中变化 +1；进动画元素 id 以重放）。
    fluent_generation: u64,
    /// Fluent 样式：左键按下中的标签（WinUI3 press 底色/指示条压扁）。
    fluent_pressed: Option<usize>,
}

impl Default for TabBarState {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl TabBarState {
    pub fn new(tabs: Vec<TabItem>) -> Self {
        let selected = if tabs.is_empty() { 0 } else { 0 };
        Self {
            tabs,
            selected,
            hovered: None,
            mask: false,
            press: None,
            flash: None,
            generation: 0,
            bounds: (0.0, 0.0, 0.0, 0.0),
            min_tab_width: 0.0,
            max_tab_width: f64::INFINITY,
            equal_tabs: false,
            font_px: TAB_FONT_SIZE,
            bar_height_override: None,
            scroll_offset: 0.0,
            scroll_inset: 0.0,
            fluent_anim_from: None,
            fluent_anim_to: None,
            fluent_generation: 0,
            fluent_pressed: None,
        }
    }

    /// gallery 示例：四个标签（含一个图标标签）。
    pub fn demo() -> Self {
        Self::new(vec![
            TabItem::new("标签一"),
            TabItem::new("Tab 2"),
            TabItem::new("一个比较长的标签名称"),
            TabItem::new("带图标").icon(DtkIcon::from_theme("folder").size(px(14.))),
        ])
    }

    pub fn current(&self) -> Option<usize> {
        if self.tabs.is_empty() {
            None
        } else {
            Some(self.selected.min(self.tabs.len() - 1))
        }
    }

    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() || self.selected == index {
            return false;
        }
        self.selected = index;
        true
    }

    pub fn add_tab(&mut self, item: TabItem) {
        self.tabs.push(item);
    }

    pub fn insert_tab(&mut self, index: usize, item: TabItem) {
        let index = index.min(self.tabs.len());
        self.tabs.insert(index, item);
        if index <= self.selected {
            self.selected = (self.selected + 1).min(self.tabs.len() - 1);
        }
    }

    pub fn remove_tab(&mut self, index: usize) -> Option<TabItem> {
        if index >= self.tabs.len() {
            return None;
        }
        let removed = self.tabs.remove(index);
        self.selected = selected_after_remove(self.selected, index, self.tabs.len());
        self.hovered = None;
        Some(removed)
    }

    /// 重排（`from` 的标签落到 `target`）；选中项跟随原标签。
    pub fn move_tab(&mut self, from: usize, target: usize) {
        if from >= self.tabs.len() || target >= self.tabs.len() || from == target {
            return;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(target, tab);
        self.selected = remap_index(self.selected, from, target);
    }

    /// 开始闪烁某标签（拖入新标签后调用；startTabFlash 500ms × 3）。
    pub fn flash_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.generation = self.generation.wrapping_add(1);
        self.flash = Some(FlashState {
            index,
            generation: self.generation,
        });
    }

    /// 拖入遮罩开关（setDragingFromOther）。
    pub fn set_drag_from_other(&mut self, on: bool) {
        self.mask = on;
    }

    /// 溢出时两端滚动按钮占用的内缩（QTabBar 的滚动按钮占据标签视口）。
    fn viewport_inset(content_width: f64, bar_width: f64) -> f64 {
        if content_width > bar_width + 0.5 && bar_width > 2.0 * TAB_SCROLL_BUTTON_WIDTH {
            TAB_SCROLL_BUTTON_WIDTH
        } else {
            0.0
        }
    }

    /// 最大滚动偏移（按去掉两端滚动按钮后的视口计算）。
    fn max_scroll_offset(content_width: f64, bar_width: f64) -> f64 {
        let inset = Self::viewport_inset(content_width, bar_width);
        (content_width - (bar_width - 2.0 * inset)).max(0.0)
    }

    /// 窗口/标签条局部 x → 内容坐标（去掉滚动按钮内缩、加上滚动偏移）。
    fn content_x(&self, x: f64) -> f64 {
        x + self.scroll_offset - self.scroll_inset
    }

    /// 滚动一页（QTabBar 滚动按钮语义）；返回是否变化。
    fn scroll_by(&mut self, delta: f64, content_width: f64, bar_width: f64) -> bool {
        let max = Self::max_scroll_offset(content_width, bar_width);
        let next = (self.scroll_offset + delta).clamp(0.0, max);
        if (next - self.scroll_offset).abs() < 0.5 {
            return false;
        }
        self.scroll_offset = next;
        true
    }

    /// 外部拖入（跨窗口）时的插入下标：按窗口坐标 x 换算到标签条局部，
    /// 与条内拖动使用同一 QTabBar `tabInsertIndexFromMouse` 规则。
    pub fn external_insert_index(
        &self,
        window_x: f32,
        cx: &App,
        window: &mut Window,
        closable: bool,
        mode: SizeMode,
    ) -> usize {
        let x = self.content_x(self.local_x(window_x));
        let rects = layout_tab_rects(&self.measure_widths(cx, window, closable, mode));
        tab_insert_index(x, &rects)
    }

    /// 从外部拖入：在 `index` 插入并闪烁。
    pub fn insert_tab_from_drag(&mut self, index: usize, item: TabItem) {
        self.insert_tab(index, item);
        self.flash_tab(index.min(self.tabs.len().saturating_sub(1)));
    }

    /// 由窗口根节点转发的拖动更新（窗口坐标）。
    ///
    /// 标签条自身的 `on_mouse_move` 只在指针悬停于条内时触发；拖出标签时
    /// 指针已离开条，必须由祖先节点继续喂 move 事件，才能记录“已拖出”
    /// 并在释放时走 `on_drag_out`。普通（条内）移动重复调用是本等价的。
    #[allow(clippy::too_many_arguments)]
    pub fn window_drag_update(
        &mut self,
        window_x: f32,
        window_y: f32,
        cx: &App,
        window: &mut Window,
        closable: bool,
        movable: bool,
        mode: SizeMode,
    ) -> bool {
        let x = self.local_x(window_x);
        let y = self.local_y(window_y);
        let bar_width = f64::from(self.bounds.2);
        self.drag_to(x, y, bar_width, cx, window, closable, movable, mode)
    }

    /// 当前是否处于拖动状态（调用方可据此转发窗口级 move 事件）。
    pub fn is_dragging(&self) -> bool {
        self.press.map(|press| press.dragging).unwrap_or(false)
    }

    fn set_bounds(&mut self, bounds: (f32, f32, f32, f32)) {
        self.bounds = bounds;
    }

    /// 生效的标签条高度：显式覆写优先，否则取尺寸模式默认 40/32。
    fn bar_height_for(&self, mode: SizeMode) -> f64 {
        self.bar_height_override
            .unwrap_or_else(|| crate::sizemode::tab_bar_height(mode))
    }

    /// 命中/绘制矩形用的有效高度：条高 − 上下各 2（默认 40→36 / 32→28）。
    fn hit_height_for(&self, mode: SizeMode) -> f64 {
        (self.bar_height_for(mode) - 4.0).max(0.0)
    }

    /// 标签绘制矩形（`tab_paint_rect_for` 的高度覆写版）。
    fn paint_rect_for(&self, mode: SizeMode, rect: (f64, f64)) -> (f64, f64, f64, f64) {
        let hit = self.hit_height_for(mode);
        (
            rect.0 + TAB_PAINT_INSET_X,
            TAB_HIT_TOP + TAB_PAINT_INSET_Y,
            (rect.1 - 2.0 * TAB_PAINT_INSET_X).max(0.0),
            (hit - 2.0 * TAB_PAINT_INSET_Y).max(0.0),
        )
    }

    fn local_x(&self, window_x: f32) -> f64 {
        f64::from(window_x - self.bounds.0)
    }

    fn local_y(&self, window_y: f32) -> f64 {
        f64::from(window_y - self.bounds.1)
    }

    /// 按下标签：点到关闭钮则忽略（交给子元素），否则记录按下并立即选中。
    /// 返回是否真正进入按下态。
    fn press_start(
        &mut self,
        index: usize,
        x: f64,
        cx: &App,
        window: &mut Window,
        closable: bool,
        mode: SizeMode,
    ) -> bool {
        let widths = self.measure_widths(cx, window, closable, mode);
        let rects = layout_tab_rects(&widths);
        let x = self.content_x(x);
        if let Some(rect) = rects.get(index).copied() {
            let paint = self.paint_rect_for(mode, rect);
            let close = tab_close_rect(paint);
            // per-tab closable：插件标签没有关闭钮，点到原关闭钮区域也不吞按下。
            let tab_closable = closable && self.tabs.get(index).is_some_and(|t| t.closable);
            if tab_close_visible(tab_closable, index == self.selected, self.hovered == Some(index))
                && x >= close.0
                && x < close.0 + close.2
            {
                return false;
            }
        }
        self.press = Some(PressState {
            index,
            start_x: x,
            dragging: false,
            drag_out: false,
            insert: index,
        });
        self.selected = index;
        self.hovered = Some(index);
        true
    }

    /// 拖动更新；返回拖拽预览是否变化（无按下/未超阈值时不动）。
    fn drag_to(
        &mut self,
        x: f64,
        y: f64,
        bar_width: f64,
        cx: &App,
        window: &mut Window,
        closable: bool,
        movable: bool,
        mode: SizeMode,
    ) -> bool {
        let Some(mut press) = self.press else {
            return false;
        };
        if !movable {
            return false;
        }
        let before = (press.dragging, press.drag_out, press.insert);
        if !press.dragging && (x - press.start_x).abs() >= TAB_DRAG_DISTANCE {
            press.dragging = true;
        }
        if press.dragging {
            press.drag_out = drag_out_of_bar_at_height(
                x,
                y,
                bar_width,
                self.bar_height_for(mode),
            );
            let rects = layout_tab_rects(&self.measure_widths(cx, window, closable, mode));
            press.insert = tab_insert_index(self.content_x(x), &rects);
        }
        self.press = Some(press);
        (press.dragging, press.drag_out, press.insert) != before
    }

    /// 结束拖动；返回重排或拖出结果。
    fn drag_end(&mut self) -> DragEnd {
        let Some(press) = self.press.take() else {
            return DragEnd::None;
        };
        if !press.dragging {
            return DragEnd::None;
        }
        if press.drag_out {
            return DragEnd::Detach(press.index);
        }
        let to = moved_tab_index(press.index, press.insert, self.tabs.len());
        if press.index == to {
            return DragEnd::None;
        }
        self.move_tab(press.index, to);
        DragEnd::Reorder(press.index, to)
    }

    fn measure_widths(
        &self,
        cx: &App,
        window: &mut Window,
        closable: bool,
        mode: SizeMode,
    ) -> Vec<f64> {
        self.measure_layout(cx, window, closable, mode).1
    }

    /// (文本 advance 宽, 标签宽) 列表——选中标签的近关闭钮文字渐变要用文本宽。
    fn measure_layout(
        &self,
        cx: &App,
        window: &mut Window,
        closable: bool,
        mode: SizeMode,
    ) -> (Vec<f64>, Vec<f64>) {
        // T7：字体族来自主题 FontConfig（系统字体时度量/渲染同源为
        // ".SystemUIFont"），不再硬编码 Noto。
        let family = cx.dtk_font().effective_family();
        let font_px = self.font_px;
        let texts: Vec<f64> = self
            .tabs
            .iter()
            .map(|t| measure_text_width(window, &t.label, &family, font_px))
            .collect();
        let min = self.min_tab_width.max(0.0);
        let max = self.max_tab_width.max(min);
        let widths = if self.equal_tabs && !self.tabs.is_empty() {
            // DFM `tabSizeHint`：标签宽 = 条宽 / 标签数，夹在上下限内。
            vec![
                dfm_tab_width(f64::from(self.bounds.2), self.tabs.len(), min, max);
                self.tabs.len()
            ]
        } else {
            self.tabs
                .iter()
                .zip(texts.iter())
                .map(|(t, &text)| {
                    let icon_size = t
                        .icon
                        .as_ref()
                        .map(|_| t.icon_size.unwrap_or(TAB_ICON_SIZE));
                    tab_width_for_icon(mode, text, closable && t.closable, icon_size)
                        .clamp(min, max)
                })
                .collect()
        };
        (texts, widths)
    }
}

// ---------------------------------------------------------------------------
// TabBar 组件
// ---------------------------------------------------------------------------

/// `DTabBar`：标签条（基础版）。标签数据与选中/hover/闪烁状态都在
/// [`TabBarState`]（调用方以 `cx.new` 持有）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct TabBar {
    id: ElementId,
    state: Entity<TabBarState>,
    /// Fluent 呈现样式（默认 Dtk = 既有 DTabBar 观感）。
    style: TabBarStyle,
    closable: bool,
    movable: bool,
    add_button: bool,
    min_tab_width: f64,
    max_tab_width: f64,
    /// 标签条高度覆写（None 按尺寸模式 40/32）。
    bar_height: Option<f64>,
    on_change: Option<Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>>,
    on_close: Option<Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>>,
    on_add: Option<Rc<dyn Fn(&mut Window, &mut App) + 'static>>,
    on_reorder: Option<Rc<dyn Fn(&usize, &usize, &mut Window, &mut App) + 'static>>,
    on_context_menu: Option<Rc<dyn Fn(&usize, &Point<Pixels>, &mut Window, &mut App) + 'static>>,
    on_drag_out: Option<Rc<dyn Fn(&usize, &Point<Pixels>, &mut Window, &mut App) + 'static>>,
}

impl TabBar {
    pub fn new(id: impl Into<ElementId>, state: &Entity<TabBarState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            style: TabBarStyle::Dtk,
            closable: false,
            movable: false,
            add_button: true,
            min_tab_width: 0.0,
            max_tab_width: f64::INFINITY,
            bar_height: None,
            on_change: None,
            on_close: None,
            on_add: None,
            on_reorder: None,
            on_context_menu: None,
            on_drag_out: None,
        }
    }

    /// tabsClosable：显示关闭钮（选中/hover 的标签）并增加标签宽 10。
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Fluent QTabBar 呈现样式（T3 九样式；默认 [`TabBarStyle::Dtk`]。
    /// Fluent 档不含关闭钮/添加钮/拖拽重排，点击即选中）。
    pub fn style(mut self, style: TabBarStyle) -> Self {
        self.style = style;
        // DFM 标签宽夹在 90..150（tabSizeHint）；调用方显式设置过则尊重。
        if style == TabBarStyle::Dfm
            && self.min_tab_width == 0.0
            && self.max_tab_width.is_infinite()
        {
            self.min_tab_width = DFM_TAB_MIN_WIDTH;
            self.max_tab_width = DFM_TAB_MAX_WIDTH;
        }
        self
    }

    /// movable：按住拖动超过 10px 后重排。
    pub fn movable(mut self, movable: bool) -> Self {
        self.movable = movable;
        self
    }

    /// visibleAddButton（默认 true）。
    pub fn add_button(mut self, visible: bool) -> Self {
        self.add_button = visible;
        self
    }

    /// 标签最小宽度（原版 `minimumTabSizeHint` 的 `tabItemMinWidth`）。
    pub fn min_tab_width(mut self, width: f64) -> Self {
        self.min_tab_width = width.max(0.0);
        self
    }

    /// 标签最大宽度（原版 `maximumTabSizeHint` 的 `tabItemMaxWidth`）。
    pub fn max_tab_width(mut self, width: f64) -> Self {
        self.max_tab_width = width.max(0.0);
        self
    }

    /// 覆盖标签条高度（dde-file-manager 紧凑模式顶栏 24 高时，标签条与
    /// 标题栏同高；DFM 标签按条高绘制圆角/分隔线/按钮）。None = 尺寸模式默认。
    pub fn height(mut self, height: f64) -> Self {
        self.bar_height = Some(height.max(0.0));
        self
    }

    /// 选中变化（点击标签）。
    pub fn on_change(mut self, cb: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(cb));
        self
    }

    /// 关闭钮点击（未提供时默认从状态中删除该标签）。
    pub fn on_close(mut self, cb: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(cb));
        self
    }

    /// 添加钮点击（未提供时默认追加“新标签 N”）。
    pub fn on_add(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_add = Some(Rc::new(cb));
        self
    }

    /// 拖动重排完成（from, to）。
    pub fn on_reorder(
        mut self,
        cb: impl Fn(&usize, &usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(cb));
        self
    }

    /// 右键点击标签（index + 窗口坐标）。由调用方弹自己的菜单；
    /// 原版 `TabBar::handleRightButtonClick` 的菜单项是关闭/关闭其他/重命名。
    pub fn on_context_menu(
        mut self,
        cb: impl Fn(&usize, &Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_context_menu = Some(Rc::new(cb));
        self
    }

    /// 拖动标签并在条外释放（index + 窗口坐标）。调用方新建窗口接管标签
    /// （原版 `handleTabReleased → createWindowFromTermPage`）。
    pub fn on_drag_out(
        mut self,
        cb: impl Fn(&usize, &Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_drag_out = Some(Rc::new(cb));
        self
    }
}

impl RenderOnce for TabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // DFM 标签条沿用 Dtk 的状态机与交互（拖拽 / 滚动 / 闪烁），只换观感。
        let dfm = self.style == TabBarStyle::Dfm;
        if self.style != TabBarStyle::Dtk && !dfm {
            return self.render_fluent(window, cx);
        }
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_is_dark();
        let mode = cx.dtk_theme().size_mode();
        let id = self.id.clone();
        let state = self.state.clone();
        let closable = self.closable;
        let movable = self.movable;
        let bar_a11y_id = a11y::id("tab_bar", &id.to_string());
        let font_px = if dfm {
            DFM_TAB_FONT_SIZE
        } else {
            TAB_FONT_SIZE
        };

        let bar_height = self
            .bar_height
            .unwrap_or_else(|| crate::sizemode::tab_bar_height(mode));
        let hit_height = (bar_height - 4.0).max(0.0);
        let out_of_sync = {
            let snapshot = state.read(cx);
            snapshot.min_tab_width != self.min_tab_width
                || snapshot.max_tab_width != self.max_tab_width
                || snapshot.equal_tabs != dfm
                || snapshot.font_px != font_px
                || snapshot.bar_height_override != self.bar_height
        };
        if out_of_sync {
            let (min, max) = (self.min_tab_width, self.max_tab_width);
            state.update(cx, |s, _| {
                s.min_tab_width = min;
                s.max_tab_width = max;
                s.equal_tabs = dfm;
                s.font_px = font_px;
                s.bar_height_override = self.bar_height;
            });
        }
        let snapshot = state.read(cx);
        let (text_widths, widths) = snapshot.measure_layout(cx, window, closable, mode);
        let rects = layout_tab_rects(&widths);
        let tabs_end = rects.last().map(|r| r.0 + r.1).unwrap_or(0.0);
        let selected = snapshot.current();
        // 滚动视口：选中标签始终完整可见（切换/插入/关闭后自动归位）。
        let bar_width = f64::from(snapshot.bounds.2);
        let (add_gap, add_side) = if dfm {
            (DFM_ADD_GAP, DFM_ADD_BUTTON_SIZE)
        } else {
            (TAB_ADD_GAP, TAB_ADD_BUTTON_SIZE)
        };
        let add_width = if self.add_button {
            add_gap + add_side
        } else {
            0.0
        };
        let content_width = tabs_end + add_width;
        let max_scroll = TabBarState::max_scroll_offset(content_width, bar_width);
        let inset = TabBarState::viewport_inset(content_width, bar_width);
        let stored_scroll = snapshot.scroll_offset;
        let stored_inset = snapshot.scroll_inset;
        let mut scroll_offset = stored_scroll.clamp(0.0, max_scroll);
        if max_scroll > 0.5 {
            if let Some(i) = selected {
                if let Some(&(x, w)) = rects.get(i) {
                    let view_left = inset + scroll_offset;
                    let view_right = bar_width - inset + scroll_offset;
                    if x < view_left {
                        scroll_offset = (x - inset).max(0.0);
                    } else if x + w > view_right {
                        scroll_offset = (x + w - bar_width + inset).clamp(0.0, max_scroll);
                    }
                }
            }
        }
        let overflow = max_scroll > 0.5;
        let arrow_zone = inset > 0.0;
        let hovered = snapshot.hovered;
        let mask = snapshot.mask;
        let flash = snapshot.flash;
        let drag = snapshot.press.filter(|p| p.dragging);
        let drag_order = drag.map(|p| {
            drag_preview_order(snapshot.tabs.len(), p.index, p.insert)
        });
        let tab_data: Vec<TabVisual> = snapshot
            .tabs
            .iter()
            .map(|t| TabVisual {
                label: t.label.clone(),
                icon: t.icon.clone(),
                closable: t.closable,
                icon_size: t
                    .icon
                    .as_ref()
                    .map(|_| t.icon_size.unwrap_or(TAB_ICON_SIZE)),
                inline: t.icon_inline,
            })
            .collect();
        if (scroll_offset - stored_scroll).abs() > 0.5 || (inset - stored_inset).abs() > 0.5 {
            state.update(cx, |s, _| {
                s.scroll_offset = scroll_offset;
                s.scroll_inset = inset;
            });
        }

        let radius = if dfm {
            DFM_TAB_RADIUS
        } else {
            frame_radius_for(mode)
        };
        let text_color = if dfm {
            p.text().to_hsla()
        } else {
            p.window_text().to_hsla()
        };
        // DFM：选中标签是 Base 色形状，文字保持 Text 色（不再反色）。
        let selected_text = if dfm {
            text_color
        } else {
            p.highlighted_text().to_hsla()
        };
        let selected_bg = if dfm {
            p.base().to_hsla()
        } else {
            p.highlight().to_hsla()
        };
        let normal_bg = p.item_background().to_hsla();
        let hover_bg = if dfm {
            dfm_hover_bg(dark)
        } else {
            p.obvious_background().to_hsla()
        };
        // 添加钮 = DIconButton → chameleon PE_PanelButtonCommand：36×36 圆角 8 的
        // Light→Dark 竖向渐变 + 1px FrameBorder（hover/press 不改色）。
        let add_bg = linear_gradient(
            180.0,
            linear_color_stop(p.q(ColorGroup::Normal, Role::Light).to_hsla(), 0.0),
            linear_color_stop(p.q(ColorGroup::Normal, Role::Dark).to_hsla(), 1.0),
        );
        let add_border = p.frame_border().to_hsla();
        // button_add DCI 的前景色 ≈ 60% 前景（oracle：浅底 #000 α.60 / 深底 #FFF α.60）。
        let plus_color = if dark {
            rgba(0xFFFFFF99)
        } else {
            rgba(0x00000099)
        };
        let close_circle = if dark {
            rgba(0x6E6E6EFF)
        } else {
            rgba(0xFFFFFFFF)
        };
        let close_x = if dark {
            rgba(0xC0C6D4FF)
        } else {
            rgba(0x536076FF)
        };

        // ---- 标签定位：拖拽期按预览顺序在连续槽位中让位
        let positions: Vec<(f64, f64)> = if let Some(order) = drag_order.as_ref() {
            let ordered_widths: Vec<f64> = order.iter().map(|&i| widths[i]).collect();
            let slots = layout_tab_rects(&ordered_widths);
            let mut pos = vec![(0.0, 0.0); widths.len()];
            for (slot, &i) in order.iter().enumerate() {
                pos[i] = slots[slot];
            }
            pos
        } else {
            rects.clone()
        };

        // 绘制位置减去滚动偏移；命中测试在事件路径里用布局坐标 + offset。
        let positions: Vec<(f64, f64)> = positions
            .into_iter()
            .map(|(x, w)| (x - scroll_offset + inset, w))
            .collect();

        // ---- 动效模式：选中底交给独立指示条（可在标签间滑动）；截图 /
        // reduce_motion 下保留每个标签自绘选中底的静态路径，保证像素回归不变。
        let selection_rect = if cx.reduce_motion() || dfm {
            None
        } else {
            selected.and_then(|i| {
                positions.get(i).map(|&(x, w)| {
                    let (sx, sy, sw, sh) = tab_paint_rect_for_height(bar_height, (x, w));
                    IndicatorRect::new(sx as f32, sy as f32, sw as f32, sh as f32)
                })
            })
        };
        let use_indicator = selection_rect.is_some();

        // DFM：选中形状先于所有标签绘制（原版由父级 TitleBarWidget 在 paintEvent 里画）。
        let has_paging = overflow && arrow_zone;
        let mut dfm_selection: Vec<gpui_kit::AnyElement> = Vec::new();
        if dfm {
            if let Some(i) = selected {
                if let Some(&rect) = positions.get(i) {
                    dfm_selection.push(dfm_selected_shape(rect, i, has_paging, selected_bg));
                }
            }
        }

        let mut tabs: Vec<gpui_kit::AnyElement> = Vec::new();
        let dfm_family = cx.dtk_font().effective_family();
        let separator_color = dfm_separator_color(dark);
        for i in 0..tab_data.len() {
            let (x, w) = positions[i];
            let (px_, py_, pw_, ph_) = tab_paint_rect_for_height(bar_height, (x, w));
            let is_sel = selected == Some(i);
            let is_hover = hovered == Some(i);
            let is_dragged = drag.map(|p| p.index == i).unwrap_or(false);
            let tab = tab_data[i].clone();
            if dfm {
                tabs.push(dfm_tab(
                    DfmTab {
                        id: &id,
                        index: i,
                        count: tab_data.len(),
                        rect: (x, w),
                        bar_height,
                        has_paging,
                        selected,
                        hovered,
                        dragged: is_dragged,
                        label: &tab.label,
                        closable: closable && tab.closable,
                        text_color,
                        highlight: p.highlight().to_hsla(),
                        separator: separator_color,
                        hover_bg,
                        family: dfm_family.clone(),
                        font_px,
                        state: &state,
                        on_close: self.on_close.as_ref(),
                    },
                    window,
                    cx,
                ));
                continue;
            }
            let (label, icon, tab_closable) = (tab.label.clone(), tab.icon.clone(), tab.closable);
            let tab_a11y_id = a11y::id("tab", &format!("{}-tab-{i}", id));
            let tab_a11y_label = label.clone();
            let state_hover = state.clone();
            let state_close = state.clone();
            let on_close = self.on_close.clone();

            // 关闭钮几何（tab 局部坐标：right 内缩 3、垂直居中）
            let show_close = tab_close_visible(closable && tab_closable, is_sel, is_hover);
            let close_color = if is_sel { close_x } else { close_x };

            let mut el = div()
                .id(child_id(&id, SharedString::from(format!("tab-{i}"))))
                .a11y_role(a11y::Role::Tab)
                .a11y_id(tab_a11y_id)
                .a11y_label(tab_a11y_label)
                .a11y_selected(is_sel)
                .aria_position_in_set(i + 1)
                .aria_size_of_set(tab_data.len())
                .absolute()
                .left(px(px_ as f32))
                .top(px(py_ as f32))
                .w(px(pw_ as f32))
                .h(px(ph_ as f32))
                .flex()
                .items_center()
                .rounded(px(radius as f32))
                .cursor_pointer()
                .overflow_hidden()
                .on_hover(move |hovered_now: &bool, _, cx| {
                    state_hover.update(cx, |s, cx| {
                        let next = if *hovered_now { Some(i) } else { None };
                        let changed = match (s.hovered, next) {
                            (Some(a), Some(b)) => a != b,
                            (None, None) => false,
                            _ => true,
                        };
                        if changed {
                            s.hovered = next;
                            cx.notify();
                        }
                    });
                })
                .when(is_sel && !use_indicator, |d| d.bg(selected_bg))
                .when(!is_sel, |d| d.bg(normal_bg))
                .when(is_hover && !is_sel, |d| d.bg(hover_bg))
                .when(is_dragged, |d| d.opacity(0.65))
                .when(is_dragged, |d| d.border_1().border_color(selected_bg));

            // 内容几何：图标盒与文本区（默认复用 DTK 原版：图标贴左、文本
            // 在剩余区域居中；`icon_inline` 时两者作为整体居中）。
            let geo = tab_content_geometry(pw_, ph_, tab.icon_size, text_widths[i], tab.inline);
            // 图标：用图标自身配色（Qt 直接 drawPixmap，不做 SourceIn 着色
            // ——DCI folder 是彩色图标）。
            if let Some(icon) = icon {
                el = el.child(
                    div()
                        .absolute()
                        .left(px(geo.icon_left as f32))
                        .top(px(geo.icon_top as f32))
                        .child(icon.size(px(geo.icon_size as f32))),
                );
            }

            // 文本：DTabBar 把 rightButtonSize 清空，关闭钮不占文本区；左右
            // 不对称复刻 drawItemText 的 +1px 位移。
            let text_left = geo.text_left;
            el = el.child(
                div()
                    .absolute()
                    .left(px(text_left as f32))
                    .right(px(geo.text_right as f32))
                    .top(px(0.))
                    .bottom(px(0.))
                    .flex()
                    .items_center()
                    .when(geo.text_centered, |d| d.justify_center())
                    .when(!geo.text_centered, |d| d.justify_start())
                    .overflow_hidden()
                    .text_size(px(TAB_FONT_SIZE as f32))
                    .text_color(if is_sel { selected_text } else { text_color })
                    .text_ellipsis()
                    .child(label),
            );

            // 选中标签的文字渐变淡出（chameleon drawTabBarLabel selected 分支）：
            // 文本右端靠近关闭钮时，从 stop−offset 处开始渐变到 α100，再从 stop
            // 渐变到透明。背景是纯 Highlight → 用「Highlight 渐变覆层」精确等效
            // （文字 α 衰减 ≡ 底色按同比例叠加）。
            if is_sel && closable && tab_closable {
                let tw = text_widths[i];
                if tw > 0.0 {
                    let text_x = if geo.text_centered {
                        text_left + (pw_ - TAB_TEXT_RIGHT - text_left - tw) / 2.0
                    } else {
                        // 内联布局：文本紧跟图标左对齐，起点即文本区左边。
                        text_left
                    };
                    let tr_right = pw_ - 8.0;
                    let stop = (tr_right - TAB_CLOSE_SIZE - text_x - 5.0) / tw;
                    let inked_right = text_x + tw - 1.0;
                    if stop > 0.0 && stop < 1.0 && tr_right - TAB_CLOSE_SIZE < inked_right {
                        // gpui 的 linear_gradient 只有两个停靠点 → 拆两段：
                        // [stop−offset, stop] α0→α100、[stop, 文本右缘] α100→α255。
                        let fade_start = text_x + (stop - 5.0 / tw).max(0.0) * tw;
                        let fade_stop = text_x + stop * tw;
                        let fade_end = text_x + tw;
                        let mut bg0 = selected_bg;
                        bg0.a = 0.0;
                        let mut bg1 = selected_bg;
                        bg1.a = 100.0 / 255.0;
                        let h = (ph_ - 10.0) as f32;
                        el = el
                            .child(
                                div()
                                    .absolute()
                                    .left(px(fade_start as f32))
                                    .top(px(5.))
                                    .w(px((fade_stop - fade_start).max(0.001) as f32))
                                    .h(px(h))
                                    .bg(linear_gradient(
                                        90.0,
                                        linear_color_stop(bg0, 0.0),
                                        linear_color_stop(bg1, 1.0),
                                    )),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(fade_stop as f32))
                                    .top(px(5.))
                                    .w(px((fade_end - fade_stop).max(0.001) as f32))
                                    .h(px(h))
                                    .bg(linear_gradient(
                                        90.0,
                                        linear_color_stop(bg1, 0.0),
                                        linear_color_stop(selected_bg, 1.0),
                                    )),
                            );
                    }
                }
            }

            // 关闭钮（仅选中标签显示；点击只关闭，不选中/不拖拽）
            if show_close {
                let circle_inset = (TAB_CLOSE_SIZE - TAB_CLOSE_CIRCLE) / 2.0;
                let close_left = pw_ - TAB_CLOSE_RIGHT_MARGIN - TAB_CLOSE_SIZE + circle_inset;
                let close_top = (ph_ - TAB_CLOSE_SIZE) / 2.0 + circle_inset;
                let glyph = px(TAB_CLOSE_X_SIZE as f32);
                el = el.child(
                    div()
                        .id(child_id(&id, SharedString::from(format!("close-{i}"))))
                        .a11y_role(a11y::Role::Button)
                        .a11y_id(a11y::id("tab", &format!("{}-close-{i}", id)))
                        .a11y_label(a11y::label(a11y::KEY_TAB_CLOSE))
                        .absolute()
                        .left(px(close_left as f32))
                        .top(px(close_top as f32))
                        .w(px(TAB_CLOSE_CIRCLE as f32))
                        .h(px(TAB_CLOSE_CIRCLE as f32))
                        .rounded_full()
                        .bg(close_circle)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .when(!dark, |d| d.border_1().border_color(rgba(0x0000000D)))
                        .when(dark, |d| d.border_1().border_color(rgba(0xFFFFFF08)))
                        .on_click(move |_: &ClickEvent, window, cx| {
                            if let Some(cb) = on_close.as_ref() {
                                cb(&i, window, cx);
                            } else {
                                state_close.update(cx, |s, cx| {
                                    s.remove_tab(i);
                                    cx.notify();
                                });
                            }
                        })
                        .child(
                            div().w(glyph).h(glyph).child(
                                gpui_kit::canvas(
                                    |_, _, _| (),
                                    move |bounds, _, window, _| {
                                        let (x0, y0) = (bounds.origin.x, bounds.origin.y);
                                        let (x1, y1) =
                                            (bounds.origin.x + glyph, bounds.origin.y + glyph);
                                        let mut path = gpui_kit::PathBuilder::stroke(px(
                                            TAB_CLOSE_X_STROKE as f32,
                                        ));
                                        path.move_to(gpui_kit::point(x0, y0));
                                        path.line_to(gpui_kit::point(x1, y1));
                                        path.move_to(gpui_kit::point(x1, y0));
                                        path.line_to(gpui_kit::point(x0, y1));
                                        if let Ok(path) = path.build() {
                                            window.paint_path(path, close_color);
                                        }
                                    },
                                )
                                .w(glyph)
                                .h(glyph),
                            ),
                        ),
                );
            }

            tabs.push(el.into_any_element());
        }

        // ---- 闪烁覆盖：Qt 是 p.fillRect(tab.rect)（命中矩形 36 高、无圆角、
        // 不被标签圆角裁切）→ 作为独立层叠在标签之上。
        let mut flashes: Vec<gpui_kit::AnyElement> = Vec::new();
        if let Some(f) = flash {
            if let Some(&(fx, fw)) = positions.get(f.index) {
                flashes.push(
                    div()
                        .absolute()
                        .left(px(fx as f32))
                        .top(px(TAB_HIT_TOP as f32))
                        .w(px(fw as f32))
                        .h(px(hit_height as f32))
                        .bg(tab_mask_color())
                        .with_animation(
                            child_id(&id, SharedString::from(format!("flash-{}", f.generation))),
                            Animation::new(Duration::from_millis(TAB_FLASH_MS)),
                            |el, t| el.opacity(flash_opacity(t)),
                        )
                        .into_any_element(),
                );
            }
        }

        // ---- 添加钮：36×36 @ (tabs_end + 10, 2)，圆角 8 的 Light→Dark 渐变 +
        // 1px FrameBorder（chameleon PE_PanelButtonCommand；hover/press 不改底色）。
        // 紧凑模式下标签条只有 32 高：按钮钳到条内，否则底部被 overflow 裁掉。
        // DFM：30×30 垂直居中的扁平米按钮（paintTabButton：hover 10% / 按下 20%）。
        let add_side = if dfm {
            DFM_ADD_BUTTON_SIZE
        } else {
            TAB_ADD_BUTTON_SIZE
        };
        let add_size = add_side.min(bar_height - TAB_ADD_TOP);
        let mut add: Option<gpui_kit::AnyElement> = None;
        if self.add_button {
            let add_x = inset + tabs_end + add_gap - scroll_offset;
            let add_top = if dfm {
                ((bar_height - add_size) / 2.0).max(0.0)
            } else {
                TAB_ADD_TOP
            };
            let state_add = state.clone();
            let on_add = self.on_add.clone();
            let mut button = div()
                .id(child_id(&id, "add"))
                .a11y_role(a11y::Role::Button)
                .a11y_id(a11y::id("tab_bar", "add"))
                .a11y_label(a11y::label(a11y::KEY_TAB_ADD))
                .absolute()
                .left(px(add_x as f32))
                .top(px(add_top as f32))
                .w(px(add_size as f32))
                .h(px(add_size as f32))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius as f32));
            if dfm {
                let (hover, press): (Hsla, Hsla) = if dark {
                    (rgba(0xFFFFFF1A).into(), rgba(0xFFFFFF33).into())
                } else {
                    (rgba(0x0000001A).into(), rgba(0x00000033).into())
                };
                button = button
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(press));
            } else {
                button = button
                    .border_1()
                    .border_color(add_border)
                    .bg(add_bg.clone());
            }
            add = Some(
                button
                    .cursor_pointer()
                    .on_click(move |_: &ClickEvent, window, cx| {
                        if let Some(cb) = on_add.as_ref() {
                            cb(window, cx);
                        } else {
                            state_add.update(cx, |s, cx| {
                                let n = s.tabs.len() + 1;
                                s.add_tab(TabItem::new(format!("新标签 {n}")));
                                s.selected = s.tabs.len() - 1;
                                cx.notify();
                            });
                        }
                    })
                    .child(
                        gpui_kit::canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let x = bounds.origin.x;
                                let y = bounds.origin.y;
                                let mid = px((TAB_ADD_PLUS_SIZE / 2.0) as f32);
                                let size = px(TAB_ADD_PLUS_SIZE as f32);
                                let mut path =
                                    gpui_kit::PathBuilder::stroke(px(TAB_ADD_PLUS_STROKE as f32));
                                path.move_to(gpui_kit::point(x, y + mid));
                                path.line_to(gpui_kit::point(x + size, y + mid));
                                path.move_to(gpui_kit::point(x + mid, y));
                                path.line_to(gpui_kit::point(x + mid, y + size));
                                if let Ok(path) = path.build() {
                                    window.paint_path(path, plus_color);
                                }
                            },
                        )
                        .w(px(TAB_ADD_PLUS_SIZE as f32))
                        .h(px(TAB_ADD_PLUS_SIZE as f32)),
                    )
                    .into_any_element(),
            );
        }

        // ---- 选中指示条：先于标签绘制（标签内容盖在其上），滑动由 motion 的
        // 四维 spring 驱动。
        let selection_indicator = selection_rect.map(|rect| {
            SelectionIndicator::new(child_id(&id, "selection-indicator"), rect, selected_bg)
                .radius(radius as f32)
                .into_any_element()
        });

        // ---- 溢出滚动按钮（QTabBar usesScrollButtons）：左右各 16px，
        // 覆盖在标签之上；标签偏移由 scroll_offset 驱动。
        let mut scroll_buttons: Vec<gpui_kit::AnyElement> = Vec::new();
        if overflow && arrow_zone {
            let step = ((bar_width - 2.0 * TAB_SCROLL_BUTTON_WIDTH) * 0.8).max(40.0);
            for (left, enabled) in [
                (true, scroll_offset > 0.5),
                (false, scroll_offset < max_scroll - 0.5),
            ] {
                let st = state.clone();
                let bg = p.window().to_hsla();
                let mut color = text_color;
                if !enabled {
                    color.a *= 0.25;
                }
                let x = if left {
                    0.0
                } else {
                    bar_width - TAB_SCROLL_BUTTON_WIDTH
                };
                scroll_buttons.push(
                    div()
                        .id(child_id(
                            &id,
                            if left { "scroll-left" } else { "scroll-right" },
                        ))
                        .absolute()
                        .left(px(x as f32))
                        .top(px(0.))
                        .w(px(TAB_SCROLL_BUTTON_WIDTH as f32))
                        .h_full()
                        .bg(bg)
                        .occlude()
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            window.prevent_default();
                            if enabled {
                                st.update(cx, |s, cx| {
                                    if s.scroll_by(
                                        if left { -step } else { step },
                                        content_width,
                                        bar_width,
                                    ) {
                                        cx.notify();
                                    }
                                });
                            }
                            cx.stop_propagation();
                        })
                        .child(
                            gpui_kit::canvas(
                                |_, _, _| (),
                                move |bounds, _, window, _| {
                                    let mut path = gpui_kit::PathBuilder::fill();
                                    let cx_ = bounds.origin.x + bounds.size.width / 2.0;
                                    let cy_ = bounds.origin.y + bounds.size.height / 2.0;
                                    let d = px(4.0);
                                    if left {
                                        path.move_to(gpui_kit::point(cx_ + px(2.), cy_ - d));
                                        path.line_to(gpui_kit::point(cx_ - px(2.), cy_));
                                        path.line_to(gpui_kit::point(cx_ + px(2.), cy_ + d));
                                    } else {
                                        path.move_to(gpui_kit::point(cx_ - px(2.), cy_ - d));
                                        path.line_to(gpui_kit::point(cx_ + px(2.), cy_));
                                        path.line_to(gpui_kit::point(cx_ - px(2.), cy_ + d));
                                    }
                                    path.close();
                                    if let Ok(path) = path.build() {
                                        window.paint_path(path, color);
                                    }
                                },
                            )
                            .w_full()
                            .h_full(),
                        )
                        .into_any_element(),
                );
            }
        }

        // ---- 鼠标交互（父级统一处理；子元素事件冒泡）
        let state_down = state.clone();
        let state_move = state.clone();
        let state_up = state.clone();
        let state_leave = state.clone();
        let state_canvas = state.clone();
        let state_right = state.clone();
        let state_middle = state.clone();
        let on_change_down = self.on_change.clone();
        let on_close_middle = self.on_close.clone();
        let on_context_menu = self.on_context_menu.clone();
        let on_reorder_up = self.on_reorder.clone();
        let on_reorder_leave = self.on_reorder.clone();
        let on_drag_out_up = self.on_drag_out.clone();
        let on_drag_out_leave = self.on_drag_out.clone();

        div()
            .id(id)
            .a11y_role(a11y::Role::TabList)
            .a11y_id(bar_a11y_id)
            .a11y_label(a11y::label(a11y::KEY_TAB_BAR))
            .relative()
            .h(px(bar_height as f32))
            .w_full()
            // DFM 标签条透明：条底色与顶部叠色由标题栏容器负责。
            .when(!dfm, |d| d.bg(p.window().to_hsla()))
            .overflow_hidden()
            .text_size(px(font_px as f32))
            .font_family(cx.dtk_font().effective_family())
            .child(
                gpui_kit::canvas(
                    move |bounds, _, cx| {
                        let b = (
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        );
                        state_canvas.update(cx, |s, _| s.set_bounds(b));
                    },
                    |_, _, _, _| (),
                )
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .w_full()
                .h_full(),
            )
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let local_x = state_down.read(cx).local_x(f32::from(event.position.x));
                let x = local_x + state_down.read(cx).scroll_offset;
                let y = state_down.read(cx).local_y(f32::from(event.position.y));
                if y < TAB_HIT_TOP || y > TAB_HIT_TOP + hit_height {
                    return;
                }
                let widths = state_down
                    .read(cx)
                    .measure_widths(cx, window, closable, mode);
                let rects = layout_tab_rects(&widths);
                // 只有按在标签上才消费：否则标题栏会把空白区当成可拖动区
                // （QTabBar 空白处的 mousePressEvent 也会 ignore 并上交）。
                // 反过来，标签上的按下必须消费，不然拖标签会拖走整个窗口。
                let Some(i) = tab_index_at(x, &rects) else {
                    return;
                };
                window.prevent_default();
                {
                    let prev = state_down.read(cx).selected;
                    let started = state_down.update(cx, |s, cx| {
                        // press_start 内部负责 content_x 换算，传未偏移的局部坐标。
                        let started = s.press_start(i, local_x, cx, window, closable, mode);
                        if started {
                            cx.notify();
                        }
                        started
                    });
                    if !started {
                        return;
                    }
                    let now = state_down.read(cx).selected;
                    if let (Some(cb), true) = (on_change_down.as_ref(), prev != now) {
                        cb(&now, window, cx);
                    }
                }
            })
            .on_mouse_move(move |event, window, cx| {
                let x = state_move.read(cx).local_x(f32::from(event.position.x));
                let y = state_move.read(cx).local_y(f32::from(event.position.y));
                let bar_width = f64::from(state_move.read(cx).bounds.2);
                state_move.update(cx, |s, cx| {
                    if s.drag_to(x, y, bar_width, cx, window, closable, movable, mode) {
                        cx.notify();
                    }
                });
            })
            .on_mouse_up(MouseButton::Left, move |event, window, cx| {
                let ended = state_up.update(cx, |s, cx| {
                    let ended = s.drag_end();
                    if ended != DragEnd::None {
                        cx.notify();
                    }
                    ended
                });
                match ended {
                    DragEnd::Reorder(from, to) => {
                        if let Some(cb) = on_reorder_up.as_ref() {
                            cb(&from, &to, window, cx);
                        }
                    }
                    DragEnd::Detach(index) => {
                        if let Some(cb) = on_drag_out_up.as_ref() {
                            cb(&index, &event.position, window, cx);
                        }
                    }
                    DragEnd::None => {}
                }
            })
            .on_mouse_up_out(MouseButton::Left, move |event, window, cx| {
                let ended = state_leave.update(cx, |s, cx| {
                    let ended = s.drag_end();
                    if ended != DragEnd::None {
                        cx.notify();
                    }
                    ended
                });
                match ended {
                    DragEnd::Reorder(from, to) => {
                        if let Some(cb) = on_reorder_leave.as_ref() {
                            cb(&from, &to, window, cx);
                        }
                    }
                    DragEnd::Detach(index) => {
                        if let Some(cb) = on_drag_out_leave.as_ref() {
                            cb(&index, &event.position, window, cx);
                        }
                    }
                    DragEnd::None => {}
                }
            })
            .on_mouse_down(
                MouseButton::Right,
                move |event: &MouseDownEvent, window, cx| {
                    let x = state_right.read(cx).local_x(f32::from(event.position.x))
                        + state_right.read(cx).scroll_offset;
                    let y = state_right.read(cx).local_y(f32::from(event.position.y));
                    if y < TAB_HIT_TOP || y > TAB_HIT_TOP + hit_height {
                        return;
                    }
                    let widths = state_right
                        .read(cx)
                        .measure_widths(cx, window, closable, mode);
                    let rects = layout_tab_rects(&widths);
                    if let Some(i) = tab_index_at(x, &rects) {
                        if let Some(cb) = on_context_menu.as_ref() {
                            cb(&i, &event.position, window, cx);
                        }
                    }
                },
            )
            .on_mouse_down(
                MouseButton::Middle,
                move |event: &MouseDownEvent, window, cx| {
                    let x = state_middle.read(cx).local_x(f32::from(event.position.x))
                        + state_middle.read(cx).scroll_offset;
                    let y = state_middle.read(cx).local_y(f32::from(event.position.y));
                    if y < TAB_HIT_TOP || y > TAB_HIT_TOP + hit_height {
                        return;
                    }
                    let widths = state_middle
                        .read(cx)
                        .measure_widths(cx, window, closable, mode);
                    let rects = layout_tab_rects(&widths);
                    if let Some(i) = tab_index_at(x, &rects) {
                        // 原版 `handleMiddleButtonClick` 只发 tabCloseRequested，不选中。
                        if let Some(cb) = on_close_middle.as_ref() {
                            cb(&i, window, cx);
                        }
                    }
                },
            )
            .children(selection_indicator)
            .children(dfm_selection)
            .children(tabs)
            .children(flashes)
            .children(add)
            .children(scroll_buttons)
            .when(mask, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(0.))
                        .w_full()
                        .h_full()
                        .bg(tab_mask_color())
                        .occlude(),
                )
            })
            .into_any_element()
    }
}

// ---------------------------------------------------------------------------
// Fluent 九样式渲染（T3）
// ---------------------------------------------------------------------------

/// 通用指示条层：`frame(t)` 给出动画矩形；`animated` 为假（reduce_motion /
/// 首次选中）直落终态，为真按 `ms` 线性推进（id 携带代次以重放）。
fn push_indicator(
    paint: &mut Vec<gpui_kit::AnyElement>,
    anim_id: ElementId,
    animated: bool,
    frame: impl Fn(f32) -> IndicatorRect + 'static,
    ms: u64,
    color: Hsla,
    radius: f32,
) {
    let body = move |r: IndicatorRect| {
        div()
            .absolute()
            .left(px(r.x))
            .top(px(r.y))
            .w(px(r.width))
            .h(px(r.height))
            .child(div().size_full().rounded(px(radius)).bg(color))
    };
    if animated {
        let r0 = frame(0.0);
        paint.push(
            body(r0)
                .with_animation(
                    anim_id,
                    Animation::new(Duration::from_millis(ms)),
                    move |el, t| {
                        let r = frame(t);
                        el.left(px(r.x)).top(px(r.y)).w(px(r.width)).h(px(r.height))
                    },
                )
                .into_any_element(),
        );
    } else {
        paint.push(body(frame(1.0)).into_any_element());
    }
}

impl TabBar {
    /// Fluent 九样式渲染路径。全部绘制（底色/指示条/canvas 形状）进
    /// 底层 `paint`，标签 div 只承载文字与交互——文字恒在填充之上。
    fn render_fluent(self, window: &mut Window, cx: &mut App) -> gpui_kit::AnyElement {
        let style = self.style;
        let id = self.id.clone();
        let state = self.state.clone();
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_is_dark();
        let reduce = cx.reduce_motion();
        let mode = SizeMode::Normal;
        let family = cx.dtk_font().effective_family();
        let c = fluent_tab_colors(dark);
        let accent = p.highlight().to_hsla();
        let vertical = style == TabBarStyle::Navigation;
        let horizontal_bar_h = fluent_bar_height(style);

        // ---- 布局：Navigation 同宽纵向堆叠；其余横条逐标签宽度。
        let mut item_widths: Vec<f64> = {
            let s = state.read(cx);
            s.measure_layout(cx, window, false, mode).1
        };
        if style == TabBarStyle::Capsule {
            item_widths = item_widths
                .iter()
                .map(|w| w + CAPSULE_EXTRA_WIDTH)
                .collect();
        }
        let (rects, bar_w, bar_h) = if vertical {
            let w = item_widths.iter().copied().fold(0.0f64, f64::max)
                + NAV_CONTENT_LEADING
                + NAV_CONTENT_TRAILING;
            let rects = navigation_item_rects(item_widths.len(), w);
            let total = rects.last().map(|r| f64::from(r.bottom())).unwrap_or(0.0);
            (rects, w, total)
        } else {
            let rects = layout_tab_rects(&item_widths)
                .into_iter()
                .map(|(x, w)| IndicatorRect::new(x as f32, 0.0, w as f32, horizontal_bar_h as f32))
                .collect::<Vec<_>>();
            let end = rects.last().map(|r| f64::from(r.right())).unwrap_or(0.0);
            (rects, end, horizontal_bar_h)
        };
        let count = rects.len();

        // ---- 选中变化 → 推进指示器动画代次（渲染期写状态：同 scroll_offset 先例）。
        let selected = {
            let s = state.read(cx);
            s.current()
        };
        let needs_advance = {
            let s = state.read(cx);
            s.fluent_anim_to != selected
        };
        let (anim_from_idx, anim_gen) = if needs_advance {
            let (from, anim_gen) = {
                let s = state.read(cx);
                (s.fluent_anim_to, s.fluent_generation.wrapping_add(1))
            };
            let to = selected;
            state.update(cx, |s, _| {
                s.fluent_anim_from = from;
                s.fluent_anim_to = to;
                s.fluent_generation = anim_gen;
            });
            (from, anim_gen)
        } else {
            let s = state.read(cx);
            (s.fluent_anim_from, s.fluent_generation)
        };
        let (hovered, pressed, tab_data) = {
            let s = state.read(cx);
            (
                s.hovered,
                s.fluent_pressed,
                s.tabs
                    .iter()
                    .map(|t| {
                        (
                            t.label.clone(),
                            t.icon.clone(),
                            t.icon
                                .as_ref()
                                .map(|_| t.icon_size.unwrap_or(TAB_ICON_SIZE)),
                        )
                    })
                    .collect::<Vec<_>>(),
            )
        };
        let animated = !reduce && anim_from_idx.is_some();
        let ind_id = child_id(&id, SharedString::from(format!("ind-{anim_gen}")));

        let mut paint: Vec<gpui_kit::AnyElement> = Vec::new();

        // ---- ① 每标签静态底（Pill 面板 / Segmented 悬停按下 / WinUI3 悬停
        // 按下 / Navigation 条目填充）。Capsule 的 canvas 形状与指示条在后面。
        for i in 0..count {
            let item = rects[i];
            let first = i == 0;
            let last = i + 1 == count;
            let is_sel = selected == Some(i);
            let is_hover = hovered == Some(i);
            let is_pressed = pressed == Some(i);
            let hit = (f64::from(item.x), f64::from(item.width));
            let fill_rect = |x: f64, y: f64, w: f64, h: f64| {
                div()
                    .absolute()
                    .left(px(x as f32))
                    .top(px(y as f32))
                    .w(px(w as f32))
                    .h(px(h as f32))
            };
            match style {
                TabBarStyle::Pill => {
                    let (x, y, w, h) = pill_tab_rect(hit, first, last);
                    let fill = if is_sel {
                        c.selected_bg
                    } else if is_hover {
                        c.hover_bg
                    } else {
                        p.window().to_hsla()
                    };
                    paint.push(
                        fill_rect(x, y, w, h)
                            .rounded(px(PILL_RADIUS as f32))
                            .border_1()
                            .border_color(c.stroke)
                            .bg(fill)
                            .into_any_element(),
                    );
                }
                TabBarStyle::SegmentedSlide | TabBarStyle::SegmentedFade => {
                    if !is_sel && (is_hover || is_pressed) {
                        let (x, y, w, h) = segmented_tab_rect(hit, first, last);
                        paint.push(
                            fill_rect(x, y, w, h)
                                .rounded(px(SEGMENTED_RADIUS as f32))
                                .bg(if is_pressed {
                                    c.subtle_pressed
                                } else {
                                    c.subtle_hover
                                })
                                .into_any_element(),
                        );
                    }
                }
                TabBarStyle::SegmentedWinUI3 => {
                    if !is_sel && (is_hover || is_pressed) {
                        paint.push(
                            fill_rect(
                                f64::from(item.x) + WINUI3_HOVER_INSET,
                                WINUI3_HOVER_INSET,
                                f64::from(item.width) - 2.0 * WINUI3_HOVER_INSET,
                                f64::from(item.height) - 2.0 * WINUI3_HOVER_INSET,
                            )
                            .rounded(px(SEGMENTED_RADIUS as f32))
                            .bg(if is_pressed {
                                c.subtle_pressed
                            } else {
                                c.subtle_hover
                            })
                            .into_any_element(),
                        );
                    }
                }
                TabBarStyle::Navigation => {
                    if is_sel {
                        paint.push(
                            fill_rect(
                                f64::from(item.x),
                                f64::from(item.y),
                                f64::from(item.width),
                                f64::from(item.height),
                            )
                            .rounded(px(SEGMENTED_RADIUS as f32))
                            .bg(c.selected_bg)
                            .into_any_element(),
                        );
                    } else if is_hover {
                        paint.push(
                            fill_rect(
                                f64::from(item.x),
                                f64::from(item.y),
                                f64::from(item.width),
                                f64::from(item.height),
                            )
                            .rounded(px(SEGMENTED_RADIUS as f32))
                            .bg(c.hover_bg)
                            .into_any_element(),
                        );
                    }
                }
                _ => {}
            }

            // Capsule：选中盖形 / hover 顶圆角块（canvas 路径；外扩 14 不能被
            // 标签矩形裁切，故画在条级底层）。
            if style == TabBarStyle::Capsule && (is_sel || is_hover) {
                let w = f64::from(item.width);
                let h = f64::from(item.height);
                let flare = CAPSULE_BOTTOM_FLARE;
                let points = if is_sel {
                    capsule_selected_points(w, h)
                } else {
                    capsule_hover_points(w, h)
                };
                let color = if is_sel { c.selected_bg } else { c.hover_bg };
                let segs = rounded_polyline(&points, CAPSULE_RADIUS);
                paint.push(
                    div()
                        .absolute()
                        .left(px((f64::from(item.x) - flare) as f32))
                        .top(px(item.y))
                        .w(px((w + 2.0 * flare) as f32))
                        .h(px(h as f32))
                        .child(
                            gpui_kit::canvas(
                                |_, _, _| (),
                                move |bounds, _, window, _| {
                                    let (ox, oy) = (bounds.origin.x, bounds.origin.y);
                                    let mut path = gpui_kit::PathBuilder::fill();
                                    for seg in &segs {
                                        match *seg {
                                            PathSeg::MoveTo(x, y) => path.move_to(gpui_kit::point(
                                                ox + px(x as f32),
                                                oy + px(y as f32),
                                            )),
                                            PathSeg::LineTo(x, y) => path.line_to(gpui_kit::point(
                                                ox + px(x as f32),
                                                oy + px(y as f32),
                                            )),
                                            PathSeg::CubicTo { to, c1, c2 } => path
                                                .cubic_bezier_to(
                                                    gpui_kit::point(
                                                        ox + px(to.0 as f32),
                                                        oy + px(to.1 as f32),
                                                    ),
                                                    gpui_kit::point(
                                                        ox + px(c1.0 as f32),
                                                        oy + px(c1.1 as f32),
                                                    ),
                                                    gpui_kit::point(
                                                        ox + px(c2.0 as f32),
                                                        oy + px(c2.1 as f32),
                                                    ),
                                                ),
                                        }
                                    }
                                    path.close();
                                    if let Ok(path) = path.build() {
                                        window.paint_path(path, color);
                                    }
                                },
                            )
                            .w(px((w + 2.0 * flare) as f32))
                            .h(px(h as f32)),
                        )
                        .into_any_element(),
                );
            }
        }

        // ---- ② 指示条（Pivot×3 / Segmented×3 / Navigation；几何与时长见
        // 模块文档）。Segmented_Fade 为双填充交叉淡化，单独处理。
        let rect_of = |i: usize| rects[i];
        match style {
            TabBarStyle::PivotGrow => {
                if let Some(i) = selected {
                    let target = pivot_indicator_target(rect_of(i), PIVOT_INDICATOR_MARGIN);
                    let frame = move |t: f32| pivot_grow_rect(target, t);
                    push_indicator(
                        &mut paint,
                        ind_id,
                        animated,
                        frame,
                        PIVOT_GROW_MS,
                        accent,
                        1.5,
                    );
                }
            }
            TabBarStyle::PivotSlide => {
                if let Some(i) = selected {
                    let to = pivot_indicator_target(rect_of(i), PIVOT_INDICATOR_MARGIN);
                    let from = anim_from_idx
                        .filter(|&f| f < count)
                        .map(|f| pivot_indicator_target(rect_of(f), PIVOT_INDICATOR_MARGIN))
                        .unwrap_or(to);
                    let frame = move |t: f32| pivot_slide_rect(from, to, t);
                    push_indicator(
                        &mut paint,
                        ind_id,
                        animated,
                        frame,
                        PIVOT_SLIDE_MS,
                        accent,
                        1.5,
                    );
                }
            }
            TabBarStyle::PivotStretch => {
                if let Some(i) = selected {
                    let to = pivot_indicator_target(rect_of(i), PIVOT_STRETCH_INDICATOR_MARGIN);
                    let from = anim_from_idx
                        .filter(|&f| f < count)
                        .map(|f| pivot_indicator_target(rect_of(f), PIVOT_STRETCH_INDICATOR_MARGIN))
                        .unwrap_or(to);
                    let frame = move |t: f32| pivot_stretch_rect(from, to, t);
                    push_indicator(
                        &mut paint,
                        ind_id,
                        animated,
                        frame,
                        PIVOT_STRETCH_MS,
                        accent,
                        1.5,
                    );
                }
            }
            TabBarStyle::SegmentedSlide => {
                if let Some(i) = selected {
                    let to = segmented_tab_rect(
                        (f64::from(rects[i].x), f64::from(rects[i].width)),
                        i == 0,
                        i + 1 == count,
                    );
                    let to = IndicatorRect::new(to.0 as f32, to.1 as f32, to.2 as f32, to.3 as f32);
                    let from = anim_from_idx
                        .filter(|&f| f < count)
                        .map(|f| {
                            let r = segmented_tab_rect(
                                (f64::from(rects[f].x), f64::from(rects[f].width)),
                                f == 0,
                                f + 1 == count,
                            );
                            IndicatorRect::new(r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32)
                        })
                        .unwrap_or(to);
                    let frame = move |t: f32| crate::motion::lerp_rect(from, to, t);
                    push_indicator(
                        &mut paint,
                        ind_id,
                        animated,
                        frame,
                        SEGMENTED_SLIDE_MS,
                        c.selected_bg,
                        SEGMENTED_RADIUS as f32,
                    );
                }
            }
            TabBarStyle::SegmentedFade => {
                if let Some(i) = selected {
                    let to = segmented_tab_rect(
                        (f64::from(rects[i].x), f64::from(rects[i].width)),
                        i == 0,
                        i + 1 == count,
                    );
                    let fade_rect = |idx: usize| -> (f64, f64, f64, f64) {
                        segmented_tab_rect(
                            (f64::from(rects[idx].x), f64::from(rects[idx].width)),
                            idx == 0,
                            idx + 1 == count,
                        )
                    };
                    let body = |r: (f64, f64, f64, f64)| {
                        div()
                            .absolute()
                            .left(px(r.0 as f32))
                            .top(px(r.1 as f32))
                            .w(px(r.2 as f32))
                            .h(px(r.3 as f32))
                            .child(
                                div()
                                    .size_full()
                                    .rounded(px(SEGMENTED_RADIUS as f32))
                                    .bg(c.selected_bg),
                            )
                    };
                    if animated {
                        if let Some(f) = anim_from_idx.filter(|&f| f < count) {
                            // 旧选中填充淡出（透明度 1 → 0）。
                            paint.push(
                                body(fade_rect(f))
                                    .with_animation(
                                        child_id(
                                            &id,
                                            SharedString::from(format!("fade-out-{anim_gen}")),
                                        ),
                                        Animation::new(Duration::from_millis(SEGMENTED_FADE_MS)),
                                        |el, t| el.opacity(1.0 - t.clamp(0.0, 1.0)),
                                    )
                                    .into_any_element(),
                            );
                        }
                        // 新选中填充淡入（透明度 0 → 1）。
                        paint.push(
                            body(to)
                                .with_animation(
                                    child_id(
                                        &id,
                                        SharedString::from(format!("fade-in-{anim_gen}")),
                                    ),
                                    Animation::new(Duration::from_millis(SEGMENTED_FADE_MS)),
                                    |el, t| el.opacity(t.clamp(0.0, 1.0)),
                                )
                                .into_any_element(),
                        );
                    } else {
                        paint.push(body(to).into_any_element());
                    }
                }
            }
            TabBarStyle::SegmentedWinUI3 => {
                if let Some(i) = selected {
                    // 选中卡片：fillControlDefault + 1px frameColorLight（静态）。
                    paint.push(
                        div()
                            .absolute()
                            .left(px(rects[i].x))
                            .top(px(rects[i].y))
                            .w(px(rects[i].width))
                            .h(px(rects[i].height))
                            .rounded(px(SEGMENTED_RADIUS as f32))
                            .border_1()
                            .border_color(c.stroke)
                            .bg(c.fill_default)
                            .into_any_element(),
                    );
                    // 底部指示条：16×2×t（按下压扁半宽），120ms。
                    let item = rects[i];
                    let squish = if pressed == selected { 0.5 } else { 0.0 };
                    let frame = move |t: f32| winui3_indicator_rect(item, t, squish);
                    push_indicator(
                        &mut paint,
                        ind_id,
                        animated,
                        frame,
                        WINUI3_SELECT_MS,
                        accent,
                        1.0,
                    );
                }
            }
            TabBarStyle::Navigation => {
                if let Some(i) = selected {
                    let item = rects[i];
                    let frame = move |t: f32| navigation_indicator_rect(item, t);
                    push_indicator(
                        &mut paint,
                        ind_id,
                        animated,
                        frame,
                        NAV_INDICATOR_MS,
                        accent,
                        (NAV_INDICATOR_WIDTH / 2.0) as f32,
                    );
                }
            }
            _ => {}
        }

        // ---- ③ 标签层：文字 + 交互（点击选中；Fluent 档无关闭/添加/拖拽）。
        let mut tabs: Vec<gpui_kit::AnyElement> = Vec::new();
        for i in 0..tab_data.len() {
            let item = rects[i];
            let is_sel = selected == Some(i);
            let is_hover = hovered == Some(i);
            let (label, icon, icon_size) = tab_data[i].clone();
            let text_color = if is_sel || is_hover {
                c.ink_primary
            } else {
                c.ink_secondary
            };
            let tab_state = state.clone();
            let tab_state_down = state.clone();
            let on_change = self.on_change.clone();
            let on_context_menu = self.on_context_menu.clone();
            let tab_a11y_id = a11y::id("tab", &format!("{}-ftab-{i}", id));

            let mut el = div()
                .id(child_id(&id, SharedString::from(format!("tab-{i}"))))
                .a11y_role(a11y::Role::Tab)
                .a11y_id(tab_a11y_id)
                .a11y_label(label.clone())
                .a11y_selected(is_sel)
                .aria_position_in_set(i + 1)
                .aria_size_of_set(tab_data.len())
                .absolute()
                .left(px(item.x))
                .top(px(item.y))
                .w(px(item.width))
                .h(px(item.height))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_size(px(TAB_FONT_SIZE as f32))
                .text_color(text_color)
                .when(vertical, |d| {
                    d.justify_start()
                        .pl(px(NAV_CONTENT_LEADING as f32))
                        .pr(px(NAV_CONTENT_TRAILING as f32))
                })
                .on_hover(move |hovered_now: &bool, _, cx| {
                    tab_state.update(cx, |s, cx| {
                        let next = if *hovered_now { Some(i) } else { None };
                        let changed = match (s.hovered, next) {
                            (Some(a), Some(b)) => a != b,
                            (None, None) => false,
                            _ => true,
                        };
                        if changed {
                            s.hovered = next;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    let changed = tab_state_down.update(cx, |s, cx| {
                        let changed = s.select(i);
                        s.fluent_pressed = Some(i);
                        s.hovered = Some(i);
                        cx.notify();
                        changed
                    });
                    if changed {
                        if let Some(cb) = on_change.as_ref() {
                            cb(&i, window, cx);
                        }
                    }
                })
                .on_mouse_down(
                    MouseButton::Right,
                    move |event: &MouseDownEvent, window, cx| {
                        if let Some(cb) = on_context_menu.as_ref() {
                            cb(&i, &event.position, window, cx);
                        }
                    },
                );

            // 内容：图标 + 文本（WinUI3 间距 6；纵向导航左对齐）。
            el = el.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .overflow_hidden()
                    .children(icon.map(|ic| ic.size(px(icon_size.unwrap_or(TAB_ICON_SIZE) as f32))))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(label),
                    ),
            );
            tabs.push(el.into_any_element());
        }

        // ---- 按下态收尾：左键释放（含条外）清 pressed。
        let state_up = state.clone();
        let state_up_out = state.clone();

        div()
            .id(id.clone())
            .a11y_role(a11y::Role::TabList)
            .a11y_id(a11y::id("tab_bar", &format!("fluent-{}", id.to_string())))
            .a11y_label(a11y::label(a11y::KEY_TAB_BAR))
            .relative()
            .w(px(bar_w as f32))
            .h(px(bar_h as f32))
            .text_size(px(TAB_FONT_SIZE as f32))
            .font_family(family)
            .children(paint)
            .children(tabs)
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                state_up.update(cx, |s, cx| {
                    if s.fluent_pressed.take().is_some() {
                        cx.notify();
                    }
                });
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                state_up_out.update(cx, |s, cx| {
                    if s.fluent_pressed.take().is_some() {
                        cx.notify();
                    }
                });
            })
            .into_any_element()
    }
}

// ---------------------------------------------------------------------------
// 单测（真值锚点）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cjk_fallback_wired_into_gpui_font() {
        // T8：默认 FontConfig → gpui Font 携带 CJK 回退族（跨平台中文兜底）。
        let f = theme::font::FontConfig::system().to_gpui_font();
        assert_eq!(f.family, ".SystemUIFont");
        let fallbacks = f.fallbacks.expect("默认开启 CJK 回退");
        let list = fallbacks.fallback_list();
        assert!(list.iter().any(|s| s == "Noto Sans CJK SC"));
        assert!(list.iter().any(|s| s == "Microsoft YaHei"));
        assert!(list.iter().any(|s| s == "PingFang SC"));
        // 显式关闭 → 无回退列表，交给平台字体栈。
        let off = theme::font::FontConfig {
            cjk_fallback: false,
            ..Default::default()
        };
        assert!(off.to_gpui_font().fallbacks.is_none());
    }

    #[test]
    fn font_family_comes_from_theme_config() {
        // T7：库默认走系统字体（".SystemUIFont"），不绑定 Noto；
        // 旧常量 TAB_FONT_FAMILY/MESSAGE_FONT_FAMILY 仅 deprecated 兼容保留。
        // gallery 视觉基准用 DtkTheme::set_font 注入显式族名，度量/渲染同源。
        assert_eq!(
            theme::font::FontConfig::system().effective_family(),
            ".SystemUIFont"
        );
        let injected = theme::font::FontConfig {
            family: Some("Noto Sans CJK SC".into()),
            ..Default::default()
        };
        assert_eq!(injected.effective_family(), "Noto Sans CJK SC");
    }

    #[test]
    fn tabbar_width_oracle_anchors() {
        // oracle 实测（closable）："标签一" text 48 → 108；"Tab 2" 40 → 100；
        // "AB" 21 → 81；空 0 → 60；"一个比较长的标签名称" 160 → 220。
        assert_eq!(tab_width(48.0, true, false), 108.0);
        assert_eq!(tab_width(40.0, true, false), 100.0);
        assert_eq!(tab_width(21.0, true, false), 81.0);
        assert_eq!(tab_width(0.0, true, false), 60.0);
        assert_eq!(tab_width(160.0, true, false), 220.0);
        // 无 closable 宽度基数 50（实测 "A" 10 → 60）。
        assert_eq!(tab_width(10.0, false, false), 60.0);
        // 图标 +14+10（实测 closable "AB" 无图标 81 → 带图标 105）。
        assert_eq!(tab_width(21.0, true, true), 105.0);
    }

    #[test]
    fn tab_item_closable_defaults_true_and_builder_sets_false() {
        assert!(TabItem::new("a").closable);
        assert!(!TabItem::new("a").closable(false).closable);
        // 全局 closable 关闭时，per-tab 标志不能让关闭钮出现。
        assert!(!tab_close_visible(false, true, true));
        assert!(tab_close_visible(true, true, true));
    }

    #[test]
    fn tab_item_icon_size_and_inline_defaults() {
        let item = TabItem::new("a");
        assert_eq!(item.icon_size, None);
        assert!(!item.icon_inline);
        let item = item.icon_size(18.0).icon_inline(true);
        assert_eq!(item.icon_size, Some(18.0));
        assert!(item.icon_inline);
        // 负值钳到 0，避免布局出现负宽。
        assert_eq!(TabItem::new("a").icon_size(-4.0).icon_size, Some(0.0));
    }

    #[test]
    fn tab_width_with_icon_size_override() {
        // 默认 14：与 icon=true 完全一致（"AB" 21 → 105）。
        assert_eq!(
            tab_width_for_icon(SizeMode::Normal, 21.0, true, Some(TAB_ICON_SIZE)),
            105.0
        );
        // 18px 图标：增量 18+10 = 28 → 109；无图标不加增量。
        assert_eq!(
            tab_width_for_icon(SizeMode::Normal, 21.0, true, Some(18.0)),
            109.0
        );
        assert_eq!(tab_width_for_icon(SizeMode::Normal, 21.0, true, None), 81.0);
    }

    #[test]
    fn dfm_tab_insets_and_separators_follow_tabbar_cpp() {
        assert_eq!(dfm_tab_insets(0, false), (10.0, 2.0));
        assert_eq!(dfm_tab_insets(0, true), (2.0, 2.0));
        assert_eq!(dfm_tab_insets(2, false), (2.0, 2.0));
        // 末标签无分隔线；本标签或下一个被选中 / 悬停时也不画。
        assert!(dfm_separator_visible(0, 3, Some(2), None));
        assert!(!dfm_separator_visible(2, 3, Some(0), None));
        assert!(!dfm_separator_visible(1, 3, Some(2), None));
        assert!(!dfm_separator_visible(1, 3, Some(0), Some(2)));
        assert!(!dfm_separator_visible(0, 3, None, Some(0)));
    }

    #[test]
    fn dfm_tab_width_shares_the_bar_and_clamps() {
        assert_eq!(dfm_tab_width(300.0, 2, 90.0, 150.0), 150.0);
        assert_eq!(dfm_tab_width(200.0, 2, 90.0, 150.0), 100.0);
        assert_eq!(dfm_tab_width(100.0, 4, 90.0, 150.0), 90.0);
        assert_eq!(dfm_tab_width(120.0, 0, 90.0, 150.0), 90.0);
    }

    #[test]
    fn dfm_label_layout_follows_paint_tab_label() {
        // 等宽字体：每个字符（含「…」）10px。
        let mut measure = |text: &str| text.chars().count() as f64 * 10.0;
        // 未选中：视觉矩形内居中并右移 tabMargin/2 → 2 + (138 − 30) / 2 + 5 = 56。
        assert_eq!(
            dfm_label_layout("主目录", 2.0, 138.0, false, false, &mut measure),
            (56.0, "主目录".to_owned())
        );
        // 选中：标记占住左侧 10 → 2 + (138 − 30 − 10) / 2 + 10 = 61。
        assert_eq!(
            dfm_label_layout("主目录", 2.0, 138.0, true, false, &mut measure),
            (61.0, "主目录".to_owned())
        );
        // 居中位置落进标记区时不越过：不小于 视觉左缘 + 3 + 10。
        // 视觉宽 20：可用 5 只放得下「…」，居中位 12 被钳到 15。
        assert_eq!(
            dfm_label_layout("ab", 2.0, 20.0, true, false, &mut measure),
            (15.0, "…".to_owned())
        );
        // 右省略：可用宽 = floor(视觉宽) − 5 − 标记。
        let long = "a".repeat(20);
        assert_eq!(
            dfm_label_layout(&long, 2.0, 138.0, false, false, &mut measure).1,
            format!("{}…", "a".repeat(12))
        );
        assert_eq!(
            dfm_label_layout(&long, 2.0, 138.0, true, false, &mut measure).1,
            format!("{}…", "a".repeat(11))
        );
        // 悬停关闭钮出现后文字不得进入按钮区：按钮起点 = 2 + 138 − 4 − 20 = 116，
        // 居中后的文字 x = 6，可用 110 → 10 个字符 + 「…」。
        let (x, shown) = dfm_label_layout(&long, 2.0, 138.0, false, true, &mut measure);
        assert_eq!((x, shown), (6.0, format!("{}…", "a".repeat(10))));
    }

    #[test]
    fn elide_right_keeps_longest_prefix_that_fits_with_ellipsis() {
        let mut measure = |text: &str| text.chars().count() as f64 * 10.0;
        assert_eq!(elide_right("abc", 30.0, &mut measure), "abc");
        assert_eq!(elide_right("abcdef", 45.0, &mut measure), "abc…");
        // 连「…」都放不下：只返回「…」。
        assert_eq!(elide_right("abcdef", 5.0, &mut measure), "…");
        assert_eq!(elide_right("abcdef", 0.0, &mut measure), "…");
    }

    #[test]
    fn dfm_hover_and_separator_colors_follow_tabbar_cpp() {
        let near = |a: f32, expected: f32| assert!((a - expected).abs() < 1e-6, "{a} != {expected}");
        near(dfm_hover_bg(false).a, 20.0 / 255.0);
        near(dfm_hover_bg(true).a, 10.0 / 255.0);
        near(dfm_separator_color(false).a, 26.0 / 255.0);
        near(dfm_separator_color(true).a, 20.0 / 255.0);
    }

    #[test]
    fn tab_content_geometry_default_matches_dtk_oracle() {
        // 无图标：文本区 [8, 宽−7)，居中。
        let g = tab_content_geometry(100.0, 34.0, None, 40.0, false);
        assert_eq!(g.text_left, 8.0);
        assert_eq!(g.text_right, 7.0);
        assert!(g.text_centered);
        // 默认 14px 图标 @ (7,9)，文本区左移到 8+14+4 = 26。
        let g = tab_content_geometry(100.0, 34.0, Some(14.0), 40.0, false);
        assert_eq!((g.icon_left, g.icon_top, g.icon_size), (7.0, 9.0, 14.0));
        assert_eq!(g.text_left, 26.0);
        assert_eq!(g.text_right, 7.0);
        assert!(g.text_centered);
    }

    #[test]
    fn tab_content_geometry_inline_centers_group() {
        // 18px 图标 + 4 间距 + 40 文本 = 62 内容宽；100 宽标签 → 左右各 19。
        let g = tab_content_geometry(100.0, 34.0, Some(18.0), 40.0, true);
        assert_eq!(g.icon_left, 19.0);
        assert_eq!(g.icon_top, 7.0);
        assert_eq!(g.text_left, 19.0 + 18.0 + 4.0);
        assert_eq!(g.text_right, 19.0);
        assert!(!g.text_centered);
        // 文本过长：整体仍从 TAB_ICON_LEFT 开始，右侧留给省略号。
        let g = tab_content_geometry(100.0, 34.0, Some(18.0), 200.0, true);
        assert_eq!(g.icon_left, TAB_ICON_LEFT);
        assert_eq!(g.text_left, TAB_ICON_LEFT + 18.0 + TAB_ICON_LABEL_GAP);
        assert_eq!(g.text_right, TAB_ICON_LEFT);
    }

    #[test]
    fn tabbar_compact_metrics_from_t59_probe() {
        // T59 探针：`Tab 1`（advance 50）标签 100×36（普通）/ 96×28（紧凑）。
        assert_eq!(tab_width_for(SizeMode::Normal, 50.0, false, false), 100.0);
        assert_eq!(tab_width_for(SizeMode::Compact, 50.0, false, false), 96.0);
        // 绘制矩形：左右内缩 6、顶部 2+1、高 = 命中高 −2（34 / 26）。
        assert_eq!(
            tab_paint_rect_for(SizeMode::Normal, (0.0, 100.0)),
            (6.0, 3.0, 88.0, 34.0)
        );
        assert_eq!(
            tab_paint_rect_for(SizeMode::Compact, (0.0, 96.0)),
            (6.0, 3.0, 84.0, 26.0)
        );
        // 条高 40 / 32、命中高 36 / 28。
        assert_eq!(crate::sizemode::tab_bar_height(SizeMode::Normal), 40.0);
        assert_eq!(crate::sizemode::tab_bar_height(SizeMode::Compact), 32.0);
    }

    #[test]
    fn tabbar_height_override_drives_geometry() {
        // dde-file-manager 紧凑顶栏 24 高：TabBar::height(24) 时标签条、
        // 命中区与绘制矩形都按 24 条高计算（命中高 20，绘制高 18）。
        assert_eq!(
            tab_paint_rect_for_height(24.0, (0.0, 100.0)),
            (6.0, 3.0, 88.0, 18.0)
        );
        let mut state = TabBarState::new(vec![TabItem::new("a")]);
        state.bar_height_override = Some(24.0);
        assert_eq!(state.bar_height_for(SizeMode::Normal), 24.0);
        assert_eq!(state.hit_height_for(SizeMode::Normal), 20.0);
        assert_eq!(state.paint_rect_for(SizeMode::Normal, (0.0, 90.0)), (6.0, 3.0, 78.0, 18.0));
        // 无覆写时与尺寸模式默认一致。
        state.bar_height_override = None;
        assert_eq!(state.bar_height_for(SizeMode::Compact), 32.0);
        assert_eq!(state.hit_height_for(SizeMode::Compact), 28.0);
        // 拖出边界按条高 + 10 余量。
        assert!(!drag_out_of_bar_at_height(10.0, 33.0, 300.0, 24.0));
        assert!(drag_out_of_bar_at_height(10.0, 35.0, 300.0, 24.0));
    }

    #[test]
    fn overflow_scroll_reserves_button_inset() {
        // 600px 视口、800px 内容：两端各留 16px 滚动按钮，最大偏移 232。
        assert_eq!(TabBarState::viewport_inset(800.0, 600.0), 16.0);
        assert_eq!(TabBarState::max_scroll_offset(800.0, 600.0), 232.0);
        // 恰好放下 / 空内容：无内缩、无偏移。
        assert_eq!(TabBarState::viewport_inset(600.0, 600.0), 0.0);
        assert_eq!(TabBarState::max_scroll_offset(600.0, 600.0), 0.0);
        // 极窄标签条放不下两个按钮：不内缩，按普通裁剪。
        assert_eq!(TabBarState::viewport_inset(200.0, 20.0), 0.0);
        assert_eq!(TabBarState::max_scroll_offset(200.0, 20.0), 180.0);
    }

    #[test]
    fn tabbar_layout_hit_test() {
        let rects = layout_tab_rects(&[108.0, 100.0, 220.0]);
        assert_eq!(rects, vec![(0.0, 108.0), (108.0, 100.0), (208.0, 220.0)]);
        assert_eq!(tab_index_at(0.0, &rects), Some(0));
        assert_eq!(tab_index_at(107.9, &rects), Some(0));
        assert_eq!(tab_index_at(108.0, &rects), Some(1));
        assert_eq!(tab_index_at(207.9, &rects), Some(1));
        assert_eq!(tab_index_at(208.0, &rects), Some(2));
        assert_eq!(tab_index_at(500.0, &rects), None);
    }

    #[test]
    fn tabbar_paint_and_close_geometry() {
        // 命中矩形 (0,108) → 绘制 (6,3,96,34)；关闭槽 22，垂直居中，右缩 3。
        assert_eq!(tab_paint_rect((0.0, 108.0)), (6.0, 3.0, 96.0, 34.0));
        let close = tab_close_rect(tab_paint_rect((0.0, 108.0)));
        assert_eq!(close.2, 22.0);
        assert_eq!(close.3, 22.0);
        assert_eq!(close.0, 6.0 + 96.0 - 3.0 - 22.0);
        assert_eq!(close.1, 3.0 + (34.0 - 22.0) / 2.0);
    }

    #[test]
    fn tabbar_close_visibility() {
        // DTabBar::updateCloseButtonVisible：只有当前（选中）标签显示关闭钮，
        // hover 不算（T46 oracle 复核）。
        assert!(!tab_close_visible(false, true, true));
        assert!(tab_close_visible(true, true, false));
        assert!(!tab_close_visible(true, false, true));
        assert!(!tab_close_visible(true, false, false));
    }

    #[test]
    fn tabbar_insert_index_center_rule() {
        let rects = layout_tab_rects(&[100.0, 100.0]);
        // 左半 → 该下标；右半（> 中心）→ +1。
        assert_eq!(tab_insert_index(10.0, &rects), 0);
        assert_eq!(tab_insert_index(50.0, &rects), 0);
        assert_eq!(tab_insert_index(51.0, &rects), 1);
        assert_eq!(tab_insert_index(150.0, &rects), 1);
        assert_eq!(tab_insert_index(151.0, &rects), 2);
        // 超出两端。
        assert_eq!(tab_insert_index(500.0, &rects), 1);
        assert_eq!(tab_insert_index(-5.0, &rects), 0);
        assert_eq!(tab_insert_index(10.0, &[]), 0);
    }

    #[test]
    fn tabbar_move_semantics() {
        // from < insert：先移除再插入。
        assert_eq!(moved_tab_index(0, 2, 4), 1);
        assert_eq!(moved_tab_index(0, 4, 4), 3);
        assert_eq!(moved_tab_index(1, 1, 4), 1);
        assert_eq!(moved_tab_index(3, 0, 4), 0);
        assert_eq!(moved_tab_index(0, 0, 0), 0);

        // 预览顺序与重排结果一致。
        assert_eq!(drag_preview_order(4, 1, 3), vec![0, 2, 1, 3]);
        assert_eq!(drag_preview_order(4, 3, 0), vec![3, 0, 1, 2]);
        assert_eq!(drag_preview_order(3, 0, 3), vec![1, 2, 0]);

        // 选中项跟随原标签。
        assert_eq!(remap_index(1, 1, 3), 3);
        assert_eq!(remap_index(2, 1, 3), 1);
        assert_eq!(remap_index(3, 1, 3), 2);
        // from 3 → target 1：顺序 [0,3,1,2]，原 0→0、1→2、2→3。
        assert_eq!(remap_index(0, 3, 1), 0);
        assert_eq!(remap_index(1, 3, 1), 2);
        assert_eq!(remap_index(2, 3, 1), 3);
    }

    #[test]
    fn tabbar_selection_after_remove() {
        // SelectRightTab：删当前 → 右邻顶上来；空表归 0。
        assert_eq!(selected_after_remove(2, 2, 3), 2);
        assert_eq!(selected_after_remove(3, 3, 3), 2);
        assert_eq!(selected_after_remove(2, 0, 2), 1);
        assert_eq!(selected_after_remove(0, 1, 2), 0);
        assert_eq!(selected_after_remove(0, 0, 0), 0);
    }

    #[test]
    fn tabbar_flash_waveform() {
        // 3 圈 × 500ms：1→0、0→1、1→0（startTabFlash loopCount 3）。
        assert!((flash_opacity(0.0) - 1.0).abs() < 1e-6);
        assert!((flash_opacity(1.0 / 6.0) - 0.5).abs() < 1e-6);
        assert!(flash_opacity(1.0 / 3.0) < 1e-6);
        assert!((flash_opacity(0.5) - 0.5).abs() < 1e-6);
        assert!((flash_opacity(2.0 / 3.0) - 1.0).abs() < 1e-6);
        assert!(flash_opacity(1.0) < 1e-6);
    }

    #[test]
    fn tabbar_drag_out_detection() {
        // 条内（含上下 2px 命中余量与左右整条宽度）不算拖出。
        assert!(!drag_out_of_bar(10.0, 0.0, 300.0, SizeMode::Normal));
        assert!(!drag_out_of_bar(299.0, 36.0, 300.0, SizeMode::Normal));
        // 上下越界超过 10px 余量。
        assert!(!drag_out_of_bar(10.0, -9.0, 300.0, SizeMode::Normal));
        assert!(drag_out_of_bar(10.0, -11.0, 300.0, SizeMode::Normal));
        assert!(drag_out_of_bar(10.0, 51.0, 300.0, SizeMode::Normal));
        // 左右越界。
        assert!(!drag_out_of_bar(-9.0, 10.0, 300.0, SizeMode::Normal));
        assert!(drag_out_of_bar(-11.0, 10.0, 300.0, SizeMode::Normal));
        assert!(drag_out_of_bar(311.0, 10.0, 300.0, SizeMode::Normal));
        // 紧凑模式条高 32：y=43 已越界。
        assert!(drag_out_of_bar(10.0, 43.0, 300.0, SizeMode::Compact));
    }

    #[test]
    fn tabbar_drag_end_kinds() {
        assert_eq!(DragEnd::None, DragEnd::None);
        assert_ne!(DragEnd::Detach(1), DragEnd::Reorder(1, 1));
    }

    #[test]
    fn tabbar_state_flow() {
        let mut s = TabBarState::new(vec![TabItem::new("a"), TabItem::new("b")]);
        assert_eq!(s.current(), Some(0));
        assert!(s.select(1));
        assert!(!s.select(1));
        s.add_tab(TabItem::new("c"));
        s.move_tab(2, 0);
        assert_eq!(s.tabs[0].label.as_ref(), "c");
        // 选中项跟随原 "b"：c,a,b → 下标 2。
        assert_eq!(s.selected, 2);
        s.remove_tab(1);
        assert_eq!(s.tabs.len(), 2);
        assert_eq!(s.selected, 1);
        s.insert_tab(0, TabItem::new("d"));
        assert_eq!(s.selected, 2);
    }

    // -----------------------------------------------------------------------
    // T3：Fluent 九样式真值锚点
    // -----------------------------------------------------------------------

    fn rect(x: f64, w: f64, h: f64) -> IndicatorRect {
        IndicatorRect::new(x as f32, 0.0, w as f32, h as f32)
    }

    #[test]
    fn fluent_bar_heights_match_ct_tabbartab() {
        // 基础 32；Pivot = max(32, 6+24+5+3+4) = 42；Segmented_Slide/Fade = 42。
        assert_eq!(fluent_bar_height(TabBarStyle::Pill), 32.0);
        assert_eq!(fluent_bar_height(TabBarStyle::Capsule), 32.0);
        assert_eq!(fluent_bar_height(TabBarStyle::SegmentedWinUI3), 32.0);
        assert_eq!(fluent_bar_height(TabBarStyle::Navigation), 32.0);
        assert_eq!(fluent_bar_height(TabBarStyle::PivotGrow), 42.0);
        assert_eq!(fluent_bar_height(TabBarStyle::PivotSlide), 42.0);
        assert_eq!(fluent_bar_height(TabBarStyle::PivotStretch), 42.0);
        assert_eq!(fluent_bar_height(TabBarStyle::SegmentedSlide), 42.0);
        assert_eq!(fluent_bar_height(TabBarStyle::SegmentedFade), 42.0);
    }

    #[test]
    fn pill_and_segmented_tab_rect_truth() {
        // Pill：上下 2（高 28）；左右首/末 1、中间 2。
        assert_eq!(
            pill_tab_rect((0.0, 100.0), true, true),
            (1.0, 2.0, 98.0, 28.0)
        );
        assert_eq!(
            pill_tab_rect((100.0, 100.0), false, false),
            (102.0, 2.0, 96.0, 28.0)
        );
        assert_eq!(
            pill_tab_rect((0.0, 100.0), true, false),
            (1.0, 2.0, 97.0, 28.0)
        );
        assert_eq!(
            pill_tab_rect((0.0, 100.0), false, true),
            (2.0, 2.0, 97.0, 28.0)
        );
        // Segmented：上下 4（高 34）；左右首/末 4、中间 2。
        assert_eq!(
            segmented_tab_rect((0.0, 100.0), true, true),
            (4.0, 4.0, 92.0, 34.0)
        );
        assert_eq!(
            segmented_tab_rect((100.0, 100.0), false, false),
            (102.0, 4.0, 96.0, 34.0)
        );
        assert_eq!(
            segmented_tab_rect((0.0, 100.0), true, false),
            (4.0, 4.0, 94.0, 34.0)
        );
    }

    #[test]
    fn pivot_indicator_target_truth() {
        // 定长 min(24, 宽−2×内缩) 居中，贴底缘（高 3）。
        let t = pivot_indicator_target(rect(0.0, 100.0, 42.0), PIVOT_INDICATOR_MARGIN);
        assert_eq!((t.x, t.y, t.width, t.height), (38.0, 39.0, 24.0, 3.0));
        // 窄标签：目标宽被内缩钳住（Stretch 内缩 20）。
        let s = pivot_indicator_target(rect(0.0, 50.0, 42.0), PIVOT_STRETCH_INDICATOR_MARGIN);
        assert_eq!((s.x, s.width), (20.0, 10.0));
    }

    #[test]
    fn pivot_grow_centered_expansion() {
        let target = rect(38.0, 24.0, 42.0);
        let target = IndicatorRect::new(target.x, 39.0, target.width, 3.0);
        let mid = pivot_grow_rect(target, 0.5);
        assert_eq!((mid.x, mid.width), (44.0, 12.0));
        assert!(pivot_grow_rect(target, 0.0).is_empty());
        let end = pivot_grow_rect(target, 1.0);
        assert_eq!(end, target);
        // 越界钳制。
        assert_eq!(pivot_grow_rect(target, 2.0), target);
    }

    #[test]
    fn pivot_slide_fixed_width_center_lerp() {
        let from = IndicatorRect::new(0.0, 39.0, 24.0, 3.0);
        let to = IndicatorRect::new(100.0, 39.0, 30.0, 3.0);
        // 定宽 = min(fromW,toW) = 24；t=0/1 两端。
        let s0 = pivot_slide_rect(from, to, 0.0);
        assert_eq!((s0.x, s0.width), (0.0, 24.0));
        let s1 = pivot_slide_rect(from, to, 1.0);
        assert_eq!((s1.x, s1.width), (103.0, 24.0));
        // easeOutCubic 前快后慢：t=0.5 中心已过半。
        let sm = pivot_slide_rect(from, to, 0.5);
        assert!(sm.x > 51.5 && sm.x < 103.0);
    }

    #[test]
    fn easing_helpers_anchors() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_out_cubic(0.5), 0.875);
        assert_eq!(smooth_step(0.0), 0.0);
        assert_eq!(smooth_step(0.5), 0.5);
        assert_eq!(smooth_step(1.0), 1.0);
        assert!(ease_out_back(0.0).abs() < 1e-5);
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-5);
        // 过冲：中段 > 1（easeOutBack 微弹）。
        assert!(ease_out_back(0.7) > 1.0);
        // 相位延迟。
        assert_eq!(fluent_delayed_progress(0.3, 0.34), 0.0);
        assert!((fluent_delayed_progress(0.67, 0.34) - 0.5).abs() < 1e-5);
        assert_eq!(fluent_delayed_progress(1.0, 0.34), 1.0);
        assert_eq!(fluent_release_progress(0.3, 0.34), 0.0);
        assert!(fluent_release_progress(1.0, 0.34) > 0.0);
        assert_eq!(fluent_settle_progress(0.0, 0.04), 0.0);
    }

    #[test]
    fn pivot_stretch_phases() {
        let from = IndicatorRect::new(0.0, 39.0, 24.0, 3.0);
        let to = IndicatorRect::new(100.0, 39.0, 24.0, 3.0);
        // p=0：原位；p=1：精确落位。
        assert_eq!(pivot_stretch_rect(from, to, 0.0), from);
        assert_eq!(pivot_stretch_rect(from, to, 1.0), to);
        // 拉伸相位（p<0.66，向右移动）：左缘钉在起点，右缘朝起点 tab 外缘
        // （start_right + margin 20 → 44）拉伸。
        let mid = pivot_stretch_rect(from, to, 0.33);
        assert_eq!(mid.x, 0.0);
        assert!(mid.right() > from.right() && mid.right() <= 44.0);
        // p→0.66⁻：拉伸相位收尾，右缘满幅到起点 tab 外缘（p=0.66 恰好
        // 切入 settle 分支，与 Qt `p < 0.66` 边界语义一致）。
        let full = pivot_stretch_rect(from, to, 0.65);
        assert!((full.right() - 44.0).abs() < 0.02);
        // settle 相位（上游语义：拉伸条消失，在目标端以 retract 幅度回缩落位；
        // 右缘已到 endRight 并带 micro-bounce 过冲）。
        let settle = pivot_stretch_rect(from, to, 0.9);
        assert!(settle.x > 7.0 && settle.x < 100.0);
        assert!(settle.right() >= 123.9 && settle.right() <= 125.0);
        // 同位移动（< 0.5px）走 smoothStep 直插分支。
        let near = IndicatorRect::new(0.3, 39.0, 24.0, 3.0);
        let same = pivot_stretch_rect(from, near, 0.5);
        assert!(same.x > from.x && same.x < near.x);
    }

    #[test]
    fn winui3_and_navigation_indicator_truth() {
        let item = IndicatorRect::new(10.0, 0.0, 100.0, 32.0);
        // WinUI3：宽 16×t，居中；顶 = 底 − 3.5；按下压扁半宽。
        let half = winui3_indicator_rect(item, 0.5, 0.0);
        assert_eq!(
            (half.x, half.y, half.width, half.height),
            (56.0, 28.5, 8.0, 2.0)
        );
        let squished = winui3_indicator_rect(item, 1.0, 1.0);
        assert_eq!(squished.width, 8.0);
        let full = winui3_indicator_rect(item, 1.0, 0.0);
        assert_eq!((full.x, full.width), (52.0, 16.0));
        // Navigation：宽 3、上下内缩 8（h−16），从中心竖向生长。
        let nav = navigation_indicator_rect(IndicatorRect::new(0.0, 2.0, 120.0, 28.0), 0.5);
        assert_eq!((nav.x, nav.width), (0.0, 3.0));
        assert_eq!(nav.height, 6.0);
        assert_eq!(nav.y, 13.0); // 2 + 8 + (12 − 6)/2
        let nav_full = navigation_indicator_rect(IndicatorRect::new(0.0, 2.0, 120.0, 28.0), 1.0);
        assert_eq!((nav_full.y, nav_full.height), (10.0, 12.0));
    }

    #[test]
    fn navigation_item_rects_truth() {
        let items = navigation_item_rects(3, 140.0);
        // 首：0..30（顶 0 / 底让 2）；中：34..62（上下各让 2）；
        // 末：66..96（顶让 2 / 底 0）。
        assert_eq!((items[0].y, items[0].height), (0.0, 30.0));
        assert_eq!((items[1].y, items[1].height), (34.0, 28.0));
        assert_eq!((items[2].y, items[2].height), (66.0, 30.0));
        assert_eq!(f64::from(items[2].bottom()), 96.0); // 3 × 32
        assert!(items.iter().all(|r| r.width == 140.0));
        let empty = navigation_item_rects(0, 100.0);
        assert!(empty.is_empty());
    }

    #[test]
    fn rounded_polyline_corners_and_clamps() {
        // 共线直通：只有 MoveTo + LineTo。
        let straight = rounded_polyline(&[(0.0, 0.0), (10.0, 0.0), (20.0, 0.0)], 7.0);
        assert_eq!(straight.len(), 3);
        assert!(
            straight
                .iter()
                .all(|s| !matches!(s, PathSeg::CubicTo { .. }))
        );
        // L 角：直线到圆角起点，再一条 CubicTo 到圆角终点，尾点直连。
        let l = rounded_polyline(&[(0.0, 30.0), (0.0, 0.0), (30.0, 0.0)], 7.0);
        assert_eq!(l.len(), 4); // MoveTo, LineTo(0,23), CubicTo(→7,0), LineTo(30,0)
        assert_eq!(l[1], PathSeg::LineTo(0.0, 7.0));
        match l[2] {
            PathSeg::CubicTo { to, .. } => assert_eq!(to, (7.0, 0.0)),
            _ => panic!("应有圆角贝塞尔"),
        }
        // 半径钳到相邻段长一半：短段 4 → r = 2。
        let tight = rounded_polyline(&[(0.0, 10.0), (0.0, 0.0), (4.0, 0.0)], 7.0);
        match tight[2] {
            PathSeg::CubicTo { to, .. } => assert_eq!(to, (2.0, 0.0)),
            _ => panic!("应有圆角贝塞尔"),
        }
        // 少于 2 点：空。
        assert!(rounded_polyline(&[(0.0, 0.0)], 7.0).is_empty());
    }

    #[test]
    fn capsule_shape_points_truth() {
        // 选中盖形：底缘两端外扩 14。
        let pts = capsule_selected_points(100.0, 32.0);
        assert_eq!(pts.len(), 6);
        assert_eq!(pts[0], (-14.0, 32.0));
        assert_eq!(pts[5], (114.0, 32.0));
        assert_eq!(pts[2], (0.0, 0.0));
        // 悬停：矩形四角、无外扩。
        let hover = capsule_hover_points(100.0, 32.0);
        assert_eq!(
            hover,
            vec![(0.0, 32.0), (0.0, 0.0), (100.0, 0.0), (100.0, 32.0)]
        );
    }

    #[test]
    fn fluent_tab_colors_light_dark_anchors() {
        let light = fluent_tab_colors(false);
        let dark = fluent_tab_colors(true);
        // 选中底：浅 #CECECE / 深 #525254（不透明）。
        assert!((light.selected_bg.a - 1.0).abs() < 1e-6);
        assert!((dark.selected_bg.a - 1.0).abs() < 1e-6);
        // 悬停底：浅黑 7.06% / 深白 12%。
        assert!((light.hover_bg.a - 18.0 / 255.0).abs() < 0.01);
        assert!((dark.hover_bg.a - 12.0 / 100.0).abs() < 0.01);
        // 描边：浅黑 0x0F / 深白 0x12。
        assert!((light.stroke.a - 15.0 / 255.0).abs() < 0.01);
        assert!((dark.stroke.a - 18.0 / 255.0).abs() < 0.01);
    }

    #[test]
    fn tabbar_style_classification() {
        assert!(TabBarStyle::Pill.is_segmented() == false);
        for s in [
            TabBarStyle::SegmentedSlide,
            TabBarStyle::SegmentedFade,
            TabBarStyle::SegmentedWinUI3,
        ] {
            assert!(s.is_segmented());
            assert!(!s.is_pivot());
        }
        for s in [
            TabBarStyle::PivotGrow,
            TabBarStyle::PivotSlide,
            TabBarStyle::PivotStretch,
        ] {
            assert!(s.is_pivot());
            assert!(!s.is_segmented());
        }
        assert_eq!(TabBarStyle::ALL.len(), 9);
        // 默认档 = Dtk（不影响标题栏既有用法）。
        assert_eq!(TabBarStyle::default(), TabBarStyle::Dtk);
    }
}
