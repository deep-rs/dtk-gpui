//! DTK 输入族（T11）——DLineEdit/DPasswordEdit/DSearchEdit/DFileChooserEdit/
//! DSpinBox/DTextEdit。
//!
//! 实现策略：编辑内核用 gpui-kit `Input`/`Textarea`/`NumberInput`（DTK 调色板已
//! 经 `theme::theme_json` 映射进 gpui-kit 主题，底色/边框/圆角随亮暗切换），
//! 本 crate 负责把 DTK 像素规格与特征装饰（suggest 眼钮、搜索前缀、文件选择
//! 后钮、数字步进）套上去。
//!
//! 真值来源：
//! - 输入框高：`dstyle.cpp` PM_ButtonMinimizedSize 24/36（DTK 控件统一最小高）。
//! - 右侧特征钮宽：`dlineedit_p.h` defaultButtonWidth = DSizeModeHelper(28, 40)。
//! - 眼钮：`dpasswordedit.cpp`——DSuggestButton 形态 + SP_ShowPassword/HidePassword
//!   切换 echoMode（DTK 的 findQIcon 名为 password_show/password_hide，本机 bloom
//!   未内置，取语义近似的 visibility/view-hidden）。
//! - 搜索框：`dsearchedit.cpp`——search_indicator 前缀图标 + 编辑态清除。
//!   已知简化：DTK 空闲态图标/文本居中、聚焦后图标 OutCubic 滑到 x=10；此处
//!   图标常驻 x=10（滑动/居中动画待后续任务补）。
//! - 文件选择框：`dfilechooseredit.cpp`——LineEdit + DSuggestButton（SP_DirOpenIcon
//!   → folder-open）。
//! - DSpinBox：`dspinbox.cpp`——内部即 DLineEdit + 上下步进（QSpinBox 语义）。
//!   T6 A6：四种加减钮排布（Fluent `spinBoxButtonLayout`）——几何真值
//!   `fluentui3style.cpp subControlRect CC_SpinBox`（PM_SpinBoxFrameWidth=1），
//!   `dspinbox.cpp` 本身无排布定义（继承 QSpinBox 经典竖排）。
//! - 行编辑下划线模式（T8 A8，Fluent 口径）：`fluentui3style.cpp`
//!   drawInputUnderline（≈L8904）——非聚焦底部 1px `inputStrokeBottomDefault`
//!   底衬（亮 #808080/暗 #A0A0A0），聚焦 2px `inputUnderlineFocusedHeight`
//!   Accent 线经 `drawRoundedUnderline`（≈L1239）从中心向两侧展开、稳态覆盖
//!   完整外框、clip 外框圆角（PM_FrameRadius 6/8）。动画 = QNumberStyle
//!   Animation 300ms InOutSine（currentValue 线性覆写）存值续播 → 按 motion
//!   契约落 with_spring（重定向保留当前值，T2/T5 先例）。

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::input::{Input, InputState, NumberInput, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{
    canvas, div, fill, point, px, relative, size, App, AnimationExt as _, Background, Bounds,
    ClickEvent, Div, ElementId, Entity, Focusable, Hsla, IntoElement, KeyDownEvent, PathBuilder,
    RenderOnce, SharedString, SpringAnimation, Stateful, Styled, Window,
};

use icons::DtkIcon;
use theme::color::DtkColor;
use theme::state::SizeMode;
use theme::ActiveDtkTheme;
use theme::font::DtkThemeFontExt;

use crate::a11y;
use crate::buttons::{child_id, resolve_button_colors, BrushState, ButtonKind};
use crate::motion::spring_standard;

/// 旧调用点的缺省 a11y 名：输入实体 id（`*_with` 会再补 `dtk.<kind>.` 前缀）。
fn default_a11y_name<T: 'static>(state: &Entity<T>) -> SharedString {
    state.entity_id().to_string().into()
}

/// 眼钮显示态图标（DTK SP_ShowPassword → findQIcon("password_show")，本机近似）。
pub const ICON_PASSWORD_SHOW: &str = "visibility";
/// 眼钮隐藏态图标（DTK SP_HidePassword → findQIcon("password_hide")，本机近似）。
pub const ICON_PASSWORD_HIDE: &str = "view-hidden";
/// 搜索框前缀图标（DTK SP_IndicatorSearch → findQIcon("search_indicator")）。
pub const ICON_SEARCH: &str = "search";
/// 文件选择钮图标（DTK SP_DirOpenIcon 系）。
pub const ICON_FOLDER_OPEN: &str = "folder-open";

/// DTK 单行输入高 = `max(PM_ButtonMinimizedSize, 行高 + 6)`。
///
/// T59 探针：16px 应用字体下 QLineEdit/DLineEdit sizeHint 高 = 紧凑 **30** /
/// 普通 36；PM 值 24/36 只是最小高。
/// T6：行高注入——主题行高（显式 > 度量 > 回退 24，默认与
/// `APP_FONT_LINE_HEIGHT` 一致，像素基线不变）。
pub fn line_edit_height_for(cx: &App) -> f64 {
    crate::sizemode::line_edit_height(cx.dtk_theme().size_mode(), cx.dtk_line_height())
}

/// 输入框右侧特征钮宽（dlineedit_p.h defaultButtonWidth = element(28, 40)）。
pub fn side_button_width_for(mode: SizeMode) -> f64 {
    crate::sizemode::line_edit_side_button_width(mode)
}

/// 搜索框编辑态图标 x（dsearchedit.cpp 动画终点 `QPoint(10, y)`）。
pub const SEARCH_ICON_EDITING_X: f64 = 10.0;

/// 密码显隐状态机（dpasswordedit.cpp `_q_toggleEchoMode`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EchoMode {
    /// 密文（QLineEdit::Password，DTK 初始态）。
    #[default]
    Password,
    /// 明文（QLineEdit::Normal）。
    Normal,
}

impl EchoMode {
    /// 点击眼钮后的新状态。
    pub fn toggled(self) -> Self {
        match self {
            EchoMode::Password => EchoMode::Normal,
            EchoMode::Normal => EchoMode::Password,
        }
    }

    /// 眼钮当前应显示的图标名（密文时提示"显示密码"）。
    pub fn icon_name(self) -> &'static str {
        match self {
            EchoMode::Password => ICON_PASSWORD_SHOW,
            EchoMode::Normal => ICON_PASSWORD_HIDE,
        }
    }

    /// 是否掩码渲染。
    pub fn is_masked(self) -> bool {
        self == EchoMode::Password
    }
}

/// DSpinBox 数值逻辑（QSpinBox 语义：setValue 截断到范围、stepBy 不回绕）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinBoxLogic {
    pub value: i64,
    pub min: i64,
    pub max: i64,
    pub step: i64,
}

impl SpinBoxLogic {
    /// Qt 默认范围 [0, 99]、步长 1。
    pub fn new() -> Self {
        Self { value: 0, min: 0, max: 99, step: 1 }
    }

    pub fn with_range(mut self, min: i64, max: i64) -> Self {
        self.min = min;
        self.max = max;
        self.value = self.value.clamp(min, max);
        self
    }

    pub fn with_step(mut self, step: i64) -> Self {
        self.step = step.max(1);
        self
    }

    /// `setValue`：截断到 [min, max]。
    pub fn set_value(&mut self, v: i64) {
        self.value = v.clamp(self.min, self.max);
    }

    /// `stepBy(n)`：正向上行到 max 截停，负向下行到 min 截停，不回绕。
    pub fn step_by(&mut self, n: i64) {
        let delta = self.step * n;
        self.value = if delta >= 0 {
            (self.value + delta).min(self.max)
        } else {
            (self.value + delta).max(self.min)
        };
    }

    /// 文本解析（QSpinBox::valueFromText 的无区域设置简化：trim 后取整数）。
    pub fn parse_text(&self, text: &str) -> Option<i64> {
        text.trim().parse::<i64>().ok().map(|v| v.clamp(self.min, self.max))
    }
}

impl Default for SpinBoxLogic {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// T6 A6：SpinBox 四种加减钮排布（Fluent spinBoxButtonLayout 移植）
// ---------------------------------------------------------------------------

/// Fluent `SpinBoxButtonLayout`（fluentui3styleproperties.h）四种加减钮排布
/// （design.md 定名 `SpinBoxArrangement`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpinBoxArrangement {
    /// 上下箭头纵排右侧（ArrowsVertical，Qt/DSpinBox 经典形态；缺省）。
    #[default]
    Vertical,
    /// 箭头分居编辑区两侧（ArrowsHorizontalSides：↓ 左 / ↑ 右）。
    Horizontal,
    /// 箭头并排右侧（ArrowsHorizontalRight：↓ 在左 / ↑ 在右）。
    Right,
    /// +/− 分居编辑区两侧（PlusMinusHorizontalSides：− 左 / + 右）。
    PlusMinus,
}

/// 步进钮字形（Fluent `drawUpDown`：箭头式画 ChevronUp/Down，加减式画
/// Add/Remove；字形色 = palette.buttonText() → DTK window_text）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpinBoxGlyph {
    ArrowUp,
    ArrowDown,
    Plus,
    Minus,
}

impl SpinBoxArrangement {
    /// 是否水平排布（ArrowsVertical 之外的三个；Fluent `horizonal` 判定）。
    pub fn is_horizontal(self) -> bool {
        !matches!(self, SpinBoxArrangement::Vertical)
    }

    /// 某方向步进钮的字形（`up` = 增值钮；加减式复用两侧几何仅换字形）。
    pub fn glyph(self, up: bool) -> SpinBoxGlyph {
        match (self, up) {
            (SpinBoxArrangement::PlusMinus, true) => SpinBoxGlyph::Plus,
            (SpinBoxArrangement::PlusMinus, false) => SpinBoxGlyph::Minus,
            (_, true) => SpinBoxGlyph::ArrowUp,
            (_, false) => SpinBoxGlyph::ArrowDown,
        }
    }
}

/// Fluent `PM_SpinBoxFrameWidth`（fluentui3style.cpp L7911 覆写 = 1；Qt 缺省
/// 走 PM_DefaultFrameWidth）。
pub const SPIN_BOX_FRAME_WIDTH: f64 = 1.0;

/// 渲染期字体度量高（Fluent 公式的 `fontMetrics.height()` 入参；16px 应用
/// 字体的 fm.height 近似，单测锚定 16）。
pub const SPIN_BOX_FONT_HEIGHT: f64 = 16.0;

/// 缺省控件宽（T38 探针：Qt DSpinBox sizeHint 141 宽）。
pub const SPIN_BOX_DEFAULT_WIDTH: f64 = 141.0;

/// 一次排布的三个子矩形 `[x, y, w, h]`（Fluent `subControlRect CC_SpinBox`
/// 逐式直译；含 QRect int 语义 ±1px 怪癖，渲染层取整绘制）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinBoxRects {
    pub up: [f64; 4],
    pub down: [f64; 4],
    pub edit: [f64; 4],
}

/// 步进钮尺寸（Fluent：`buttonHeight = min(h−3fw, fm.height×5/4)`，
/// 宽 = 高×6/5）。
pub fn spin_box_button_size(height: f64, font_height: f64) -> (f64, f64) {
    let fw = SPIN_BOX_FRAME_WIDTH;
    let bh = (height - 3.0 * fw).min(font_height * 5.0 / 4.0);
    (bh * 6.0 / 5.0, bh)
}

/// 纵排步进钮高（Fluent vertical：`min(rh/2, fm.height)`，恰半高时 −2 的
/// QRect 怪癖一并直译）。
pub fn spin_box_vertical_button_height(height: f64, font_height: f64) -> f64 {
    let fw = SPIN_BOX_FRAME_WIDTH;
    let rh = height - 2.0 * fw;
    let mut btn_h = (rh / 2.0).min(font_height);
    if btn_h == rh / 2.0 {
        btn_h -= 2.0;
    }
    btn_h
}

/// 排布子矩形（Fluent `subControlRect CC_SpinBox`，`fw = 1`）：
/// - Vertical：↑ 上（顶 +2fw）/ ↓ 下（贴底 −fw），编辑区让出右缘钮宽；
/// - Right：↓ 左 / ↑ 右并排（↑ 再 `moveRight(bw − 2fw)`，两钮重叠 `2fw`，
///   QRect 直译）；
/// - Horizontal / PlusMinus：↓(−) 左缘 +1、↑(+) 右缘（`down.right()+tfl−1`），
///   编辑区居中让出两侧。
pub fn spin_box_rects(
    arrangement: SpinBoxArrangement,
    width: f64,
    height: f64,
    font_height: f64,
) -> SpinBoxRects {
    let fw = SPIN_BOX_FRAME_WIDTH;
    let (bw, bh) = spin_box_button_size(height, font_height);
    let tfl = width - 2.0 * fw - 2.0 * bw; // textFieldLength
    // r = rect 四边收进 fw
    let (rx, ry, rw, rh) = (fw, fw, width - 2.0 * fw, height - 2.0 * fw);

    if !arrangement.is_horizontal() {
        let btn_h = spin_box_vertical_button_height(height, font_height);
        let bx = rx + rw - 1.0 - bw; // topRight().x() − buttonWidth
        return SpinBoxRects {
            up: [bx, ry + 2.0 * fw, bw, btn_h],
            down: [bx, ry + rh - 1.0 - btn_h - fw, bw, btn_h],
            edit: [rx, ry, rw - bw, rh],
        };
    }

    let y = ry + (rh - bh) / 2.0;
    match arrangement {
        SpinBoxArrangement::Right => SpinBoxRects {
            down: [rx + tfl, y, bw, bh],
            up: [rx + tfl + bw - 2.0 * fw, y, bw, bh],
            edit: [rx, ry, rw - 2.0 * bw, rh],
        },
        // ArrowsHorizontalSides 与 PlusMinusHorizontalSides 同几何
        _ => SpinBoxRects {
            down: [rx + 1.0, y, bw, bh],
            up: [rx + bw + tfl - 1.0, y, bw, bh],
            edit: [rx + bw, ry, rw - 2.0 * bw, rh],
        },
    }
}

/// 步进纯语义（可测内核）：文本按 [`SpinBoxLogic`] 步进 ±`dir` 步得新文本。
/// 解析失败（空/非法文本）按 `min` 起步——QSpinBox 空文本是中间态，步进落
/// 在最近有效值；此处无 last-valid 缓存取 min 代理。
pub fn spin_box_step_text(logic: &SpinBoxLogic, text: &str, dir: i64) -> String {
    let mut next = *logic;
    next.value = logic.parse_text(text).unwrap_or(logic.min);
    next.step_by(dir);
    next.value.to_string()
}

/// 对输入实体步进一次并回写文本（步进钮 / Up-Down 键共用路径）。
pub fn spin_box_step(
    state: &Entity<InputState>,
    logic: &SpinBoxLogic,
    dir: i64,
    window: &mut Window,
    cx: &mut App,
) {
    let text = state.read(cx).value().to_string();
    let next = spin_box_step_text(logic, &text, dir);
    state.update(cx, |s, cx| s.set_value(next, window, cx));
}

/// 文件对话框模式（DFileChooserEdit::fileDialogConf 的对话框种类）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FileDialogMode {
    /// 选择已存在文件（getOpenFileName）。
    #[default]
    OpenFile,
    /// 保存为新文件（getSaveFileName）。
    SaveFile,
    /// 选择目录（getExistingDirectory）。
    Directory,
}

impl FileDialogMode {
    /// 对话框标题（gallery 陈列用）。
    pub fn title(self) -> &'static str {
        match self {
            FileDialogMode::OpenFile => "打开文件",
            FileDialogMode::SaveFile => "保存文件",
            FileDialogMode::Directory => "选择目录",
        }
    }
}

// ---------------------------------------------------------------------------
// DTK suggest 方形特征钮（眼钮 / 文件选择钮的统一形态）
// ---------------------------------------------------------------------------

/// suggest 渐变方形钮：输入框右侧的 DSuggestButton 形态（宽 28/40，全高）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct SuggestSideButton {
    id: ElementId,
    icon: Option<DtkIcon>,
    label: Option<SharedString>,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
}

impl SuggestSideButton {
    pub fn new(id: impl Into<ElementId>, icon: DtkIcon) -> Self {
        Self { id: id.into(), icon: Some(icon), label: None, on_click: None }
    }

    pub fn with_label(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self { id: id.into(), icon: None, label: Some(label.into()), on_click: None }
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for SuggestSideButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let normal = resolve_button_colors(ButtonKind::Suggest, BrushState::Normal, &p, dark);
        let hover = resolve_button_colors(ButtonKind::Suggest, BrushState::Hover, &p, dark);
        let press = resolve_button_colors(ButtonKind::Suggest, BrushState::Press, &p, dark);
        let w = side_button_width_for(cx.dtk_theme().size_mode());
        let h = line_edit_height_for(cx);
        // dlineedit_p.h iconSize()：紧凑 18 / 普通 24
        let icon_side = crate::sizemode::line_edit_icon_size(cx.dtk_theme().size_mode());
        let fg = p.highlighted_text().to_hsla();

        let content = match self.icon {
            Some(icon) => icon.color(fg).size(px(icon_side as f32)).into_any_element(),
            None => div()
                .text_color(fg)
                .text_size(px(14.))
                .child(self.label.unwrap_or_default())
                .into_any_element(),
        };

        div()
            .id(self.id)
            .flex()
            .items_center()
            .justify_center()
            .w(px(w as f32))
            .h(px(h as f32))
            .rounded(px(crate::sizemode::frame_radius(cx.dtk_theme().size_mode()) as f32)) // T38：suggest 侧钮圆角 = PM_FrameRadius
            .bg(normal.bg)
            .text_color(fg)
            .cursor_pointer()
            .hover(move |s| s.bg(hover.bg))
            .active(move |s| s.bg(press.bg))
            .when_some(self.on_click, |d, cb| d.on_click(move |e, w, cx| cb(e, w, cx)))
            .child(content)
    }
}

/// DPasswordEdit 眼钮：suggest 方钮 + 回应式图标（密文 visibility / 明文 view-hidden）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct PasswordEyeButton {
    id: ElementId,
    state: Entity<InputState>,
    echo: Rc<Cell<EchoMode>>,
}

impl RenderOnce for PasswordEyeButton {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let icon = DtkIcon::from_theme(self.echo.get().icon_name());
        let echo = self.echo.clone();
        let state = self.state.clone();
        SuggestSideButton::new(self.id, icon).on_click(move |_, window, cx| {
            // dpasswordedit.cpp _q_toggleEchoMode：切 echo mode + 换图标
            let next = echo.get().toggled();
            echo.set(next);
            state.update(cx, |s, cx| s.set_masked(next.is_masked(), window, cx));
        })
    }
}

// ---------------------------------------------------------------------------
// 六种输入控件构造（gpui-kit 内核 + DTK 规格/装饰）
// ---------------------------------------------------------------------------

/// DTK 输入面板填充（PE_PanelLineEdit 未聚焦 = Button 底无描边；T38 探针实测，
/// gpui-kit 内核 bg 走 theme.background/248 与 Qt 不符，用静态 refine 覆盖）。
fn input_fill(cx: &App) -> gpui_kit::Hsla {
    cx.dtk_palette().button().to_hsla()
}

/// `DLineEdit`：DTK 单行输入（高 24/36，圆角/配色走 DTK 主题映射）。
///
/// 旧调用点（dialogs.rs 等）无 id 参数：a11y 用实体 id + 通用「文本输入框」文案。
pub fn line_edit(state: &Entity<InputState>, window: &Window, cx: &App) -> gpui_kit::AnyElement {
    line_edit_with(
        state,
        default_a11y_name(state),
        a11y::label(a11y::KEY_INPUT_TEXT),
        window,
        cx,
    )
}

/// 带 a11y 标识的行编辑（T3）：`id` 是语义短名（函数补 `dtk.line_edit.` 前缀），
/// `label` 为可访问名。
pub fn line_edit_with(
    state: &Entity<InputState>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    window: &Window,
    cx: &App,
) -> gpui_kit::AnyElement {
    line_edit_with_fill(state, id, label, input_fill(cx), window, cx)
}

/// [`line_edit_with`] 的可换底色版本（DLineEdit::setAlert 告警底色等）。
pub(crate) fn line_edit_with_fill(
    state: &Entity<InputState>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    fill: Hsla,
    window: &Window,
    cx: &App,
) -> gpui_kit::AnyElement {
    let h = line_edit_height_for(cx);
    // 注意：Input 自带同名 inherent `h()`（多行专用），必须走 Styled::h 才能
    // 覆盖 gpui-kit 默认 input_h(Size::Medium)=32，否则紧凑 24 不生效。
    let input = gpui_kit::Styled::h(Input::new(state), px(h as f32))
        .bg(fill)
        .accessibility_id(a11y::id("line_edit", &id.into()))
        .aria_label(label);
    let focused = state.read(cx).focus_handle(cx).is_focused(window);
    line_edit_panel(input, focused, cx).into_any_element()
}

/// 行编辑 + 尾部内嵌元素（组合框箭头等；a11y 同 [`line_edit`]）。
pub(crate) fn line_edit_with_suffix(
    state: &Entity<InputState>,
    suffix: gpui_kit::AnyElement,
    window: &Window,
    cx: &App,
) -> Div {
    let h = line_edit_height_for(cx);
    let focused = state.read(cx).focus_handle(cx).is_focused(window);
    line_edit_panel(
        gpui_kit::Styled::h(Input::new(state), px(h as f32))
            .bg(input_fill(cx))
            .accessibility_id(a11y::id("line_edit", &default_a11y_name(state)))
            .aria_label(a11y::label(a11y::KEY_INPUT_TEXT))
            .suffix(suffix),
        focused,
        cx,
    )
}

/// DTK 行编辑面板：Input 内核（关闭 gpui-kit 自带聚焦描边与外扩焦点环）
/// + 自绘 `PE_FrameFocusRect` 焦点框。返回整宽相对定位容器，调用方可再
/// 收窄宽度（`.w(..)` / `.flex_1()`）。
pub(crate) fn line_edit_panel(input: Input, focused: bool, cx: &App) -> Div {
    let radius = crate::sizemode::frame_radius(cx.dtk_theme().size_mode()) as f32;
    div()
        .relative()
        .w_full()
        // 未聚焦边框保持 Button 同色常驻（T38：内容不位移）；聚焦框自绘。
        .child(input.focus_bordered(false))
        .when(focused, |d| d.child(dtk_focus_rect(radius, cx)))
}

/// chameleon `drawBorder`（`PE_FrameFocusRect`）的焦点框：外 2px Highlight
/// + 内 1px Base。DTK 先以 2px Base 笔在边缘内缩 1px 画内框、再以 2px
/// Highlight 笔在边缘画外框，重叠后可见 2px 蓝 + 1px 白。图3 实机采样：
/// 蓝 (31,110,231)、白 (255,255,255)、填充 Button (229,229,229)。
pub(crate) fn dtk_focus_rect(radius: f32, cx: &App) -> Div {
    let p = cx.dtk_palette();
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bottom_0()
                .rounded(px(radius))
                .border(px(2.))
                .border_color(p.highlight().to_hsla()),
        )
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(2.))
                .right(px(2.))
                .bottom(px(2.))
                .rounded(px((radius - 2.).max(0.)))
                .border_1()
                .border_color(p.base().to_hsla()),
        )
}

// ---------------------------------------------------------------------------
// A8/T8：下划线模式（Fluent drawInputUnderline）
// ---------------------------------------------------------------------------

/// 聚焦 Accent 线高（Fluent `inputUnderlineFocusedHeight = 2`）。
pub const UNDERLINE_FOCUSED_HEIGHT: f64 = 2.0;
/// 非聚焦底衬线高（Fluent `inputUnderlineDefaultHeight = 1`）。
pub const UNDERLINE_DEFAULT_HEIGHT: f64 = 1.0;

/// 下划线展开几何 `(宽占比, 左缘偏移占比)`：从中心向两侧展开，progress=1
/// 覆盖全宽（`drawRoundedUnderline` activeRect 居中；T7 `combo_underline_span`
/// 同款数学的分数域形态，full=1.0，渲染端配 `relative()` 免测像素宽）。
pub fn underline_span_frac(progress: f64) -> (f64, f64) {
    crate::combobox::combo_underline_span(1.0, progress)
}

/// 底衬线色（Fluent `inputStrokeBottomDefault`：亮 #808080 / 暗 #A0A0A0）。
fn underline_base_color(cx: &App) -> Hsla {
    let gray = if cx.dtk_theme().color_type().is_dark() {
        0xA0
    } else {
        0x80
    };
    DtkColor::from_rgba8(gray, gray, gray, 255).to_hsla()
}

/// `DLineEdit` 下划线模式（Fluent QLineEdit 焦点下划线，A8/T8）：非聚焦底部
/// 1px 深灰底衬，聚焦时 2px Accent 线从中心向两侧展开；线随外框圆角裁剪
/// （wrapper `overflow_hidden` + PM_FrameRadius，同 `drawRoundedUnderline`
/// clip 外框圆角）。动画落 `with_spring`：QNumberStyleAnimation 存值续播
/// ≈ spring 重定向（可中断、反向从当前值继续，T2/T5 先例；reduce_motion
/// 由 gpui 动画层直接落终态）。
///
/// 与 [`line_edit_with`] 差异：签名收 `&Window`（渲染期读焦点——焦点变化
/// 本身触发整窗重渲染，无需监听器）；返回包裹容器（Input 叠加下划线层）
/// 而非 Input 本体；聚焦框同 DTK `PE_FrameFocusRect`（2px Highlight + 1px
/// Base），下划线为叠加焦点指示，wrapper 裁剪保证两者都不越界。
pub fn line_edit_underline_with(
    state: &Entity<InputState>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    window: &Window,
    cx: &App,
) -> gpui_kit::AnyElement {
    let id = id.into();
    let h = line_edit_height_for(cx);
    let focused = state.read(cx).focus_handle(cx).is_focused(window);
    let target = if focused { 1.0 } else { 0.0 };
    let accent = cx.dtk_theme().palette().highlight().to_hsla();
    let base = underline_base_color(cx);
    let radius = cx.dtk_theme().size_mode().frame_radius() as f32;
    let element_id = ElementId::from(SharedString::from(format!(
        "dtk.line_edit_underline.{id}"
    )));
    let input = gpui_kit::Styled::h(Input::new(state), px(h as f32))
        .bg(input_fill(cx))
        .accessibility_id(a11y::id("line_edit", &id))
        .aria_label(label)
        // PE_FrameFocusRect 由外层统一自绘（DTK drawBorder），内核不再画
        // 1px 描边 + 外扩焦点环。
        .focus_bordered(false)
        .flex_1();
    div()
        .w_full()
        .relative()
        .h(px(h as f32))
        .rounded(px(radius))
        .overflow_hidden()
        .child(input)
        .when(focused, |d| d.child(dtk_focus_rect(radius, cx)))
        .child(
            div().absolute().inset_0().with_spring(
                child_id(&element_id, "underline-spring"),
                SpringAnimation::new(spring_standard())
                    .to(target)
                    .from(target),
                move |el, p: f32| {
                    let p = p as f64;
                    // progress<1：先画 1px 深灰底衬（全宽；Fluent 失焦稳态与
                    // 动画未完全展开期的底衬，Accent 线盖满后停画）。
                    let el = if p < 1.0 {
                        el.child(
                            div()
                                .absolute()
                                .left_0()
                                .bottom_0()
                                .w_full()
                                .h(px(UNDERLINE_DEFAULT_HEIGHT as f32))
                                .bg(base),
                        )
                    } else {
                        el
                    };
                    // progress>0：2px Accent 线从中心展开（稳态覆盖全宽）。
                    if p > 0.0 {
                        let (wf, lf) = underline_span_frac(p);
                        el.child(
                            div()
                                .absolute()
                                .left(relative(lf as f32))
                                .bottom_0()
                                .w(relative(wf as f32))
                                .h(px(UNDERLINE_FOCUSED_HEIGHT as f32))
                                .bg(accent),
                        )
                    } else {
                        el
                    }
                },
            ),
        )
        .into_any_element()
}

/// 下划线模式行编辑（旧调用点省 a11y 名：实体 id + 通用「文本输入框」文案）。
pub fn line_edit_underline(
    state: &Entity<InputState>,
    window: &Window,
    cx: &App,
) -> gpui_kit::AnyElement {
    line_edit_underline_with(
        state,
        default_a11y_name(state),
        a11y::label(a11y::KEY_INPUT_TEXT),
        window,
        cx,
    )
}

/// 新建显隐状态句柄（初始密文）。调用方持有（Gallery 等保留实体）。
pub fn new_echo() -> Rc<Cell<EchoMode>> {
    Rc::new(Cell::new(EchoMode::Password))
}

/// 把句柄同步进输入内核（初始化时调用一次；`echo.toggled()` 后需再次同步）。
pub fn sync_password_masked(
    state: &Entity<InputState>,
    echo: &Rc<Cell<EchoMode>>,
    window: &mut Window,
    cx: &mut App,
) {
    let masked = echo.get().is_masked();
    state.update(cx, |s, cx| s.set_masked(masked, window, cx));
}

/// `DPasswordEdit`：密文输入 + suggest 眼钮（点击切换密文/明文）。
///
/// `echo` 句柄由调用方持有；眼钮每帧从句柄读状态换图标（回应式）。
/// T38 探针：编辑填充与侧钮之间有 10px 透明缝（Qt 结构 = 独立两件，非连续填充），
/// 侧钮不能走 suffix（suffix 在填充内部），必须外置为兄弟元素。
pub fn password_edit(
    state: &Entity<InputState>,
    echo: &Rc<Cell<EchoMode>>,
    window: &Window,
    cx: &App,
) -> gpui_kit::AnyElement {
    password_edit_with(
        state,
        echo,
        default_a11y_name(state),
        a11y::label(a11y::KEY_INPUT_PASSWORD),
        window,
        cx,
    )
}

/// 带 a11y 标识的密码输入（T3）。`id` 是语义短名（函数补 `dtk.password.` 前缀）。
pub fn password_edit_with(
    state: &Entity<InputState>,
    echo: &Rc<Cell<EchoMode>>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    window: &Window,
    cx: &App,
) -> gpui_kit::AnyElement {
    let h = line_edit_height_for(cx);
    let focused = state.read(cx).focus_handle(cx).is_focused(window);
    let eye = PasswordEyeButton {
        id: ElementId::named_usize("dtk-password-eye", 0),
        state: state.clone(),
        echo: echo.clone(),
    };
    div()
        .flex()
        .items_center()
        .gap(px(10.0)) // T38 探针：填充 270 + 缝 10 + 钮 40
        .h(px(h as f32))
        .child(
            line_edit_panel(
                gpui_kit::Styled::h(Input::new(state), px(h as f32))
                    .bg(input_fill(cx))
                    .accessibility_id(a11y::id("password", &id.into()))
                    .aria_label(label),
                focused,
                cx,
            )
            .flex_1(),
        )
        .child(eye.into_any_element())
        .into_any_element()
}

/// `DSearchEdit`：搜索输入——search 前缀图标 + 可清除。
pub fn search_edit(
    state: &Entity<InputState>,
    window: &Window,
    cx: &App,
) -> gpui_kit::AnyElement {
    search_edit_with(
        state,
        default_a11y_name(state),
        a11y::label(a11y::KEY_INPUT_SEARCH),
        window,
        cx,
    )
}

/// 带 a11y 标识的搜索输入（T3）：`id` 为语义短名（补 `dtk.search.` 前缀）。
pub fn search_edit_with(
    state: &Entity<InputState>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    window: &Window,
    cx: &App,
) -> gpui_kit::AnyElement {
    let h = line_edit_height_for(cx);
    search_edit_with_height(state, id, label, h, window, cx)
}

/// 指定高度的搜索输入。dde-file-manager 标题栏把 `searchEditWidget`
/// 固定为 30 高（普通模式行编辑默认 36），需要按调用方几何覆盖。
pub fn search_edit_sized(
    state: &Entity<InputState>,
    height: f64,
    window: &Window,
    cx: &App,
) -> gpui_kit::AnyElement {
    search_edit_with_height(
        state,
        default_a11y_name(state),
        a11y::label(a11y::KEY_INPUT_SEARCH),
        height.max(0.0),
        window,
        cx,
    )
}

fn search_edit_with_height(
    state: &Entity<InputState>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    h: f64,
    window: &Window,
    cx: &App,
) -> gpui_kit::AnyElement {
    let focused = state.read(cx).focus_handle(cx).is_focused(window);
    line_edit_panel(
        gpui_kit::Styled::h(Input::new(state), px(h as f32))
            .bg(input_fill(cx))
            .accessibility_id(a11y::id("search", &id.into()))
            .aria_label(label)
            .cleanable(true)
            .prefix(
                div()
                    .flex()
                    .items_center()
                    .px(px(SEARCH_ICON_EDITING_X as f32))
                    .child(DtkIcon::from_theme(ICON_SEARCH).size(px(16.0))),
            ),
        focused,
        cx,
    )
    .into_any_element()
}

/// `DFileChooserEdit`：路径输入 + suggest 目录钮（侧钮外置，同 DPasswordEdit）。
///
/// `on_choose` 在点击目录钮时触发（真实文件对话框由应用层打开）。
pub fn file_chooser_edit(
    id: impl Into<ElementId>,
    state: &Entity<InputState>,
    window: &Window,
    cx: &App,
    on_choose: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui_kit::AnyElement {
    file_chooser_edit_with(
        id,
        a11y::label(a11y::KEY_INPUT_FILE),
        state,
        window,
        cx,
        on_choose,
    )
}

/// 带 a11y 名的文件选择输入（T3）：a11y id 由元素 id 派生
/// （`dtk.file_chooser.<element-id>`），与侧钮 keyed 状态同源。
pub fn file_chooser_edit_with(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    state: &Entity<InputState>,
    window: &Window,
    cx: &App,
    on_choose: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui_kit::AnyElement {
    let h = line_edit_height_for(cx);
    let focused = state.read(cx).focus_handle(cx).is_focused(window);
    let element_id: ElementId = id.into();
    let a11y_id = a11y::id("file_chooser", &element_id.to_string());
    let btn = SuggestSideButton::new(child_id(&element_id, "chooser"), DtkIcon::from_theme(ICON_FOLDER_OPEN))
        .on_click(on_choose);
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .h(px(h as f32))
        .child(
            line_edit_panel(
                gpui_kit::Styled::h(Input::new(state), px(h as f32))
                    .bg(input_fill(cx))
                    .accessibility_id(a11y_id)
                    .aria_label(label),
                focused,
                cx,
            )
            .flex_1(),
        )
        .child(btn.into_any_element())
        .into_any_element()
}

/// DSpinBox 高 = 行编辑高 + 4。
///
/// T38 探针（普通）：Qt DSpinBox sizeHint 141×40（并非行输入的 36）。
/// T59 探针（紧凑）：129×34 —— 行输入 30 + 4，旧值 28 偏小。
/// T6：行高注入，同 [`line_edit_height_for`]。
pub fn spin_box_height_for(cx: &App) -> f64 {
    crate::sizemode::spin_box_height(cx.dtk_theme().size_mode(), cx.dtk_line_height())
}

/// `DSpinBox`：数字输入 + 上下步进（dspinbox.cpp：内部即 DLineEdit + 步进钮）。
///
/// T38 已知差异：Qt 形态 = 编辑区（约 221 宽）+ 右侧两个独立 38×38 圆角方钮
/// （caret-up/caret-down，间隙 13/10）；gpui-kit NumberInput 的 stepper 布局内置
/// 无法重排（读写内核数值也无公开 API），此处仅对齐高度/底色/聚焦描边。
/// T6 起按钮排布由本 crate 自建 [`SpinBox`] 元素承接（四种排布 + Fluent
/// 几何真值），本函数保留组件内核形态供告警包装复用。
pub fn spin_box(state: &Entity<InputState>, cx: &App) -> NumberInput {
    spin_box_with(state, a11y::label(a11y::KEY_INPUT_SPIN), cx)
}

/// 带可访问名的数字输入（T3）。
///
/// 上游 gpui-kit `NumberInput` 只提供 `accessibility_label`，没有
/// `accessibility_id`（T3 审计结论，见 `.relay/PLAN.md`）；id 缺口按上游限制
/// 记录，T4 静态门禁对 `spin_box` 家族只要求 label。
pub fn spin_box_with(
    state: &Entity<InputState>,
    label: impl Into<SharedString>,
    cx: &App,
) -> NumberInput {
    let h = spin_box_height_for(cx);
    NumberInput::new(state)
        .stepper(true)
        .h(px(h as f32))
        .bg(input_fill(cx))
        .accessibility_label(label)
}

/// 步进钮字形：箭头 = 折线 canvas（与 combobox 箭头同款 10×5、线宽 1.5），
/// 加减号 = 10×1.5 横杠（+ 另加竖杠）。
fn spin_box_glyph_element(glyph: SpinBoxGlyph, color: Hsla) -> gpui_kit::AnyElement {
    match glyph {
        SpinBoxGlyph::ArrowUp | SpinBoxGlyph::ArrowDown => {
            let apex_up = glyph == SpinBoxGlyph::ArrowUp;
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let cx_ = f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0;
                    let cy_ = f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0;
                    let dy = if apex_up { 2.5f32 } else { -2.5f32 };
                    let mut path = PathBuilder::stroke(px(1.5));
                    path.move_to(point(px(cx_ - 4.5), px(cy_ + dy)));
                    path.line_to(point(px(cx_), px(cy_ - dy)));
                    path.line_to(point(px(cx_ + 4.5), px(cy_ + dy)));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full()
            .into_any_element()
        }
        SpinBoxGlyph::Plus | SpinBoxGlyph::Minus => {
            let plus = glyph == SpinBoxGlyph::Plus;
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let cx_ = f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0;
                    let cy_ = f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0;
                    window.paint_quad(fill(Bounds::new(
                        point(px(cx_ - 5.0), px(cy_ - 0.75)),
                        size(px(10.0), px(1.5)),
                    ), color));
                    if plus {
                        window.paint_quad(fill(Bounds::new(
                            point(px(cx_ - 0.75), px(cy_ - 5.0)),
                            size(px(1.5), px(10.0)),
                        ), color));
                    }
                },
            )
            .size_full()
            .into_any_element()
        }
    }
}

/// 步进钮（Fluent `drawUpDown` 的 DTK 映射：字形色 window_text、悬停 =
/// 列表项悬停叠加、按下 = DTK 按钮按下真值，按压底 4px 圆角近似 Fluent
/// 控件二级圆角）。
#[allow(clippy::too_many_arguments)]
fn spin_box_step_button(
    id: ElementId,
    up: bool,
    glyph: SpinBoxGlyph,
    width: f64,
    radius: f32,
    text_color: Hsla,
    hover_bg: Hsla,
    press_bg: Background,
    state: &Entity<InputState>,
    logic: SpinBoxLogic,
) -> Stateful<Div> {
    let dir = if up { 1i64 } else { -1i64 };
    let state = state.clone();
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(width as f32))
        .cursor_pointer()
        .text_color(text_color)
        .hover(move |s| s.bg(hover_bg).rounded(px(radius)))
        .active(move |s| s.bg(press_bg.clone()).rounded(px(radius)))
        .on_click(move |_, window, cx| {
            spin_box_step(&state, &logic, dir, window, cx);
        })
        .child(spin_box_glyph_element(glyph, text_color))
}

/// `DSpinBox` 四排布版（T6）：Input 内核即内部 DLineEdit（dspinbox.cpp），
/// 步进钮嵌框内 prefix/suffix 槽，几何按 [`spin_box_rects`]（Fluent
/// `subControlRect CC_SpinBox` 真值）。
///
/// 键盘：Up/Down 步进（QAbstractSpinBox 键语义），其余键放行编辑器。
/// 已知简化：disabled/readonly 不透传；文本即真值（步进时解析，无
/// last-valid 缓存）；输入中的即时 valueChanged 追踪（tracking）不建模。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct SpinBox {
    id: ElementId,
    state: Entity<InputState>,
    arrangement: SpinBoxArrangement,
    logic: SpinBoxLogic,
    width: f64,
}

impl SpinBox {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            arrangement: SpinBoxArrangement::default(),
            logic: SpinBoxLogic::default(),
            width: SPIN_BOX_DEFAULT_WIDTH,
        }
    }

    /// 排布（缺省 [`SpinBoxArrangement::Vertical`]）。
    pub fn arrangement(mut self, arrangement: SpinBoxArrangement) -> Self {
        self.arrangement = arrangement;
        self
    }

    /// 数值范围（步进钳制，[`SpinBoxLogic::with_range`]）。
    pub fn range(mut self, min: i64, max: i64) -> Self {
        self.logic = self.logic.with_range(min, max);
        self
    }

    /// 步长（下限 1）。
    pub fn step(mut self, step: i64) -> Self {
        self.logic = self.logic.with_step(step);
        self
    }

    /// 控件宽（缺省 [`SPIN_BOX_DEFAULT_WIDTH`]）。
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }
}

impl RenderOnce for SpinBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let h = spin_box_height_for(cx);
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_is_dark();
        let text_color = p.window_text().to_hsla();
        let hover_bg = crate::listview::item_background_hover(p.button(), dark).to_hsla();
        let press_bg = resolve_button_colors(ButtonKind::Push, BrushState::Press, &p, dark).bg;
        let radius = crate::sizemode::frame_radius(cx.dtk_theme().size_mode()) as f32;
        let (bw, bh) = spin_box_button_size(h, SPIN_BOX_FONT_HEIGHT);
        let v_btn_h = spin_box_vertical_button_height(h, SPIN_BOX_FONT_HEIGHT);
        let up_btn = spin_box_step_button(
            child_id(&self.id, "up"),
            true,
            self.arrangement.glyph(true),
            bw,
            radius,
            text_color,
            hover_bg,
            press_bg.clone(),
            &self.state,
            self.logic,
        );
        let down_btn = spin_box_step_button(
            child_id(&self.id, "down"),
            false,
            self.arrangement.glyph(false),
            bw,
            radius,
            text_color,
            hover_bg,
            press_bg,
            &self.state,
            self.logic,
        );

        // 步进钮嵌入 Input 框内（prefix/suffix），框本体 = Input 自绘（底色
        // 统一 DTK 面板 + PE_FrameFocusRect 焦点框）；纵排钮位 = Fluent
        // 顶部 +2fw / 贴底 −fw 的 flex 近似。
        let focused = self.state.read(cx).focus_handle(cx).is_focused(window);
        let input = Styled::h(Input::new(&self.state), px(h as f32))
            .bg(input_fill(cx))
            .accessibility_id(a11y::id("spin", &self.id.to_string()))
            .aria_label(a11y::label(a11y::KEY_INPUT_SPIN));
        let input = match self.arrangement {
            SpinBoxArrangement::Vertical => input.suffix(
                div()
                    .h_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_between()
                    .pt(px((2.0 * SPIN_BOX_FRAME_WIDTH) as f32))
                    .pb(px(SPIN_BOX_FRAME_WIDTH as f32))
                    .child(up_btn.h(px(v_btn_h as f32)))
                    .child(down_btn.h(px(v_btn_h as f32)))
                    .into_any_element(),
            ),
            SpinBoxArrangement::Right => input.suffix(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(down_btn.h(px(bh as f32)))
                    .child(up_btn.h(px(bh as f32)))
                    .into_any_element(),
            ),
            // 两侧式（Horizontal / PlusMinus）：↓(−) 前缀、↑(+) 后缀。
            // 按钮高用 Fluent bh 显式像素——h_full 在 prefix/suffix 槽内
            // 百分比高解析出的 bounds 不参与命中测试（实机实测 hover/click
            // 全部丢失），显式像素高与 Vertical 分支同构可靠。
            _ => input
                .prefix(down_btn.h(px(bh as f32)).into_any_element())
                .suffix(up_btn.h(px(bh as f32)).into_any_element()),
        };
        let input = line_edit_panel(input, focused, cx).w(px(self.width as f32));

        // Up/Down 步进（QAbstractSpinBox 键语义）；其余键放行编辑器。
        let kstate = self.state.clone();
        let klogic = self.logic;
        div()
            // 键盘监听使 wrapper 成为可交互叶节点：同页多实例必须以元素 id
            // 判别（T5 a11y leaf-id 撞车教训——NodeId = hash(parent)+leaf id）。
            .id(child_id(&self.id, "root"))
            .on_key_down(move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let dir = match event.keystroke.key.as_ref() {
                    "up" => 1,
                    "down" => -1,
                    _ => return,
                };
                spin_box_step(&kstate, &klogic, dir, window, cx);
                cx.stop_propagation();
            })
            .child(input)
            .into_any_element()
    }
}

/// `DTextEdit`：多行文本（DTK 高度交给调用方布局，auto-grow 由 Textarea 承担）。
/// 底色 = Button（T38 探针：DTextEdit 未聚焦填充与单行一致，非 Base 白）。
pub fn text_edit(state: &Entity<TextareaState>, cx: &App) -> Textarea {
    text_edit_with(
        state,
        default_a11y_name(state),
        a11y::label(a11y::KEY_INPUT_TEXTAREA),
        cx,
    )
}

/// 带 a11y 标识的多行文本（T3）：`id` 为语义短名（补 `dtk.text_edit.` 前缀）。
pub fn text_edit_with(
    state: &Entity<TextareaState>,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Textarea {
    Textarea::new(state)
        .bg(input_fill(cx))
        .accessibility_id(a11y::id("text_edit", &id.into()))
        .aria_label(label)
}

// ---------------------------------------------------------------------------
// 测试：几何真值 / echo 状态机 / spin 语义 / 对话框模式
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_edit_height_matches_pixel_metric() {
        // T59 探针：高 = max(PM_ButtonMinimizedSize 24/36, 行高 24 + 6) → 30 / 36
        // T6：函数改为注入主题行高；无 cx 的像素锚定走 sizemode 纯函数，
        // 主题默认回退行高与 APP_FONT_LINE_HEIGHT 相同（24）。
        let line = crate::sizemode::APP_FONT_LINE_HEIGHT;
        assert_eq!(crate::sizemode::line_edit_height(SizeMode::Compact, line), 30.0);
        assert_eq!(crate::sizemode::line_edit_height(SizeMode::Normal, line), 36.0);
        // 行高更大时最小高不再生效（35 + 6 = 41）
        assert_eq!(crate::sizemode::line_edit_height(SizeMode::Compact, 35.0), 41.0);
        assert_eq!(crate::sizemode::line_edit_height(SizeMode::Normal, 35.0), 41.0);
    }

    #[test]
    fn side_button_width_matches_dlineedit_p() {
        // dlineedit_p.h defaultButtonWidth = DSizeModeHelper::element(28, 40)
        assert_eq!(side_button_width_for(SizeMode::Compact), 28.0);
        assert_eq!(side_button_width_for(SizeMode::Normal), 40.0);
    }

    #[test]
    fn echo_mode_toggle_machine() {
        // dpasswordedit：初始密文，点击切换
        let m = EchoMode::default();
        assert_eq!(m, EchoMode::Password);
        assert!(m.is_masked());
        assert_eq!(m.icon_name(), ICON_PASSWORD_SHOW);
        let m = m.toggled();
        assert_eq!(m, EchoMode::Normal);
        assert!(!m.is_masked());
        assert_eq!(m.icon_name(), ICON_PASSWORD_HIDE);
        let m = m.toggled();
        assert_eq!(m, EchoMode::Password);
    }

    #[test]
    fn search_icon_editing_x() {
        // dsearchedit.cpp：编辑态图标动画终点 x=10
        assert_eq!(SEARCH_ICON_EDITING_X, 10.0);
    }

    #[test]
    fn spin_box_set_value_clamps() {
        let mut sb = SpinBoxLogic::new().with_range(0, 10);
        sb.set_value(5);
        assert_eq!(sb.value, 5);
        sb.set_value(-3);
        assert_eq!(sb.value, 0);
        sb.set_value(99);
        assert_eq!(sb.value, 10);
    }

    #[test]
    fn spin_box_step_no_wrap() {
        // QSpinBox::stepBy 到边界截停，不回绕
        let mut sb = SpinBoxLogic::new().with_range(0, 10).with_step(3);
        sb.set_value(9);
        sb.step_by(1);
        assert_eq!(sb.value, 10);
        sb.step_by(1);
        assert_eq!(sb.value, 10);
        sb.set_value(1);
        sb.step_by(-1);
        assert_eq!(sb.value, 0);
        sb.step_by(-5);
        assert_eq!(sb.value, 0);
        // 步长下限保护
        let sb = SpinBoxLogic::new().with_step(0);
        assert_eq!(sb.step, 1);
    }

    #[test]
    fn spin_box_default_and_parse() {
        // Qt QSpinBox 默认 [0, 99] 步长 1
        let sb = SpinBoxLogic::default();
        assert_eq!((sb.min, sb.max, sb.step), (0, 99, 1));
        let sb = SpinBoxLogic::new().with_range(10, 20);
        assert_eq!(sb.parse_text(" 15 "), Some(15));
        assert_eq!(sb.parse_text("5"), Some(10)); // 解析即截断
        assert_eq!(sb.parse_text("abc"), None);
    }

    #[test]
    fn spin_box_range_normalizes_initial_value() {
        let sb = SpinBoxLogic { value: 50, min: 0, max: 99, step: 1 }.with_range(0, 10);
        assert_eq!(sb.value, 10);
    }

    #[test]
    fn spin_box_button_size_matches_fluent_formula() {
        // buttonHeight = min(h−3fw, fm.height×5/4)，宽 = 高×6/5（fw=1）
        assert_eq!(spin_box_button_size(40.0, 16.0), (24.0, 20.0));
        // 紧凑 34 高同式（fm×5/4 仍为下限）
        assert_eq!(spin_box_button_size(34.0, 16.0), (24.0, 20.0));
        // 高不足 3fw 时钳到 h−3
        assert_eq!(spin_box_button_size(12.0, 16.0), (10.8, 9.0));
    }

    #[test]
    fn spin_box_rects_vertical_matches_fluent_subcontrolrect() {
        // w141（T38 sizeHint 宽）h40 fm16：↑ 顶部 +2fw、↓ 贴底 −fw、↑↓ 同列
        let r = spin_box_rects(SpinBoxArrangement::Vertical, 141.0, 40.0, 16.0);
        assert_eq!(r.up, [115.0, 3.0, 24.0, 16.0]);
        assert_eq!(r.down, [115.0, 21.0, 24.0, 16.0]);
        assert_eq!(r.edit, [1.0, 1.0, 115.0, 38.0]);
        // fm ≥ 半高时恰半高 −2 的怪癖（rh/2=19 → 17）；按钮尺寸随 fm 变大
        // （bh = min(37, 30) = 30、bw = 36）
        let r = spin_box_rects(SpinBoxArrangement::Vertical, 141.0, 40.0, 24.0);
        assert_eq!(r.up, [103.0, 3.0, 36.0, 17.0]);
        assert_eq!(r.down, [103.0, 20.0, 36.0, 17.0]);
        assert_eq!(r.edit, [1.0, 1.0, 103.0, 38.0]);
    }

    #[test]
    fn spin_box_rects_sides_and_right_match_fluent_subcontrolrect() {
        // 两侧式：↓ 左缘 +1、↑ 右缘（down.right()+tfl−1 的 QRect 直译）
        let sides = spin_box_rects(SpinBoxArrangement::Horizontal, 141.0, 40.0, 16.0);
        assert_eq!(sides.down, [2.0, 10.0, 24.0, 20.0]);
        assert_eq!(sides.up, [115.0, 10.0, 24.0, 20.0]);
        assert_eq!(sides.edit, [25.0, 1.0, 91.0, 38.0]);
        // 加减号与两侧式同几何，仅换字形
        assert_eq!(
            spin_box_rects(SpinBoxArrangement::PlusMinus, 141.0, 40.0, 16.0),
            sides
        );
        // 右侧并排：↓ 左 / ↑ 右（↑ moveRight(bw−2fw)，重叠 2fw 直译）
        let right = spin_box_rects(SpinBoxArrangement::Right, 141.0, 40.0, 16.0);
        assert_eq!(right.down, [92.0, 10.0, 24.0, 20.0]);
        assert_eq!(right.up, [114.0, 10.0, 24.0, 20.0]);
        assert_eq!(right.edit, [1.0, 1.0, 91.0, 38.0]);
    }

    #[test]
    fn spin_box_arrangement_glyph_and_order_semantics() {
        // 缺省 = 竖排（Qt/DSpinBox 经典形态）；仅 Vertical 非水平
        assert_eq!(SpinBoxArrangement::default(), SpinBoxArrangement::Vertical);
        assert!(!SpinBoxArrangement::Vertical.is_horizontal());
        assert!(SpinBoxArrangement::Horizontal.is_horizontal());
        assert!(SpinBoxArrangement::Right.is_horizontal());
        assert!(SpinBoxArrangement::PlusMinus.is_horizontal());
        // 加减式换字形、箭头式按方向
        assert_eq!(SpinBoxArrangement::Vertical.glyph(true), SpinBoxGlyph::ArrowUp);
        assert_eq!(SpinBoxArrangement::Vertical.glyph(false), SpinBoxGlyph::ArrowDown);
        assert_eq!(SpinBoxArrangement::Horizontal.glyph(true), SpinBoxGlyph::ArrowUp);
        assert_eq!(SpinBoxArrangement::Right.glyph(false), SpinBoxGlyph::ArrowDown);
        assert_eq!(SpinBoxArrangement::PlusMinus.glyph(true), SpinBoxGlyph::Plus);
        assert_eq!(SpinBoxArrangement::PlusMinus.glyph(false), SpinBoxGlyph::Minus);
    }

    #[test]
    fn spin_box_step_text_parses_and_clamps() {
        // 常规步进：到边界截停不回绕（step 3）
        let logic = SpinBoxLogic::new().with_range(0, 10).with_step(3);
        assert_eq!(spin_box_step_text(&logic, "9", 1), "10");
        assert_eq!(spin_box_step_text(&logic, "0", -1), "0");
        // 解析失败（空/非法文本）按 min 起步
        assert_eq!(spin_box_step_text(&logic, "", 1), "3");
        assert_eq!(spin_box_step_text(&logic, "abc", 1), "3");
        // 范围 [10,20]：合法文本钳制后步进；非法文本负向落 min
        let neg = SpinBoxLogic::new().with_range(10, 20);
        assert_eq!(spin_box_step_text(&neg, " 15 ", 1), "16");
        assert_eq!(spin_box_step_text(&neg, "99", 1), "20");
        assert_eq!(spin_box_step_text(&neg, "abc", -1), "10");
        assert_eq!(spin_box_step_text(&neg, "abc", 1), "11");
    }

    #[test]
    fn file_dialog_modes() {
        // DFileChooserEdit 三种对话框
        assert_eq!(FileDialogMode::default(), FileDialogMode::OpenFile);
        assert_ne!(FileDialogMode::OpenFile, FileDialogMode::SaveFile);
        assert_ne!(FileDialogMode::SaveFile, FileDialogMode::Directory);
        assert!(!FileDialogMode::Directory.title().is_empty());
    }

    #[test]
    fn icon_names_resolve_via_theme_chain() {
        // 眼钮/搜索/目录四个名字必须是可解析的 XDG 图标名：临时目录造一棵
        // 最小主题树（bloom-dark Inherits=bloom）验证解析机制，CI 无 bloom 也跑
        //（真机 bloom 上的实际命中由 icons::lookup 的守卫测试覆盖）。
        let root = std::env::temp_dir().join(format!(
            "dtk-inputs-icons-fixture-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        for name in [
            ICON_PASSWORD_SHOW,
            ICON_PASSWORD_HIDE,
            ICON_SEARCH,
            ICON_FOLDER_OPEN,
        ] {
            let p = root.join("bloom/actions/24").join(format!("{name}.svg"));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, b"<svg/>").unwrap();
        }
        std::fs::create_dir_all(root.join("bloom-dark")).unwrap();
        std::fs::write(
            root.join("bloom-dark/index.theme"),
            "[Icon Theme]\nInherits=bloom\n",
        )
        .unwrap();

        for name in [
            ICON_PASSWORD_SHOW,
            ICON_PASSWORD_HIDE,
            ICON_SEARCH,
            ICON_FOLDER_OPEN,
        ] {
            // 与生产调用点同形：先 bloom，miss 再 bloom-dark（继承链仍回 bloom）
            let found = icons::lookup::find_xdg_icon_in(&root, name, "bloom", 16)
                .or_else(|| icons::lookup::find_xdg_icon_in(&root, name, "bloom-dark", 16));
            let path = found.unwrap_or_else(|| panic!("icon {name} 未解析"));
            assert!(
                path.ends_with(format!("bloom/actions/24/{name}.svg")),
                "{path:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn underline_span_frac_expands_from_center() {
        // drawRoundedUnderline activeRect 居中：0 无线（左缘居中）、1 全宽、
        // 中点对称（宽=0.5 左缘=0.25）。
        assert_eq!(underline_span_frac(0.0), (0.0, 0.5));
        assert_eq!(underline_span_frac(0.5), (0.5, 0.25));
        assert_eq!(underline_span_frac(1.0), (1.0, 0.0));
        // 越界钳制到两端稳态
        assert_eq!(underline_span_frac(-0.2), (0.0, 0.5));
        assert_eq!(underline_span_frac(3.0), (1.0, 0.0));
    }

    #[test]
    fn underline_heights_match_fluent_constants() {
        // inputUnderlineDefaultHeight = 1 / inputUnderlineFocusedHeight = 2
        assert_eq!(UNDERLINE_DEFAULT_HEIGHT, 1.0);
        assert_eq!(UNDERLINE_FOCUSED_HEIGHT, 2.0);
    }
}
