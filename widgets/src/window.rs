//! DTK 主窗口与标题栏（T25）——DTitlebar / DMainWindow 窗口壳。
//!
//! 真值来源：dtkwidget `dtitlebar.cpp` / `dmainwindow.cpp` / `dstyle.cpp` /
//! `dshadowline.cpp` + 本机 DTK 6.7 X11 oracle 逐像素实测（light/dark，
//! 窗口 2064×828 @1x）。
//!
//! - **DTitlebar**：高 50（紧凑 40，`DSizeModeHelper::element(40, 50)`；
//!   DConfig `titlebarHeight` 0<v≤100 时覆盖）。Base 底；左侧图标 32×32
//!   （`element(24, 32)`）：`leftLayout->insertSpacing(0,10)` → 图标原点
//!   (10, 9)、图标槽 42（T55 探针 leftArea 42×50）；可选侧边栏开合钮
//!   48×48 紧随其后（布局间距 5 → x=47..95，DCI `window_sidebar` 字形 14×12）。
//!   中央区按 `updateCenterArea`：整条标题栏居中、左右各留
//!   max(左区宽, 右区宽)；标题 16px / Text 70%。右侧按钮区每钮
//!   titlebarHeight×titlebarHeight（50×50）且右缘贴窗口：菜单 / 最小化 /
//!   最大化（最大化后画 `window_restore`）/ 关闭；全屏时插 `window_quit_full`。
//! - **窗口三键绘制**：字形是 DCI `window_*`（dtkwidget 内嵌 3x webp 图层，
//!   图层 role=Foreground → 按前景色着色；本模块把图层内嵌到
//!   `widgets/assets/window/*.webp`）。oracle 字形尺寸：菜单 12×11、
//!   最小化 12×1、最大化 12×9、恢复 13×11、关闭 10×10（均居中于 50 盒）。
//!   非 hover 时背景透明、字形 ButtonText（70% 前景）；hover/press 背景 =
//!   10% 前景色叠 Base（light 255→#E6E6E6、dark 40→#3D3D3D，T55 探针整 50×50
//!   矩形、无圆角）；press 时字形改画**不透明** Highlight（light #1F6EE7 /
//!   dark #024CCA）。字形 = 3x 图层经 Qt 平滑缩放（面积平均）到 50：菜单墨迹
//!   12×11、最小化 12×1、最大化 12×9、关闭 10×10（CPU 预缩放后 1:1 贴图）。
//! - **标题栏阴影**（DShadowLine）：20px 竖向渐变（SVG 只写 stop-opacity、无 fill
//!   → **黑色**渐变，峰值 .03 light / .10 dark，线性到 0；T55 探针首行 241@248 /
//!   33@37）；分隔线
//!   1px 10% 前景色（light #E5E5E5 / dark #3E3E3E，默认隐藏，collections 显式开启）。
//! - **DMainWindow 窗口壳**：运行时 `windowRadius()` 实测 **12**（`PM_TopLevelWindowRadius`
//!   的 18 只是 style metric，DXcb 实际取 12——T55 探针角部弧线拟合 + 属性值一致）、
//!   边框 1px（亮度反转色 alpha .08 → light 黑 8% / dark 白 8%，画在内容**之上**、
//!   不挤占客户区）、合成器阴影（本机 KWin 的窗口阴影：横向 ~40px / 顶 ~12px 衰减，
//!   用 BoxShadow radius 20 / offset (0,4) / normal α .35 / active α .6 近似，
//!   24px 透明边距是 DXcb 的 shadowRadius+offset 语义，边缘 24px 内逐像素标定）。
//!   最大化/全屏：圆角与阴影消失。
//!   窗口**装饰协议**由 [`crate::window_shape`] 在 X11 上声明（`_MOTIF_WM_HINTS`
//!   decorations=0 + `_DEEPIN_FORCE_DECORATE`/`_DEEPIN_NO_TITLEBAR`，对齐真实
//!   DTK 应用）："本窗口自带 client 装饰"，deepin-kwin 不补画服务端标题栏。
//!   四角视觉靠客户端 `rounded()` AA + 合成器 alpha 混合（不再用 XShape 掩膜，
//!   1-bit 掩膜会裁掉渐变尾）。
//! - **独立演示标题栏**（collections ExampTitlebar）：顶部圆角 **18**（字面量）、
//!   1px FrameBorder 画在内容之上、溢出按圆角裁切（关闭钮悬停底色被裁）。
//! - **全屏自动隐藏**（`setAutoHideOnFullscreen`）：全屏时标题栏高 0；
//!   鼠标 y<2 时恢复、y>标题栏高时收起（`eventFilter` 的 HoverMove 分支）。
//! - **QMenu（标题栏菜单）**：T54 按 chameleon `drawMenuItem` / PE_PanelMenu 源码
//!   与本机 QMenu 探针（`tools/probe/t54_menu.cpp`）重标定：面板 = Window 色
//!   **α0.3**（模糊底以不透明近似）、DXcb 1px 8% 边框、radius **12**；上下
//!   padding 8、项高 32、高亮块左右内缩 6/圆角 **6**；文本 16px **纯黑/纯白**
//!   （BrightText，非 70% Text），文本 x = 面板左缘 + 32（墨迹 33），
//!   行顶 = 项顶 + 3（`textRect y+3`，高 24）；hover 高亮 Highlight +
//!   HighlightedText；分隔线 2px（light 黑 10% / dark 白 5%，宽同高亮块）；
//!   子菜单箭头 icon 盒 9×11 位于项右缘 −16..−8、项顶 +10（SP_ArrowEnter =
//!   go-next 主题图标，墨迹 4×9 在盒内 x 3..6/y 0..8）；面板宽 =
//!   `max(162, 文本 + 60)`（子菜单项 +12，测量与绘制同字体）。
//!
//! 已知简化：标题栏拖拽走 `Window::start_window_move()`（`_NET_WM_MOVERESIZE`
//! 交给窗管），与 DXcb 的拖动行为一致；gpui 的 CursorStyle 没有四向移动箭头，
//! 悬停用 grab 手型提示可拖动。窗口阴影用
//! BoxShadow 近似合成器阴影（尾部长于 24px 边距的部分被裁掉）；侧边栏模糊底
//! （BehindWindowBlend）按无模糊合成器的回退色 #D2D2D2/#202020 平替（真实观感依赖
//! 壁纸与模糊支持）；菜单支持一级子菜单展开（悬停父项，右侧放得下向右 `>`、
//! 不够才向左 `<`，勾选项左侧画 ✓），更深层级不做。

use std::collections::HashMap;
use std::io::Cursor;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::{
    canvas, div, img, linear_color_stop, linear_gradient, point, px, AnyElement, App, BoxShadow,
    CursorStyle, ElementId, IntoElement, MouseButton, MouseMoveEvent, PathBuilder, Pixels,
    RenderImage, RenderOnce, SharedString, Window,
};
use image::ImageDecoder as _;
use theme::color::DtkColor;
use theme::font::DtkThemeFontExt;
use theme::palette::Palette;
use theme::state::SizeMode;
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};
use crate::buttons::child_id;
use crate::flags::{read_flag, remove_flag, set_flag};
use crate::tabbar::measure_text_width;

// ---------------------------------------------------------------------------
// 规格常量（dstyle.cpp / dtitlebar.cpp / dshadowline.cpp + oracle）
// ---------------------------------------------------------------------------

/// DTitlebar 高：普通模式（dtitlebar `element(40, 50)`）。
pub const TITLEBAR_HEIGHT: f64 = 50.0;
/// DTitlebar 高：紧凑模式。
pub const TITLEBAR_HEIGHT_COMPACT: f64 = 40.0;
/// 标题栏图标尺寸：普通模式（`DefaultIconHeight` = `element(24, 32)`）。
pub const TITLEBAR_ICON_SIZE: f64 = 32.0;
/// 标题栏图标尺寸：紧凑模式。
pub const TITLEBAR_ICON_SIZE_COMPACT: f64 = 24.0;
/// 图标左边距（`leftLayout->insertSpacing(0, 10)`；T55 探针：图标原点 = 标题栏左缘 +10）。
pub const TITLEBAR_ICON_OFFSET: f64 = 10.0;
/// 图标的布局槽宽（10 边距 + 32 图标；T55 探针左区 42×50）。
pub const TITLEBAR_ICON_SLOT: f64 = 42.0;
/// 左区相邻控件的布局间距（DTK `QBoxLayout` spacing 5；探针侧边栏钮 x=47 = 42+5）。
pub const TITLEBAR_LAYOUT_SPACING: f64 = 5.0;
/// ExampTitlebar 独立演示外框的顶部圆角（collections windowexample.cpp 字面量 18，
/// 与顶窗运行时圆角 12 不同——后者 T55 探针实测 `windowRadius()==12`）。
pub const TITLEBAR_FRAME_RADIUS: f64 = 18.0;
/// 侧边栏开合钮尺寸（`DefaultExpandButtonHeight` = 48）。
pub const TITLEBAR_SIDEBAR_BUTTON: f64 = 48.0;
/// 标题字号（应用默认字体，oracle 16px）。
pub const TITLEBAR_FONT_SIZE: f64 = 16.0;
/// 标题行高（16px 字体的 QLabel 行高 ≈ 24）。
pub const TITLEBAR_LINE_HEIGHT: f64 = 24.0;
/// 标题栏按钮 hover/press 叠层 alpha（`QColor(0,0,0,255*0.1)` / 白 10%）。
pub const WINDOW_BUTTON_OVERLAY_ALPHA: f64 = 0.10;
/// 顶窗圆角（**运行时** `DMainWindow::windowRadius()` 实测 12；`PM_TopLevelWindowRadius`
/// 的 18 只是 style metric，DXcb/合成器实际取 12——T55 探针 windowRadius() 与角部
/// 弧线拟合一致，推翻 T25 的 18）。
pub const WINDOW_RADIUS: f64 = 12.0;
/// 顶窗边框宽（DXcb borderWidth 默认 1）。
pub const WINDOW_BORDER_WIDTH: f64 = 1.0;
/// 顶窗边框 alpha（`DMainWindow::init` 亮度反转色 alpha .08）。
pub const WINDOW_BORDER_ALPHA: f64 = 0.08;
/// 客户端阴影模糊半径（DXcb 默认 shadowRadius 20）。
pub const WINDOW_SHADOW_RADIUS: f64 = 20.0;
/// 客户端阴影 y 偏移（DXcb 默认 shadowOffset (0, 4)）。
pub const WINDOW_SHADOW_OFFSET_Y: f64 = 4.0;
/// 客户端阴影 alpha（`SHADOW_COLOR_NORMAL` 35%；激活 60%）。
pub const WINDOW_SHADOW_ALPHA: f64 = 0.35;
/// 客户端阴影 alpha：窗口激活（`SHADOW_COLOR_ACTIVE`）。
pub const WINDOW_SHADOW_ALPHA_ACTIVE: f64 = 0.60;
/// 窗口阴影预留边距（shadowRadius + shadowOffset）。
pub const WINDOW_SHADOW_MARGIN: f64 = 24.0;
/// 标题栏分隔线 alpha（DStyle 10% 前景；oracle light 229 / dark 59）。
pub const TITLEBAR_SEPARATOR_ALPHA: f64 = 0.10;
/// 标题栏阴影高度（DShadowLine 的 20px 渐变贴图）。
pub const TITLEBAR_SHADOW_HEIGHT: f64 = 20.0;
/// 标题栏阴影峰值 alpha：light（DShadowLine 的 `titlebar_shadow_20px.svg`
/// 顶行 stop-opacity .03；T55 探针合成实测 50 行首行 241 = 248×(1−.03)）。
pub const TITLEBAR_SHADOW_ALPHA_LIGHT: f64 = 0.03;
/// 标题栏阴影峰值 alpha：dark（SVG .10；探针 37×.9=33）。
pub const TITLEBAR_SHADOW_ALPHA_DARK: f64 = 0.10;
/// 菜单面板圆角（DXcb 弹窗圆角；T54 实测边框弧线从 (41,29) 到 (29,41) → 12）。
pub const MENU_RADIUS: f64 = 12.0;
/// 菜单面板边框 alpha（T54 实测：light 230/252、dark 51/37 ≈ 8%）。
pub const MENU_BORDER_ALPHA: f64 = 0.08;
/// 菜单项高（oracle 高亮块 32）。
pub const MENU_ITEM_HEIGHT: f64 = 32.0;
/// 菜单面板上下 padding（oracle 首项 top − 面板内缘 = 8）。
pub const MENU_PADDING_Y: f64 = 8.0;
/// 菜单项左右内缩（oracle 高亮块距面板内缘 6）。
pub const MENU_ITEM_MARGIN_X: f64 = 6.0;
/// 菜单项高亮圆角（chameleon `drawRoundedRect(rect, 6, 6)`；T54 实测 r=6）。
pub const MENU_ITEM_RADIUS: f64 = 6.0;
/// 菜单项文本左边距（相对高亮块；Qt 文本 x = item 左缘 + realMargins(32)，
/// 高亮内缩 6 → 6 + 26 = 32，探测墨迹起点 x=33）。
pub const MENU_TEXT_INSET: f64 = 26.0;
/// 菜单项文本顶端偏移（chameleon `textRect y + Menu_ItemHTextMargin(3)`，
/// 高 24 的文本盒与 QFont height 24 等高 → 文本行顶 = item 顶 + 3）。
pub const MENU_TEXT_TOP: f64 = 3.0;
/// 菜单项箭头盒右边距（相对高亮块；Qt 箭头盒 = item 右缘 −17..−8）。
pub const MENU_TEXT_RIGHT: f64 = 2.0;
/// 菜单字号（应用默认字体，oracle 16px）。
pub const MENU_FONT_SIZE: f64 = 16.0;
/// 菜单项行高。
pub const MENU_LINE_HEIGHT: f64 = 24.0;
/// 菜单分隔线高度（oracle 2px）。
pub const MENU_SEPARATOR_HEIGHT: f64 = 2.0;
/// 菜单分隔线 alpha：light（chameleon `QColor(0,0,0,255*0.1)`）。
pub const MENU_SEPARATOR_ALPHA: f64 = 0.10;
/// 菜单分隔线 alpha：dark（chameleon `QColor(255,255,255,255*0.05)`；T54 实测 47/37）。
pub const MENU_SEPARATOR_ALPHA_DARK: f64 = 0.05;
/// 子菜单箭头 icon 盒宽（Qt `smallIconSize(16)` 宽、`2*smallIconSize/3` 高 → 9×11）。
pub const MENU_ARROW_WIDTH: f64 = 9.0;
/// 子菜单箭头 icon 盒高。
pub const MENU_ARROW_HEIGHT: f64 = 11.0;
/// 子菜单箭头盒顶端偏移（Qt rect = 项中线 ±5；项高 32、中线 15.5 → 盒顶 10，
/// 但 Qt 用整数 rect.center().y() = 15 → 盒 = +10..+20，图标墨迹占其顶部 9 行）。
pub const MENU_ARROW_TOP: f64 = 10.0;
/// 菜单面板底色 alpha（chameleon `PE_PanelMenu`：有窗口模糊时 window 色 α0.3）。
pub const MENU_PANEL_ALPHA: f64 = 0.30;
/// 菜单最小宽度（chameleon `CT_MenuItem` 的 `qMax(162, width)`）。
pub const MENU_MIN_WIDTH: f64 = 162.0;
/// 菜单宽度公式常数（**普通模式**）：PM_SmallIconSize(14) + 2*PM_FrameRadius(8)
/// + PM_FrameRadius(8) + (PM_SmallIconSize 14 + PM_FrameRadius 8) = 60
/// （T54 实测 128 文本 → 188 面板）。紧凑模式按 T59 探针取 52
/// （见 [`crate::sizemode::menu_width_extra`]）。
pub const MENU_WIDTH_PADDING: f64 = 60.0;
/// 子菜单项额外宽度（`2 * Menu_ArrowHMargin` = 12）。
pub const MENU_SUBMENU_EXTRA: f64 = 12.0;

// ---------------------------------------------------------------------------
// 纯函数：尺寸与几何
// ---------------------------------------------------------------------------

/// 标题栏高度（普通 50 / 紧凑 40）。
pub fn titlebar_height_for(mode: SizeMode) -> f64 {
    crate::sizemode::titlebar_height(mode)
}

/// DConfig `org.deepin.dtk.preference/titlebarHeight` 语义：
/// 0<v≤100 时取配置值，否则按尺寸模式回退。
pub fn titlebar_height_with_setting(mode: SizeMode, setting: Option<i32>) -> f64 {
    match setting {
        Some(v) if v > 0 && v <= 100 => v as f64,
        _ => titlebar_height_for(mode),
    }
}

/// 标题栏图标尺寸（普通 32 / 紧凑 24）。
pub fn titlebar_icon_size_for(mode: SizeMode) -> f64 {
    crate::sizemode::titlebar_icon_size(mode)
}

/// 窗口按钮边长 = 标题栏高（`updateTitleBarSize` 把 iconSize 设为 titlebarHeight×titlebarHeight，sizeHint 同值）。
pub fn window_button_size_for(mode: SizeMode) -> f64 {
    titlebar_height_for(mode)
}

/// 自定义行高下的按钮边长：不超过行高（dde-file-manager 把 DTitlebar
/// 压到 40 高，50 的按钮会溢出到下一行）。
pub fn window_button_size_for_height(mode: SizeMode, height: f64) -> f64 {
    window_button_size_for(mode).min(height)
}

/// 窗口圆角：最大化/全屏时为 0（DXcb 取消圆角），否则 [`WINDOW_RADIUS`]（12）。
pub fn window_radius_for(_mode: SizeMode, maximized: bool, fullscreen: bool) -> f64 {
    if maximized || fullscreen { 0.0 } else { WINDOW_RADIUS }
}

/// 顶窗当前生效圆角（实时值）：Linux 跟随系统 DTK/WindowRadius（与 XShape
/// 同源），其他平台用 [`WINDOW_RADIUS`]。标题栏自身顶部圆角与它同值，
/// 底色才不会在四角盖住窗口底的 AA 圆弧。
#[cfg(target_os = "linux")]
pub fn live_window_radius() -> f64 {
    crate::window_shape::current_window_radius()
}

#[cfg(not(target_os = "linux"))]
pub fn live_window_radius() -> f64 {
    WINDOW_RADIUS
}

/// 窗口壳几何：(圆角, 阴影边距, 是否画阴影)。
///
/// 最大化/全屏时圆角与阴影消失；最大化时保留边距以免模拟窗口跳变。
pub fn window_shell_metrics(radius: f64, maximized: bool, fullscreen: bool) -> (f64, f64, bool) {
    if fullscreen {
        (0.0, 0.0, false)
    } else if maximized {
        (0.0, WINDOW_SHADOW_MARGIN, false)
    } else {
        (radius, WINDOW_SHADOW_MARGIN, true)
    }
}

/// 窗口当前是否铺满显示区（最大化 / 全屏 / 窗管平铺）。
///
/// 顶窗在这些状态下画方角、无阴影。判定以**实际几何**为准：横向必须贴满
/// 显示区（浮动窗口不会占满整宽），纵向允许差一个任务栏/面板的高度（X11
/// 的 `visible_bounds` 就是整屏，最大化窗口比它矮一条面板）。这样窗管
/// 切换最大化/还原后即使 gpui 的 `is_maximized()` 状态位残留，浮动窗口也
/// 始终保留 12px 圆角；`WindowFrame::top_level` 与 `Titlebar::maximized`
/// 都走这里，所有基于 widgets 的应用自动生效。
pub fn window_is_screen_filled(window: &Window, cx: &App) -> bool {
    let Some(display) = window.display(cx) else {
        return window.is_maximized() || window.is_fullscreen();
    };
    let visible = display.visible_bounds();
    let bounds = window.bounds();
    fills_display(
        f64::from(bounds.size.width),
        f64::from(bounds.size.height),
        f64::from(visible.size.width),
        f64::from(visible.size.height),
    )
}

/// 纯几何判定：横向贴满显示区且纵向 ≥85%（容纳任务栏/面板的高度差）。
fn fills_display(width: f64, height: f64, visible_width: f64, visible_height: f64) -> bool {
    width >= visible_width - 2.0 && height >= visible_height * 0.85
}

/// `updateCenterArea`：中央区两侧内缩 = max(0, 对侧宽 − 本侧宽)，
/// 从而中央区始终居中于**整条**标题栏。
pub fn titlebar_center_insets(left_width: f64, right_width: f64) -> (f64, f64) {
    (
        (right_width - left_width).max(0.0),
        (left_width - right_width).max(0.0),
    )
}

/// 左区宽：图标槽（10 边距 + 32 图标 = 42）+ 侧边栏钮 48 + 自定义控件声明宽，
/// 控件之间按 DTK 布局间距 5 相加（T55 探针：图标 + 侧栏钮左区 = 95）。
pub fn titlebar_left_width(has_icon: bool, has_sidebar_toggle: bool, extra: f64) -> f64 {
    let mut w = if has_icon { TITLEBAR_ICON_SLOT } else { 0.0 };
    if has_sidebar_toggle {
        if w > 0.0 {
            w += TITLEBAR_LAYOUT_SPACING;
        }
        w += TITLEBAR_SIDEBAR_BUTTON;
    }
    if extra > 0.0 {
        if w > 0.0 {
            w += TITLEBAR_LAYOUT_SPACING;
        }
        w += extra;
    }
    w
}

/// 右区宽：按钮数 × 按钮边长 + 自定义控件声明宽之和。
pub fn titlebar_right_width(button_count: usize, button_size: f64, extra: f64) -> f64 {
    extra + button_count as f64 * button_size
}

/// 菜单面板高度 = 2 padding + 项数×32 + 分隔线数×2（T54 探针：9 项 + 2 线 → 308；
/// 边框画在客户区外，不占内容高度）。
pub fn menu_height_for(item_count: usize, separator_count: usize) -> f64 {
    2.0 * MENU_PADDING_Y
        + item_count as f64 * MENU_ITEM_HEIGHT
        + separator_count as f64 * MENU_SEPARATOR_HEIGHT
}

/// 菜单项行高与项高（按字号换算；16px 基准 → 24/32，14px → 20/28）。
pub fn menu_metrics_for_font(font_px: f64) -> (f64, f64) {
    if (font_px - MENU_FONT_SIZE).abs() < f64::EPSILON {
        (MENU_LINE_HEIGHT, MENU_ITEM_HEIGHT)
    } else {
        let line_height = (font_px * 2.0 - 8.0).max(font_px);
        (line_height, line_height + 8.0)
    }
}

/// 指定项高的菜单面板高度（字号覆写时的子菜单高度计算）。
pub fn menu_height_for_item_height(
    item_height: f64,
    item_count: usize,
    separator_count: usize,
) -> f64 {
    2.0 * MENU_PADDING_Y
        + item_count as f64 * item_height
        + separator_count as f64 * MENU_SEPARATOR_HEIGHT
}

/// 菜单面板宽度：`max(162, 文本宽 + 60)`（chameleon `CT_MenuItem`：
/// realMargins(30) + 文本 + frameRadius(8) + 右侧 22，再 `qMax(162, …)`）。
pub fn menu_width_for_text(text_width: f64) -> f64 {
    menu_width_for_text_for(SizeMode::Normal, text_width)
}

/// 尺寸模式版本的菜单宽度：`文本 + extra（紧凑 52 / 普通 60）`，下限 162。
///
/// T59 探针：同一项表 DMenu sizeHint 宽 188（普通）/ 180（紧凑），高不变。
pub fn menu_width_for_text_for(mode: SizeMode, text_width: f64) -> f64 {
    (text_width + crate::sizemode::menu_width_extra(mode)).max(MENU_MIN_WIDTH)
}

/// 菜单面板宽度（按项表）：普通项 `文本 + 60`、子菜单项再 `+12`，取最大，
/// 最后 `max(162)`。
pub fn menu_width_for_items<'a>(items: impl IntoIterator<Item = (&'a str, bool)>, text_width: impl FnMut(&str) -> f64) -> f64 {
    menu_width_for_items_for(SizeMode::Normal, items, text_width)
}

/// 尺寸模式版本的项表宽度（见 [`menu_width_for_text_for`]）。
pub fn menu_width_for_items_for<'a>(
    mode: SizeMode,
    items: impl IntoIterator<Item = (&'a str, bool)>,
    mut text_width: impl FnMut(&str) -> f64,
) -> f64 {
    let extra = crate::sizemode::menu_width_extra(mode);
    let mut max_width = MENU_MIN_WIDTH;
    for (text, submenu) in items {
        let w = text_width(text) + extra + if submenu { MENU_SUBMENU_EXTRA } else { 0.0 };
        max_width = max_width.max(w);
    }
    max_width
}

/// 子菜单展开方向：右侧空间足够时向右（返回 false），不够才向左（true）。
///
/// `panel_right` 是父面板右缘的窗口坐标；`None` 时退回调用方指定的
/// `fallback_left`（兼容未传 `anchor_x` 的调用方）。
pub fn submenu_opens_left(
    panel_right: Option<f32>,
    submenu_width: f32,
    window_width: f32,
    fallback_left: bool,
) -> bool {
    match panel_right {
        Some(right) => right + submenu_width > window_width,
        None => fallback_left,
    }
}

/// 菜单弹出位置：与菜单按钮左对齐，越界时收进窗口（Qt 按屏幕收）。
pub fn menu_rect(
    anchor_x: f64,
    anchor_y: f64,
    width: f64,
    height: f64,
    window_width: f64,
    window_height: f64,
) -> (f64, f64) {
    (
        anchor_x.clamp(0.0, (window_width - width).max(0.0)),
        anchor_y.clamp(0.0, (window_height - height).max(0.0)),
    )
}

// ---------------------------------------------------------------------------
// 纯函数：颜色
// ---------------------------------------------------------------------------

fn overlay(color: DtkColor, alpha: f64) -> DtkColor {
    DtkColor { a: alpha, ..color }
}

/// 10% 前景色叠层（light 黑 / dark 白）。
pub fn fg_overlay(p: &Palette, alpha: f64) -> DtkColor {
    let base = match p.color_type {
        theme::ColorType::Dark => DtkColor::from_rgba8(255, 255, 255, 255),
        _ => DtkColor::from_rgba8(0, 0, 0, 255),
    };
    overlay(base, alpha)
}

/// 顶窗边框色：亮度反转色 8%（light 黑 / dark 白）。
pub fn window_border_color(p: &Palette) -> DtkColor {
    fg_overlay(p, WINDOW_BORDER_ALPHA)
}

/// `DMainWindow::titlebarShadow`（DShadowLine）峰值 alpha。
pub fn titlebar_shadow_alpha(p: &Palette) -> f64 {
    match p.color_type {
        theme::ColorType::Dark => TITLEBAR_SHADOW_ALPHA_DARK,
        _ => TITLEBAR_SHADOW_ALPHA_LIGHT,
    }
}

/// 标题栏阴影色：`titlebar_shadow_20px.svg` 只有 `stop-opacity`、没有 fill，
/// SVG 默认填充为**黑色**——亮暗主题都是黑 → 透明（light 峰值 .03 / dark .10），
/// 暗色下不是白色叠层（T55 探针首行 33@37 = 37×.9）。
pub fn titlebar_shadow_color(p: &Palette) -> DtkColor {
    overlay(
        DtkColor::from_rgba8(0, 0, 0, 255),
        titlebar_shadow_alpha(p),
    )
}

/// 标题栏阴影渐变（上浓下淡）。
pub fn titlebar_shadow_gradient(p: &Palette) -> gpui_kit::Background {
    let peak = titlebar_shadow_color(p);
    // gpui 的角度语义：0° 指向顶部（首色标在底部），180° 才是上浓下淡。
    linear_gradient(
        180.0,
        linear_color_stop(peak.to_hsla(), 0.0),
        linear_color_stop(overlay(peak, 0.0).to_hsla(), 1.0),
    )
}

/// 侧边栏背景条（DTitlebar 的 sidebarBackgroundWidget 内 DBlurEffectWidget）。
///
/// 本机 `DWindowManagerHelper::hasBlurWindow()==false` → `DBlurEffectWidget` 回退
/// 纯色 **#D2D2D2 / #202020**（dblureffectwidget.cpp `getMaskColor`）；T55 探针
/// 标题栏条带实测 211 ≈ D2（有模糊时才是 AutoColor α0.898 叠壁纸，随壁纸变化）。
pub fn titlebar_sidebar_strip_color(p: &Palette) -> DtkColor {
    match p.color_type {
        theme::ColorType::Dark => DtkColor::from_rgba8(0x20, 0x20, 0x20, 255),
        _ => DtkColor::from_rgba8(0xD2, 0xD2, 0xD2, 255),
    }
}

/// 标题栏分隔线（DStyle 10% 前景）。
pub fn titlebar_separator_color(p: &Palette) -> DtkColor {
    fg_overlay(p, TITLEBAR_SEPARATOR_ALPHA)
}

/// 窗口按钮 hover/press 背景（10% 前景；未交互返回 None）。
pub fn window_button_background(p: &Palette, hovered: bool, pressed: bool) -> Option<DtkColor> {
    if hovered || pressed {
        Some(fg_overlay(p, WINDOW_BUTTON_OVERLAY_ALPHA))
    } else {
        None
    }
}

/// 窗口按钮字形色：press 时 Highlight（`PE_IconButtonIcon` 的 Sunken 分支）。
pub fn window_button_glyph_color(p: &Palette, pressed: bool) -> DtkColor {
    if pressed { p.highlight() } else { p.button_text() }
}

/// 菜单文本色：oracle 实测纯黑/纯白（QMenu 弹窗不用 70% Text）。
pub fn menu_text_color(p: &Palette) -> DtkColor {
    match p.color_type {
        theme::ColorType::Dark => DtkColor::from_rgba8(255, 255, 255, 255),
        _ => DtkColor::from_rgba8(0, 0, 0, 255),
    }
}

/// 菜单面板底色：Qt 是 `window α0.3` 叠在**窗口模糊底**上（chameleon
/// `PE_PanelMenu` / `MENU_PANEL_ALPHA`；本机探针：白底上合成 252、
/// 红底上 (252,74,74)）。gpui 元素不能模糊背后内容——α0.3 会让页面内容
/// 直接透出（观感偏「透明玻璃」），故用**不透明 Window 色**近似：
/// 均匀背景下与「α0.3 叠同色模糊底」同值，且与 T25 oracle 的观感一致。
pub fn menu_panel_color(p: &Palette) -> DtkColor {
    p.window()
}

/// 菜单边框色。
pub fn menu_border_color(p: &Palette) -> DtkColor {
    fg_overlay(p, MENU_BORDER_ALPHA)
}

/// 菜单分隔线色（light 黑 10% / dark 白 5%，chameleon drawMenuItemBackground）。
pub fn menu_separator_color(p: &Palette) -> DtkColor {
    let alpha = match p.color_type {
        theme::ColorType::Dark => MENU_SEPARATOR_ALPHA_DARK,
        _ => MENU_SEPARATOR_ALPHA,
    };
    fg_overlay(p, alpha)
}

/// 窗口客户端阴影。
pub fn window_box_shadow(active: bool) -> BoxShadow {
    let alpha = if active {
        WINDOW_SHADOW_ALPHA_ACTIVE
    } else {
        WINDOW_SHADOW_ALPHA
    };
    BoxShadow {
        color: DtkColor::rgba(0.0, 0.0, 0.0, alpha).to_hsla(),
        offset: point(px(0.), px(WINDOW_SHADOW_OFFSET_Y as f32)),
        blur_radius: px(WINDOW_SHADOW_RADIUS as f32),
        spread_radius: px(0.),
        inset: false,
    }
}

/// 菜单浮层阴影（低 alpha 大模糊，oracle 边缘 ≈5% 黑）。
pub fn menu_box_shadow() -> BoxShadow {
    BoxShadow {
        color: DtkColor::rgba(0.0, 0.0, 0.0, 0.10).to_hsla(),
        offset: point(px(0.), px(2.)),
        blur_radius: px(18.),
        spread_radius: px(0.),
        inset: false,
    }
}

// ---------------------------------------------------------------------------
// 窗口字形（DCI window_* 内嵌图层）
// ---------------------------------------------------------------------------

/// 标题栏/窗口按钮字形（本仓自绘 150×150 alpha mask；沿用 dtkwidget
/// bloom `window_*` 的语义名与墨迹尺寸，着色由调色板完成）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowGlyph {
    Close,
    Maximize,
    Minimize,
    Menu,
    Restore,
    QuitFull,
    Sidebar,
}

impl WindowGlyph {
    pub fn dci_name(self) -> &'static str {
        match self {
            Self::Close => "window_close",
            Self::Maximize => "window_maximize",
            Self::Minimize => "window_minimize",
            Self::Menu => "window_menu",
            Self::Restore => "window_restore",
            Self::QuitFull => "window_quit_full",
            Self::Sidebar => "window_sidebar",
        }
    }

    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Close => include_bytes!("../assets/window/window_close.webp"),
            Self::Maximize => include_bytes!("../assets/window/window_maximize.webp"),
            Self::Minimize => include_bytes!("../assets/window/window_minimize.webp"),
            Self::Menu => include_bytes!("../assets/window/window_menu.webp"),
            Self::Restore => include_bytes!("../assets/window/window_restore.webp"),
            Self::QuitFull => include_bytes!("../assets/window/window_quit_full.webp"),
            Self::Sidebar => include_bytes!("../assets/window/window_sidebar.webp"),
        }
    }

    /// 字形墨迹尺寸（oracle 50 盒内实测，1x px）。
    pub fn ink_size(self) -> (f64, f64) {
        match self {
            Self::Close => (10.0, 10.0),
            Self::Maximize => (12.0, 9.0),
            Self::Minimize => (12.0, 1.0),
            Self::Menu => (12.0, 11.0),
            Self::Restore => (13.0, 11.0),
            Self::QuitFull => (12.0, 12.0),
            Self::Sidebar => (14.0, 12.0),
        }
    }

    /// DCI 图层画布（3x，150×150）。
    pub const CANVAS: u32 = 150;
}

/// 解码内嵌字形图层（未着色，R 通道为黑、alpha 为蒙版）。
pub fn decode_glyph(glyph: WindowGlyph) -> Option<image::RgbaImage> {
    let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(glyph.bytes())).ok()?;
    let (w, h) = decoder.dimensions();
    let mut buf = vec![0u8; decoder.total_bytes() as usize];
    decoder.read_image(&mut buf).ok()?;
    image::RgbaImage::from_raw(w, h, buf)
}

/// SourceIn 着色：rgb 全部替换为前景色，alpha = 蒙版 × 前景 alpha
/// （等价 `DDciIconPrivate::paint` 的单层着色）。
pub fn tint_glyph(mut image: image::RgbaImage, color: DtkColor) -> image::RgbaImage {
    for px in image.pixels_mut() {
        let mask = px.0[3] as f64 / 255.0;
        px.0 = [
            (color.r * 255.0).round() as u8,
            (color.g * 255.0).round() as u8,
            (color.b * 255.0).round() as u8,
            (mask * color.a * 255.0).round() as u8,
        ];
    }
    image
}

/// 着色后的字形 GPUI 图像（按 (字形, 颜色) 全局缓存）。
pub fn glyph_image(glyph: WindowGlyph, color: DtkColor) -> Option<Arc<RenderImage>> {
    type Key = (WindowGlyph, u32, u32, u32, u32);
    static CACHE: OnceLock<Mutex<HashMap<Key, Arc<RenderImage>>>> = OnceLock::new();
    let key = (
        glyph,
        (color.r * 255.0).round() as u32,
        (color.g * 255.0).round() as u32,
        (color.b * 255.0).round() as u32,
        (color.a * 255.0).round() as u32,
    );
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return Some(hit);
    }
    let image = tint_glyph(decode_glyph(glyph)?, color);
    let render = Arc::new(RenderImage::new(vec![icons::render::to_gpui_frame(
        image::Frame::new(image),
    )]));
    if let Ok(mut m) = cache.lock() {
        m.insert(key, render.clone());
    }
    Some(render)
}

/// 面积平均（box）缩放。
///
/// Qt 的 `DDciIcon` 在 dpr=1 时会取 3x 图层再用
/// `QImage::scaled(..., Qt::SmoothTransformation)` 缩到 iconSize：整数倍降采样
/// 等价于**逐轴 box 平均**（T55 探针对比 golden：150→50 后字形 AA 边 166/195
/// 与 Qt 逐像素一致；GPU 双线性会得到 100/233，笔画偏细偏亮）。非整数倍时按
/// 源/目标像素重叠长度加权（Qt smooth 的近似）。
fn resize_area(img: &image::RgbaImage, tw: u32, th: u32) -> image::RgbaImage {
    let (sw, sh) = (img.width(), img.height());
    if sw == tw && sh == th {
        return img.clone();
    }
    let weights = |src: u32, dst: u32| -> Vec<Vec<(usize, f32)>> {
        let scale = src as f64 / dst as f64;
        (0..dst as usize)
            .map(|i| {
                let lo = i as f64 * scale;
                let hi = (i + 1) as f64 * scale;
                let mut ws = Vec::new();
                let mut sum = 0.0f64;
                let mut s = lo.floor() as usize;
                while s < src as usize && (s as f64) < hi {
                    let overlap = (hi.min(s as f64 + 1.0) - lo.max(s as f64)).max(0.0);
                    if overlap > 0.0 {
                        ws.push((s, overlap as f32));
                        sum += overlap;
                    }
                    s += 1;
                }
                if sum > 0.0 {
                    for (_, w) in ws.iter_mut() {
                        *w = (*w as f64 / sum) as f32;
                    }
                }
                ws
            })
            .collect()
    };
    let wx = weights(sw, tw);
    let wy = weights(sh, th);
    // 预乘累积（rgb 已由 SourceIn 统一为前景色，但仍按通用实现处理）
    let mut tmp = vec![[0.0f32; 4]; (tw * sh) as usize];
    for y in 0..sh as usize {
        for (dx, ws) in wx.iter().enumerate() {
            let mut acc = [0.0f32; 4];
            for &(sx, w) in ws {
                let p = img.get_pixel(sx as u32, y as u32).0;
                let a = p[3] as f32;
                acc[0] += p[0] as f32 * a * w;
                acc[1] += p[1] as f32 * a * w;
                acc[2] += p[2] as f32 * a * w;
                acc[3] += a * w;
            }
            tmp[y * tw as usize + dx] = acc;
        }
    }
    let mut out = image::RgbaImage::new(tw, th);
    for dy in 0..th as usize {
        for x in 0..tw as usize {
            let mut acc = [0.0f32; 4];
            for &(sy, w) in &wy[dy] {
                let p = tmp[sy * tw as usize + x];
                for k in 0..4 {
                    acc[k] += p[k] * w;
                }
            }
            let a = acc[3];
            let (r, g, b) = if a > 0.0 {
                ((acc[0] / a).round(), (acc[1] / a).round(), (acc[2] / a).round())
            } else {
                (0.0, 0.0, 0.0)
            };
            out.put_pixel(
                x as u32,
                dy as u32,
                image::Rgba([r as u8, g as u8, b as u8, a.round().clamp(0.0, 255.0) as u8]),
            );
        }
    }
    out
}

/// 着色 + 面积平均缩放到 `size`（Qt `DDciIcon::paint` 的 pixmapScale 语义），
/// 按 (字形, 颜色, 尺寸) 缓存。绘制时 1:1 贴图，避免 GPU 采样。
pub fn glyph_image_at(glyph: WindowGlyph, color: DtkColor, size: f64, dpr: f64) -> Option<Arc<RenderImage>> {
    type Key = (WindowGlyph, u32, u32, u32, u32, u32);
    static CACHE: OnceLock<Mutex<HashMap<Key, Arc<RenderImage>>>> = OnceLock::new();
    // Rasterize at physical resolution (logical size × device pixel ratio) so
    // HiDPI screens draw the glyph 1:1 instead of upscaling a low-res bitmap
    // (which made the close/menu/min/max icons look blurry).
    let px = (size * dpr.max(1.0)).round().max(1.0) as u32;
    let key = (
        glyph,
        (color.r * 255.0).round() as u32,
        (color.g * 255.0).round() as u32,
        (color.b * 255.0).round() as u32,
        (color.a * 255.0).round() as u32,
        px,
    );
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return Some(hit);
    }
    let tinted = tint_glyph(decode_glyph(glyph)?, color);
    let scaled = resize_area(&tinted, px, px);
    let render = Arc::new(RenderImage::new(vec![icons::render::to_gpui_frame(
        image::Frame::new(scaled),
    )]));
    if let Ok(mut m) = cache.lock() {
        m.insert(key, render.clone());
    }
    Some(render)
}

/// 字形元素：画在 `size`×`size` 的逻辑盒子里（CPU 按物理像素预缩放后 1:1 绘制）。
fn glyph_element(glyph: WindowGlyph, color: DtkColor, size: f64, dpr: f64) -> AnyElement {
    match glyph_image_at(glyph, color, size, dpr) {
        Some(image) => img(image)
            .w(px(size as f32))
            .h(px(size as f32))
            .into_any_element(),
        None => div().w(px(size as f32)).h(px(size as f32)).into_any_element(),
    }
}

// ---------------------------------------------------------------------------
// 标题栏按钮
// ---------------------------------------------------------------------------

/// 标题栏窗口按钮（顺序 = Qt buttonLayout 的添加顺序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowButton {
    Menu,
    Min,
    Max,
    /// 全屏时的退出全屏按钮（`DWindowQuitFullButton`，只在全屏显示）。
    QuitFull,
    Close,
}

impl WindowButton {
    fn glyph(self, maximized: bool) -> WindowGlyph {
        match self {
            Self::Menu => WindowGlyph::Menu,
            Self::Min => WindowGlyph::Minimize,
            Self::Max if maximized => WindowGlyph::Restore,
            Self::Max => WindowGlyph::Maximize,
            Self::QuitFull => WindowGlyph::QuitFull,
            Self::Close => WindowGlyph::Close,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Menu => "option",
            Self::Min => "min",
            Self::Max => "max",
            Self::QuitFull => "quit-full",
            Self::Close => "close",
        }
    }

    /// 可访问名 i18n 键；`Max` 在最大化态语义是「还原」。
    pub fn label_key(self, maximized: bool) -> &'static str {
        match self {
            Self::Menu => a11y::KEY_TITLEBAR_MENU,
            Self::Min => a11y::KEY_TITLEBAR_MINIMIZE,
            Self::Max if maximized => a11y::KEY_TITLEBAR_RESTORE,
            Self::Max => a11y::KEY_TITLEBAR_MAXIMIZE,
            Self::QuitFull => a11y::KEY_TITLEBAR_QUIT_FULL,
            Self::Close => a11y::KEY_TITLEBAR_CLOSE,
        }
    }

    /// 兼容期保留的固定中文标签；渲染路径改用 [`Self::label_key`] + i18n。
    #[deprecated(note = "use WindowButton::label_key with crate::i18n::t")]
    pub fn accessible_label(self) -> &'static str {
        match self {
            Self::Menu => "窗口菜单",
            Self::Min => "最小化",
            Self::Max => "最大化",
            Self::QuitFull => "退出全屏",
            Self::Close => "关闭",
        }
    }
}

/// 默认按钮序列：`default_window_buttons(true)` → 菜单/最小化/最大化/关闭；
/// `false` → 菜单/最小化/关闭（collections 的 disableFlags 用法）。
pub fn default_window_buttons(maximize: bool) -> Vec<WindowButton> {
    if maximize {
        vec![
            WindowButton::Menu,
            WindowButton::Min,
            WindowButton::Max,
            WindowButton::Close,
        ]
    } else {
        vec![WindowButton::Menu, WindowButton::Min, WindowButton::Close]
    }
}

/// 全屏时在 max 之后、close 之前插入 `QuitFull`（idempotent）。
pub fn with_quit_full(buttons: Vec<WindowButton>) -> Vec<WindowButton> {
    if buttons.contains(&WindowButton::QuitFull) {
        return buttons;
    }
    let mut out = buttons;
    let pos = out
        .iter()
        .position(|b| *b == WindowButton::Close)
        .unwrap_or(out.len());
    out.insert(pos, WindowButton::QuitFull);
    out
}

type Callback = Rc<dyn Fn(&mut Window, &mut App)>;

/// 单个窗口按钮：50×50 热区、hover/press 10% 前景叠层、press 字形 Highlight。
fn window_button_element(
    id: &ElementId,
    button: WindowButton,
    size: f64,
    maximized: bool,
    corner_tr: f64,
    callback: Option<Callback>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let p = cx.dtk_palette().clone();
    let dpr = f64::from(window.scale_factor());
    let bid = child_id(id, button.name());
    let hovered = read_flag(&bid, "hover", cx);
    // press 只在悬停时生效：标题栏因关闭窗口而消失时 mouse_up 收不到，
    // press 标志会残留（重开窗口后按钮显示为按下态）。
    let pressed = read_flag(&bid, "press", cx) && hovered;
    let bg = window_button_background(&p, hovered, pressed);
    let glyph_color = window_button_glyph_color(&p, pressed);
    let glyph = button.glyph(maximized);
    let a11y_id = a11y::id("titlebar", button.name());
    let a11y_label = a11y::label(button.label_key(maximized));

    let el = div()
        .id(bid.clone())
        .a11y_role(a11y::Role::Button)
        .a11y_id(a11y_id)
        .a11y_label(a11y_label)
        .flex()
        .items_center()
        .justify_center()
        .w(px(size as f32))
        .h(px(size as f32))
        .flex_shrink_0()
        .cursor_pointer()
        // 行末按钮贴窗口右上角：悬停底色补圆角（不圆会把方色块伸出窗口
        // AA 圆弧之外；XShape 掩膜已外扩不再代为裁切）。
        .when(corner_tr > 0.0, |d| d.rounded_tr(px(corner_tr as f32)))
        .when_some(bg, |d, c| d.bg(c.to_hsla()))
        .on_hover({
            let id = bid.clone();
            move |entered: &bool, window: &mut Window, cx: &mut App| {
                set_flag(&id, "hover", *entered, window, cx);
                // 悬停状态变化时清掉残留的按下态（见上方 pressed 注释）。
                set_flag(&id, "press", false, window, cx);
            }
        })
        .on_mouse_down(MouseButton::Left, {
            let id = bid.clone();
            move |_, window: &mut Window, cx: &mut App| {
                // 注意：这里不能 stop_propagation —— gpui-pre 的内部 click
                // 记账监听在本监听之后注册，被截断则 on_click 永不触发。
                // 只声明"按下已被本控件消费"，标题栏拖拽据此跳过（同
                // gpui-component TitleBar 的 default_prevented 约定）。
                window.prevent_default();
                set_flag(&id, "press", true, window, cx);
            }
        })
        .on_mouse_up(MouseButton::Left, {
            let id = bid.clone();
            move |_, window: &mut Window, cx: &mut App| {
                set_flag(&id, "press", false, window, cx);
            }
        })
        .when_some(callback, |d, cb| {
            let id = bid.clone();
            d.on_click(move |_, window, cx| {
                // click 监听先于 on_mouse_up 执行，且随后 stop_propagation，
                // 会跳过 mouse_up 清理 —— 必须在这里把按下态复位。
                set_flag(&id, "press", false, window, cx);
                cb(window, cx);
                cx.stop_propagation();
            })
        })
        .child(glyph_element(glyph, glyph_color, size, dpr));

    el.into_any_element()
}

// ---------------------------------------------------------------------------
// Titlebar
// ---------------------------------------------------------------------------

/// 标题栏可复用的「三」菜单按钮（Dock 面板菜单迁移用）。
///
/// 视觉/交互与内置 `WindowButton::Menu` 一致（50/40 热区、hover/press 10%
/// 前景叠层、press 字形 Highlight、DKT `window_menu` 字形与 a11y），但 id 与
/// 无障碍文案可由调用方指定，用于宿主标题栏为每个已吸附面板追加独立菜单入口。
#[derive(gpui_kit::IntoElement)]
pub struct TitlebarMenuButton {
    id: ElementId,
    label: SharedString,
    a11y_id: Option<SharedString>,
    size: Option<f64>,
    glyph: WindowGlyph,
    open: bool,
    on_click: Option<Callback>,
}

impl TitlebarMenuButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            a11y_id: None,
            size: None,
            glyph: WindowGlyph::Menu,
            open: false,
            on_click: None,
        }
    }

    /// 字形（缺省 `WindowGlyph::Menu`；客人区域关闭按钮用 `WindowGlyph::Close`）。
    pub fn glyph(mut self, glyph: WindowGlyph) -> Self {
        self.glyph = glyph;
        self
    }

    /// 显式按钮边长（缺省按当前尺寸模式的标题栏按钮尺寸）。
    pub fn size(mut self, size: f64) -> Self {
        self.size = Some(size);
        self
    }

    /// 菜单当前展开态（底色/字形高亮提示）。
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// 稳定 a11y id（缺省 `dtk.a11y.titlebar.extra-menu`）。
    pub fn a11y_id(mut self, id: impl Into<SharedString>) -> Self {
        self.a11y_id = Some(id.into());
        self
    }

    pub fn on_click(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(cb));
        self
    }
}

impl RenderOnce for TitlebarMenuButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let mode = cx.dtk_theme().size_mode();
        let size = self.size.unwrap_or_else(|| {
            window_button_size_for_height(mode, titlebar_height_for(mode))
        });
        let dpr = f64::from(window.scale_factor());
        let bid = self.id.clone();
        let hovered = read_flag(&bid, "hover", cx);
        // press 只在悬停时生效（同窗口按钮）；open 是持续展开态。
        let pressed = (read_flag(&bid, "press", cx) && hovered) || self.open;
        let bg = window_button_background(&p, hovered || self.open, pressed);
        let glyph_color = window_button_glyph_color(&p, pressed);
        let a11y_id = self
            .a11y_id
            .unwrap_or_else(|| a11y::id("titlebar", "extra-menu"));
        let label = self.label;
        let callback = self.on_click;
        let glyph = self.glyph;
        let hover_id = bid.clone();
        let down_id = bid.clone();
        let up_id = bid.clone();
        let click_id = bid.clone();

        div()
            .id(bid.clone())
            .a11y_role(a11y::Role::Button)
            .a11y_id(a11y_id)
            .a11y_label(label)
            .flex()
            .items_center()
            .justify_center()
            .w(px(size as f32))
            .h(px(size as f32))
            .flex_shrink_0()
            .cursor_pointer()
            .when_some(bg, |d, c| d.bg(c.to_hsla()))
            .on_hover(move |entered: &bool, window: &mut Window, cx: &mut App| {
                set_flag(&hover_id, "hover", *entered, window, cx);
                set_flag(&hover_id, "press", false, window, cx);
            })
            .on_mouse_down(MouseButton::Left, move |_, window: &mut Window, cx: &mut App| {
                window.prevent_default();
                set_flag(&down_id, "press", true, window, cx);
            })
            .on_mouse_up(MouseButton::Left, move |_, window: &mut Window, cx: &mut App| {
                set_flag(&up_id, "press", false, window, cx);
            })
            .when_some(callback, |d, cb| {
                d.on_click(move |_, window, cx| {
                    set_flag(&click_id, "press", false, window, cx);
                    cb(window, cx);
                    cx.stop_propagation();
                })
            })
            .child(glyph_element(glyph, glyph_color, size, dpr))
    }
}

/// 清除标题栏按钮组残留的 hover/press 状态。
///
/// 用于标题栏随窗口关闭而销毁的场景：mouse_up 收不到，按下态会留在键控表里，
/// 重建窗口后按钮显示为按下。调用方负责 `cx.notify()`。
pub fn reset_titlebar_button_flags(id: &ElementId, cx: &mut App) {
    // 标题栏自身的拖动就绪标记（见 Titlebar::render 的 drag-ready）。
    crate::flags::remove_flag(id, "drag-ready", cx);
    let mut ids = vec![child_id(id, "sidebar-toggle")];
    for button in [
        WindowButton::Menu,
        WindowButton::Min,
        WindowButton::Max,
        WindowButton::QuitFull,
        WindowButton::Close,
    ] {
        ids.push(child_id(id, button.name()));
    }
    for id in ids {
        for name in ["hover", "press"] {
            crate::flags::remove_flag(&id, name, cx);
        }
    }
}

/// DTitlebar：高 50，Base 底，左图标/右三键，中央标题或自定义控件。
#[derive(gpui_kit::IntoElement)]
pub struct Titlebar {
    id: ElementId,
    height: Option<f64>,
    icon: Option<AnyElement>,
    title: Option<SharedString>,
    center: Option<(f64, AnyElement)>,
    /// 中央控件铺满左右区之间的空间（`setCustomWidget` 的默认布局：控件
    /// 从图标之后开始、到右侧按钮之前结束），而不是按固定宽度居中。
    center_fill: bool,
    left: Vec<(f64, AnyElement)>,
    right: Vec<(f64, AnyElement)>,
    buttons: Vec<WindowButton>,
    maximized: bool,
    fullscreen: bool,
    sidebar_toggle: bool,
    on_sidebar_toggle: Option<Callback>,
    on_menu: Option<Callback>,
    on_drag_start: Option<Callback>,
    on_min: Option<Callback>,
    on_max: Option<Callback>,
    on_quit_full: Option<Callback>,
    on_close: Option<Callback>,
    on_double_click: Option<Callback>,
    separator_visible: bool,
    framed: bool,
    transparent: bool,
    /// 标题栏内容（左区/中央/右区）相对整条标题栏左右边缘的内缩；用于合并窗口
    /// 标题栏横向扩展覆盖多个区域，而控件仍锚定在本地区域。
    left_inset: f64,
    right_inset: f64,
    sidebar_strip: Option<f64>,
}

impl Titlebar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            height: None,
            icon: None,
            title: None,
            center: None,
            center_fill: false,
            left: Vec::new(),
            right: Vec::new(),
            buttons: default_window_buttons(true),
            maximized: false,
            fullscreen: false,
            sidebar_toggle: false,
            on_sidebar_toggle: None,
            on_menu: None,
            on_drag_start: None,
            on_min: None,
            on_max: None,
            on_quit_full: None,
            on_close: None,
            on_double_click: None,
            separator_visible: false,
            framed: false,
            transparent: false,
            left_inset: 0.0,
            right_inset: 0.0,
            sidebar_strip: None,
        }
    }

    /// 覆盖标题栏高度（缺省按尺寸模式 50/40）。
    pub fn height(mut self, height: f64) -> Self {
        self.height = Some(height);
        self
    }

    /// 左侧应用图标（32×32 元素）。
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// 中央标题（无自定义 center 控件时生效）。
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// `addWidget(w)`（无对齐）：中央自定义控件，`width` 用于中央区居中计算。
    pub fn center(mut self, width: f64, widget: impl IntoElement) -> Self {
        self.center = Some((width, widget.into_any_element()));
        self.center_fill = false;
        self
    }

    /// `setCustomWidget(w)`：中央自定义控件铺满左右区之间的整段空间。
    ///
    /// DTK 的 `DTitlebar::setCustomWidget` 把控件放进图标之后、窗口按钮之前
    /// 的中央区并让其随窗口伸缩（应用内标签条依赖这个行为：标签从左侧
    /// 图标后开始排列，而不是整条固定宽度居中）。
    pub fn center_fill(mut self, widget: impl IntoElement) -> Self {
        self.center = Some((0.0, widget.into_any_element()));
        self.center_fill = true;
        self
    }

    /// `addWidget(w, AlignLeft)`。
    pub fn left(mut self, width: f64, widget: impl IntoElement) -> Self {
        self.left.push((width, widget.into_any_element()));
        self
    }

    /// `addWidget(w, AlignRight)`。
    pub fn right(mut self, width: f64, widget: impl IntoElement) -> Self {
        self.right.push((width, widget.into_any_element()));
        self
    }

    /// 按钮序列（`default_window_buttons` 或自定义子集）。
    pub fn buttons(mut self, buttons: Vec<WindowButton>) -> Self {
        self.buttons = buttons;
        self
    }

    /// 最大化态（决定 Max 按钮画 `window_restore` 还是 `window_maximize`）。
    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    /// 全屏态（`quitFullButton` 的显示条件之一）。
    pub fn fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    /// 侧边栏开合钮（DCI window_sidebar，48×48；`setSidebarHelper`）。
    pub fn sidebar_toggle(mut self, toggle: bool) -> Self {
        self.sidebar_toggle = toggle;
        self
    }

    pub fn on_sidebar_toggle(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_sidebar_toggle = Some(Rc::new(cb));
        self
    }

    /// 菜单钮点击（`optionClicked` → `showMenu`）。
    pub fn on_menu(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_menu = Some(Rc::new(cb));
        self
    }

    /// 标题栏开始窗口拖动（调用 `Window::start_window_move` 前）回调。
    ///
    /// 供跨进程/同进程磁吸机制登记拖拽会话（`dock::DockWindow` 调用
    /// `DockController::begin_window_drag`）；普通标题栏使用不设置即无行为变化。
    pub fn on_drag_start(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_drag_start = Some(Rc::new(cb));
        self
    }

    /// 最小化钮（`_q_showMinimized`）。
    pub fn on_min(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_min = Some(Rc::new(cb));
        self
    }

    /// 最大化钮（`_q_toggleWindowState`）。
    pub fn on_max(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_max = Some(Rc::new(cb));
        self
    }

    /// 全屏退出钮（`DWindowQuitFullButton::clicked`）。
    pub fn on_quit_full(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_quit_full = Some(Rc::new(cb));
        self
    }

    /// 关闭钮（`_q_closeWindow`）。
    pub fn on_close(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(cb));
        self
    }

    /// 标题栏双击（`mouseDoubleClickEvent` → 最大化切换）。
    pub fn on_double_click(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_double_click = Some(Rc::new(cb));
        self
    }

    /// 底部分隔线（`setSeparatorVisible`）。
    pub fn separator_visible(mut self, visible: bool) -> Self {
        self.separator_visible = visible;
        self
    }

    /// 独立演示用外框：1px FrameBorder + 上圆角 18（collections 的
    /// ExampTitlebar 画法）。
    pub fn framed(mut self, framed: bool) -> Self {
        self.framed = framed;
        self
    }

    /// 透明底（`setBackgroundTransparent`）。
    pub fn transparent(mut self, transparent: bool) -> Self {
        self.transparent = transparent;
        self
    }

    /// 标题栏内容左右内缩（合并窗口横向扩展时，控件仍锚定本地区域）。
    pub fn content_insets(mut self, left: f64, right: f64) -> Self {
        self.left_inset = if left.is_finite() { left.max(0.0) } else { 0.0 };
        self.right_inset = if right.is_finite() { right.max(0.0) } else { 0.0 };
        self
    }

    /// 左侧侧边栏底条宽度（`sidebarBackgroundWidget`，Button 底色）。
    pub fn sidebar_strip(mut self, width: Option<f64>) -> Self {
        self.sidebar_strip = width;
        self
    }

    /// 左区宽度（供调用方计算布局/做测试）。
    pub fn left_width(&self) -> f64 {
        let extra: f64 = self.left.iter().map(|(w, _)| *w).sum();
        titlebar_left_width(self.icon.is_some(), self.sidebar_toggle, extra)
    }

    /// 右区宽度（含按钮区）。
    pub fn right_width(&self, size_mode: SizeMode) -> f64 {
        let extra: f64 = self.right.iter().map(|(w, _)| *w).sum();
        let height = self.height.unwrap_or_else(|| titlebar_height_for(size_mode));
        titlebar_right_width(
            self.buttons.len(),
            window_button_size_for_height(size_mode, height),
            extra,
        )
    }
}

impl RenderOnce for Titlebar {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let mode = cx.dtk_theme().size_mode();
        let height = self
            .height
            .unwrap_or_else(|| titlebar_height_for(mode));
        let left_inset = self.left_inset.max(0.0);
        let right_inset = self.right_inset.max(0.0);
        // 标题栏自身的顶部圆角（顶窗四角对齐）：与窗口 XShape 圆角同源同值。
        // 底色若不圆，会在四角盖住窗口底色的 AA 圆弧，露出方角。页内演示窗
        // （framed=ExampTitlebar 18）与最大化/全屏（radius 0）走原有路径。
        let bar_corner = if self.transparent || self.framed || self.maximized || self.fullscreen {
            0.0
        } else {
            live_window_radius()
        };
        let left_width = self.left_width();
        let right_width = self.right_width(mode);
        // 固定宽度居中时按对侧宽度内缩，保证中央区居中于整条标题栏；
        // 铺满模式直接从左右区边缘开始，不再做整条居中换算。
        let (inset_l, inset_r) = if self.center_fill {
            (0.0, 0.0)
        } else {
            titlebar_center_insets(left_width, right_width)
        };
        let id = self.id.clone();
        let separator = titlebar_separator_color(&p);
        let strip = self.sidebar_strip;

        // ---- 左区：图标槽（10 边距 + 32 图标）+ 侧边栏钮 + 自定义控件
        // 布局间距 5 来自 DTK QBoxLayout（T55 探针：图标 x=10..42、侧栏钮 x=47..95）。
        let mut left_area = div()
            .absolute()
            .left(px(left_inset as f32))
            .top(px(0.))
            .h_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(TITLEBAR_LAYOUT_SPACING as f32));
        if let Some(icon) = self.icon.take() {
            left_area = left_area.child(
                div()
                    .w(px(TITLEBAR_ICON_SLOT as f32))
                    .h_full()
                    .flex()
                    .items_center()
                    .pl(px(TITLEBAR_ICON_OFFSET as f32))
                    .child(icon),
            );
        }
        if self.sidebar_toggle {
            let sid = child_id(&id, "sidebar-toggle");
            let pressed = read_flag(&sid, "press", cx);
            let glyph_color = window_button_glyph_color(&p, pressed);
            let cb = self.on_sidebar_toggle.clone();
            left_area = left_area.child(
                div()
                    .id(sid.clone())
                    .a11y_role(a11y::Role::Button)
                    .a11y_id(a11y::id("titlebar", "sidebar-toggle"))
                    .a11y_label(a11y::label(a11y::KEY_TITLEBAR_SIDEBAR_TOGGLE))
                    .w(px(TITLEBAR_SIDEBAR_BUTTON as f32))
                    .h(px(TITLEBAR_SIDEBAR_BUTTON as f32))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_hover({
                        let id = sid.clone();
                        move |entered: &bool, window: &mut Window, cx: &mut App| {
                            set_flag(&id, "hover", *entered, window, cx);
                        }
                    })
                    .on_mouse_down(MouseButton::Left, {
                        let id = sid.clone();
                        move |_, window: &mut Window, cx: &mut App| {
                            // 见 window_button_element：消费按下，避免被当成
                            // 标题栏空白区而起拖动窗口。
                            window.prevent_default();
                            set_flag(&id, "press", true, window, cx);
                        }
                    })
                    .on_mouse_up(MouseButton::Left, {
                        let id = sid.clone();
                        move |_, window: &mut Window, cx: &mut App| {
                            set_flag(&id, "press", false, window, cx);
                        }
                    })
                    .when_some(cb, |d, cb| {
                        let id = sid.clone();
                        d.on_click(move |_, window, cx| {
                            // 同上：click 后 stop_propagation 会跳过 mouse_up。
                            set_flag(&id, "press", false, window, cx);
                            cb(window, cx);
                            cx.stop_propagation();
                        })
                    })
                    .child(glyph_element(
                        WindowGlyph::Sidebar,
                        glyph_color,
                        TITLEBAR_SIDEBAR_BUTTON,
                        f64::from(window.scale_factor()),
                    )),
            );
        }
        for (w, widget) in std::mem::take(&mut self.left) {
            // 声明的宽就是该控件的布局槽宽（Qt QWidget 只在自己的 rect 内绘制，
            // 溢出部分被裁掉）：QLabel 不换行、超出即截断（T55 bar2 字幕）。
            left_area = left_area.child(
                div()
                    .w(px(w as f32))
                    .h_full()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .child(widget),
            );
        }

        // ---- 中央区：绝对居中（两侧内缩 = 对侧宽 − 本侧宽）
        let center_area = div()
            .absolute()
            .left(px((left_inset + left_width + inset_l) as f32))
            .right(px((right_inset + right_width + inset_r) as f32))
            .top(px(0.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .child(match self.center.take() {
                Some((w, widget)) => {
                    let container = div().h_full().flex().items_center();
                    let container = if self.center_fill {
                        // 铺满：子控件撑满中央区，内部自行左对齐（标签条）。
                        container.w_full().min_w(px(0.)).child(widget)
                    } else {
                        container.w(px(w as f32)).justify_center().child(widget)
                    };
                    container.into_any_element()
                }
                None => div()
                    .text_size(px(TITLEBAR_FONT_SIZE as f32))
                    .line_height(px(TITLEBAR_LINE_HEIGHT as f32))
                    .text_color(p.text().to_hsla())
                    .child(self.title.clone().unwrap_or_default())
                    .into_any_element(),
            });

        // ---- 右区：自定义控件 + 按钮组（右缘贴齐）
        let button_size = window_button_size_for_height(mode, height);
        let mut right_area = div()
            .absolute()
            .right(px(right_inset as f32))
            .top(px(0.))
            .h_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_end();
        for (w, widget) in std::mem::take(&mut self.right) {
            right_area = right_area.child(
                div()
                    .w(px(w as f32))
                    .h_full()
                    .flex()
                    .items_center()
                    .child(widget),
            );
        }
        let mut buttons = self.buttons.clone();
        if self.fullscreen {
            // 全屏时在 max 之后、close 之前插 quitFull（DTitlebarPrivate::init）
            buttons = with_quit_full(buttons);
        } else {
            buttons.retain(|b| *b != WindowButton::QuitFull);
        }
        for (i, button) in buttons.iter().enumerate() {
            let cb = match button {
                WindowButton::Menu => self.on_menu.clone(),
                WindowButton::Min => self.on_min.clone(),
                WindowButton::Max => self.on_max.clone(),
                WindowButton::QuitFull => self.on_quit_full.clone(),
                WindowButton::Close => self.on_close.clone(),
            };
            // 只有行末（最贴窗口右上角）的按钮需要悬停底色圆角。
            let corner_tr = if i + 1 == buttons.len() { bar_corner } else { 0.0 };
            right_area = right_area.child(window_button_element(
                &id,
                *button,
                button_size,
                self.maximized,
                corner_tr,
                cb,
                window,
                cx,
            ));
        }

        // ---- 组装
        let double_cb = self.on_double_click.clone();
        let framed = self.framed;
        let frame_border = p.frame_border().to_hsla();
        let drag_id = id.clone();
        let drag_start_cb = self.on_drag_start.clone();
        let bar_a11y_id = a11y::id("titlebar", &id.to_string());
        let bar = div()
            .id(id.clone())
            .a11y_role(a11y::Role::TitleBar)
            .a11y_id(bar_a11y_id)
            .relative()
            .w_full()
            .h(px(height as f32))
            // 标题栏可拖动：抓取光标提示（gpui 的 CursorStyle 没有 Qt
            // SizeAllCursor 四向箭头，最近似的是 grab 手型）。
            .cursor(CursorStyle::OpenHand)
            // 拖动窗口（DTitlebar 的空白区行为）：按下记 drag-ready，第一次
            // 左键 move 时把移动交给窗管（`_NET_WM_MOVERESIZE`，拖动过程中
            // 光标跟手、松手收起都由窗管完成）。子控件在自己的 mouse_down
            // 里 prevent_default 消费按下（窗口三键 / 侧栏钮），双击标题栏
            // （click_count≥2，最大化/还原）也不进入拖动。
            .on_mouse_down(MouseButton::Left, {
                let id = drag_id.clone();
                move |event, window: &mut Window, cx: &mut App| {
                    if event.click_count == 1 && !window.default_prevented() {
                        set_flag(&id, "drag-ready", true, window, cx);
                    }
                }
            })
            .on_mouse_move({
                let id = drag_id.clone();
                let drag_start_cb = drag_start_cb.clone();
                move |event: &MouseMoveEvent, window: &mut Window, cx: &mut App| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        remove_flag(&id, "drag-ready", cx);
                        return;
                    }
                    if read_flag(&id, "drag-ready", cx) {
                        remove_flag(&id, "drag-ready", cx);
                        if let Some(cb) = &drag_start_cb {
                            cb(window, cx);
                        }
                        window.start_window_move();
                    }
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let id = drag_id.clone();
                move |_, _, cx: &mut App| remove_flag(&id, "drag-ready", cx)
            })
            .on_mouse_down_out({
                let id = drag_id.clone();
                move |_, _, cx: &mut App| remove_flag(&id, "drag-ready", cx)
            })
            // 标题栏与窗口同底色（Qt QWidget 默认 Window role）。用 Base 会
            // 变成输入框/选中标签的白色，和窗口、标签条的 Window 色分层。
            .when(!self.transparent, |d| d.bg(p.window().to_hsla()))
            .when(bar_corner > 0.0, |d| {
                d.rounded_tl(px(bar_corner as f32))
                    .rounded_tr(px(bar_corner as f32))
            })
            .when(framed, |d| {
                // collections ExampTitlebar：顶部圆角 18 + 1px FrameBorder 画在
                // **内容之上**（`rect().adjusted(0,0,-1,-1)` 不挤压布局），
                // 并按圆角裁掉关闭钮的悬停底色（DClipEffectWidget）。
                d.rounded_tl(px(TITLEBAR_FRAME_RADIUS as f32))
                    .rounded_tr(px(TITLEBAR_FRAME_RADIUS as f32))
                    .overflow_hidden()
            })
            .when_some(double_cb, |d, cb| {
                d.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    // 子控件（标签条等）已消费的按下不算标题栏双击。
                    if event.click_count >= 2 && !window.default_prevented() {
                        cb(window, cx);
                    }
                })
            })
            .when_some(strip, |d, width| {
                d.child(
                    div()
                        .absolute()
                        .left(px(left_inset as f32))
                        .top(px(0.))
                        .bottom(px(0.))
                        .w(px(width as f32))
                        .when(left_inset <= 0.01 && bar_corner > 0.0, |d| {
                            d.rounded_tl(px(bar_corner as f32))
                        })
                        .bg(titlebar_sidebar_strip_color(&p).to_hsla()),
                )
            })
            .child(left_area)
            .child(center_area)
            .child(right_area)
            .when(self.separator_visible, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px(if left_inset <= 0.01 {
                            strip.map(|w| w as f32).unwrap_or(0.)
                        } else {
                            0.
                        }))
                        .right(px(0.))
                        .bottom(px(0.))
                        .h(px(1.))
                        .bg(separator.to_hsla()),
                )
            })
            .when(framed, |d| {
                d.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let w = f64::from(bounds.size.width);
                            let h = f64::from(bounds.size.height);
                            let ox = f64::from(bounds.origin.x);
                            let oy = f64::from(bounds.origin.y);
                            let r = TITLEBAR_FRAME_RADIUS - 0.5;
                            let k = r * 0.552_284_8;
                            let (x0, y0, x1, y1) = (ox + 0.5, oy + 0.5, ox + w - 0.5, oy + h - 0.5);
                            let mut b = PathBuilder::stroke(px(1.));
                            b.move_to(point(px((x0 + r) as f32), px(y0 as f32)));
                            b.line_to(point(px((x1 - r) as f32), px(y0 as f32)));
                            b.cubic_bezier_to(
                                point(px((x1 - r + k) as f32), px(y0 as f32)),
                                point(px(x1 as f32), px((y0 + r - k) as f32)),
                                point(px(x1 as f32), px((y0 + r) as f32)),
                            );
                            b.line_to(point(px(x1 as f32), px(y1 as f32)));
                            b.line_to(point(px(x0 as f32), px(y1 as f32)));
                            b.line_to(point(px(x0 as f32), px((y0 + r) as f32)));
                            b.cubic_bezier_to(
                                point(px(x0 as f32), px((y0 + r - k) as f32)),
                                point(px((x0 + r - k) as f32), px(y0 as f32)),
                                point(px((x0 + r) as f32), px(y0 as f32)),
                            );
                            if let Ok(path) = b.build() {
                                window.paint_path(path, frame_border);
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
            });
        bar
    }
}

// ---------------------------------------------------------------------------
// 标题栏菜单
// ---------------------------------------------------------------------------

/// 菜单项（`QAction` 的可视子集：文本 / 分隔线 / 子菜单 / 勾选）。
#[derive(Clone)]
pub struct TitlebarMenuItem {
    label: SharedString,
    separator_before: bool,
    submenu: bool,
    disabled: bool,
    checked: bool,
    action: Option<usize>,
    children: Vec<TitlebarMenuItem>,
}

impl TitlebarMenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            separator_before: false,
            submenu: false,
            disabled: false,
            checked: false,
            action: None,
            children: Vec::new(),
        }
    }

    /// 本项之前画一条分隔线（`menu->addSeparator()`）。
    pub fn separator_before(mut self) -> Self {
        self.separator_before = true;
        self
    }

    /// 带子菜单箭头（`addMenu`）。`child` / `children` 会自动置位。
    pub fn submenu(mut self) -> Self {
        self.submenu = true;
        self
    }

    /// 二级菜单项（`addMenu` + `addAction`）：有子项即画箭头并支持悬停展开。
    pub fn child(mut self, item: TitlebarMenuItem) -> Self {
        self.children.push(item);
        self.submenu = true;
        self
    }

    pub fn children(mut self, items: impl IntoIterator<Item = TitlebarMenuItem>) -> Self {
        self.children.extend(items);
        self.submenu = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 勾选态（`QAction::setCheckable/setChecked`）：左侧指示槽画 ✓。
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// 回调 id（`TitlebarMenu::on_item` 收到的是它，而不是菜单位置下标）。
    /// 子菜单项的默认值是其**子菜单内**下标，与顶级下标会冲突，务必显式设置。
    pub fn action(mut self, action: usize) -> Self {
        self.action = Some(action);
        self
    }

    pub fn label(&self) -> &SharedString {
        &self.label
    }

    pub fn is_submenu(&self) -> bool {
        self.submenu
    }

    pub fn is_checked(&self) -> bool {
        self.checked
    }

    pub fn action_id(&self) -> Option<usize> {
        self.action
    }

    pub fn children_items(&self) -> &[TitlebarMenuItem] {
        &self.children
    }
}

/// 标题栏下拉菜单（QMenu 的 DTK 观感子集：文本项 + 分隔线 + 一级子菜单 + 勾选）。
///
/// 子菜单展开由调用方页面状态驱动：`on_hover_item` 收到当前悬停的顶级项，
/// 页面把它写进 `open_submenu` 再传回；调用方也可在 `on_item` 里收起。
/// 设置 `on_close_submenu` 后，指针离开父项与子菜单面板超过
/// [`MENU_SUBMENU_CLOSE_DELAY_MS`] 会自动回调（QMenu 的悬停收回行为）。
#[derive(gpui_kit::IntoElement)]
pub struct TitlebarMenu {
    id: ElementId,
    items: Vec<TitlebarMenuItem>,
    on_item: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
    on_hover_item: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
    on_hover_leaf: Option<Rc<dyn Fn(usize, bool, &mut Window, &mut App)>>,
    open_submenu: Option<usize>,
    submenu_left: bool,
    /// 面板在窗口中的左边（`QMenu::exec(pos)` 的 x）。设置后子菜单按右侧
    /// 剩余空间自动决定展开方向：右侧放得下用 `>` 向右，不够才用 `<` 向左。
    anchor_x: Option<Pixels>,
    /// 面板在窗口中的顶边（`QMenu::exec(pos)` 的 y）。子菜单按它做纵向
    /// 翻转：下方空间不足时上移，避免超出窗口被裁掉。
    anchor_y: Pixels,
    /// 面板内容的最大高度；超出时纵向滚动（QMenu 项过多时的滚动箭头语义）。
    max_height: Option<Pixels>,
    /// 字号覆写（None = 16px 基准；dde-file-manager 应用字体 14px 时
    /// 菜单项高/行高/文本位置随字号变化）。
    font_size: Option<f64>,
    on_close_submenu: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    on_hover_change: Option<Rc<dyn Fn(bool, &mut Window, &mut App)>>,
}

/// 子菜单自动收起的延迟：给指针从父项移入子菜单留出穿越时间。
pub const MENU_SUBMENU_CLOSE_DELAY_MS: u64 = 200;

impl TitlebarMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            on_item: None,
            on_hover_item: None,
            on_hover_leaf: None,
            open_submenu: None,
            submenu_left: false,
            anchor_x: None,
            anchor_y: px(0.),
            max_height: None,
            font_size: None,
            on_close_submenu: None,
            on_hover_change: None,
        }
    }

    pub fn item(mut self, item: TitlebarMenuItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = TitlebarMenuItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// 叶子项点击回调：参数是 `TitlebarMenuItem::action`，未设置时回退到位置下标。
    pub fn on_item(mut self, cb: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_item = Some(Rc::new(cb));
        self
    }

    /// 悬停进入某个顶级项（指针进入时回调一次；用于展开/收起子菜单）。
    pub fn on_hover_item(mut self, cb: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_hover_item = Some(Rc::new(cb));
        self
    }

    /// 悬停进入/离开叶子项（无子菜单的项）。
    ///
    /// QMenu 的 `hovered(QAction*)` 对所有可选动作都生效：主题菜单用它做
    /// 悬停预览（进入套用配色、离开还原）。子菜单面板里的叶子项同样回调，
    /// 参数是 `TitlebarMenuItem::action`。
    pub fn on_hover_leaf(
        mut self,
        cb: impl Fn(usize, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_hover_leaf = Some(Rc::new(cb));
        self
    }

    /// 当前展开的顶级子菜单下标（由调用方状态驱动，保证移入子菜单时不收起）。
    pub fn open_submenu(mut self, index: Option<usize>) -> Self {
        self.open_submenu = index;
        self
    }

    /// 强制子菜单统一向面板左侧展开；未调用 [`Self::anchor_x`] 时生效。
    ///
    /// 设置 `anchor_x` 后按右侧剩余空间逐项自动判定（右侧放得下向右 `>`，
    /// 放不下才向左 `<`），不再使用这个固定开关。
    pub fn submenu_left(mut self, left: bool) -> Self {
        self.submenu_left = left;
        self
    }

    /// 面板在窗口中的左边坐标；子菜单按它判断右侧是否有足够空间展开：
    /// 放得下用 `>` 向右，放不下才用 `<` 向左（QMenu 自动翻转语义）。
    pub fn anchor_x(mut self, x: Pixels) -> Self {
        self.anchor_x = Some(x);
        self
    }

    /// 面板在窗口中的顶边坐标；子菜单据此做纵向翻转（QMenu 语义）。
    pub fn anchor_y(mut self, y: Pixels) -> Self {
        self.anchor_y = y;
        self
    }

    /// 面板内容最大高度，超出时纵向滚动。
    pub fn max_height(mut self, height: Pixels) -> Self {
        self.max_height = Some(height);
        self
    }

    /// 覆写菜单字号。16px 基准下项高 32 / 行高 24；其他字号按
    /// `DTK DMenu` 实测比例换算（14px → 项高 28 / 行高 20）。
    pub fn font_size(mut self, size: f64) -> Self {
        self.font_size = Some(size.max(1.0));
        self
    }

    /// 指针离开父项/子菜单面板后的延迟收起回调（QMenu 的悬停收回行为）。
    ///
    /// 回调在延迟到点且父项、子菜单面板都不再悬停时触发一次；调用方在
    /// 回调里把 `open_submenu` 置空即可。不设置时子菜单只由调用方状态控制。
    pub fn on_close_submenu(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close_submenu = Some(Rc::new(cb));
        self
    }

    /// 面板本身的悬停变化（含 `entered` 状态）。子菜单面板即嵌套的
    /// `TitlebarMenu`，其根面板悬停用于判断指针是否仍在子菜单内。
    pub fn on_hover_change(mut self, cb: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_hover_change = Some(Rc::new(cb));
        self
    }

    pub fn separator_count(&self) -> usize {
        self.items.iter().filter(|i| i.separator_before).count()
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    /// 清理菜单（含一级子菜单）遗留的 hover 状态。
    ///
    /// 菜单关闭时元素被卸载、收不到 hover-exit，光标若停在某项上会把
    /// `hover` 标志留到下次打开。调用方在**打开菜单前**调用本函数。
    pub fn reset_hover_flags(id: &ElementId, items: &[TitlebarMenuItem], cx: &mut App) {
        // 面板自身的悬停（子菜单自动收起的判断依据）同样要清。
        remove_flag(id, "hover", cx);
        for (index, item) in items.iter().enumerate() {
            let iid = child_id(id, format!("item-{index}"));
            remove_flag(&iid, "hover", cx);
            if !item.children.is_empty() {
                let sub_id = child_id(id, format!("submenu-{index}"));
                Self::reset_hover_flags(&sub_id, &item.children, cx);
            }
        }
    }
}

/// 子菜单延迟收起：延迟到点后父项与子菜单面板都未悬停才回调。
///
/// 指针从父项移入子菜单时，同一帧内先收到父项 leave、再收到子菜单
/// enter；延迟窗口让这次穿越不被误判为"离开"。
fn schedule_submenu_close(
    row_id: ElementId,
    panel_id: ElementId,
    close: Rc<dyn Fn(&mut Window, &mut App)>,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(MENU_SUBMENU_CLOSE_DELAY_MS))
            .await;
        let _ = cx.update_window(handle, move |_, window, cx| {
            if read_flag(&row_id, "hover", cx) || read_flag(&panel_id, "hover", cx) {
                return;
            }
            close(window, cx);
        });
    })
    .detach();
}

impl RenderOnce for TitlebarMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let border = menu_border_color(&p);
        let separator = menu_separator_color(&p);
        let text = menu_text_color(&p);
        let highlight = p.highlight();
        let highlight_text = p.highlighted_text();
        let panel = menu_panel_color(&p);
        let _ = MENU_PANEL_ALPHA;
        let id = self.id.clone();
        let on_item = self.on_item.clone();
        let on_hover_item = self.on_hover_item.clone();
        let on_hover_leaf = self.on_hover_leaf.clone();
        let on_close_submenu = self.on_close_submenu.clone();
        let on_hover_change = self.on_hover_change.clone();
        let open_submenu = self.open_submenu;
        let submenu_left = self.submenu_left;
        let anchor_x = self.anchor_x;
        let anchor_y = self.anchor_y;
        let size_mode = cx.dtk_theme().size_mode();
        let font_px = self.font_size.unwrap_or(MENU_FONT_SIZE);
        // 16px 基准：项高 32 / 行高 24（oracle）。14px 应用字体时
        // DMenu 实测项高 28 / 行高 20（QFontMetrics.height 20 + 上下 4），
        // 两线性点给出 项高 = 2*font，行高 = 2*font - 8。
        let (line_height, item_height) = menu_metrics_for_font(font_px);
        let text_top = ((item_height - line_height) / 2.0 - 1.0).max(0.0);
        let arrow_top = ((item_height - 1.0) / 2.0 - 5.0).max(0.0);

        // chameleon `CT_MenuItem::sizeHint` 的宽度公式：面板宽按项表逐项
        // `文本 + extra`（普通 60 / 紧凑 52，子菜单 +12）取最大，再 `max(162)`。
        // 测量与绘制同字体（T7：字体族来自主题 FontConfig，系统字体时为
        // ".SystemUIFont"；gallery 注入 Noto 后与旧基线一致）。
        let font_family = cx.dtk_font().effective_family();
        let width = menu_width_for_items_for(
            size_mode,
            self.items.iter().map(|i| (i.label.as_ref(), i.submenu)),
            |t| measure_text_width(window, t, &font_family, font_px),
        );
        let window_w = window.bounds().size.width.as_f32();
        let window_h = window.bounds().size.height.as_f32();
        let panel_right = anchor_x.map(|x| x.as_f32() + width as f32);

        let mut column = div().flex().flex_col().py(px(MENU_PADDING_Y as f32));
        // 展开的子菜单面板独立于滚动容器（见文件末尾组装），避免被
        // `overflow_y_scrollbar` 的内容蒙版横向裁掉。
        let mut submenu_overlay: Option<AnyElement> = None;
        // 当前项在面板内的顶边（分隔线也占高）：子菜单纵向翻转要用。
        let mut row_top = MENU_PADDING_Y as f32;
        for (index, item) in self.items.into_iter().enumerate() {
            if item.separator_before {
                row_top += MENU_SEPARATOR_HEIGHT as f32;
                column = column.child(
                    div()
                        .mx(px(MENU_ITEM_MARGIN_X as f32))
                        .h(px(MENU_SEPARATOR_HEIGHT as f32))
                        .bg(separator.to_hsla()),
                );
            }
            let item_top = row_top;
            row_top += item_height as f32;
            let iid = child_id(&id, format!("item-{index}"));
            // 子菜单面板 id（嵌套 TitlebarMenu 的根 id）：父项与面板的
            // 悬停共同决定延迟收起是否生效。
            let sub_panel_id = child_id(&id, format!("submenu-{index}"));
            let has_children = !item.children.is_empty();
            let sub_width = if has_children {
                menu_width_for_items_for(
                    size_mode,
                    item.children
                        .iter()
                        .map(|child| (child.label.as_ref(), child.submenu)),
                    |t| measure_text_width(window, t, &font_family, font_px),
                )
            } else {
                0.0
            };
            // 右侧放得下就向右展开（箭头 `>`），不够才向左（`<`）。
            let submenu_to_left = submenu_opens_left(
                panel_right,
                sub_width as f32,
                window_w,
                submenu_left,
            );
            let open_here = open_submenu == Some(index) && has_children;
            let hovered = read_flag(&iid, "hover", cx) && !item.disabled;
            // 子菜单展开时父项保持高亮（QMenu 行为），否则移入子菜单会“熄灯”。
            let highlighted = hovered || open_here;
            let fg = if highlighted { highlight_text } else { text };
            let disabled = item.disabled;
            let action = item.action.unwrap_or(index);
            let submenu = item.submenu;
            let checked = item.checked;
            let label = item.label.clone();
            let children = item.children;

            let mut row = div()
                .id(iid.clone())
                .relative()
                .mx(px(MENU_ITEM_MARGIN_X as f32))
                .h(px(item_height as f32))
                .flex()
                .flex_row()
                .items_start()
                .rounded(px(MENU_ITEM_RADIUS as f32))
                .pl(px(MENU_TEXT_INSET as f32))
                .pr(px(MENU_TEXT_RIGHT as f32))
                .text_size(px(font_px as f32))
                .line_height(px(line_height as f32))
                .text_color(fg.to_hsla())
                .when(highlighted, |d| d.bg(highlight.to_hsla()))
                .when(disabled, |d| d.opacity(0.4).cursor_default())
                .when(!disabled, |d| {
                    d.cursor_pointer().on_hover({
                        let id = iid.clone();
                        let hover_cb = on_hover_item.clone();
                        let leaf_cb = on_hover_leaf.clone();
                        let close_cb = on_close_submenu.clone();
                        let panel_id = sub_panel_id.clone();
                        move |entered: &bool, window: &mut Window, cx: &mut App| {
                            set_flag(&id, "hover", *entered, window, cx);
                            if *entered {
                                // 悬停任意顶级项都要回调：叶子项也要让调用方
                                // 收起其他项已展开的子菜单（QMenu 行为）。
                                if let Some(cb) = &hover_cb {
                                    cb(index, window, cx);
                                }
                                if !has_children {
                                    if let Some(cb) = &leaf_cb {
                                        cb(action, true, window, cx);
                                    }
                                }
                            } else {
                                if has_children && open_here {
                                    // 指针离开展开的父项：延迟检查是否也该收起
                                    //（移入子菜单面板则保留）。
                                    if let Some(cb) = &close_cb {
                                        schedule_submenu_close(
                                            id.clone(),
                                            panel_id.clone(),
                                            cb.clone(),
                                            window,
                                            cx,
                                        );
                                    }
                                }
                                if !has_children {
                                    if let Some(cb) = &leaf_cb {
                                        cb(action, false, window, cx);
                                    }
                                }
                            }
                        }
                    })
                })
                .when(!disabled && has_children, |d| {
                    d.when_some(on_hover_item.clone(), |d, cb| {
                        d.on_click(move |_, window, cx| {
                            cb(index, window, cx);
                            cx.stop_propagation();
                        })
                    })
                })
                .when(!disabled && !has_children, |d| {
                    d.when_some(on_item.clone(), |d, cb| {
                        d.on_click(move |_, window, cx| {
                            cb(action, window, cx);
                            cx.stop_propagation();
                        })
                    })
                });

            // 勾选指示：Qt 把 indicator 画在文本左侧槽位（文本仍从 MENU_TEXT_INSET 起）。
            if checked {
                let check_fg = fg;
                row = row.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let ox = f64::from(bounds.origin.x);
                            let oy = f64::from(bounds.origin.y);
                            let at = |x: f64, y: f64| {
                                point(px((ox + x) as f32), px((oy + y) as f32))
                            };
                            let mut path = PathBuilder::stroke(px(1.6));
                            path.move_to(at(3.5, 8.0));
                            path.line_to(at(6.5, 11.0));
                            path.line_to(at(12.0, 4.5));
                            if let Ok(path) = path.build() {
                                window.paint_path(path, check_fg.to_hsla());
                            }
                        },
                    )
                    .absolute()
                    .left(px(((MENU_TEXT_INSET - 16.0) / 2.0) as f32))
                    .top(px(((item_height - 16.0) / 2.0) as f32))
                    .w(px(16.))
                    .h(px(16.)),
                );
            }

            row = row
                .child(
                    div()
                        .flex_1()
                        .mt(px(text_top as f32))
                        .child(label),
                )
                .when(submenu, |d| {
                    // Qt `drawMenuItem`：箭头 icon rect = 项右缘 −16..−8、
                    // 项中线 ±5（9×11），内容为 SP_ArrowEnter（go-next 主题
                    // 图标）→ 墨迹 4×9 位于盒内 x 3..6、y 0..8。gpui 用
                    // 1px 折线复刻该墨迹（盒顶 = item 顶 + 10，整数对齐）。
                    d.child(
                        div()
                            .w(px(MENU_ARROW_WIDTH as f32))
                            .h(px(MENU_ARROW_HEIGHT as f32))
                            .mt(px(arrow_top as f32))
                            .child(canvas(
                                |_, _, _| (),
                                move |bounds, _, window, _| {
                                    let ox = f64::from(bounds.origin.x);
                                    let oy = f64::from(bounds.origin.y);
                                    let at = |x: f64, y: f64| {
                                        point(px((ox + x) as f32), px((oy + y) as f32))
                                    };
                                    // 子菜单向左展开时箭头镜像为 <。
                                    let mx = |x: f64| if submenu_to_left { 9.0 - x } else { x };
                                    let mut path = PathBuilder::stroke(px(1.2));
                                    path.move_to(at(mx(3.8), 0.5));
                                    path.line_to(at(mx(6.2), 4.5));
                                    path.line_to(at(mx(3.8), 8.5));
                                    if let Ok(path) = path.build() {
                                        window.paint_path(path, fg.to_hsla());
                                    }
                                },
                            )),
                    )
                });

            // 一级子菜单：顶对齐父项；右侧空间够用则从面板右缘向右展开，
            // 不够才从面板左缘向左展开（QMenu 自动翻转语义）。面板挂在
            // 外层根节点上（与滚动列同级），避免被滚动容器的内容蒙版裁切。
            if open_here {
                let sub_x = if submenu_to_left {
                    -(sub_width as f32)
                } else {
                    width as f32
                };
                // 纵向翻转（QMenu 语义）：下方空间不足时子菜单上移，保证
                // 整个面板落在窗口内；顶边不低于 0。窗口较矮、整块放不下时
                // 用滚动兜底。
                let sub_height = menu_height_for_item_height(
                    item_height,
                    children.len(),
                    children.iter().filter(|item| item.separator_before).count(),
                ) as f32;
                let anchor = anchor_y.as_f32();
                let mut sub_top = anchor + item_top;
                if sub_top + sub_height > window_h {
                    sub_top = (window_h - sub_height).max(0.0);
                }
                let sub_offset = sub_top - anchor;
                let sub_max_height = (window_h - sub_top).max(0.0);
                let parent_cb = on_item.clone();
                let close_cb = on_close_submenu.clone();
                let leaf_cb = on_hover_leaf.clone();
                let panel_id = sub_panel_id.clone();
                let row_id = iid.clone();
                let mut sub_menu = TitlebarMenu::new(sub_panel_id.clone())
                    .items(children)
                    .open_submenu(None)
                    .submenu_left(submenu_to_left)
                    .font_size(font_px)
                    .anchor_y(px(sub_top))
                    .max_height(px(sub_max_height))
                    .on_item(move |sub_action, window, cx| {
                        if let Some(cb) = &parent_cb {
                            cb(sub_action, window, cx);
                        }
                    })
                    .on_hover_leaf(move |sub_action, entered, window, cx| {
                        if let Some(cb) = &leaf_cb {
                            cb(sub_action, entered, window, cx);
                        }
                    })
                    // 指针离开子菜单面板 → 延迟检查收起（父项
                    // 与面板都无人悬停时回调）。
                    .on_hover_change(move |entered, window, cx| {
                        if entered {
                            return;
                        }
                        if let Some(cb) = &close_cb {
                            schedule_submenu_close(
                                row_id.clone(),
                                panel_id.clone(),
                                cb.clone(),
                                window,
                                cx,
                            );
                        }
                    });
                if let Some(x) = anchor_x {
                    sub_menu = sub_menu.anchor_x(px(x.as_f32() + sub_x));
                }
                submenu_overlay = Some(
                    div()
                        .absolute()
                        .left(px(sub_x))
                        .top(px(sub_offset))
                        .w(px(sub_width as f32))
                        .h(px(sub_height))
                        .child(sub_menu)
                        .into_any_element(),
                );
            }

            column = column.child(row);
        }

        // 面板：chameleon PE_PanelMenu（window α0.3）+ DXcb 1px 8% 边框、radius 12。
        // 边框用 canvas 画在元素边界内 0.5px（div 的 border_1 会压缩内容 1px，
        // 而 QMenu 的边框画在客户区外，内容布局不受影响）。
        // 不裁切内容：子菜单要向右溢出面板边界。
        let border_color = border.to_hsla();
        let panel_hover = on_hover_change.clone();
        // 项过多时限制内容高度并纵向滚动（QMenu 的滚动箭头语义）；
        // 边框 canvas 画在面板边界上，跟着滚动容器一起裁切。
        let column = match self.max_height {
            Some(max_h) => div()
                .max_h(max_h)
                .overflow_y_scrollbar()
                .child(column)
                .into_any_element(),
            None => column.into_any_element(),
        };
        div()
            .id(id.clone())
            // 菜单是弹出层：必须对命中测试不透明，否则压在它下面的
            // 全窗口遮罩（点击空白关闭菜单）也会收到同一次按下，在真实鼠标
            // 的按下-抬起间隔里先把菜单关掉，菜单项的 click 就丢了。
            .occlude()
            .relative()
            .w(px(width as f32))
            .font_family(font_family)
            .rounded(px(MENU_RADIUS as f32))
            .bg(panel.to_hsla())
            .shadow(vec![menu_box_shadow()])
            // 面板悬停：子菜单自动收起时用来判断指针是否仍在面板内。
            .on_hover({
                let id = id.clone();
                move |entered: &bool, window: &mut Window, cx: &mut App| {
                    set_flag(&id, "hover", *entered, window, cx);
                    if let Some(cb) = &panel_hover {
                        cb(*entered, window, cx);
                    }
                }
            })
            .child(column)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let w = f64::from(bounds.size.width);
                        let h = f64::from(bounds.size.height);
                        let ox = f64::from(bounds.origin.x);
                        let oy = f64::from(bounds.origin.y);
                        let mut b = PathBuilder::stroke(px(1.));
                        crate::dialogs::rounded_rect_into(
                            &mut b,
                            px((ox + 0.5) as f32),
                            px((oy + 0.5) as f32),
                            px((w - 1.) as f32),
                            px((h - 1.) as f32),
                            px((MENU_RADIUS - 0.5) as f32),
                        );
                        if let Ok(path) = b.build() {
                            window.paint_path(path, border_color);
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .when_some(submenu_overlay, |this, overlay| this.child(overlay))
    }
}

// ---------------------------------------------------------------------------
// 窗口壳
// ---------------------------------------------------------------------------

/// DMainWindow 的窗口壳：12 圆角 + 1px 边框 + 客户端阴影边距。
///
/// 内容由调用方组装（标题栏 / 内容区 / 侧边栏）；本元素只负责窗口外层
/// 观感与圆角裁切。作为**真实顶窗**使用时调 [`WindowFrame::top_level`]，
/// 不预留客户端阴影边距（阴影由合成器绘制）。
#[derive(gpui_kit::IntoElement)]
pub struct WindowFrame {
    id: ElementId,
    /// `None` = 自动：顶窗取系统设置（XSettings `DTK/WindowRadius`，性能模式
    /// 下为 0），页内演示窗用 [`WINDOW_RADIUS`]。`.radius()` 可强制覆盖。
    radius: Option<f64>,
    maximized: bool,
    fullscreen: bool,
    shadow: bool,
    active: bool,
    margin: Option<f64>,
    /// 真实顶窗壳：最大化/全屏状态直接从 `Window` 判定（含窗管状态位
    /// 滞后时的几何兜底），调用方不必手动传状态。
    top_level: bool,
    child: AnyElement,
}

impl WindowFrame {
    pub fn new(id: impl Into<ElementId>, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            radius: None,
            maximized: false,
            fullscreen: false,
            shadow: true,
            active: true,
            margin: None,
            top_level: false,
            child: child.into_any_element(),
        }
    }

    /// 顶窗模式：不预留客户端阴影边距（顶窗阴影由合成器绘制），
    /// 圆角跟随系统设置，1px 边框保持 DTK 观感。
    pub fn top_level(mut self) -> Self {
        self.margin = Some(0.0);
        self.shadow = false;
        self.top_level = true;
        self
    }

    /// 强制圆角（不跟随系统设置；页内演示窗口用）。
    pub fn radius(mut self, radius: f64) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    pub fn fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    /// 关闭客户端阴影（`setShadowRadius(0)` 等价）。
    pub fn shadow(mut self, shadow: bool) -> Self {
        self.shadow = shadow;
        self
    }

    /// 激活态阴影（α .6 vs .35）。
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
}

impl RenderOnce for WindowFrame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        // 顶窗壳自己判定最大化/全屏（所有基于 widgets 的应用自动生效）；
        // 页内模拟窗口仍由调用方显式设置状态。
        let maximized =
            self.maximized || (self.top_level && window_is_screen_filled(window, cx));
        let fullscreen = self.fullscreen || (self.top_level && window.is_fullscreen());
        // 顶窗圆角跟随系统（Control Center 可调；性能模式/无合成器为 0），
        // 页内演示窗保持 DTK 顶窗默认值。
        #[cfg(target_os = "linux")]
        let base_radius = self.radius.unwrap_or_else(|| {
            if self.top_level {
                crate::window_shape::current_window_radius()
            } else {
                WINDOW_RADIUS
            }
        });
        #[cfg(not(target_os = "linux"))]
        let base_radius = self.radius.unwrap_or(WINDOW_RADIUS);
        let (radius, margin, shadow) = window_shell_metrics(base_radius, maximized, fullscreen);
        let margin = self.margin.unwrap_or(margin);
        let shadow = shadow && self.shadow;
        // 真实顶窗：声明"自带 client 装饰"（Motif hints + _DEEPIN_* 属性，
        // 对齐真实 DTK 应用），deepin-kwin 不补画服务端标题栏；同时跟踪几何
        // 变化。所有基于 widgets 的应用只要用 `WindowFrame::top_level()` 就
        // 自动生效；四角视觉由下方 `rounded` AA + 合成器混合承担。
        #[cfg(target_os = "linux")]
        if self.top_level {
            crate::window_shape::ensure_watcher(cx);
            if crate::window_shape::sync_window_radius(window, radius) {
                // 几何变化（最大化/还原/resize）后补一帧：新尺寸的完整帧
                // 一定上屏。
                crate::window_shape::schedule_settle_repaint(cx);
            }
        }
        let border = window_border_color(&p).to_hsla();
        div()
            .id(self.id)
            .size_full()
            .p(px(margin as f32))
            .child(
                div()
                    .relative()
                    .size_full()
                    .rounded(px(radius as f32))
                    .bg(p.window().to_hsla())
                    .when(shadow, |d| d.shadow(vec![window_box_shadow(self.active)]))
                    .overflow_hidden()
                    .child(self.child)
                    // 1px 边框画在内容**之上**（Qt/DXcb：borderWidth 1 覆盖窗口最外
                    // 一圈像素，不占客户区布局——T55 探针标题栏仍是整宽 700）。
                    .when(radius > 0.0, |d| {
                        d.child(
                            canvas(
                                |_, _, _| (),
                                move |bounds, _, window, _| {
                                    let w = f64::from(bounds.size.width);
                                    let h = f64::from(bounds.size.height);
                                    let ox = f64::from(bounds.origin.x);
                                    let oy = f64::from(bounds.origin.y);
                                    let mut b = PathBuilder::stroke(px(1.));
                                    crate::dialogs::rounded_rect_into(
                                        &mut b,
                                        px((ox + 0.5) as f32),
                                        px((oy + 0.5) as f32),
                                        px((w - 1.) as f32),
                                        px((h - 1.) as f32),
                                        px((radius - 0.5) as f32),
                                    );
                                    if let Ok(path) = b.build() {
                                        window.paint_path(path, border);
                                    }
                                },
                            )
                            .absolute()
                            .inset_0(),
                        )
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use theme::palette::standard_palette;
    use theme::ColorType;

    fn light() -> Palette {
        standard_palette(ColorType::Light)
    }

    fn dark() -> Palette {
        standard_palette(ColorType::Dark)
    }

    #[test]
    fn titlebar_height_follows_size_mode() {
        assert_eq!(titlebar_height_for(SizeMode::Normal), 50.0);
        assert_eq!(titlebar_height_for(SizeMode::Compact), 40.0);
    }

    #[test]
    fn center_fill_spans_between_left_and_right_areas() {
        // setCustomWidget 语义：不按固定宽度居中，由渲染期铺满左右区。
        let bar = Titlebar::new("fill").center_fill(div());
        assert!(bar.center_fill);
        assert_eq!(bar.center.as_ref().map(|(w, _)| *w), Some(0.0));
        // 显式 center(width) 仍回到固定宽度居中模式。
        let bar = bar.center(600.0, div());
        assert!(!bar.center_fill);
        assert_eq!(bar.center.as_ref().map(|(w, _)| *w), Some(600.0));
    }

    /// T2 契约：三键都有双语文案键，最大化态 Max 语义 = 还原。
    #[test]
    fn window_button_a11y_label_keys() {
        for button in [
            WindowButton::Menu,
            WindowButton::Min,
            WindowButton::Max,
            WindowButton::QuitFull,
            WindowButton::Close,
        ] {
            for maximized in [false, true] {
                let key = button.label_key(maximized);
                assert!(crate::a11y::LABEL_KEYS.contains(&key), "未登记的 a11y 键 {key}");
                assert_ne!(crate::i18n::t(key), key, "缺少翻译: {key}");
            }
        }
        assert_eq!(
            WindowButton::Max.label_key(true),
            crate::a11y::KEY_TITLEBAR_RESTORE
        );
        assert_eq!(
            WindowButton::Max.label_key(false),
            crate::a11y::KEY_TITLEBAR_MAXIMIZE
        );
    }

    #[test]
    fn titlebar_height_setting_clamps_to_1_100() {
        assert_eq!(titlebar_height_with_setting(SizeMode::Normal, Some(60)), 60.0);
        assert_eq!(titlebar_height_with_setting(SizeMode::Normal, Some(40)), 40.0);
        assert_eq!(titlebar_height_with_setting(SizeMode::Normal, Some(0)), 50.0);
        assert_eq!(titlebar_height_with_setting(SizeMode::Normal, Some(101)), 50.0);
        assert_eq!(titlebar_height_with_setting(SizeMode::Normal, Some(-3)), 50.0);
        assert_eq!(titlebar_height_with_setting(SizeMode::Compact, None), 40.0);
    }

    #[test]
    fn window_buttons_are_titlebar_square() {
        assert_eq!(window_button_size_for(SizeMode::Normal), 50.0);
        assert_eq!(window_button_size_for(SizeMode::Compact), 40.0);
        // 右区宽 = 4 × 50（collections oracle：close 中心 2038.5，窗口宽 2064）
        assert_eq!(titlebar_right_width(4, 50.0, 0.0), 200.0);
    }

    #[test]
    fn window_radius_vanishes_when_maximized_or_fullscreen() {
        assert_eq!(window_radius_for(SizeMode::Normal, false, false), 12.0);
        assert_eq!(window_radius_for(SizeMode::Compact, false, false), 12.0);
        assert_eq!(window_radius_for(SizeMode::Normal, true, false), 0.0);
        assert_eq!(window_radius_for(SizeMode::Normal, false, true), 0.0);
    }

    #[test]
    fn shell_metrics_keep_margin_when_maximized() {
        assert_eq!(
            window_shell_metrics(WINDOW_RADIUS, false, false),
            (12.0, 24.0, true)
        );
        assert_eq!(
            window_shell_metrics(WINDOW_RADIUS, true, false),
            (0.0, 24.0, false)
        );
        assert_eq!(window_shell_metrics(WINDOW_RADIUS, false, true), (0.0, 0.0, false));
    }

    #[test]
    fn top_level_frame_drops_client_shadow_margin() {
        // 默认（演示用窗口壳）保留 24px 阴影边距。
        let framed = WindowFrame::new("framed", div());
        assert_eq!(framed.margin, None);
        assert!(framed.shadow);
        // 顶窗模式：边距 0、关闭客户端阴影（阴影交给合成器）。
        let top = WindowFrame::new("top", div()).top_level();
        assert_eq!(top.margin, Some(0.0));
        assert!(!top.shadow);
        // 最大化/全屏仍按 shell metrics 收圆角（top_level 只覆盖 margin）。
        assert_eq!(
            window_shell_metrics(WINDOW_RADIUS, true, false).0,
            0.0
        );
    }

    #[test]
    fn screen_fill_detection_covers_maximize_and_fullscreen() {
        // 3840×2160 显示器（1.5× 缩放时窗口逻辑 1000×760 → 物理 1500×1140）。
        let (dw, dh) = (3840.0, 2160.0);
        // 浮动窗口：远小于显示区。
        assert!(!fills_display(1500.0, 1140.0, dw, dh));
        // 最大化：X11 最大化后高度扣掉任务栏（2075），横向贴满视为铺满。
        assert!(fills_display(dw, 2075.0, dw, dh));
        // 全屏：完全等于显示区。
        assert!(fills_display(dw, dh, dw, dh));
        // 左右半屏平铺：高度够但横向不贴满。
        assert!(!fills_display(dw / 2.0, 2075.0, dw, dh));
        // 横向容差 2px：仅 1px 误差仍算铺满，超过 2px 不算。
        assert!(fills_display(dw - 1.0, 2075.0, dw, dh));
        assert!(!fills_display(dw - 3.0, 2075.0, dw, dh));
    }

    #[test]
    fn center_insets_center_on_whole_titlebar() {
        // T55 探针：左区 95（图标槽 42 + 间距 5 + 侧栏钮 48）、右区 200 →
        // 中央区左缩 105，标题区 200..500（QT 标题墨迹 257..442）
        assert_eq!(titlebar_center_insets(95.0, 200.0), (105.0, 0.0));
        assert_eq!(titlebar_center_insets(200.0, 95.0), (0.0, 105.0));
        assert_eq!(titlebar_center_insets(150.0, 150.0), (0.0, 0.0));
    }

    #[test]
    fn left_width_counts_icon_and_sidebar_toggle() {
        assert_eq!(titlebar_left_width(false, false, 0.0), 0.0);
        assert_eq!(titlebar_left_width(true, false, 0.0), 42.0);
        assert_eq!(titlebar_left_width(true, true, 0.0), 95.0);
        assert_eq!(titlebar_left_width(true, true, 220.0), 320.0);
        assert_eq!(titlebar_left_width(false, true, 0.0), 48.0);
        // bar2：图标 42 + 间距 5 + 字幕 278 = 325（T55 探针左区宽）
        assert_eq!(titlebar_left_width(true, false, 278.0), 325.0);
    }

    #[test]
    fn menu_geometry_matches_probe_panel() {
        // T54 探针（t54_menu）：9 项 + 2 分隔线 → 面板 188×308
        assert_eq!(menu_height_for(9, 2), 308.0);
        // 文本 128（“以管理员身份打开” 8 × 16px）→ 面板宽 188
        assert_eq!(menu_width_for_text(128.0), 188.0);
        // chameleon CT_MenuItem 的 qMax(162, …)
        assert_eq!(menu_width_for_text(32.0), MENU_MIN_WIDTH);
        // T59 探针：同一长项表紧凑模式窄 8（188 → 180）；短项仍被 162 下限钳住。
        assert_eq!(menu_width_for_text_for(SizeMode::Compact, 128.0), 180.0);
        assert_eq!(menu_width_for_text_for(SizeMode::Compact, 32.0), MENU_MIN_WIDTH);
        // 子菜单项额外 +12（2 × Menu_ArrowHMargin）
        assert_eq!(menu_width_for_items([("新建文档", true)], |_| 100.0), 172.0);
        let w = menu_width_for_items(
            [("粘贴", false), ("新建文档", true)],
            |t| if t == "粘贴" { 32.0 } else { 64.0 },
        );
        assert_eq!(w, 162.0); // 64+60+12=136 < 162
        let w2 = menu_width_for_items(
            [("以管理员身份打开", false), ("新建文档", true)],
            |t| if t == "粘贴" { 32.0 } else if t == "新建文档" { 64.0 } else { 128.0 },
        );
        assert_eq!(w2, 188.0);
    }

    #[test]
    fn menu_metrics_follow_font_size() {
        // 16px 基准保持 DTK 真值；14px 应用字体按 DMenu 探针 → 行高 20、项高 28。
        assert_eq!(menu_metrics_for_font(16.0), (24.0, 32.0));
        assert_eq!(menu_metrics_for_font(14.0), (20.0, 28.0));
        assert_eq!(menu_height_for_item_height(28.0, 4, 1), 2.0 * 8.0 + 4.0 * 28.0 + 2.0 * 1.0);
    }

    #[test]
    fn menu_items_support_submenus_and_checks() {
        let theme = TitlebarMenuItem::new("主题").children(vec![
            TitlebarMenuItem::new("浅色").action(10).checked(true),
            TitlebarMenuItem::new("深色").action(11),
            TitlebarMenuItem::new("跟随系统").action(12),
        ]);
        assert!(theme.is_submenu(), "children() 应隐式置位子菜单箭头");
        assert_eq!(theme.children_items().len(), 3);
        assert!(theme.children_items()[0].is_checked());
        assert!(!theme.children_items()[1].is_checked());
        assert_eq!(theme.children_items()[1].action_id(), Some(11));
        assert_eq!(theme.children_items()[2].action_id(), Some(12));
        // 子菜单按子项文本自行量宽：跟随系统 64 + 60 = 124 < 162 下限。
        let submenu_width = menu_width_for_items(
            [("浅色", false), ("深色", false), ("跟随系统", false)],
            |t| if t == "跟随系统" { 64.0 } else { 32.0 },
        );
        assert_eq!(submenu_width, MENU_MIN_WIDTH);
        // 顶级项带子菜单时额外 +12（128 + 60 + 12 = 200 > 162 下限）。
        assert_eq!(menu_width_for_items([("主题", true)], |_| 128.0), 200.0);
    }

    #[test]
    fn menu_panel_and_separator_colors_follow_chameleon() {
        // PE_PanelMenu：Qt 为 window α0.3 叠模糊底；元素内用不透明 window 近似
        let p = light();
        let panel = menu_panel_color(&p);
        assert!((panel.a - 1.0).abs() < 1e-9);
        assert!((panel.r - p.window().r).abs() < 1e-9);
        assert!((MENU_PANEL_ALPHA - 0.30).abs() < 1e-9);
        // 分隔线 light 黑 10% / dark 白 5%
        let sep = menu_separator_color(&light());
        assert!((sep.a - 0.10).abs() < 1e-9);
        assert!(sep.r < 0.01);
        let sepd = menu_separator_color(&dark());
        assert!((sepd.a - 0.05).abs() < 1e-9);
        assert!(sepd.r > 0.99);
    }

    #[test]
    fn submenu_opens_right_when_space_then_left_when_short() {
        // 右侧空间足够：即使调用方曾默认向左，也向右展开（箭头 >）。
        assert!(!submenu_opens_left(Some(762.0), 162.0, 1100.0, true));
        // 右侧刚好放满仍算足够。
        assert!(!submenu_opens_left(Some(938.0), 162.0, 1100.0, true));
        // 右侧差 1px 放不下才向左（箭头 <）。
        assert!(submenu_opens_left(Some(939.0), 162.0, 1100.0, false));
        // 未提供面板位置：沿用调用方的固定方向兜底。
        assert!(submenu_opens_left(None, 162.0, 1100.0, true));
        assert!(!submenu_opens_left(None, 162.0, 1100.0, false));
    }

    #[test]
    fn menu_rect_clamps_inside_window() {
        assert_eq!(menu_rect(1863.0, 50.0, 194.0, 276.0, 2064.0, 828.0), (1863.0, 50.0));
        // 越右缘时左移
        assert_eq!(menu_rect(2000.0, 50.0, 194.0, 276.0, 2064.0, 828.0), (1870.0, 50.0));
        // 越下缘时上移
        assert_eq!(menu_rect(10.0, 780.0, 194.0, 276.0, 800.0, 828.0), (10.0, 552.0));
        // 窗口比菜单小时贴 0
        assert_eq!(menu_rect(10.0, 10.0, 300.0, 400.0, 200.0, 300.0), (0.0, 0.0));
    }

    #[test]
    fn button_background_is_ten_percent_fg() {
        let p = light();
        assert!(window_button_background(&p, false, false).is_none());
        let hover = window_button_background(&p, true, false).unwrap();
        assert!((hover.a - 0.10).abs() < 1e-9);
        assert!(hover.r < 0.01 && hover.g < 0.01 && hover.b < 0.01);
        let d = dark();
        let hover_dark = window_button_background(&d, false, true).unwrap();
        assert!(hover_dark.r > 0.99 && hover_dark.g > 0.99);
    }

    #[test]
    fn button_glyph_uses_highlight_when_pressed() {
        let p = light();
        assert_eq!(window_button_glyph_color(&p, false).to_hex(), p.button_text().to_hex());
        assert_eq!(window_button_glyph_color(&p, true).to_hex(), p.highlight().to_hex());
    }

    #[test]
    fn sidebar_strip_uses_blur_fallback_color() {
        // 无模糊合成器：DBlurEffectWidget 回退 #D2D2D2 / #202020（T55 探针 211）
        assert_eq!(titlebar_sidebar_strip_color(&light()).to_hex(), "#D2D2D2");
        assert_eq!(titlebar_sidebar_strip_color(&dark()).to_hex(), "#202020");
    }

    #[test]
    fn window_border_matches_dtk_init_alpha() {
        let border = window_border_color(&light());
        assert!((border.a - 0.08).abs() < 1e-9);
        assert!(border.r < 0.01);
        let border_dark = window_border_color(&dark());
        assert!(border_dark.r > 0.99);
    }

    #[test]
    fn titlebar_shadow_alpha_per_theme() {
        assert!((titlebar_shadow_alpha(&light()) - 0.03).abs() < 1e-9);
        assert!((titlebar_shadow_alpha(&dark()) - 0.10).abs() < 1e-9);
        // T55 探针：shadow line 首行 light 241 = 248×(1−.03)、dark 33 ≈ 37×.9
        let first = |p: &Palette| {
            let peak = titlebar_shadow_alpha(p);
            let bg = if p.color_type == ColorType::Dark { 37.0 } else { 248.0 };
            (bg * (1.0 - peak)).round()
        };
        assert_eq!(first(&light()), 241.0);
        assert_eq!(first(&dark()), 33.0);
    }

    #[test]
    fn titlebar_shadow_is_black_in_both_themes() {
        for p in [light(), dark()] {
            let c = titlebar_shadow_color(&p);
            assert!(c.r < 0.01 && c.g < 0.01 && c.b < 0.01, "shadow must be black");
        }
        assert!((titlebar_shadow_color(&light()).a - 0.03).abs() < 1e-9);
        assert!((titlebar_shadow_color(&dark()).a - 0.10).abs() < 1e-9);
    }

    #[test]
    fn menu_colors_match_oracle() {
        let p = light();
        assert_eq!(menu_text_color(&p).to_hex(), "#000000");
        assert_eq!(menu_text_color(&dark()).to_hex(), "#FFFFFF");
        assert!((menu_border_color(&p).a - 0.08).abs() < 1e-9);
        assert!((menu_separator_color(&p).a - 0.10).abs() < 1e-9);
    }

    #[test]
    fn glyph_ink_sizes_match_oracle() {
        assert_eq!(WindowGlyph::Close.ink_size(), (10.0, 10.0));
        assert_eq!(WindowGlyph::Minimize.ink_size(), (12.0, 1.0));
        assert_eq!(WindowGlyph::Maximize.ink_size(), (12.0, 9.0));
        assert_eq!(WindowGlyph::Menu.ink_size(), (12.0, 11.0));
        assert_eq!(WindowGlyph::Sidebar.ink_size(), (14.0, 12.0));
    }

    #[test]
    fn glyph_area_downsample_matches_qt_smooth() {
        // T55 探针：Qt `QImage::scaled(150→50, SmoothTransformation)` = 3×3 面积平均，
        // 菜单墨迹落在 50 盒 x19..30 / y20..30（12×11），关闭 10×10 在 x20..29。
        let bbox = |img: &image::RgbaImage| {
            let (mut x0, mut y0, mut x1, mut y1) = (999, 999, 0, 0);
            for (x, y, px) in img.enumerate_pixels() {
                if px.0[3] > 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
            (x0, y0, x1, y1)
        };
        let menu = resize_area(&decode_glyph(WindowGlyph::Menu).unwrap(), 50, 50);
        assert_eq!(menu.dimensions(), (50, 50));
        assert_eq!(bbox(&menu), (19, 20, 30, 30));
        let close = resize_area(&decode_glyph(WindowGlyph::Close).unwrap(), 50, 50);
        assert_eq!(bbox(&close), (20, 20, 29, 29));
        // Aurora 自绘字形（圆帽 4.4px / 4px）：关闭钮 X 圆帽角点 3×3 面积平均
        // α≈0.745；菜单顶行右端圆帽 α≈0.886（横条核心满覆盖）。
        let corner = close.get_pixel(20, 20).0[3] as f64 / 255.0;
        assert!((corner - 0.745).abs() < 0.03, "corner alpha {corner}");
        let core = menu.get_pixel(25, 25).0[3] as f64 / 255.0;
        assert!(core > 0.95, "core alpha {core}");
        let end = menu.get_pixel(19, 20).0[3] as f64 / 255.0;
        assert!((end - 0.886).abs() < 0.03, "end alpha {end}");
    }

    #[test]
    fn embedded_glyphs_decode_and_tint() {
        for glyph in [
            WindowGlyph::Close,
            WindowGlyph::Maximize,
            WindowGlyph::Minimize,
            WindowGlyph::Menu,
            WindowGlyph::Restore,
            WindowGlyph::QuitFull,
            WindowGlyph::Sidebar,
        ] {
            let image = decode_glyph(glyph).unwrap_or_else(|| panic!("decode {glyph:?}"));
            assert_eq!(image.dimensions(), (WindowGlyph::CANVAS, WindowGlyph::CANVAS));
            // 墨迹 bbox 尺寸 = ink_size × 3（3x 图层）
            let (iw, ih) = glyph.ink_size();
            let mut min_x = u32::MAX;
            let mut min_y = u32::MAX;
            let mut max_x = 0;
            let mut max_y = 0;
            for (x, y, px) in image.enumerate_pixels() {
                if px.0[3] > 0 {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
            let w = (max_x - min_x + 1) as f64 / 3.0;
            let h = (max_y - min_y + 1) as f64 / 3.0;
            assert!(
                (w - iw).abs() <= 1.0 && (h - ih).abs() <= 1.0,
                "{glyph:?} ink {w}×{h} != {iw}×{ih}"
            );
        }
    }

    #[test]
    fn tint_replaces_rgb_and_keeps_mask() {
        let image = decode_glyph(WindowGlyph::Close).unwrap();
        let tinted = tint_glyph(image, DtkColor::from_rgba8(255, 0, 0, 255));
        let mut found = false;
        for px in tinted.pixels() {
            if px.0[3] > 128 {
                assert_eq!(&px.0[..3], &[255, 0, 0]);
                found = true;
            }
        }
        assert!(found, "close glyph has ink");
    }

    /// T15 验收：字形位图缓存键含物理尺寸（size × dpr），dpr 变化必然
    /// miss 并按新物理分辨率重栅格化，而不是复用 1x 位图（HiDPI 发糊根因）。
    #[test]
    fn hidpi_glyph_cache_keys_on_dpr() {
        let red = DtkColor::from_rgba8(255, 0, 0, 255);
        let g1 = glyph_image_at(WindowGlyph::Close, red, 10.0, 1.0).unwrap();
        let g2 = glyph_image_at(WindowGlyph::Close, red, 10.0, 2.0).unwrap();
        // 不同 dpr → 不同缓存条目（非同一 Arc），物理尺寸 = round(size·dpr)。
        assert!(!Arc::ptr_eq(&g1, &g2));
        let w1 = image_w(&g1);
        let w2 = image_w(&g2);
        assert_eq!(w1, 10, "1x 物理宽 = 逻辑尺寸");
        assert_eq!(w2, 20, "2x 物理宽 = 逻辑尺寸 × dpr");
        // 同 dpr 重复请求命中同一缓存（Arc 复用 = gpui 纹理不重传）。
        let g1b = glyph_image_at(WindowGlyph::Close, red, 10.0, 1.0).unwrap();
        assert!(Arc::ptr_eq(&g1, &g1b));
        // dpr 变化的完整链：新 dpr 的键 miss → 新位图；旧键条目仍在（LRU 上限内）。
        let g15 = glyph_image_at(WindowGlyph::Close, red, 10.0, 1.5).unwrap();
        assert_eq!(image_w(&g15), 15);
    }

    /// RenderImage 物理宽（帧 0 的位图宽）。
    fn image_w(img: &Arc<RenderImage>) -> u32 {
        u32::from(img.size(0).width)
    }

    #[test]
    fn glyph_image_is_cached_per_color() {
        let red = DtkColor::from_rgba8(255, 0, 0, 255);
        let a = glyph_image(WindowGlyph::Close, red).unwrap();
        let b = glyph_image(WindowGlyph::Close, red).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        let blue = DtkColor::from_rgba8(0, 0, 255, 255);
        let c = glyph_image(WindowGlyph::Close, blue).unwrap();
        assert!(!Arc::ptr_eq(&a, &c));
    }

    #[test]
    fn default_button_sets_match_disable_flags() {
        assert_eq!(
            default_window_buttons(true),
            vec![
                WindowButton::Menu,
                WindowButton::Min,
                WindowButton::Max,
                WindowButton::Close
            ]
        );
        assert_eq!(
            default_window_buttons(false),
            vec![WindowButton::Menu, WindowButton::Min, WindowButton::Close]
        );
    }

    #[test]
    fn window_shadow_defaults_match_dxcb() {
        let shadow = window_box_shadow(false);
        assert_eq!(f32::from(shadow.blur_radius), 20.0);
        assert_eq!(f32::from(shadow.offset.y), 4.0);
        assert!((shadow.color.a - 0.35).abs() < 1e-6);
        let active = window_box_shadow(true);
        assert!((active.color.a - 0.60).abs() < 1e-6);
        let menu = menu_box_shadow();
        assert_eq!(f32::from(menu.blur_radius), 18.0);
    }

    #[test]
    fn titlebar_drag_hook_and_menu_button_api() {
        let bar = Titlebar::new("t")
            .title("demo")
            .on_drag_start(|_, _| {})
            .on_menu(|_, _| {});
        assert!(bar.on_drag_start.is_some());
        assert!(bar.on_menu.is_some());
        assert_eq!(bar.title.as_deref(), Some("demo"));

        let btn = TitlebarMenuButton::new("pane-menu-0", "终端菜单")
            .size(44.0)
            .open(true)
            .a11y_id("dtk.a11y.titlebar.pane-menu-0")
            .on_click(|_, _| {});
        assert_eq!(btn.size, Some(44.0));
        assert!(btn.open);
        assert!(btn.on_click.is_some());
        assert_eq!(
            btn.a11y_id.as_deref(),
            Some("dtk.a11y.titlebar.pane-menu-0")
        );
        let close_btn = TitlebarMenuButton::new("pane-close-0", "关闭")
            .glyph(WindowGlyph::Close);
        assert_eq!(close_btn.glyph, WindowGlyph::Close);
    }
}
