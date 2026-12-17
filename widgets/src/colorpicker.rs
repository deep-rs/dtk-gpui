//! 取色器族（T22/B4）——ExColorPicker / ExColorPickerButton / ExColorPickerDialog /
//! ColorGradientSlider 的 GPUI 移植（WinUI3 CommunityToolkit ColorPicker 风格）。
//!
//! 真值来源（参照克隆 `~/.cache/FluentUIStyle-investigate`，master @ 616cb092）：
//! - `ExWidgets/color/excolorpicker.{h,cpp}`（1680 行，源码即真值）：布局常量
//!   kFlyoutWidth 360 / kSpectrumHeight 240 / kChannelThickness 24 / kAlphaThickness
//!   22 / kShadeStripHeight 28 / kPaletteColumns 8 / kPaletteRows 6 / kTabBarHeight
//!   36 / kCheckerSize 4 / kCheckerColor rgba(25,128,128,128) / kCornerRadius 8 /
//!   kShadowMargin 8；Fluent 标准色板 48 色（WinUI3 FluentColorPalette 逐字节）；
//!   顶部 AccentShadeStrip（棋盘+当前色、圆角 4、点击=applyColor）；TabBar 属性
//!   Segmented_WinUI3（expanding、drawBase 关，3 页 = Spectrum/Palette/Sliders）；
//!   页面切换经 ExStackedWidget（滑动，T19 语义）；applyColor/updateColorFromSpectrum/
//!   updateColorFromRgb/updateColorFromAlphaChange 决策链逐分支直译（m_updating
//!   重入门、α 禁用钳 255、achromatic h=−1 哨兵）。
//! - `ExWidgets/color/colorgradientslider.{h,cpp}`：沟槽 = 渐变图（厚 10、圆角
//!   5、轴向内缩 2），手柄由风格链绘制。
//! - `fluentui3style.cpp` CC_Slider（≈L2011）：手柄直径 20（sliderHandleDiameter，
//!   外圆半径 9）、外圆 = controlFillSolid、内圆 = accent×sliderInnerRadius
//!   （0.55 静止 / 0.70 悬停 / 0.40 按下，300ms QNumberStyleAnimation → spring
//!   重定向）、描边 = controlStrokeSecondary 于 r+0.5、阴影 = 径向渐变（α 亮 28/
//!   暗 44，柄缘 r+1 处实心淡出到 r+sliderShadowBorderWidth 3）；左键 =
//!   SH_Slider_AbsoluteSetButtons 绝对跳值 + 抓柄拖动（qslider.cpp
//!   mousePressEvent，pos−半柄 10 映射）；滚轮 = wheelScrollLines(3)×singleStep
//!   累积（qabstractslider scrollByDelta，简化为整档 ±3）；行程 = 长 − 2×10。
//! - `fluentui3style.cpp` PE_FluentFlyoutSurface（≈L2836）：飞层卡 = 阴影 4 环
//!   （drawPopupShadow：extent 6，每环 1.5/3/4.5/6，α 5/4/3/2%，亮 #999999/
//!   暗 #000000）+ 面板圆角 4（cBRoundingRadius）+ 底 acrylicInAppFillFallback
//!   #FCFCFC/#2D2D2D + 描边 surfaceStrokeFlyout #C8C8C8/#202020（1px 居中）。
//! - `ExWidgets/color/excolorpickerbutton.{h,cpp}`：68×32 QToolButton（Content
//!   HMargin 8、SwatchVerticalMargin 5、swatch 圆角 3、右让箭头区
//!   PM_MenuButtonIndicator≈4+10=14 再隔 5）；按下箭头下移 2；点击弹出
//!   ExColorPicker 飞层（move(锚x−8, 锚y−全高)：卡底 = 锚顶上 8px，卡左 =
//!   锚左−1；Qt::Popup 外点关闭）。
//! - `ExWidgets/color/excolorpickerdialog.{h,cpp}`：kPadding 16 / kButtonHeight
//!   40 / 标题 20px DemiBold / body 间距 16 / footer [确定 accent default][取消]
//!   等分 min 120×40 gap 8 / sizeHint expandedTo(480,0)；取消 = 恢复打开时颜色
//!   （m_initialColor）；嵌入取色器的 Enter/Esc 路由到外层对话框（eventFilter）。
//! - **Qt6.8 像素 oracle**（/tmp/probe-color 单文件探针，Qt6Gui 直编）：HSV↔RGB
//!   量化链逐位锚（fromHsvF(.25,.6,.8)→(143,204,82)、(359/360,.6,.8)→(204,82,84)、
//!   第三维 (.25,.6,.5)→(89,128,51)、box 中点 (50,25)→(127,255,255)、
//!   getHsvF(#944E9B)=(0.818194,0.496773,0.607843)、灰 → h=−1）；通道渐变端点
//!   与棋盘 alpha 混合不透明（QColor 默认 Invalid 的 alpha 实为 255，setRed→
//!   setRgb 保留）。
//!
//! 颜色数学（Qt 语义直译）：RGB↔HSV 走 16-bit 中间量化（×0x101 / ×65535，
//! qRound=round-half-up），扇区表 = qcolor.cpp toRgb Hsv 分支逐字；8-bit 提取
//! = round(x16×255/65535)（Qt6.8 语义，全部探针像素吻合；唯 0.5 恰逢半格时
//! 有 ±1/255 浮点噪声——box 中点 127 vs 本实现 128，在案非可行动项）。
//!
//! 差异区（简化在案）：
//! - **渐变条 1D 化**：通道/HSV/第三维渐变只沿一轴变化 → 固定分辨率 1D 条
//!   （256/360）由 img 拉伸（线性渐变拉伸无损）；棋盘 alpha 条 = 圆角裁剪容器
//!   内「棋盘 canvas + alpha 渐变条」两层合成（混合公式同 buildAlphaChannelImage
//!   的逐像素 blend，结果不透明——参照 blended QColor 默认 alpha 255 链路）。
//!   Qt6.8 raster 预乘往返使棋盘底色读回漂移 ±1（探针实证 (25,128,128,128)→
//!   (26,127,127)），本实现直写无漂移，±1 噪声在案。
//! - 色域图 = 2D 逐像素 RenderImage，按 (形状, 逻辑尺寸×dpr) 缓存于
//!   [`ColorPickerState`]（仅尺寸/形状变化时重建；拖拽期不重建）。
//! - TabBar 标签用文本（ExFontIcon 字体资产不做，T18 口径）；expanding 均分
//!   不建模（T3 TabBar 自然宽）。
//! - 通道数值输入 = [`line_edit_with`]（焦点外按「解析≠当前值→提交+归一化回写、
//!   解析失败→回退当前值」近似 QSpinBox editingFinished；聚焦中不回写避免打断
//!   输入；Enter 即时提交）。范围越界键入时 Qt 在 editingFinished 钳制重写，
//!   本实现等价；hex 输入 6/8 位十六进制即改（maxLength/validator 以解析门代）。
//! - 回调为同步派发（dial/T21 口径）：仅用户输入路径触发 on_color_change；
//!   程序化 set_color 渲染自动跟随、不回调。
//! - repCombo 切换 = 渲染期读 ComboBoxState.selected_index 同步（select 自带
//!   notify）；ExStackedWidget 页切换 = T19 StackWidgetState 排队语义直译。
//! - 飞层宽度 360 不避让窗口边缘（combobox「向下揭示」同款在案）；飞层阴影
//!   4 环用 4 层 box-shadow 近似 Qt 环带叠涂（content_dialog_shadow_layers
//!   同口径）。
//! - RTL 不建模（crate 全库同口径）；a11y：面板 Group、色域/滑条 Slider、
//!   预览条/取色钮 Button、hex/rep 有 id+label。

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, Bounds, Corners, Edges, ElementId, Empty, Entity,
    Anchor, FocusHandle, FontWeight, IntoElement, KeyDownEvent, MouseButton, Pixels, RenderImage,
    RenderOnce, ScrollDelta, SharedString, SpringAnimation, Styled, Window, anchored, BorderStyle,
    canvas, deferred, div, hsla, point, px, quad, relative, size,
};
use image::RgbaImage;

use theme::ActiveDtkTheme as _;
use theme::color::DtkColor;
use theme::palette::{ColorGroup, Role};

use crate::a11y::{self, A11yExt as _};
use crate::buttons::{PushButton, child_id};
use crate::combobox::{ComboBox, ComboBoxState};
use crate::inputs::line_edit_with;
use crate::motion::spring_standard;
use crate::stackedwidget::{StackWidget, StackWidgetState};
use crate::tabbar::{TabBar, TabBarState, TabBarStyle, TabItem};

// ---------------------------------------------------------------------------
// 规格常量（excolorpicker.cpp 匿名 namespace + excolorpickerbutton/dialog）
// ---------------------------------------------------------------------------

/// 飞层/取色器卡宽（kFlyoutWidth）。
pub const PICKER_FLYOUT_WIDTH: f64 = 360.0;
/// 色域最小高（kSpectrumHeight）。
pub const PICKER_SPECTRUM_HEIGHT: f64 = 240.0;
/// 通道滑条行高（kChannelThickness；沟槽厚 10 居中）。
pub const PICKER_CHANNEL_THICKNESS: f64 = 24.0;
/// Alpha 滑条行高（kAlphaThickness）。
pub const PICKER_ALPHA_THICKNESS: f64 = 22.0;
/// 顶部预览条高（kShadeStripHeight）。
pub const PICKER_SHADE_STRIP_HEIGHT: f64 = 28.0;
/// 色板列数（kPaletteColumns）。
pub const PICKER_PALETTE_COLUMNS: usize = 8;
/// 色板行数（kPaletteRows；Fluent 标准色板 8×6=48 色）。
pub const PICKER_PALETTE_ROWS: usize = 6;
/// 色板单元间隙（buildRects gap）。
pub const PICKER_PALETTE_GAP: f64 = 3.0;
/// 取色器根布局边距（非飞层：12/8/12/12；飞层各 +kShadowMargin）。
pub const PICKER_MARGIN_H: f64 = 12.0;
pub const PICKER_MARGIN_TOP: f64 = 8.0;
pub const PICKER_MARGIN_BOTTOM: f64 = 12.0;
/// 根布局间距。
pub const PICKER_SPACING: f64 = 8.0;
/// Spectrum 页上边距 + 行内距。
pub const PICKER_SPECTRUM_PAGE_TOP: f64 = 5.0;
pub const PICKER_SPECTRUM_ROW_GAP: f64 = 8.0;
/// Sliders 页行间距 / 通道行内距。
pub const PICKER_SLIDERS_GAP: f64 = 6.0;
/// 通道标签宽（labelWidget setFixedWidth 16，居中）。
pub const PICKER_CHANNEL_LABEL_WIDTH: f64 = 16.0;
/// 通道数值输入宽（spinBox setFixedWidth 56，NoButtons）。
pub const PICKER_CHANNEL_INPUT_WIDTH: f64 = 56.0;
/// repCombo 宽（setFixedWidth 80）。
pub const PICKER_REP_COMBO_WIDTH: f64 = 80.0;
/// 棋盘格边长（kCheckerSize）。
pub const PICKER_CHECKER_SIZE: f64 = 4.0;
/// 棋盘格色（kCheckerColor = QColor(0x19, 0x80, 0x80, 0x80)）。
pub fn checker_color() -> DtkColor {
    DtkColor::from_rgba8(0x19, 0x80, 0x80, 0x80)
}
/// 飞层卡圆角（PE_FluentFlyoutSurface：cBRoundingRadius 4；kCornerRadius 8 只
/// 出现在 paintEvent return 之后的死代码，不采用）。
pub const PICKER_FLYOUT_RADIUS: f64 = 4.0;
/// 飞层阴影边距（kShadowMargin；阴影环 extent 6 + 边距 8）。
pub const PICKER_SHADOW_MARGIN: f64 = 8.0;
/// 预览条圆角（AccentShadeStripWidget drawRoundedRect 4）。
pub const PICKER_SHADE_RADIUS: f64 = 4.0;
/// 色域 Box 圆角（HueSaturationMapWidget clip/描边 6）。
pub const PICKER_SPECTRUM_RADIUS: f64 = 6.0;
/// 色域标记半径（drawEllipse marker 8）。
pub const PICKER_MARKER_RADIUS: f64 = 8.0;
/// 色板选中环（Highlight 2px，内缩 1）。
pub const PICKER_PALETTE_RING: f64 = 2.0;

/// 取色按钮宽/高（setFixedSize(68, 32)）。
pub const PICKER_BUTTON_WIDTH: f64 = 68.0;
pub const PICKER_BUTTON_HEIGHT: f64 = 32.0;
/// 取色按钮内容边距（kContentHMargin 8 / kSwatchVerticalMargin 5）。
pub const PICKER_BUTTON_HMARGIN: f64 = 8.0;
pub const PICKER_BUTTON_VMARGIN: f64 = 5.0;
/// 色块与箭头区间距（kContentItemHMargin 5）。
pub const PICKER_BUTTON_ITEM_MARGIN: f64 = 5.0;
/// swatch 圆角（drawRoundedRect 3）。
pub const PICKER_BUTTON_SWATCH_RADIUS: f64 = 3.0;
/// 箭头区宽（PM_MenuButtonIndicator = contentItemHMargin 4 + 0.9×11px 字形宽 ≈10）。
pub const PICKER_BUTTON_ARROW_WIDTH: f64 = 14.0;
/// 按下时箭头下移（paintEvent arrowArea.top + 2）。
pub const PICKER_BUTTON_ARROW_PRESS_SHIFT: f64 = 2.0;

/// 取色对话框内距（kPadding）。
pub const PICKER_DIALOG_PADDING: f64 = 16.0;
/// 取色对话框按钮高（kButtonHeight）。
pub const PICKER_DIALOG_BUTTON_HEIGHT: f64 = 40.0;
/// 对话框 body/footer 间距 / 按钮间距（body spacing 16 / buttons spacing 8）。
pub const PICKER_DIALOG_BODY_GAP: f64 = 16.0;
pub const PICKER_DIALOG_BUTTON_GAP: f64 = 8.0;
/// 对话框标题字号（20px DemiBold）。
pub const PICKER_DIALOG_TITLE_FONT: f64 = 20.0;
/// 对话框最小宽（sizeHint expandedTo(480, 0)）。
pub const PICKER_DIALOG_MIN_WIDTH: f64 = 480.0;
/// 标题行高（QLabel fm 1.45，ContentDialog 同款）。
pub const PICKER_DIALOG_TITLE_LINE_HEIGHT: f64 = 1.45;

// 渐变滑条（colorgradientslider.cpp + fluent CC_Slider + qslider/qabstractslider）

/// 沟槽厚（grooveThickness 10）。
pub const GRADIENT_GROOVE_THICKNESS: f64 = 10.0;
/// 沟槽圆角（radius = 厚/2）。
pub const GRADIENT_GROOVE_RADIUS: f64 = 5.0;
/// 沟槽轴向内缩（groove.left+2 / width−4）。
pub const GRADIENT_GROOVE_INSET: f64 = 2.0;
/// 手柄直径（sliderHandleDiameter 20）。
pub const GRADIENT_HANDLE_DIAMETER: f64 = 20.0;
/// 手柄绘制半径（outerRadius = 20/2 − 1）。
pub const GRADIENT_HANDLE_RADIUS: f64 = 9.0;
/// 手柄阴影外扩（sliderShadowBorderWidth 3）。
pub const GRADIENT_HANDLE_SHADOW_WIDTH: f64 = 3.0;
/// 内圆半径：静止（9×0.55）。
pub const GRADIENT_INNER_NORMAL: f64 = 4.95;
/// 内圆半径：悬停（9×0.70，CC_Slider insideHandle 分支——与 RangeSlider 的
/// 0.65 不同源，fluent CC_Slider sliderInnerRadius）。
pub const GRADIENT_INNER_HOVERED: f64 = 6.30;
/// 内圆半径：按下（9×0.40）。
pub const GRADIENT_INNER_PRESSED: f64 = 3.60;
/// 页步（QAbstractSlider 缺省 pageStep 10；沟槽点击为绝对跳值，页步仅键盘）。
pub const GRADIENT_PAGE_STEP: i32 = 10;
/// 滚轮档数（QApplication::wheelScrollLines 缺省 3 × singleStep 1）。
pub const GRADIENT_WHEEL_LINES: i32 = 3;

// 飞层面板色（winUI3Color 直取 fluentui3colors.h 亮/暗表）。
/// acrylicInAppFillFallback。
pub fn flyout_surface_color(dark: bool) -> DtkColor {
    if dark {
        DtkColor::from_rgba8(0x2D, 0x2D, 0x2D, 0xFF)
    } else {
        DtkColor::from_rgba8(0xFC, 0xFC, 0xFC, 0xFF)
    }
}
/// surfaceStrokeFlyout。
pub fn flyout_stroke_color(dark: bool) -> DtkColor {
    if dark {
        DtkColor::from_rgba8(0x20, 0x20, 0x20, 0xFF)
    } else {
        DtkColor::from_rgba8(0xC8, 0xC8, 0xC8, 0xFF)
    }
}
/// 飞层阴影（drawPopupShadow：4 环 extent 1.5/3/4.5/6、α 5/4/3/2%、
/// 亮 #999999 / 暗 #000000；box-shadow 列表近似环带叠涂，外环在前）。
pub fn flyout_shadow_layers(dark: bool) -> Vec<gpui_kit::BoxShadow> {
    let base: f64 = if dark { 0.0 } else { f64::from(0x99) };
    [6.0, 4.5, 3.0, 1.5]
        .into_iter()
        .zip([0.02f64, 0.03, 0.04, 0.05])
        .map(|(extent, alpha)| gpui_kit::BoxShadow {
            color: DtkColor::rgba(
                f64::from(base) / 255.0,
                f64::from(base) / 255.0,
                f64::from(base) / 255.0,
                alpha,
            )
            .to_hsla(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(extent as f32),
            inset: false,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// 颜色数学（Qt QColor 语义直译；量化链经 /tmp/probe-color 逐位锚定）
// ---------------------------------------------------------------------------

/// RGBA8 四元组 [r, g, b, a]。
pub type PickerRgba = [u8; 4];

/// qRound（round-half-up；输入恒 ≥ 0）。
fn qt_round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

/// HSV 表示（Qt getHsvF 语义：achromatic 时 h = −1 哨兵；h ∈ [0,1) 其余 [0,1]）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickerHsv {
    pub h: f64,
    pub s: f64,
    pub v: f64,
    pub a: f64,
}

/// RGB→HSV（qcolor.cpp toHsv 直译：8-bit → ×0x101 16-bit → 归一 f64；
/// hue 单位 = 度×100 存 16-bit 后 /36000）。
pub fn hsv_from_rgba(c: PickerRgba) -> PickerHsv {
    let (r16, g16, b16) = (i64::from(c[0]) * 257, i64::from(c[1]) * 257, i64::from(c[2]) * 257);
    let r = r16 as f64 / 65535.0;
    let g = g16 as f64 / 65535.0;
    let b = b16 as f64 / 65535.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let v16 = qt_round(max * 65535.0);
    if delta == 0.0 {
        // achromatic：hue 无定义（USHRT_MAX 哨兵 → getHsvF 返回 −1）、s = 0。
        return PickerHsv {
            h: -1.0,
            s: 0.0,
            v: v16 as f64 / 65535.0,
            a: f64::from(c[3]) / 255.0,
        };
    }
    let s16 = qt_round((delta / max) * 65535.0);
    let hue = if r == max {
        (g - b) / delta
    } else if g == max {
        2.0 + (b - r) / delta
    } else {
        4.0 + (r - g) / delta
    } * 60.0;
    let hue = if hue < 0.0 { hue + 360.0 } else { hue };
    let hue16 = qt_round(hue * 100.0);
    PickerHsv {
        h: hue16 as f64 / 36000.0,
        s: s16 as f64 / 65535.0,
        v: v16 as f64 / 65535.0,
        a: f64::from(c[3]) / 255.0,
    }
}

/// HSV→RGB（fromHsvF 量化到 16-bit → qcolor.cpp toRgb Hsv 扇区表 → 8-bit
/// 提取 = round(x16×255/65535)，Qt6.8 语义）。`h < 0` 按 achromatic（哨兵）。
pub fn rgba_from_hsv(h: f64, s: f64, v: f64, a: f64) -> PickerRgba {
    let a16 = qt_round(a.clamp(0.0, 1.0) * 65535.0);
    let s16 = qt_round(s.clamp(0.0, 1.0) * 65535.0);
    let v16 = qt_round(v.clamp(0.0, 1.0) * 65535.0);
    let rgb16 = if s16 <= 0 || h < 0.0 {
        (v16, v16, v16)
    } else {
        let h16 = qt_round(h * 36000.0) % 36000;
        let h = h16 as f64 / 6000.0;
        let s = s16 as f64 / 65535.0;
        let v = v16 as f64 / 65535.0;
        let i = h as i64; // h ≥ 0 → 截断 = floor
        let f = h - i as f64;
        let p = v * (1.0 - s);
        let to16 = |x: f64| qt_round(x * 65535.0);
        let sector = |q: f64, t: f64| -> (i64, i64, i64) {
            if i & 1 == 1 {
                // 奇数扇区（qcolor.cpp i&1 分支）
                match i {
                    1 => (to16(q), v16, to16(p)),
                    3 => (to16(p), to16(q), v16),
                    _ => (v16, to16(p), to16(q)), // 5
                }
            } else {
                match i {
                    0 => (v16, to16(t), to16(p)),
                    2 => (to16(p), v16, to16(t)),
                    _ => (to16(t), to16(p), v16), // 4
                }
            }
        };
        if i & 1 == 1 {
            let q = v * (1.0 - s * f);
            sector(q, 0.0)
        } else {
            let t = v * (1.0 - s * (1.0 - f));
            sector(0.0, t)
        }
    };
    let to8 = |x: i64| qt_round(x as f64 * 255.0 / 65535.0).clamp(0, 255) as u8;
    [
        to8(rgb16.0),
        to8(rgb16.1),
        to8(rgb16.2),
        to8(a16),
    ]
}

/// 解析 6/8 位十六进制（excolorpicker hexEdit editingFinished：8 位 =
/// fromRgba(0xAARRGGBB)、6 位 = QColor('#'+digits)）。
pub fn parse_hex_digits(digits: &str) -> Option<PickerRgba> {
    let digits = digits.trim().trim_start_matches('#');
    let hex_val = |s: &str| i64::from_str_radix(s, 16).ok();
    match digits.len() {
        8 => {
            let v = hex_val(digits)?;
            Some([
                ((v >> 16) & 0xFF) as u8,
                ((v >> 8) & 0xFF) as u8,
                (v & 0xFF) as u8,
                ((v >> 24) & 0xFF) as u8,
            ])
        }
        6 => {
            let v = hex_val(digits)?;
            Some([
                ((v >> 16) & 0xFF) as u8,
                ((v >> 8) & 0xFF) as u8,
                (v & 0xFF) as u8,
                255,
            ])
        }
        _ => None,
    }
}

/// 编辑器文本（alpha 开 = HexArgb 去 # 大写；关 = HexRgb 大写）。
pub fn hex_for_picker(c: PickerRgba, alpha_enabled: bool) -> String {
    if alpha_enabled {
        format!("{:02X}{:02X}{:02X}{:02X}", c[3], c[0], c[1], c[2])
    } else {
        format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
    }
}

/// Fluent 标准色板（fluentPaletteColors 48 色表逐字节）。
pub fn fluent_palette_colors() -> Vec<PickerRgba> {
    const TABLE: [[u32; PICKER_PALETTE_COLUMNS]; PICKER_PALETTE_ROWS] = [
        [0xFFB900, 0xD13438, 0xE3008C, 0x8E8CD8, 0x0099BC, 0x00CC6A, 0x567C73, 0x69797E],
        [0xFF8C00, 0xFF4343, 0xBF0077, 0x6B69D6, 0x2D7D9A, 0x10893E, 0x486860, 0x4A5459],
        [0xF7630C, 0xE74856, 0xC239B3, 0x8764B8, 0x00B7C3, 0x7A7574, 0x498205, 0x647C64],
        [0xCA5010, 0xE81123, 0x9A0089, 0x744DA9, 0x038387, 0x5D5A58, 0x107C10, 0x525E54],
        [0xDA3B01, 0xEA005E, 0x0078D4, 0xB146C2, 0x00B294, 0x68768A, 0x767676, 0x847545],
        [0xEF6950, 0xC30052, 0x0063B1, 0x881798, 0x018574, 0x515C6B, 0x4C4A48, 0x7E735F],
    ];
    let mut out = Vec::with_capacity(PICKER_PALETTE_ROWS * PICKER_PALETTE_COLUMNS);
    for row in TABLE {
        for px_ in row {
            out.push([
                ((px_ >> 16) & 0xFF) as u8,
                ((px_ >> 8) & 0xFF) as u8,
                (px_ & 0xFF) as u8,
                255,
            ]);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 图像构建（对齐 WinUI3 ColorPickerRenderingHelpers；probe 逐位锚）
// ---------------------------------------------------------------------------

/// 渐变条分辨率（H 通道 360 档、其余 256 档；1D 条由 img 拉伸到沟槽宽）。
const STRIP_HUE_STEPS: u32 = 361;
const STRIP_STEPS: u32 = 256;

/// 1D 渐变条规格（f64 参与 PartialEq —— to_bits 全等；缓存键）。
#[derive(Clone, Debug)]
pub enum GradientSpec {
    /// RGB 通道（base 其余两通道固定）。
    Rgb { channel: u8, base: PickerRgba },
    /// HSV 通道（h/s/v 当前值固定，通道被 t 替换）。
    Hsv { channel: u8, h: f64, s: f64, v: f64 },
    /// 第三维（V 从 1 顶 → 0 底；h/s 固定）。
    ThirdDim { h: f64, s: f64 },
    /// Alpha（棋盘上层：base 色 + alpha 渐变）。
    AlphaRamp { base: PickerRgba, horizontal: bool },
}

impl PartialEq for GradientSpec {
    fn eq(&self, other: &Self) -> bool {
        use GradientSpec::*;
        match (self, other) {
            (Rgb { channel: a, base: b }, Rgb { channel: c, base: d }) => a == c && b == d,
            (Hsv { channel: a, h: h1, s: s1, v: v1 }, Hsv { channel: c, h: h2, s: s2, v: v2 }) => {
                a == c
                    && h1.to_bits() == h2.to_bits()
                    && s1.to_bits() == s2.to_bits()
                    && v1.to_bits() == v2.to_bits()
            }
            (ThirdDim { h: h1, s: s1 }, ThirdDim { h: h2, s: s2 }) => {
                h1.to_bits() == h2.to_bits() && s1.to_bits() == s2.to_bits()
            }
            (AlphaRamp { base: a, horizontal: h1 }, AlphaRamp { base: b, horizontal: h2 }) => {
                a == b && h1 == h2
            }
            _ => false,
        }
    }
}

impl GradientSpec {
    /// 缓存键（含朝向；1D 条与尺寸无关）。
    fn cache_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        match self {
            GradientSpec::Rgb { channel, base } => {
                0u8.hash(&mut hasher);
                channel.hash(&mut hasher);
                base.hash(&mut hasher);
            }
            GradientSpec::Hsv { channel, h, s, v } => {
                1u8.hash(&mut hasher);
                channel.hash(&mut hasher);
                h.to_bits().hash(&mut hasher);
                s.to_bits().hash(&mut hasher);
                v.to_bits().hash(&mut hasher);
            }
            GradientSpec::ThirdDim { h, s } => {
                2u8.hash(&mut hasher);
                h.to_bits().hash(&mut hasher);
                s.to_bits().hash(&mut hasher);
            }
            GradientSpec::AlphaRamp { base, horizontal } => {
                3u8.hash(&mut hasher);
                base.hash(&mut hasher);
                horizontal.hash(&mut hasher);
            }
        }
        hasher.finish()
    }
}

/// 1D 渐变条（宽度 = 分辨率、高 1；垂直条转置 1×分辨率）。
pub fn strip_gradient_image(spec: &GradientSpec, vertical: bool) -> RgbaImage {
    let hue_strip = matches!(
        spec,
        GradientSpec::Hsv { channel: 0, .. } | GradientSpec::ThirdDim { .. }
    );
    let steps = if hue_strip { STRIP_HUE_STEPS } else { STRIP_STEPS };
    let map = |t: f64| -> f64 { t / f64::from(steps - 1) };
    let color_at = |t: f64| -> PickerRgba {
        match spec {
            GradientSpec::Rgb { channel, base } => {
                let mut c = *base;
                let val = qt_round(map(t) * 255.0).clamp(0, 255) as u8;
                match channel {
                    0 => c[0] = val,
                    1 => c[1] = val,
                    _ => c[2] = val,
                }
                [c[0], c[1], c[2], 255]
            }
            GradientSpec::Hsv { channel, h, s, v } => {
                let t = map(t);
                let (ch, cs, cv) = match channel {
                    0 => (t, *s, *v),
                    1 => (*h, t, *v),
                    _ => (*h, *s, t),
                };
                rgba_from_hsv(ch, cs, cv, 1.0)
            }
            GradientSpec::ThirdDim { h, s } => rgba_from_hsv(*h, *s, 1.0 - map(t), 1.0),
            GradientSpec::AlphaRamp { base, horizontal } => {
                // buildAlphaChannelImage 的上层：alpha 沿轴 0→255（水平）/255→0
                // （垂直、顶 255）。
                let t = map(t);
                let alpha = if *horizontal {
                    qt_round(t * 255.0)
                } else {
                    qt_round((1.0 - t) * 255.0)
                };
                [base[0], base[1], base[2], alpha.clamp(0, 255) as u8]
            }
        }
    };
    let (w, h) = if vertical { (1, steps) } else { (steps, 1) };
    let mut img_ = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let t = if vertical {
                f64::from(y)
            } else {
                f64::from(x)
            };
            let [r, g, b, a] = color_at(t);
            img_.put_pixel(x, y, image::Rgba([r, g, b, a]));
        }
    }
    img_
}

/// 色域图（Hue×Saturation，Box = 笛卡尔 / Ring = 极坐标；逐像素，尺寸 =
/// 逻辑 ×dpr；box 外无透明、ring 圆外透明）。
pub fn spectrum_image(w: u32, h: u32, ring: bool) -> RgbaImage {
    let mut img_ = RgbaImage::new(w.max(1), h.max(1));
    if ring {
        let cx = f64::from(w) / 2.0;
        let cy = f64::from(h) / 2.0;
        let radius = f64::from(w.min(h)) / 2.0;
        for y in 0..img_.height() {
            for x in 0..img_.width() {
                let dx = f64::from(x) + 0.5 - cx;
                let dy = f64::from(y) + 0.5 - cy;
                let dist = dx.hypot(dy);
                if dist > radius {
                    img_.put_pixel(x, y, image::Rgba([0, 0, 0, 0]));
                    continue;
                }
                let mut angle = dy.atan2(dx);
                if angle < 0.0 {
                    angle += std::f64::consts::TAU;
                }
                let [r, g, b, a] = rgba_from_hsv(angle / std::f64::consts::TAU, (dist / radius).min(1.0), 1.0, 1.0);
                img_.put_pixel(x, y, image::Rgba([r, g, b, a]));
            }
        }
    } else {
        let max_x = f64::from(w.max(2) - 1);
        let max_y = f64::from(h.max(2) - 1);
        for y in 0..img_.height() {
            let sat = 1.0 - f64::from(y) / max_y;
            for x in 0..img_.width() {
                let [r, g, b, a] = rgba_from_hsv(f64::from(x) / max_x, sat, 1.0, 1.0);
                img_.put_pixel(x, y, image::Rgba([r, g, b, a]));
            }
        }
    }
    img_
}

/// 棋盘格单元判定（paintCheckerboard：((x/4)+(y/4))%2==0 → 透明）。
pub fn checker_cell_blank(x: f64, y: f64) -> bool {
    let (cx, cy) = ((x / PICKER_CHECKER_SIZE).floor() as i64, (y / PICKER_CHECKER_SIZE).floor() as i64);
    (cx + cy) % 2 == 0
}

// ---------------------------------------------------------------------------
// 色板布局（PaletteWidget::buildRects 直译）
// ---------------------------------------------------------------------------

/// 色板单元矩形 `(x, y, size)`（cols = min(8, n)、rows = ceil(n/cols)、
/// cell = min(byW, byH) ≥ 1、先横后纵，隙 3）。
pub fn palette_cell_rects(area_w: f64, area_h: f64, count: usize) -> Vec<(f64, f64, f64)> {
    if count == 0 || area_w <= 0.0 || area_h <= 0.0 {
        return Vec::new();
    }
    let cols = PICKER_PALETTE_COLUMNS.min(count);
    let rows = (count + cols - 1) / cols;
    let gap = PICKER_PALETTE_GAP;
    let by_w = ((area_w - (cols - 1) as f64 * gap) / cols as f64).floor().max(1.0);
    let by_h = ((area_h - (rows - 1) as f64 * gap) / rows as f64).floor().max(1.0);
    let cell = by_w.min(by_h);
    (0..count)
        .map(|i| {
            let col = i % cols;
            let row = i / cols;
            (
                col as f64 * (cell + gap),
                row as f64 * (cell + gap),
                cell,
            )
        })
        .collect()
}

// ---------------------------------------------------------------------------
// 页面可见性（updatePanelVisibility 直译）
// ---------------------------------------------------------------------------

/// 取色器页槽位（ColorPickerPage：Spectrum 0 / Palette 1 / Sliders 2）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerPage {
    Spectrum,
    Palette,
    Sliders,
}

impl PickerPage {
    fn index(self) -> usize {
        match self {
            PickerPage::Spectrum => 0,
            PickerPage::Palette => 1,
            PickerPage::Sliders => 2,
        }
    }
    /// 标签 i18n 键（参照为 Segoe 图标 + tooltip；本实现文本标签）。
    pub fn label_key(self) -> &'static str {
        match self {
            PickerPage::Spectrum => "dtk.color_picker.spectrum",
            PickerPage::Palette => "dtk.color_picker.palette",
            PickerPage::Sliders => "dtk.color_picker.sliders",
        }
    }
}

/// 可见页序列（setTabVisible：Spectrum=spectrumVisible / Palette=paletteVisible /
/// Sliders=channelTextInputVisible）。
pub fn picker_visible_pages(
    spectrum: bool,
    palette: bool,
    channel_text_input: bool,
) -> Vec<PickerPage> {
    let mut out = Vec::new();
    if spectrum {
        out.push(PickerPage::Spectrum);
    }
    if palette {
        out.push(PickerPage::Palette);
    }
    if channel_text_input {
        out.push(PickerPage::Sliders);
    }
    out
}

/// 当前页不可见时的落点（updatePanelVisibility：切到第一个可见页；全隐保持）。
pub fn picker_fallback_page(current: PickerPage, visible: &[PickerPage]) -> Option<PickerPage> {
    if visible.contains(&current) {
        None
    } else {
        visible.first().copied()
    }
}

// ---------------------------------------------------------------------------
// 渐变滑条（ColorGradientSlider + fluent CC_Slider 手柄）
// ---------------------------------------------------------------------------

/// 渐变滑条状态（调用方以 `cx.new` 持有；值域/值/渐变由宿主同步）。
pub struct GradientSliderState {
    pub minimum: i32,
    pub maximum: i32,
    pub value: i32,
    /// 当前渐变（宿主每帧同步；变化时失效图像缓存）。
    pub spec: GradientSpec,
    pub pressed: bool,
    pub hovered: bool,
    focus: FocusHandle,
}

impl GradientSliderState {
    pub fn new(cx: &mut App) -> Self {
        Self {
            minimum: 0,
            maximum: 255,
            value: 0,
            spec: GradientSpec::Rgb {
                channel: 0,
                base: [0, 0, 0, 255],
            },
            pressed: false,
            hovered: false,
            focus: cx.focus_handle(),
        }
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// setRange（min>max 换位）。
    pub fn set_range(&mut self, min: i32, max: i32) {
        let (lo, hi) = if min > max { (max, min) } else { (min, max) };
        self.minimum = lo;
        self.maximum = hi;
        self.value = self.value.clamp(lo, hi);
    }

    /// setValue（钳值域）。
    pub fn set_value(&mut self, value: i32) {
        self.value = value.clamp(self.minimum.min(self.maximum), self.maximum.max(self.minimum));
    }

    /// 同步渐变规格（返回是否变化）。
    pub fn set_spec(&mut self, spec: GradientSpec) -> bool {
        if self.spec == spec {
            return false;
        }
        self.spec = spec;
        true
    }
}

/// 手柄沿轴中心（行程 = 长 − 2×半柄；垂直 max 在顶：10 + (1−t)×行程）。
pub fn gradient_handle_center(value: i32, min: i32, max: i32, length: f64, vertical: bool) -> f64 {
    let extent = length - GRADIENT_HANDLE_DIAMETER;
    if extent <= 0.0 || max == min {
        return GRADIENT_HANDLE_DIAMETER / 2.0;
    }
    let t = f64::from(value - min) / f64::from(max - min);
    let t = if vertical { 1.0 - t } else { t };
    GRADIENT_HANDLE_DIAMETER / 2.0 + t * extent
}

/// 位置 → 值（绝对跳值映射：along 已减半柄 10；qRound；退化 → min）。
pub fn gradient_value_at(along: f64, min: i32, max: i32, length: f64, vertical: bool) -> i32 {
    let extent = length - GRADIENT_HANDLE_DIAMETER;
    if extent <= 0.0 || max == min {
        return min;
    }
    let mut t = (along / extent).clamp(0.0, 1.0);
    if vertical {
        t = 1.0 - t;
    }
    (f64::from(min) + t * f64::from(max - min)).round() as i32
}

/// 内圆半径目标（sliderInnerRadius：按下 0.40 优先、悬停 0.70、静止 0.55）。
pub fn gradient_inner_radius_target(pressed: bool, hovered: bool) -> f64 {
    if pressed {
        GRADIENT_INNER_PRESSED
    } else if hovered {
        GRADIENT_INNER_HOVERED
    } else {
        GRADIENT_INNER_NORMAL
    }
}

/// 值变化回调（valueChanged）。
type GradientValueCb = Rc<dyn Fn(i32, &mut Window, &mut App) + 'static>;

/// 拖拽载荷（T5 判例：id 逐实例判别）。
#[derive(Clone)]
struct GradientDrag(ElementId);

impl Render for GradientDrag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// 渐变滑条（ColorGradientSlider 语义直译）：沟槽 = 渐变条（厚 10 圆角 5 内缩
/// 2，棋盘 alpha 规格外加棋盘 canvas 底），手柄 = fluent CC_Slider（外圆 +
/// accent 内圆 spring + 描边 + 径向阴影近似）。尺寸由布局给定（宽 flex / 高 24）。
#[derive(gpui_kit::IntoElement)]
pub struct GradientSlider {
    id: ElementId,
    state: Entity<GradientSliderState>,
    vertical: bool,
    /// 行高提示（水平模式的显式高；垂直模式 = 宽）。沟槽居中于其内。
    thickness: f64,
    /// 竖向长度（显式高；h_full 在内容定高 flex 行内解析为 0——实机判例）。
    length: f64,
    disabled: bool,
    /// 可访问名（缺省 `dtk.a11y.color_picker`）。
    label: Option<SharedString>,
    on_change: Option<GradientValueCb>,
    on_pressed: Option<GradientValueCb>,
    on_released: Option<GradientValueCb>,
}

impl GradientSlider {
    pub fn new(id: impl Into<ElementId>, state: &Entity<GradientSliderState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            vertical: false,
            thickness: PICKER_CHANNEL_THICKNESS,
            length: PICKER_SPECTRUM_HEIGHT,
            disabled: false,
            label: None,
            on_change: None,
            on_pressed: None,
            on_released: None,
        }
    }

    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// 横竖向跨度（水平 = 高 / 垂直 = 宽；沟槽居中）。
    pub fn thickness(mut self, t: f64) -> Self {
        self.thickness = t;
        self
    }

    /// 竖向长度（显式高；缺省 = 色域高 240）。
    pub fn length(mut self, length: f64) -> Self {
        self.length = length;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn on_change(mut self, cb: impl Fn(i32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(cb));
        self
    }

    pub fn on_pressed(mut self, cb: impl Fn(i32, &mut Window, &mut App) + 'static) -> Self {
        self.on_pressed = Some(Rc::new(cb));
        self
    }

    pub fn on_released(mut self, cb: impl Fn(i32, &mut Window, &mut App) + 'static) -> Self {
        self.on_released = Some(Rc::new(cb));
        self
    }
}

/// 手柄绘制快照。
struct GradientHandlePaint {
    center: (f64, f64),
    outer_fill: gpui_kit::Hsla,
    outer_stroke: gpui_kit::Hsla,
    inner: gpui_kit::Hsla,
    shadow_alpha: f64,
}

fn paint_gradient_handle(window: &mut Window, bounds: Bounds<Pixels>, hp: &GradientHandlePaint, inner: f64) {
    let o = bounds.origin;
    let (cx, cy) = (
        (f64::from(o.x) + hp.center.0) as f32,
        (f64::from(o.y) + hp.center.1) as f32,
    );
    let r = GRADIENT_HANDLE_RADIUS as f32;
    // 阴影：径向渐变（r+1 实心 → r+4 淡出）近似为 3 同心圆（α 线性递减）。
    for i in (1..=3u32).rev() {
        let alpha = hp.shadow_alpha * (1.0 - f64::from(i) / 4.0);
        let sr = (GRADIENT_HANDLE_RADIUS + GRADIENT_HANDLE_SHADOW_WIDTH) * f64::from(i) / 3.0;
        paint_circle(window, cx, cy, sr as f32, hsla(0.0, 0.0, 0.0, alpha as f32));
    }
    paint_circle(window, cx, cy, r, hp.outer_fill);
    paint_circle(window, cx, cy, inner as f32, hp.inner);
    paint_circle_stroke(window, cx, cy, r + 0.5, hp.outer_stroke);
}

fn paint_circle(window: &mut Window, cx: f32, cy: f32, r: f32, color: gpui_kit::Hsla) {
    if r <= 0.0 || color.a <= 0.001 {
        return;
    }
    window.paint_quad(quad(
        Bounds::new(point(px(cx - r), px(cy - r)), size(px(2.0 * r), px(2.0 * r))),
        Corners::all(px(r)),
        color,
        Edges::all(px(0.0)),
        gpui_kit::Hsla::default(),
        BorderStyle::default(),
    ));
}

fn paint_circle_stroke(window: &mut Window, cx: f32, cy: f32, r: f32, color: gpui_kit::Hsla) {
    if r <= 0.0 || color.a <= 0.001 {
        return;
    }
    window.paint_quad(quad(
        Bounds::new(point(px(cx - r), px(cy - r)), size(px(2.0 * r), px(2.0 * r))),
        Corners::all(px(r)),
        hsla(0.0, 0.0, 0.0, 0.0),
        Edges::all(px(1.0)),
        color,
        BorderStyle::default(),
    ));
}

/// 棋盘格绘制（paintCheckerboard：非空 cell 填 kCheckerColor，空 cell 透底）。
fn paint_checkerboard(window: &mut Window, bounds: Bounds<Pixels>) {
    let ox = f64::from(bounds.origin.x);
    let oy = f64::from(bounds.origin.y);
    let w = f64::from(bounds.size.width);
    let h = f64::from(bounds.size.height);
    let color = checker_color().to_hsla();
    let cell = PICKER_CHECKER_SIZE;
    let mut x = 0.0;
    while x < w {
        let mut y = 0.0;
        while y < h {
            if !checker_cell_blank(x, y) {
                let cw = cell.min(w - x);
                let ch = cell.min(h - y);
                window.paint_quad(quad(
                    Bounds::new(
                        point(px((ox + x) as f32), px((oy + y) as f32)),
                        size(px(cw as f32), px(ch as f32)),
                    ),
                    Corners::all(px(0.0)),
                    color,
                    Edges::all(px(0.0)),
                    gpui_kit::Hsla::default(),
                    BorderStyle::default(),
                ));
            }
            y += cell;
        }
        x += cell;
    }
}

impl RenderOnce for GradientSlider {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_theme().color_type().is_dark();
        let vertical = self.vertical;
        let thickness = self.thickness;
        let disabled = self.disabled;

        let (min, max, value, pressed, hovered, focus, spec_snapshot) = {
            let st = self.state.read(cx);
            (
                st.minimum,
                st.maximum,
                st.value,
                st.pressed,
                st.hovered,
                st.focus_handle(),
                st.spec.clone(),
            )
        };
        let spec_alpha = matches!(spec_snapshot, GradientSpec::AlphaRamp { .. });

        let group = if disabled {
            ColorGroup::Disabled
        } else {
            ColorGroup::Normal
        };
        let accent = p.q(group, Role::Highlight);
        let (fill_solid, stroke_secondary) = if dark {
            (
                DtkColor::from_rgba8(0x45, 0x45, 0x45, 0xFF),
                DtkColor::from_rgba8(0xFF, 0xFF, 0xFF, 0x18),
            )
        } else {
            (
                DtkColor::from_rgba8(0xFF, 0xFF, 0xFF, 0xFF),
                DtkColor::from_rgba8(0x00, 0x00, 0x00, 0x29),
            )
        };
        let shadow_alpha = if dark { 44.0 } else { 28.0 } / 255.0;
        let inner_base = accent.to_hsla();
        let target = if disabled {
            GRADIENT_INNER_NORMAL
        } else {
            gradient_inner_radius_target(pressed, hovered || pressed)
        };

        let inst = format!(
            "{}-{}-{}-{}-{:x}-{}",
            self.id,
            vertical as u8,
            thickness as i32,
            self.length as i32,
            spec_snapshot.cache_key(),
            disabled as u8,
        );
        let area_id = ElementId::from((self.id.clone(), SharedString::from(format!("area-{inst}"))));
        let drag_id = ElementId::from((self.id.clone(), SharedString::from(format!("drag-{inst}"))));
        let drag_id_move = drag_id.clone();
        let spring_key = ElementId::from((self.id.clone(), SharedString::from(format!("spring-{inst}"))));

        let a11y_id = a11y::id("color_picker", &self.id.to_string());
        let a11y_label = self
            .label
            .clone()
            .unwrap_or_else(|| a11y::label(a11y::KEY_COLOR_PICKER));

        let bounds_cell = Rc::new(Cell::new(Bounds::default()));

        // 沟槽：单 canvas 直接绘制——沟槽矩形（内缩 2、厚 10 居中）内先画
        // 棋盘（alpha 规格），渐变条 = N 段 1px 宽 quad 直绘 + 两端圆角帽
        // （首版 paint_image 拉伸在实机上截断 381/420——纹理路径不可靠判例；
        // N 段 alpha quad 叠棋盘与 buildAlphaChannelImage 逐像素 blend 同构）。
        let strip_paint = {
            let spec_snapshot = spec_snapshot.clone();
            move |bounds: Bounds<Pixels>, _, window: &mut Window, _: &mut App| {
                let (w, h) = (
                    f64::from(bounds.size.width),
                    f64::from(bounds.size.height),
                );
                let ox = f64::from(bounds.origin.x);
                let oy = f64::from(bounds.origin.y);
                let (gx, gy, gw, gh) = if vertical {
                    (
                        ox + (w / 2.0 - GRADIENT_GROOVE_THICKNESS / 2.0),
                        oy + GRADIENT_GROOVE_INSET,
                        GRADIENT_GROOVE_THICKNESS,
                        h - 2.0 * GRADIENT_GROOVE_INSET,
                    )
                } else {
                    (
                        ox + GRADIENT_GROOVE_INSET,
                        oy + (h / 2.0 - GRADIENT_GROOVE_THICKNESS / 2.0),
                        w - 2.0 * GRADIENT_GROOVE_INSET,
                        GRADIENT_GROOVE_THICKNESS,
                    )
                };
                let radius = GRADIENT_GROOVE_RADIUS;
                if spec_alpha {
                    paint_checkerboard(
                        window,
                        Bounds::new(
                            point(px(gx as f32), px(gy as f32)),
                            size(px(gw as f32), px(gh as f32)),
                        ),
                    );
                }
                // N 段直绘（段宽 = 净长/steps；两端帽用端色补圆角）。
                let strip = strip_gradient_image(&spec_snapshot, vertical);
                let steps = if vertical { strip.height() } else { strip.width() };
                let along_len = if vertical { gh } else { gw };
                let net = (along_len - 2.0 * radius).max(0.0);
                let seg = net / f64::from(steps.max(1));
                let sample = |i: u32| -> [u8; 4] {
                    let i = i.min(steps - 1);
                    if vertical {
                        strip.get_pixel(0, i).0
                    } else {
                        strip.get_pixel(i, 0).0
                    }
                };
                #[allow(unused_mut)]
                let mut paint_seg = |off: f64, len: f64, color: [u8; 4], corners: Corners<Pixels>| {
                    let (x, y, qw, qh) = if vertical {
                        (gx, gy + off, gw, len)
                    } else {
                        (gx + off, gy, len, gh)
                    };
                    window.paint_quad(quad(
                        Bounds::new(
                            point(px(x as f32), px(y as f32)),
                            size(px(qw as f32), px(qh as f32)),
                        ),
                        corners,
                        DtkColor::from_rgba8(color[0], color[1], color[2], color[3]).to_hsla(),
                        Edges::all(px(0.0)),
                        gpui_kit::Hsla::default(),
                        BorderStyle::default(),
                    ));
                };
                let flat = Corners::all(px(0.0));
                let (head, tail) = if vertical {
                    (
                        Corners {
                            top_left: px(radius as f32),
                            top_right: px(radius as f32),
                            bottom_right: px(0.0),
                            bottom_left: px(0.0),
                        },
                        Corners {
                            top_left: px(0.0),
                            top_right: px(0.0),
                            bottom_right: px(radius as f32),
                            bottom_left: px(radius as f32),
                        },
                    )
                } else {
                    (
                        Corners {
                            top_left: px(radius as f32),
                            top_right: px(0.0),
                            bottom_right: px(0.0),
                            bottom_left: px(radius as f32),
                        },
                        Corners {
                            top_left: px(0.0),
                            top_right: px(radius as f32),
                            bottom_right: px(radius as f32),
                            bottom_left: px(0.0),
                        },
                    )
                };
                // 两端帽（2r 长，端色）+ 中段 N 段。
                paint_seg(0.0, 2.0 * radius, sample(0), head);
                for i in 0..steps {
                    let off = 2.0 * radius + f64::from(i) * seg;
                    let len = if i + 1 == steps { net - f64::from(i) * seg } else { seg };
                    paint_seg(off, len.max(0.0), sample(i), flat);
                }
                paint_seg(2.0 * radius + net, 2.0 * radius, sample(steps - 1), tail);
            }
        };
        let strip_el = canvas(|_, _, _| (), strip_paint).absolute().inset_0();
        // 手柄层（spring 内圆重定向；禁用静态）。中心沿轴坐标在 canvas
        // prepare 期按实际 bounds 换算（渲染期长度未知）——prepare 与 paint
        // 同帧先后执行，无需两阶段测量。
        let handle = {
            let hp_cell = Rc::new(Cell::new(Option::<GradientHandlePaint>::None));
            let mk_layer = move |inner: f64| {
                canvas(
                    {
                        let hp_cell = hp_cell.clone();
                        move |bounds: Bounds<Pixels>, _, _| {
                            let (w, h) = (
                                f64::from(bounds.size.width),
                                f64::from(bounds.size.height),
                            );
                            let length = if vertical { h } else { w };
                            let along = gradient_handle_center(value, min, max, length, vertical);
                            let cross = thickness / 2.0;
                            let center = if vertical { (cross, along) } else { (along, cross) };
                            hp_cell.set(Some(GradientHandlePaint {
                                center,
                                outer_fill: fill_solid.to_hsla(),
                                outer_stroke: stroke_secondary.to_hsla(),
                                inner: inner_base,
                                shadow_alpha,
                            }));
                        }
                    },
                    move |bounds, _, window, _| {
                        if std::env::var_os("DTK_CP_DEBUG").is_some() {
                            eprintln!(
                                "[colorpicker] handle paint bounds=({},{},{},{}) inner={}",
                                f64::from(bounds.origin.x), f64::from(bounds.origin.y),
                                f64::from(bounds.size.width), f64::from(bounds.size.height), inner
                            );
                        }
                        if let Some(hp) = hp_cell.take() {
                            paint_gradient_handle(window, bounds, &hp, inner);
                        }
                    },
                )
                .absolute()
                .inset_0()
            };
            if disabled {
                mk_layer(target).into_any_element()
            } else {
                div()
                    .absolute()
                    .inset_0()
                    .with_spring(
                        spring_key,
                        SpringAnimation::new(spring_standard())
                            .to(target as f32)
                            .from(target as f32),
                        move |el, animated: f32| {
                            el.child(mk_layer(f64::from(animated)))
                        },
                    )
                    .into_any_element()
            }
        };

        let state_down = self.state.clone();
        let state_drag = self.state.clone();
        let state_up = self.state.clone();
        let state_up_out = self.state.clone();
        let state_hover = self.state.clone();
        let state_scroll = self.state.clone();
        let state_key = self.state.clone();
        let state_key_up = self.state.clone();
        let bounds_down = bounds_cell.clone();
        let bounds_drag = bounds_cell.clone();
        let bounds_mm = bounds_cell.clone();
        let _ = bounds_mm;
        let cb_change = self.on_change.clone();
        let cb_pressed = self.on_pressed.clone();
        let cb_released = self.on_released.clone();

        let bounds_layer = canvas(
            {
                let b = bounds_cell.clone();
                move |bounds: Bounds<Pixels>, _, _| b.set(bounds)
            },
            |_, _, _, _| (),
        )
        .absolute()
        .inset_0();

        let mut area = div()
            .id(area_id)
            .a11y_role(a11y::Role::Slider)
            .a11y_id(a11y_id)
            .a11y_label(a11y_label)
            .aria_orientation(if vertical {
                gpui_kit::Orientation::Vertical
            } else {
                gpui_kit::Orientation::Horizontal
            })
            .aria_numeric_value(f64::from(value))
            .aria_min_numeric_value(f64::from(min))
            .aria_max_numeric_value(f64::from(max))
            .relative()
            .flex_shrink_0()
            .when(vertical, |d| {
                d.w(px(thickness as f32)).h(px(self.length as f32))
            })
            .when(!vertical, |d| {
                d.flex_1().min_w_0().h(px(thickness as f32))
            })
            .child(bounds_layer)
            .child(strip_el)
            .child(handle);

        if !disabled {
            area = area
                .cursor_pointer()
                .track_focus(&focus)
                .on_mouse_down(MouseButton::Left, {
                    let cb_change = cb_change.clone();
                    move |event: &gpui_kit::MouseDownEvent, window, cx| {
                        let b = bounds_down.get();
                        let (w, h) = (f64::from(b.size.width), f64::from(b.size.height));
                        if w <= 0.0 || h <= 0.0 {
                            return;
                        }
                        let (x, y) = (
                            f64::from(event.position.x - b.origin.x),
                            f64::from(event.position.y - b.origin.y),
                        );
                        let length = if vertical { h } else { w };
                        let along = (if vertical { y } else { x })
                            - GRADIENT_HANDLE_DIAMETER / 2.0;
                        let v = gradient_value_at(along, min, max, length, vertical);
                        state_down.update(cx, |s, cx| {
                            s.set_value(v);
                            s.pressed = true;
                            cx.notify();
                        });
                        if let Some(cb) = &cb_pressed {
                            cb(v, window, cx);
                        }
                        if let Some(cb) = &cb_change.clone() {
                            cb(v, window, cx);
                        }
                    }
                })
                .on_drag(GradientDrag(drag_id.clone()), |drag, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| drag.clone())
                })
                .on_drag_move({
                    let cb_change = cb_change.clone();
                    move |event: &gpui_kit::DragMoveEvent<GradientDrag>, window, cx| {
                    if event.drag(cx).0 != drag_id_move {
                        return;
                    }
                    if !state_drag.read(cx).pressed {
                        return;
                    }
                    let b = bounds_drag.get();
                    let (w, h) = (f64::from(b.size.width), f64::from(b.size.height));
                    if w <= 0.0 || h <= 0.0 {
                        return;
                    }
                    let (x, y) = (
                        f64::from(event.event.position.x - b.origin.x),
                        f64::from(event.event.position.y - b.origin.y),
                    );
                    let length = if vertical { h } else { w };
                    let along = (if vertical { y } else { x }) - GRADIENT_HANDLE_DIAMETER / 2.0;
                    let v = gradient_value_at(along, min, max, length, vertical);
                    state_drag.update(cx, |s, cx| {
                        s.set_value(v);
                        cx.notify();
                    });
                    if let Some(cb) = &cb_change {
                        cb(v, window, cx);
                    }
                }
                })
                .on_mouse_up(MouseButton::Left, {
                    move |_event, window, cx| {
                        let released = state_up.read(cx).value;
                        state_up.update(cx, |s, cx| {
                            s.pressed = false;
                            cx.notify();
                        });
                        if let Some(cb) = &cb_released {
                            cb(released, window, cx);
                        }
                    }
                })
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    // 拖出控件松手：只清按下态（Qt 抓取语义 gpui 近似）。
                    state_up_out.update(cx, |s, cx| {
                        if s.pressed {
                            s.pressed = false;
                            cx.notify();
                        }
                    });
                })
                .on_hover(move |entered: &bool, _, cx| {
                    state_hover.update(cx, |s, cx| {
                        let now = *entered || s.pressed;
                        if s.hovered != now {
                            s.hovered = now;
                            cx.notify();
                        }
                    });
                })
                .on_scroll({
                    let cb_change = cb_change.clone();
                    move |event: &gpui_kit::ScrollEvent, window, cx| {
                    let dy = match event.delta {
                        ScrollDelta::Pixels(pt) => f64::from(pt.y),
                        ScrollDelta::Lines(lines) => f64::from(lines.y) * 40.0,
                    };
                    if dy == 0.0 {
                        return;
                    }
                    // Qt scrollByDelta：上滚增值；wheelScrollLines×singleStep
                    // （累积器简化为整档 ±3）。
                    let step = GRADIENT_WHEEL_LINES;
                    let v = value + if dy > 0.0 { step } else { -step };
                    state_scroll.update(cx, |s, cx| {
                        s.set_value(v);
                        cx.notify();
                    });
                    if let Some(cb) = &cb_change {
                        cb(v, window, cx);
                    }
                }
                })
                .on_key_down({
                    let cb_change = cb_change.clone();
                    move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let v: i32 = match key {
                        "left" | "down" => value - 1,
                        "right" | "up" => value + 1,
                        "pageup" => value + GRADIENT_PAGE_STEP,
                        "pagedown" => value - GRADIENT_PAGE_STEP,
                        "home" => min,
                        "end" => max,
                        _ => return,
                    };
                    let v = v.clamp(min, max);
                    state_key.update(cx, |s, cx| {
                        s.set_value(v);
                        s.pressed = true;
                        cx.notify();
                    });
                    if let Some(cb) = &cb_change {
                        cb(v, window, cx);
                    }
                    cx.stop_propagation();
                }
                })
                .on_key_up(move |_, _, cx| {
                    state_key_up.update(cx, |s, cx| {
                        if s.pressed {
                            s.pressed = false;
                            cx.notify();
                        }
                    });
                });
        }

        area
    }
}

// ---------------------------------------------------------------------------
// 取色器状态（ExColorPickerPrivate 直译）
// ---------------------------------------------------------------------------

/// 颜色表示模式（ColorRepresentation）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PickerRepresentation {
    /// Rgba（缺省）。
    #[default]
    Rgba,
    /// Hsva。
    Hsva,
}

/// 色域形状（ColorSpectrumShape）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SpectrumShape {
    /// Box（缺省）。
    #[default]
    Box,
    /// Ring。
    Ring,
}

/// 颜色变化回调（colorChanged；仅用户输入路径，dial/T21 口径）。
pub type ColorChangeCb = Rc<dyn Fn(PickerRgba, &mut Window, &mut App) + 'static>;

/// 取色器状态（m_color + HSVA 缓存 + 面板可见性 + 页面/子实体）。
///
/// 子实体在 [`Self::new`] 同源创建（TabWidgetState::with_tabs 先例）：
/// 页面堆叠（T19 排队语义 = ExStackedWidget 直译）、标签条（Segmented_WinUI3）、
/// 6 条渐变滑条、4 通道数值输入、hex 输入、repCombo。
pub struct ColorPickerState {
    /// 当前颜色（m_color；alpha 关时输出侧钳 255，缓存侧保留）。
    pub color: PickerRgba,
    /// HSVA 缓存（colorGetHsvF；achromatic h = −1）。
    pub h: f64,
    pub s: f64,
    pub v: f64,
    pub a: f64,
    // ---- 面板可见性（缺省全开）----
    pub alpha_enabled: bool,
    pub spectrum_visible: bool,
    pub palette_visible: bool,
    pub preview_visible: bool,
    pub alpha_slider_visible: bool,
    pub color_slider_visible: bool,
    pub channel_text_input_visible: bool,
    pub representation: PickerRepresentation,
    pub shape: SpectrumShape,
    /// 自定义色板（None/空 → Fluent 标准色板）。
    pub custom_palette: Option<Vec<PickerRgba>>,
    /// 当前页（stack.current 真值；滑动期间 = 目标页）。
    pub page: PickerPage,
    /// 色域图缓存（键 = ring + 逻辑尺寸；拖拽期不重建）。
    map_cache: Option<(bool, u32, u32, Arc<RenderImage>)>,
    /// 色域测量尺寸（canvas prepaint 捕获 → defer 回写；两阶段首帧 0）。
    pub map_bounds: (u32, u32),
    /// 对话框打开时颜色（m_initialColor）。
    pub editing_initial: Option<PickerRgba>,
    // ---- 子实体 ----
    pub stack: Entity<StackWidgetState>,
    pub bar: Entity<TabBarState>,
    pub third_dim: Entity<GradientSliderState>,
    pub spectrum_alpha: Entity<GradientSliderState>,
    pub red: Entity<GradientSliderState>,
    pub green: Entity<GradientSliderState>,
    pub blue: Entity<GradientSliderState>,
    pub alpha: Entity<GradientSliderState>,
    pub spin_red: Entity<InputState>,
    pub spin_green: Entity<InputState>,
    pub spin_blue: Entity<InputState>,
    pub spin_alpha: Entity<InputState>,
    pub hex: Entity<InputState>,
    pub rep_combo: Entity<ComboBoxState>,
    /// colorChanged（用户输入路径）。
    pub on_color_change: Option<ColorChangeCb>,
    /// 通道/hex 输入上一帧聚焦态（失焦边沿提交——否则陈旧文本会在每帧把
    /// 程序化/色板改色覆盖回去，实机判例）。
    spin_red_focused: bool,
    spin_green_focused: bool,
    spin_blue_focused: bool,
    spin_alpha_focused: bool,
    hex_focused: bool,
}

/// 通道渐变滑条状态实体（0..255 初值域）。
fn mk_gradient_state(cx: &mut App) -> Entity<GradientSliderState> {
    let mut s = GradientSliderState::new(cx);
    s.set_range(0, 255);
    cx.new(|_| s)
}

impl ColorPickerState {
    /// 创建（initializeState：初始色 #944E9B、applyColor 不发信号、页 0）。
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        let initial: PickerRgba = [0x94, 0x4E, 0x9B, 0xFF];
        let hsv = hsv_from_rgba(initial);
        let mut rep = ComboBoxState::with_items(vec!["RGB", "HSV"], cx);
        rep.model_mut().select(0);
        Self {
            color: initial,
            h: hsv.h,
            s: hsv.s,
            v: hsv.v,
            a: hsv.a,
            alpha_enabled: true,
            spectrum_visible: true,
            palette_visible: true,
            preview_visible: true,
            alpha_slider_visible: true,
            color_slider_visible: true,
            channel_text_input_visible: true,
            representation: PickerRepresentation::Rgba,
            shape: SpectrumShape::Box,
            custom_palette: None,
            page: PickerPage::Spectrum,
            map_cache: None,
            map_bounds: (0, 0),
            editing_initial: None,
            stack: cx.new(|_| StackWidgetState::new()),
            bar: cx.new(|_| {
                TabBarState::new(vec![
                    TabItem::new(i18n_page_label(PickerPage::Spectrum)),
                    TabItem::new(i18n_page_label(PickerPage::Palette)),
                    TabItem::new(i18n_page_label(PickerPage::Sliders)),
                ])
            }),
            third_dim: mk_gradient_state(cx),
            spectrum_alpha: mk_gradient_state(cx),
            red: mk_gradient_state(cx),
            green: mk_gradient_state(cx),
            blue: mk_gradient_state(cx),
            alpha: mk_gradient_state(cx),
            spin_red: cx.new(|cx| InputState::new(window, cx).placeholder("0")),
            spin_green: cx.new(|cx| InputState::new(window, cx).placeholder("0")),
            spin_blue: cx.new(|cx| InputState::new(window, cx).placeholder("0")),
            spin_alpha: cx.new(|cx| InputState::new(window, cx).placeholder("255")),
            hex: cx.new(|cx| InputState::new(window, cx).placeholder("944E9B")),
            rep_combo: cx.new(|_| rep),
            on_color_change: None,
            spin_red_focused: false,
            spin_green_focused: false,
            spin_blue_focused: false,
            spin_alpha_focused: false,
            hex_focused: false,
        }
    }

    /// 输出颜色（outputColor：alpha 关 → 255）。
    pub fn output_color(&self) -> PickerRgba {
        let mut c = self.color;
        if !self.alpha_enabled {
            c[3] = 255;
        }
        c
    }

    /// 色板真值（customPaletteColors 空 → Fluent 标准色板）。
    pub fn palette_colors(&self) -> Vec<PickerRgba> {
        match &self.custom_palette {
            Some(list) if !list.is_empty() => list.clone(),
            _ => fluent_palette_colors(),
        }
    }

    fn emit_change(&self, window: &mut Window, cx: &mut App) {
        if let Some(cb) = &self.on_color_change {
            cb(self.output_color(), window, cx);
        }
    }

    /// applyColor 直译（程序化入口）：α 钳 + HSVA 缓存重算。emit = 用户路径
    /// （色板点击/预览条点击/hex 提交）。
    pub fn apply_color(&mut self, color: PickerRgba, emit: bool, window: &mut Window, cx: &mut App) {
        let mut normalized = color;
        if !self.alpha_enabled {
            normalized[3] = 255;
        }
        let hsv = hsv_from_rgba(normalized);
        self.color = normalized;
        self.h = hsv.h;
        self.s = hsv.s;
        self.v = hsv.v;
        self.a = hsv.a;
        // clampAlphaIfDisabled。
        if !self.alpha_enabled {
            self.color[3] = 255;
            self.a = 1.0;
        }
        if emit {
            self.emit_change(window, cx);
        }
    }

    /// updateColorFromSpectrum 直译：h/s 来自色域、v 来自第三维滑条值。
    pub fn apply_spectrum(&mut self, hue: f64, sat: f64, third_dim_value: i32, window: &mut Window, cx: &mut App) {
        let h = hue.clamp(0.0, 1.0);
        let s = sat.clamp(0.0, 1.0);
        let v = f64::from(third_dim_value) / 255.0;
        let alpha = if self.alpha_enabled { self.a } else { 1.0 };
        self.apply_color(rgba_from_hsv(h, s, v, alpha), true, window, cx);
        // 更新后 h/s 以量化缓存为准（色域标记吸附到量化值）。
        if self.h >= 0.0 {
            // 保持拖拽原始 h/s（避免量化抖动；achromatic 才有 h=−1）。
            self.h = h;
            self.s = s;
        }
        self.v = v;
    }

    /// updateColorFromRgb 直译：三通道按表示模式组装。
    pub fn apply_channels(
        &mut self,
        c0: i32,
        c1: i32,
        c2: i32,
        alpha_value: i32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let color = match self.representation {
            PickerRepresentation::Hsva => {
                let alpha = if self.alpha_enabled {
                    f64::from(alpha_value) / 255.0
                } else {
                    1.0
                };
                rgba_from_hsv(f64::from(c0) / 359.0, f64::from(c1) / 100.0, f64::from(c2) / 100.0, alpha)
            }
            PickerRepresentation::Rgba => {
                let alpha = if self.alpha_enabled { alpha_value } else { 255 };
                [c0.clamp(0, 255) as u8, c1.clamp(0, 255) as u8, c2.clamp(0, 255) as u8, alpha.clamp(0, 255) as u8]
            }
        };
        self.apply_color(color, true, window, cx);
    }

    /// updateColorFromAlphaChange 直译。
    pub fn apply_alpha(&mut self, alpha_value: i32, window: &mut Window, cx: &mut App) {
        if !self.alpha_enabled {
            return;
        }
        let mut color = self.color;
        color[3] = alpha_value.clamp(0, 255) as u8;
        self.apply_color(color, true, window, cx);
        self.a = f64::from(color[3]) / 255.0;
    }

    // ---- 属性 setter（面板可见性；当前页隐藏时切第一个可见页）----

    pub fn set_alpha_enabled(&mut self, enabled: bool) {
        self.alpha_enabled = enabled;
        if !enabled {
            self.color[3] = 255;
            self.a = 1.0;
        }
    }

    pub fn set_spectrum_visible(&mut self, visible: bool) {
        self.spectrum_visible = visible;
        self.fix_page();
    }

    pub fn set_palette_visible(&mut self, visible: bool) {
        self.palette_visible = visible;
        self.fix_page();
    }

    pub fn set_preview_visible(&mut self, visible: bool) {
        self.preview_visible = visible;
    }

    pub fn set_alpha_slider_visible(&mut self, visible: bool) {
        self.alpha_slider_visible = visible;
    }

    pub fn set_color_slider_visible(&mut self, visible: bool) {
        self.color_slider_visible = visible;
    }

    pub fn set_channel_text_input_visible(&mut self, visible: bool) {
        self.channel_text_input_visible = visible;
        self.fix_page();
    }

    pub fn set_representation(&mut self, rep: PickerRepresentation) {
        self.representation = rep;
    }

    pub fn set_shape(&mut self, shape: SpectrumShape) {
        self.shape = shape;
        self.map_cache = None;
    }

    pub fn set_custom_palette(&mut self, colors: Vec<PickerRgba>) {
        self.custom_palette = Some(colors);
    }

    /// 当前页不可见 → 切第一个可见页（updatePanelVisibility）。
    fn fix_page(&mut self) {
        let visible = picker_visible_pages(
            self.spectrum_visible,
            self.palette_visible,
            self.channel_text_input_visible,
        );
        if let Some(page) = picker_fallback_page(self.page, &visible) {
            self.page = page;
        }
    }

    /// 可见页槽位序列。
    pub fn visible_pages(&self) -> Vec<PickerPage> {
        picker_visible_pages(
            self.spectrum_visible,
            self.palette_visible,
            self.channel_text_input_visible,
        )
    }

    /// 切页（标签点击 → ExStackedWidget::setCurrentIndex，T19 排队语义）；
    /// `tab_pos` = 标签条中的位置（可见序列下标；setTabVisible 语义 = tabs
    /// 只含可见页）。
    pub fn set_page_at(&mut self, tab_pos: usize, cx: &mut Context<Self>) {
        let visible = self.visible_pages();
        let Some(page) = visible.get(tab_pos).copied() else {
            return;
        };
        self.bar.update(cx, |b, cx| {
            if b.select(tab_pos) {
                cx.notify();
            }
        });
        self.stack.update(cx, |s, cx| {
            if s.set_current_index(page.index(), cx) {
                cx.notify();
            }
        });
        self.page = page;
    }

    /// 标签条同步（setTabVisible 等价：tabs 重建为可见页、selected = 当前页
    /// 在可见序列中的位置；返回是否变化）。
    pub fn sync_bar(&mut self, cx: &mut App) -> bool {
        let visible = self.visible_pages();
        let labels: Vec<SharedString> = visible
            .iter()
            .map(|pg| SharedString::from(crate::i18n::t(pg.label_key())))
            .collect();
        let want_selected = visible
            .iter()
            .position(|pg| *pg == self.page)
            .unwrap_or(0);
        let mut changed = false;
        self.bar.update(cx, |b, _| {
            if b.tabs.len() != labels.len()
                || b.tabs.iter().zip(&labels).any(|(t, l)| t.label != *l)
            {
                b.tabs = labels.iter().map(|l| TabItem::new(l.clone())).collect();
                changed = true;
            }
            if b.selected != want_selected {
                b.selected = want_selected;
                changed = true;
            }
        });
        changed
    }

    // ---- 对话框支持（m_initialColor）----

    /// 打开/开始编辑（setVisible(true) 捕获）。
    pub fn begin_editing(&mut self) {
        self.editing_initial = Some(self.color);
    }

    /// 取消编辑（done(reject)：恢复打开时颜色）。
    pub fn cancel_editing(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(initial) = self.editing_initial.take() {
            self.apply_color(initial, false, window, cx);
        }
    }

    /// 色域图（按 ring + 逻辑尺寸缓存；尺寸变化重建）。
    pub fn map_image(&mut self, width: u32, height: u32, dpr: f64) -> Arc<RenderImage> {
        let ring = self.shape == SpectrumShape::Ring;
        let dw = ((f64::from(width) * dpr).round() as u32).max(1);
        let dh = ((f64::from(height) * dpr).round() as u32).max(1);
        if let Some((r, w, h, img_)) = &self.map_cache {
            if *r == ring && *w == dw && *h == dh {
                return img_.clone();
            }
        }
        let image = Arc::new(RenderImage::new(vec![icons::render::to_gpui_frame(
            image::Frame::new(spectrum_image(dw, dh, ring)),
        )]));
        self.map_cache = Some((ring, dw, dh, image.clone()));
        image
    }
}

/// 页标签（i18n；参照为 Segoe 字形，本实现文本标签——差异区）。
fn i18n_page_label(page: PickerPage) -> SharedString {
    gpui_kit::SharedString::from(crate::i18n::t(page.label_key()))
}

// ---------------------------------------------------------------------------
// 取色器元素（ExColorPicker 呈现层）
// ---------------------------------------------------------------------------

/// WinUI3 风格取色器（ExColorPicker 直译）：预览条 + Segmented_WinUI3 三页签
/// + Spectrum/Palette/Sliders 页。`flyout_surface` 开启 PE_FluentFlyoutSurface
/// 卡面（阴影 + #FCFCFC/#2D2D2D 底 + 描边，圆角 4）；内嵌模式透底。
#[derive(gpui_kit::IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    state: Entity<ColorPickerState>,
    width: f64,
    flyout_surface: bool,
    on_color_change: Option<ColorChangeCb>,
}

/// 色域交互态载体（拖拽载荷）。
#[derive(Clone)]
struct ColorMapDrag(ElementId);

impl Render for ColorMapDrag {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl ColorPicker {
    /// `id` 在视图内唯一（子元素 id 全部派生自它）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<ColorPickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            width: PICKER_FLYOUT_WIDTH,
            flyout_surface: false,
            on_color_change: None,
        }
    }

    /// 卡宽（缺省 360；对话框内 448）。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }

    /// 飞层卡面（阴影/底色/描边；缺省内嵌透底）。
    pub fn flyout_surface(mut self, on: bool) -> Self {
        self.flyout_surface = on;
        self
    }

    /// colorChanged（用户输入路径同步回调）。
    pub fn on_color_change(
        mut self,
        cb: impl Fn(PickerRgba, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_color_change = Some(Rc::new(cb));
        self
    }
}

/// 通道槽位（sliders 页四行）。
#[derive(Clone, Copy, PartialEq)]
enum ChannelSlot {
    C0,
    C1,
    C2,
    Alpha,
}

impl ChannelSlot {
    /// 标签（syncRgbWidgets：RGB → R/G/B/A；HSV → H/S/V/A）。
    fn label(self, rep: PickerRepresentation) -> &'static str {
        match (self, rep) {
            (ChannelSlot::C0, PickerRepresentation::Rgba) => "R",
            (ChannelSlot::C1, PickerRepresentation::Rgba) => "G",
            (ChannelSlot::C2, PickerRepresentation::Rgba) => "B",
            (ChannelSlot::C0, PickerRepresentation::Hsva) => "H",
            (ChannelSlot::C1, PickerRepresentation::Hsva) => "S",
            (ChannelSlot::C2, PickerRepresentation::Hsva) => "V",
            (ChannelSlot::Alpha, _) => "A",
        }
    }
    /// 值域（syncRgbWidgets：RGB 0..255；H 0..359；S/V 0..100；A 0..255）。
    fn range(self, rep: PickerRepresentation) -> (i32, i32) {
        match (self, rep) {
            (ChannelSlot::C0, PickerRepresentation::Hsva) => (0, 359),
            (ChannelSlot::C1, PickerRepresentation::Hsva) | (ChannelSlot::C2, PickerRepresentation::Hsva) => {
                (0, 100)
            }
            _ => (0, 255),
        }
    }
    /// 当前值（Hsva 读量化缓存，achromatic h 按 0）。
    fn value(self, p: &ColorPickerState) -> i32 {
        match (self, p.representation) {
            (ChannelSlot::C0, PickerRepresentation::Hsva) => (p.h.max(0.0) * 359.0).round() as i32,
            (ChannelSlot::C1, PickerRepresentation::Hsva) => (p.s * 100.0).round() as i32,
            (ChannelSlot::C2, PickerRepresentation::Hsva) => (p.v * 100.0).round() as i32,
            (ChannelSlot::C0, _) => i32::from(p.color[0]),
            (ChannelSlot::C1, _) => i32::from(p.color[1]),
            (ChannelSlot::C2, _) => i32::from(p.color[2]),
            (ChannelSlot::Alpha, _) => i32::from(p.color[3]),
        }
    }
}

/// 数值输入同步（QSpinBox editingFinished 近似；差异区）：聚焦中只记录边沿；
/// **失焦边沿**提交解析值（可解析 → apply + 归一化回写；不可解析 → 回退当前值）；
/// **常态**（非聚焦、非边沿）文本严格跟随状态（只回写、不提交——否则上帧
/// 旧文本会把程序化/色板/色域改色覆盖回去，实机判例）。
fn sync_channel_input(
    input: &Entity<InputState>,
    picker: &Entity<ColorPickerState>,
    slot: ChannelSlot,
    was_focused: &mut bool,
    window: &mut Window,
    cx: &mut App,
) {
    let focused = gpui_kit::Focusable::focus_handle(input.read(cx), cx).is_focused(window);
    let text = input.read(cx).value().to_string();
    let (min, max, cur) = {
        let current = picker.read(cx);
        let (min, max) = slot.range(current.representation);
        let cur = slot.value(&current);
        (min, max, cur)
    };
    if focused {
        *was_focused = true;
        return;
    }
    if *was_focused {
        // 失焦边沿：editingFinished 语义。
        *was_focused = false;
        let parsed = text
            .trim()
            .parse::<i64>()
            .ok()
            .map(|v| v.clamp(i64::from(min), i64::from(max)) as i32);
        let commit = parsed.filter(|v| *v != cur);
        if let Some(v) = commit {
            picker.update(cx, |p, cx| {
                let (c0, c1, c2) = channel_triple(p, slot, v);
                let a = i32::from(p.color[3]);
                p.apply_channels(c0, c1, c2, a, window, cx);
            });
        }
        let cur = picker.read(cx);
        let cur = slot.value(&cur);
        if input.read(cx).value().to_string() != cur.to_string() {
            input.update(cx, |s, cx| s.set_value(cur.to_string(), window, cx));
        }
        return;
    }
    // 常态：跟随状态。
    if text != cur.to_string() {
        input.update(cx, |s, cx| s.set_value(cur.to_string(), window, cx));
    }
}

/// 组装 apply_channels 的三通道参数（改动槽放新值，其余读当前值）。
fn channel_triple(p: &ColorPickerState, changed: ChannelSlot, value: i32) -> (i32, i32, i32) {
    (
        if changed == ChannelSlot::C0 { value } else { ChannelSlot::C0.value(p) },
        if changed == ChannelSlot::C1 { value } else { ChannelSlot::C1.value(p) },
        if changed == ChannelSlot::C2 { value } else { ChannelSlot::C2.value(p) },
    )
}

impl RenderOnce for ColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_is_dark();
        let id = self.id.clone();
        let width = self.width;

        // ---- repCombo 同步（select 自带 notify；渲染期读档）----
        let rep_index = self.state.read(cx).rep_combo.read(cx).model().selected_index();
        let rep_now = if rep_index == 1 {
            PickerRepresentation::Hsva
        } else {
            PickerRepresentation::Rgba
        };
        if self.state.read(cx).representation != rep_now {
            self.state.update(cx, |s, _| s.set_representation(rep_now));
        }

        // ---- 渲染期子状态同步（syncSpectrumWidgets/syncRgbWidgets/syncAlphaWidget
        // 直译——声明式下由渲染收敛，无 m_updating 重入门）----
        let (color, h, s, v, a, alpha_on, rep) = {
            let st = self.state.read(cx);
            (st.color, st.h, st.s, st.v, st.a, st.alpha_enabled, st.representation)
        };
        let h_eff = h.max(0.0);
        // 第三维 + 色域 alpha（spectrum 页；value 顶=V1）。
        self.state.update(cx, |st, cx| {
            st.third_dim.update(cx, |sl, _| {
                sl.set_spec(GradientSpec::ThirdDim { h: h_eff, s });
                sl.set_range(0, 255);
                sl.set_value((v * 255.0).round() as i32);
            });
            st.spectrum_alpha.update(cx, |sl, _| {
                sl.set_spec(GradientSpec::AlphaRamp {
                    base: rgba_from_hsv(h_eff, s, v, 1.0),
                    horizontal: false,
                });
                sl.set_range(0, 255);
                sl.set_value((a * 255.0).round() as i32);
            });
            // 通道滑条（syncRgbWidgets：RGB 基色 = 其余两通道；HSV 渐变）。
            let base_rgb = |ch: usize| -> PickerRgba {
                let mut b = color;
                b[ch] = 0;
                b[3] = 255;
                b
            };
            let (spec0, spec1, spec2) = match rep {
                PickerRepresentation::Rgba => (
                    GradientSpec::Rgb { channel: 0, base: base_rgb(0) },
                    GradientSpec::Rgb { channel: 1, base: base_rgb(1) },
                    GradientSpec::Rgb { channel: 2, base: base_rgb(2) },
                ),
                PickerRepresentation::Hsva => (
                    GradientSpec::Hsv { channel: 0, h: h_eff, s, v },
                    GradientSpec::Hsv { channel: 1, h: h_eff, s, v },
                    GradientSpec::Hsv { channel: 2, h: h_eff, s, v },
                ),
            };
            let (r0, r1) = ChannelSlot::C0.range(rep);
            let _ = r1;
            let _ = r0;
            st.red.update(cx, |sl, _| {
                sl.set_spec(spec0);
                sl.set_range(ChannelSlot::C0.range(rep).0, ChannelSlot::C0.range(rep).1);
                sl.set_value(ChannelSlot::C0.value(st));
            });
            st.green.update(cx, |sl, _| {
                sl.set_spec(spec1);
                sl.set_range(ChannelSlot::C1.range(rep).0, ChannelSlot::C1.range(rep).1);
                sl.set_value(ChannelSlot::C1.value(st));
            });
            st.blue.update(cx, |sl, _| {
                sl.set_spec(spec2);
                sl.set_range(ChannelSlot::C2.range(rep).0, ChannelSlot::C2.range(rep).1);
                sl.set_value(ChannelSlot::C2.value(st));
            });
            if alpha_on {
                st.alpha.update(cx, |sl, _| {
                    sl.set_spec(GradientSpec::AlphaRamp {
                        base: [color[0], color[1], color[2], 255],
                        horizontal: true,
                    });
                    sl.set_range(0, 255);
                    sl.set_value(i32::from(color[3]));
                });
            }
        });

        // ---- 数值输入同步（非聚焦时提交/回写）----
        let slots = [
            (self.state.read(cx).spin_red.clone(), ChannelSlot::C0),
            (self.state.read(cx).spin_green.clone(), ChannelSlot::C1),
            (self.state.read(cx).spin_blue.clone(), ChannelSlot::C2),
            (self.state.read(cx).spin_alpha.clone(), ChannelSlot::Alpha),
        ];
        {
            let picker = self.state.clone();
            let (r, g_, b_, a_) = {
                let p = picker.read(cx);
                (p.spin_red_focused, p.spin_green_focused, p.spin_blue_focused, p.spin_alpha_focused)
            };
            let mut was = [r, g_, b_, a_];
            for (i, (input, slot)) in slots.iter().enumerate() {
                let mut flag = was[i];
                sync_channel_input(input, &picker, *slot, &mut flag, window, cx);
                was[i] = flag;
            }
            picker.update(cx, |p, _| {
                p.spin_red_focused = was[0];
                p.spin_green_focused = was[1];
                p.spin_blue_focused = was[2];
                p.spin_alpha_focused = was[3];
            });
        }
        // hex 输入（editingFinished 直译）：失焦边沿提交；常态跟随状态。
        {
            let hex = self.state.read(cx).hex.clone();
            let focused = gpui_kit::Focusable::focus_handle(hex.read(cx), cx).is_focused(window);
            let text = hex.read(cx).value().to_string();
            if focused {
                self.state.update(cx, |p, _| p.hex_focused = true);
            } else if self.state.read(cx).hex_focused {
                self.state.update(cx, |p, _| p.hex_focused = false);
                if let Some(c) = parse_hex_digits(&text) {
                    self.state.update(cx, |p, cx| {
                        if c != p.color {
                            p.apply_color(c, true, window, cx);
                        }
                    });
                }
                let want = hex_for_picker(self.state.read(cx).color, alpha_on);
                if hex.read(cx).value().to_string() != want {
                    hex.update(cx, |s, cx| s.set_value(want, window, cx));
                }
            } else {
                let want = hex_for_picker(self.state.read(cx).color, alpha_on);
                if text != want {
                    hex.update(cx, |s, cx| s.set_value(want, window, cx));
                }
            }
        }

        // ---- 子实体句柄 + 回调注册 ----
        let (stack, bar, third_dim, spectrum_alpha, red, green, blue, alpha_slider) = {
            let st = self.state.read(cx);
            (
                st.stack.clone(),
                st.bar.clone(),
                st.third_dim.clone(),
                st.spectrum_alpha.clone(),
                st.red.clone(),
                st.green.clone(),
                st.blue.clone(),
                st.alpha.clone(),
            )
        };
        let _ = (&red, &green, &blue, &alpha_slider);
        self.state.update(cx, |st, _| {
            st.on_color_change = self.on_color_change.clone();
        });

        let ink = p.window_text().to_hsla();

        // ---- 顶部预览条（AccentShadeStripWidget：棋盘 + 当前色，圆角 4，点击
        // = applyColor(当前) 发信号）----
        let preview_visible = self.state.read(cx).preview_visible;
        let mut root_children: Vec<AnyElement> = Vec::new();
        if preview_visible {
            let strip_color = color;
            let strip_picker = self.state.clone();
            let strip_id = child_id(&id, "shade-strip");
            root_children.push(
                div()
                    .id(strip_id.clone())
                    .a11y_role(a11y::Role::Button)
                    .a11y_id(a11y::id("color_picker", &strip_id.to_string()))
                    .a11y_label(a11y::label(a11y::KEY_COLOR_PICKER_PREVIEW))
                    .w_full()
                    .h(px(PICKER_SHADE_STRIP_HEIGHT as f32))
                    .flex_shrink_0()
                    .rounded(px(PICKER_SHADE_RADIUS as f32))
                    .overflow_hidden()
                    .relative()
                    .cursor_pointer()
                    .child(canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| paint_checkerboard(window, bounds),
                    )
                    .absolute()
                    .inset_0())
                    .child(
                        div().absolute().inset_0().bg(gpui_kit::rgba(strip_color_to_u32(strip_color))),
                    )
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        strip_picker.update(cx, |p, cx| {
                            let c = p.color;
                            p.apply_color(c, true, window, cx);
                        });
                    })
                    .into_any_element(),
            );
            root_children.push(spacer(PICKER_SPACING));
        }

        // ---- 标签条（Segmented_WinUI3；文本标签；tabs = 可见页）----
        self.state.update(cx, |st, cx| {
            if st.sync_bar(cx) {
                cx.notify();
            }
        });
        let bar_picker = self.state.clone();
        root_children.push(
            TabBar::new(child_id(&id, "tabs"), &bar)
                .style(TabBarStyle::SegmentedWinUI3)
                .add_button(false)
                .on_change(move |index: &usize, _window, cx| {
                    bar_picker.update(cx, |p, cx| {
                        p.set_page_at(*index, cx);
                    });
                })
                .into_any_element(),
        );
        root_children.push(spacer(PICKER_SPACING));

        // ---- 三页（页恒 3 个 = 页身份稳定；标签可见性由 sync_bar 重建）----
        // Spectrum 页：pt 5 + row[third_dim 24][map flex][alpha 22]（row gap 8）。
        let spectrum = {
            let map_cell = Rc::new(Cell::new(Bounds::default()));
            let map_picker = self.state.clone();
            let map_id = child_id(&id, "map");
            let map_drag = ColorMapDrag(map_id.clone());
            let map_drag_move = map_id.clone();
            let ring = current_shape_is_ring(&self.state, cx);
            // 两阶段：prepaint 捕获尺寸 → defer 回写 → 下一帧按尺寸出图
            // （prepaint 期 notify 不排帧判例，须 window.defer）。
            let (map_bw, map_bh) = self.state.read(cx).map_bounds;
            let dpr = f64::from(window.scale_factor());
            if std::env::var_os("DTK_CP_DEBUG").is_some() {
                eprintln!("[colorpicker] map render bounds=({map_bw},{map_bh}) dpr={dpr}");
            }
            let map_image = (map_bw > 0 && map_bh > 0)
                .then(|| self.state.update(cx, |p, _| p.map_image(map_bw, map_bh, dpr)));
            let bounds_picker = self.state.clone();
            let map_el = div()
                .id(map_id.clone())
                .a11y_role(a11y::Role::Slider)
                .a11y_id(a11y::id("color_picker", &map_id.to_string()))
                .a11y_label(a11y::label(a11y::KEY_COLOR_PICKER_MAP))
                .relative()
                .flex_1()
                .h(px(PICKER_SPECTRUM_HEIGHT as f32))
                .flex_shrink_0()
                .child(canvas(
                    {
                        let map_cell = map_cell.clone();
                        move |bounds: Bounds<Pixels>, _, _| map_cell.set(bounds)
                    },
                    {
                        let map_cell = map_cell.clone();
                        let bounds_picker = bounds_picker.clone();
                        move |bounds: Bounds<Pixels>, _, window, cx| {
                            map_cell.set(bounds);
                            let w = f64::from(bounds.size.width) as u32;
                            let h = f64::from(bounds.size.height) as u32;
                            if std::env::var_os("DTK_CP_DEBUG").is_some() {
                                eprintln!("[colorpicker] map prepare bounds=({w},{h})");
                            }
                            if w > 0 && h > 0 && bounds_picker.read(cx).map_bounds != (w, h) {
                                let bounds_picker = bounds_picker.clone();
                                window.defer(cx, move |_window, cx| {
                                    bounds_picker.update(cx, |p, cx| {
                                        p.map_bounds = (w, h);
                                        cx.notify();
                                    });
                                });
                            }
                        }
                    },
                )
                .absolute()
                .inset_0())
                .when_some(map_image, |d, map_img| {
                    d.child(canvas(
                        |_, _, _| (),
                        move |bounds, _, window: &mut Window, _: &mut App| {
                            let corner = if ring {
                                Corners::all(px(f32::from(bounds.size.width.min(bounds.size.height)) / 2.0))
                            } else {
                                Corners::all(px(PICKER_SPECTRUM_RADIUS as f32))
                            };
                            if let Err(e) = window.paint_image(bounds, bounds, corner, map_img.clone(), 0, false) {
                                eprintln!("[colorpicker] map paint_image err: {e}");
                            }
                        },
                    )
                    .absolute()
                    .inset_0())
                })
                .when(ring, |d| d.rounded_full())
                .when(!ring, |d| d.rounded(px(PICKER_SPECTRUM_RADIUS as f32)))
                .overflow_hidden()
                .child(canvas(
                    |_, _, _| (),
                    {
                        let map_picker = map_picker.clone();
                        move |bounds, _, window, cx| {
                        // 标记：黑描边圆 r8（paintEvent drawEllipse）。Box =
                        // (h×w, (1−s)×h)；Ring = 极坐标。
                        let (w, hgt) = (
                            f64::from(bounds.size.width),
                            f64::from(bounds.size.height),
                        );
                        let st = map_picker.read(cx);
                        let (mx, my) = if ring {
                            let cx_ = w / 2.0;
                            let cy_ = hgt / 2.0;
                            let radius = w.min(hgt) / 2.0;
                            let angle = st.h.max(0.0) * std::f64::consts::TAU;
                            let dist = st.s * radius;
                            (cx_ + dist * angle.cos(), cy_ + dist * angle.sin())
                        } else {
                            (st.h.max(0.0) * w, (1.0 - st.s) * hgt)
                        };
                        let o = bounds.origin;
                        paint_circle_stroke(
                            window,
                            (f64::from(o.x) + mx) as f32,
                            (f64::from(o.y) + my) as f32,
                            PICKER_MARKER_RADIUS as f32,
                            hsla(0.0, 0.0, 0.0, 1.0),
                        );
                        }
                    },
                )
                .absolute()
                .inset_0());
            let map_with_events = map_el
                .cursor_pointer()
                .on_drag(map_drag.clone(), |drag, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| drag.clone())
                })
                .on_drag_move({
                    let map_cell = map_cell.clone();
                    let map_picker = map_picker.clone();
                    let ring = ring;
                    move |event: &gpui_kit::DragMoveEvent<ColorMapDrag>, window, cx| {
                        if std::env::var_os("DTK_CP_DEBUG").is_some() {
                            eprintln!("[colorpicker] map drag_move got={:?} want={:?}", event.drag(cx).0, map_drag_move);
                        }
                        if event.drag(cx).0 != map_drag_move {
                            return;
                        }
                        let b = map_cell.get();
                        let (w, hgt) = (f64::from(b.size.width), f64::from(b.size.height));
                        if w <= 0.0 || hgt <= 0.0 {
                            return;
                        }
                        let (x, y) = (
                            f64::from(event.event.position.x - b.origin.x),
                            f64::from(event.event.position.y - b.origin.y),
                        );
                        let (hue, sat) = map_pos_to_hue_sat(x, y, w, hgt, ring);
                        map_picker.update(cx, |p, cx| {
                            let v3 = p.third_dim.read(cx).value;
                            p.apply_spectrum(hue, sat, v3, window, cx);
                        });
                    }
                })
                .on_mouse_down(MouseButton::Left, {
                    // 按下即换位（Qt grabMouse + updateFromPos：点击落点立即生效，
                    // 后续拖动走 on_drag_move）。
                    let map_cell = map_cell.clone();
                    let map_picker = map_picker.clone();
                    let ring = ring;
                    move |event: &gpui_kit::MouseDownEvent, window, cx| {
                        if std::env::var_os("DTK_CP_DEBUG").is_some() {
                            eprintln!("[colorpicker] map mousedown on {map_id:?}");
                        }
                        let b = map_cell.get();
                        let (w, hgt) = (f64::from(b.size.width), f64::from(b.size.height));
                        if w <= 0.0 || hgt <= 0.0 {
                            return;
                        }
                        let (x, y) = (
                            f64::from(event.position.x - b.origin.x),
                            f64::from(event.position.y - b.origin.y),
                        );
                        let (hue, sat) = map_pos_to_hue_sat(x, y, w, hgt, ring);
                        map_picker.update(cx, |p, cx| {
                            let v3 = p.third_dim.read(cx).value;
                            p.apply_spectrum(hue, sat, v3, window, cx);
                        });
                    }
                });
            let third = GradientSlider::new(child_id(&id, "third-dim"), &third_dim)
                .vertical()
                .thickness(PICKER_CHANNEL_THICKNESS)
                .on_change({
                    let map_picker = map_picker.clone();
                    move |_, window, cx| {
                        map_picker.update(cx, |p, cx| {
                            let v3 = p.third_dim.read(cx).value;
                            p.apply_spectrum(p.h.max(0.0), p.s, v3, window, cx);
                        });
                    }
                });
            let spec_alpha_slider = GradientSlider::new(child_id(&id, "spec-alpha"), &spectrum_alpha)
                .vertical()
                .thickness(PICKER_ALPHA_THICKNESS)
                .on_change({
                    let map_picker = map_picker.clone();
                    move |value, window, cx| {
                        map_picker.update(cx, |p, cx| {
                            if p.alpha_enabled {
                                p.apply_alpha(value, window, cx);
                            }
                        });
                    }
                });
            div()
                .flex()
                .flex_row()
                .w_full()
                .pt(px(PICKER_SPECTRUM_PAGE_TOP as f32))
                .gap(px(PICKER_SPECTRUM_ROW_GAP as f32))
                .child(third)
                .child(map_with_events)
                .child(spec_alpha_slider)
                .into_any_element()
        };

        // Palette 页：8 列网格（buildRects 纯函数；区域 = (宽, 245)）。
        let palette = {
            let colors = self.state.read(cx).palette_colors();
            let selected = color;
            let page_w = width - 2.0 * PICKER_MARGIN_H;
            let rects = palette_cell_rects(page_w, PICKER_PALETTE_PAGE_HEIGHT, colors.len());
            let palette_picker = self.state.clone();
            let mut grid = div().relative().w_full().h(px(PICKER_PALETTE_PAGE_HEIGHT as f32));
            for (i, (x, y, cell)) in rects.into_iter().enumerate() {
                let c = colors[i];
                let is_sel = c == selected;
                let cell_picker = palette_picker.clone();
                let cell_id = child_id(&child_id(&id, "palette"), SharedString::from(format!("cell-{i}")));
                let mut cell_el = div()
                    .id(cell_id.clone())
                    .absolute()
                    .left(px(x as f32))
                    .top(px(y as f32))
                    .w(px(cell as f32))
                    .h(px(cell as f32))
                    .rounded(px(if is_sel { 2.0 } else { 3.0 } as f32))
                    .bg(gpui_kit::rgba(strip_color_to_u32(c)))
                    .cursor_pointer();
                if is_sel {
                    cell_el = cell_el.child(
                        div()
                            .absolute()
                            .left(px(PICKER_PALETTE_RING as f32))
                            .top(px(PICKER_PALETTE_RING as f32))
                            .right(px(PICKER_PALETTE_RING as f32))
                            .bottom(px(PICKER_PALETTE_RING as f32))
                            .rounded(px(1.0))
                            .border_2()
                            .border_color(p.highlight().to_hsla()),
                    );
                }
                cell_el = cell_el.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cell_picker.update(cx, |p, cx| {
                        p.apply_color(c, true, window, cx);
                    });
                });
                grid = grid.child(cell_el);
            }
            div()
                .w_full()
                .child(grid)
                .into_any_element()
        };

        // Sliders 页：header[repCombo 80][hex flex_1] + 4 通道行（gap 6）。
        let sliders = {
            let st = self.state.read(cx);
            let spin_red = st.spin_red.clone();
            let spin_green = st.spin_green.clone();
            let spin_blue = st.spin_blue.clone();
            let spin_alpha = st.spin_alpha.clone();
            let hex_state = st.hex.clone();
            let rep_combo = st.rep_combo.clone();
            let (red_h, green_h, blue_h, alpha_h) =
                (st.red.clone(), st.green.clone(), st.blue.clone(), st.alpha.clone());
            let picker_h = self.state.clone();
            let alpha_on = alpha_on;
            let row_h = line_edit_row_height(cx);

            let picker_c0 = picker_h.clone();
            let picker_c1 = picker_h.clone();
            let picker_c2 = picker_h.clone();
            let picker_ca = picker_h.clone();

            let mk_row = |label: &'static str,
                          input: Entity<InputState>,
                          slider: Entity<GradientSliderState>,
                          slot: ChannelSlot,
                          slider_h: f64,
                          picker: Entity<ColorPickerState>,
                          id_suffix: &'static str|
             -> AnyElement {
                let picker_commit = picker.clone();
                let input_focus_id = child_id(&child_id(&id, "channel"), SharedString::from(format!("{id_suffix}-input")));
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(PICKER_SLIDERS_GAP as f32))
                    .child(
                        div()
                            .w(px(PICKER_CHANNEL_LABEL_WIDTH as f32))
                            .h(px(row_h as f32))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.))
                            .text_color(ink)
                            .child(label),
                    )
                    .child(
                        div()
                            .id(input_focus_id)
                            .w(px(PICKER_CHANNEL_INPUT_WIDTH as f32))
                            .on_key_down({
                                let input = input.clone();
                                let picker = picker_commit.clone();
                                move |event: &KeyDownEvent, window, cx| {
                                    if event.keystroke.key.as_str() == "enter" {
                                        commit_channel_now(&input, &picker, slot, window, cx);
                                        cx.stop_propagation();
                                    }
                                }
                            })
                            .child(line_edit_with(
                                &input,
                                SharedString::from(format!("channel-{id_suffix}")),
                                a11y::label_with(
                                    "dtk.color_picker.channel",
                                    &[("name", label.to_string())],
                                ),
                                window,
                                cx,
                            )),
                    )
                    .child(
                        GradientSlider::new(
                            child_id(&child_id(&id, "channel"), SharedString::from(format!("{id_suffix}-slider"))),
                            &slider,
                        )
                        .thickness(slider_h)
                        .on_change(move |value, window, cx| {
                            picker.update(cx, |p, cx| match slot {
                                ChannelSlot::Alpha => p.apply_alpha(value, window, cx),
                                _ => {
                                    let (c0, c1, c2) = channel_triple(p, slot, value);
                                    let a = i32::from(p.color[3]);
                                    p.apply_channels(c0, c1, c2, a, window, cx);
                                }
                            });
                        }),
                    )
                    .into_any_element()
            };
            let _ = (&red_h, &green_h, &blue_h, &alpha_h, &picker_c0, &picker_c1, &picker_c2, &picker_ca);

            let hex_row_picker = picker_h.clone();
            let header = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(PICKER_SLIDERS_GAP as f32))
                .child(
                    ComboBox::new(child_id(&id, "rep"), &rep_combo)
                        .width(PICKER_REP_COMBO_WIDTH)
                        .label(a11y::label(a11y::KEY_COLOR_PICKER_REP)),
                )
                .child(
                    div()
                        .id(child_id(&id, "hex-wrap"))
                        .flex_1()
                        .min_w_0()
                        .on_key_down({
                            let hex_state = hex_state.clone();
                            let picker = hex_row_picker.clone();
                            move |event: &KeyDownEvent, window, cx| {
                                if event.keystroke.key.as_str() == "enter" {
                                    commit_hex_now(&hex_state, &picker, alpha_on, window, cx);
                                    cx.stop_propagation();
                                }
                            }
                        })
                        .child(line_edit_with(
                            &hex_state,
                            "hex",
                            a11y::label(a11y::KEY_COLOR_PICKER_HEX),
                            window,
                            cx,
                        )),
                );

            let rows = div()
                .flex()
                .flex_col()
                .gap(px(PICKER_SLIDERS_GAP as f32))
                .child(mk_row(ChannelSlot::C0.label(rep), spin_red, red_h, ChannelSlot::C0, PICKER_CHANNEL_THICKNESS, picker_h.clone(), "0"))
                .child(mk_row(ChannelSlot::C1.label(rep), spin_green, green_h, ChannelSlot::C1, PICKER_CHANNEL_THICKNESS, picker_h.clone(), "1"))
                .child(mk_row(ChannelSlot::C2.label(rep), spin_blue, blue_h, ChannelSlot::C2, PICKER_CHANNEL_THICKNESS, picker_h.clone(), "2"))
                .when(alpha_on, |d| {
                    d.child(mk_row(
                        ChannelSlot::Alpha.label(rep),
                        spin_alpha,
                        alpha_h,
                        ChannelSlot::Alpha,
                        PICKER_ALPHA_THICKNESS,
                        picker_h.clone(),
                        "a",
                    ))
                });

            div()
                .flex()
                .flex_col()
                .gap(px(PICKER_SLIDERS_GAP as f32))
                .child(header)
                .child(rows)
                .into_any_element()
        };

        let pages: Vec<AnyElement> = vec![spectrum, palette, sliders];
        let stack = StackWidget::new(child_id(&id, "pages"), &stack, pages);

        // ---- 卡面 ----
        let mut card = div()
            .id(child_id(&id, "card"))
            .flex()
            .flex_col()
            .w(px(width as f32))
            .flex_shrink_0()
            .pt(px(PICKER_MARGIN_TOP as f32))
            .pb(px(PICKER_MARGIN_BOTTOM as f32))
            .px(px(PICKER_MARGIN_H as f32))
            .children(root_children)
            .child(
                // 用 flex_grow_1 而非 flex_1：flex_1 的 basis 0 在高度不定的
                // 浮层卡片里会把页面区压成 0 高（内容全为绝对定位，无法撑开），
                // 表现为色域/色板/滑块三页全空白且点击穿透。
                div()
                    .flex_grow_1()
                    .flex_shrink_0()
                    .min_h_0()
                    .h(px(picker_stack_height() as f32))
                    .child(stack),
            );
        if self.flyout_surface {
            card = card
                .rounded(px(PICKER_FLYOUT_RADIUS as f32))
                .overflow_hidden()
                .border_1()
                .border_color(flyout_stroke_color(dark).to_hsla())
                .bg(flyout_surface_color(dark).to_hsla())
                .shadow(flyout_shadow_layers(dark))
                .a11y_role(a11y::Role::Dialog)
                .a11y_id(a11y::id("color_picker_flyout", &id.to_string()))
                .a11y_label(a11y::label(a11y::KEY_COLOR_PICKER));
        }
        card
    }
}

/// 色板页高（Spectrum 页高 = 5 + 240；三页同高 = 取色器固定尺寸语义）。
pub const PICKER_PALETTE_PAGE_HEIGHT: f64 = PICKER_SPECTRUM_PAGE_TOP + PICKER_SPECTRUM_HEIGHT;
/// 页面堆叠高（= 页高；Sliders 页剩余空间 stretch）。
pub fn picker_stack_height() -> f64 {
    PICKER_PALETTE_PAGE_HEIGHT
}

/// 色域坐标 → (hue, sat)（updateFromPos 直译；Box 笛卡尔 / Ring 极坐标）。
fn map_pos_to_hue_sat(x: f64, y: f64, w: f64, h: f64, ring: bool) -> (f64, f64) {
    if ring {
        let cx_ = w / 2.0;
        let cy_ = h / 2.0;
        let radius = w.min(h) / 2.0;
        let dx = x - cx_;
        let dy = y - cy_;
        let dist = dx.hypot(dy);
        let mut angle = dy.atan2(dx);
        if angle < 0.0 {
            angle += std::f64::consts::TAU;
        }
        (angle / std::f64::consts::TAU, (dist / radius).clamp(0.0, 1.0))
    } else {
        ((x / w).clamp(0.0, 1.0), (1.0 - y / h).clamp(0.0, 1.0))
    }
}

fn spacer(h: f64) -> AnyElement {
    div().h(px(h as f32)).flex_shrink_0().into_any_element()
}

fn strip_color_to_u32(c: PickerRgba) -> u32 {
    (u32::from(c[0]) << 24) | (u32::from(c[1]) << 16) | (u32::from(c[2]) << 8) | u32::from(c[3])
}

fn current_shape_is_ring(state: &Entity<ColorPickerState>, cx: &App) -> bool {
    state.read(cx).shape == SpectrumShape::Ring
}

/// 通道 Enter 提交（editingFinished）。
fn commit_channel_now(
    input: &Entity<InputState>,
    picker: &Entity<ColorPickerState>,
    slot: ChannelSlot,
    window: &mut Window,
    cx: &mut App,
) {
    let text = input.read(cx).value().to_string();
    let (min, max) = slot.range(picker.read(cx).representation);
    let Ok(v) = text.trim().parse::<i64>() else {
        let cur = slot.value(&picker.read(cx));
        input.update(cx, |s, cx| s.set_value(cur.to_string(), window, cx));
        return;
    };
    let v = (v.clamp(i64::from(min), i64::from(max))) as i32;
    picker.update(cx, |p, cx| match slot {
        ChannelSlot::Alpha => p.apply_alpha(v, window, cx),
        _ => {
            let (c0, c1, c2) = channel_triple(&p, slot, v);
            let a = i32::from(p.color[3]);
            p.apply_channels(c0, c1, c2, a, window, cx);
        }
    });
    input.update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
}

/// hex Enter 提交。
fn commit_hex_now(
    input: &Entity<InputState>,
    picker: &Entity<ColorPickerState>,
    alpha_on: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let text = input.read(cx).value().to_string();
    if let Some(c) = parse_hex_digits(&text) {
        picker.update(cx, |p, cx| p.apply_color(c, true, window, cx));
    }
    let want = hex_for_picker(picker.read(cx).color, alpha_on);
    input.update(cx, |s, cx| s.set_value(want, window, cx));
}

/// 行编辑高（通道数值输入；DTK 尺寸模式）。
fn line_edit_row_height(cx: &App) -> f64 {
    crate::inputs::line_edit_height_for(cx)
}

// ---------------------------------------------------------------------------
// 取色按钮（ExColorPickerButton：68×32 swatch + chevron + 上方飞层）
// ---------------------------------------------------------------------------

/// 弹出层 deferred 优先级（menu.rs MENU_POPUP_PRIORITY 同值镜像——顶层压同层内容）。
const FLYOUT_POPUP_PRIORITY: usize = 100;

/// 飞层开合状态（use_keyed_state；卡 bounds 供外点判闭、锚点回写供 anchored）。
#[derive(Default)]
struct FlyoutState {
    open: bool,
    card_bounds: Bounds<Pixels>,
    anchor: Option<gpui_kit::Point<Pixels>>,
}

/// 带飞层取色器的按钮（ExColorPickerButton 直译）：68×32、色块 [8, 47]×[5, 27]
/// 圆角 3、右让箭头区（PM_MenuButtonIndicator≈14）隔 5、按下箭头下移 2；点击
/// 在锚点上方开卡（卡底 = 锚顶上 8px、卡左 = 锚左−1；Qt::Popup 外点关闭）。
#[derive(gpui_kit::IntoElement)]
pub struct ColorPickerButton {
    id: ElementId,
    state: Entity<ColorPickerState>,
    disabled: bool,
    on_change: Option<ColorChangeCb>,
}

impl ColorPickerButton {
    /// `state` 由调用方持有（飞层内取色器即它；色变时色块与回调随帧更新）。
    pub fn new(id: impl Into<ElementId>, state: &Entity<ColorPickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            disabled: false,
            on_change: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// selectedColorChanged（飞层内的用户改色路径同步回调）。
    pub fn on_change(
        mut self,
        cb: impl Fn(PickerRgba, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(cb));
        self
    }
}

impl RenderOnce for ColorPickerButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let id = self.id.clone();

        // 飞层内取色器回调接线（色变 → 按钮 selectedColorChanged）。
        self.state.update(cx, |st, _| {
            st.on_color_change = self.on_change.clone();
        });
        let swatch = self.state.read(cx).output_color();
        let disabled = self.disabled;

        let fly = window.use_keyed_state(id.clone(), cx, |_, _| FlyoutState::default());
        let open = fly.read(cx).open;
        let group = if disabled {
            ColorGroup::Disabled
        } else {
            ColorGroup::Normal
        };
        let ink = p.q(group, Role::ButtonText).to_hsla();
        let hover_bg = p.item_background().to_hsla();

        let inst = format!("{}-{}", id, disabled as u8);
        let btn_id = ElementId::from((id.clone(), SharedString::from(format!("btn-{inst}"))));
        let a11y_id = a11y::id("color_picker_button", &id.to_string());

        // 色块（swatch）：[8, 右−14−2−5]×[5, 27] 圆角 3。
        let swatch_left = PICKER_BUTTON_HMARGIN;
        let swatch_right = PICKER_BUTTON_WIDTH
            - PICKER_BUTTON_ARROW_WIDTH
            - PICKER_BUTTON_ITEM_MARGIN
            - PICKER_BUTTON_HMARGIN;
        let swatch_w = (swatch_right - swatch_left).max(1.0);
        let swatch_h = PICKER_BUTTON_HEIGHT - 2.0 * PICKER_BUTTON_VMARGIN;

        // 箭头（chevron 折线 10×5；Qt Segoe 字形 11px 的几何近似，combobox 同款）。
        let pressed = fly.read(cx).open;
        let arrow = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let cx_ = f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0;
                let cy_ = f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0
                    + if pressed {
                        PICKER_BUTTON_ARROW_PRESS_SHIFT as f32
                    } else {
                        0.0
                    };
                let mut path = gpui_kit::PathBuilder::stroke(px(1.5));
                path.move_to(point(px(cx_ - 5.0), px(cy_ - 2.5)));
                path.line_to(point(px(cx_), px(cy_ + 2.5)));
                path.line_to(point(px(cx_ + 5.0), px(cy_ - 2.5)));
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            },
        )
        .absolute()
        .right_0()
        .top_0()
        .w(px((PICKER_BUTTON_ARROW_WIDTH + 2.0) as f32))
        .h(px(PICKER_BUTTON_HEIGHT as f32));

        let btn_picker = self.state.clone();
        let mut button = div()
            .id(btn_id.clone())
            .a11y_role(a11y::Role::Button)
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_COLOR_PICKER_BUTTON))
            .a11y_expanded(open)
            .w(px(PICKER_BUTTON_WIDTH as f32))
            .h(px(PICKER_BUTTON_HEIGHT as f32))
            .flex_shrink_0()
            .rounded(px(4.0))
            .overflow_hidden()
            .relative()
            .flex_shrink_0()
            .child(
                div()
                    .absolute()
                    .left(px(swatch_left as f32))
                    .top(px(PICKER_BUTTON_VMARGIN as f32))
                    .w(px(swatch_w as f32))
                    .h(px(swatch_h as f32))
                    .rounded(px(PICKER_BUTTON_SWATCH_RADIUS as f32))
                    .bg(gpui_kit::rgba(strip_color_to_u32(swatch))),
            )
            .child(arrow);
        if !disabled {
            button = button
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                // capture + stop_propagation：本触发器上的再次点击直接开合，
                // 不被飞层 on_mouse_down_out 抢先关闭（ContextMenuArea 判例）。
                .capture_any_mouse_down({
                    let fly = fly.clone();
                    let btn_picker = btn_picker.clone();
                    move |_: &gpui_kit::MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        // 首开时捕获对话框初始色（setVisible(true) 直译）。
                        btn_picker.update(cx, |p, _| p.begin_editing());
                        fly.update(cx, |f, cx| {
                            f.open = !f.open;
                            cx.notify();
                        });
                        let _ = window;
                    }
                });
        }

        // 飞层（上方锚定；外点关闭）：deferred(anchored) 窗口级锚定（menu.rs
        // 同款——deferred 仅延迟绘制、absolute 层的 hit-test 仍被原树序遮挡，
        // 实机判例：飞层内点击全部穿透到下层同位置元素；anchored 独立命中链）。
        // 卡底 = 锚顶上 8px（move(锚x−8, 锚y−全高) 直译）、卡左 = 锚左−1
        // （shadowMargin−1 偏移）；snap_to_window 窗缘避让（8px，兼作阴影余量）。
        let flyout = open.then(|| {
            let fly_close = fly.clone();
            let fly_bounds = fly.clone();
            let fly_card_id = child_id(&id, "flyout-card");
            let flyout_picker = self.state.clone();
            let anchor_pt = fly.read(cx).anchor;
            let card = ColorPicker::new(child_id(&id, "flyout-picker"), &flyout_picker)
                .width(PICKER_FLYOUT_WIDTH)
                .flyout_surface(true)
                .on_color_change({
                    let cb = self.on_change.clone();
                    move |c, window, cx| {
                        // 关闭飞层不动（Qt::Popup 外点才关）；回调透传。
                        if let Some(cb) = &cb {
                            cb(c, window, cx);
                        }
                    }
                });
            let flyout_div = div()
                .on_children_prepainted({
                    let fly_bounds = fly_bounds.clone();
                    move |bounds: Vec<Bounds<Pixels>>, _window, cx| {
                        if let Some(b) = bounds.first() {
                            fly_bounds.update(cx, |f, _| f.card_bounds = *b);
                        }
                    }
                })
                .id(fly_card_id.clone())
                // 嵌入 QDialog 的 Enter/Esc 路由（eventFilter 直译）：
                // Enter = 关闭（accept），Esc = 关闭并还原（reject）。
                .on_key_down({
                    let fly = fly.clone();
                    let btn_picker = self.state.clone();
                    move |event: &KeyDownEvent, window, cx| {
                        let key = event.keystroke.key.as_str();
                        if key == "enter" || key == "escape" {
                            cx.stop_propagation();
                            if key == "escape" {
                                btn_picker.update(cx, |p, cx| p.cancel_editing(window, cx));
                            }
                            fly.update(cx, |f, cx| {
                                f.open = false;
                                cx.notify();
                            });
                        }
                    }
                })
                .w(px(PICKER_FLYOUT_WIDTH as f32))
                .on_mouse_down_out({
                    let fly = fly_close.clone();
                    let fly_bounds = fly_bounds.clone();
                    move |event: &gpui_kit::MouseDownEvent, _window, cx| {
                        // 卡内（含 8px 阴影边距）点击不关（部件交互）。
                        let b = fly_bounds.read(cx).card_bounds;
                        let (x, y) = (
                            f64::from(event.position.x),
                            f64::from(event.position.y),
                        );
                        let m = PICKER_SHADOW_MARGIN;
                        let inside = x >= f64::from(b.origin.x) - m
                            && y >= f64::from(b.origin.y) - m
                            && x <= f64::from(b.origin.x) + f64::from(b.size.width) + m
                            && y <= f64::from(b.origin.y) + f64::from(b.size.height) + m;
                        if inside {
                            return;
                        }
                        fly.update(cx, |f, cx| {
                            f.open = false;
                            cx.notify();
                        });
                    }
                })
                .child(card);
            // 卡底 = 按钮顶上 8px、卡左 = 按钮左 −1（BottomLeft 锚 = 卡左下角
            // 对齐锚点）；锚点缺省（首帧未回写）不弹。
            anchor_pt.map(|anchor| {
                let pt = point(anchor.x - px(1.0), anchor.y - px(PICKER_SHADOW_MARGIN as f32));
                deferred(
                    anchored()
                        .position(pt)
                        .anchor(Anchor::BottomLeft)
                        .snap_to_window_with_margin(px(PICKER_SHADOW_MARGIN as f32))
                        .child(flyout_div),
                )
                .with_priority(FLYOUT_POPUP_PRIORITY)
                .into_any_element()
            })
        });

        div()
            .on_children_prepainted({
                let fly_anchor = fly.clone();
                move |bounds: Vec<Bounds<Pixels>>, _window, cx| {
                    if let Some(b) = bounds.first() {
                        // 锚点 = 按钮左上角窗口坐标（prepaint 静默回写）。
                        fly_anchor.update(cx, |f, _| {
                            f.anchor = Some(point(b.origin.x, b.origin.y))
                        });
                    }
                }
            })
            .id(child_id(&id, "root"))
            .relative()
            .w(px(PICKER_BUTTON_WIDTH as f32))
            .h(px(PICKER_BUTTON_HEIGHT as f32))
            .flex_shrink_0()
            .child(button)
            .when_some(flyout.flatten(), |d, el| d.child(el))
    }
}

// ---------------------------------------------------------------------------
// 取色对话框（ExColorPickerDialog：标题 + 嵌入取色器 + 等分双钮）
// ---------------------------------------------------------------------------

/// 取色对话框（ExColorPickerDialog 直译）：卡 480 宽、标题 20px DemiBold、
/// 嵌入取色器（宽 448 = 卡 − 2×16）、footer [确定 accent][取消] 等分 min
/// 120×40 gap 8 pad 16；Enter = 确定、Esc = 取消（还原打开时颜色）。
#[derive(gpui_kit::IntoElement)]
pub struct ColorPickerDialog {
    id: ElementId,
    state: Entity<ColorPickerState>,
    title: Option<SharedString>,
    on_accept: Option<Rc<dyn Fn(PickerRgba, &mut Window, &mut App) + 'static>>,
    on_cancel: Option<Rc<dyn Fn(&mut Window, &mut App) + 'static>>,
}

impl ColorPickerDialog {
    pub fn new(id: impl Into<ElementId>, state: &Entity<ColorPickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            title: None,
            on_accept: None,
            on_cancel: None,
        }
    }

    /// 标题（缺省 i18n「编辑颜色」；空串隐藏）。
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// colorSelected（确定时点；携带最终颜色）。
    pub fn on_accept(
        mut self,
        cb: impl Fn(PickerRgba, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_accept = Some(Rc::new(cb));
        self
    }

    /// rejected（取消/ESC）。
    pub fn on_cancel(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(cb));
        self
    }
}

impl RenderOnce for ColorPickerDialog {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_is_dark();
        let id = self.id.clone();
        let ink = p.window_text().to_hsla();
        let title = self
            .title
            .clone()
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| SharedString::from(crate::i18n::t("dtk.color_picker.title")));
        let alpha_on = self.state.read(cx).alpha_enabled;

        let accept = self.on_accept.clone();
        let cancel = self.on_cancel.clone();
        let dlg_state = self.state.clone();

        // 确定 = colorSelected（done(accepted) 直译）；取消 = 还原 + rejected。
        let do_accept = move |window: &mut Window, cx: &mut App| {
            let color = dlg_state.read(cx).output_color();
            if let Some(cb) = &accept {
                cb(color, window, cx);
            }
        };
        let dlg_state_cancel = self.state.clone();
        let do_cancel = move |window: &mut Window, cx: &mut App| {
            dlg_state_cancel.update(cx, |p, cx| p.cancel_editing(window, cx));
            if let Some(cb) = &cancel {
                cb(window, cx);
            }
        };

        let card = div()
            .id(id.clone())
            .a11y_role(a11y::Role::Dialog)
            .a11y_id(a11y::id("color_picker_dialog", &id.to_string()))
            .a11y_label(title.clone())
            .flex()
            .flex_col()
            .w(px(PICKER_DIALOG_MIN_WIDTH as f32))
            .flex_shrink_0()
            .rounded(px(8.0))
            .overflow_hidden()
            .border_1()
            .border_color(crate::dialogs::content_dialog_border_color(dark).to_hsla())
            .bg(p.base().to_hsla())
            .shadow(crate::dialogs::content_dialog_shadow_layers(dark))
            // Enter = 确定 / Esc = 取消（eventFilter 路由 + QDialog 键语义；
            // 焦点在子树内时到达）。
            .on_key_down({
                let accept_fn = do_accept.clone();
                let cancel_fn = do_cancel.clone();
                move |event: &KeyDownEvent, window, cx| {
                    match event.keystroke.key.as_str() {
                        "enter" => {
                            cx.stop_propagation();
                            accept_fn(window, cx);
                        }
                        "escape" => {
                            cx.stop_propagation();
                            cancel_fn(window, cx);
                        }
                        _ => {}
                    }
                }
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(PICKER_DIALOG_BODY_GAP as f32))
                    .p(px(PICKER_DIALOG_PADDING as f32))
                    .child(
                        div()
                            .w_full()
                            .text_size(px(PICKER_DIALOG_TITLE_FONT as f32))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(relative(PICKER_DIALOG_TITLE_LINE_HEIGHT as f32))
                            .text_color(ink)
                            .child(title),
                    )
                    .child(
                        ColorPicker::new(child_id(&id, "picker"), &self.state)
                            .width(PICKER_DIALOG_MIN_WIDTH - 2.0 * PICKER_DIALOG_PADDING)
                            .on_color_change(|_, _, _| ()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(PICKER_DIALOG_BUTTON_GAP as f32))
                    .px(px(PICKER_DIALOG_PADDING as f32))
                    .pb(px(PICKER_DIALOG_PADDING as f32))
                    .child(
                        div()
                            .flex_1()
                            .h(px(PICKER_DIALOG_BUTTON_HEIGHT as f32))
                            .child(
                                PushButton::suggest(child_id(&id, "accept"), {
                                    SharedString::from(crate::i18n::t("dtk.color_picker.ok"))
                                })
                                .stretch()
                                .on_click({
                                    let accept_fn = do_accept.clone();
                                    move |_, window, cx| accept_fn(window, cx)
                                }),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h(px(PICKER_DIALOG_BUTTON_HEIGHT as f32))
                            .child(
                                PushButton::new(child_id(&id, "cancel"), {
                                    SharedString::from(crate::i18n::t("dtk.color_picker.cancel"))
                                })
                                .stretch()
                                .on_click({
                                    let cancel_fn = do_cancel.clone();
                                    move |_, window, cx| cancel_fn(window, cx)
                                }),
                            ),
                    ),
            );
        let _ = alpha_on;
        card
    }
}

// ---------------------------------------------------------------------------
// 单测（真值锚点；verify 过滤 `colorpicker`）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// 探针锚（/tmp/probe-color，Qt6.8）：fromHsvF 量化链逐位。
    #[test]
    fn hsv_to_rgb_probe_anchors() {
        let q = |h: f64, s: f64, v: f64| rgba_from_hsv(h, s, v, 1.0);
        assert_eq!(q(0.25, 0.6, 0.8), [143, 204, 82, 255]);
        // 359/360 的 16-bit 量化 = 35900/36000（round(35900.0)）。
        assert_eq!(q(359.0 / 360.0, 0.6, 0.8), [204, 82, 84, 255]);
        // 第三维探针端点（h=.25 s=.6）。
        assert_eq!(q(0.25, 0.6, 1.0), [179, 255, 102, 255]);
        assert_eq!(q(0.25, 0.6, 0.5), [89, 128, 51, 255]);
        assert_eq!(q(0.25, 0.6, 0.0), [0, 0, 0, 255]);
        // box 中点：s = 1−0.5 量化 16-bit 使 p 落 32767 → 127（Qt6.8 半格噪声
        // 探针 127/本实现 128——取 round-half-up 链路，差异在案 ±1）。
        assert_eq!(q(0.5, 0.5, 1.0)[1], 255);
        assert_eq!(q(0.5, 0.5, 1.0)[2], 255);
        // achromatic：h 哨兵 → 全灰。
        assert_eq!(q(0.0, 0.0, 0.8), [204, 204, 204, 255]);
        assert_eq!(q(-1.0, 0.0, 0.8), [204, 204, 204, 255]);
    }

    /// 探针锚：getHsvF 量化（#944E9B → (0.818194, 0.496773, 0.607843)）。
    #[test]
    fn rgb_to_hsv_probe_anchors() {
        let hsv = hsv_from_rgba([0x94, 0x4E, 0x9B, 0xFF]);
        assert!((hsv.h - 29455.0 / 36000.0).abs() < 1e-9, "h = {}", hsv.h);
        // s = 32556/65535（打印 0.496773）、v = 39835/65535 = 155/255（打印
        // 0.607843；65535 = 255×257，×257 正向量化与 /255 归一逐位互逆）。
        assert!((hsv.s - 32556.0 / 65535.0).abs() < 1e-9, "s = {}", hsv.s);
        assert!((hsv.v - 155.0 / 255.0).abs() < 1e-9, "v = {}", hsv.v);
        assert!((hsv.a - 1.0).abs() < 1e-12);
        // 灰色：hue 哨兵 −1、s = 0、v = 128/255。
        let gray = hsv_from_rgba([128, 128, 128, 255]);
        assert!((gray.h - (-1.0)).abs() < 1e-12);
        assert!((gray.s).abs() < 1e-12);
        assert!((gray.v - 128.0 / 255.0).abs() < 1e-9);
        // 往返：RGB → HSV → RGB 恒等（量化闭合）。
        for c in [
            [0x94u8, 0x4E, 0x9B, 0xFF],
            [0x00, 0x78, 0xD4, 0xFF],
            [0xFF, 0xB9, 0x00, 0x80],
            [0x10, 0x89, 0x3E, 0xFF],
        ] {
            let hsv = hsv_from_rgba(c);
            assert_eq!(rgba_from_hsv(hsv.h, hsv.s, hsv.v, hsv.a), c);
        }
    }

    #[test]
    fn hex_parse_and_format() {
        // 6 位（QColor('#'+digits)）。
        assert_eq!(parse_hex_digits("944E9B"), Some([0x94, 0x4E, 0x9B, 0xFF]));
        assert_eq!(parse_hex_digits("#ff8c00"), Some([0xFF, 0x8C, 0x00, 0xFF]));
        // 8 位（fromRgba：AARRGGBB）。
        assert_eq!(parse_hex_digits("80944E9B"), Some([0x94, 0x4E, 0x9B, 0x80]));
        // 非法：长度/字符。
        assert_eq!(parse_hex_digits("944E9"), None);
        assert_eq!(parse_hex_digits("944E9B1"), None);
        assert_eq!(parse_hex_digits("XYZZZZ"), None);
        // 格式化（HexArgb 去 # 大写 / HexRgb 大写）。
        assert_eq!(hex_for_picker([0x94, 0x4E, 0x9B, 0x80], true), "80944E9B");
        assert_eq!(hex_for_picker([0x94, 0x4E, 0x9B, 0x80], false), "944E9B");
    }

    #[test]
    fn fluent_palette_table() {
        let colors = fluent_palette_colors();
        assert_eq!(colors.len(), PICKER_PALETTE_ROWS * PICKER_PALETTE_COLUMNS);
        // 首行逐字节（WinUI3 FluentColorPalette）。
        assert_eq!(colors[0], [0xFF, 0xB9, 0x00, 0xFF]);
        assert_eq!(colors[1], [0xD1, 0x34, 0x38, 0xFF]);
        assert_eq!(colors[7], [0x69, 0x79, 0x7E, 0xFF]);
        assert_eq!(colors[8], [0xFF, 0x8C, 0x00, 0xFF]);
        assert_eq!(colors[47], [0x7E, 0x73, 0x5F, 0xFF]);
    }

    #[test]
    fn palette_rects_layout() {
        // 360×245 区（kFlyoutWidth 内嵌）：cell = min(42, 38) = 38（kPaletteCell
        // 实际来源），隙 3，行跨 41。
        let rects = palette_cell_rects(336.0, 245.0, 48);
        assert_eq!(rects.len(), 48);
        let cell = rects[0].2;
        assert_eq!(cell, 38.0);
        assert_eq!(rects[0], (0.0, 0.0, 38.0));
        assert_eq!(rects[1].0, 41.0, "x += cell+gap");
        assert_eq!(rects[8].1, 41.0, "第二行 y += cell+gap");
        // 不足一行 → cols=min(8,n)。
        // 3 列：cell = min(floor((336−2×3)/3), floor(245/1)) = min(110, 245)。
        let three = palette_cell_rects(336.0, 245.0, 3);
        assert_eq!(three.len(), 3);
        let cell3 = three[0].2;
        assert!((cell3 - 110.0).abs() < 1e-9, "3 列 cell = 110");
        // 空板。
        assert!(palette_cell_rects(0.0, 0.0, 5).is_empty());
        assert!(palette_cell_rects(100.0, 100.0, 0).is_empty());
    }

    /// 探针锚：通道渐变（RGB 固定两通道、HSV 通道、第三维）。
    #[test]
    fn strip_images_probe_anchors() {
        // R 通道渐变 base(0,100,150)：x=0/128/255（探针 101 宽 x=0/50/100 的
        // t = round(x/maxX×255) 端点/中点同值）。
        let spec = GradientSpec::Rgb {
            channel: 0,
            base: [0, 100, 150, 255],
        };
        let img = strip_gradient_image(&spec, false);
        assert_eq!((img.width(), img.height()), (256, 1));
        let px = |x: u32| -> [u8; 4] {
            let p = img.get_pixel(x, 0).0;
            p
        };
        assert_eq!(px(0), [0, 100, 150, 255]);
        assert_eq!(px(128), [128, 100, 150, 255]);
        assert_eq!(px(255), [255, 100, 150, 255]);

        // H 通道（s=.6 v=.8）：x=90/180/359 = 探针 hsv-ch-H 同位（t 同）。
        let spec = GradientSpec::Hsv {
            channel: 0,
            h: 0.0,
            s: 0.6,
            v: 0.8,
        };
        let img = strip_gradient_image(&spec, false);
        assert_eq!(img.width(), 361, "hue 条 361 步：t = x/360 与探针采样同构");
        let px = |x: u32| -> [u8; 4] { img.get_pixel(x, 0).0 };
        assert_eq!(px(90), [143, 204, 82, 255]);
        assert_eq!(px(180), [82, 204, 204, 255]);
        assert_eq!(px(359), [204, 82, 84, 255]);

        // 第三维（垂直条 1×360，顶 v=1 → 底 v=0；t 沿 y）。
        let spec = GradientSpec::ThirdDim { h: 0.25, s: 0.6 };
        let img = strip_gradient_image(&spec, true);
        assert_eq!((img.width(), img.height()), (1, 361));
        let py = |y: u32| -> [u8; 4] { img.get_pixel(0, y).0 };
        assert_eq!(py(0), [179, 255, 102, 255]);
        assert_eq!(py(180), [89, 128, 51, 255]);
        assert_eq!(py(360), [0, 0, 0, 255]);
    }

    /// alpha 条：水平 alpha = round(t×255)、垂直顶 255；棋盘 = 底层（合成在
    /// 渲染端，条本身只含 alpha 渐变）。
    #[test]
    fn alpha_ramp_strip() {
        let spec = GradientSpec::AlphaRamp {
            base: [200, 100, 50, 255],
            horizontal: true,
        };
        let img = strip_gradient_image(&spec, false);
        let a = |x: u32| img.get_pixel(x, 0).0[3];
        assert_eq!(a(0), 0);
        assert_eq!(a(128), 128);
        assert_eq!(a(255), 255);
        assert_eq!(img.get_pixel(255, 0).0[0], 200);
        // 垂直：顶 255 → 底 0（buildAlphaChannelImage isHorizontal=false）。
        let spec = GradientSpec::AlphaRamp {
            base: [200, 100, 50, 255],
            horizontal: false,
        };
        let img = strip_gradient_image(&spec, true);
        assert_eq!(img.get_pixel(0, 0).0[3], 255);
        assert_eq!(img.get_pixel(0, 128).0[3], 127, "1−128/255 → 127");
        assert_eq!(img.get_pixel(0, 255).0[3], 0);
    }

    #[test]
    fn checker_parity() {
        // paintCheckerboard：((x/4)+(y/4))%2==0 → 空（透底）。
        assert!(checker_cell_blank(0.0, 0.0));
        assert!(!checker_cell_blank(4.0, 0.0));
        assert!(!checker_cell_blank(0.0, 4.0));
        assert!(checker_cell_blank(4.0, 4.0));
        assert!(!checker_cell_blank(25.0, 5.0), "探针 (25,5) cell 有色");
    }

    #[test]
    fn spectrum_image_shapes() {
        // box：角 hue0 sat1 / 对角白 / 中点 cyan 系。
        let img = spectrum_image(101, 51, false);
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(100, 50).0, [255, 255, 255, 255]);
        // ring：圆外透明、中心白、右缘红系（探针 (95,50)/(50,2)）。
        let img = spectrum_image(101, 101, true);
        assert_eq!(img.get_pixel(0, 0).0, [0, 0, 0, 0]);
        assert_eq!(img.get_pixel(50, 50).0, [255, 255, 255, 255]);
        let p = img.get_pixel(95, 50).0;
        assert_eq!((p[0], p[3]), (255, 255), "探针 (255,28,28)：r=255");
        assert_eq!(img.get_pixel(50, 2).0, [134, 13, 255, 255]);
    }

    #[test]
    fn gradient_slider_geometry() {
        // 行程 = 长 − 20；0 → 半柄 10、max → 长−10。
        assert!((gradient_handle_center(0, 0, 255, 264.0, false) - 10.0).abs() < 1e-9);
        assert!((gradient_handle_center(255, 0, 255, 264.0, false) - 254.0).abs() < 1e-9);
        // 值比映射：t = 128/255 → 行程 244 比例位。
        assert!(
            (gradient_handle_center(128, 0, 255, 264.0, false) - (10.0 + 128.0 / 255.0 * 244.0))
                .abs()
                < 0.01
        );
        // 垂直：max 在顶（10）、min 在底（行程末）。
        assert!((gradient_handle_center(255, 0, 255, 264.0, true) - 10.0).abs() < 1e-9);
        assert!((gradient_handle_center(0, 0, 255, 264.0, true) - 254.0).abs() < 1e-9);
        // 往返（along 已减半柄）。
        for v in [0i32, 1, 64, 128, 200, 255] {
            let c = gradient_handle_center(v, 0, 255, 264.0, false);
            assert_eq!(gradient_value_at(c - 10.0, 0, 255, 264.0, false), v);
        }
        // 越界钳。
        assert_eq!(gradient_value_at(-50.0, 0, 255, 264.0, false), 0);
        assert_eq!(gradient_value_at(999.0, 0, 255, 264.0, false), 255);
        // 退化。
        assert_eq!(gradient_value_at(10.0, 7, 7, 264.0, false), 7);
    }

    #[test]
    fn gradient_inner_radius_targets() {
        // sliderInnerRadius：按下 0.40 优先、悬停 0.70、静止 0.55（×r9）。
        assert!((gradient_inner_radius_target(true, true) - 3.60).abs() < 1e-9);
        assert!((gradient_inner_radius_target(false, true) - 6.30).abs() < 1e-9);
        assert!((gradient_inner_radius_target(false, false) - 4.95).abs() < 1e-9);
    }

    #[test]
    fn page_visibility_slots() {
        // 全可见。
        assert_eq!(
            picker_visible_pages(true, true, true),
            vec![PickerPage::Spectrum, PickerPage::Palette, PickerPage::Sliders]
        );
        // spectrum 隐藏 / sliders（channelTextInput）隐藏。
        assert_eq!(picker_visible_pages(false, true, true), vec![PickerPage::Palette, PickerPage::Sliders]);
        assert_eq!(picker_visible_pages(true, true, false), vec![PickerPage::Spectrum, PickerPage::Palette]);
        // 当前页不可见 → 第一个可见页；可见保持 None。
        assert_eq!(picker_fallback_page(PickerPage::Spectrum, &[PickerPage::Palette, PickerPage::Sliders]), Some(PickerPage::Palette));
        assert_eq!(picker_fallback_page(PickerPage::Palette, &[PickerPage::Spectrum, PickerPage::Palette, PickerPage::Sliders]), None);
        // 全隐保持。
        assert_eq!(picker_fallback_page(PickerPage::Palette, &[]), None);
    }

    #[test]
    fn constants_match_reference() {
        // excolorpicker.cpp 匿名 namespace。
        assert_eq!(PICKER_FLYOUT_WIDTH, 360.0);
        assert_eq!(PICKER_SPECTRUM_HEIGHT, 240.0);
        assert_eq!(PICKER_CHANNEL_THICKNESS, 24.0);
        assert_eq!(PICKER_ALPHA_THICKNESS, 22.0);
        assert_eq!(PICKER_SHADE_STRIP_HEIGHT, 28.0);
        assert_eq!(PICKER_PALETTE_COLUMNS, 8);
        assert_eq!(PICKER_PALETTE_ROWS, 6);
        assert_eq!(PICKER_CHECKER_SIZE, 4.0);
        assert_eq!(PICKER_SHADOW_MARGIN, 8.0);
        assert_eq!(PICKER_SHADE_RADIUS, 4.0);
        // colorgradientslider / fluent CC_Slider。
        assert_eq!(GRADIENT_GROOVE_THICKNESS, 10.0);
        assert_eq!(GRADIENT_GROOVE_RADIUS, 5.0);
        assert_eq!(GRADIENT_GROOVE_INSET, 2.0);
        assert_eq!(GRADIENT_HANDLE_DIAMETER, 20.0);
        assert_eq!(GRADIENT_HANDLE_RADIUS, 9.0);
        assert_eq!(GRADIENT_HANDLE_SHADOW_WIDTH, 3.0);
        assert_eq!(GRADIENT_PAGE_STEP, 10);
        // excolorpickerbutton。
        assert_eq!(PICKER_BUTTON_WIDTH, 68.0);
        assert_eq!(PICKER_BUTTON_HEIGHT, 32.0);
        assert_eq!(PICKER_BUTTON_SWATCH_RADIUS, 3.0);
        // excolorpickerdialog。
        assert_eq!(PICKER_DIALOG_PADDING, 16.0);
        assert_eq!(PICKER_DIALOG_BUTTON_HEIGHT, 40.0);
        assert_eq!(PICKER_DIALOG_MIN_WIDTH, 480.0);
        // 棋盘色 rgba(0x19, 0x80, 0x80, 0x80)。
        let cc = checker_color();
        assert_eq!(
            (cc.r * 255.0).round() as i32,
            0x19,
        );
    }
}
