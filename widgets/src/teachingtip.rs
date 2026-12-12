//! 教学提示 TeachingTip（T23/B7）——ExTeachingTip 的 GPUI 移植（窗口内
//! 非模态引导气泡：目标跟随 + 四向自动换边 + 尾巴锚定 + 轻关闭）。
//!
//! 真值来源（参照克隆 `~/.cache/FluentUIStyle-investigate`）：
//! - `ExWidgets/dialogs/exteachingtip.{h,cpp}`（源码即真值；全自绘
//!   QWidget，fluentui3style.cpp 零覆写，无探针。色值：卡面 =
//!   QPalette::Base、描边 = WINUI3Colors controlStrokeSecondary
//!   （亮黑 α0x29 / 暗白 α0x18）、阴影 = drawPopupShadow 同源四层环带
//!   （复用 [`crate::colorpicker::flyout_shadow_layers`]））。
//! - 常量（匿名 namespace）：Tail 10 / Shadow 16 / SurfaceInset 26 /
//!   Margin 8 / Gap 4 / PreferredWidth 320+2×26=372 / 面板圆角 5 /
//!   最小内容高 70 / 揭示动画 167ms OutCubic 0.01→1.0（快照缩放）。
//! - 定位（updatePlacement）：候选集 [Top, Bottom, Left, Right]
//!   （preferred 非 Auto 时**前置**——角部/Center 变体不在集内则添加在
//!   首，同面积严格 `>` 首见者胜 → 角部 preferred 恒压主方向）；逐候选
//!   钳切向坐标入 bounds、按 ∩bounds 可见面积取最大、完全容纳早停、
//!   终局双钳；主方向偏移 = ±(Gap∓Shadow)（Bottom
//!   `t.bottom+1+Gap−Shadow+margin.bottom`、Top
//!   `t.top−h−Gap+Shadow−margin.top`、Left
//!   `t.left−w−Gap+Shadow−margin.left`、Right
//!   `t.right+1+Gap−Shadow+margin.right`）；切向角部偏移
//!   TopRight/BottomRight `center−w/4`、TopLeft/BottomLeft
//!   `center−3w/4`（纵向对称）+dx/dy；anchor = target 中心 − 层原点
//!   （层坐标）；bounds = 宿主 rect 内缩 Margin=8，宽/高 < 120 放弃
//!   显示；w = min(372, bounds.w)；h = min(bounds.h, 期望高度)。
//! - 无目标（WinUI 语义）：缺省落 bounds 右下角（preferred 各向贴边/
//!   居中），anchor 落对应边中点；尾巴仅 TailVisibility::Visible 才画。
//! - 尾巴（paintEvent）：半宽 8、尖长 Tail−1=9，基边缩进体边内 1px；
//!   锚钳 `body ± min(bw/2, cornerRadius+8=13)`；沿轴方向条件逐字
//!   （Top 需 `anchor.y > body.bottom` 等）；无目标 Center 画 Top 侧。
//! - 内容（构造器）：根边距 SurfaceInset+1=27；QScrollArea（无框、
//!   widgetResizable）→ 内容布局（Qt 缺省边距 9、间距 10）：
//!   [hero][icon 20×20 + 标题 bold + X 32×32（行间距 6）][副标题]
//!   [自定义内容][footer(action + footerClose，间距 8)]；hero Auto/Top
//!   置首、Bottom 置 footer 前；footer 可见性矩阵见
//!   [`teaching_tip_footer_visible`]；X/footerClose 均 emit
//!   closeButtonClick 后 requestClose(CloseButton)、action 只 emit 不
//!   关闭；Esc = LightDismiss（窗口级监听，见差异区）；轻关闭开时
//!   同窗非本层按下 = LightDismiss。
//! - 开启动画：0.01→1.0 缩放，原点 = 面向目标的体边锚点（锚钳 13px；
//!   无目标 = 体中心）；动画期定位变化则中断回实时（schedulePlacement
//!   守卫——本移植定位逐帧重算，动画继续、层原点即动，简化在案）。
//!
//! 差异区（简化在案）：
//! - **QPixmap 快照缩放不复刻**（T19/T20 同口径——快照冻结属性能反模式）：
//!   开启揭示 = **裁剪揭示**——内容钉在层内原位，clip 窗口自揭示原点
//!   w/h/opacity 同步 0.01→1 生长（双嵌套 with_animation 同 id-epoch/
//!   时长/缓动/同帧起播，T16 判例）；内容不随 t 缩放。167ms 内观感等价。
//! - `visibleTargetRect` 的滚动祖先裁剪（∩ancestors）不建模：目标 bounds
//!   由调用方 prepaint 捕获回写（窗口坐标，[`TeachingTipState::set_target`]）；
//!   目标滚出可视区时调用方自行 [`TeachingTipState::clear_target`]。
//! - Esc 任意位置关闭 = `App::intercept_keystrokes`（Qt qApp eventFilter
//!   同位：先于动作/事件解析、焦点无关、stop_propagation 消费；开层即
//!   订、关闭落订。单订阅位——多实例并存时后来者接管先开者的 Esc，
//!   先开者落订后无人接管，简化在案）。
//! - 滚轮轻关闭不建模（gpui 无 wheel-out 钩子；按下轻关闭已覆盖主路径）。
//! - closing(reason, cancel) 取消信号不建模（同步模型无异步窗管关闭
//!   路径；cancel 只在同步信号调用期间有效的约定随之失效）。
//! - QScrollArea 恒留竖滚动条宽（PM_ScrollBarExtent）不复刻：内容宽 =
//!   w−54；超高时 gpui overflow_y_scroll 兜底（wrapped 文本换行高度
//!   与 Qt 差一档滚动条宽——在案）。
//! - isOpenChanged/opened 信号不建模（打开无外部状态变化，需要者读
//!   [`TeachingTipState::is_open`]）；closed(reason) → `on_closed`。
//! - 焦点策略 StrongFocus 不建模：开层不夺焦（参照显式约定），
//!   previousFocus 恢复随之不需要。
//! - 标题/副标题取 QLabel 缺省字体 ≈ 14px 假设（DDE 10.5pt），
//!   标题 QFont::setBold → FontWeight::BOLD。
//! - 尾巴阴影不复刻（box-shadow 挂体轮廓；Qt 为轮廓联合 path 外扩环带，
//!   尾巴 9px 尖端阴影省略——在案）。
//! - 回调同步派发（dial 口径）：仅输入事件/显式 dismiss 路径触发。
//!
//! 命名：Fluent 名去 Ex → [`TeachingTip`]；Placement / TailVisibility /
//! CloseReason / HeroContentPlacement 同名去前缀。

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, Bounds, Context, ElementId, Entity,
    FontWeight, MouseDownEvent, PathBuilder, Pixels, RenderOnce, SharedString, Subscription,
    Window, anchored, canvas, deferred, div, px, point,
};

use theme::ActiveDtkTheme as _;
use theme::color::DtkColor;
use theme::palette::{ColorGroup, Role};

use icons::DtkIcon;

use crate::a11y::{self, A11yExt as _};
use crate::buttons::{BrushRole, BrushState, PushButton, child_id, generated_brush};
use crate::colorpicker::flyout_shadow_layers;
use crate::motion::{ease_out_cubic, effective_ms, ms};

// ---------------------------------------------------------------------------
// 常量与几何真值（纯函数，单测锚点）
// ---------------------------------------------------------------------------

/// 尾巴尖长（Tail）。
pub const TIP_TAIL: f64 = 10.0;
/// 阴影区宽（Shadow）。
pub const TIP_SHADOW: f64 = 16.0;
/// 面板四周预留（SurfaceInset = Shadow + Tail）。
pub const TIP_SURFACE_INSET: f64 = 26.0;
/// 定位时宿主 rect 内缩（Margin）。
pub const TIP_WINDOW_MARGIN: f64 = 8.0;
/// 面板与目标的间隙（Gap）。
pub const TIP_GAP: f64 = 4.0;
/// 缺省面板宽（PreferredWidth = 320 + 2×SurfaceInset）。
pub const TIP_PREFERRED_WIDTH: f64 = 372.0;
/// 面板圆角（cornerRadius）。
pub const TIP_CORNER_RADIUS: f64 = 5.0;
/// 最小内容高（desiredHeight 下限）。
pub const TIP_MIN_CONTENT_HEIGHT: f64 = 70.0;
/// 开启揭示时长（ms；OutCubic）。
pub const TIP_OPEN_ANIMATION_MS: u64 = 167;
/// 揭示原点/尾巴锚的内缩（qMin(bw/2, cornerRadius + 8)）。
pub const TIP_ANCHOR_INSET: f64 = 13.0;
/// 尾巴半宽。
pub const TIP_TAIL_HALF_WIDTH: f64 = 8.0;
/// bounds 最小边（< 120 放弃显示）。
pub const TIP_MIN_BOUNDS: f64 = 120.0;
/// 弹层优先级（menu/colorpicker 同层）。
const TIP_POPUP_PRIORITY: usize = 100;

/// 放置方位（ExTeachingTip::Placement）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TeachingTipPlacement {
    /// 自动：候选 [Top, Bottom, Left, Right] 按可见面积取最大。
    #[default]
    Auto,
    Top,
    Bottom,
    Left,
    Right,
    /// 主方向 Top + 切向偏 `center−w/4`。
    TopRight,
    /// 主方向 Top + 切向偏 `center−3w/4`。
    TopLeft,
    BottomRight,
    BottomLeft,
    /// 主方向 Left + 切向偏 `center−3h/4`。
    LeftTop,
    /// 主方向 Left + 切向偏 `center−h/4`。
    LeftBottom,
    RightTop,
    RightBottom,
    /// 仅无目标分支使用（居中）。
    Center,
}

/// 尾巴可见性（ExTeachingTip::TailVisibility）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TeachingTipTailVisibility {
    /// 有目标时显示、无目标时隐藏。
    #[default]
    Auto,
    /// 恒显示（无目标也画）。
    Visible,
    /// 恒隐藏。
    Collapsed,
}

/// 关闭原因（ExTeachingTip::CloseReason）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeachingTipCloseReason {
    /// X / footer 关闭钮。
    CloseButton,
    /// 轻关闭（外点 / Esc）。
    LightDismiss,
    /// 程序化 dismiss。
    Programmatic,
}

/// hero 内容位置（ExTeachingTip::HeroContentPlacement）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TeachingTipHeroPlacement {
    /// 置内容首（Auto == Top）。
    #[default]
    Auto,
    Top,
    /// 置 footer 前。
    Bottom,
}

/// 定位边距（QMargins 语义；dx = left−right、dy = top−bottom）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TeachingTipMargins {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl TeachingTipMargins {
    pub const fn uniform(v: f64) -> Self {
        Self { left: v, top: v, right: v, bottom: v }
    }
}

/// f64 域定位矩形（QRect 语义近似；浮点连续数学用）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TeachingTipRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl TeachingTipRect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn from_bounds(b: Bounds<Pixels>) -> Self {
        Self {
            x: f64::from(b.origin.x),
            y: f64::from(b.origin.y),
            w: f64::from(b.size.width),
            h: f64::from(b.size.height),
        }
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// QRect::isEmpty（宽或高 ≤ 0）。
    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    pub fn center(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// 四周内缩（QRect::adjusted 对称形式；负结果钳 0）。
    pub fn inset(&self, v: f64) -> Self {
        Self::new(
            self.x + v,
            self.y + v,
            (self.w - 2.0 * v).max(0.0),
            (self.h - 2.0 * v).max(0.0),
        )
    }

    /// ∩ 面积（不相交为 0）。
    pub fn intersect_area(&self, other: &TeachingTipRect) -> f64 {
        let w = self.right().min(other.right()) - self.x.max(other.x);
        let h = self.bottom().min(other.bottom()) - self.y.max(other.y);
        if w <= 0.0 || h <= 0.0 {
            0.0
        } else {
            w * h
        }
    }

    /// self 完全包含 other。
    pub fn contains(&self, other: &TeachingTipRect) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.right() <= self.right()
            && other.bottom() <= self.bottom()
    }

    /// qBound(min, val, max) = max(min, min(max, val))（min>max 时取 min，
    /// 同 Qt 宏；Rust f64::clamp 会 panic，故不复用）。
    fn qbound(min: f64, val: f64, max: f64) -> f64 {
        val.max(min).min(max)
    }

    /// 切向钳制：水平方位钳 y、其余钳 x（updatePlacement 逐式）。
    fn clamp_tangential(&mut self, side: TeachingTipPlacement, bounds: &TeachingTipRect) {
        let horizontal = matches!(side, TeachingTipPlacement::Left | TeachingTipPlacement::Right);
        if horizontal {
            self.y = Self::qbound(bounds.y, self.y, bounds.bottom() - self.h + 1.0);
        } else {
            self.x = Self::qbound(bounds.x, self.x, bounds.right() - self.w + 1.0);
        }
    }

    /// 终局双钳（updatePlacement 收尾）。
    fn clamp_into(&mut self, bounds: &TeachingTipRect) {
        self.x = Self::qbound(bounds.x, self.x, bounds.right() - self.w + 1.0);
        self.y = Self::qbound(bounds.y, self.y, bounds.bottom() - self.h + 1.0);
    }
}

// ---------------------------------------------------------------------------
// 定位算法（updatePlacement 逐式直译）
// ---------------------------------------------------------------------------

/// 对齐方式只影响切向偏移，定位与尾巴共用同一主方向（placementSide）。
pub fn teaching_tip_placement_side(placement: TeachingTipPlacement) -> TeachingTipPlacement {
    use TeachingTipPlacement as P;
    match placement {
        P::Auto | P::TopLeft | P::TopRight => P::Top,
        P::BottomLeft | P::BottomRight => P::Bottom,
        P::LeftTop | P::LeftBottom => P::Left,
        P::RightTop | P::RightBottom => P::Right,
        other => other,
    }
}

/// 单个方位的候选 rect（candidate lambda：主方向偏移取 margin 对应侧、
/// 切向中心/角部偏移取 dx/dy）。
pub fn teaching_tip_candidate_rect(
    placement: TeachingTipPlacement,
    target: &TeachingTipRect,
    w: f64,
    h: f64,
    margin: &TeachingTipMargins,
) -> TeachingTipRect {
    use TeachingTipPlacement as P;
    let dx = margin.left - margin.right;
    let dy = margin.top - margin.bottom;
    let (cx, cy) = target.center();
    let mut x = cx - w / 2.0 + dx;
    let mut y = cy - h / 2.0 + dy;
    match teaching_tip_placement_side(placement) {
        P::Bottom => y = target.bottom() + 1.0 + TIP_GAP - TIP_SHADOW + margin.bottom,
        P::Left => x = target.x - w - TIP_GAP + TIP_SHADOW - margin.left,
        P::Right => x = target.right() + 1.0 + TIP_GAP - TIP_SHADOW + margin.right,
        P::Center => {}
        // default（含 Top）
        _ => y = target.y - h - TIP_GAP + TIP_SHADOW - margin.top,
    }
    match placement {
        P::TopRight | P::BottomRight => x = cx - w / 4.0 + dx,
        P::TopLeft | P::BottomLeft => x = cx - 3.0 * w / 4.0 + dx,
        P::LeftTop | P::RightTop => y = cy - 3.0 * h / 4.0 + dy,
        P::LeftBottom | P::RightBottom => y = cy - h / 4.0 + dy,
        _ => {}
    }
    TeachingTipRect::new(x, y, w, h)
}

/// 尾巴三角（base_a, tip, base_b；层坐标）。
pub type TeachingTipTail = ((f64, f64), (f64, f64), (f64, f64));

/// 定位结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TeachingTipPlacementResult {
    /// 层 rect（宿主/窗口坐标）。
    pub rect: TeachingTipRect,
    /// 实际方位（Auto 解析后）。
    pub actual: TeachingTipPlacement,
    /// 锚点（层坐标）：有目标 = target 中心 − 层原点；无目标 = 对应边中点。
    pub anchor: (f64, f64),
}

/// 放置决策（updatePlacement 全量直译；bounds 宽/高 < 120 或目标空 →
/// None = 不显示）。
pub fn teaching_tip_choose_placement(
    preferred: TeachingTipPlacement,
    target: Option<&TeachingTipRect>,
    bounds: &TeachingTipRect,
    w: f64,
    h: f64,
    margin: &TeachingTipMargins,
) -> Option<TeachingTipPlacementResult> {
    use TeachingTipPlacement as P;
    if bounds.w < TIP_MIN_BOUNDS || bounds.h < TIP_MIN_BOUNDS {
        return None;
    }
    if target.is_some_and(|t| t.is_empty()) {
        return None;
    }

    let dx = margin.left - margin.right;
    let dy = margin.top - margin.bottom;

    let Some(target) = target else {
        // 无目标：缺省落 bounds 右下角；preferred 各向贴边/居中。
        let mut x = bounds.right() - w + 1.0 - margin.right;
        let mut y = bounds.bottom() - h + 1.0 - margin.bottom;
        let actual = preferred;
        match preferred {
            P::Top => {
                x = bounds.center().0 - w / 2.0 + dx;
                y = bounds.y + margin.top;
            }
            P::Bottom => {
                x = bounds.center().0 - w / 2.0 + dx;
            }
            P::Left => {
                x = bounds.x + margin.left;
                y = bounds.center().1 - h / 2.0 + dy;
            }
            P::Right => {
                y = bounds.center().1 - h / 2.0 + dy;
            }
            P::TopLeft | P::LeftTop => {
                x = bounds.x + margin.left;
                y = bounds.y + margin.top;
            }
            P::TopRight | P::RightTop => {
                y = bounds.y + margin.top;
            }
            P::BottomLeft | P::LeftBottom => {
                x = bounds.x + margin.left;
            }
            P::Center => {
                x = bounds.center().0 - w / 2.0 + dx;
                y = bounds.center().1 - h / 2.0 + dy;
            }
            _ => {}
        }
        let rect = TeachingTipRect::new(
            TeachingTipRect::qbound(bounds.x, x, bounds.right() - w + 1.0),
            TeachingTipRect::qbound(bounds.y, y, bounds.bottom() - h + 1.0),
            w,
            h,
        );
        let anchor = match teaching_tip_placement_side(actual) {
            P::Bottom => (w / 2.0, 0.0),
            P::Left => (w, h / 2.0),
            P::Right => (0.0, h / 2.0),
            _ => (w / 2.0, h),
        };
        return Some(TeachingTipPlacementResult { rect, actual, anchor });
    };

    let candidate = |placement: P| teaching_tip_candidate_rect(placement, target, w, h, margin);

    // 斜向候选与对应主方向的可见面积相同，不必重复尝试（Auto 时）。
    let mut choices = vec![P::Top, P::Bottom, P::Left, P::Right];
    if preferred != P::Auto {
        choices.retain(|c| *c != preferred);
        choices.insert(0, preferred);
    }

    let mut best = TeachingTipRect::new(0.0, 0.0, w, h);
    let mut best_area = -1.0f64;
    let mut actual = P::Top;
    for placement in choices {
        let mut rect = candidate(placement);
        let side = teaching_tip_placement_side(placement);
        rect.clamp_tangential(side, bounds);
        let area = rect.intersect_area(bounds);
        if area > best_area {
            best = rect;
            best_area = area;
            actual = placement;
        }
        if bounds.contains(&rect) {
            break;
        }
    }
    best.clamp_into(bounds);
    let anchor = (target.center().0 - best.x, target.center().1 - best.y);
    Some(TeachingTipPlacementResult { rect: best, actual, anchor })
}

/// 尾巴三角（base_a, tip, base_b；层坐标）——paintEvent 尾巴段逐式直译
/// （moveTo=基边左、lineTo=尖、lineTo=基边右）。`has_tail` = 非 Collapsed
/// 且（有目标或 Visible）；body < 32 → None；沿轴方向条件不满足 → None
/// （空间不足时不画方向错误的尾巴）。
pub fn teaching_tip_tail_geometry(
    side: TeachingTipPlacement,
    anchor: (f64, f64),
    root: &TeachingTipRect,
    has_tail: bool,
) -> Option<TeachingTipTail> {
    use TeachingTipPlacement as P;
    if !has_tail {
        return None;
    }
    // body 取层局部坐标帧（anchor = target 中心 − 层原点，同为局部；
    // Qt paintEvent 的 rect() 即控件局部 rect）。
    let body = TeachingTipRect::new(
        TIP_SURFACE_INSET,
        TIP_SURFACE_INSET,
        root.w - 2.0 * TIP_SURFACE_INSET,
        root.h - 2.0 * TIP_SURFACE_INSET,
    );
    if body.w < 32.0 || body.h < 32.0 {
        return None;
    }
    let inset_x = (body.w / 2.0).min(TIP_ANCHOR_INSET);
    let inset_y = (body.h / 2.0).min(TIP_ANCHOR_INSET);
    let x = TeachingTipRect::qbound(body.x + inset_x, anchor.0, body.right() - inset_x);
    let y = TeachingTipRect::qbound(body.y + inset_y, anchor.1, body.bottom() - inset_y);
    match side {
        P::Top if anchor.1 > body.bottom() => Some((
            (x - TIP_TAIL_HALF_WIDTH, body.bottom() - 1.0),
            (x, body.bottom() + TIP_TAIL - 1.0),
            (x + TIP_TAIL_HALF_WIDTH, body.bottom() - 1.0),
        )),
        P::Bottom if anchor.1 < body.y => Some((
            (x - TIP_TAIL_HALF_WIDTH, body.y + 1.0),
            (x, body.y - TIP_TAIL + 1.0),
            (x + TIP_TAIL_HALF_WIDTH, body.y + 1.0),
        )),
        P::Left if anchor.0 > body.right() => Some((
            (body.right() - 1.0, y - TIP_TAIL_HALF_WIDTH),
            (body.right() + TIP_TAIL - 1.0, y),
            (body.right() - 1.0, y + TIP_TAIL_HALF_WIDTH),
        )),
        P::Right if anchor.0 < body.x => Some((
            (body.x + 1.0, y - TIP_TAIL_HALF_WIDTH),
            (body.x - TIP_TAIL + 1.0, y),
            (body.x + 1.0, y + TIP_TAIL_HALF_WIDTH),
        )),
        _ => None,
    }
}

/// 开启揭示原点（层坐标）：面向目标的体边锚点（锚钳 13px）；
/// 无目标 = 体中心。
pub fn teaching_tip_reveal_origin(
    side: TeachingTipPlacement,
    anchor: (f64, f64),
    root: &TeachingTipRect,
    has_target: bool,
) -> (f64, f64) {
    use TeachingTipPlacement as P;
    // body 取层局部坐标帧（同 teaching_tip_tail_geometry；无目标 = 体中心）。
    let body = TeachingTipRect::new(
        TIP_SURFACE_INSET,
        TIP_SURFACE_INSET,
        root.w - 2.0 * TIP_SURFACE_INSET,
        root.h - 2.0 * TIP_SURFACE_INSET,
    );
    if !has_target {
        return (body.x + body.w / 2.0, body.y + body.h / 2.0);
    }
    let inset_x = (body.w / 2.0).min(TIP_ANCHOR_INSET);
    let inset_y = (body.h / 2.0).min(TIP_ANCHOR_INSET);
    let ax = TeachingTipRect::qbound(body.x + inset_x, anchor.0, body.right() - inset_x);
    let ay = TeachingTipRect::qbound(body.y + inset_y, anchor.1, body.bottom() - inset_y);
    match side {
        P::Bottom => (ax, body.y),
        P::Left => (body.right(), ay),
        P::Right => (body.x, ay),
        _ => (ax, body.bottom()),
    }
}

/// 期望高度：max(70, 内容高) + 2×(SurfaceInset+1)。
pub fn teaching_tip_desired_height(content_height: f64) -> f64 {
    content_height.max(TIP_MIN_CONTENT_HEIGHT) + 2.0 * (TIP_SURFACE_INSET + 1.0)
}

/// 按钮可见性矩阵（updateButtons）：
/// (header X, footer close, action, footer 整行)。
pub fn teaching_tip_footer_visible(
    action_content: &str,
    footer_close_content: &str,
    light_dismiss: bool,
) -> (bool, bool, bool, bool) {
    let footer_close = !footer_close_content.is_empty() && !light_dismiss;
    let action = !action_content.is_empty();
    let header_close = !light_dismiss && !footer_close;
    (header_close, footer_close, action, action || footer_close)
}

// ---------------------------------------------------------------------------
// 状态实体
// ---------------------------------------------------------------------------

/// 按钮点击回调（window/cx 直通）。
pub type TeachingTipCallback = Rc<dyn Fn(&mut Window, &mut App)>;
/// 关闭回调（携带原因）。
pub type TeachingTipClosedCallback = Rc<dyn Fn(TeachingTipCloseReason, &mut Window, &mut App)>;
/// 内容槽（每帧取元素；Rc 闭包保 Clone——AnyElement 非 Clone）。
pub type TeachingTipContentSlot = Rc<dyn Fn() -> AnyElement>;

/// 教学提示状态（[`TeachingTip`] 层元素读取）。
///
/// 目标 bounds 由调用方对目标元素 prepaint 捕获回写（窗口坐标）；
/// 回调同步派发（dial 口径：仅输入事件/显式 dismiss 路径触发）。
pub struct TeachingTipState {
    pub open: bool,
    pub(crate) epoch: u64,
    /// 目标 rect（窗口坐标；None = 无目标模式）。
    pub(crate) target: Option<Bounds<Pixels>>,
    /// 层自然尺寸（宽, 高）——测量帧回写。
    pub(crate) measured: Option<(f32, f32)>,
    /// 实际方位（渲染期回写，gallery 状态行/冒烟判据用）。
    pub actual_placement: Option<TeachingTipPlacement>,
    pub(crate) title: SharedString,
    pub(crate) subtitle: SharedString,
    pub(crate) action_content: SharedString,
    pub(crate) close_content: SharedString,
    pub(crate) action_accent: bool,
    pub(crate) icon: Option<DtkIcon>,
    pub(crate) tail_visibility: TeachingTipTailVisibility,
    pub(crate) margin: TeachingTipMargins,
    pub(crate) hero_placement: TeachingTipHeroPlacement,
    pub(crate) preferred_placement: TeachingTipPlacement,
    pub(crate) light_dismiss: bool,
    pub(crate) animation_enabled: bool,
    pub(crate) hero: Option<TeachingTipContentSlot>,
    pub(crate) content: Option<TeachingTipContentSlot>,
    pub(crate) on_action_click: Option<TeachingTipCallback>,
    pub(crate) on_close_click: Option<TeachingTipCallback>,
    pub(crate) on_closed: Option<TeachingTipClosedCallback>,
    /// Esc 拦截订阅（开层即订、关闭即落订；单订阅位）。
    pub(crate) _intercept: Option<Subscription>,
}

impl Default for TeachingTipState {
    fn default() -> Self {
        Self::new()
    }
}

impl TeachingTipState {
    /// 参照构造缺省：actionAccent **true**、tail Auto、margin 0、preferred
    /// Auto、轻关闭关、动画开。
    pub fn new() -> Self {
        Self {
            open: false,
            epoch: 0,
            target: None,
            measured: None,
            actual_placement: None,
            title: "".into(),
            subtitle: "".into(),
            action_content: "".into(),
            close_content: "".into(),
            action_accent: true,
            icon: None,
            tail_visibility: TeachingTipTailVisibility::Auto,
            margin: TeachingTipMargins::default(),
            hero_placement: TeachingTipHeroPlacement::Auto,
            preferred_placement: TeachingTipPlacement::Auto,
            light_dismiss: false,
            animation_enabled: true,
            hero: None,
            content: None,
            on_action_click: None,
            on_close_click: None,
            on_closed: None,
            _intercept: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 打开（showAt/setIsOpen(true)）。已开时幂等（Qt setVisible(true)
    /// 不重播 showEvent）。重开时重置测量态与动画代次。
    pub fn show(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            return;
        }
        self.epoch += 1;
        self.measured = None;
        self.actual_placement = None;
        self.open = true;
        // Esc = LightDismiss：应用级按键拦截（Qt qApp eventFilter 同位——
        // 先于动作/事件解析、焦点无关；参照同窗任意位置 Esc 关闭）。
        // 单订阅位：多实例并存时后来者接管（简化在案）。
        let weak = cx.weak_entity();
        self._intercept = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                if let Some(tip) = weak.upgrade() {
                    tip.update(cx, |s, cx| {
                        s.request_close(TeachingTipCloseReason::LightDismiss, window, cx)
                    });
                }
            }
        }));
        cx.notify();
    }

    /// 程序化关闭（dismiss / setVisible(false)）。
    pub fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.request_close(TeachingTipCloseReason::Programmatic, window, cx);
    }

    /// requestClose：开→关 + on_closed 同步派发（取消信号不建模）。
    pub fn request_close(
        &mut self,
        reason: TeachingTipCloseReason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.open {
            return;
        }
        self.open = false;
        self.measured = None;
        self._intercept = None;
        cx.notify();
        if let Some(cb) = self.on_closed.clone() {
            cb(reason, window, cx);
        }
    }

    /// 目标 bounds 回写（prepaint 捕获；开层时通知重定位）。
    pub fn set_target(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        let changed = self.target != Some(bounds);
        self.target = Some(bounds);
        if changed && self.open {
            cx.notify();
        }
    }

    /// 目标置空（滚出可视区等；开层时通知）。
    pub fn clear_target(&mut self, cx: &mut Context<Self>) {
        if self.target.take().is_some() && self.open {
            cx.notify();
        }
    }

    // ---- 程序化配置 setter（渲染自动跟随；开层中改动即重定位）----

    pub fn set_title(&mut self, title: impl Into<SharedString>) {
        self.title = title.into();
    }

    pub fn set_subtitle(&mut self, subtitle: impl Into<SharedString>) {
        self.subtitle = subtitle.into();
    }

    pub fn set_action_content(&mut self, text: impl Into<SharedString>) {
        self.action_content = text.into();
    }

    pub fn set_close_content(&mut self, text: impl Into<SharedString>) {
        self.close_content = text.into();
    }

    pub fn set_action_accent(&mut self, accent: bool) {
        self.action_accent = accent;
    }

    pub fn set_icon(&mut self, icon: Option<DtkIcon>) {
        self.icon = icon;
    }

    pub fn set_tail_visibility(&mut self, v: TeachingTipTailVisibility) {
        self.tail_visibility = v;
    }

    pub fn set_placement_margin(&mut self, margin: TeachingTipMargins) {
        self.margin = margin;
    }

    pub fn set_hero_placement(&mut self, p: TeachingTipHeroPlacement) {
        self.hero_placement = p;
    }

    pub fn set_preferred_placement(&mut self, p: TeachingTipPlacement) {
        self.preferred_placement = p;
    }

    pub fn set_light_dismiss_enabled(&mut self, enabled: bool) {
        self.light_dismiss = enabled;
    }

    pub fn set_animation_enabled(&mut self, enabled: bool) {
        self.animation_enabled = enabled;
    }

    pub fn set_hero(&mut self, slot: Option<TeachingTipContentSlot>) {
        self.hero = slot;
    }

    pub fn set_content(&mut self, slot: Option<TeachingTipContentSlot>) {
        self.content = slot;
    }

    pub fn on_action_click(&mut self, cb: impl Fn(&mut Window, &mut App) + 'static) {
        self.on_action_click = Some(Rc::new(cb));
    }

    pub fn on_close_click(&mut self, cb: impl Fn(&mut Window, &mut App) + 'static) {
        self.on_close_click = Some(Rc::new(cb));
    }

    pub fn on_closed(&mut self, cb: impl Fn(TeachingTipCloseReason, &mut Window, &mut App) + 'static) {
        self.on_closed = Some(Rc::new(cb));
    }
}

// ---------------------------------------------------------------------------
// 层元素
// ---------------------------------------------------------------------------

/// 教学提示层（ExTeachingTip 直译）。挂载在页面任意容器内；开层时经
/// `deferred(anchored)` 以窗口坐标浮出（menu/colorpicker 同机制——
/// deferred 仅延迟绘制，anchored 独立命中链）。
///
/// 目标捕获配方（调用方）：
///
/// ```ignore
/// let tip: Entity<TeachingTipState> = ...;
/// div()
///     .on_children_prepainted({
///         let tip = tip.clone();
///         move |bounds, _window, cx| {
///             if let Some(b) = bounds.first() {
///                 tip.update(cx, |s, cx| s.set_target(*b, cx));
///             }
///         }
///     })
///     .id("demo-target")
///     .child(target_button)
/// ```
#[derive(gpui_kit::IntoElement)]
pub struct TeachingTip {
    id: ElementId,
    state: Entity<TeachingTipState>,
}

impl TeachingTip {
    pub fn new(id: impl Into<ElementId>, state: &Entity<TeachingTipState>) -> Self {
        Self { id: id.into(), state: state.clone() }
    }
}

/// 渲染期快照（层渲染需要的全部配置；避免跨 update 借用）。
struct TipSnapshot {
    title: SharedString,
    subtitle: SharedString,
    action_content: SharedString,
    close_content: SharedString,
    action_accent: bool,
    icon: Option<DtkIcon>,
    tail_visibility: TeachingTipTailVisibility,
    margin: TeachingTipMargins,
    hero_placement: TeachingTipHeroPlacement,
    preferred_placement: TeachingTipPlacement,
    light_dismiss: bool,
    animation_enabled: bool,
    hero: Option<TeachingTipContentSlot>,
    content: Option<TeachingTipContentSlot>,
    on_action_click: Option<TeachingTipCallback>,
    on_close_click: Option<TeachingTipCallback>,
}

impl RenderOnce for TeachingTip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let entity = self.state.clone();
        let (open, epoch, measured, snap, target_bounds) = {
            let st = entity.read(cx);
            (
                st.open,
                st.epoch,
                st.measured,
                TipSnapshot {
                    title: st.title.clone(),
                    subtitle: st.subtitle.clone(),
                    action_content: st.action_content.clone(),
                    close_content: st.close_content.clone(),
                    action_accent: st.action_accent,
                    icon: st.icon.clone(),
                    tail_visibility: st.tail_visibility,
                    margin: st.margin,
                    hero_placement: st.hero_placement,
                    preferred_placement: st.preferred_placement,
                    light_dismiss: st.light_dismiss,
                    animation_enabled: st.animation_enabled,
                    hero: st.hero.clone(),
                    content: st.content.clone(),
                    on_action_click: st.on_action_click.clone(),
                    on_close_click: st.on_close_click.clone(),
                },
                st.target,
            )
        };
        if !open {
            return div().into_any_element();
        }

        // bounds = 宿主（窗口）rect 内缩 Margin=8。
        let vp = window.viewport_size();
        let bounds = TeachingTipRect::new(
            TIP_WINDOW_MARGIN,
            TIP_WINDOW_MARGIN,
            f64::from(vp.width) - 2.0 * TIP_WINDOW_MARGIN,
            f64::from(vp.height) - 2.0 * TIP_WINDOW_MARGIN,
        );
        if bounds.w < TIP_MIN_BOUNDS || bounds.h < TIP_MIN_BOUNDS {
            return div().into_any_element();
        }
        let target = target_bounds.map(TeachingTipRect::from_bounds);
        if target.is_some_and(|t| t.is_empty()) {
            return div().into_any_element();
        }

        let w = TIP_PREFERRED_WIDTH.min(bounds.w);

        // 测量帧：0×0 裁剪容器 + absolute 自然宽内容（menu 同款两阶段）；
        // 量得层自然尺寸后 defer 刷新再进入定位帧。
        if measured.is_none() {
            let entity = entity.clone();
            let entity_cb = entity.clone();
            return div()
                .w(px(0.))
                .h(px(0.))
                .overflow_hidden()
                .on_children_prepainted(move |child_bounds, window, cx| {
                    if let Some(b) = child_bounds.first() {
                        let sw = f32::from(b.size.width);
                        let sh = f32::from(b.size.height);
                        if sw > 0.0 && sh > 0.0 {
                            entity_cb.update(cx, |s, _| {
                                if s.measured.is_none() {
                                    s.measured = Some((sw, sh));
                                }
                            });
                            window.defer(cx, |window, _cx| window.refresh());
                        }
                    }
                })
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .w(px(w as f32))
                        .child(tip_surface(
                            &self.id,
                            epoch,
                            &entity,
                            &snap,
                            w,
                            f64::MAX,
                            false,
                            None,
                            (0.0, 0.0),
                            false,
                            cx,
                        )),
                )
                .into_any_element();
        }

        // 定位帧：h = min(bounds.h, 期望高度)；超高内容内部滚动。
        // 测量帧量得 = body 自然高（内容 + 2×1 内距）。
        let natural = f64::from(measured.unwrap().1);
        let content_h = natural - 2.0;
        let desired = teaching_tip_desired_height(content_h);
        let h = desired.min(bounds.h);
        let scrollable = natural > h + 0.5;

        let Some(placed) = teaching_tip_choose_placement(
            snap.preferred_placement,
            target.as_ref(),
            &bounds,
            w,
            h,
            &snap.margin,
        ) else {
            return div().into_any_element();
        };
        // 实际方位回写（gallery 状态行 / 冒烟判据）。
        entity.update(cx, |s, _| s.actual_placement = Some(placed.actual));

        let has_target = target.is_some();
        // 无目标 Center 尾巴画 Top 侧（paint 逐字）。
        let tail_side = if !has_target && placed.actual == TeachingTipPlacement::Center {
            TeachingTipPlacement::Top
        } else {
            teaching_tip_placement_side(placed.actual)
        };
        let has_tail = snap.tail_visibility != TeachingTipTailVisibility::Collapsed
            && (has_target || snap.tail_visibility == TeachingTipTailVisibility::Visible);
        let tail = teaching_tip_tail_geometry(tail_side, placed.anchor, &placed.rect, has_tail);
        let origin = teaching_tip_reveal_origin(
            teaching_tip_placement_side(placed.actual),
            placed.anchor,
            &placed.rect,
            has_target,
        );

        let surface = tip_surface(
            &self.id,
            epoch,
            &entity,
            &snap,
            placed.rect.w,
            placed.rect.h,
            scrollable,
            tail,
            origin,
            snap.animation_enabled && effective_ms(TIP_OPEN_ANIMATION_MS, cx) > 0,
            cx,
        );

        // 定位帧容器：deferred(anchored) 窗口坐标浮出（TopLeft = 层原点）。
        let layer = div()
            .id(child_id(&self.id, "layer"))
            .relative()
            .w(px(placed.rect.w as f32))
            .h(px(placed.rect.h as f32))
            .a11y_role(a11y::Role::Dialog)
            .a11y_id(a11y::id("teaching_tip", "tip"))
            .when(!snap.title.is_empty(), |d| d.a11y_label(snap.title.clone()))
            .when(!snap.subtitle.is_empty(), |d| d.a11y_description(snap.subtitle.clone()))
            // 轻关闭：同窗非本层按下 = LightDismiss（capture 相位）。
            .when(snap.light_dismiss, |d| {
                let entity = entity.clone();
                d.on_mouse_down_out(move |_: &MouseDownEvent, window, cx| {
                    entity.update(cx, |s, cx| {
                        s.request_close(TeachingTipCloseReason::LightDismiss, window, cx)
                    });
                })
            })
            .child(surface);

        div().child(
            deferred(
                anchored()
                    .position(point(
                        px(placed.rect.x as f32),
                        px(placed.rect.y as f32),
                    ))
                    .anchor(Anchor::TopLeft)
                    .child(layer),
            )
            .with_priority(TIP_POPUP_PRIORITY)
            .into_any(),
        )
        .into_any_element()
    }
}

/// 层表面（阴影 + 体 + 内容 + 尾巴 + 揭示动画包装）。`h = f64::MAX` 表示
/// 测量帧（自然高、无动画、无尾巴、不显式设高）。
#[allow(clippy::too_many_arguments)]
fn tip_surface(
    id: &ElementId,
    epoch: u64,
    entity: &Entity<TeachingTipState>,
    snap: &TipSnapshot,
    w: f64,
    h: f64,
    scrollable: bool,
    tail: Option<TeachingTipTail>,
    origin: (f64, f64),
    animated: bool,
    cx: &App,
) -> AnyElement {
    let dark = cx.dtk_is_dark();
    let p = cx.dtk_palette().clone();
    let base = p.q(ColorGroup::Normal, Role::Base);
    let stroke = if dark {
        DtkColor::rgba(f64::from(0xFF), f64::from(0xFF), f64::from(0xFF), 0x18 as f64 / 255.0)
    } else {
        DtkColor::rgba(f64::from(0x00), f64::from(0x00), f64::from(0x00), 0x29 as f64 / 255.0)
    };
    let text = p.q(ColorGroup::Normal, Role::WindowText);

    let measuring = h == f64::MAX;
    let body_w = w - 2.0 * TIP_SURFACE_INSET;
    let body_h = if measuring { 0.0 } else { h - 2.0 * TIP_SURFACE_INSET };

    // ---- 内容行（Qt 内容布局边距 9、间距 10；行序 hero 依 placement）----
    let (header_close, footer_close_on, action_on, footer_on) =
        teaching_tip_footer_visible(&snap.action_content, &snap.close_content, snap.light_dismiss);

    // header：icon 20×20 + 标题 bold + X 32×32（行间距 6；icon/X 顶对齐、
    // 标题垂直居中——QLabel 缺省 VCenter）。
    let mut header = div().flex().flex_row().items_center().gap(px(6.));
    if let Some(icon) = snap.icon.clone() {
        header = header.child(
            div()
                .self_start()
                .w(px(20.))
                .h(px(20.))
                .flex_shrink_0()
                .child(icon.size(px(20.))),
        );
    }
    if !snap.title.is_empty() {
        header = header.child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(14.))
                .font_weight(FontWeight::BOLD)
                .text_color(text.to_hsla())
                .child(snap.title.clone()),
        );
    } else {
        header = header.child(div().flex_1());
    }
    if header_close {
        let x_id = child_id(id, "close-x");
        let hover_bg = generated_brush(
            p.q(ColorGroup::Normal, Role::Button),
            BrushRole::Button,
            BrushState::Hover,
            dark,
            p.q(ColorGroup::Normal, Role::Highlight),
        );
        let fg = p.q(ColorGroup::Normal, Role::ButtonText);
        let hovered = crate::flags::read_flag(&x_id, "hover", cx);
        // closeClicked（参照）：emit closeButtonClick → requestClose(CloseButton)。
        let entity_close = entity.clone();
        let cb_close_x = snap.on_close_click.clone();
        let x_div = div()
            .id(x_id.clone())
            .relative()
            .w(px(32.))
            .h(px(32.))
            .flex_shrink_0()
            .self_start()
            .rounded(px(4.))
            .cursor_pointer()
            .when(hovered, |d| d.bg(hover_bg.to_hsla()))
            .on_hover({
                let x_id = x_id.clone();
                move |entered: &bool, window, cx| {
                    crate::flags::set_flag(&x_id, "hover", *entered, window, cx);
                }
            })
            .on_click({
                let entity_close = entity_close.clone();
                move |_, window, cx| {
                    if let Some(cb) = cb_close_x.clone() {
                        cb(window, cx);
                    }
                    entity_close.update(cx, |s, cx| {
                        s.request_close(TeachingTipCloseReason::CloseButton, window, cx)
                    });
                }
            })
            .a11y_role(a11y::Role::Button)
            .a11y_id(a11y::id("teaching_tip", "close"))
            .a11y_label_key(a11y::KEY_TEACHING_TIP_CLOSE)
            .child(
                canvas(
                    move |b, _, _| b,
                    move |b, _, window, _| {
                        // X 字形：中心 ±4 对角双线，笔宽 1.35 圆帽（参照逐字）。
                        let ox = f64::from(b.origin.x);
                        let oy = f64::from(b.origin.y);
                        let bw = f64::from(b.size.width);
                        let bh = f64::from(b.size.height);
                        let cxp = ox + bw / 2.0;
                        let cyp = oy + bh / 2.0;
                        let mut path = PathBuilder::stroke(px(1.35));
                        let segs = [
                            (cxp - 4.0, cyp - 4.0, cxp + 4.0, cyp + 4.0),
                            (cxp + 4.0, cyp - 4.0, cxp - 4.0, cyp + 4.0),
                        ];
                        for (x0, y0, x1, y1) in segs {
                            path.move_to(point(px(x0 as f32), px(y0 as f32)));
                            path.line_to(point(px(x1 as f32), px(y1 as f32)));
                        }
                        if let Ok(p) = path.build() {
                            window.paint_path(p, fg.to_hsla());
                        }
                    },
                )
                .absolute()
                .inset_0(),
            );
        header = header.child(x_div);
    }

    // 副标题（QLabel word wrap；空隐藏）。
    let subtitle_el = (!snap.subtitle.is_empty()).then(|| {
        div()
            .text_size(px(14.))
            .text_color(text.to_hsla())
            .child(snap.subtitle.clone())
    });

    // 内容槽元素（每帧取新元素）。
    let hero_el = snap.hero.as_ref().map(|f| f());
    let content_el = snap.content.as_ref().map(|f| f());

    // footer：action + footerClose，间距 8（参照 footerLayout）。
    let footer = footer_on.then(|| {
        let mut row = div().flex().flex_row().gap(px(8.));
        if action_on {
            let mut btn = if snap.action_accent {
                PushButton::suggest(child_id(id, "action"), snap.action_content.clone())
            } else {
                PushButton::new(child_id(id, "action"), snap.action_content.clone())
            };
            if let Some(cb) = snap.on_action_click.clone() {
                // actionButtonClick：只 emit 不关闭（参照）。
                btn = btn.on_click(move |_, window, cx| cb(window, cx));
            }
            row = row.child(btn);
        }
        if footer_close_on {
            let mut btn = PushButton::new(child_id(id, "close-footer"), snap.close_content.clone());
            let entity_close = entity.clone();
            let cb_close = snap.on_close_click.clone();
            // closeClicked：先 emit closeButtonClick，再 requestClose。
            btn = btn.on_click(move |_, window, cx| {
                if let Some(cb) = cb_close.clone() {
                    cb(window, cx);
                }
                entity_close.update(cx, |s, cx| {
                    s.request_close(TeachingTipCloseReason::CloseButton, window, cx)
                });
            });
            row = row.child(btn);
        }
        row
    });

    // 行序：hero Auto/Top 置首、Bottom 置 footer 前（insertWidget 逐字）。
    let mut rows: Vec<AnyElement> = Vec::new();
    let hero_bottom = snap.hero_placement == TeachingTipHeroPlacement::Bottom;
    // AnyElement 非 Clone：按 placement 分流消费（Top 置首 / Bottom 留后）。
    let mut hero_bottom_el = None;
    if !hero_bottom {
        if let Some(hero) = hero_el {
            rows.push(hero);
        }
    } else {
        hero_bottom_el = hero_el;
    }
    rows.push(header.into_any_element());
    if let Some(s) = subtitle_el {
        rows.push(s.into_any_element());
    }
    if let Some(c) = content_el {
        rows.push(c.into_any_element());
    }
    if let Some(hero) = hero_bottom_el {
        rows.push(hero);
    }
    if let Some(f) = footer {
        rows.push(f.into_any_element());
    }

    // 滚动区（QScrollArea 直译）：内容超高时内部滚动。
    let scroll = div()
        .id(child_id(id, "scroll"))
        .flex_1()
        .min_h_0()
        .when(scrollable, |d| d.overflow_y_scroll())
        .p(px(9.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .children(rows);

    // 体（面板）：圆角 5 + Base 底 + controlStrokeSecondary 1px 描边 +
    // drawPopupShadow 四层环带；内距 1（根边距 27 = 26 预留 + 1）。
    // 测量帧早退：仅内容栈自然高（body 自然高 = 内容 + 2×1 内距），
    // 定位帧根自然高按 +2×26 预留解析。
    if measuring {
        return div()
            .w(px(body_w as f32))
            .p(px(1.))
            .flex()
            .flex_col()
            .child(scroll)
            .into_any_element();
    }

    let body = div()
        .absolute()
        .left(px(TIP_SURFACE_INSET as f32))
        .top(px(TIP_SURFACE_INSET as f32))
        .w(px(body_w as f32))
        .h(px(body_h as f32))
        .rounded(px(TIP_CORNER_RADIUS as f32))
        .bg(base.to_hsla())
        .border_1()
        .border_color(stroke.to_hsla())
        .shadow(flyout_shadow_layers(dark))
        .p(px(1.))
        .flex()
        .flex_col()
        .child(scroll);

    // 尾巴 canvas（层坐标 → 窗口原点平移）：体底色填充 + 描边双斜边。
    let tail_canvas = tail.map(|(base_a, tip_pt, base_b)| {
        let fill = base.to_hsla();
        let line = stroke.to_hsla();
        canvas(
            move |b, _, _| b,
            move |b, _, window, _| {
                let ox = f64::from(b.origin.x);
                let oy = f64::from(b.origin.y);
                let mut fill_path = PathBuilder::fill();
                fill_path.move_to(point(px((ox + base_a.0) as f32), px((oy + base_a.1) as f32)));
                fill_path.line_to(point(px((ox + tip_pt.0) as f32), px((oy + tip_pt.1) as f32)));
                fill_path.line_to(point(px((ox + base_b.0) as f32), px((oy + base_b.1) as f32)));
                if let Ok(p) = fill_path.build() {
                    window.paint_path(p, fill);
                }
                let mut line_path = PathBuilder::stroke(px(1.0));
                line_path.move_to(point(px((ox + base_a.0) as f32), px((oy + base_a.1) as f32)));
                line_path.line_to(point(px((ox + tip_pt.0) as f32), px((oy + tip_pt.1) as f32)));
                line_path.line_to(point(px((ox + base_b.0) as f32), px((oy + base_b.1) as f32)));
                if let Ok(p) = line_path.build() {
                    window.paint_path(p, line);
                }
            },
        )
        .absolute()
        .inset_0()
    });

    // 层内根（内容钉原位；clip 自揭示原点生长）。
    let root: AnyElement = if animated {
        let inner = div()
            .child(body)
            .children(tail_canvas)
            .w(px(w as f32))
            .h(px(h as f32))
            .with_animation(
                child_id(id, format!("reveal-b-{epoch}")),
                Animation::new(ms(effective_ms(TIP_OPEN_ANIMATION_MS, cx)))
                    .with_easing(ease_out_cubic),
                move |el, t| {
                    let r = 1.0 - t as f64;
                    el.absolute()
                        .left(px((-origin.0 * r) as f32))
                        .top(px((-origin.1 * r) as f32))
                },
            );
        div()
            .relative()
            .w(px(w as f32))
            .h(px(h as f32))
            .child(
                div()
                    .child(inner)
                    .with_animation(
                        child_id(id, format!("reveal-a-{epoch}")),
                        Animation::new(ms(effective_ms(TIP_OPEN_ANIMATION_MS, cx)))
                            .with_easing(ease_out_cubic),
                        move |el, t| {
                            let r = 1.0 - t as f64;
                            el.absolute()
                                .left(px((origin.0 * r) as f32))
                                .top(px((origin.1 * r) as f32))
                                .w(px((w * t as f64) as f32))
                                .h(px((h * t as f64) as f32))
                                .overflow_hidden()
                                .opacity(t.max(0.01))
                        },
                    ),
            )
            .into_any_element()
    } else {
        let inner = div()
            .absolute()
            .left_0()
            .top_0()
            .w(px(w as f32))
            .h(px(h as f32))
            .child(body)
            .children(tail_canvas);
        let clip = div()
            .absolute()
            .left_0()
            .top_0()
            .w(px(w as f32))
            .h(px(h as f32))
            .overflow_hidden()
            .child(inner);
        div()
            .relative()
            .w(px(w as f32))
            .h(px(h as f32))
            .child(clip)
            .into_any_element()
    };
    root
}

// ---------------------------------------------------------------------------
// 单测（几何/定位纯函数）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_side_collapses_corners() {
        use TeachingTipPlacement as P;
        assert_eq!(teaching_tip_placement_side(P::Auto), P::Top);
        assert_eq!(teaching_tip_placement_side(P::TopLeft), P::Top);
        assert_eq!(teaching_tip_placement_side(P::TopRight), P::Top);
        assert_eq!(teaching_tip_placement_side(P::BottomLeft), P::Bottom);
        assert_eq!(teaching_tip_placement_side(P::BottomRight), P::Bottom);
        assert_eq!(teaching_tip_placement_side(P::LeftTop), P::Left);
        assert_eq!(teaching_tip_placement_side(P::LeftBottom), P::Left);
        assert_eq!(teaching_tip_placement_side(P::RightTop), P::Right);
        assert_eq!(teaching_tip_placement_side(P::RightBottom), P::Right);
        assert_eq!(teaching_tip_placement_side(P::Center), P::Center);
    }

    #[test]
    fn candidate_rect_main_offsets() {
        use TeachingTipPlacement as P;
        let target = TeachingTipRect::new(100.0, 100.0, 60.0, 30.0);
        let m = TeachingTipMargins::default();
        // Top：y = t.top − h − Gap + Shadow = 100 − 50 − 4 + 16 = 62。
        let top = teaching_tip_candidate_rect(P::Top, &target, 100.0, 50.0, &m);
        assert_eq!((top.x, top.y), (80.0, 62.0));
        // Bottom：y = t.bottom + 1 + Gap − Shadow = 130 + 1 + 4 − 16 = 119。
        let bottom = teaching_tip_candidate_rect(P::Bottom, &target, 100.0, 50.0, &m);
        assert_eq!(bottom.y, 119.0);
        // Left：x = t.left − w − Gap + Shadow = 100 − 100 − 4 + 16 = 12。
        let left = teaching_tip_candidate_rect(P::Left, &target, 100.0, 50.0, &m);
        assert_eq!(left.x, 12.0);
        // Right：x = t.right + 1 + Gap − Shadow = 160 + 1 + 4 − 16 = 149。
        let right = teaching_tip_candidate_rect(P::Right, &target, 100.0, 50.0, &m);
        assert_eq!(right.x, 149.0);
    }

    #[test]
    fn candidate_rect_corner_offsets() {
        use TeachingTipPlacement as P;
        let target = TeachingTipRect::new(100.0, 100.0, 60.0, 30.0);
        let m = TeachingTipMargins::default();
        // TopRight 切向：x = center − w/4 = 130 − 25 = 105。
        let tr = teaching_tip_candidate_rect(P::TopRight, &target, 100.0, 50.0, &m);
        assert_eq!((tr.x, tr.y), (105.0, 62.0));
        // TopLeft 切向：x = center − 3w/4 = 130 − 75 = 55。
        let tl = teaching_tip_candidate_rect(P::TopLeft, &target, 100.0, 50.0, &m);
        assert_eq!(tl.x, 55.0);
        // LeftBottom 切向：y = center − h/4 = 115 − 12.5 = 102.5；x 同 Left。
        let lb = teaching_tip_candidate_rect(P::LeftBottom, &target, 100.0, 50.0, &m);
        assert_eq!((lb.x, lb.y), (12.0, 102.5));
    }

    #[test]
    fn choose_auto_tie_keeps_first() {
        use TeachingTipPlacement as P;
        // 目标居中大界：Top/Bottom 面积相等 → 严格 > 首见 Top 胜。
        let bounds = TeachingTipRect::new(8.0, 8.0, 584.0, 584.0);
        let target = TeachingTipRect::new(270.0, 270.0, 60.0, 30.0);
        let r = teaching_tip_choose_placement(
            P::Auto,
            Some(&target),
            &bounds,
            200.0,
            100.0,
            &TeachingTipMargins::default(),
        )
        .unwrap();
        assert_eq!(r.actual, P::Top);
    }

    #[test]
    fn choose_area_wins_over_preferred() {
        use TeachingTipPlacement as P;
        // 目标贴近上缘：Top 候选被钳成细条，Bottom 可见面积大 → 即便
        // preferred=Top 也换到 Bottom（preferred 仅重排不强制）。
        let bounds = TeachingTipRect::new(8.0, 8.0, 584.0, 584.0);
        let target = TeachingTipRect::new(270.0, 20.0, 60.0, 20.0);
        let r = teaching_tip_choose_placement(
            P::Top,
            Some(&target),
            &bounds,
            200.0,
            100.0,
            &TeachingTipMargins::default(),
        )
        .unwrap();
        assert_eq!(r.actual, P::Bottom);
    }

    #[test]
    fn choose_corner_preferred_wins_tie() {
        use TeachingTipPlacement as P;
        // preferred=TopRight：入候选集置首，与 Top 同面积 → 首见 TopRight 胜。
        let bounds = TeachingTipRect::new(8.0, 8.0, 584.0, 584.0);
        let target = TeachingTipRect::new(270.0, 270.0, 60.0, 30.0);
        let r = teaching_tip_choose_placement(
            P::TopRight,
            Some(&target),
            &bounds,
            200.0,
            100.0,
            &TeachingTipMargins::default(),
        )
        .unwrap();
        assert_eq!(r.actual, P::TopRight);
        assert_eq!(r.rect.x, 270.0 + 30.0 - 200.0 / 4.0);
    }

    #[test]
    fn choose_no_target_defaults_bottom_right() {
        use TeachingTipPlacement as P;
        let bounds = TeachingTipRect::new(8.0, 8.0, 584.0, 584.0);
        let r = teaching_tip_choose_placement(
            P::Auto,
            None,
            &bounds,
            372.0,
            124.0,
            &TeachingTipMargins::default(),
        )
        .unwrap();
        // x = bounds.right − w + 1 = 592 − 372 + 1 = 221；y = 592 − 124 + 1 = 469。
        assert_eq!((r.rect.x, r.rect.y), (221.0, 469.0));
        // Auto 主方向解析为 Top → anchor = (w/2, h)。
        assert_eq!(r.anchor, (372.0 / 2.0, 124.0));
    }

    #[test]
    fn choose_guard_bounds_too_small() {
        use TeachingTipPlacement as P;
        let bounds = TeachingTipRect::new(8.0, 8.0, 100.0, 400.0);
        assert!(teaching_tip_choose_placement(
            P::Auto,
            None,
            &bounds,
            372.0,
            124.0,
            &TeachingTipMargins::default(),
        )
        .is_none());
        // 空目标同样放弃。
        let big = TeachingTipRect::new(8.0, 8.0, 584.0, 584.0);
        let empty = TeachingTipRect::new(10.0, 10.0, 0.0, 20.0);
        assert!(teaching_tip_choose_placement(
            P::Auto,
            Some(&empty),
            &big,
            372.0,
            124.0,
            &TeachingTipMargins::default(),
        )
        .is_none());
    }

    #[test]
    fn tail_geometry_top_side_exact() {
        use TeachingTipPlacement as P;
        // 局部帧：层 372×124；body = (26,26,320,72)，body.bottom = 98。
        // Top 侧锚点在体下方 → 尾巴挂体底边、尖向下。
        let root = TeachingTipRect::new(100.0, 62.0, 372.0, 124.0);
        let anchor = (286.0, 150.0); // 150 > 98 ✓（x=286 在钳界 [39,333] 内）
        let (base_a, tip_pt, base_b) =
            teaching_tip_tail_geometry(P::Top, anchor, &root, true).unwrap();
        // 基边 y = body.bottom−1 = 97；尖 y = body.bottom+9 = 107。
        assert_eq!(base_a, (278.0, 97.0));
        assert_eq!(tip_pt, (286.0, 107.0));
        assert_eq!(base_b, (294.0, 97.0));
    }

    #[test]
    fn tail_geometry_clamps_anchor_and_side_guard() {
        use TeachingTipPlacement as P;
        let root = TeachingTipRect::new(100.0, 62.0, 372.0, 124.0);
        // 锚 x 左越界 → 钳到 body.x+13 = 39。
        let anchor = (20.0, 150.0);
        let (base_a, _, _) = teaching_tip_tail_geometry(P::Top, anchor, &root, true).unwrap();
        assert_eq!(base_a.0, 31.0); // 39 − 8
        // Bottom 侧但锚在体下方（方向不符，150 > body.y=26）→ None。
        assert!(teaching_tip_tail_geometry(P::Bottom, anchor, &root, true).is_none());
        // has_tail=false → None。
        assert!(teaching_tip_tail_geometry(P::Top, anchor, &root, false).is_none());
    }

    #[test]
    fn reveal_origin_edge_facing_target() {
        use TeachingTipPlacement as P;
        let root = TeachingTipRect::new(100.0, 62.0, 372.0, 124.0);
        // Top 侧 → 原点 = (钳锚 x, body.bottom=98)。
        let o = teaching_tip_reveal_origin(P::Top, (286.0, 150.0), &root, true);
        assert_eq!(o, (286.0, 98.0));
        // 底侧 → 体顶边（body.y=26）；左锚钳 13（body.x+13 = 39）。
        let o2 = teaching_tip_reveal_origin(P::Bottom, (0.0, 0.0), &root, true);
        assert_eq!(o2, (39.0, 26.0));
        // 无目标 → 体中心（26+320/2, 26+72/2）。
        let o3 = teaching_tip_reveal_origin(P::Top, (0.0, 0.0), &root, false);
        assert_eq!(o3, (186.0, 62.0));
    }

    #[test]
    fn desired_height_and_footer_matrix() {
        assert_eq!(teaching_tip_desired_height(50.0), 124.0);
        assert_eq!(teaching_tip_desired_height(200.0), 254.0);
        // action 有 + footer close 空 → header X + action，footer 整行可见。
        let (x, fc, a, f) = teaching_tip_footer_visible("了解更多", "", false);
        assert!(x && !fc && a && f);
        // footer close 有 → header X 隐藏。
        let (x, fc, a, f) = teaching_tip_footer_visible("了解更多", "知道了", false);
        assert!(!x && fc && a && f);
        // 轻关闭开 → header X 与 footer close 隐藏，action 不受影响
        // （Qt updateButtons：action 只看文本非空）。
        let (x, fc, a, f) = teaching_tip_footer_visible("了解更多", "知道了", true);
        assert!(!x && !fc && a && f);
    }
}
