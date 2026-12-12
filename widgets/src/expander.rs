//! Fluent ExExpander（WinUI 3 Expander 语义直译，T16/B9）——上/下双向展开的
//! Header/Content 折叠容器。
//!
//! 真值来源：参照克隆 `ExWidgets/controls/exexpander.{h,cpp}`（master @
//! 616cb092，2026-12-09；**全自绘控件——fluentui3style.cpp 零 Expander 覆写**，
//! 无 QProxyStyle 路径）+ 色板 `FluentUI3Colors/fluentui3colors.h`
//! （WINUI3Colors 表）。
//!
//! 结构（源码常量，匿名 namespace）：
//! - **Header**（QAbstractButton checkable，StrongFocus）：min 96×48；文本左内距
//!   16（HeaderContentPadding）、文本区右边距 60（ChevronContentSpacing 20 +
//!   ChevronButtonSize 32 + ChevronTrailingMargin 8，updateLayoutMargins）；文本
//!   QLabel wordWrap，headerWidget 优先（setHeaderWidget 替换整个文本区）。
//! - **Chevron**：32×32 圆角 4、右距 8、垂直居中；header hover/按下时显示底色
//!   （underMouse 判定在整个 header 上）；字形随展开进度旋转
//!   `angle = down ? 180×p : 180×(1−p)`（Down：收起朝下/展开朝上，Up 相反）。
//! - **Content**：每面板独立绘制（bg 卡底 + 左右边 + 远端横边——该横线兼作相邻
//!   面板分隔线；近端边由 Header 或相邻面板承担）；面板四边内距 16、min 高 48；
//!   多面板时第一添加项紧邻 Header，Up 方向整体倒序（rebuildContentLayout）；
//!   距 Header 最远的面板承担容器外侧圆角（outerEdge），其余连接边均为直角。
//! - **连续容器圆角**（roundedPanelPath）：Header 连接 Content 时近端两角直角
//!   （connected = expanded && hasContentWidgets，按展开目标态取值——收起动画
//!   中 Header 已恢复全圆角），未连接时全圆角 r=4。
//! - **动画**：QVariantAnimation（纯动画类，**非** QNumberStyleAnimation）+
//!   OutCubic——缓动有效；时长：展开 = `167×2−1 = 333ms`、收起 = 167ms（源注释
//!   「与 WinUI3 一致：收起 167 ms，展开约 333 ms」）；Qt 可从当前进度续播，
//!   gpui with_animation 为重放式（epoch 换 key 重播）——中断语义近似，在案。
//! - **揭示方向**：Down 从顶部向下揭示（clip 锚顶）；Up 从底部向上揭示
//!   （clip 锚底：`clipY = h−visible`、`panelY = visible−full`）——gpui 侧以
//!   `justify_end` + `overflow_hidden` 复刻（内容底锚，等价 panelY 偏移）。
//! - **色板**（WINUI3Colors light/dark）：卡底 = cardBackgroundFillColorDefault
//!   （white α179/255 / α13/255）预合成到 base（winUI3CardBackgroundColor 普通
//!   模式取不透明 base）；边框 = cardStrokeColorBalanced #E9E9E9/#252525（固定
//!   值）；chevron 底 = subtleHighlightColor 黑 α4% / 白 α6.05%（hover）、
//!   subtlePressedColor 黑 α5.5% / 白 α4.19%（按下）；字形 = QPalette::Text。
//!
//! 与 Qt 的差异（在案）：gpui 无 sizeHint，Content 自然高度由 prepaint 测量
//! （on_children_prepainted + defer 刷新，menu 同款两阶段管线；内容高度变化
//! 自动重测）；`expanding()/collapsed()/expansionFinished()` 属动画完成时点
//! 信号，gpui 无动画完成回调——以切换时点的 `on_change` 近似（≈ expandedChanged
//! + expanding 合一）；focus ring = PE_FrameFocusRect 内缩 3 的 1px 矩形
//! （chameleon 无该原语真值取样，以 WindowText 近似）；键盘激活（Space，
//! 及 Enter）由 gpui 内建 track_focus+on_click 的 activation key 链路承担
//! （div.rs key down 记挂 + key up 映射 click；自写 on_key_down 会双重触发），
//! track_focus 自带 mousedown 聚焦 = Qt StrongFocus；Enter 在 QAbstractButton
//! 不激活而 gpui 激活——偏差在案（与 WinUI 口径一致）。

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, point, px, Animation, AnimationExt as _, AnyElement, App, Bounds, Div, ElementId,
    Entity, FocusHandle, IntoElement, MouseButton, PathBuilder, Pixels,
    RenderOnce, SharedString, Window,
};

use theme::color::{blend_color, DtkColor};
use theme::palette::Palette;
use theme::ActiveDtkTheme;
use theme::ColorType;

use crate::a11y::{self, A11yExt};
use crate::buttons::child_id;
use crate::flags::{read_flag, set_flag};
use crate::motion::ease_out_cubic;

// ---------------------------------------------------------------------------
// 规格常量（exexpander.cpp 匿名 namespace）
// ---------------------------------------------------------------------------

/// `CornerRadius`：卡面圆角。
pub const EXPANDER_CORNER_RADIUS: f64 = 4.0;
/// `ExpanderMinWidth`。
pub const EXPANDER_MIN_WIDTH: f64 = 96.0;
/// `HeaderMinHeight`（ContentPanel 的 setMinimumHeight 同值）。
pub const EXPANDER_HEADER_MIN_HEIGHT: f64 = 48.0;
/// `HeaderContentPadding` = `ContentPadding` = 16（文本左内距 / 面板四边内距）。
pub const EXPANDER_CONTENT_PADDING: f64 = 16.0;
/// `ChevronContentSpacing`：文本区与 chevron 按钮间距。
pub const EXPANDER_CHEVRON_CONTENT_SPACING: f64 = 20.0;
/// `ChevronTrailingMargin`：chevron 按钮右距。
pub const EXPANDER_CHEVRON_TRAILING_MARGIN: f64 = 8.0;
/// `ChevronButtonSize`：chevron 按钮边长（圆角同 CornerRadius）。
pub const EXPANDER_CHEVRON_BUTTON_SIZE: f64 = 32.0;
/// 文本区右边距 = spacing + size + margin（updateLayoutMargins 的 chevronSide）。
pub const EXPANDER_TEXT_TRAILING: f64 =
    EXPANDER_CHEVRON_CONTENT_SPACING + EXPANDER_CHEVRON_BUTTON_SIZE + EXPANDER_CHEVRON_TRAILING_MARGIN;
/// chevron 字形半幅（Segoe MDL2 ChevronDownMed @15px ≈ 10×6 的包盒）。
pub const EXPANDER_CHEVRON_GLYPH_HW: f64 = 5.0;
pub const EXPANDER_CHEVRON_GLYPH_HH: f64 = 3.0;
/// 展开动画时长（`setDuration(167×2−1)`，源注释「展开约 333 ms」）。
pub const EXPANDER_EXPAND_MS: u64 = 333;
/// 收起动画时长（`m_animationDuration` 缺省 167）。
pub const EXPANDER_COLLAPSE_MS: u64 = 167;
/// 卡底混合 α：cardBackgroundFillColorDefault light = white 179/255。
pub const EXPANDER_CARD_FILL_ALPHA_LIGHT: f64 = 179.0 / 255.0;
/// 卡底混合 α：cardBackgroundFillColorDefault dark = white 13/255。
pub const EXPANDER_CARD_FILL_ALPHA_DARK: f64 = 13.0 / 255.0;
/// focus ring 内缩（QStyleOptionFocusRect `rect().adjusted(3,3,-3,-3)`）。
pub const EXPANDER_FOCUS_INSET: f64 = 3.0;

// ---------------------------------------------------------------------------
// 颜色（WINUI3Colors 表）
// ---------------------------------------------------------------------------

/// 卡底：cardBackgroundFillColorDefault（white α179/α13）预合成到 base
/// （winUI3CardBackgroundColor 普通模式路径；blend_color 截断语义下 dark base
/// #282828 → #323232，Qt qRound 为 #333333，差 1/255 在案）。
pub fn expander_card_background(p: &Palette) -> DtkColor {
    let alpha = match p.color_type {
        ColorType::Dark => EXPANDER_CARD_FILL_ALPHA_DARK,
        _ => EXPANDER_CARD_FILL_ALPHA_LIGHT,
    };
    blend_color(p.base(), DtkColor::from_rgba8(255, 255, 255, (alpha * 255.0).round() as u8))
}

/// 边框：cardStrokeColorBalanced（固定值 #E9E9E9 / #252525，非 α 混合）。
pub fn expander_card_border(p: &Palette) -> DtkColor {
    match p.color_type {
        ColorType::Dark => DtkColor::from_hex("#252525").expect("cardStrokeColorBalanced dark"),
        _ => DtkColor::from_hex("#E9E9E9").expect("cardStrokeColorBalanced light"),
    }
}

/// chevron 按钮 hover 底：subtleHighlightColor（黑 α4% / 白 α6.05%）。
pub fn expander_chevron_hover(p: &Palette) -> DtkColor {
    match p.color_type {
        ColorType::Dark => DtkColor::from_rgba8(255, 255, 255, 15),
        _ => DtkColor::from_rgba8(0, 0, 0, 10),
    }
}

/// chevron 按钮按下底：subtlePressedColor（黑 α5.5% / 白 α4.19%）。
pub fn expander_chevron_press(p: &Palette) -> DtkColor {
    match p.color_type {
        ColorType::Dark => DtkColor::from_rgba8(255, 255, 255, 11),
        _ => DtkColor::from_rgba8(0, 0, 0, 14),
    }
}

// ---------------------------------------------------------------------------
// 纯几何（roundedPanelPath / updatePanelGeometry / paintEvent）
// ---------------------------------------------------------------------------

/// Header 圆角四元组 (tl, tr, br, bl)：roundedPanelPath 直译——
/// `roundTL/TR = !connected || down`、`roundBR/BL = !connected || !down`
/// （连接边（近 Content 端）恒直角，远端恒圆角；未连接时全圆角）。
pub fn expander_header_radii(connected: bool, down: bool) -> (bool, bool, bool, bool) {
    let tl = !connected || down;
    let tr = !connected || down;
    let br = !connected || !down;
    let bl = !connected || !down;
    (tl, tr, br, bl)
}

/// 视口揭示高度 = 完整高度 × 进度（0..=1 钳制）。
pub fn expander_viewport_height(full: f64, progress: f32) -> f64 {
    full.max(0.0) * progress.clamp(0.0, 1.0) as f64
}

/// 内容栈锚点：Down 锚顶（0）；Up 锚底（clipY = h−visible 语义下栈顶 =
/// `visible − full`，负偏移——底对齐、从底部长出）。
pub fn expander_stack_top(up: bool, visible: f64, full: f64) -> f64 {
    if up {
        visible - full
    } else {
        0.0
    }
}

/// chevron 旋转角（paintEvent `angle = down ? 180×p : 180×(1−p)`）。
pub fn expander_chevron_angle(down: bool, progress: f32) -> f64 {
    let p = progress.clamp(0.0, 1.0) as f64;
    if down {
        180.0 * p
    } else {
        180.0 * (1.0 - p)
    }
}

/// chevron 折线三点：⌄（臂上尖下）绕中心旋转 `angle_deg`。
pub fn expander_chevron_points(angle_deg: f64, cx: f64, cy: f64, hw: f64, hh: f64) -> [(f64, f64); 3] {
    let base = [(cx - hw, cy - hh), (cx, cy + hh), (cx + hw, cy - hh)];
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    base.map(|(x, y)| {
        let dx = x - cx;
        let dy = y - cy;
        (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
    })
}

/// 切换后动画时长（展开 333 / 收起 167；`setDuration(duration×剩余比例)` 的
/// 续播近似由重播承担）。
pub fn expander_animation_ms(expanded: bool) -> u64 {
    if expanded {
        EXPANDER_EXPAND_MS
    } else {
        EXPANDER_COLLAPSE_MS
    }
}

// ---------------------------------------------------------------------------
// 状态（Entity 持有；DrawerState 同款宿主模式）
// ---------------------------------------------------------------------------

/// 展开方向（`ExpandDirection`，缺省 Down）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpandDirection {
    /// Header 在上、Content 向下揭示。
    Down,
    /// Content 在上、Header 在下，内容向上揭示。
    Up,
}

/// ExExpander 状态（expanded / direction / 动画开关与代次 / 测量内容高）。
#[derive(Clone)]
pub struct ExpanderState {
    /// 目标展开状态（`isExpanded`）。
    pub expanded: bool,
    /// 展开方向（`expandDirection`，缺省 Down）。
    pub direction: ExpandDirection,
    /// 动画开关（`isAnimationEnabled`，缺省 true）。
    pub animation_enabled: bool,
    /// 动画代次：每次切换自增，作为 with_animation 的 key（0 = 初始无动画）。
    pub animation_epoch: u64,
    /// Content 自然高（prepaint 测量；0 = 未测量）。
    pub content_height: f64,
    /// Header 焦点句柄（track_focus / Space 触发）。
    pub focus: Option<FocusHandle>,
}

impl ExpanderState {
    pub fn new(cx: &mut App) -> Self {
        Self {
            expanded: false,
            direction: ExpandDirection::Down,
            animation_enabled: true,
            animation_epoch: 0,
            content_height: 0.0,
            focus: Some(cx.focus_handle()),
        }
    }

    /// `setExpanded`：纯状态转移；值变化时返回 true 并推进动画代次。
    pub fn apply_expand(&mut self, expanded: bool) -> bool {
        if self.expanded == expanded {
            return false;
        }
        self.expanded = expanded;
        self.animation_epoch = self.animation_epoch.wrapping_add(1);
        true
    }

    /// `toggle`。
    pub fn toggle(&mut self) -> bool {
        self.apply_expand(!self.expanded)
    }

    /// `setExpandDirection`：方向切换即时重建布局，不推进动画代次。
    pub fn apply_direction(&mut self, direction: ExpandDirection) -> bool {
        if self.direction == direction {
            return false;
        }
        self.direction = direction;
        true
    }
}

/// `setExpanded`：切换展开态（变化时推进动画代次）。
pub fn set_expander_expanded(state: &Entity<ExpanderState>, expanded: bool, cx: &mut App) {
    state.update(cx, |s, cx| {
        if s.apply_expand(expanded) {
            cx.notify();
        }
    });
}

/// `toggle`：展开 ↔ 收起。
pub fn toggle_expander(state: &Entity<ExpanderState>, cx: &mut App) {
    let expanded = !state.read(cx).expanded;
    set_expander_expanded(state, expanded, cx);
}

/// `setExpandDirection`。
pub fn set_expander_direction(state: &Entity<ExpanderState>, direction: ExpandDirection, cx: &mut App) {
    state.update(cx, |s, cx| {
        if s.apply_direction(direction) {
            cx.notify();
        }
    });
}

/// `setAnimationEnabled`。
pub fn set_expander_animation_enabled(state: &Entity<ExpanderState>, enabled: bool, cx: &mut App) {
    state.update(cx, |s, cx| {
        if s.animation_enabled != enabled {
            s.animation_enabled = enabled;
            cx.notify();
        }
    });
}

// ---------------------------------------------------------------------------
// Expander 元素
// ---------------------------------------------------------------------------

/// ExExpander 折叠容器：Header（文本或自定义控件）+ 可选多个 Content 面板，
/// 上/下双向展开。内容高度由 prepaint 自动测量，无需调用方给出。
#[derive(gpui_kit::IntoElement)]
pub struct Expander {
    id: ElementId,
    state: Entity<ExpanderState>,
    header_text: Option<SharedString>,
    header_widget: Option<AnyElement>,
    contents: Vec<AnyElement>,
    on_change: Option<Rc<dyn Fn(bool, &mut Window, &mut App)>>,
}

impl Expander {
    pub fn new(id: impl Into<ElementId>, state: &Entity<ExpanderState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            header_text: None,
            header_widget: None,
            contents: Vec::new(),
            on_change: None,
        }
    }

    /// Header 文本（QLabel wordWrap；`setHeaderWidget` 时被替换）。
    pub fn header_text(mut self, text: impl Into<SharedString>) -> Self {
        self.header_text = Some(text.into());
        self
    }

    /// Header 自定义控件（`setHeaderWidget`：替换整个文本区，交互子控件自管
    /// 点击，Header 其余区域仍用于展开/收起）。
    pub fn header_widget(mut self, widget: impl IntoElement) -> Self {
        self.header_widget = Some(widget.into_any_element());
        self
    }

    /// 追加一个 Content 面板（`addContentWidget`；多次调用多面板）。
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.contents.push(content.into_any_element());
        self
    }

    /// 切换回调（点击 / Space；≈ expandedChanged + expanding 合一，动画完成
    /// 时点信号在案近似）。
    pub fn on_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Expander {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let st = self.state.read(cx).clone();

        let down = st.direction == ExpandDirection::Down;
        let has_content = !self.contents.is_empty();
        // connected 按展开目标态取值（收起动画中 Header 已恢复全圆角）。
        let connected = st.expanded && has_content;
        let radius = EXPANDER_CORNER_RADIUS as f32;
        let card_bg = expander_card_background(&p);
        let border = expander_card_border(&p);
        let full = st.content_height;
        let up = !down;

        // ---- Header ----
        let header_id = child_id(&self.id, "header");
        let hover = read_flag(&header_id, "hover", cx);
        let pressed = read_flag(&header_id, "press", cx);
        let focused = st.focus.as_ref().map(|f| f.is_focused(window)).unwrap_or(false);
        let chevron_bg = if pressed {
            expander_chevron_press(&p).to_hsla()
        } else {
            expander_chevron_hover(&p).to_hsla()
        };
        let (tl, tr, br, bl) = expander_header_radii(connected, down);
        let text = self.header_text.clone();
        let label_area = if let Some(widget) = self.header_widget {
            div().flex_1().min_w_0().child(widget)
        } else {
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(p.window_text().to_hsla())
                .child(text.unwrap_or_default().to_string())
        };
        let chevron_angle = expander_chevron_angle(down, if st.expanded { 1.0 } else { 0.0 });
        let chevron_color = p.text().to_hsla();
        // 动画激活条件与 viewport 同源（Qt：header/viewport 由同一个
        // QVariantAnimation 驱动；gpui 侧两个同 id-epoch、同时长缓动的
        // with_animation 同帧起播 = 视觉同步，在案）。
        let anim_active = st.animation_enabled && st.animation_epoch > 0 && full > 0.0;
        let anim_ms = expander_animation_ms(st.expanded);

        let mut header = div()
            .id(header_id.clone())
            .min_w(px(EXPANDER_MIN_WIDTH as f32))
            .min_h(px(EXPANDER_HEADER_MIN_HEIGHT as f32))
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_center()
            .pl(px(EXPANDER_CONTENT_PADDING as f32))
            .pr(px(EXPANDER_TEXT_TRAILING as f32))
            .bg(card_bg.to_hsla())
            .border_1()
            .border_color(border.to_hsla())
            .rounded_tl(if tl { px(radius) } else { px(0.) })
            .rounded_tr(if tr { px(radius) } else { px(0.) })
            .rounded_br(if br { px(radius) } else { px(0.) })
            .rounded_bl(if bl { px(radius) } else { px(0.) })
            .cursor_pointer()
            .on_hover({
                let hid = header_id.clone();
                move |entered: &bool, window, cx| {
                    set_flag(&hid, "hover", *entered, window, cx);
                }
            })
            .on_mouse_down(MouseButton::Left, {
                let pid = header_id.clone();
                move |_: &gpui_kit::MouseDownEvent, window, cx| {
                    set_flag(&pid, "press", true, window, cx);
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let pid = header_id.clone();
                move |_: &gpui_kit::MouseUpEvent, window, cx| {
                    set_flag(&pid, "press", false, window, cx);
                }
            });

        // 点击 / Space 切换（QAbstractButton clicked → toggle）。Space/Enter
        // 的激活由 gpui 内建链路承担：track_focus + on_click 的元素聚焦后，
        // key down 记挂、key up 映射为 click（div.rs activation key 机制）
        // ——自写 on_key_down 会与它双重触发（toggle+untoggle = 净零，实机
        // 抓出）；track_focus 自带 mousedown 聚焦 = Qt StrongFocus 语义。
        // Enter 在 Qt QAbstractButton 不激活（属对话框默认按钮），gpui 内建
        // 一并激活——偏差在案（与 WinUI 口径一致）。
        let state_for_click = self.state.clone();
        let on_change = self.on_change.clone();
        header = header.on_click(move |_, window, cx| {
            toggle_expander(&state_for_click, cx);
            let expanded = state_for_click.read(cx).expanded;
            if let Some(handler) = &on_change {
                handler(expanded, window, cx);
            }
        });
        if let Some(focus) = st.focus.clone() {
            header = header.track_focus(&focus);
        }

        header = header
            .a11y_role(a11y::Role::Button)
            .a11y_id(format!("expander-{:?}", self.id))
            .a11y_expanded(st.expanded);
        if let Some(text) = &self.header_text {
            header = header.a11y_label(text.clone());
        }

        // chevron 按钮：32×32 圆角 4，右距 8 垂直居中（由 pr 60 收尾）；底色
        // 仅 header hover/按下时显示（underMouse 在整个 header 上）。
        // canvas 在定尺寸父级内必须 absolute inset_0（T2：默认 0×0 静默不画）；
        // Path 用窗口绝对坐标，须加 origin（treeview 同款）。
        let chevron_canvas = move |angle: f64| -> AnyElement {
            canvas(
                move |bounds, _, _| bounds,
                move |bounds, _, window, _| {
                    let ox = f64::from(bounds.origin.x);
                    let oy = f64::from(bounds.origin.y);
                    let w = f64::from(bounds.size.width);
                    let h = f64::from(bounds.size.height);
                    let pts = expander_chevron_points(
                        angle,
                        ox + w / 2.0,
                        oy + h / 2.0,
                        EXPANDER_CHEVRON_GLYPH_HW,
                        EXPANDER_CHEVRON_GLYPH_HH,
                    );
                    let mut b = PathBuilder::stroke(px(1.5));
                    b.move_to(point(px(pts[0].0 as f32), px(pts[0].1 as f32)));
                    b.line_to(point(px(pts[1].0 as f32), px(pts[1].1 as f32)));
                    b.line_to(point(px(pts[2].0 as f32), px(pts[2].1 as f32)));
                    if let Ok(path) = b.build() {
                        window.paint_path(path, chevron_color);
                    }
                },
            )
            .absolute()
            .inset_0()
            .into_any_element()
        };
        // 字形随展开进度旋转（paintEvent：angle = down ? 180p : 180(1−p)）——
        // 动画期逐帧重建 canvas（with_animation 闭包每帧拿新鲜基座元素，
        // el.child 不累积；T7/T15 同款机制），静止期按目标态定格。
        let chevron_inner: AnyElement = if anim_active {
            let down_c = down;
            let expanded_c = st.expanded;
            div()
                .absolute()
                .inset_0()
                .with_animation(
                    child_id(&self.id, format!("chevron-{}", st.animation_epoch)),
                    Animation::new(Duration::from_millis(anim_ms)).with_easing(ease_out_cubic),
                    move |el, t| {
                        let progress = if expanded_c { t } else { 1.0 - t };
                        el.child(chevron_canvas(expander_chevron_angle(down_c, progress)))
                    },
                )
                .into_any_element()
        } else {
            div()
                .absolute()
                .inset_0()
                .child(chevron_canvas(chevron_angle))
                .into_any_element()
        };
        let chevron = div()
            .relative()
            .flex_shrink_0()
            .size(px(EXPANDER_CHEVRON_BUTTON_SIZE as f32))
            .rounded(px(radius))
            .when(hover || pressed, |d| d.bg(chevron_bg))
            .child(chevron_inner);

        header = header.child(label_area).child(chevron);

        // focus ring：PE_FrameFocusRect 内缩 3 的 1px 矩形（近似色在案）。
        if focused {
            header = header.child(
                div()
                    .absolute()
                    .left(px(EXPANDER_FOCUS_INSET as f32))
                    .top(px(EXPANDER_FOCUS_INSET as f32))
                    .right(px(EXPANDER_FOCUS_INSET as f32))
                    .bottom(px(EXPANDER_FOCUS_INSET as f32))
                    .border_1()
                    .rounded(px(radius))
                    .border_color(p.window_text().to_hsla()),
            );
        }

        // ---- Content ----
        let mut root = div()
            .min_w(px(EXPANDER_MIN_WIDTH as f32))
            .w_full()
            .flex()
            .flex_col();

        if has_content {
            // 面板视觉序：Down 顺序（第一项紧邻 Header）；Up 倒序
            // （rebuildContentLayout 反向 addWidget）。
            let mut panels = self.contents;
            if up {
                panels.reverse();
            }
            let n = panels.len();
            let stack = {
                let mut stack = div().w_full().flex().flex_col().flex_shrink_0();
                for (i, content) in panels.into_iter().enumerate() {
                    // 最远端面板承担容器外侧圆角（outerEdge）。
                    let outer = i == n - 1;
                    stack = stack.child(
                        div()
                            .w_full()
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .p(px(EXPANDER_CONTENT_PADDING as f32))
                            .min_h(px(EXPANDER_HEADER_MIN_HEIGHT as f32))
                            .bg(card_bg.to_hsla())
                            .border_l_1()
                            .border_r_1()
                            .border_b_1()
                            .border_color(border.to_hsla())
                            .when(outer, |d| {
                                d.rounded_bl(px(radius)).rounded_br(px(radius))
                            })
                            .child(content),
                    );
                }
                stack
            };

            // 内容栈底锚（Up）等价 `panelY = visible − full`；overflow_hidden
            // 裁剪 = clip 窗口。栈 flex_shrink_0 保持自然高（T11）。
            let measured = self.state.downgrade();
            let viewport_base = |el: Div| {
                el.w_full()
                    .flex_shrink_0()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .when(up, |d| d.justify_end())
                    // 测量帧 + defer 刷新（menu 同款；prepaint 里直接
                    // refresh 不排帧）。
                    .on_children_prepainted(
                        move |bounds: Vec<Bounds<Pixels>>,
                              window: &mut Window,
                              cx: &mut App| {
                            let Some(b) = bounds.first() else {
                                return;
                            };
                            let height = f64::from(b.size.height);
                            let Some(state) = measured.upgrade() else {
                                return;
                            };
                            let prev = state.read(cx).content_height;
                            if (prev - height).abs() > 0.5 {
                                state.update(cx, |s, _| s.content_height = height);
                                window.defer(cx, |window, _cx| window.refresh());
                            }
                        },
                    )
            };

            let viewport: AnyElement = if anim_active {
                let expanded = st.expanded;
                viewport_base(div())
                    .child(stack)
                    .with_animation(
                        child_id(&self.id, format!("reveal-{}", st.animation_epoch)),
                        Animation::new(Duration::from_millis(anim_ms)).with_easing(ease_out_cubic),
                        move |el, t| {
                            let progress = if expanded { t } else { 1.0 - t };
                            el.h(px(expander_viewport_height(full, progress) as f32))
                        },
                    )
                    .into_any_element()
            } else {
                let height = if st.expanded { full } else { 0.0 };
                viewport_base(div())
                    .h(px(height as f32))
                    .child(stack)
                    .into_any_element()
            };

            root = if down {
                root.child(header).child(viewport)
            } else {
                root.child(viewport).child(header)
            };
        } else {
            root = root.child(header);
        }

        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use theme::palette::standard_palette;

    #[test]
    fn expander_constants_match_source() {
        // exexpander.cpp 匿名 namespace 常量。
        assert_eq!(EXPANDER_CORNER_RADIUS, 4.0);
        assert_eq!(EXPANDER_MIN_WIDTH, 96.0);
        assert_eq!(EXPANDER_HEADER_MIN_HEIGHT, 48.0);
        assert_eq!(EXPANDER_CONTENT_PADDING, 16.0);
        assert_eq!(EXPANDER_CHEVRON_CONTENT_SPACING, 20.0);
        assert_eq!(EXPANDER_CHEVRON_TRAILING_MARGIN, 8.0);
        assert_eq!(EXPANDER_CHEVRON_BUTTON_SIZE, 32.0);
        // 文本区右边距 = 20 + 32 + 8（updateLayoutMargins 的 chevronSide）。
        assert_eq!(EXPANDER_TEXT_TRAILING, 60.0);
        // 动画时长（源注释：收起 167ms、展开约 333ms = 167×2−1）。
        assert_eq!(EXPANDER_COLLAPSE_MS, 167);
        assert_eq!(EXPANDER_EXPAND_MS, 333);
        assert_eq!(expander_animation_ms(true), 333);
        assert_eq!(expander_animation_ms(false), 167);
    }

    #[test]
    fn expander_colors_match_winui3_table() {
        let light = standard_palette(ColorType::Light);
        let dark = standard_palette(ColorType::Dark);
        // 卡底：white α179/255 over base（light base 白 → 白）；
        // dark = 截断混合（blend_color 的 int 截断，Qt qRound #333333 差 1 在案）。
        assert_eq!(expander_card_background(&light).to_hex(), "#FFFFFF");
        assert_eq!(expander_card_background(&dark).to_hex(), "#323232");
        // 边框：cardStrokeColorBalanced 固定值。
        assert_eq!(expander_card_border(&light).to_hex(), "#E9E9E9");
        assert_eq!(expander_card_border(&dark).to_hex(), "#252525");
        // chevron 底：subtleHighlight（黑 α10/255 / 白 α15/255）与
        // subtlePressed（黑 α14/255 / 白 α11/255）。
        assert_eq!(expander_chevron_hover(&light).to_hex(), "#0000000A");
        assert_eq!(expander_chevron_press(&light).to_hex(), "#0000000E");
        assert_eq!(expander_chevron_hover(&dark).to_hex(), "#FFFFFF0F");
        assert_eq!(expander_chevron_press(&dark).to_hex(), "#FFFFFF0B");
    }

    #[test]
    fn expander_header_radii_follow_connection_side() {
        let r = EXPANDER_CORNER_RADIUS;
        // Down + 连接：上圆下直；Up + 连接：上直下圆。
        assert_eq!(expander_header_radii(true, true), (true, true, false, false));
        assert_eq!(expander_header_radii(true, false), (false, false, true, true));
        // 未连接（无内容或已收起）：全圆角。
        assert_eq!(expander_header_radii(false, true), (true, true, true, true));
        assert_eq!(expander_header_radii(false, false), (true, true, true, true));
        // 半径值本身恒 4。
        let _ = r;
    }

    #[test]
    fn expander_viewport_and_stack_anchor_by_direction() {
        // 揭示高度 = full × p，越界钳制。
        assert_eq!(expander_viewport_height(200.0, 0.0), 0.0);
        assert_eq!(expander_viewport_height(200.0, 0.5), 100.0);
        assert_eq!(expander_viewport_height(200.0, 1.5), 200.0);
        assert_eq!(expander_viewport_height(-5.0, 1.0), 0.0);
        // Down 锚顶（栈顶恒 0）；Up 锚底（栈顶 = visible − full，负偏移）。
        assert_eq!(expander_stack_top(false, 80.0, 200.0), 0.0);
        assert_eq!(expander_stack_top(true, 80.0, 200.0), -120.0);
        assert_eq!(expander_stack_top(true, 200.0, 200.0), 0.0);
    }

    #[test]
    fn expander_chevron_angle_and_points() {
        // Down：收起 0°（朝下）→ 展开 180°（朝上）；Up 相反。
        assert_eq!(expander_chevron_angle(true, 0.0), 0.0);
        assert_eq!(expander_chevron_angle(true, 1.0), 180.0);
        assert_eq!(expander_chevron_angle(false, 0.0), 180.0);
        assert_eq!(expander_chevron_angle(false, 1.0), 0.0);
        assert!((expander_chevron_angle(true, 0.5) - 90.0).abs() < 1e-9);
        // 0°：臂在上、尖朝下；180°：翻转（臂在下、尖朝上）。
        let (cx, cy) = (16.0, 16.0);
        let down = expander_chevron_points(0.0, cx, cy, 5.0, 3.0);
        assert_eq!(down, [(11.0, 13.0), (16.0, 19.0), (21.0, 13.0)]);
        let up = expander_chevron_points(180.0, cx, cy, 5.0, 3.0);
        assert_eq!(up, [(21.0, 19.0), (16.0, 13.0), (11.0, 19.0)]);
        // 90°：尖朝左（顺时针旋转）。
        let left = expander_chevron_points(90.0, cx, cy, 5.0, 3.0);
        assert!((left[1].0 - (cx - 3.0)).abs() < 1e-9);
        assert!((left[1].1 - cy).abs() < 1e-9);
    }

    #[test]
    fn expander_state_transitions_match_qt_slots() {
        let mut cx_none: Option<&mut App> = None;
        let _ = &mut cx_none;
        let mut s = ExpanderState {
            expanded: false,
            direction: ExpandDirection::Down,
            animation_enabled: true,
            animation_epoch: 0,
            content_height: 0.0,
            focus: None,
        };
        // setExpanded：变化推进代次，同值不动。
        assert!(s.apply_expand(true));
        assert_eq!(s.animation_epoch, 1);
        assert!(!s.apply_expand(true));
        assert_eq!(s.animation_epoch, 1);
        // toggle。
        assert!(s.toggle());
        assert!(!s.expanded);
        assert_eq!(s.animation_epoch, 2);
        // 方向切换不推进代次（Qt 即时重建布局、无动画）。
        assert!(s.apply_direction(ExpandDirection::Up));
        assert_eq!(s.direction, ExpandDirection::Up);
        assert_eq!(s.animation_epoch, 2);
        assert!(!s.apply_direction(ExpandDirection::Up));
    }
}
