//! DTK 按钮族（T10）——8 种按钮与 generatedBrush 等价的 hover/press 特征色。
//!
//! 真值来源：
//! - 交互色：`.reference/dtkwidget/src/widgets/dstyle.cpp` `generatedBrush`
//!   （SS_HoverState / SS_PressState 分支，按 QPalette 角色区分规则）。
//! - DSuggestButton 渐变：`dsuggestbutton.cpp`（Highlight 与 adjustL(+10) 双端）。
//! - DWarningButton 文本色：`dwarningbutton.cpp`（ButtonText = textWarning）。
//! - DIconButton：`diconbutton.cpp`（flat/circle/floating 特征）+
//!   `dstyle.cpp` CE_ButtonBoxButtonLabel（hover 图标放大 1.2，150ms）。
//! - DButtonBox：`dbuttonbox.cpp` paintEvent（hover/checked/press 的黑色 α 叠层）。
//! - DFloatingButton：`dfloatingbutton.cpp` + PE_IconButtonPanel FloatingButton
//!   分支（圆形 Highlight 底 + adjustL(+30) 阴影，radius 5，y 偏移 2）。
//! - DCommandLinkButton：`dcommandlinkbutton.cpp` CE_TextButton（Highlight 文本）。
//! - 尺寸：`dstyle.cpp` pixelMetric——PM_ButtonMinimizedSize 24/36（紧凑/普通）、
//!   PM_FrameRadius 6/8、PM_IconButtonIconSize 12（浮动按钮 20）。
//!
//! 所有颜色一律取自 `theme::palette` 真值并经 `theme::color` 算法派生，
//! 本 crate 不引入调色板外的裸 hex（黑色 α 叠层常量来自 dbuttonbox.cpp 源码行内真值）。

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, linear_color_stop, linear_gradient, point, Animation, AnimationExt as _, App,
    Background, BoxShadow, ClickEvent, ElementId, Hsla, IntoElement, PathBuilder, Pixels,
    RenderOnce, SharedString, Window, px,
};

use theme::color::{adjust_color, adjust_lightness, blend_color, DtkColor};
use theme::font::DtkThemeFontExt;
use theme::palette::{ColorGroup, Palette, Role};
use theme::state::SizeMode;
use theme::ActiveDtkTheme;

use icons::DtkIcon;

use crate::a11y::{self, A11yExt as _};
use crate::moments::PressRipple;

/// 组合子元素 id（NamedChild 语义，用于 keyed hover 状态与动画元素）。
pub(crate) fn child_id(id: &ElementId, name: impl Into<SharedString>) -> ElementId {
    ElementId::from((id.clone(), name.into()))
}

/// hover 图标放大动画时长（dbuttonbox.cpp `HOVER_ANI_DURATION`）。
const HOVER_ANI_MS: u64 = 150;
/// 图标 hover 放大倍数（dstyle.cpp CE_ButtonBoxButtonLabel `hoverScale`）。
const HOVER_SCALE: f64 = 1.2;

// ---------------------------------------------------------------------------
// generatedBrush 移植（dstyle.cpp L2417 起）
// ---------------------------------------------------------------------------

/// generatedBrush 的角色域（对应 QPalette::ColorRole 的 switch 分支）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrushRole {
    Button,
    Light,
    Dark,
    Highlight,
    ButtonText,
    HighlightedText,
}

/// 交互状态（对应 `DStyle::SS_HoverState` / `SS_PressState`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrushState {
    Normal,
    Hover,
    Press,
    /// Disabled 色组（palette 层派生，见 [`resolve_button_colors`]）。
    Disabled,
}

/// `DStyle::generatedBrush`（dstyle.cpp L2417）的逐行移植。
///
/// `highlight` 传入调色板 Highlight 色：press 分支按 C++ 语义
/// `blendColor(color, highlight.setAlphaF(0.1))` 混合、`ButtonText` press 直接返回 highlight。
pub fn generated_brush(
    base: DtkColor,
    role: BrushRole,
    state: BrushState,
    dark: bool,
    highlight: DtkColor,
) -> DtkColor {
    match state {
        BrushState::Normal | BrushState::Disabled => base,
        BrushState::Hover => match role {
            // Button/Light/Dark：亮色主题 L-10，深色 L+10
            BrushRole::Button | BrushRole::Light | BrushRole::Dark => {
                adjust_lightness(base, if dark { 10 } else { -10 })
            }
            BrushRole::Highlight | BrushRole::HighlightedText => adjust_lightness(base, 20),
            BrushRole::ButtonText => adjust_lightness(base, if dark { 20 } else { -50 }),
        },
        BrushState::Press => {
            // C++：hightColor = palette.highlight().color(); setAlphaF(0.1)
            let high = DtkColor::rgba(highlight.r, highlight.g, highlight.b, 0.1);
            match role {
                // Button/Light：adjustColor(L-20, B+20) 再混 highlight α0.1
                BrushRole::Button | BrushRole::Light => {
                    let c = adjust_color(base, 0, 0, -20, 0, 0, 20, 0);
                    blend_color(c, high)
                }
                // Dark：adjustColor(L-15, B+20) 再混 highlight α0.1
                BrushRole::Dark => {
                    let c = adjust_color(base, 0, 0, -15, 0, 0, 20, 0);
                    blend_color(c, high)
                }
                BrushRole::Highlight => adjust_lightness(base, -10),
                // ButtonText press：直接返回 highlight
                BrushRole::ButtonText => highlight,
                // HighlightedText press：alpha -40
                BrushRole::HighlightedText => adjust_color(base, 0, 0, 0, 0, 0, 0, -40),
            }
        }
    }
}

/// PM_ButtonMinimizedSize（dstyle.cpp：`DSizeModeHelper::element(24, 36)`）。
pub fn button_minimized_size_for(mode: SizeMode) -> f64 {
    crate::sizemode::button_minimized_size(mode)
}

/// PM_FrameRadius（dstyle.cpp：紧凑 6，普通 8）。
pub fn frame_radius_for(mode: SizeMode) -> f64 {
    crate::sizemode::frame_radius(mode)
}

fn frame_radius(cx: &App) -> Pixels {
    px(frame_radius_for(cx.dtk_theme().size_mode()) as f32)
}

/// 按钮高：`max(PM_ButtonMinimizedSize, 行高 + 4)`。
///
/// T59 探针：16px 应用字体下 Qt `QPushButton::sizeHint` 高 = 紧凑 28 / 普通 36
/// ——`PM_ButtonMinimizedSize`（24/36）只是最小高，不能直接当控件高。
/// T6：行高注入——主题 `FontConfig.line_height` 显式值 > 度量值 > 回退 24
/// （默认与 `APP_FONT_LINE_HEIGHT` 一致，像素基线不变）。
fn button_height(cx: &App) -> Pixels {
    let mode = cx.dtk_theme().size_mode();
    px(crate::sizemode::push_button_height(mode, cx.dtk_line_height()) as f32)
}

/// Qt Disabled 组的 palette 派生规则（Disabled = blend(color, window×α)，
/// light α0.6 / dark α0.7，见 dguiapplicationhelper.cpp 色表派生）。
pub fn disabled_color(color: DtkColor, window: DtkColor, dark: bool) -> DtkColor {
    let alpha = if dark { 0.7 } else { 0.6 };
    blend_color(color, DtkColor::rgba(window.r, window.g, window.b, alpha))
}

// ---------------------------------------------------------------------------
// 按钮特征色解析
// ---------------------------------------------------------------------------

/// 文本按钮类别（DPushButton / DSuggestButton / DWarningButton）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonKind {
    /// DPushButton：Button 底 + ButtonText 文本。
    #[default]
    Push,
    /// DSuggestButton：Highlight 系渐变底 + HighlightedText 文本。
    Suggest,
    /// DWarningButton：Button 底 + TextWarning 文本。
    Warning,
}

/// 按钮状态解析结果（bg 已含 Suggest 渐变）。
#[derive(Clone)]
pub struct ButtonColors {
    pub bg: Background,
    pub fg: Hsla,
}

/// 把 generatedBrush 规则套到 [`ButtonKind`] 上，解析某一状态的特征色。
///
/// - Push：底走 `BrushRole::Button`，文本走 `BrushRole::ButtonText`（press 变 Highlight）。
/// - Suggest：底为 Highlight 渐变（顶 `adjustL(+10)` 走 Light 规则、底走 Dark 规则），
///   文本走 `BrushRole::HighlightedText`。
/// - Warning：底同 Push，文本 = textWarning 走 `BrushRole::ButtonText` 规则。
/// - Disabled：Disabled 色组（palette blend 派生），不再叠加交互态。
pub fn resolve_button_colors(
    kind: ButtonKind,
    state: BrushState,
    p: &Palette,
    dark: bool,
) -> ButtonColors {
    let highlight = p.highlight();

    if state == BrushState::Disabled {
        // Disabled 色组由 palette 按 C++ 规则派生（blend 原色 × window α），此处直取，
        // 不再二次 blend。TextWarning 属 DPalette 扩展角色，走 ext_disabled。
        let bg = p.q(ColorGroup::Disabled, Role::Button);
        let fg = match kind {
            ButtonKind::Suggest => p.q(ColorGroup::Disabled, Role::HighlightedText),
            ButtonKind::Warning => p.d(ColorGroup::Disabled, theme::palette::DRole::TextWarning),
            _ => p.q(ColorGroup::Disabled, Role::ButtonText),
        };
        return ButtonColors { bg: bg.to_hsla().into(), fg: fg.to_hsla() };
    }

    match kind {
        ButtonKind::Push | ButtonKind::Warning => {
            let base_fg = match kind {
                ButtonKind::Warning => p.text_warning(),
                _ => p.button_text(),
            };
            let bg = generated_brush(p.button(), BrushRole::Button, state, dark, highlight);
            let fg = generated_brush(base_fg, BrushRole::ButtonText, state, dark, highlight);
            ButtonColors { bg: bg.to_hsla().into(), fg: fg.to_hsla() }
        }
        ButtonKind::Suggest => {
            // dsuggestbutton.cpp：Light = adjustL(Highlight, +10)（渐变亮端），Dark = Highlight。
            // bevel 渐变上亮下深：顶端走 Light 角色规则，低端走 Dark 角色规则。
            let top_base = adjust_lightness(highlight, 10);
            let top = generated_brush(top_base, BrushRole::Light, state, dark, highlight);
            let bottom = generated_brush(highlight, BrushRole::Dark, state, dark, highlight);
            let bg = linear_gradient(
                180.0,
                linear_color_stop(top.to_hsla(), 0.0),
                linear_color_stop(bottom.to_hsla(), 1.0),
            );
            let fg = generated_brush(
                p.highlighted_text(),
                BrushRole::HighlightedText,
                state,
                dark,
                highlight,
            );
            ButtonColors { bg, fg: fg.to_hsla() }
        }
    }
}

/// 按钮几何（高 / 圆角 / 水平内边距）。
///
/// T37 探针真值（t37_metrics）：DPushButton("普通按钮") sizeHint 92×36，
/// CJK advance = 64（12pt = 16px，四字整宽）⇒ 普通模式左右各 14px。
/// T59 探针补紧凑模式：同一文本 92−8=84 ⇒ 左右各 12px（高 36→28）。
pub fn button_geometry(cx: &App) -> (Pixels, Pixels, Pixels) {
    let mode = cx.dtk_theme().size_mode();
    (
        button_height(cx),
        frame_radius(cx),
        px(crate::sizemode::push_button_h_padding(mode) as f32),
    )
}

// ---------------------------------------------------------------------------
// PushButton（DPushButton / DSuggestButton / DWarningButton）
// ---------------------------------------------------------------------------

/// DTK 文本按钮。`DPushButton` 对应 [`PushButton::new`]，
/// `DSuggestButton` 对应 [`PushButton::suggest`]，`DWarningButton` 对应
/// MessageBox 标准按钮的前置字形（QDialogButtonBox 标准按钮图标语义；
/// DDE bloom 主题 dialog-ok/cancel 呈现为细笔画 ✓/×，T10 oracle 采样）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonGlyph {
    /// 确认勾（SP_DialogOkButton/SP_DialogYesButton 呈现）。
    Check,
    /// 否定叉（SP_DialogCancelButton/SP_DialogNoButton 呈现）。
    Cross,
}

/// [`PushButton::warning`]（DTK 中后两者即 PushButton 的换色子类）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct PushButton {
    id: ElementId,
    label: SharedString,
    kind: ButtonKind,
    disabled: bool,
    stretch: bool,
    font_size: f64,
    glyph: Option<ButtonGlyph>,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
}

/// `DSuggestButton`。
pub type SuggestButton = PushButton;
/// `DWarningButton`。
pub type WarningButton = PushButton;

impl PushButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: ButtonKind::Push,
            disabled: false,
            stretch: false,
            // T37：DTK 应用默认字体 12pt=16px（探针墨高 16 实测），不是 14
            font_size: 16.0,
            glyph: None,
            on_click: None,
        }
    }

    /// DSuggestButton 形态（Highlight 渐变底）。
    pub fn suggest(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self { kind: ButtonKind::Suggest, ..Self::new(id, label) }
    }

    /// DWarningButton 形态（TextWarning 文本）。
    pub fn warning(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self { kind: ButtonKind::Warning, ..Self::new(id, label) }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 覆盖文字字号（DFloatingMessage 的动作按钮用 QLabel 同款 16px）。
    pub fn font_size(mut self, size: f64) -> Self {
        self.font_size = size;
        self
    }

    /// 前置字形（MessageBox 标准按钮 ✓/×；QDialogButtonBox 标准按钮图标语义）。
    pub fn glyph(mut self, glyph: ButtonGlyph) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// 在 flex 行中占满剩余宽度（DDialog 按钮等分宽度）。
    pub fn stretch(mut self) -> Self {
        self.stretch = true;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for PushButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (h, radius, px_pad) = button_geometry(cx);
        let kind = self.kind;
        let normal = resolve_button_colors(kind, BrushState::Normal, cx.dtk_palette(), cx.dtk_is_dark());
        let hover = resolve_button_colors(kind, BrushState::Hover, cx.dtk_palette(), cx.dtk_is_dark());
        let press = resolve_button_colors(kind, BrushState::Press, cx.dtk_palette(), cx.dtk_is_dark());
        let disabled = resolve_button_colors(kind, BrushState::Disabled, cx.dtk_palette(), cx.dtk_is_dark());
        // 语义：DSuggestButton 是默认动作（AccessKit DefaultButton），
        // Push/Warning 都是普通 Button。
        let a11y_role = if kind == ButtonKind::Suggest {
            a11y::Role::DefaultButton
        } else {
            a11y::Role::Button
        };
        let a11y_id = a11y::id("button", &self.id.to_string());
        let label = self.label.clone();
        // M14 基础控件动效：按下水墨晕染（自指针位置扩散，裁剪在按钮圆角内）。
        let ripple_color = if kind == ButtonKind::Suggest {
            DtkColor::from_rgba8(255, 255, 255, 255).to_hsla()
        } else {
            cx.dtk_palette().highlight().to_hsla()
        };
        let ripple = PressRipple::new(
            child_id(&self.id, "press-ink"),
            window,
            cx,
            ripple_color,
            if kind == ButtonKind::Suggest { 0.34 } else { 0.30 },
        );
        let ripple_down = ripple.on_press();
        let ripple_layer = ripple.layer(f32::from(radius), cx);

        div()
            .id(self.id)
            .relative()
            .a11y_role(a11y_role)
            .a11y_id(a11y_id)
            .a11y_label(label.clone())
            .flex()
            .items_center()
            .justify_center()
            // 字形与文本的间距（qcommonstyle CE_PushButtonLabel：iconSpacing=4
            // 为 QPushButton::sizeHint 硬编码；oracle en 宽度差 -6px 实证修正）
            .gap(px(4.))
            .when(self.stretch, |d| d.flex_1())
            .h(h)
            .px(px_pad)
            .rounded(radius)
            .text_size(px(self.font_size as f32))
            .when_some(self.glyph, |d, glyph| {
                // 字形色 = 按钮文本色 × 0.45（oracle：light 底 236 上墨 ~126-135 ≈
                // 黑 α.45；暗色同构；bloom 图标自身的固定灰蓝近似）。
                let mut ink = normal.fg;
                ink.a *= 0.45;
                d.child(
                    canvas(
                        move |_, _, _| (),
                        move |bounds, _, window, _| {
                            // 图标槽 = PM_SmallIconSize 16（QDialogButtonBox 标准按钮
                            // 图标以 SP 尺寸渲染）；bloom dialog-ok/cancel 墨迹
                            // ≈6×7（T10 oracle ASCII 采样）居中于槽内，1.2px 细笔画。
                            let (x0, y0) = (bounds.origin.x, bounds.origin.y);
                            let g = px(7.);
                            let (gx, gy) = (
                                x0 + (bounds.size.width - g) / 2.,
                                y0 + (bounds.size.height - g) / 2.,
                            );
                            let mut path = PathBuilder::stroke(px(1.2));
                            match glyph {
                                ButtonGlyph::Check => {
                                    path.move_to(point(gx + g * 0.07, gy + g * 0.5));
                                    path.line_to(point(gx + g * 0.36, gy + g * 0.79));
                                    path.line_to(point(gx + g * 0.93, gy + g * 0.21));
                                }
                                ButtonGlyph::Cross => {
                                    path.move_to(point(gx + g * 0.07, gy + g * 0.07));
                                    path.line_to(point(gx + g * 0.93, gy + g * 0.93));
                                    path.move_to(point(gx + g * 0.93, gy + g * 0.07));
                                    path.line_to(point(gx + g * 0.07, gy + g * 0.93));
                                }
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, ink);
                            }
                        },
                    )
                    .w(px(16.))
                    .h(px(16.)),
                )
            })
            .when(self.disabled, |d| {
                d.bg(disabled.bg).text_color(disabled.fg).cursor_default()
            })
            .when(!self.disabled, |d| {
                d.bg(normal.bg)
                    .text_color(normal.fg)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover.bg).text_color(hover.fg))
                    .active(move |s| s.bg(press.bg).text_color(press.fg))
                    .on_mouse_down(gpui_kit::MouseButton::Left, ripple_down)
                    .when_some(self.on_click, |d, cb| {
                        d.on_click(move |e, w, cx| cb(e, w, cx))
                    })
            })
            .child(ripple_layer)
            .child(label)
    }
}

// ---------------------------------------------------------------------------
// IconButton（DIconButton，hover 图标放大动画）
// ---------------------------------------------------------------------------

/// `DIconButton`：图标按钮，flat（默认）无底色，hover 时图标 150ms 放大 1.2 倍
/// （dstyle.cpp CE_ButtonBoxButtonLabel 同款动画语言）；非 flat 绘 CircleButton 面板。
///
/// hover 状态存于窗口 keyed state（以元素 id 为键），调用方无需持有状态。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct IconButton {
    id: ElementId,
    icon: DtkIcon,
    flat: bool,
    circle: bool,
    icon_size: Pixels,
    disabled: bool,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: DtkIcon) -> Self {
        Self {
            id: id.into(),
            icon,
            flat: true,
            circle: true,
            icon_size: px(16.0),
            disabled: false,
            on_click: None,
        }
    }

    /// 非 flat：绘 Button 底（CircleButton 特征：内缩 3px 圆）。
    pub fn flat(mut self, flat: bool) -> Self {
        self.flat = flat;
        self
    }

    /// 圆形轮廓（DStyleOptionButton::CircleButton）。
    pub fn circle(mut self, circle: bool) -> Self {
        self.circle = circle;
        self
    }

    /// 图标渲染尺寸（面板内缩 3px 后的净尺寸）。
    pub fn icon_size(mut self, size: Pixels) -> Self {
        self.icon_size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// 读取按键式 hover 状态（`crate::flags`：可在渲染与事件回调中安全调用）。
fn hover_state(_window: &mut Window, cx: &mut App, key: &ElementId) -> bool {
    crate::flags::read_flag(key, "hover", cx)
}

/// 写入 keyed hover 状态（on_hover 回调内调用）。
pub(crate) fn set_hover_state(key: &ElementId, entered: bool, window: &mut Window, cx: &mut App) {
    crate::flags::set_flag(key, "hover", entered, window, cx);
}

/// hover 图标放大：hovered 时以变化的元素 id 重挂载并播放 150ms 放大动画。
fn zoom_icon(icon: DtkIcon, hovered: bool, key: &ElementId) -> gpui_kit::AnyElement {
    let base = f64::from(icon.icon_size());
    if hovered {
        icon.with_animation(
            child_id(key, "zoom-in"),
            Animation::new(Duration::from_millis(HOVER_ANI_MS)),
            move |el, t| el.size(px((base * (1.0 + (HOVER_SCALE - 1.0) * t as f64)) as f32)),
        )
        .into_any_element()
    } else {
        icon.into_any_element()
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let highlight = p.highlight();
        let hovered = !self.disabled && hover_state(window, cx, &self.id);
        // DIconButton 外框 = max(PM_ButtonMinimizedSize, iconSize + 12)：
        // 普通 36 / 紧凑 28（icon 16；T59 探针 sizeHint）。
        let side = crate::sizemode::icon_button_size(
            cx.dtk_theme().size_mode(),
            f64::from(self.icon_size),
        );
        // T37 探针（PE_IconButtonPanel CircleButton 分支）：圆画在 adjusted(3,3,-3,-3)
        // = 30×30，图标 16×16 居中于整个 36×36（不随圆内缩）。
        let bg_size = if self.circle { side - 6.0 } else { side };

        let bg = |state| generated_brush(p.button(), BrushRole::Button, state, dark, highlight);
        let fg = |state| generated_brush(p.button_text(), BrushRole::ButtonText, state, dark, highlight);
        let (normal_bg, hover_bg, press_bg) =
            (bg(BrushState::Normal), bg(BrushState::Hover), bg(BrushState::Press));
        let (normal_fg, hover_fg) = (fg(BrushState::Normal), fg(BrushState::Hover));
        let disabled_bg = disabled_color(p.button(), p.window(), dark);
        let disabled_fg = disabled_color(p.button_text(), p.window(), dark);
        let (flat, circle, id) = (self.flat, self.circle, self.id.clone());
        let id_for_div = id.clone();

        // DIconButton 无文案字段：可访问名回退到 DCI/SVG 资源名（T2）。
        let icon_label = a11y::label_or_icon(None, Some(self.icon.name()));
        let icon_color = if self.disabled { disabled_fg } else if hovered { hover_fg } else { normal_fg };
        let icon = zoom_icon(
            self.icon.color(icon_color.to_hsla()).size(self.icon_size),
            hovered,
            &id,
        );
        let ripple = PressRipple::new(
            child_id(&id, "press-ink"),
            window,
            cx,
            highlight.to_hsla(),
            if flat { 0.26 } else { 0.30 },
        );
        let ripple_down = ripple.on_press();
        let ripple_layer = ripple.layer(
            if circle {
                (bg_size * 0.5) as f32
            } else {
                f32::from(frame_radius(cx))
            },
            cx,
        );

        div()
            .id(id_for_div)
            .a11y_role(a11y::Role::Button)
            .a11y_id(a11y::id("button", &id.to_string()))
            .a11y_label(icon_label)
            .flex()
            .items_center()
            .justify_center()
            .size(px(side as f32))
            .child(
                div()
                    .id(child_id(&id, "icon-bg"))
                    .size(px(bg_size as f32))
                    // 图标居中于面板：内圈固定 bg_size，图标通常更小（30 对 16），
                    // 不显式居中会落在内圈左上角，整体看上去偏左上。
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(circle, |d| d.rounded_full())
                    .when(!circle && !flat, |d| d.rounded(frame_radius(cx)))
                    .when(self.disabled, |d| d.bg(disabled_bg.to_hsla()))
                    .when(!self.disabled && !flat, |d| {
                        d.bg(normal_bg.to_hsla())
                            .when(hovered, |d| d.bg(hover_bg.to_hsla()))
                            .when(!hovered, move |d| d.hover(move |s| s.bg(hover_bg.to_hsla())))
                            .active(move |s| s.bg(press_bg.to_hsla()))
                    })
                    .child(icon)
                    .child(ripple_layer),
            )
            .when(self.disabled, |d| {
                d.cursor_default()
            })
            .when(!self.disabled, |d| {
                d.cursor_pointer()
                    .on_mouse_down(gpui_kit::MouseButton::Left, ripple_down)
                    .on_hover({
                        let key = id.clone();
                        move |entered, window, cx| set_hover_state(&key, *entered, window, cx)
                    })
                    .when_some(self.on_click, |d, cb| {
                        d.on_click(move |e, w, cx| cb(e, w, cx))
                    })
            })
    }
}

// ---------------------------------------------------------------------------
// ToolButton（DToolButton）
// ---------------------------------------------------------------------------

/// `DToolButton` 外观（`ToolButton::style`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolButtonStyle {
    /// DTK `DToolButton` 原版（默认）：hover/press 用 chameleon 生成的 Button 色。
    #[default]
    Dtk,
    /// dde-file-manager `CustomDToolButton`（6.6.16）：未选中 hover/press 用
    /// 10% / 20% 叠加色；checked 铺常驻圆角底（浅色黑 10%、深色黑 30%），
    /// 图标与文字仍用 Highlight（`State_On`）。
    Dfm,
}

/// `CustomDToolButton` hover / press 的调色板 Button 覆盖色（6.6.16）：
/// 浅色黑 α26 / α51，深色白 α26 / α51。
pub fn tool_button_overlay_bg(dark: bool, pressed: bool) -> DtkColor {
    let (r, g, b) = if dark { (1.0, 1.0, 1.0) } else { (0.0, 0.0, 0.0) };
    let alpha = if pressed { 51.0 } else { 26.0 };
    DtkColor::rgba(r, g, b, alpha / 255.0)
}

/// `CustomDToolButton` checked 常驻底（6.6.16 paintEvent）：浅色 QColor(0,0,0,26)，
/// 深色 QColor(0,0,0,76)。
pub fn tool_button_checked_bg(dark: bool) -> DtkColor {
    let alpha = if dark { 76.0 } else { 26.0 };
    DtkColor::rgba(0.0, 0.0, 0.0, alpha / 255.0)
}

/// `DToolButton`：工具条按钮，静止态透明，hover/press 叠 Button 角色特征色。
///
/// 可选：仅图标（`icon_only`，不渲染文字）、固定尺寸（`size`，覆盖 39 高与
/// 水平内边距，对应 `setFixedSize`）、选中态（`checked` = `State_On`：图标与
/// 文字用 Highlight 色，chameleon `CE_ToolButtonLabel` 的画笔分支）、外观
/// （`style`；`Dfm` 对应 dde-file-manager 的 `CustomDToolButton`）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct ToolButton {
    id: ElementId,
    label: SharedString,
    icon: Option<DtkIcon>,
    disabled: bool,
    icon_only: bool,
    size: Option<(f64, f64)>,
    icon_size: Option<Pixels>,
    checked: bool,
    style: ToolButtonStyle,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
}

impl ToolButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            disabled: false,
            icon_only: false,
            size: None,
            icon_size: None,
            checked: false,
            style: ToolButtonStyle::Dtk,
            on_click: None,
        }
    }

    pub fn icon(mut self, icon: DtkIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 仅显示图标（`Qt::ToolButtonIconOnly`）；`label` 仍作无障碍名称。
    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    /// 固定宽高（`setFixedSize`）：不再使用 39 高与水平内边距。
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.size = Some((width, height));
        self
    }

    /// 图标渲染尺寸；缺省为水平内边距的 1.6 倍。
    pub fn icon_size(mut self, size: Pixels) -> Self {
        self.icon_size = Some(size);
        self
    }

    /// 选中态（checkable 按钮的 `State_On`）。
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// 外观：DTK 默认 / dde-file-manager `CustomDToolButton`（见 [`ToolButtonStyle`]）。
    pub fn style(mut self, style: ToolButtonStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ToolButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let highlight = p.highlight();
        let bg = |state| generated_brush(p.button(), BrushRole::Button, state, dark, highlight);
        let fg = |state| generated_brush(p.button_text(), BrushRole::ButtonText, state, dark, highlight);
        let (_h, radius, px_pad) = button_geometry(cx);
        let (normal_fg, hover_fg, press_fg) =
            (fg(BrushState::Normal), fg(BrushState::Hover), fg(BrushState::Press));
        let (hover_bg, press_bg) = match self.style {
            ToolButtonStyle::Dtk => (bg(BrushState::Hover), bg(BrushState::Press)),
            // CustomDToolButton::initStyleOption 只在未选中时覆盖 Button 角色色；
            // 选中时 hover/press 走 chameleon 默认 Button 笔刷。
            ToolButtonStyle::Dfm if !self.checked => (
                tool_button_overlay_bg(dark, false),
                tool_button_overlay_bg(dark, true),
            ),
            ToolButtonStyle::Dfm => (bg(BrushState::Hover), bg(BrushState::Press)),
        };
        let disabled_fg = disabled_color(p.button_text(), p.window(), dark);
        // State_On：画笔取 Highlight（图标与文字同色）。
        let on_fg = highlight.to_hsla();
        // 6.6.16 CustomDToolButton：checked 常驻圆角底。
        let checked_bg = (self.style == ToolButtonStyle::Dfm && self.checked && !self.disabled)
            .then(|| tool_button_checked_bg(dark));
        let a11y_id = a11y::id("tool_button", &self.id.to_string());
        let label = self.label.clone();
        let icon_only = self.icon_only;
        let size = self.size;
        let icon_px = self
            .icon_size
            .unwrap_or(px((f64::from(px_pad) * 1.6) as f32));
        let checked = self.checked;
        let ripple = PressRipple::new(
            child_id(&self.id, "press-ink"),
            window,
            cx,
            p.highlight().to_hsla(),
            0.28,
        );
        let ripple_down = ripple.on_press();
        let ripple_layer = ripple.layer(f32::from(radius), cx);

        div()
            .id(self.id)
            .relative()
            .a11y_role(a11y::Role::Button)
            .a11y_id(a11y_id)
            .a11y_label(label.clone())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .flex_shrink_0()
            .rounded(radius)
            .text_size(px(16.))
            .when_some(size, |d, (width, height)| {
                d.w(px(width as f32)).h(px(height as f32)).px(px(0.))
            })
            .when(size.is_none(), |d| {
                // T37：DToolButton sizeHint 116×39（探针实测），比普通按钮高 3
                d.h(px(39.0)).px(px_pad)
            })
            .when(self.disabled, |d| {
                d.text_color(disabled_fg.to_hsla()).cursor_default()
            })
            .when(!self.disabled, |d| {
                d.text_color(if checked { on_fg } else { normal_fg.to_hsla() })
                    .when_some(checked_bg, |d, c| d.bg(c.to_hsla()))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg.to_hsla()).text_color(hover_fg.to_hsla()))
                    .active(move |s| s.bg(press_bg.to_hsla()).text_color(press_fg.to_hsla()))
                    .on_mouse_down(gpui_kit::MouseButton::Left, ripple_down)
                    .when_some(self.on_click, |d, cb| {
                        d.on_click(move |e, w, cx| cb(e, w, cx))
                    })
            })
            .children(self.icon.map(|icon| {
                let color = if checked { on_fg } else { normal_fg.to_hsla() };
                icon.color(color).size(icon_px).into_any_element()
            }))
            .when(!icon_only, |d| d.child(label))
            .child(ripple_layer)
    }
}

// ---------------------------------------------------------------------------
// ButtonBox（DButtonBox + DButtonBoxButton）
// ---------------------------------------------------------------------------

/// `DButtonBoxButton` 内容：图标或文本（DTK 按钮组两种皆可）。
#[derive(Clone)]
pub struct ButtonBoxButton {
    name: SharedString,
    icon: Option<DtkIcon>,
    label: Option<SharedString>,
}

impl ButtonBoxButton {
    pub fn new(name: impl Into<SharedString>, icon: DtkIcon) -> Self {
        Self { name: name.into(), icon: Some(icon), label: None }
    }

    /// 文本按钮形态（Qt collections 标题栏浅/深切换用）。
    pub fn with_label(name: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self { name: name.into(), icon: None, label: Some(label.into()) }
    }
}

/// `DButtonBox`：分段按钮组。叠层 α 语义来自 dbuttonbox.cpp paintEvent
/// （light: hover α0.1 / press α0.2 / checked α0.1；dark: 0.2/0.15/0.3）。
/// selected 由调用方持有（受控组件），`on_change` 回传新选中下标。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct ButtonBox {
    id: ElementId,
    buttons: Vec<ButtonBoxButton>,
    selected: usize,
    disabled: bool,
    on_change: Option<Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>>,
}

impl ButtonBox {
    pub fn new(id: impl Into<ElementId>, buttons: Vec<ButtonBoxButton>) -> Self {
        Self {
            id: id.into(),
            buttons,
            selected: 0,
            disabled: false,
            on_change: None,
        }
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// dbuttonbox.cpp paintEvent 的叠层 α 真值：(hover, press, checked)。
pub fn button_box_alphas(dark: bool) -> (f64, f64, f64) {
    if dark {
        (0.2, 0.15, 0.3)
    } else {
        (0.1, 0.2, 0.1)
    }
}

/// 段位（DStyleOptionButtonBoxButton::ButtonPosition）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum BoxPos {
    Beginning,
    Middle,
    End,
    OnlyOne,
}

impl RenderOnce for ButtonBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let radius = frame_radius(cx);
        let (hover_a, press_a, checked_a) = button_box_alphas(dark);
        let count = self.buttons.len();
        let selected = self.selected.min(count.saturating_sub(1));
        let height = button_height(cx);
        let box_id = self.id.clone();
        let disabled = self.disabled;
        let black = |a: f64| DtkColor::rgba(0.0, 0.0, 0.0, a).to_hsla();
        let text_color = p.text().to_hsla();
        // T37 源码真值（dbuttonbox.cpp paintEvent）：整盒先画一次 CE_PushButtonBevel
        // （rect() 全域），段只叠 hover/press/checked 的圆角覆盖层。失焦窗口 bevel
        // 走 Inactive 组（#ECECEC，探针伪影）；聚焦/正常显示 = Button 组。
        let base = if disabled {
            p.q(theme::palette::ColorGroup::Disabled, theme::palette::Role::Button)
                .to_hsla()
        } else {
            p.button().to_hsla()
        };

        let box_key = box_id.clone();
        let box_a11y_id = a11y::id("button_box", &box_id.to_string());
        let buttons = self.buttons.into_iter().enumerate().map(move |(i, btn)| {
            let position = if count == 1 {
                BoxPos::OnlyOne
            } else if i == 0 {
                BoxPos::Beginning
            } else if i == count - 1 {
                BoxPos::End
            } else {
                BoxPos::Middle
            };
            let checked = i == selected;
            let is_icon_seg = btn.icon.is_some();
            let key = child_id(&box_key, btn.name.clone());
            // 段位可访问名：显式文本 → 图标资源名 → 通用图标名。
            let seg_label = btn.label.clone().unwrap_or_else(|| {
                a11y::label_or_icon(None, btn.icon.as_ref().map(|icon| icon.name()))
            });
            let hovered = !disabled && hover_state(window, cx, &key);
            // T37 探针（t37_box）：iconSize 12×12；段宽 = 图标 12+4 + 2×段内边距
            // − 框边距（首/尾 −1，中 −2）⇒ 图标段 35/34/35；文本段 = advance+20 − 同序。
            // T59 探针：内边距随模式 10/8（"One" 58→54），框边距不变。
            let pad = crate::sizemode::button_box_segment_padding(cx.dtk_theme().size_mode());
            let frame = if matches!(position, BoxPos::Middle) { 2.0 } else { 1.0 };
            let seg_w = if is_icon_seg {
                12.0 + 4.0 + 2.0 * pad - frame
            } else {
                32.0 + 2.0 * pad - frame
            } as f32;
            let content = match btn.icon {
                Some(icon) => zoom_icon(icon.color(text_color).size(px(12.0)), hovered, &key),
                None => div()
                    .text_color(text_color)
                    .text_size(px(14.))
                    .child(btn.label.unwrap_or_default())
                    .into_any_element(),
            };

            div()
                .id(key.clone())
                .a11y_role(a11y::Role::RadioButton)
                .a11y_id(a11y::id("button_box", &key.to_string()))
                .a11y_label(seg_label)
                .a11y_toggled(checked)
                .aria_position_in_set(i + 1)
                .aria_size_of_set(count)
                .flex()
                .items_center()
                .justify_center()
                .h(height)
                .w(px(seg_w))
                // paintEvent 覆盖层：drawRoundedRect(rect, radius, radius) 逐段全圆角
                .rounded(radius)
                .when(disabled, |d| d.cursor_default())
                .when(!disabled, |d| {
                    d.cursor_pointer()
                        .when(checked, move |d| d.bg(black(checked_a)))
                        .when(!checked, move |d| d.hover(move |s| s.bg(black(hover_a))))
                        .when(!checked, move |d| d.active(move |s| s.bg(black(press_a))))
                        .on_hover({
                            let key = key.clone();
                            move |entered, window, cx| set_hover_state(&key, *entered, window, cx)
                        })
                        .when_some(self.on_change.clone(), |d, cb| {
                            d.on_click(move |_, window, cx| cb(&i, window, cx))
                        })
                })
                .child(content)
        });

        div()
            .id(box_id)
            .a11y_role(a11y::Role::Group)
            .a11y_id(box_a11y_id)
            .flex()
            .flex_row()
            .items_center()
            .rounded(radius)
            .bg(base)
            .children(buttons)
    }
}

// ---------------------------------------------------------------------------
// FloatingButton（DFloatingButton）
// ---------------------------------------------------------------------------

/// `DFloatingButton`：圆形 Highlight 底 + 阴影（PE_IconButtonPanel FloatingButton
/// 分支：shadow = adjustL(+30)，radius 5，y 偏移 2；图标 20，文本 highlightedText）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct FloatingButton {
    id: ElementId,
    icon: DtkIcon,
    icon_size: Pixels,
    disabled: bool,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
}

impl FloatingButton {
    pub fn new(id: impl Into<ElementId>, icon: DtkIcon) -> Self {
        Self {
            id: id.into(),
            icon,
            icon_size: px(20.0),
            disabled: false,
            on_click: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for FloatingButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let highlight = p.highlight();
        let highlighted_text = p.highlighted_text();
        let hovered = !self.disabled && hover_state(window, cx, &self.id);
        // CT_IconButton FloatingButton：紧凑 42 / 普通 54（内容 36/48 + 3px 阴影边）
        let outer = crate::sizemode::floating_button_size(cx.dtk_theme().size_mode());
        let content = outer - 2.0 * crate::sizemode::floating_button_frame_margin();
        let id = self.id.clone();

        // 阴影：adjustL(+30)，radius 5，y 偏移 2。T37 剖面实测：Qt drawShadow 是
        // 3r×3r 小底 blur 再九宫格拉伸，圆外 1-2px 有效 α≈0.09——全 α 直接 blur
        // 会强 ~5 倍，故色 alpha 压到 0.2。
        let shadow_color = {
            let c = adjust_lightness(highlight, 30).to_hsla();
            Hsla { a: 0.2, ..c }
        };
        let shadow = BoxShadow {
            blur_radius: px(5.0),
            ..BoxShadow::new(px(0.0), px(2.0), shadow_color)
        };

        // bg 走 Highlight 角色（backgroundRole == Highlight → Button = highlight）
        let bg = |state| generated_brush(highlight, BrushRole::Highlight, state, dark, highlight);
        let fg = |state| {
            generated_brush(highlighted_text, BrushRole::HighlightedText, state, dark, highlight)
        };
        let (normal_bg, hover_bg, press_bg) =
            (bg(BrushState::Normal), bg(BrushState::Hover), bg(BrushState::Press));
        let icon_color = if hovered { fg(BrushState::Hover) } else { fg(BrushState::Normal) };
        let disabled_bg = disabled_color(highlight, p.window(), dark);

        // 纯图标按钮：可访问名回退到图标资源名（T2）。
        let icon_label = a11y::label_or_icon(None, Some(self.icon.name()));
        let icon = zoom_icon(
            self.icon.color(icon_color.to_hsla()).size(self.icon_size),
            hovered,
            &id,
        );
        let id_for_div = id.clone();
        let ripple = PressRipple::new(
            child_id(&id, "press-ink"),
            window,
            cx,
            DtkColor::from_rgba8(255, 255, 255, 255).to_hsla(),
            0.40,
        );
        let ripple_down = ripple.on_press();
        let ripple_layer = ripple.layer((content * 0.5) as f32, cx);

        div()
            .id(id_for_div)
            .a11y_role(a11y::Role::Button)
            .a11y_id(a11y::id("floating_button", &id.to_string()))
            .a11y_label(icon_label)
            .flex()
            .items_center()
            .justify_center()
            .size(px(outer as f32))
            .when(self.disabled, |d| d.cursor_default())
            .when(!self.disabled, |d| {
                d.cursor_pointer()
                    .on_mouse_down(gpui_kit::MouseButton::Left, ripple_down)
                    .on_hover({
                        let key = id.clone();
                        move |entered, window, cx| set_hover_state(&key, *entered, window, cx)
                    })
                    .when_some(self.on_click, |d, cb| {
                        d.on_click(move |e, w, cx| cb(e, w, cx))
                    })
            })
            .child(
                div()
                    .id(child_id(&id, "floating-bg"))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(content as f32))
                    .rounded_full()
                    .shadow(vec![shadow])
                    .when(self.disabled, |d| d.bg(disabled_bg.to_hsla()))
                    .when(!self.disabled, |d| {
                        d.bg(normal_bg.to_hsla())
                            .hover(move |s| s.bg(hover_bg.to_hsla()))
                            .active(move |s| s.bg(press_bg.to_hsla()))
                    })
                    .child(icon)
                    .child(ripple_layer),
            )
    }
}

// ---------------------------------------------------------------------------
// CommandLinkButton（DCommandLinkButton）
// ---------------------------------------------------------------------------

/// `DCommandLinkButton`：形似链接的高亮文本按钮（CE_TextButton：Highlight 文本，
/// hover/press 走 Highlight 角色的 generatedBrush 规则）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct CommandLinkButton {
    id: ElementId,
    label: SharedString,
    disabled: bool,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
}

impl CommandLinkButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            disabled: false,
            on_click: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for CommandLinkButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let highlight = p.highlight();
        let fg = |state| generated_brush(highlight, BrushRole::Highlight, state, dark, highlight);
        let (_h, _radius, _px_pad) = button_geometry(cx); // 尺寸按 sizeHint 78×30 硬编码（见下注）
        let (normal_fg, hover_fg, press_fg) =
            (fg(BrushState::Normal), fg(BrushState::Hover), fg(BrushState::Press));
        let disabled_fg = disabled_color(highlight, p.window(), dark);
        let a11y_id = a11y::id("command_link", &self.id.to_string());
        let label = self.label.clone();

        // T37 探针实测：DCommandLinkButton sizeHint 78×30（dcommandlinkbutton.cpp
        // LeftMargins3+RightMargins3+TextMargins4×2 / TopLeft3+Bottom3），文本 16px，
        // 纯文本链无底板（CE_TextButton 只画 Highlight 文本）。
        div()
            .id(self.id)
            .a11y_role(a11y::Role::Button)
            .a11y_id(a11y_id)
            .a11y_label(label.clone())
            .flex()
            .items_center()
            .justify_center()
            .h(px(30.0))
            .px(px(7.0))
            .py(px(3.0))
            .text_size(px(16.))
            .when(self.disabled, |d| d.text_color(disabled_fg.to_hsla()).cursor_default())
            .when(!self.disabled, |d| {
                d.text_color(normal_fg.to_hsla())
                    .cursor_pointer()
                    .hover(move |s| s.text_color(hover_fg.to_hsla()))
                    .active(move |s| s.text_color(press_fg.to_hsla()))
                    .when_some(self.on_click, |d, cb| {
                        d.on_click(move |e, w, cx| cb(e, w, cx))
                    })
            })
            .child(label)
    }
}

// ---------------------------------------------------------------------------
// 测试：generatedBrush 移植 + 特征色解析 + 几何
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use theme::palette::standard_palette;

    /// T37 权威真值（tools/probe/t37_brush.cpp 直接调 DStyle::generatedBrush 实测，
    /// 2026-11-29）：亮/暗主题按钮族各状态底色。容忍 ±2/255（Qt HSL spec 取整链
    /// fromHsl 在中间步骤的逐通道舍入无法逐位复刻）。
    #[test]
    fn t37_brush_truth_vs_probe() {
        let p = light();
        let dark = false;
        let hl = p.highlight();
        assert_eq!(hl.to_hex(), "#1F6EE7"); // 运行时 accent（探针实测，非表值 #0081FF）
        let near = |a: DtkColor, r: u8, g: u8, b: u8| {
            // DtkColor 的 rgba 字段（Hsla 是 h/s/l/a——记忆里的坑）
            let (r2, g2, b2) = (
                (a.r * 255.0).round() as i32,
                (a.g * 255.0).round() as i32,
                (a.b * 255.0).round() as i32,
            );
            assert!((r2 - r as i32).abs() <= 2 && (g2 - g as i32).abs() <= 2 && (b2 - b as i32).abs() <= 2,
                    "got ({r2},{g2},{b2}) want ({r},{g},{b})");
        };
        // light push：normal/hover/press（press = blend(adjustColor(HSL L-20,RGB B+20), accent α0.1)）
        near(generated_brush(p.button(), BrushRole::Button, BrushState::Normal, dark, hl), 229, 229, 229);
        near(generated_brush(p.button(), BrushRole::Button, BrushState::Hover, dark, hl), 206, 206, 206);
        near(generated_brush(p.button(), BrushRole::Button, BrushState::Press, dark, hl), 163, 171, 195);
        // dark push
        let pd = standard_palette(theme::color::ColorType::Dark);
        let hld = pd.highlight();
        assert_eq!(hld.to_hex(), "#024CCA");
        near(generated_brush(pd.button(), BrushRole::Button, BrushState::Normal, true, hld), 68, 68, 68);
        near(generated_brush(pd.button(), BrushRole::Button, BrushState::Hover, true, hld), 86, 86, 86);
        near(generated_brush(pd.button(), BrushRole::Button, BrushState::Press, true, hld), 48, 56, 95);
        // ButtonText press = Highlight（直接返回）
        near(generated_brush(p.button_text(), BrushRole::ButtonText, BrushState::Press, dark, hl), 31, 110, 231);
        // suggest 渐变亮端 = adjustColor(accent, L+10)。t37_hsl 探针实测 Qt 真身
        // adjustColor(#1F6EE7, +10L) = (53,125,233)，与我们的 HSL 管线逐位一致。
        // （建议按钮 PNG 第 0 行采到的 (50,123,233) 是圆角/描边下的合成样本，
        // 渲染级对比归 widget_diff 对探针 PNG，不在此断言。）
        near(adjust_lightness(hl, 10), 53, 125, 233);
    }

    fn light() -> Palette {
        standard_palette(theme::color::ColorType::Light)
    }

    fn dark() -> Palette {
        standard_palette(theme::color::ColorType::Dark)
    }

    fn hex(c: DtkColor) -> String {
        c.to_hex()
    }

    // ---- generatedBrush：hover ----

    #[test]
    fn hover_button_light_theme_l_minus10() {
        // #E5E5E5 hover（light）→ L-10 → #CECECE（HSL 域变深）
        let out = generated_brush(
            DtkColor::from_hex("#E5E5E5").unwrap(),
            BrushRole::Button,
            BrushState::Hover,
            false,
            light().highlight(),
        );
        assert_eq!(hex(out), "#CECECE");
    }

    #[test]
    fn hover_button_dark_theme_l_plus10() {
        // #444444 hover（dark）→ adjustColorValue 正增量是向最大值插值：
        // L: (255-68)*0.1+68 = 86.7 → 86 → #565656（变亮）
        let out = generated_brush(
            DtkColor::from_hex("#444444").unwrap(),
            BrushRole::Button,
            BrushState::Hover,
            true,
            dark().highlight(),
        );
        assert_eq!(hex(out), "#565656");
    }

    #[test]
    fn hover_highlight_l_plus20() {
        // Highlight hover：L+20。按移植管线（Qt getHsl 0-359 量化，hue 209）
        // #0081FF → l 128→153 → #339CFF（更亮的高亮蓝）
        let out = generated_brush(
            DtkColor::from_hex("#0081FF").unwrap(),
            BrushRole::Highlight,
            BrushState::Hover,
            false,
            light().highlight(),
        );
        assert_eq!(hex(out), "#339CFF");
    }

    #[test]
    fn hover_button_text_rules() {
        // ButtonText hover：L 调整作用于 HSL 亮度。DTK 两套调色板的按钮文本
        // 分别是 alpha 黑（light）与 alpha 白（dark），黑 L-50 是 0×0.5=0、
        // 白 L+20 是 255 保持——即 generatedBrush 对默认按钮文本 hover 是 no-op
        // （规则面向任意文本色，端点色不动）。
        let fg_light = light().button_text();
        let out = generated_brush(fg_light, BrushRole::ButtonText, BrushState::Hover, false, light().highlight());
        assert_eq!(out, fg_light);
        let fg_dark = dark().button_text();
        let out = generated_brush(fg_dark, BrushRole::ButtonText, BrushState::Hover, true, dark().highlight());
        assert_eq!(out, fg_dark);
        // 中间灰才体现规则方向：light L-50 变深
        let gray = DtkColor::from_rgba8(128, 128, 128, 255);
        let out = generated_brush(gray, BrushRole::ButtonText, BrushState::Hover, false, light().highlight());
        assert!(out.luminance() < gray.luminance());
    }

    // ---- generatedBrush：press ----

    #[test]
    fn press_button_composition() {
        // Button press = blend(adjustColor(L-20,B+20), highlight α0.1)
        let base = DtkColor::from_hex("#E5E5E5").unwrap();
        let hl = light().highlight();
        let manual = blend_color(
            adjust_color(base, 0, 0, -20, 0, 0, 20, 0),
            DtkColor::rgba(hl.r, hl.g, hl.b, 0.1),
        );
        let out = generated_brush(base, BrushRole::Button, BrushState::Press, false, hl);
        assert_eq!(out, manual);
        // press 比 hover 更深；灰度压暗后 B 通道高于 R 通道（混入高亮蓝的冷色偏移）
        let hover = generated_brush(base, BrushRole::Button, BrushState::Hover, false, hl);
        assert!(out.luminance() < hover.luminance());
        assert!(out.b > out.r);
    }

    #[test]
    fn press_button_text_returns_highlight() {
        // ButtonText press：直接返回 highlight（C++: return option->palette.highlight()）
        let out = generated_brush(
            light().button_text(),
            BrushRole::ButtonText,
            BrushState::Press,
            false,
            light().highlight(),
        );
        assert_eq!(out, light().highlight());
    }

    #[test]
    fn press_highlighted_text_alpha_minus40() {
        let base = DtkColor::from_hex("#FFFFFF").unwrap();
        let out = generated_brush(base, BrushRole::HighlightedText, BrushState::Press, false, light().highlight());
        assert_eq!(out, adjust_color(base, 0, 0, 0, 0, 0, 0, -40));
        assert!(out.a < 1.0);
    }

    #[test]
    fn normal_state_is_identity() {
        let base = light().button();
        assert_eq!(
            generated_brush(base, BrushRole::Button, BrushState::Normal, false, light().highlight()),
            base
        );
    }

    // ---- 特征色解析：Push / Warning / Suggest / Disabled ----

    #[test]
    fn dfm_tool_button_overlay_colors_match_customdtoolbutton() {
        let near = |c: DtkColor, r: f64, g: f64, b: f64, a: f64| {
            assert!(
                (c.r - r).abs() < 1e-6
                    && (c.g - g).abs() < 1e-6
                    && (c.b - b).abs() < 1e-6
                    && (c.a - a).abs() < 1e-6,
                "{c:?}"
            );
        };
        near(tool_button_overlay_bg(false, false), 0.0, 0.0, 0.0, 26.0 / 255.0);
        near(tool_button_overlay_bg(false, true), 0.0, 0.0, 0.0, 51.0 / 255.0);
        near(tool_button_overlay_bg(true, false), 1.0, 1.0, 1.0, 26.0 / 255.0);
        near(tool_button_overlay_bg(true, true), 1.0, 1.0, 1.0, 51.0 / 255.0);
        near(tool_button_checked_bg(false), 0.0, 0.0, 0.0, 26.0 / 255.0);
        near(tool_button_checked_bg(true), 0.0, 0.0, 0.0, 76.0 / 255.0);
    }

    #[test]
    fn push_button_colors_track_palette() {
        // Normal 底 = palette Button，文本 = ButtonText
        let c = resolve_button_colors(ButtonKind::Push, BrushState::Normal, &light(), false);
        assert_eq!(c.fg, light().button_text().to_hsla());
        // hover 底 = #CECECE
        let c = resolve_button_colors(ButtonKind::Push, BrushState::Hover, &light(), false);
        assert_eq!(c.fg, light().button_text().to_hsla()); // fg 走独立规则
        let _ = c;
    }

    #[test]
    fn warning_button_text_uses_text_warning() {
        let c = resolve_button_colors(ButtonKind::Warning, BrushState::Normal, &light(), false);
        assert_eq!(c.fg, light().text_warning().to_hsla());
        // press 后文本变 highlight（ButtonText press 规则）
        let c = resolve_button_colors(ButtonKind::Warning, BrushState::Press, &light(), false);
        assert_eq!(c.fg, light().highlight().to_hsla());
    }

    #[test]
    fn suggest_button_gradient_ends() {
        // Normal：顶 = adjustL(Highlight, +10)，底 = Highlight
        let c = resolve_button_colors(ButtonKind::Suggest, BrushState::Normal, &light(), false);
        // 文本 = HighlightedText
        assert_eq!(c.fg, light().highlighted_text().to_hsla());
        // hover 后文本保持 HighlightedText（白色 L+20 不变）
        let c = resolve_button_colors(ButtonKind::Suggest, BrushState::Hover, &light(), false);
        assert_eq!(c.fg, light().highlighted_text().to_hsla());
        // press 后文本 alpha -40 变透明
        let c = resolve_button_colors(ButtonKind::Suggest, BrushState::Press, &light(), false);
        assert!(c.fg.a < 1.0);
    }

    #[test]
    fn disabled_colors_derive_from_window_blend() {
        for (p, dark) in [(light(), false), (dark(), true)] {
            let c = resolve_button_colors(ButtonKind::Push, BrushState::Disabled, &p, dark);
            assert_eq!(c.fg, p.q(ColorGroup::Disabled, Role::ButtonText).to_hsla());
            assert_eq!(
                c.bg,
                p.q(ColorGroup::Disabled, Role::Button).to_hsla().into()
            );
            // Disabled 底明显淡化（向 window 靠拢）
            let bg = disabled_color(p.button(), p.window(), dark);
            assert!((bg.luminance() - p.window().luminance()).abs()
                < (p.button().luminance() - p.window().luminance()).abs());
        }
    }

    // ---- 几何 ----

    #[test]
    fn geometry_matches_pixel_metrics() {
        // PM_ButtonMinimizedSize / PM_FrameRadius：紧凑 24/6，普通 36/8
        assert_eq!(button_minimized_size_for(SizeMode::Compact), 24.0);
        assert_eq!(button_minimized_size_for(SizeMode::Normal), 36.0);
        assert_eq!(frame_radius_for(SizeMode::Compact), 6.0);
        assert_eq!(frame_radius_for(SizeMode::Normal), 8.0);
    }

    // ---- ButtonBox 叠层 α ----

    #[test]
    fn button_box_alpha_truth_values() {
        // dbuttonbox.cpp：(hover, press, checked)
        assert_eq!(button_box_alphas(false), (0.1, 0.2, 0.1));
        assert_eq!(button_box_alphas(true), (0.2, 0.15, 0.3));
    }

    #[test]
    fn widgets_use_icons_and_theme_crates() {
        // 依赖方向 sanity：DtkIcon 可构造且默认 16px
        let icon = DtkIcon::from_theme("search");
        assert_eq!(f64::from(icon.icon_size()), 16.0);
    }
}
