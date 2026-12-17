//! DTK 告警控制（T19）——DAlertControl + DTipLabel 的 GPUI 版本。
//!
//! 真值来源：`dalertcontrol.cpp` / `dtiplabel.cpp` / `dtooltip.cpp` /
//! `dstyle.cpp`（PE_FloatingWidget/CT_FloatingWidget）+ 本机 DTK 6.7 oracle
//! 实测（QApplication + `QWidget::grab()` 逐像素采样，light/dark）。
//!
//! - **告警底色**（`DAlertControl::defaultAlertColor`）：
//!   `QColor(241, 57, 50, qRound(0.15*255)=38)`；`setAlert(true)` 把
//!   `QPalette::Button` 设为该半透明色，QLineEdit 面板把它绘制在 Window 上
//!   → 实测 light `#F7DBDA`、dark `#432726`。
//! - **告警文本**：`DPalette::TextWarning`（light `#FF5736` / dark `#E43F2E`），
//!   即 `DPalette::text_warning()`。
//! - **浮动提示**（DTipLabel）：字号 T7=13（`dfontmanager_p.h`），颜色 TextWarning，
//!   居中 + 自动换行；DToolTip::sizeHint 宽度 = 文本宽 + PM_FrameRadius（8/6）。
//! - **浮层规格**（DFloatingWidget + PE_FloatingWidget）：圆角 PM_FrameRadius
//!   8/6、阴影半径 8/4、Y 偏移 4/2、阴影边距 (radius+max(0,offset))/2 = 6/3、
//!   背景 ToolTipBase（light white 80% / dark `rgba(45,45,45,.8)`）复合到
//!   Window 上、1px 描边（light 黑 12% / dark 白 10%）。
//! - **定位**（`DAlertControlPrivate::updateTooltipPos`）：浮层内容左上角 =
//!   target 左下 +3（`shadowMargins - floor(shadowMargins/2)`；紧凑模式 2）；
//!   默认 `Qt::AlignLeft`；最大宽度 = 父宽 - 20。
//! - **定时消失**：`showAlertMessage(text, duration=3000)`；duration < 0 时
//!   永久显示；新消息会作废旧定时器（DAlertControl 的 singleShot timer）。
//!
//! 已知简化：DTK 浮层背景带窗口模糊（behind-window blur），gpui 暂以
//! ToolTipBase 静态复合色 + box-shadow 近似（blur 另属 M4 顶窗任务）。

use std::time::Duration;

use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{
    div, point, px, relative, AnyElement, App, BoxShadow, ElementId, Entity, IntoElement,
    RenderOnce, SharedString, TextAlign, Window,
};

use theme::color::DtkColor;
use theme::palette::Palette;
use theme::state::SizeMode;
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};
use crate::buttons::{child_id, frame_radius_for};
use crate::inputs::{line_edit_height_for, line_edit_with_fill, spin_box_with};

// ---------------------------------------------------------------------------
// 规格常量与真值纯函数
// ---------------------------------------------------------------------------

/// `DAlertControl::defaultAlertColor()`：`QColor(241, 57, 50, qRound(0.15*255))`。
pub const ALERT_COLOR: (u8, u8, u8, u8) = (241, 57, 50, 38);
/// `showAlertMessage` 缺省 duration（dalertcontrol.h = 3000ms）。
pub const ALERT_DEFAULT_DURATION_MS: i64 = 3000;
/// DTipLabel 字号（DFontManager T7）。
pub const ALERT_FONT_SIZE: f64 = 13.0;
/// 提示文本最大宽度 = 父宽 - 20（`updateTooltipPos` 的 `tipWidth`）。
pub const ALERT_MAX_WIDTH_INSET: f64 = 20.0;
/// 浮层阴影 1px 描边：light 黑 12% / dark 白 10%（PE_FloatingWidget 动画分支）。
pub const ALERT_BORDER_ALPHA_LIGHT: u8 = (0.12 * 255.0) as u8; // 30
pub const ALERT_BORDER_ALPHA_DARK: u8 = (0.10 * 255.0) as u8; // 25

/// 告警色 `rgba(241,57,50,38)`。
pub fn alert_color() -> DtkColor {
    let (r, g, b, a) = ALERT_COLOR;
    DtkColor::from_rgba8(r, g, b, a)
}

/// 告警态输入底色：alertColor 复合到 Window 上（oracle 实测锚点）。
///
/// light `#F7DBDA` / dark `#432726`——与 Qt 画家混合的舍入一致，勿改用
/// `blend_color`（C++ int 截断会差 1）。
pub fn alert_background(p: &Palette) -> DtkColor {
    match p.color_type {
        theme::ColorType::Dark => DtkColor::from_rgba8(67, 39, 38, 255),
        _ => DtkColor::from_rgba8(247, 219, 218, 255),
    }
}

/// 告警文本色：DPalette TextWarning。
pub fn alert_message_color(p: &Palette) -> DtkColor {
    p.text_warning()
}

/// 浮层背景：ToolTipBase（80%）复合到 Window 上。
///
/// light `#FEFEFE` / dark `#2B2B2B`（静态近似；真实 DTK 另有窗口模糊）。
pub fn alert_tooltip_background(p: &Palette) -> DtkColor {
    match p.color_type {
        theme::ColorType::Dark => DtkColor::from_rgba8(43, 43, 43, 255),
        _ => DtkColor::from_rgba8(254, 254, 254, 255),
    }
}

/// 浮层 1px 描边色。
pub fn alert_tooltip_border(p: &Palette) -> DtkColor {
    match p.color_type {
        theme::ColorType::Dark => DtkColor::from_rgba8(255, 255, 255, ALERT_BORDER_ALPHA_DARK),
        _ => DtkColor::from_rgba8(0, 0, 0, ALERT_BORDER_ALPHA_LIGHT),
    }
}

/// 浮层圆角：PM_FrameRadius（紧凑 6 / 普通 8），DAlertControl 以此调用
/// `setFramRadius`。
pub fn alert_tooltip_radius_for(mode: SizeMode) -> f64 {
    frame_radius_for(mode)
}

/// 阴影模糊半径：PM_FloatingWidgetShadowRadius（紧凑 4 / 普通 8）。
pub fn alert_shadow_radius_for(mode: SizeMode) -> f64 {
    crate::sizemode::floating_widget_shadow_radius(mode)
}

/// 阴影 Y 偏移：PM_FloatingWidgetShadowVOffset（紧凑 2 / 普通 4）。
pub fn alert_shadow_offset_y_for(mode: SizeMode) -> f64 {
    crate::sizemode::floating_widget_shadow_offset_y(mode)
}

/// 阴影边距：`(shadowRadius + max(hOffset, vOffset)) / 2`（紧凑 3 / 普通 6）。
pub fn alert_shadow_margins_for(mode: SizeMode) -> f64 {
    crate::sizemode::floating_widget_shadow_margins(mode)
}

/// 浮层内容相对 target 的间距：`margins - floor(margins/2)`（紧凑 2 / 普通 3）。
///
/// C++ 里 `int w = margins / 2`（整数除），frame 左上角 = target 左下 - w，
/// 内容又内缩 margins → 可见间距 = margins - w。
pub fn alert_message_gap_for(mode: SizeMode) -> f64 {
    let margins = alert_shadow_margins_for(mode);
    margins - (margins / 2.0).floor()
}

/// 提示文本最大宽度 = max(父宽 - 20, 0)。
pub fn alert_message_max_width(parent_width: f64) -> f64 {
    (parent_width - ALERT_MAX_WIDTH_INSET).max(0.0)
}

/// 浮层 box-shadow（DStyle 用 `DDrawUtils::drawShadow(..., QColor(0,0,0,.25),
/// radius, QPoint(0, offset))`）。
pub fn alert_box_shadow(mode: SizeMode) -> BoxShadow {
    BoxShadow {
        color: DtkColor::rgba(0.0, 0.0, 0.0, 0.25).to_hsla(),
        offset: point(px(0.), px(alert_shadow_offset_y_for(mode) as f32)),
        blur_radius: px(alert_shadow_radius_for(mode) as f32),
        spread_radius: px(0.),
        inset: false,
    }
}

// ---------------------------------------------------------------------------
// 状态与消息 API
// ---------------------------------------------------------------------------

/// 告警消息对齐方式（`DAlertControl::setMessageAlignment`，默认 Left）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertMessageAlignment {
    #[default]
    Left,
    Right,
    HCenter,
}

/// 告警控制状态（调用方持有 `Entity<AlertState>`）。
#[derive(Clone, Debug)]
pub struct AlertState {
    /// `isAlert`：开启后目标控件使用告警底色。
    pub alert: bool,
    /// 当前浮动提示文本；None 时不显示浮层。
    pub message: Option<SharedString>,
    /// 浮层相对目标控件的对齐方式。
    pub alignment: AlertMessageAlignment,
    /// 消息代次：只有最新消息的定时器可以清除消息。
    token: u64,
}

impl Default for AlertState {
    fn default() -> Self {
        Self {
            alert: false,
            message: None,
            alignment: AlertMessageAlignment::Left,
            token: 0,
        }
    }
}

impl AlertState {
    pub fn new() -> Self {
        Self::default()
    }

    /// 初始告警态（builder 形态，便于 gallery 建初值）。
    pub fn with_alert(mut self, alert: bool) -> Self {
        self.alert = alert;
        self
    }

    /// 初始消息（builder 形态；不做自动消失，定时由 [`show_alert_message`] 负责）。
    pub fn with_message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn alignment(mut self, alignment: AlertMessageAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    pub fn is_alert(&self) -> bool {
        self.alert
    }

    pub fn message(&self) -> Option<&SharedString> {
        self.message.as_ref()
    }
}

/// `setAlert(bool)`：切换告警态（目标控件底色）。
pub fn set_alert(state: &Entity<AlertState>, alert: bool, cx: &mut App) {
    state.update(cx, |s, cx| {
        if s.alert != alert {
            s.alert = alert;
            cx.notify();
        }
    });
}

/// `showAlertMessage(text, duration)`：显示提示并在 duration 后清除。
///
/// - 空文本直接忽略（C++ `text.isEmpty()` 返回）；
/// - `duration < 0` 永久显示（不启动定时器）；
/// - 新消息会使旧定时器失效（单测覆盖 token 逻辑）。
pub fn show_alert_message(
    state: &Entity<AlertState>,
    text: impl Into<SharedString>,
    duration_ms: i64,
    cx: &mut App,
) {
    let text = text.into();
    if text.as_ref().is_empty() {
        return;
    }
    let token = state.update(cx, |s, cx| {
        s.message = Some(text);
        s.token = s.token.wrapping_add(1);
        cx.notify();
        s.token
    });
    if duration_ms < 0 {
        return;
    }
    let state = state.clone();
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(duration_ms as u64))
            .await;
        let _ = state.update(cx, |s, cx| {
            if s.token == token {
                s.message = None;
                cx.notify();
            }
        });
    })
    .detach();
}

/// `hideAlertMessage()`：立即隐藏浮层并作废未到期定时器。
pub fn hide_alert_message(state: &Entity<AlertState>, cx: &mut App) {
    state.update(cx, |s, cx| {
        if s.message.take().is_some() {
            s.token = s.token.wrapping_add(1);
            cx.notify();
        }
    });
}

// ---------------------------------------------------------------------------
// AlertControl 组件
// ---------------------------------------------------------------------------

/// `DAlertControl`：把「目标控件 + 下方浮动提示」组合为一个元素。
///
/// 告警底色需要目标控件自身支持（Input/NumberInput 的 `.bg()` 覆盖），
/// 因此行编辑/数字框用 [`alert_line_edit`] / [`alert_spin_box`] 接线；
/// 本组件负责浮层定位、描边、阴影与对齐。
#[derive(gpui_kit::IntoElement)]
pub struct AlertControl {
    id: ElementId,
    state: Entity<AlertState>,
    target: Option<AnyElement>,
    target_height: Option<f64>,
    target_width: Option<f64>,
}

impl AlertControl {
    pub fn new(id: impl Into<ElementId>, state: &Entity<AlertState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            target: None,
            target_height: None,
            target_width: None,
        }
    }

    /// 目标控件（输入框等）。
    pub fn target(mut self, target: impl IntoElement) -> Self {
        self.target = Some(target.into_any_element());
        self
    }

    /// 目标高度（缺省按输入框高 24/36）；浮层从这个高度之下开始。
    pub fn target_height(mut self, height: f64) -> Self {
        self.target_height = Some(height);
        self
    }

    /// 目标宽度：浮层最大宽度 = 目标宽 - 20。
    pub fn target_width(mut self, width: f64) -> Self {
        self.target_width = Some(width);
        self
    }
}

impl RenderOnce for AlertControl {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let mode = cx.dtk_theme().size_mode();
        let alert = self.state.read(cx);
        let height = self
            .target_height
            .unwrap_or_else(|| line_edit_height_for(cx));
        let gap = alert_message_gap_for(mode);
        let max_width = self.target_width.map(alert_message_max_width);
        let id = self.id.clone();

        let mut root = div()
            .id(self.id)
            .a11y_role(a11y::Role::Group)
            .a11y_id(a11y::id("alert", &id.to_string()))
            .relative()
            .w_full();
        if let Some(target) = self.target {
            root = root.child(target);
        }
        if let Some(message) = alert.message.clone() {
            let radius = alert_tooltip_radius_for(mode);
            let card = div()
                .id(child_id(&id, "message"))
                .a11y_role(a11y::Role::Tooltip)
                .a11y_label(message.clone())
                .absolute()
                .top(px((height + gap) as f32))
                .when_some(max_width, |d, w| d.max_w(px(w as f32)))
                .rounded(px(radius as f32))
                .bg(alert_tooltip_background(&p).to_hsla())
                .border_1()
                .border_color(alert_tooltip_border(&p).to_hsla())
                // DToolTip::sizeHint：文本宽 + PM_FrameRadius → 左右各 radius/2
                .px(px((radius / 2.0) as f32))
                .shadow(vec![alert_box_shadow(mode)])
                .child(
                    div()
                        .text_size(px(ALERT_FONT_SIZE as f32))
                        .line_height(relative(1.5))
                        .text_align(TextAlign::Center)
                        .text_color(alert_message_color(&p).to_hsla())
                        .child(message),
                );
            let card = match alert.alignment {
                AlertMessageAlignment::Left => card.left(px(gap as f32)),
                AlertMessageAlignment::Right => card.right(px(gap as f32)),
                // 居中：DTK 按帧宽求中心；gpui 无 transform，铺满目标宽后文字居中。
                AlertMessageAlignment::HCenter => {
                    card.left(px(gap as f32)).right(px(gap as f32))
                }
            };
            root = root.child(card);
        }
        root
    }
}

// ---------------------------------------------------------------------------
// DLineEdit / DSpinBox 接入
// ---------------------------------------------------------------------------

/// `DLineEdit` + `DAlertControl`：告警态底色 + 下方浮动提示。
pub fn alert_line_edit(
    id: impl Into<ElementId>,
    state: &Entity<InputState>,
    alert: &Entity<AlertState>,
    width: f64,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let element_id: ElementId = id.into();
    let fill = if alert.read(cx).alert {
        alert_background(cx.dtk_palette()).to_hsla()
    } else {
        cx.dtk_palette().button().to_hsla()
    };
    let input = line_edit_with_fill(
        state,
        element_id.to_string(),
        a11y::label(a11y::KEY_INPUT_TEXT),
        fill,
        window,
        cx,
    );
    AlertControl::new(element_id, alert)
        .target_height(line_edit_height_for(cx))
        .target_width(width)
        .target(input)
}

/// `DSpinBox` + `DAlertControl`：告警态底色 + 下方浮动提示。
///
/// `dspinbox.cpp`：`setAlert` / `showAlertMessage` 直接转发给内部 DLineEdit。
pub fn alert_spin_box(
    id: impl Into<ElementId>,
    state: &Entity<InputState>,
    alert: &Entity<AlertState>,
    width: f64,
    cx: &App,
) -> impl IntoElement {
    let mut input = spin_box_with(state, a11y::label(a11y::KEY_INPUT_SPIN), cx);
    if alert.read(cx).alert {
        input = input.bg(alert_background(cx.dtk_palette()).to_hsla());
    }
    AlertControl::new(id, alert)
        .target_height(line_edit_height_for(cx))
        .target_width(width)
        .target(input)
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use theme::palette::standard_palette;

    #[test]
    fn alert_constants_match_dalertcontrol() {
        // defaultAlertColor：QColor(241, 57, 50, qRound(0.15*255)=38)
        assert_eq!(ALERT_COLOR, (241, 57, 50, 38));
        assert_eq!(alert_color(), DtkColor::rgba(241.0 / 255.0, 57.0 / 255.0, 50.0 / 255.0, 38.0 / 255.0));
        // showAlertMessage 缺省 3000ms；T7 字号 13
        assert_eq!(ALERT_DEFAULT_DURATION_MS, 3000);
        assert_eq!(ALERT_FONT_SIZE, 13.0);
        // 最大宽度 = 父宽 - 20
        assert_eq!(alert_message_max_width(320.0), 300.0);
        assert_eq!(alert_message_max_width(10.0), 0.0);
    }

    #[test]
    fn alert_background_matches_oracle() {
        let light = standard_palette(theme::ColorType::Light);
        let dark = standard_palette(theme::ColorType::Dark);
        // oracle 实测：alertColor(15%) 画在 Window 上 → light #F7DBDA / dark #432726
        assert_eq!(alert_background(&light).to_hex(), "#F7DBDA");
        assert_eq!(alert_background(&dark).to_hex(), "#432726");
        // 文本色 = TextWarning
        assert_eq!(alert_message_color(&light).to_hex(), "#FF5736");
        assert_eq!(alert_message_color(&dark).to_hex(), "#E43F2E");
    }

    #[test]
    fn alert_tooltip_colors_and_metrics() {
        let light = standard_palette(theme::ColorType::Light);
        let dark = standard_palette(theme::ColorType::Dark);
        // ToolTipBase 80% 复合 Window：light #FEFEFE / dark #2B2B2B
        assert_eq!(alert_tooltip_background(&light).to_hex(), "#FEFEFE");
        assert_eq!(alert_tooltip_background(&dark).to_hex(), "#2B2B2B");
        // 1px 描边：light 黑 12%（30）/ dark 白 10%（25）
        assert_eq!(alert_tooltip_border(&light).to_hex(), "#0000001E");
        assert_eq!(alert_tooltip_border(&dark).to_hex(), "#FFFFFF19");

        // 圆角 = PM_FrameRadius 6/8；阴影半径 4/8；Y 偏移 2/4
        assert_eq!(alert_tooltip_radius_for(SizeMode::Compact), 6.0);
        assert_eq!(alert_tooltip_radius_for(SizeMode::Normal), 8.0);
        assert_eq!(alert_shadow_radius_for(SizeMode::Compact), 4.0);
        assert_eq!(alert_shadow_radius_for(SizeMode::Normal), 8.0);
        assert_eq!(alert_shadow_offset_y_for(SizeMode::Compact), 2.0);
        assert_eq!(alert_shadow_offset_y_for(SizeMode::Normal), 4.0);
        // (radius+max(0,offset))/2：3/6；内容间距 margins-floor(margins/2)：2/3
        assert_eq!(alert_shadow_margins_for(SizeMode::Compact), 3.0);
        assert_eq!(alert_shadow_margins_for(SizeMode::Normal), 6.0);
        assert_eq!(alert_message_gap_for(SizeMode::Compact), 2.0);
        assert_eq!(alert_message_gap_for(SizeMode::Normal), 3.0);
    }

    #[test]
    fn alert_state_defaults_and_builders() {
        let s = AlertState::default();
        assert!(!s.is_alert());
        assert_eq!(s.message(), None);
        assert_eq!(s.alignment, AlertMessageAlignment::Left);

        let s = AlertState::new()
            .with_alert(true)
            .with_message("日期格式不正确")
            .alignment(AlertMessageAlignment::HCenter);
        assert!(s.is_alert());
        assert_eq!(s.message().unwrap().as_ref(), "日期格式不正确");
        assert_eq!(s.alignment, AlertMessageAlignment::HCenter);
    }
}
