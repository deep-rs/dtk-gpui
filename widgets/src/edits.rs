//! DTK 编辑族（T24）——DCrumbEdit / DKeySequenceEdit / DIpv4LineEdit。
//!
//! 真值来源：`dcrumbedit.cpp` / `dkeysequenceedit.cpp` / `dipv4lineedit.cpp`
//! + 本机 DTK 6.7 oracle（light/dark）。
//!
//! - **DCrumbEdit**：QTextEdit 容器 + 面包屑标签（QTextObjectInterface）。
//!   标签 = 圆角渐变胶囊（半径 = PM_FrameRadius 6/8，12 组竖向渐变）、白字；
//!   可选 `tagColor` 左侧圆点。回车把编辑文本按 splitter（默认 ","）切成
//!   多个标签；标签按文本去重；双击标签回到可编辑文本；面板边距 =
//!   `radius/2 + PM_FrameMargins(1) + 2`（6/7），面板底 = Button（PE_PanelLineEdit
//!   实测 #E5E5E5/#444444），聚焦时 2px Highlight 描边。
//! - **DKeySequenceEdit**：只读 QLineEdit + 右对齐 DKeyWidget。未录制时显示
//!   「Enter a new shortcut」提示（DTipLabel 13px）；录制（点击后）按键生成
//!   `Ctrl+Shift+S` 形态的序列并显示为 DKeyLabel 胶囊（白/深灰 #6D6D6D 底、
//!   1px FrameBorder、底部 1px rgba(0,0,0,20) 投影、高度 = 行高 24 + 2 边框）。
//!   文案替换 PgUp→PageUp / PgDown→PageDown / Return→Enter / Meta→Super；
//!   修饰键顺序 Meta/Super→Ctrl→Alt→Shift（Qt6 oracle）；最多 4 键，纯修饰键
//!   不录制。
//! - **DIpv4LineEdit**：外层 LineEdit + 内嵌 DFrame（同为 Button 底、frameShape
//!   NoFrame 故不可见，内缩 radius/2），四个居中段用 "." 分隔；段校验
//!   `^(2[0-4]\d|25[0-5]|[01]?\d\d?)?$`；数字溢出自动跳段、方向键跨段、
//!   句点/空格跳段；子段设置 noFocusRect，故整体无焦点蓝框（oracle）。
//!
//! 已知简化：DCrumbEdit 只支持尾部单光标（Qt 支持文档内任意光标/选区）；
//! 双击标签把标签文本并入编辑缓冲尾部，而不是插回原位置；DIpv4LineEdit 未做
//! 选区/剪贴板，掩码显示（`set_masked`）为 gallery 演示扩展。

use gpui_kit::prelude::*;
use gpui_kit::{
    div, linear_color_stop, linear_gradient, px, AnyElement, App, Context, CursorStyle,
    ElementId, Empty, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    MouseButton, Render, RenderOnce, SharedString, Subscription, Window,
};

use theme::color::DtkColor;
use theme::state::SizeMode;
use theme::ActiveDtkTheme;

use crate::buttons::child_id;

// ---------------------------------------------------------------------------
// 规格常量（dcrumbedit.cpp / dkeysequenceedit.cpp 头文件 + oracle）
// ---------------------------------------------------------------------------

/// 标签对象内上/下留白（`CrumbObjectInterface::TopMargin`）。
pub const CRUMB_OBJECT_TOP_MARGIN: f64 = 2.0;
/// 标签对象内左留白（`CrumbObjectInterface::LeftMargin`）。
pub const CRUMB_OBJECT_LEFT_MARGIN: f64 = 4.0;
/// QApplication 默认字体 12pt → 16px（Noto Sans CJK SC 行高 24）。
pub const CRUMB_EDIT_FONT_SIZE: f64 = 16.0;
/// 默认字体行高。
pub const CRUMB_EDIT_LINE_HEIGHT: f64 = 24.0;
/// 标签渐变组数（`Background` 枚举 12 项）。
pub const CRUMB_GRADIENT_COUNT: usize = 12;
/// 默认 splitter（`DCrumbEditPrivate::splitter = ","`）。
pub const CRUMB_DEFAULT_SPLITTER: &str = ",";

/// DKeyWidget 提示文案（`DKeyWidget` 用 `qApp->translate("DKeySequenceEdit", ...)`）。
pub const KEY_SEQUENCE_HINT: &str = "Enter a new shortcut";
/// 快捷键最多键数（`setKeySequence` 拒绝 > 4 的序列）。
pub const KEY_SEQUENCE_MAX_KEYS: usize = 4;
/// 快捷键文字字号（DLabel 默认字体 16px）。
pub const KEY_SEQUENCE_FONT_SIZE: f64 = 16.0;
/// 快捷键文字行高。
pub const KEY_SEQUENCE_LINE_HEIGHT: f64 = 24.0;
/// DTipLabel 提示字号（DFontSizeManager T7 = 13）。
pub const KEY_SEQUENCE_HINT_FONT_SIZE: f64 = 13.0;

/// IPv4 段数。
pub const IPV4_SEGMENT_COUNT: usize = 4;
/// 段校验正则（`dipv4lineedit.cpp`：`RX_PATTERN_IP`）。
pub const IPV4_SEGMENT_PATTERN: &str = "^(2[0-4]\\d|25[0-5]|[01]?\\d\\d?)?$";

// ---------------------------------------------------------------------------
// DCrumbEdit：规格 / 颜色 / 纯逻辑
// ---------------------------------------------------------------------------

/// `PM_FrameRadius`：紧凑 6 / 普通 8（默认 crumbRadius 与面板圆角同值）。
pub fn crumb_radius_for(mode: SizeMode) -> f64 {
    crate::sizemode::frame_radius(mode)
}

/// `PM_FrameMargins` = shadowRadius(0) + max(shadowHOffset 0, shadowVOffset 1) = 1。
pub fn crumb_frame_margins() -> f64 {
    1.0
}

/// 面板内边距（`DCrumbEdit` 构造：`frameRadius / 2 + margins + 2`）→ 6/7。
pub fn crumb_panel_margin(radius: f64, margins: f64) -> f64 {
    radius / 2.0 + margins + 2.0
}

/// 标签尺寸（`CrumbObjectInterface::intrinsicSize`）。
///
/// - 带 tagColor：`(textWidth + fmHeight + radius + 2, fmHeight + 2)`；
/// - 无 tagColor：`(textWidth + 2*radius + 2, fmHeight + 2 + 2*TopMargin)`。
pub fn crumb_intrinsic_size(
    text_width: f64,
    font_height: f64,
    radius: f64,
    has_tag_color: bool,
) -> (f64, f64) {
    if has_tag_color {
        (text_width + font_height + radius + 2.0, font_height + 2.0)
    } else {
        (
            text_width + 2.0 * radius + 2.0,
            font_height + 2.0 + CRUMB_OBJECT_TOP_MARGIN * 2.0,
        )
    }
}

/// 标签实际绘制尺寸（`drawObject` 的 `new_rect`：左内缩 LeftMargin、上下各
/// 内缩 TopMargin）：
///
/// - 无 tagColor：`(textWidth + 2r - 2, fmHeight + 2)`（oracle 12pt：26 高）；
/// - 带 tagColor：`(textWidth + fmHeight + r - 2, fmHeight - 2)`（oracle：22 高）。
pub fn crumb_visual_size(
    text_width: f64,
    font_height: f64,
    radius: f64,
    has_tag_color: bool,
) -> (f64, f64) {
    let (w, h) = crumb_intrinsic_size(text_width, font_height, radius, has_tag_color);
    (
        w - CRUMB_OBJECT_LEFT_MARGIN,
        h - CRUMB_OBJECT_TOP_MARGIN * 2.0,
    )
}

/// 12 组标签渐变（`getGradientBrush`，顺序 = `Background` 枚举）。
pub const CRUMB_GRADIENTS: [(&str, &str); CRUMB_GRADIENT_COUNT] = [
    ("#ff7130", "#db071d"), // red
    ("#7a7a7a", "#585858"), // grey
    ("#4e4e4e", "#000000"), // black
    ("#b06e1f", "#875110"), // brown
    ("#fabd2b", "#d08c05"), // yellow
    ("#0055f3", "#0405b4"), // darkBlue
    ("#0090f0", "#0456b4"), // lightBlue
    ("#00f06b", "#429aff"), // turquoise
    ("#81c704", "#429321"), // lightGreen
    ("#91a800", "#426300"), // oliveGreen
    ("#8c00f0", "#5d04b4"), // darkMagenta
    ("#ec2cff", "#ad007b"), // lightMagenta
];

/// 第 `index` 组渐变（越界回绕；Qt 侧为随机，gallery 用确定性序列）。
pub fn crumb_gradient(index: usize) -> (DtkColor, DtkColor) {
    let (from, to) = CRUMB_GRADIENTS[index % CRUMB_GRADIENT_COUNT];
    (
        DtkColor::from_hex(from).expect("常量渐变起点"),
        DtkColor::from_hex(to).expect("常量渐变终点"),
    )
}

/// `DCrumbEdit::CrumbType`（枚举值即 Qt::GlobalColor）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrumbTagColor {
    Black,
    White,
    DarkGray,
    Gray,
    LightGray,
    Red,
    Green,
    Blue,
    Cyan,
    Magenta,
    Yellow,
    DarkRed,
    DarkGreen,
    DarkBlue,
    DarkCyan,
    DarkMagenta,
    DarkYellow,
}

impl CrumbTagColor {
    /// Qt::GlobalColor 标准色值。
    pub fn color(self) -> DtkColor {
        let hex = match self {
            CrumbTagColor::Black => "#000000",
            CrumbTagColor::White => "#ffffff",
            CrumbTagColor::DarkGray => "#808080",
            CrumbTagColor::Gray => "#a0a0a4",
            CrumbTagColor::LightGray => "#c0c0c0",
            CrumbTagColor::Red => "#ff0000",
            CrumbTagColor::Green => "#00ff00",
            CrumbTagColor::Blue => "#0000ff",
            CrumbTagColor::Cyan => "#00ffff",
            CrumbTagColor::Magenta => "#ff00ff",
            CrumbTagColor::Yellow => "#ffff00",
            CrumbTagColor::DarkRed => "#800000",
            CrumbTagColor::DarkGreen => "#008000",
            CrumbTagColor::DarkBlue => "#000080",
            CrumbTagColor::DarkCyan => "#008080",
            CrumbTagColor::DarkMagenta => "#800080",
            CrumbTagColor::DarkYellow => "#808000",
        };
        DtkColor::from_hex(hex).expect("Qt GlobalColor 常量")
    }

    /// Qt::GlobalColor 名称（gallery 标签文字用）。
    pub fn name(self) -> &'static str {
        match self {
            CrumbTagColor::Black => "Black",
            CrumbTagColor::White => "White",
            CrumbTagColor::DarkGray => "Dark Gray",
            CrumbTagColor::Gray => "Gray",
            CrumbTagColor::LightGray => "Light Gray",
            CrumbTagColor::Red => "Red",
            CrumbTagColor::Green => "Green",
            CrumbTagColor::Blue => "Blue",
            CrumbTagColor::Cyan => "Cyan",
            CrumbTagColor::Magenta => "Magenta",
            CrumbTagColor::Yellow => "Yellow",
            CrumbTagColor::DarkRed => "Dark Red",
            CrumbTagColor::DarkGreen => "Dark Green",
            CrumbTagColor::DarkBlue => "Dark Blue",
            CrumbTagColor::DarkCyan => "Dark Cyan",
            CrumbTagColor::DarkMagenta => "Dark Magenta",
            CrumbTagColor::DarkYellow => "Dark Yellow",
        }
    }
}

/// 单个标签/面包屑。
#[derive(Clone, Debug, PartialEq)]
pub struct Crumb {
    pub text: String,
    /// 可选颜色圆点（`DCrumbTextFormat::tagColor`）。
    pub tag_color: Option<CrumbTagColor>,
    /// 渐变下标（0..12）。
    pub gradient: usize,
}

impl Crumb {
    pub fn new(text: impl Into<String>, gradient: usize) -> Self {
        Self { text: text.into(), tag_color: None, gradient }
    }

    pub fn with_tag_color(mut self, color: CrumbTagColor) -> Self {
        self.tag_color = Some(color);
        self
    }
}

/// `QString::simplified()`：去首尾空白并把内部连续空白折叠为单个空格。
pub fn simplify_text(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 按 splitter 切分输入文本（`DCrumbEditPrivate::makeCrumb`）。
///
/// 每个片段做 simplified；空片段与同批次重复片段丢弃。
pub fn split_crumb_text(text: &str, splitter: &str) -> Vec<String> {
    let simplified = simplify_text(text);
    if simplified.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    if splitter.is_empty() {
        out.push(simplified);
        return out;
    }
    for part in simplified.split(splitter) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if !out.iter().any(|s| s == part) {
            out.push(part.to_string());
        }
    }
    out
}

/// 把一段编辑文本转成新标签列表（去重 + 渐变轮转）。
///
/// 返回实际追加的标签文本。重复文本（`canAddCrumb` 为 false）直接跳过。
pub fn append_crumbs(
    crumbs: &mut Vec<Crumb>,
    text: &str,
    splitter: &str,
    next_gradient: &mut usize,
) -> Vec<String> {
    let mut added = Vec::new();
    for part in split_crumb_text(text, splitter) {
        if crumbs.iter().any(|c| c.text == part) {
            continue;
        }
        crumbs.push(Crumb::new(part.clone(), *next_gradient));
        *next_gradient = (*next_gradient + 1) % CRUMB_GRADIENT_COUNT;
        added.push(part);
    }
    added
}

/// 移除指定下标（越界返回 None）。
pub fn remove_crumb_at(crumbs: &mut Vec<Crumb>, index: usize) -> Option<Crumb> {
    if index < crumbs.len() {
        Some(crumbs.remove(index))
    } else {
        None
    }
}

/// DCrumbEdit 状态：标签列表 + 尾部编辑缓冲 + 当前选中的标签。
pub struct CrumbEditState {
    crumbs: Vec<Crumb>,
    buffer: String,
    selected: Option<usize>,
    splitter: String,
    read_only: bool,
    radius: Option<f64>,
    next_gradient: usize,
    placeholder: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    _blur_subscription: Option<Subscription>,
}

impl CrumbEditState {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        // focusOutEvent → makeCrumb（失焦即提交编辑缓冲）。
        let subscription = cx.on_blur(&focus_handle, window, |this, _, cx| {
            if this.commit() > 0 {
                cx.notify();
            }
        });
        Self {
            crumbs: Vec::new(),
            buffer: String::new(),
            selected: None,
            splitter: CRUMB_DEFAULT_SPLITTER.to_string(),
            read_only: false,
            radius: None,
            next_gradient: 0,
            placeholder: None,
            focus_handle: Some(focus_handle),
            _blur_subscription: Some(subscription),
        }
    }

    /// 初始标签（文本列表，自动分配渐变）。
    pub fn with_crumbs(mut self, texts: impl IntoIterator<Item = impl Into<String>>) -> Self {
        for text in texts {
            let text = simplify_text(&text.into());
            if text.is_empty() || self.crumbs.iter().any(|c| c.text == text) {
                continue;
            }
            self.crumbs.push(Crumb::new(text, self.next_gradient));
            self.next_gradient = (self.next_gradient + 1) % CRUMB_GRADIENT_COUNT;
        }
        self
    }

    /// 追加带颜色圆点的标签（`makeTextFormat(CrumbType)` 语义）。
    pub fn with_tag_crumb(mut self, text: impl Into<String>, color: CrumbTagColor) -> Self {
        let text = simplify_text(&text.into());
        if !text.is_empty() && !self.crumbs.iter().any(|c| c.text == text) {
            self.crumbs.push(Crumb::new(text, self.next_gradient).with_tag_color(color));
            self.next_gradient = (self.next_gradient + 1) % CRUMB_GRADIENT_COUNT;
        }
        self
    }

    pub fn with_splitter(mut self, splitter: impl Into<String>) -> Self {
        self.splitter = splitter.into();
        self
    }

    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn with_radius(mut self, radius: f64) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn with_placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    pub fn crumbs(&self) -> &[Crumb] {
        &self.crumbs
    }

    pub fn buffer(&self) -> &str {
        &self.buffer
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn splitter(&self) -> &str {
        &self.splitter
    }

    pub fn read_only(&self) -> bool {
        self.read_only
    }

    /// 显式标签圆角（未设置时按 SizeMode 取 6/8）。
    pub fn radius(&self) -> Option<f64> {
        self.radius
    }

    pub fn placeholder(&self) -> Option<&SharedString> {
        self.placeholder.as_ref()
    }

    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    pub fn set_radius(&mut self, radius: f64) {
        self.radius = Some(radius);
    }

    pub fn contain_crumb(&self, text: &str) -> bool {
        self.crumbs.iter().any(|c| c.text == text)
    }

    /// `find`/`value`：按文本取标签。
    pub fn crumb(&self, text: &str) -> Option<&Crumb> {
        self.crumbs.iter().find(|c| c.text == text)
    }

    /// `appendCrumb(text)`：整段文本作为单个标签（不按 splitter 拆分）。
    pub fn append_crumb(&mut self, text: impl Into<String>) -> bool {
        let text = simplify_text(&text.into());
        if text.is_empty() || self.contain_crumb(&text) {
            return false;
        }
        self.crumbs.push(Crumb::new(text, self.next_gradient));
        self.next_gradient = (self.next_gradient + 1) % CRUMB_GRADIENT_COUNT;
        true
    }

    /// 回车：把编辑缓冲按 splitter 提交为标签（`makeCrumb`）。
    pub fn commit(&mut self) -> usize {
        let added = append_crumbs(
            &mut self.crumbs,
            &self.buffer,
            &self.splitter,
            &mut self.next_gradient,
        );
        if !added.is_empty() {
            self.buffer.clear();
            self.selected = None;
        }
        added.len()
    }

    pub fn remove_crumb(&mut self, index: usize) -> Option<Crumb> {
        let removed = remove_crumb_at(&mut self.crumbs, index);
        if removed.is_some() {
            self.selected = None;
        }
        removed
    }

    /// 清空所有标签与编辑缓冲（gallery「清空」按钮）。
    pub fn clear(&mut self) {
        self.crumbs.clear();
        self.buffer.clear();
        self.selected = None;
    }

    /// 双击标签回到编辑态（`editCrumb` 简化：并入缓冲尾部）。
    pub fn edit_crumb(&mut self, index: usize) -> bool {
        if self.read_only {
            return false;
        }
        let Some(crumb) = remove_crumb_at(&mut self.crumbs, index) else {
            return false;
        };
        if !self.buffer.is_empty() {
            self.buffer.push(' ');
        }
        self.buffer.push_str(&crumb.text);
        self.selected = None;
        true
    }

    /// 删除键：优先删选中标签，否则删最后一个。
    pub fn delete_selected_or_last(&mut self) -> bool {
        if let Some(index) = self.selected {
            return self.remove_crumb(index).is_some();
        }
        if self.crumbs.is_empty() {
            return false;
        }
        self.remove_crumb(self.crumbs.len() - 1).is_some()
    }

    /// 退格：先退缓冲字符，缓冲为空再删标签（Qt 中即删除光标前对象）。
    pub fn backspace(&mut self) -> bool {
        if !self.buffer.is_empty() {
            self.buffer.pop();
            return true;
        }
        self.delete_selected_or_last()
    }

    /// 左右方向键在缓冲为空时串动选中标签（0..n-1 循环，从外部进入）。
    pub fn select_step(&mut self, forward: bool) {
        if self.crumbs.is_empty() {
            return;
        }
        let n = self.crumbs.len();
        let next = match (self.selected, forward) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.selected = Some(next);
    }

    pub fn select_none(&mut self) {
        self.selected = None;
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        let key = event.keystroke.key.as_str();
        let handled = match key {
            "enter" => {
                let added = self.commit();
                if added > 0 {
                    cx.notify();
                }
                added > 0
            }
            "escape" => {
                self.select_none();
                cx.notify();
                false
            }
            "backspace" => {
                let changed = self.backspace();
                if changed {
                    cx.notify();
                }
                changed
            }
            "delete" => {
                let changed = self.delete_selected_or_last();
                if changed {
                    cx.notify();
                }
                changed
            }
            "left" => {
                if self.buffer.is_empty() {
                    self.select_step(false);
                    cx.notify();
                    true
                } else {
                    false
                }
            }
            "right" => {
                if self.buffer.is_empty() {
                    self.select_step(true);
                    cx.notify();
                    true
                } else {
                    false
                }
            }
            _ => {
                if event.keystroke.modifiers.control || event.keystroke.modifiers.platform {
                    return;
                }
                if let Some(ch) = event.keystroke.key_char.as_deref() {
                    if ch.is_empty() {
                        return;
                    }
                    self.buffer.push_str(ch);
                    self.selected = None;
                    cx.notify();
                    true
                } else {
                    false
                }
            }
        };
        if handled {
            window.prevent_default();
            cx.stop_propagation();
        }
    }
}

impl Focusable for CrumbEditState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.focus_handle.clone().unwrap_or_else(|| cx.focus_handle())
    }
}

impl Render for CrumbEditState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// `DCrumbEdit`：圆角面板 + 渐变标签胶囊 + 尾部编辑缓冲。
#[derive(gpui_kit::IntoElement)]
pub struct CrumbEdit {
    id: ElementId,
    state: Entity<CrumbEditState>,
    height: Option<f64>,
}

impl CrumbEdit {
    pub fn new(id: impl Into<ElementId>, state: &Entity<CrumbEditState>) -> Self {
        Self { id: id.into(), state: state.clone(), height: None }
    }

    /// 显式高度（QTextEdit 的多行区域；省略时按内容自适应，最小 36）。
    pub fn height(mut self, height: f64) -> Self {
        self.height = Some(height);
        self
    }
}

impl RenderOnce for CrumbEdit {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let mode = cx.dtk_theme().size_mode();
        let (radius, margin, crumbs, buffer, selected, placeholder, focus, focused) = {
            let st = self.state.read(cx);
            let radius = st.radius().unwrap_or_else(|| crumb_radius_for(mode));
            let margin = crumb_panel_margin(radius, crumb_frame_margins());
            let focus = st.focus_handle(cx);
            let focused = focus.is_focused(window);
            (
                radius,
                margin,
                st.crumbs().to_vec(),
                st.buffer().to_string(),
                st.selected(),
                st.placeholder().cloned(),
                focus,
                focused,
            )
        };

        let click_state = self.state.clone();
        let mut content = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(CRUMB_OBJECT_LEFT_MARGIN as f32))
            // QTextDocument 默认 documentMargin = 4；对象内再左缩 LeftMargin 4 /
            // 上缩 TopMargin 2 → 标签视觉原点 (15, 13)（oracle 实测）。
            .pl(px(8.))
            .pr(px(CRUMB_OBJECT_LEFT_MARGIN as f32))
            .pt(px(6.))
            .pb(px(CRUMB_OBJECT_TOP_MARGIN as f32));

        let text_color = DtkColor::from_hex("#FFFFFF").expect("#FFFFFF").to_hsla();
        for (index, crumb) in crumbs.iter().enumerate() {
            let (g0, g1) = crumb_gradient(crumb.gradient);
            let has_tag = crumb.tag_color.is_some();
            let (pad_l, pad_r) = if has_tag {
                // tag 圆点左内缩 2、直径 fmH-4=20，文字紧贴圆点，右内缩 radius。
                (2.0, radius)
            } else {
                // 视觉宽 = text + 2r - 2 → 左右各 r-1。
                (radius - 1.0, radius - 1.0)
            };
            let h = crumb_visual_size(0.0, CRUMB_EDIT_LINE_HEIGHT, radius, has_tag).1;
            let is_selected = selected == Some(index);
            let pill_state = self.state.clone();
            let mut pill = div()
                .id(child_id(&self.id, format!("crumb-{index}")))
                .flex()
                .items_center()
                .flex_shrink_0()
                .h(px(h as f32))
                .pl(px(pad_l as f32))
                .pr(px(pad_r as f32))
                .rounded(px(radius as f32))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(g0.to_hsla(), 0.),
                    linear_color_stop(g1.to_hsla(), 1.),
                ))
                .when(is_selected, |d| {
                    d.border_1().border_color(text_color)
                })
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    let double = event.click_count >= 2;
                    let handle = pill_state.read(cx).focus_handle(cx);
                    handle.focus(window, cx);
                    pill_state.update(cx, |s, cx| {
                        if double {
                            s.edit_crumb(index);
                        } else {
                            s.selected = Some(index);
                        }
                        cx.notify();
                    });
                    cx.stop_propagation();
                });
            if has_tag {
                let dot = crumb.tag_color.expect("has_tag").color();
                pill = pill.child(
                    div()
                        .w(px((CRUMB_EDIT_LINE_HEIGHT - 4.0) as f32))
                        .h(px((CRUMB_EDIT_LINE_HEIGHT - 4.0) as f32))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(dot.to_hsla()),
                );
            }
            let text = div()
                .text_size(px(CRUMB_EDIT_FONT_SIZE as f32))
                .line_height(px(CRUMB_EDIT_LINE_HEIGHT as f32))
                .text_color(text_color)
                .child(crumb.text.clone());
            content = content.child(pill.child(text));
        }

        // 编辑缓冲 + 光标（Qt 文档末尾的普通文本）。
        let buffer_empty = buffer.is_empty();
        if !buffer_empty || focused {
            let caret = div()
                .w(px(1.))
                .h(px(18.))
                .flex_shrink_0()
                .bg(p.text().to_hsla());
            content = content.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(px(CRUMB_EDIT_FONT_SIZE as f32))
                            .line_height(px(CRUMB_EDIT_LINE_HEIGHT as f32))
                            .text_color(p.text().to_hsla())
                            .child(buffer),
                    )
                    .when(focused || buffer_empty, |d| d.child(caret)),
            );
        } else if crumbs.is_empty() {
            if let Some(placeholder) = placeholder {
                content = content.child(
                    div()
                        .text_size(px(CRUMB_EDIT_FONT_SIZE as f32))
                        .line_height(px(CRUMB_EDIT_LINE_HEIGHT as f32))
                        .text_color(p.placeholder_text().to_hsla())
                        .child(placeholder),
                );
            }
        }

        // PE_PanelLineEdit：未聚焦 = Button 底、无描边（oracle #E5E5E5/#444444）；
        // 聚焦 = 2px Highlight 描边、内容位置不变（Qt 只画不重排）。
        let border = if focused { 2.0 } else { 1.0 };
        let mut panel = div()
            .id(self.id.clone())
            .track_focus(&focus)
            .flex()
            .flex_col()
            .p(px((margin - border) as f32))
            .rounded(px(radius as f32))
            .bg(p.button().to_hsla())
            .border(px(border as f32))
            .border_color(if focused {
                p.highlight().to_hsla()
            } else {
                p.button().to_hsla()
            })
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                focus.focus(window, cx);
                click_state.update(cx, |s, cx| {
                    s.select_none();
                    cx.notify();
                });
            });
        panel = match self.height {
            Some(h) => panel.h(px(h as f32)),
            None => panel.min_h(px(36.)),
        };
        let key_state = self.state.clone();
        panel
            .child(content)
            .on_key_down(window.listener_for(&key_state, CrumbEditState::on_key_down))
    }
}

// ---------------------------------------------------------------------------
// DKeySequenceEdit：文案 / 解析 / 状态
// ---------------------------------------------------------------------------

/// DKeyLabel 最小高（`DSizeModeHelper::element(18, 24)`）。
pub fn key_label_min_height_for(mode: SizeMode) -> f64 {
    crate::sizemode::key_label_min_height(mode)
}

/// DKeyLabel 实际高度：`max(最小高, 行高 + 上下 1px 边框)`。
/// QLabel 的 sizeHint（行高 24 + 2 边框 = 26）在紧凑模式仍大于最小高 18。
pub fn key_label_height_for(mode: SizeMode) -> f64 {
    key_label_min_height_for(mode).max(KEY_SEQUENCE_LINE_HEIGHT + 2.0)
}

/// DKeyLabel 底色：浅色白，深色 #6D6D6D（失活时向 Window 混合 60%）。
pub fn key_label_background(dark: bool, active: bool, window: DtkColor) -> DtkColor {
    if dark {
        let base = DtkColor::from_hex("#6D6D6D").expect("#6D6D6D");
        if active {
            base
        } else {
            let mask = DtkColor::rgba(window.r, window.g, window.b, 0.6);
            theme::color::blend_color(base, mask)
        }
    } else {
        DtkColor::from_hex("#FFFFFF").expect("#FFFFFF")
    }
}

/// DKeyLabel 底部投影色（`QColor(0, 0, 0, 20)`）。
pub fn key_label_shadow() -> DtkColor {
    DtkColor::from_rgba8(0, 0, 0, 20)
}

/// 文案替换表（`DKeySequenceEditPrivate::copywritingList`）。
pub fn replace_writing(writing: &str) -> String {
    match writing {
        "PgUp" => "PageUp".to_string(),
        "PgDown" => "PageDown".to_string(),
        "Return" => "Enter".to_string(),
        "Meta" => "Super".to_string(),
        other => other.to_string(),
    }
}

/// 修饰键显示顺序（QKeySequence::toString 的顺序：Meta/Super, Ctrl, Alt, Shift；
/// Qt6 oracle 实测 `Meta+Ctrl+A`）。
pub fn qt_modifier_names(control: bool, alt: bool, shift: bool, meta: bool) -> Vec<&'static str> {
    let mut out = Vec::new();
    if meta {
        out.push("Super");
    }
    if control {
        out.push("Ctrl");
    }
    if alt {
        out.push("Alt");
    }
    if shift {
        out.push("Shift");
    }
    out
}

/// gpui 键名 → QKeySequence 文案（QKeySequence::toString 的 Qt 名称）。
pub fn qt_key_name(key: &str) -> Option<String> {
    if key.chars().count() == 1 {
        let ch = key.chars().next().expect("单字符");
        if ch.is_ascii_alphabetic() {
            return Some(ch.to_ascii_uppercase().to_string());
        }
        return Some(ch.to_string());
    }
    let name = match key {
        "space" => "Space",
        "tab" => "Tab",
        "enter" | "return" => "Enter",
        "escape" => "Esc",
        "backspace" => "Backspace",
        "delete" => "Del",
        "insert" => "Ins",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "left" => "Left",
        "right" => "Right",
        "up" => "Up",
        "down" => "Down",
        "menu" => "Menu",
        "print" => "Print",
        "pause" => "Pause",
        other => {
            if let Some(rest) = other.strip_prefix('f') {
                if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                    return Some(format!("F{rest}"));
                }
            }
            return None;
        }
    };
    Some(name.to_string())
}

/// 由一次按键生成显示键列表（修饰键 + 主键；`key` 已含 Shift 结果的字符时
/// 保留 Shift，与 DTK 的 possibleKeys 回退结果一致）。
pub fn key_sequence_parts(
    control: bool,
    alt: bool,
    shift: bool,
    meta: bool,
    key: &str,
    key_char: Option<&str>,
) -> Option<Vec<String>> {
    let mut parts: Vec<String> = qt_modifier_names(control, alt, shift, meta)
        .into_iter()
        .map(str::to_string)
        .collect();
    let main = match (key_char, key) {
        // Shift + 非字母键：QKeySequence 使用结果字符（如 Shift+1 → "!"）。
        (Some(ch), k)
            if shift
                && !k.is_empty()
                && !k.chars().all(|c| c.is_ascii_alphabetic())
                && !ch.chars().all(|c| c.is_ascii_alphabetic()) =>
        {
            ch.to_string()
        }
        _ => qt_key_name(key)?,
    };
    parts.push(main);
    Some(parts)
}

/// `setKeySequence`：解析 `Ctrl+Shift+S` 形态文本（按 '+' 切分 + 文案替换）。
///
/// `"Ctrl++"`（加号键）按 Qt 逻辑额外补一个 "+"；空或 > 4 键返回 None。
pub fn parse_key_sequence(text: &str) -> Option<Vec<String>> {
    let writing = replace_writing(text);
    if writing.is_empty() {
        return None;
    }
    let mut parts: Vec<String> = writing
        .split('+')
        .filter(|s| !s.is_empty())
        .map(replace_writing)
        .collect();
    if writing.contains("++") {
        parts.push("+".to_string());
    }
    if parts.is_empty() || parts.len() > KEY_SEQUENCE_MAX_KEYS {
        return None;
    }
    Some(parts)
}

/// 键列表 → 序列文本。
pub fn key_sequence_text(parts: &[String]) -> String {
    parts.join("+")
}

/// DKeySequenceEdit 状态：已记录键 + 录制态（显示提示）+ 对齐方向。
pub struct KeySequenceEditState {
    keys: Vec<String>,
    sequence: Option<String>,
    /// true = 显示提示文案并等待按键（Qt `fastMode == false`）。
    recording: bool,
    /// 录制态提示；DTK 取 `qApp->translate("DKeySequenceEdit", ...)`，默认英文，
    /// 应用可换成自己的本地化文案。
    hint: String,
    align_left: bool,
    focus_handle: Option<FocusHandle>,
    _blur_subscription: Option<Subscription>,
}

impl KeySequenceEditState {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let subscription = cx.on_blur(&focus_handle, window, |this, _, cx| {
            // FocusOut：有序列时保持键标签显示，否则保持提示。
            if this.sequence.is_some() {
                this.recording = false;
                cx.notify();
            }
        });
        Self {
            keys: Vec::new(),
            sequence: None,
            recording: true,
            hint: KEY_SEQUENCE_HINT.to_string(),
            align_left: false,
            focus_handle: Some(focus_handle),
            _blur_subscription: Some(subscription),
        }
    }

    /// `setPlaceholderText` 语义：录制态显示的提示文案。
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    pub fn hint(&self) -> &str {
        &self.hint
    }

    /// 初始序列（`setKeySequence`）。
    pub fn with_sequence(mut self, text: &str) -> Self {
        let _ = self.set_sequence(text);
        self
    }

    pub fn with_alignment_left(mut self) -> Self {
        self.align_left = true;
        self
    }

    /// `setKeySequence`：成功则更新键列表并把提示换成键标签。
    pub fn set_sequence(&mut self, text: &str) -> bool {
        let Some(parts) = parse_key_sequence(text) else {
            return false;
        };
        self.keys = parts;
        self.sequence = Some(key_sequence_text(&self.keys));
        self.recording = false;
        true
    }

    /// `clear`：清空键标签并回到提示态。
    pub fn clear(&mut self) {
        self.keys.clear();
        self.sequence = None;
        self.recording = true;
    }

    pub fn keys(&self) -> &[String] {
        &self.keys
    }

    pub fn key_sequence(&self) -> Option<&str> {
        self.sequence.as_deref()
    }

    pub fn is_recording(&self) -> bool {
        self.recording
    }

    pub fn align_left(&self) -> bool {
        self.align_left
    }

    /// `ShortcutDirection`：仅左/右有效。
    pub fn set_alignment_left(&mut self, left: bool) {
        self.align_left = left;
    }

    /// 点击进入录制态（Qt：点击 key 区 → setFocus + 隐藏已显示键）。
    pub fn start_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(handle) = &self.focus_handle {
            handle.focus(window, cx);
        }
        if !self.recording {
            self.recording = true;
            cx.notify();
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.recording {
            return;
        }
        let key = event.keystroke.key.as_str();
        if matches!(
            key,
            "control" | "ctrl" | "shift" | "alt" | "meta" | "super" | "platform" | "fn" | "unknown"
        ) {
            return;
        }
        let m = &event.keystroke.modifiers;
        let Some(parts) = key_sequence_parts(
            m.control,
            m.alt,
            m.shift,
            m.platform,
            key,
            event.keystroke.key_char.as_deref(),
        ) else {
            return;
        };
        if parts.len() > KEY_SEQUENCE_MAX_KEYS {
            return;
        }
        self.keys = parts;
        self.sequence = Some(key_sequence_text(&self.keys));
        self.recording = false;
        window.prevent_default();
        cx.stop_propagation();
        cx.notify();
        cx.emit(KeySequenceEvent::Edited);
    }
}

/// DKeySequenceEdit 事件（gallery 用来刷新外部展示）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySequenceEvent {
    Edited,
}

impl EventEmitter<KeySequenceEvent> for KeySequenceEditState {}

impl Focusable for KeySequenceEditState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.focus_handle.clone().unwrap_or_else(|| cx.focus_handle())
    }
}

impl Render for KeySequenceEditState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// 让外部按钮进入录制态（focus + 提示）。
pub fn key_sequence_start_recording(
    state: &Entity<KeySequenceEditState>,
    window: &mut Window,
    cx: &mut App,
) {
    state.update(cx, |s, cx| s.start_recording(window, cx));
}

/// `DKeySequenceEdit`：LineEdit 面板 + 右对齐键标签（录制时显示提示）。
#[derive(gpui_kit::IntoElement)]
pub struct KeySequenceEdit {
    id: ElementId,
    state: Entity<KeySequenceEditState>,
}

impl KeySequenceEdit {
    pub fn new(id: impl Into<ElementId>, state: &Entity<KeySequenceEditState>) -> Self {
        Self { id: id.into(), state: state.clone() }
    }
}

impl RenderOnce for KeySequenceEdit {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_is_dark();
        let mode = cx.dtk_theme().size_mode();
        let radius = crate::buttons::frame_radius_for(mode);
        let (keys, recording, hint, align_left, focus, focused) = {
            let st = self.state.read(cx);
            let focus = st.focus_handle(cx);
            let focused = focus.is_focused(window);
            (
                st.keys().to_vec(),
                st.is_recording(),
                st.hint().to_string(),
                st.align_left(),
                focus,
                focused,
            )
        };

        let click_state = self.state.clone();
        let click_focus = focus.clone();
        let mut chips: Vec<AnyElement> = Vec::new();
        if recording {
            chips.push(
                div()
                    .text_size(px(KEY_SEQUENCE_HINT_FONT_SIZE as f32))
                    .text_color(p.text_tips().to_hsla())
                    .child(hint)
                    .into_any_element(),
            );
        } else {
            for (index, key) in keys.iter().enumerate() {
                // DKeyLabel = DFrame：max(最小高 18/24, 行高 24 + 上下 1px 边框)
                let chip_h = key_label_height_for(mode);
                chips.push(
                    div()
                        .id(child_id(&self.id, format!("key-{index}")))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .h(px(chip_h as f32))
                        .px(px(9.))
                        .rounded(px(radius as f32))
                        .bg(key_label_background(dark, window.is_window_active(), p.window()).to_hsla())
                        .border_1()
                        .border_color(p.frame_border().to_hsla())
                        .shadow(vec![gpui_kit::BoxShadow {
                            color: key_label_shadow().to_hsla(),
                            offset: gpui_kit::point(px(0.), px(1.)),
                            blur_radius: px(0.),
                            spread_radius: px(0.),
                            inset: false,
                        }])
                        .text_size(px(KEY_SEQUENCE_FONT_SIZE as f32))
                        .line_height(px(KEY_SEQUENCE_LINE_HEIGHT as f32))
                        .text_color(p.button_text().to_hsla())
                        .child(key.clone())
                        .into_any_element(),
                );
            }
        }

        let h = crate::inputs::line_edit_height_for(cx);
        // PE_PanelLineEdit：Button 底、无描边；聚焦框 = PE_FrameFocusRect
        // 自绘（2px Highlight + 1px Base，与 DLineEdit 同一 drawBorder 真值）。
        // 布局用 padding 而非边框：DKeyWidget 左右 layout margin 为 9，减去
        // 1px 内缩 → oracle 芯片右缘距控件 8px，且焦点框紧贴控件边缘。
        div()
            .id(self.id.clone())
            .track_focus(&focus)
            .w_full()
            .h(px(h as f32))
            .flex()
            .items_center()
            .gap(px(5.))
            .when(align_left, |d| d.pl(px(8.0)))
            .when(!align_left, |d| d.pr(px(8.0)))
            .when(align_left, |d| d.justify_start())
            .when(!align_left, |d| d.justify_end())
            .rounded(px(radius as f32))
            .bg(p.button().to_hsla())
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                click_focus.focus(window, cx);
                click_state.update(cx, |s, cx| s.start_recording(window, cx));
            })
            .children(chips)
            .when(focused, |d| d.child(crate::inputs::dtk_focus_rect(radius as f32, cx)))
            .on_key_down(window.listener_for(&self.state, KeySequenceEditState::on_key_down))
    }
}

// ---------------------------------------------------------------------------
// DIpv4LineEdit：段校验 / 光标映射 / 状态
// ---------------------------------------------------------------------------

/// 段文本校验（`RX_PATTERN_IP` 的等价实现）：空串或 0–255 的 1–3 位数字。
pub fn ipv4_segment_is_valid(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    if text.len() > 3 || !text.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    text.parse::<u16>().is_ok_and(|v| v <= 255)
}

/// 四段合并为文本（`_q_updateLineEditText`）：全空 → ""，否则原样用 "." 连接。
pub fn ipv4_text(segments: &[String; IPV4_SEGMENT_COUNT]) -> String {
    if segments.iter().all(String::is_empty) {
        return String::new();
    }
    segments.join(".")
}

/// 外部文本 → 四段（主校验 `((...)?\.){0,3}(...)?` 的等价实现）。
///
/// 允许空段与末尾句点（`"1.2.3.4."` 只取前四段）；任一段非法返回 None。
pub fn ipv4_from_text(text: &str) -> Option<[String; IPV4_SEGMENT_COUNT]> {
    if text.is_empty() {
        return Some(Default::default());
    }
    let mut parts: Vec<&str> = text.split('.').collect();
    if parts.len() > IPV4_SEGMENT_COUNT {
        // 末尾句点产生的空尾段忽略；其余超长直接判非法。
        if parts.last().is_some_and(|p| p.is_empty()) {
            parts.pop();
        }
        if parts.len() > IPV4_SEGMENT_COUNT {
            return None;
        }
    }
    for part in &parts {
        if !ipv4_segment_is_valid(part) {
            return None;
        }
    }
    let mut segments: [String; IPV4_SEGMENT_COUNT] = Default::default();
    for (i, part) in parts.into_iter().enumerate() {
        segments[i] = part.to_string();
    }
    Some(segments)
}

/// 掩码显示（gallery 演示扩展；Qt 无 EchoMode 支持）。
pub fn ipv4_masked_text(text: &str) -> String {
    text.chars().map(|_| '•').collect()
}

/// DIpv4LineEdit 状态：四段文本 + 焦点段 + 段内光标。
pub struct Ipv4LineEditState {
    segments: [String; IPV4_SEGMENT_COUNT],
    focus_index: usize,
    cursor: usize,
    read_only: bool,
    masked: bool,
    focus_handle: Option<FocusHandle>,
}

impl Ipv4LineEditState {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            segments: Default::default(),
            focus_index: 0,
            cursor: 0,
            read_only: false,
            masked: false,
            focus_handle: Some(cx.focus_handle()),
        }
    }

    /// 初始文本（`setText`，非法输入保持原值并返回 false）。
    pub fn with_text(mut self, text: &str) -> Self {
        let _ = self.set_text(text);
        self
    }

    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn with_masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    pub fn segments(&self) -> &[String; IPV4_SEGMENT_COUNT] {
        &self.segments
    }

    pub fn text(&self) -> String {
        ipv4_text(&self.segments)
    }

    /// `displayText`：与 text() 相同（Qt 忽略 echoMode）。
    pub fn display_text(&self) -> String {
        self.text()
    }

    pub fn focus_index(&self) -> usize {
        self.focus_index
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn is_masked(&self) -> bool {
        self.masked
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    pub fn set_text(&mut self, text: &str) -> bool {
        let Some(segments) = ipv4_from_text(text) else {
            return false;
        };
        self.segments = segments;
        self.focus_index = 0;
        self.cursor = self.segments[0].len();
        true
    }

    pub fn set_masked(&mut self, masked: bool) {
        self.masked = masked;
    }

    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    /// `hasAcceptableInput`：四段都满足段校验（空段视为可接受）。
    pub fn has_acceptable_input(&self) -> bool {
        self.segments.iter().all(|s| ipv4_segment_is_valid(s))
    }

    /// 全局光标位置（`DIpv4LineEdit::cursorPosition`）：段前各计入 len+1。
    pub fn global_cursor(&self) -> usize {
        let mut pos = 0;
        for (i, seg) in self.segments.iter().enumerate() {
            if i == self.focus_index {
                return pos + self.cursor.min(seg.len());
            }
            pos += seg.len() + 1;
        }
        pos + self.cursor
    }

    /// 全局光标定位（`setCursorPosition`：`pos > len` 时跳过 len+1 进入下一段）。
    pub fn set_global_cursor(&mut self, mut pos: usize) {
        for (i, seg) in self.segments.iter().enumerate() {
            let len = seg.len();
            if pos > len {
                pos -= len + 1;
            } else {
                self.focus_index = i;
                self.cursor = pos;
                return;
            }
        }
        self.focus_index = IPV4_SEGMENT_COUNT - 1;
        self.cursor = self.segments[IPV4_SEGMENT_COUNT - 1].len();
    }

    fn focus_segment(&mut self, index: usize, cursor: usize) {
        self.focus_index = index.min(IPV4_SEGMENT_COUNT - 1);
        self.cursor = cursor.min(self.segments[self.focus_index].len());
    }

    /// 数字键（`eventFilter` 的数字分支）：段内合法则插入；在末尾追加会越界
    /// （如 "25" + "6"）时跳到下一空段并写入数字。
    pub fn insert_digit(&mut self, digit: char) -> bool {
        if self.read_only || !digit.is_ascii_digit() {
            return false;
        }
        let i = self.focus_index;
        let cur = self.cursor.min(self.segments[i].len());
        let mut candidate = self.segments[i].clone();
        candidate.insert(cur, digit);
        if ipv4_segment_is_valid(&candidate) {
            self.segments[i] = candidate;
            self.cursor = cur + 1;
            return true;
        }
        if cur == self.segments[i].len() && i + 1 < IPV4_SEGMENT_COUNT {
            self.focus_index = i + 1;
            self.cursor = self.segments[i + 1].len();
            if self.segments[i + 1].is_empty() {
                self.segments[i + 1].push(digit);
                self.cursor = 1;
            }
            return true;
        }
        false
    }

    /// 退格：段内删前一个字符；段首时跳到上一段末尾（Qt 的跨段移动语义）。
    pub fn backspace(&mut self) -> bool {
        if self.read_only {
            return false;
        }
        if self.cursor > 0 {
            let i = self.focus_index;
            let mut chars: Vec<char> = self.segments[i].chars().collect();
            let remove_at = self.cursor.min(chars.len()) - 1;
            chars.remove(remove_at);
            self.segments[i] = chars.into_iter().collect();
            self.cursor = remove_at;
            return true;
        }
        if self.focus_index > 0 {
            self.focus_index -= 1;
            self.cursor = self.segments[self.focus_index].len();
            return true;
        }
        false
    }

    /// 光标左移（跨段：段首 → 上一段末尾）。
    pub fn move_left(&mut self) -> bool {
        let pos = self.global_cursor();
        if pos == 0 {
            return false;
        }
        self.set_global_cursor(pos - 1);
        true
    }

    /// 光标右移（跨段：段尾 → 下一段开头；越界停在最后一段末尾）。
    pub fn move_right(&mut self) -> bool {
        let pos = self.global_cursor();
        let max: usize = self.segments.iter().map(|s| s.len() + 1).sum::<usize>() - 1;
        if pos >= max {
            return false;
        }
        self.set_global_cursor(pos + 1);
        true
    }

    /// 句点/空格：跳到下一段（`Key_Period || Key_Space`）。
    pub fn focus_next(&mut self) -> bool {
        if self.focus_index + 1 < IPV4_SEGMENT_COUNT {
            self.focus_index += 1;
            self.cursor = 0;
            true
        } else {
            false
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        let key = event.keystroke.key.as_str();
        let m = &event.keystroke.modifiers;
        // 数字输入：带 Ctrl/Alt/Super 的组合键不是文本输入；Shift 数字（如 "!"）由
        // key_char 判定为非数字而忽略（Qt 校验器会拒绝）。
        let typed_digit = if m.control || m.alt || m.platform {
            None
        } else {
            event
                .keystroke
                .key_char
                .as_deref()
                .and_then(|s| s.chars().next())
                .or_else(|| {
                    let mut chars = key.chars();
                    let c = chars.next()?;
                    chars.next().is_none().then_some(c)
                })
                .filter(|c| c.is_ascii_digit())
        };
        let handled = if let Some(digit) = typed_digit {
            self.insert_digit(digit)
        } else {
            match key {
                "backspace" => self.backspace(),
                "left" => self.move_left(),
                "right" => self.move_right(),
                "." | "period" | "space" => self.focus_next(),
                "home" => {
                    self.cursor = 0;
                    true
                }
                "end" => {
                    self.cursor = self.segments[self.focus_index].len();
                    true
                }
                _ => false,
            }
        };
        if handled {
            window.prevent_default();
            cx.stop_propagation();
            cx.notify();
        }
    }
}

impl Focusable for Ipv4LineEditState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.focus_handle.clone().unwrap_or_else(|| cx.focus_handle())
    }
}

impl Render for Ipv4LineEditState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// `DIpv4LineEdit`：LineEdit 外框 + 内嵌 Button 色四段编辑区。
#[derive(gpui_kit::IntoElement)]
pub struct Ipv4LineEdit {
    id: ElementId,
    state: Entity<Ipv4LineEditState>,
}

impl Ipv4LineEdit {
    pub fn new(id: impl Into<ElementId>, state: &Entity<Ipv4LineEditState>) -> Self {
        Self { id: id.into(), state: state.clone() }
    }
}

impl RenderOnce for Ipv4LineEdit {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let mode = cx.dtk_theme().size_mode();
        let radius = crate::buttons::frame_radius_for(mode);
        let (segments, focus_index, cursor, masked, read_only, focus, focused) = {
            let st = self.state.read(cx);
            let focus = st.focus_handle(cx);
            let focused = focus.is_focused(window);
            (
                st.segments().clone(),
                st.focus_index(),
                st.cursor(),
                st.is_masked(),
                st.is_read_only(),
                focus,
                focused,
            )
        };

        let h = crate::inputs::line_edit_height_for(cx);
        let inset = (radius / 2.0) as f32;
        // DFrame 子控件：Button 底、frameShape=NoFrame（oracle 中与外层同色不可见）。
        let mut inner = div()
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .rounded(px(radius as f32))
            .bg(p.button().to_hsla())
            .overflow_hidden();

        for (index, segment) in segments.iter().enumerate() {
            if index > 0 {
                inner = inner.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(CRUMB_EDIT_FONT_SIZE as f32))
                        .line_height(px(CRUMB_EDIT_LINE_HEIGHT as f32))
                        .text_color(p.text().to_hsla())
                        .child("."),
                );
            }
            let display = if masked {
                ipv4_masked_text(segment)
            } else {
                segment.clone()
            };
            let is_focused = focused && index == focus_index && !read_only;
            let mut cell = div().flex_1().min_w(px(0.)).flex().items_center().justify_center();
            if is_focused {
                let chars: Vec<char> = display.chars().collect();
                let at = cursor.min(chars.len());
                let before: String = chars[..at].iter().collect();
                let after: String = chars[at..].iter().collect();
                cell = cell
                    .child(
                        div()
                            .text_size(px(CRUMB_EDIT_FONT_SIZE as f32))
                            .line_height(px(CRUMB_EDIT_LINE_HEIGHT as f32))
                            .text_color(p.text().to_hsla())
                            .child(before),
                    )
                    .child(
                        div()
                            .w(px(1.))
                            .h(px(18.))
                            .flex_shrink_0()
                            .bg(p.text().to_hsla()),
                    )
                    .child(
                        div()
                            .text_size(px(CRUMB_EDIT_FONT_SIZE as f32))
                            .line_height(px(CRUMB_EDIT_LINE_HEIGHT as f32))
                            .text_color(p.text().to_hsla())
                            .child(after),
                    );
            } else {
                cell = cell.child(
                    div()
                        .text_size(px(CRUMB_EDIT_FONT_SIZE as f32))
                        .line_height(px(CRUMB_EDIT_LINE_HEIGHT as f32))
                        .text_color(p.text().to_hsla())
                        .child(display),
                );
            }
            let cell_state = self.state.clone();
            cell = cell.cursor(CursorStyle::IBeam).on_mouse_down(
                MouseButton::Left,
                move |_, window, cx| {
                    let handle = cell_state.read(cx).focus_handle(cx);
                    handle.focus(window, cx);
                    cell_state.update(cx, |s, cx| {
                        let len = s.segments[index].len();
                        s.focus_segment(index, len);
                        cx.notify();
                    });
                    cx.stop_propagation();
                },
            );
            inner = inner.child(cell);
        }

        let outer_state = self.state.clone();
        // QLineEdit 外壳：Button 底、无描边（DTK PE_PanelLineEdit）；焦点在子段且
        // 子段设置了 _d_dtk_noFocusRect，因此整体没有蓝色焦点框（oracle）。
        div()
            .id(self.id.clone())
            .track_focus(&focus)
            .w_full()
            .h(px(h as f32))
            .p(px(inset))
            .rounded(px(radius as f32))
            .bg(p.button().to_hsla())
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                let handle = outer_state.read(cx).focus_handle(cx);
                handle.focus(window, cx);
                outer_state.update(cx, |s, cx| {
                    let len = s.segments[s.focus_index].len();
                    s.cursor = len;
                    cx.notify();
                });
            })
            .on_key_down(window.listener_for(&self.state, Ipv4LineEditState::on_key_down))
            .child(inner)
    }
}

/// 外部按钮聚焦/录制的辅助（DIpv4LineEdit 用）。
pub fn ipv4_focus(
    state: &Entity<Ipv4LineEditState>,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = state.read(cx).focus_handle(cx);
    handle.focus(window, cx);
}

/// 外部命令：设置/清除掩码（gallery 演示开关）。
pub fn set_ipv4_masked(state: &Entity<Ipv4LineEditState>, masked: bool, cx: &mut App) {
    state.update(cx, |s, cx| {
        s.set_masked(masked);
        cx.notify();
    });
}

// ---------------------------------------------------------------------------
// 测试：规格常量 / 标签提交 / 快捷键解析 / IPv4 编辑语义
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crumb_radius_matches_pixel_metric() {
        // PM_FrameRadius：compact 6 / normal 8
        assert_eq!(crumb_radius_for(SizeMode::Compact), 6.0);
        assert_eq!(crumb_radius_for(SizeMode::Normal), 8.0);
        assert_eq!(crumb_frame_margins(), 1.0);
    }

    #[test]
    fn crumb_panel_margin_formula() {
        // frameRadius / 2 + PM_FrameMargins(1) + 2
        assert_eq!(crumb_panel_margin(6.0, 1.0), 6.0);
        assert_eq!(crumb_panel_margin(8.0, 1.0), 7.0);
    }

    #[test]
    fn crumb_intrinsic_size_with_and_without_tag() {
        // fm 高 24；无 tag：w = text + 2r + 2, h = 24 + 2 + 4
        assert_eq!(crumb_intrinsic_size(40.0, 24.0, 8.0, false), (58.0, 30.0));
        // 有 tag：w = text + fmH + r + 2, h = fmH + 2
        assert_eq!(crumb_intrinsic_size(40.0, 24.0, 8.0, true), (74.0, 26.0));
    }

    #[test]
    fn crumb_visual_size_matches_draw_rect() {
        // drawObject：new_rect = rect.adjusted(LeftMargin=4, TopMargin=2, 0, -2)
        // 无 tag：宽 text+2r+2-4、高 fmH+2；带 tag：宽 text+fmH+r+2-4、高 fmH-2。
        assert_eq!(crumb_visual_size(40.0, 24.0, 8.0, false), (54.0, 26.0));
        assert_eq!(crumb_visual_size(40.0, 24.0, 8.0, true), (70.0, 22.0));
    }

    #[test]
    fn crumb_gradient_table_and_wrap() {
        let (first, _) = crumb_gradient(0);
        assert_eq!(first.to_hex(), "#FF7130");
        let (last, last2) = crumb_gradient(CRUMB_GRADIENT_COUNT - 1);
        assert_eq!(last.to_hex(), "#EC2CFF");
        assert_eq!(last2.to_hex(), "#AD007B");
        // 越界回绕
        assert_eq!(crumb_gradient(CRUMB_GRADIENT_COUNT).0.to_hex(), first.to_hex());
    }

    #[test]
    fn crumb_tag_colors_match_qt_global_color() {
        assert_eq!(CrumbTagColor::Red.color().to_hex(), "#FF0000");
        assert_eq!(CrumbTagColor::DarkCyan.color().to_hex(), "#008080");
        assert_eq!(CrumbTagColor::White.color().to_hex(), "#FFFFFF");
        assert_eq!(CrumbTagColor::DarkYellow.name(), "Dark Yellow");
    }

    #[test]
    fn split_crumb_text_simplifies_and_splits() {
        // QString::simplified + splitter，默认 ","
        assert_eq!(split_crumb_text("  工作 , 文档\t, 2024 ", ","), vec![
            "工作",
            "文档",
            "2024"
        ]);
        // 空片段与批内重复丢弃
        assert_eq!(split_crumb_text("a,,a, b", ","), vec!["a", "b"]);
        assert!(split_crumb_text("   ", ",").is_empty());
    }

    #[test]
    fn split_crumb_text_custom_splitter() {
        assert_eq!(split_crumb_text("one/two/three", "/"), vec!["one", "two", "three"]);
        // 空 splitter = 整段一个标签
        assert_eq!(split_crumb_text("a,b", ""), vec!["a,b"]);
    }

    #[test]
    fn append_crumbs_dedupes_and_cycles_gradients() {
        let mut crumbs = vec![Crumb::new("a", 0)];
        let mut next = 1;
        let added = append_crumbs(&mut crumbs, "a, b, c", ",", &mut next);
        assert_eq!(added, vec!["b", "c"]);
        assert_eq!(crumbs.len(), 3);
        assert_eq!(crumbs[1].gradient, 1);
        assert_eq!(crumbs[2].gradient, 2);
        assert_eq!(next, 3);
    }

    #[test]
    fn remove_crumb_at_bounds() {
        let mut crumbs = vec![Crumb::new("a", 0), Crumb::new("b", 1)];
        assert_eq!(remove_crumb_at(&mut crumbs, 1).map(|c| c.text), Some("b".into()));
        assert!(remove_crumb_at(&mut crumbs, 9).is_none());
        assert_eq!(crumbs.len(), 1);
    }

    #[test]
    fn crumb_state_commit_and_backspace() {
        // 提交缓冲 → 标签；缓冲清空；退格空缓冲删标签
        let mut st = CrumbEditState {
            crumbs: Vec::new(),
            buffer: " tag1, tag2 ".into(),
            selected: None,
            splitter: ",".into(),
            read_only: false,
            radius: None,
            next_gradient: 0,
            placeholder: None,
            focus_handle: None,
            _blur_subscription: None,
        };
        assert_eq!(st.commit(), 2);
        assert_eq!(st.crumbs().len(), 2);
        assert!(st.buffer().is_empty());
        assert!(st.backspace());
        assert_eq!(st.crumbs().len(), 1);
        assert!(st.buffer().is_empty());
    }

    #[test]
    fn crumb_state_append_rejects_duplicates() {
        let mut st = CrumbEditState {
            crumbs: vec![Crumb::new("x", 0)],
            buffer: String::new(),
            selected: None,
            splitter: ",".into(),
            read_only: false,
            radius: None,
            next_gradient: 1,
            placeholder: None,
            focus_handle: None,
            _blur_subscription: None,
        };
        assert!(!st.append_crumb("x"));
        assert!(st.append_crumb("  y  "));
        assert!(st.contain_crumb("y"));
        assert_eq!(st.crumb("y").map(|c| c.text.as_str()), Some("y"));
    }

    #[test]
    fn crumb_state_edit_and_select() {
        let mut st = CrumbEditState {
            crumbs: vec![Crumb::new("a", 0), Crumb::new("b", 1), Crumb::new("c", 2)],
            buffer: String::new(),
            selected: None,
            splitter: ",".into(),
            read_only: false,
            radius: None,
            next_gradient: 3,
            placeholder: None,
            focus_handle: None,
            _blur_subscription: None,
        };
        // 双击编辑 → 标签移入缓冲
        assert!(st.edit_crumb(1));
        assert_eq!(st.buffer(), "b");
        assert_eq!(st.crumbs().len(), 2);
        // 选中循环：None → 0 → 1 → 0（n=2）
        st.select_step(true);
        assert_eq!(st.selected(), Some(0));
        st.select_step(true);
        assert_eq!(st.selected(), Some(1));
        st.select_step(true);
        assert_eq!(st.selected(), Some(0));
        st.select_step(false);
        assert_eq!(st.selected(), Some(1));
    }

    #[test]
    fn key_label_metrics_and_colors() {
        assert_eq!(key_label_min_height_for(SizeMode::Compact), 18.0);
        assert_eq!(key_label_min_height_for(SizeMode::Normal), 24.0);
        // 实际高 = max(最小高, 行高 24 + 2 边框) → 两模式都是 26
        assert_eq!(key_label_height_for(SizeMode::Compact), 26.0);
        assert_eq!(key_label_height_for(SizeMode::Normal), 26.0);
        let light = key_label_background(false, true, DtkColor::from_hex("#f8f8f8").unwrap());
        assert_eq!(light.to_hex(), "#FFFFFF");
        let dark_active = key_label_background(true, true, DtkColor::from_hex("#252525").unwrap());
        assert_eq!(dark_active.to_hex(), "#6D6D6D");
        // 失活 → 与 Window 60% 混合，亮度介于两者之间
        let dark_inactive =
            key_label_background(true, false, DtkColor::from_hex("#252525").unwrap());
        assert!(dark_inactive.luminance() < dark_active.luminance());
        assert_eq!(key_label_shadow().to_rgba().a, 20.0 / 255.0);
    }

    #[test]
    fn key_writing_replacement_table() {
        // DKeySequenceEditPrivate::copywritingList
        assert_eq!(replace_writing("PgUp"), "PageUp");
        assert_eq!(replace_writing("PgDown"), "PageDown");
        assert_eq!(replace_writing("Return"), "Enter");
        assert_eq!(replace_writing("Meta"), "Super");
        assert_eq!(replace_writing("Ctrl"), "Ctrl");
    }

    #[test]
    fn key_sequence_parse_limits() {
        assert_eq!(parse_key_sequence("Ctrl+Shift+S"), Some(vec![
            "Ctrl".into(),
            "Shift".into(),
            "S".into()
        ]));
        // Meta → Super
        assert_eq!(parse_key_sequence("Meta+A"), Some(vec!["Super".into(), "A".into()]));
        // 加号键：Ctrl++ → ["Ctrl", "+"]
        assert_eq!(parse_key_sequence("Ctrl++"), Some(vec!["Ctrl".into(), "+".into()]));
        // 空 / 超过 4 键拒绝
        assert_eq!(parse_key_sequence(""), None);
        assert_eq!(parse_key_sequence("Ctrl+Alt+Shift+Super+A"), None);
    }

    #[test]
    fn key_sequence_parts_modifier_order_and_shift_char() {
        // 顺序 Super(Meta), Ctrl, Alt, Shift；字母大写
        assert_eq!(key_sequence_parts(true, true, true, false, "s", Some("S")), Some(vec![
            "Ctrl".into(),
            "Alt".into(),
            "Shift".into(),
            "S".into()
        ]));
        assert_eq!(key_sequence_parts(true, false, false, true, "a", Some("A")), Some(vec![
            "Super".into(),
            "Ctrl".into(),
            "A".into()
        ]));
        // Shift + 数字 → 结果字符
        assert_eq!(key_sequence_parts(false, false, true, false, "1", Some("!")), Some(vec![
            "Shift".into(),
            "!".into()
        ]));
        // 功能键
        assert_eq!(key_sequence_parts(false, false, false, false, "f1", None), Some(vec![
            "F1".into()
        ]));
    }

    #[test]
    fn qt_key_names_cover_common_keys() {
        assert_eq!(qt_key_name("escape").as_deref(), Some("Esc"));
        assert_eq!(qt_key_name("return").as_deref(), Some("Enter"));
        assert_eq!(qt_key_name("pageup").as_deref(), Some("PageUp"));
        assert_eq!(qt_key_name("delete").as_deref(), Some("Del"));
        assert_eq!(qt_key_name("left").as_deref(), Some("Left"));
        assert_eq!(qt_key_name("space").as_deref(), Some("Space"));
        assert_eq!(qt_key_name("f12").as_deref(), Some("F12"));
        assert_eq!(qt_key_name("unknown-key"), None);
    }

    #[test]
    fn key_sequence_text_joins_parts() {
        let parts = vec!["Ctrl".to_string(), "Shift".to_string(), "A".to_string()];
        assert_eq!(key_sequence_text(&parts), "Ctrl+Shift+A");
    }

    #[test]
    fn ipv4_segment_validation() {
        for ok in ["", "0", "9", "10", "99", "199", "249", "255", "099"] {
            assert!(ipv4_segment_is_valid(ok), "{ok} 应合法");
        }
        for bad in ["256", "999", "1a", "-1", "1234"] {
            assert!(!ipv4_segment_is_valid(bad), "{bad} 应非法");
        }
    }

    #[test]
    fn ipv4_text_join_and_empty() {
        let mut segs: [String; 4] = Default::default();
        assert_eq!(ipv4_text(&segs), "");
        segs[0] = "192".into();
        segs[1] = "168".into();
        segs[2] = "1".into();
        segs[3] = "10".into();
        assert_eq!(ipv4_text(&segs), "192.168.1.10");
        // Qt 不解吗空段：保留中间的空段（"192..1.10"）
        segs[1].clear();
        assert_eq!(ipv4_text(&segs), "192..1.10");
    }

    #[test]
    fn ipv4_from_text_accepts_partial_and_rejects_invalid() {
        assert_eq!(ipv4_from_text(""), Some(Default::default()));
        let parts = ipv4_from_text("192.168.1.10").unwrap();
        assert_eq!(parts, ["192", "168", "1", "10"].map(String::from));
        // 末尾句点：只取前四段
        let parts = ipv4_from_text("1.2.3.4.").unwrap();
        assert_eq!(parts, ["1", "2", "3", "4"].map(String::from));
        // 部分输入
        let parts = ipv4_from_text("10.0").unwrap();
        assert_eq!(parts, ["10", "0", "", ""].map(String::from));
        assert!(ipv4_from_text("256.1.1.1").is_none());
        assert!(ipv4_from_text("1.2.3.4.5").is_none());
    }

    #[test]
    fn ipv4_global_cursor_mapping() {
        let mut st = test_ipv4("192.168.1.10");
        // 初始 focus 第一段末尾
        assert_eq!(st.global_cursor(), 3);
        // 右移越过句点 → 第二段开头
        assert!(st.move_right());
        assert_eq!((st.focus_index(), st.cursor()), (1, 0));
        // 继续右移 → 第二段 1
        assert!(st.move_right());
        assert_eq!((st.focus_index(), st.cursor()), (1, 1));
        // 左移回第一段末尾
        assert!(st.move_left());
        assert!(st.move_left());
        assert_eq!((st.focus_index(), st.cursor()), (0, 3));
        // 全局定位到第三段内部（192.+168.+1.1）
        st.set_global_cursor(9);
        assert_eq!((st.focus_index(), st.cursor()), (2, 1));
        assert_eq!(st.global_cursor(), 9);
    }

    #[test]
    fn ipv4_digit_overflow_jumps_to_next_segment() {
        let mut st = test_ipv4("25..0.1");
        st.set_global_cursor(2);
        assert_eq!(st.cursor(), 2);
        // "25" + "5" = 255 合法
        assert!(st.insert_digit('5'));
        assert_eq!(st.segments()[0], "255");
        // "255" + "1" 越界 → 跳到第二空段
        assert!(st.insert_digit('1'));
        assert_eq!(st.focus_index(), 1);
        assert_eq!(st.segments()[1], "1");
    }

    #[test]
    fn ipv4_backspace_moves_then_deletes() {
        let mut st = test_ipv4("192.1.1.1");
        st.set_global_cursor(3); // 第一段末尾
        assert!(st.backspace());
        assert_eq!(st.segments()[0], "19");
        // 第二段段首退格 → 光标移到上一段末尾（不删除）
        st.focus_segment(1, 0);
        assert!(st.backspace());
        assert_eq!((st.focus_index(), st.cursor(), st.segments()[0].as_str()), (0, 2, "19"));
        // 第一段段首退格 → 无操作
        st.set_global_cursor(0);
        assert!(!st.backspace());
    }

    #[test]
    fn ipv4_focus_next_and_read_only() {
        let mut st = test_ipv4("1.2.3.4");
        assert!(st.focus_next());
        assert_eq!((st.focus_index(), st.cursor()), (1, 0));
        st.focus_segment(3, 1);
        assert!(!st.focus_next());
        st.set_read_only(true);
        assert!(!st.insert_digit('5'));
        assert!(!st.backspace());
        assert_eq!(st.segments()[3], "4");
    }

    #[test]
    fn ipv4_masked_and_set_text() {
        assert_eq!(ipv4_masked_text("192.168.1.10"), "••••••••••••");
        let mut st = test_ipv4("1.2.3.4");
        assert!(!st.set_text("999.1.1.1"));
        assert_eq!(st.text(), "1.2.3.4");
        assert!(st.set_text("10.0.0.255"));
        assert_eq!(st.text(), "10.0.0.255");
        assert!(st.has_acceptable_input());
    }

    fn test_ipv4(text: &str) -> Ipv4LineEditState {
        let segments = ipv4_from_text(text).expect("测试 IP 合法");
        let cursor = segments[0].len();
        Ipv4LineEditState {
            segments,
            focus_index: 0,
            cursor,
            read_only: false,
            masked: false,
            focus_handle: None,
        }
    }
}
