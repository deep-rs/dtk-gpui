//! DTK 表盘 Dial（T2/A2）——FluentUI3Style `drawFluentDial` 的 GPUI 移植。
//!
//! 真值来源（FluentUIStyle master @ 616cb092，只读克隆
//! `~/.cache/FluentUIStyle-investigate`，Qt 角度系：0°=3 点钟、逆时针为正）：
//! - 几何与三样式：fluentui3style.cpp `drawFluentDial` ≈L9516——r=min(w,h)/2、
//!   旋钮 0.6r、轨道 0.85r、手柄位轨道×0.62、手柄外半径 max(10, 0.16r)；
//!   非环形 start=240°/span=−300°（底部 60° 缺口）、环形 270°/−360°；
//!   Dots 11 点（段数 10、点半径 3，命中点 +0.5 实心 accent）；Ring 轨道 4px
//!   + 同弧 glow 8px（accent α60）叠 4px accent；Thumb 全环 3px accent。
//! - 手柄内圆半径动效：`sliderInnerRadius` ≈L677——按下 0.40 / 悬停 0.70 /
//!   静止 0.55（禁用恒 0.55），QNumberStyleAnimation 180ms 且存当前值续播
//!   （语义 ≈ spring 重定向，此处按 motion 契约落 [`crate::motion::spring_standard`]，
//!   reduce_motion 由 gpui 动画层落终态）；手柄阴影 sliderShadowBorderWidth=3
//!   （L101）、径向渐变 α28（浅）/44（深）——GPUI 路径层无径向渐变，简化为
//!   整盘半透明阴影圆 + 手柄本体覆盖（观感近似，见 [`DIAL_HANDLE_SHADOW_WIDTH`]）。
//! - 悬停/按下判定：eventFilter ≈L9359——任意按下即 `_q_dial_pressed`，手柄
//!   矩形命中 → `_q_dial_thumb_hovered`，按住锁定 hover（draw 侧被
//!   `State_MouseOver` 覆写成整控件 hover，属上游笔误；此处按 eventFilter 的
//!   手柄命中语义实现，小表盘观感一致）。
//! - 交互值映射（Qt 5.15 `qdial.cpp` 本地源码核对）：`initStyleOption` 的
//!   `upsideDown = !invertedAppearance` → 正常表盘恒 true，即**值增顺时针**、
//!   min 在左下 240°、max 在右下 −60°（无最大值反转）；`valueFromPoint` 角度
//!   归一到 [−90°,270°)、t=(240°−a)/300°（环形 (270°−a)/360°）后 **clamp 到
//!   端点**（底部缺口区按压取近端，正下方恒 max）；滚轮 delta>0 → 值增
//!   （`scrollByDelta`）；键盘 Left/Down −step、Right/Up +step、PageUp/Down
//!   ±10step、Home/End 端点（QAbstractSlider）。差异：Qt 有鼠标抓取（拖出窗
//!   仍跟踪），GPUI 监听仅在控件边界内派发——拖出后停更、松开由
//!   `on_mouse_up_out` 收尾（comet 同款）；滚轮按事件符号 ±1 步（Qt 按
//!   delta/120 累计小数步，观感近似）。
//! - DTK 主题映射（视觉口径=theme::Palette，非 WinUI3 原色）：accent=
//!   Highlight（禁用整组取 Disabled）、轨道底/非命中点=frame_border α60/255
//!   （Fluent borderPenControlAlt α60 同构）、旋钮/手柄底=base、描边=
//!   frame_border、指示线与中心值文本=window_text、glow=Highlight α60/255。
//!   中心值文本默认整数（`QString::number(int)` 同构），字号 13 为近似。

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnimationExt as _, App, BorderStyle, Bounds, Corners, Edges, ElementId, LineCap, LineJoin,
    PathBuilder, PathStyle, Pixels, RenderOnce, ScrollDelta, SharedString, SpringAnimation,
    StrokeOptions, Window, canvas, div, hsla, point, px, quad, size,
};

use theme::ActiveDtkTheme as _;
use theme::color::DtkColor;
use theme::palette::{ColorGroup, DRole, Role};

use crate::a11y::{self, A11yExt as _};
use crate::motion::spring_standard;

// ---------------------------------------------------------------------------
// 常量与几何真值（纯函数，单测锚点）
// ---------------------------------------------------------------------------

/// 默认边长（QDial sizeHint≈100；陈列基准取 100×100）。
pub const DIAL_DEFAULT_SIZE: f64 = 100.0;

/// 手柄内圆系数（静止）——`sliderInnerRadius` 默认分支。
pub const DIAL_THUMB_INNER_REST: f64 = 0.55;
/// 手柄内圆系数（悬停）。
pub const DIAL_THUMB_INNER_HOVER: f64 = 0.70;
/// 手柄内圆系数（按下，悬停被锁定）。
pub const DIAL_THUMB_INNER_PRESSED: f64 = 0.40;

/// Dots 样式段数（11 个点，i=0..=10）。
pub const DIAL_DOTS_SEGMENTS: usize = 10;
/// Dots 非命中点半径。
pub const DIAL_DOT_RADIUS: f64 = 3.0;
/// 手柄阴影带宽（Fluent `sliderShadowBorderWidth`=3；阴影 = 手柄半径+1 之外
/// 再扩 3px 径向渐隐，此处取整盘 α 圆近似）。
pub const DIAL_HANDLE_SHADOW_WIDTH: f64 = 3.0;
/// 中心值文本字号近似（Fluent 用 style 默认字体 ≈9pt@96dpi）。
pub const DIAL_VALUE_FONT_SIZE: f32 = 13.0;

/// 表盘半径 r = min(w,h)/2。
pub fn dial_radius(width: f64, height: f64) -> f64 {
    width.min(height) / 2.0
}

/// 中心旋钮半径 0.6r（Dots/Ring 样式的实心圆）。
pub fn dial_knob_radius(r: f64) -> f64 {
    r * 0.6
}

/// 轨道半径 0.85r。
pub fn dial_track_radius(r: f64) -> f64 {
    r * 0.85
}

/// 手柄轨道半径 = 轨道×0.62（Thumb 样式手柄中心到圆心）。
pub fn dial_thumb_track_radius(r: f64) -> f64 {
    dial_track_radius(r) * 0.62
}

/// 手柄外半径 max(10, 0.16r)。
pub fn dial_thumb_outer_radius(r: f64) -> f64 {
    (r * 0.16).max(10.0)
}

/// 起始角：非环形 240°、环形 270°（Qt 角度系）。
pub fn dial_start_angle(wrapping: bool) -> f64 {
    if wrapping { 270.0 } else { 240.0 }
}

/// 扫掠角：非环形 −300°（底部 60° 缺口）、环形 −360°（负=顺时针）。
pub fn dial_span_angle(wrapping: bool) -> f64 {
    if wrapping { -360.0 } else { -300.0 }
}

/// 值→角度（QDial 正常方向：值增顺时针；min 在 start 角）。
///
/// max<=min 时退化为 start 角（`drawFluentDial` 同款）。
pub fn dial_angle_for_value(value: f64, min: f64, max: f64, wrapping: bool) -> f64 {
    if max <= min {
        return dial_start_angle(wrapping);
    }
    let t = (value.clamp(min, max) - min) / (max - min);
    dial_start_angle(wrapping) + dial_span_angle(wrapping) * t
}

/// 点→值（`QDialPrivate::valueFromPoint`：角度归一到 [−90°,270°)、
/// t=(240°−a)/300°（环形 (270°−a)/360°）、**clamp 端点**；圆心按 a=0 回退）。
pub fn dial_value_at_point(
    x: f64,
    y: f64,
    cx: f64,
    cy: f64,
    min: f64,
    max: f64,
    wrapping: bool,
) -> f64 {
    let dx = x - cx;
    let dy = cy - y; // 屏幕系 y 翻转为数学系
    let mut a = if dx == 0.0 && dy == 0.0 {
        0.0
    } else {
        dy.atan2(dx).to_degrees()
    };
    if a < -90.0 {
        a += 360.0;
    }
    let t = (dial_start_angle(wrapping) - a) / -dial_span_angle(wrapping);
    dial_clamp_value(min + t * (max - min), min, max)
}

/// 值域钳制（QAbstractSliderPrivate::bound；退化域取 min）。
pub fn dial_clamp_value(value: f64, min: f64, max: f64) -> f64 {
    if max <= min {
        return min;
    }
    value.clamp(min, max)
}

/// 极坐标点（数学角度→画布坐标；屏幕 y 向下需翻转）。
pub fn dial_polar(cx: f64, cy: f64, radius: f64, angle_deg: f64) -> (f64, f64) {
    let rad = angle_deg.to_radians();
    (cx + radius * rad.cos(), cy - radius * rad.sin())
}

/// 手柄内圆系数（按下 > 悬停 > 静止；`sliderInnerRadius` 启用分支）。
pub fn dial_thumb_inner_factor(pressed: bool, hovered: bool) -> f64 {
    if pressed {
        DIAL_THUMB_INNER_PRESSED
    } else if hovered {
        DIAL_THUMB_INNER_HOVER
    } else {
        DIAL_THUMB_INNER_REST
    }
}

/// Dots 样式：第 i 点角度（随 wrapping 同步起止角）。
pub fn dial_dot_angle(i: usize, wrapping: bool) -> f64 {
    let n = DIAL_DOTS_SEGMENTS as f64;
    dial_start_angle(wrapping) + dial_span_angle(wrapping) * i as f64 / n
}

/// Dots 样式：第 i 点是否命中（`drawFluentDial`：span<0 且正常方向 →
/// 点角 ≥ 当前值角）。
pub fn dial_dot_active(i: usize, current_angle: f64, wrapping: bool) -> bool {
    dial_dot_angle(i, wrapping) >= current_angle
}

/// 手柄阴影半径 = 手柄半径+1 + 阴影带宽。
pub fn dial_shadow_radius(outer_radius: f64) -> f64 {
    outer_radius + 1.0 + DIAL_HANDLE_SHADOW_WIDTH
}

/// 中心值文本默认格式（`QString::number(int)` 同构：四舍五入取整）。
pub fn dial_format_value_default(value: f64) -> String {
    format!("{}", value.round() as i64)
}

// ---------------------------------------------------------------------------
// 状态
// ---------------------------------------------------------------------------

/// 表盘交互态（调用方以 `cx.new` 持有；值域等配置在 [`Dial`] 上）。
pub struct DialState {
    /// 当前值。
    pub value: f64,
    /// 按下拖拽中（`_q_dial_pressed`）。
    pub dragging: bool,
    /// 手柄悬停（`_q_dial_thumb_hovered`，手柄矩形命中）。
    pub thumb_hover: bool,
    focus: gpui_kit::FocusHandle,
}

impl DialState {
    /// 创建状态（value=0；值域钳制在 [`Dial`] 渲染/事件侧进行）。
    pub fn new(cx: &mut App) -> Self {
        Self {
            value: 0.0,
            dragging: false,
            thumb_hover: false,
            focus: cx.focus_handle(),
        }
    }

    /// 焦点句柄（键盘交互用）。
    pub fn focus_handle(&self) -> gpui_kit::FocusHandle {
        self.focus.clone()
    }
}

// ---------------------------------------------------------------------------
// 样式与控件
// ---------------------------------------------------------------------------

/// 表盘样式（Fluent `DialStyle`：DialDots=1/DialRing=2/DialThumb=3）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DialStyle {
    /// 点阵轨道（11 点，命中实心 accent）+ 中心旋钮 + 指示线。
    Dots,
    /// 弧线轨道（4px + glow 8px + 4px accent）+ 中心旋钮 + 指示线。
    #[default]
    Ring,
    /// 全环 accent 轨道 + 轨道上的手柄（hover/press 内圆半径动效）。
    Thumb,
}

/// 值变化回调（按下/拖动/滚轮/键盘后触发，参数为钳制后的新值）。
type DialChangeCb = Rc<dyn Fn(f64, &mut Window, &mut App) + 'static>;

/// DTK 表盘 Dial（Fluent 三样式；值增顺时针，min 左下 / max 右下）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct Dial {
    id: ElementId,
    state: gpui_kit::Entity<DialState>,
    size: f64,
    min: f64,
    max: f64,
    wrapping: bool,
    step: f64,
    style: DialStyle,
    disabled: bool,
    draw_value: bool,
    value_format: Option<Rc<dyn Fn(f64) -> String + 'static>>,
    on_change: Option<DialChangeCb>,
}

impl Dial {
    /// 创建表盘（默认 Ring 样式、值域 [0,100]、步长 1）。
    pub fn new(id: impl Into<ElementId>, state: &gpui_kit::Entity<DialState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            size: DIAL_DEFAULT_SIZE,
            min: 0.0,
            max: 100.0,
            wrapping: false,
            step: 1.0,
            style: DialStyle::Ring,
            disabled: false,
            draw_value: true,
            value_format: None,
            on_change: None,
        }
    }

    /// 边长（正方形，逻辑 px）。
    pub fn size(mut self, size: f64) -> Self {
        self.size = size;
        self
    }

    /// 值域。
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// 环形（`QDial::setWrapping`：360° 全环，起终点重合于底部）。
    pub fn wrapping(mut self, wrapping: bool) -> Self {
        self.wrapping = wrapping;
        self
    }

    /// 步长（滚轮/方向键；PageUp/Down 为 10×）。
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// 表盘样式。
    pub fn style(mut self, style: DialStyle) -> Self {
        self.style = style;
        self
    }

    /// 禁用态。
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 是否绘制中心值文本（Fluent `DialDrawValueProperty`，默认 true）。
    pub fn draw_value(mut self, draw_value: bool) -> Self {
        self.draw_value = draw_value;
        self
    }

    /// 自定义值文本格式（默认整数）。
    pub fn value_format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.value_format = Some(Rc::new(f));
        self
    }

    /// 值变化回调。
    pub fn on_change(mut self, cb: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(cb));
        self
    }
}

/// 写值（钳制 + 变更才 notify/回调；Qt tracking 语义）。
fn dial_apply_value(
    state: &gpui_kit::Entity<DialState>,
    value: f64,
    min: f64,
    max: f64,
    on_change: Option<&DialChangeCb>,
    window: &mut Window,
    cx: &mut App,
) {
    let v = dial_clamp_value(value, min, max);
    let changed = state.update(cx, |s, cx| {
        let changed = (s.value - v).abs() > f64::EPSILON;
        if changed {
            s.value = v;
            cx.notify();
        }
        changed
    });
    if changed && let Some(cb) = on_change {
        cb(v, window, cx);
    }
}

/// 手柄矩形命中（eventFilter 语义：手柄中心 ± 外半径）。
pub fn dial_point_in_thumb(
    x: f64,
    y: f64,
    cx: f64,
    cy: f64,
    w: f64,
    h: f64,
    value: f64,
    min: f64,
    max: f64,
    wrapping: bool,
) -> bool {
    let r = dial_radius(w, h);
    if r <= 0.0 {
        return false;
    }
    let angle = dial_angle_for_value(dial_clamp_value(value, min, max), min, max, wrapping);
    let (tx, ty) = dial_polar(cx, cy, dial_thumb_track_radius(r), angle);
    let outer = dial_thumb_outer_radius(r);
    (x - tx).hypot(y - ty) <= outer
}

/// 颜色集（render 期算好，paint 闭包直用）。
#[derive(Clone, Copy)]
struct DialColors {
    /// accent（Highlight；禁用取 Disabled 组）。
    accent: gpui_kit::Hsla,
    /// 轨道底/非命中点（frame_border α60/255）。
    inactive: gpui_kit::Hsla,
    /// glow（Highlight α60/255，Ring 样式）。
    glow: gpui_kit::Hsla,
    /// 旋钮/手柄底（base）。
    fill: gpui_kit::Hsla,
    /// 旋钮/手柄描边（frame_border）。
    stroke: gpui_kit::Hsla,
    /// 指示线与中心值文本（window_text）。
    text: gpui_kit::Hsla,
    /// 手柄阴影（黑 α28/255 浅、44/255 深）。
    shadow: gpui_kit::Hsla,
}

/// 绘制参数（render 期快照；inner 为动画插值后的手柄内圆系数）。
#[derive(Clone, Copy)]
struct DialPaint {
    style: DialStyle,
    wrapping: bool,
    angle: f64,
    colors: DialColors,
}

impl RenderOnce for Dial {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.dtk_palette().clone();
        let dark = cx.dtk_theme().color_type().is_dark();
        let st = self.state.read(cx);
        let (raw_value, dragging, thumb_hover) = (st.value, st.dragging, st.thumb_hover);
        let focus = st.focus_handle();

        let group = if self.disabled {
            ColorGroup::Disabled
        } else {
            ColorGroup::Normal
        };
        let frame_border = p.d(group, DRole::FrameBorder);
        let highlight = p.q(group, Role::Highlight);
        let alpha_of = |c: DtkColor, a: f64| DtkColor { a: c.a * a, ..c };
        let colors = DialColors {
            accent: highlight.to_hsla(),
            inactive: alpha_of(frame_border, 60.0 / 255.0).to_hsla(),
            glow: alpha_of(highlight, 60.0 / 255.0).to_hsla(),
            fill: p.q(group, Role::Base).to_hsla(),
            stroke: frame_border.to_hsla(),
            text: p.q(group, Role::WindowText).to_hsla(),
            shadow: hsla(
                0.0,
                0.0,
                0.0,
                if dark { 44.0 / 255.0 } else { 28.0 / 255.0 },
            ),
        };

        let size = self.size;
        let (min, max, wrapping, step) = (self.min, self.max, self.wrapping, self.step);
        let value = dial_clamp_value(raw_value, min, max);
        let angle = dial_angle_for_value(value, min, max, wrapping);

        // Fluent：按住时锁定 hover（eventFilter `_q_dial_pressed` → 强制 true）。
        let hovered = thumb_hover || dragging;
        let inner_target = if self.disabled {
            DIAL_THUMB_INNER_REST
        } else {
            dial_thumb_inner_factor(dragging, hovered)
        };

        let id = self.id.clone();
        let a11y_id = a11y::id("dial", &id.to_string());
        let bounds_cell = Rc::new(Cell::new(Bounds::default()));

        // 事件闭包共用的状态/配置句柄。
        let state = self.state.clone();
        let on_change = self.on_change.clone();
        let state_down = state.clone();
        let on_change_down = on_change.clone();
        let bounds_down = bounds_cell.clone();
        let state_move = state.clone();
        let on_change_move = on_change.clone();
        let bounds_move = bounds_cell.clone();
        let state_up = state.clone();
        let state_up_out = state.clone();
        let state_hover_end = state.clone();
        let state_wheel = state.clone();
        let on_change_wheel = on_change.clone();
        let state_key = state.clone();
        let on_change_key = on_change.clone();

        let on_down = move |event: &gpui_kit::MouseDownEvent,
                            _window: &mut Window,
                            cx: &mut App| {
            let b = bounds_down.get();
            let (bx, by) = (f64::from(b.origin.x), f64::from(b.origin.y));
            let (w, h) = (f64::from(b.size.width), f64::from(b.size.height));
            if w <= 0.0 || h <= 0.0 {
                return;
            }
            let (x, y) = (
                f64::from(event.position.x) - bx,
                f64::from(event.position.y) - by,
            );
            let (ccx, ccy) = (w / 2.0, h / 2.0);
            let v = dial_value_at_point(x, y, ccx, ccy, min, max, wrapping);
            let value = state_down.read(cx).value;
            let now_hover = dial_point_in_thumb(x, y, ccx, ccy, w, h, value, min, max, wrapping);
            state_down.update(cx, |s, cx| {
                s.dragging = true;
                s.thumb_hover = now_hover;
                cx.notify();
            });
            dial_apply_value(
                &state_down,
                v,
                min,
                max,
                on_change_down.as_ref(),
                _window,
                cx,
            );
        };
        let on_move =
            move |event: &gpui_kit::MouseMoveEvent, _window: &mut Window, cx: &mut App| {
                let b = bounds_move.get();
                let (bx, by) = (f64::from(b.origin.x), f64::from(b.origin.y));
                let (w, h) = (f64::from(b.size.width), f64::from(b.size.height));
                if w <= 0.0 || h <= 0.0 {
                    return;
                }
                let (x, y) = (
                    f64::from(event.position.x) - bx,
                    f64::from(event.position.y) - by,
                );
                let (ccx, ccy) = (w / 2.0, h / 2.0);
                if state_move.read(cx).dragging {
                    let v = dial_value_at_point(x, y, ccx, ccy, min, max, wrapping);
                    dial_apply_value(
                        &state_move,
                        v,
                        min,
                        max,
                        on_change_move.as_ref(),
                        _window,
                        cx,
                    );
                } else {
                    // 悬停命中检测（eventFilter HoverMove 语义）。
                    let value = state_move.read(cx).value;
                    let now = dial_point_in_thumb(x, y, ccx, ccy, w, h, value, min, max, wrapping);
                    state_move.update(cx, |s, cx| {
                        if s.thumb_hover != now {
                            s.thumb_hover = now;
                            cx.notify();
                        }
                    });
                }
            };
        let finish = move |_event: &gpui_kit::MouseUpEvent, _window: &mut Window, cx: &mut App| {
            state_up.update(cx, |s, cx| {
                if s.dragging {
                    s.dragging = false;
                    cx.notify();
                }
            });
        };
        let finish_out =
            move |_event: &gpui_kit::MouseUpEvent, _window: &mut Window, cx: &mut App| {
                state_up_out.update(cx, |s, cx| {
                    if s.dragging {
                        s.dragging = false;
                        cx.notify();
                    }
                });
            };
        let on_hover = move |entered: &bool, _window: &mut Window, cx: &mut App| {
            if *entered {
                return;
            }
            state_hover_end.update(cx, |s, cx| {
                if s.thumb_hover {
                    s.thumb_hover = false;
                    cx.notify();
                }
            });
        };
        let on_wheel = move |event: &gpui_kit::ScrollEvent, _window: &mut Window, cx: &mut App| {
            let dy = match event.delta {
                ScrollDelta::Pixels(pt) => f64::from(pt.y),
                ScrollDelta::Lines(lines) => f64::from(lines.y) * 40.0,
            };
            if dy == 0.0 {
                return;
            }
            // Qt scrollByDelta：delta>0（上滚）→ 值增。
            let v = state_wheel.read(cx).value + if dy > 0.0 { step } else { -step };
            dial_apply_value(
                &state_wheel,
                v,
                min,
                max,
                on_change_wheel.as_ref(),
                _window,
                cx,
            );
        };
        let on_key = move |event: &gpui_kit::KeyDownEvent, _window: &mut Window, cx: &mut App| {
            let key = event.keystroke.key.as_str();
            let v = state_key.read(cx).value;
            let page = step * 10.0;
            let next = match key {
                "left" | "down" => Some(v - step),
                "right" | "up" => Some(v + step),
                "pagedown" => Some(v - page),
                "pageup" => Some(v + page),
                "home" => Some(min),
                "end" => Some(max),
                _ => None,
            };
            if let Some(v) = next {
                dial_apply_value(&state_key, v, min, max, on_change_key.as_ref(), _window, cx);
            }
        };

        // 绘制层：Thumb 样式内圆半径走 spring（可中断重定向；静止不耗帧）。
        let paint = DialPaint {
            style: self.style,
            wrapping,
            angle,
            colors,
        };
        let canvas_layer = match self.style {
            DialStyle::Thumb => {
                let spring_id = ElementId::from((id.clone(), SharedString::from("thumb-inner")));
                div()
                    .absolute()
                    .inset_0()
                    .with_spring(
                        spring_id,
                        SpringAnimation::new(spring_standard())
                            .to(inner_target as f32)
                            .from(inner_target as f32),
                        move |el, animated: f32| {
                            el.child(
                                canvas(
                                    {
                                        let bounds = bounds_cell.clone();
                                        move |b: Bounds<Pixels>, _, _| bounds.set(b)
                                    },
                                    move |bounds, _, window, _| {
                                        paint_dial(window, bounds, &paint, animated as f64);
                                    },
                                )
                                .absolute()
                                .inset_0(),
                            )
                        },
                    )
                    .into_any_element()
            }
            _ => canvas(
                {
                    let bounds = bounds_cell.clone();
                    move |b: Bounds<Pixels>, _, _| bounds.set(b)
                },
                move |bounds, _, window, _| {
                    paint_dial(window, bounds, &paint, DIAL_THUMB_INNER_REST)
                },
            )
            .absolute()
            .inset_0()
            .into_any_element(),
        };

        // 中心值文本（Fluent drawValue：三样式默认都画，覆盖于旋钮/环心上）。
        let value_text = if self.draw_value {
            let fmt = self
                .value_format
                .clone()
                .unwrap_or_else(|| Rc::new(dial_format_value_default));
            Some(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(DIAL_VALUE_FONT_SIZE))
                    .text_color(colors.text)
                    .child(fmt(value)),
            )
        } else {
            None
        };

        let mut root = div()
            .id(id)
            .a11y_role(a11y::Role::Slider)
            .a11y_id(a11y_id)
            .a11y_label(a11y::label(a11y::KEY_SLIDER))
            .aria_numeric_value(value)
            .aria_min_numeric_value(min)
            .aria_max_numeric_value(max)
            .relative()
            .w(px(size as f32))
            .h(px(size as f32))
            .flex_shrink_0();

        root = if self.disabled {
            root.cursor_default()
        } else {
            root.cursor_pointer()
                .track_focus(&focus)
                .on_key_down(on_key)
                .on_mouse_down(gpui_kit::MouseButton::Left, on_down)
                .on_mouse_move(on_move)
                .on_mouse_up(gpui_kit::MouseButton::Left, finish)
                .on_mouse_up_out(gpui_kit::MouseButton::Left, finish_out)
                .on_hover(on_hover)
                .on_scroll(on_wheel)
        };

        root = root.child(canvas_layer);
        if let Some(text) = value_text {
            root = root.child(text);
        }
        root
    }
}

// ---------------------------------------------------------------------------
// 绘制
// ---------------------------------------------------------------------------

fn fill_rect(
    window: &mut Window,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    color: gpui_kit::Hsla,
) {
    if w <= 0.0 || h <= 0.0 || color.a <= 0.001 {
        return;
    }
    window.paint_quad(quad(
        Bounds::new(point(px(x), px(y)), size(px(w), px(h))),
        Corners::all(px(radius.max(0.0))),
        color,
        Edges::all(px(0.0)),
        gpui_kit::Hsla::default(),
        BorderStyle::default(),
    ));
}

/// 实心圆（quad 圆角矩形；小圆比路径填充稳）。
fn fill_circle(window: &mut Window, cx: f32, cy: f32, radius: f32, color: gpui_kit::Hsla) {
    fill_rect(
        window,
        cx - radius,
        cy - radius,
        radius * 2.0,
        radius * 2.0,
        radius,
        color,
    );
}

/// 圆帽描边样式（Fluent 轨道/指示线均 Qt::RoundCap）。
fn stroke_options(width: f32) -> PathStyle {
    PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    })
}

/// 圆弧描边（Qt 语义 start+span；屏幕系顺时针为 sweep=true；>180° 拆段——
/// SVG 弧一段不可跨 ≥180° 歧义区，360° 用两段 180°，comet 同款拆法）。
fn stroke_arc(
    window: &mut Window,
    cx: f64,
    cy: f64,
    radius: f64,
    width: f64,
    color: gpui_kit::Hsla,
    start_deg: f64,
    span_deg: f64,
) {
    if radius <= 0.0 || width <= 0.0 || color.a <= 0.001 || span_deg == 0.0 {
        return;
    }
    let steps = (span_deg.abs() / 180.0).ceil().max(1.0) as usize;
    let seg = span_deg / steps as f64;
    let (x0, y0) = dial_polar(cx, cy, radius, start_deg);
    let mut path = PathBuilder::stroke(px(width as f32)).with_style(stroke_options(width as f32));
    path.move_to(point(px(x0 as f32), px(y0 as f32)));
    for i in 1..=steps {
        let end = start_deg + seg * i as f64;
        let (x, y) = dial_polar(cx, cy, radius, end);
        path.arc_to(
            point(px(radius as f32), px(radius as f32)),
            px(0.),
            false,
            seg < 0.0,
            point(px(x as f32), px(y as f32)),
        );
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// 全圆描边（两段 180°）。
fn stroke_circle(
    window: &mut Window,
    cx: f64,
    cy: f64,
    radius: f64,
    width: f64,
    color: gpui_kit::Hsla,
) {
    stroke_arc(window, cx, cy, radius, width, color, 0.0, 360.0);
}

/// 指示线（Dots/Ring 样式：0.7×knobR 起步、长 0.2×knobR、2px 圆帽）。
fn paint_indicator(
    window: &mut Window,
    cx: f64,
    cy: f64,
    knob_r: f64,
    angle: f64,
    color: gpui_kit::Hsla,
) {
    let start = knob_r * 0.7;
    let len = knob_r * 0.2;
    let (x1, y1) = dial_polar(cx, cy, start, angle);
    let (x2, y2) = dial_polar(cx, cy, start + len, angle);
    let mut path = PathBuilder::stroke(px(2.0)).with_style(stroke_options(2.0));
    path.move_to(point(px(x1 as f32), px(y1 as f32)));
    path.line_to(point(px(x2 as f32), px(y2 as f32)));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// 表盘绘制总入口（三样式分支；坐标为画布绝对坐标）。
fn paint_dial(window: &mut Window, bounds: Bounds<Pixels>, paint: &DialPaint, inner: f64) {
    let ox = f64::from(bounds.origin.x);
    let oy = f64::from(bounds.origin.y);
    let w = f64::from(bounds.size.width);
    let h = f64::from(bounds.size.height);
    let r = dial_radius(w, h);
    if r <= 0.0 {
        return;
    }
    let (cx, cy) = (ox + w / 2.0, oy + h / 2.0);
    let c = paint.colors;
    let wrapping = paint.wrapping;
    let start = dial_start_angle(wrapping);
    let track_span = dial_span_angle(wrapping);

    match paint.style {
        DialStyle::Dots | DialStyle::Ring => {
            let knob_r = dial_knob_radius(r);
            let track_r = dial_track_radius(r);

            // 中心旋钮（ControlAlt→base 填充 + 1px frame_border 描边）。
            fill_circle(window, cx as f32, cy as f32, knob_r as f32, c.fill);
            stroke_circle(window, cx, cy, knob_r, 1.0, c.stroke);

            match paint.style {
                DialStyle::Dots => {
                    // 命中点实心 accent（+0.5）；非命中 1.5px 描边空心。
                    for i in 0..=DIAL_DOTS_SEGMENTS {
                        let angle = dial_dot_angle(i, wrapping);
                        let (dx, dy) = dial_polar(cx, cy, track_r, angle);
                        if dial_dot_active(i, paint.angle, wrapping) {
                            fill_circle(
                                window,
                                dx as f32,
                                dy as f32,
                                (DIAL_DOT_RADIUS + 0.5) as f32,
                                c.accent,
                            );
                        } else {
                            stroke_circle(window, dx, dy, DIAL_DOT_RADIUS, 1.5, c.inactive);
                        }
                    }
                }
                _ => {
                    // Ring：轨道 4px + 同弧 glow 8px（α60）叠 4px accent（圆帽）。
                    stroke_arc(window, cx, cy, track_r, 4.0, c.inactive, start, track_span);
                    stroke_arc(
                        window,
                        cx,
                        cy,
                        track_r,
                        8.0,
                        c.glow,
                        start,
                        paint.angle - start,
                    );
                    stroke_arc(
                        window,
                        cx,
                        cy,
                        track_r,
                        4.0,
                        c.accent,
                        start,
                        paint.angle - start,
                    );
                }
            }
            paint_indicator(window, cx, cy, knob_r, paint.angle, c.text);
        }
        DialStyle::Thumb => {
            let track_r = dial_track_radius(r);
            let thumb_r = dial_thumb_track_radius(r);
            let outer = dial_thumb_outer_radius(r);
            let inner = outer * inner.clamp(0.0, 1.0);

            // accent 全环轨道 3px（禁用已随 Disabled 组换色）。
            stroke_arc(window, cx, cy, track_r, 3.0, c.accent, start, track_span);

            let (tx, ty) = dial_polar(cx, cy, thumb_r, paint.angle);
            // 阴影：径向渐变简化为整盘 α 圆（带宽 3px、α28/44），手柄本体覆盖中心。
            fill_circle(
                window,
                tx as f32,
                ty as f32,
                dial_shadow_radius(outer) as f32,
                c.shadow,
            );
            // 描边环：stroke 色盘到 outer+1、手柄底色盘覆盖到 outer（≈1px 环）。
            fill_circle(window, tx as f32, ty as f32, (outer + 1.0) as f32, c.stroke);
            fill_circle(window, tx as f32, ty as f32, outer as f32, c.fill);
            if inner > 0.0 {
                fill_circle(window, tx as f32, ty as f32, inner as f32, c.accent);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 单测（几何/映射锚点；绘制与交互在 gallery 实机冒烟）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    #[test]
    fn dial_geometry_matches_fluent_ratios() {
        // drawFluentDial：r=50 → knob 30 / track 42.5 / thumb 位 26.35 / 外半径 10（下限）。
        let r = dial_radius(100.0, 100.0);
        assert_eq!(r, 50.0);
        assert_eq!(dial_knob_radius(r), 30.0);
        assert_eq!(dial_track_radius(r), 42.5);
        assert!((dial_thumb_track_radius(r) - 26.35).abs() < 1e-9);
        assert_eq!(dial_thumb_outer_radius(r), 10.0);
        // 大表盘：0.16r 生效。
        assert_eq!(dial_thumb_outer_radius(200.0), 32.0);
        // 矩形取 min。
        assert_eq!(dial_radius(80.0, 120.0), 40.0);
    }

    #[test]
    fn dial_angles_non_wrapping_and_wrapping() {
        // 非环形：240° 起、−300° 扫掠；min→240°、max→−60°、半程→90°。
        assert_eq!(dial_start_angle(false), 240.0);
        assert_eq!(dial_span_angle(false), -300.0);
        assert!((dial_angle_for_value(0.0, 0.0, 100.0, false) - 240.0).abs() < EPS);
        assert!((dial_angle_for_value(100.0, 0.0, 100.0, false) + 60.0).abs() < EPS);
        assert!((dial_angle_for_value(50.0, 0.0, 100.0, false) - 90.0).abs() < EPS);
        // 环形：270° 起、−360°。
        assert_eq!(dial_start_angle(true), 270.0);
        assert_eq!(dial_span_angle(true), -360.0);
        assert!((dial_angle_for_value(50.0, 0.0, 100.0, true) - 90.0).abs() < EPS);
        // max<=min 退化 start。
        assert!((dial_angle_for_value(5.0, 3.0, 3.0, false) - 240.0).abs() < EPS);
    }

    #[test]
    fn dial_polar_flips_screen_y() {
        // 90°（数学上）→ 画布上方（y 更小）。
        let (x, y) = dial_polar(100.0, 100.0, 40.0, 90.0);
        assert!((x - 100.0).abs() < EPS);
        assert!((y - 60.0).abs() < EPS);
        // 0° → 正右。
        let (x, y) = dial_polar(100.0, 100.0, 40.0, 0.0);
        assert!((x - 140.0).abs() < EPS);
        assert!((y - 100.0).abs() < EPS);
    }

    #[test]
    fn dial_value_at_point_maps_and_clamps() {
        // 右上 45°：t=(240−45)/300=0.65。
        let v = dial_value_at_point(1.0, -1.0, 0.0, 0.0, 0.0, 100.0, false);
        assert!((v - 65.0).abs() < 1e-6);
        // 左下 240°（min 端，dy=sin240=−0.866 → y=+0.866）。
        let v = dial_value_at_point(-0.5, 0.866_025_4, 0.0, 0.0, 0.0, 100.0, false);
        assert!(v.abs() < 1e-6);
        // 正下（−90°）：t=(240+90)/300=1.1 → clamp max（Qt 正下方恒 max 端）。
        let v = dial_value_at_point(0.0, 1.0, 0.0, 0.0, 0.0, 100.0, false);
        assert!((v - 100.0).abs() < 1e-6);
        // 底部缺口左半 250°：t<0 → clamp min。
        let v = dial_value_at_point(-0.342_020_1, 0.939_692_6, 0.0, 0.0, 0.0, 100.0, false);
        assert!(v.abs() < 1e-6);
        // 圆心：Qt 回退 a=0 → t=0.8。
        let v = dial_value_at_point(0.0, 0.0, 0.0, 0.0, 0.0, 100.0, false);
        assert!((v - 80.0).abs() < 1e-6);
        // 环形：右（0°）→ t=270/360=0.75。
        let v = dial_value_at_point(1.0, 0.0, 0.0, 0.0, 0.0, 100.0, true);
        assert!((v - 75.0).abs() < 1e-6);
    }

    #[test]
    fn dial_thumb_inner_factor_states() {
        // sliderInnerRadius：按下 0.40 / 悬停 0.70 / 静止 0.55。
        assert_eq!(
            dial_thumb_inner_factor(true, true),
            DIAL_THUMB_INNER_PRESSED
        );
        assert_eq!(dial_thumb_inner_factor(false, true), DIAL_THUMB_INNER_HOVER);
        assert_eq!(dial_thumb_inner_factor(false, false), DIAL_THUMB_INNER_REST);
        assert_eq!(
            dial_thumb_inner_factor(true, false),
            DIAL_THUMB_INNER_PRESSED
        );
    }

    #[test]
    fn dial_dots_active_rule_matches_fluent() {
        // 正常方向（span<0）：点角 ≥ 当前值角为命中。
        // min（240°）：仅 i=0 命中；max（−60°）：全部命中；半程（90°）：i≤5 共 6 点。
        assert!(dial_dot_active(0, 240.0, false));
        assert!(!dial_dot_active(1, 240.0, false));
        for i in 0..=DIAL_DOTS_SEGMENTS {
            assert!(dial_dot_active(i, -60.0, false), "dot {i} at max");
        }
        let mut n = 0;
        for i in 0..=DIAL_DOTS_SEGMENTS {
            if dial_dot_active(i, 90.0, false) {
                n += 1;
            }
        }
        assert_eq!(n, 6);
        // 点角度等差 30°。
        assert!((dial_dot_angle(3, false) - 150.0).abs() < EPS);
    }

    #[test]
    fn dial_shadow_and_format_helpers() {
        // 阴影 = 手柄半径+1+3；默认格式四舍五入取整。
        assert_eq!(dial_shadow_radius(10.0), 14.0);
        assert_eq!(dial_format_value_default(49.6), "50");
        assert_eq!(dial_format_value_default(-0.4), "0");
        assert_eq!(dial_format_value_default(7.0), "7");
    }

    #[test]
    fn dial_clamp_and_geometry_edges() {
        assert_eq!(dial_clamp_value(120.0, 0.0, 100.0), 100.0);
        assert_eq!(dial_clamp_value(-5.0, 0.0, 100.0), 0.0);
        assert_eq!(dial_clamp_value(7.0, 10.0, 10.0), 10.0);
        assert_eq!(dial_clamp_value(7.0, 10.0, 2.0), 10.0);
        // 极小控件不炸。
        assert_eq!(dial_radius(0.0, 0.0), 0.0);
        assert_eq!(dial_thumb_outer_radius(0.0), 10.0);
        // 手柄命中半径退化。
        assert!(!dial_point_in_thumb(
            5.0, 5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 100.0, false
        ));
    }
}
