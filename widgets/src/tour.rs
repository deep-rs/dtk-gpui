//! 漫游引导 Tour（T24/B8）——ExTour 的 GPUI 移植（对标 Driver.js / Intro.js /
//! Ant Design Tour：全屏半透明暗色遮罩、目标控件聚光灯镂空、丝滑平滑过渡
//! 动画、带步骤指示的分步气泡提示）。
//!
//! 真值来源（参照克隆 `~/.cache/FluentUIStyle-investigate`）：
//! - `ExWidgets/dialogs/extour.{h,cpp}`（源码即真值；TourMask/TourCard/
//!   TourDotsIndicator 全自绘 + 标准 QWidget 组装，fluentui3style.cpp 零
//!   Tour 覆写，无探针）。
//! - 遮罩（TourMask::paintEvent）：整窗 (0,0,0,α136)（≈53% 黑）OddEven
//!   填充 − 镂空圆角矩形（半径 = 步 targetRadius，补间中插值）；暗色下
//!   镂空边缘白色 α20 1px 微弱指引；卡片阴影 = 5 环（外扩 i=0..4、笔宽
//!   1.5+0.5i、α 暗 22−4i / 亮 16−3i、色 暗 #000000 / 亮 #8C8C8C、圆角
//!   5+i，画在卡片 geometry 矩形上不含箭头）。
//! - 卡片（TourCard）：预设宽 500，实际宽 = qMin(500, qMax(320, 容器宽−32))；
//!   圆角 5；底色 暗 #272727 / 亮 #FBFBFD；描边 暗 NoPen / 亮
//!   (210,210,210,α160) 1px；根布局边距 (22,20,22,20)、行距 10；箭头侧
//!   边距 +triH(8)（setArrowDirection 逐分支）；header = 标题（bold
//!   14px，可折行）+ 关闭钮 26×26（ChromeClose 字形、autoRaise）行距 8；
//!   描述 12px 可折行；footer 上边距 8、间距 14 = 圆点指示器（高 20）+
//!   stretch + [上一步][下一步(accent)]；prev 仅 index>0 可见；末步
//!   next 文案 = 「完成」；setContent 后 adjustSize。
//! - 圆点（TourDotsIndicator）：paddingH 6 / dotSize 8 / activeSize 10 /
//!   spacing 10；宽 = max(24, round(2×6 + total×8 + (total−1)×10))（total
//!   ≤ 0 → 24）；激活点同心放大（半径 5）accent 色，非激活半径 4
//!   （暗 (99,99,99) / 亮 (214,214,214)）。
//! - 定位（calculateCardPlacement）：gap 6 / margin 16；canPlace{Bottom,
//!   Top,Right,Left} 逐式直译；Auto = Bottom > Top > Right > Left > Bottom
//!   兜底；显式方位仅对侧翻转（Top 无空间且 Bottom 有 → Bottom，其余同
//!   式；两侧都无 → 保持并钳入）；切向 = 镂空中心对齐；主向偏移 =
//!   Bottom `hole.bottom+gap`（箭头 Top）/ Top `hole.top−gap−cardH`
//!   （箭头 Bottom）/ Left `hole.left−gap−cardW`（箭头 Right）/ Right
//!   `hole.right+gap`（箭头 Left）；终局 x/y 钳
//!   `[margin, max(margin, 容器−卡片−margin)]`。
//! - 镂空（calculateHoleRect）：目标 geometry 外扩 targetMargin
//!   （缺省 6,4,6,4）；目标失效/未显示 → 跳过该步（递归 showStep+1，
//!   全部失效 → cleanup + finished）。
//! - 补间（TourMask::morphTo / QVariantAnimation）：260ms OutCubic 插值
//!   镂空 x/y/w/h + 半径 + 卡片位置；箭头方向在 **p≥0.5** 切换（避免
//!   起飞瞬间突兀跳变）；锚点 = 镂空中心 − 卡片位置（逐帧回写，喂给
//!   尾巴钳制）；`!animated || 当前镂空为空` → 直接贴位。目标移动/缩放、
//!   宿主 resize → updateTargetHole **立即贴位不动画**（repositionCard）。
//! - 高度时序（Qt quirk 忠实）：setContent → adjustSize 用**上一步箭头
//!   方向**的边距（首步 = 构造器缺省 ArrowTop）量高；定位后再换箭头只
//!   改边距不重量高（setArrowDirection 不触发 adjustSize）→ 本移植测高
//!   用 tween.arrow_from（无 tween = ArrowTop），定位帧高度沿用测量值。
//! - 步进语义（ExTour）：start(initial) 钳 `[0, n−1]`（空表 no-op；运行中
//!   再 start = 跳步）；next 越界 → cleanup + finished；previous 在 0
//!   no-op；exit/X/轻关闭 = cleanup + cancelled；stepChanged 在贴位后发；
//!   键盘 Esc=exit、Right/Down=next、Left/Up=previous、Return/Enter/Space
//!   =next（焦点在卡片按钮上时不抢——见差异区）。
//!
//! 差异区（简化在案）：
//! - **目标 = 字符串键注册**（Qt QPointer<QWidget> 语义的声明式对应物）：
//!   步通过 [`TourStep::target`] 键引用目标，调用方在目标元素 prepaint
//!   回写窗口坐标 bounds（[`TourState::register_target`]，配方见 [`Tour`]
//!   文档）；「已注册且非空」≈「isVisible」——滚出/未渲染即失效（跳步）。
//! - 快照/逐帧 QWidget::move 不复刻：补间 = with_animation 260ms OutCubic
//!   逐帧重建遮罩与卡片（T16/T19 口径）；`next` 快速连打时新补间起点 =
//!   按已播时长求出的当前插值帧（Qt m_currentHole 同语义，Instant 近似
//!   动画时钟）。
//! - 遮罩镂空 = 单条 canvas 偶奇填充路径（外矩形 + 圆角矩形子路径，
//!   gpui-fast `PathBuilder::fill()` 缺省 EvenOdd），逐位等价 Qt
//!   QPainterPath OddEvenFill；圆角用四段三次贝塞尔（kappa）近似
//!   addRoundedRect 的圆弧。
//! - 卡片阴影 = box-shadow 5 环（spread = i + 笔宽/2、blur 0——Qt 笔环即
//!   实带近似）；挂卡片体矩形不含箭头（Qt cRect = geometry 同）。
//! - 箭头 = 体矩形 + 突出三角 canvas（底色填充 + 两斜边描边、底边不开
//!   口）——参照为单条联合路径描边（含 ±0.5 抗锯齿内缩），本移植 div
//!   边框 + 三角描边拼合（T23 尾巴同口径）。
//! - 关闭钮 hover = `.hover()` 样式细化（补间期动画闭包无 cx，flags 读法
//!   不可用——动画闭包内零 cx 依赖是硬约束）；底色取 generated_brush
//!   Button hover（render 期预取）。
//! - 键盘经 `App::intercept_keystrokes`（T23 判例：Qt qApp eventFilter
//!   同位、焦点无关）：crate 按钮不取焦 → 「焦点在卡片按钮上则方向键
//!   不抢」分支恒不触发（Enter/Space 恒 next）；Qt 侧 eventFilter 挂
//!   hostWindow 仅在 mask 持焦时收键的歧义行为不建模。
//! - Qt int() 截断（位置取整）不复刻（f64 域）。
//! - 点击卡片体（非按钮）在 Qt 会因 QWidget 缺省 ignore 冒泡至 mask
//!   触发轻关闭（quirk）；本移植卡片体吞按（有意偏差——语义上「遮罩
//!   点击」不含卡片自身）。
//! - 宿主窗口切换（多窗）、repositionCard 的 QTimer::singleShot(0) 双拍
//!   不建模（单窗应用；目标回写即逐帧重算）。
//! - setSteps/addStep 运行中改表：清卡片高缓存与定位缓存（内容变高自然
//!   重测重贴）；已越界的 current 渲染期安全早退（Qt 无守卫，行为未
//!   定义，不主动 cleanup）。
//! - stepChanged/finished/cancelled → `on_step_change`/`on_finished`/
//!   `on_cancelled` 同步派发（dial 口径：仅输入事件与显式步进路径）。
//! - 标题/描述字号取参照显式值（14/12px），tr 文案走 i18n
//!   （dtk.tour.prev/next/finish = 上一步/下一步/完成）。
//!
//! 命名：Fluent 名去 Ex → [`Tour`]；ExTourStep::Placement →
//! [`TourStepPlacement`]；ArrowDirection → [`TourArrow`]。
//!
//! 目标捕获与挂载配方（调用方）：
//!
//! ```ignore
//! let tour: Entity<TourState> = ...;
//! tour.update(cx, |s, _| {
//!     s.add_step(TourStep::new("target-a", "标题", "描述"));
//!     s.add_step(TourStep::new("target-b", "…", "…").placement(TourStepPlacement::Right));
//! });
//!
//! // 目标元素：prepaint 回写窗口坐标 bounds（键 = 步的 target）。
//! div()
//!     .on_children_prepainted({
//!         let tour = tour.clone();
//!         move |bounds, _window, cx| {
//!             if let Some(b) = bounds.first() {
//!                 tour.update(cx, |s, _| s.register_target("target-a", *b));
//!             }
//!         }
//!     })
//!     .id("demo-target-a")
//!     .child(target_button)
//!
//! // 开启 + 层挂载。
//! tour.update(cx, |s, cx| s.start(0, window, cx));
//! div().child(Tour::new("tour-layer", &tour))
//! ```

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, Bounds, BoxShadow, Context, ElementId,
    Entity, FontWeight, Hsla, MouseButton, MouseDownEvent, PathBuilder, Pixels, RenderOnce,
    SharedString, Subscription, Window, anchored, canvas, deferred, div, px, point,
};

use theme::ActiveDtkTheme as _;
use theme::color::DtkColor;
use theme::palette::{ColorGroup, Role};

use crate::a11y::{self, A11yExt as _};
use crate::buttons::{BrushRole, BrushState, PushButton, child_id, generated_brush};
use crate::i18n;
use crate::motion::{ease_out_cubic, effective_ms, ms};
use crate::teachingtip::TeachingTipRect;

// ---------------------------------------------------------------------------
// i18n 键（可见文案；a11y 键在 crate::a11y）
// ---------------------------------------------------------------------------

const KEY_PREV: &str = "dtk.tour.prev";
const KEY_NEXT: &str = "dtk.tour.next";
const KEY_FINISH: &str = "dtk.tour.finish";

// ---------------------------------------------------------------------------
// 常量与几何真值（纯函数，单测锚点）
// ---------------------------------------------------------------------------

/// 步进补间时长（QVariantAnimation 260ms OutCubic）。
pub const TOUR_TWEEN_MS: u64 = 260;
/// 遮罩黑透明度（QColor(0,0,0,136) ≈ 53%）。
pub const TOUR_MASK_ALPHA: f64 = 136.0 / 255.0;
/// 暗色镂空边缘白指引透明度（α20）。
pub const TOUR_HOLE_STROKE_ALPHA: f64 = 20.0 / 255.0;
/// 卡片圆角（kRadius）。
pub const TOUR_CARD_RADIUS: f64 = 5.0;
/// 箭头底宽（triW）。
pub const TOUR_TRI_W: f64 = 16.0;
/// 箭头尖长（triH）。
pub const TOUR_TRI_H: f64 = 8.0;
/// 卡片内容水平边距（baseH）。
pub const TOUR_MARGIN_H: f64 = 22.0;
/// 卡片内容垂直边距（baseV）。
pub const TOUR_MARGIN_V: f64 = 20.0;
/// 根布局行距。
pub const TOUR_LAYOUT_SPACING: f64 = 10.0;
/// header 行距。
pub const TOUR_HEADER_SPACING: f64 = 8.0;
/// footer 上边距（叠加根行距）。
pub const TOUR_FOOTER_TOP_GAP: f64 = 8.0;
/// footer 内间距。
pub const TOUR_FOOTER_SPACING: f64 = 14.0;
/// 卡片预设宽。
pub const TOUR_CARD_WIDTH: f64 = 500.0;
/// 卡片最小宽。
pub const TOUR_CARD_MIN_WIDTH: f64 = 320.0;
/// 卡片与镂空的间隙（gap）。
pub const TOUR_PLACE_GAP: f64 = 6.0;
/// 容器安全边距（margin）。
pub const TOUR_PLACE_MARGIN: f64 = 16.0;
/// 圆点指示器水平内距（paddingH）。
pub const TOUR_DOTS_PADDING_H: f64 = 6.0;
/// 圆点直径（dotSize）。
pub const TOUR_DOTS_SIZE: f64 = 8.0;
/// 激活圆点直径（activeSize）。
pub const TOUR_DOTS_ACTIVE_SIZE: f64 = 10.0;
/// 圆点间距（spacing）。
pub const TOUR_DOTS_SPACING: f64 = 10.0;
/// 圆点指示器高度。
pub const TOUR_DOTS_HEIGHT: f64 = 20.0;
/// 关闭钮边长。
pub const TOUR_CLOSE_SIZE: f64 = 26.0;
/// 标题字号（QFont setPixelSize 14）。
pub const TOUR_TITLE_PX: f32 = 14.0;
/// 描述字号（QFont setPixelSize 12）。
pub const TOUR_DESC_PX: f32 = 12.0;
/// 弹层优先级（teachingtip 同层）。
const TOUR_POPUP_PRIORITY: usize = 100;
/// 圆角矩形贝塞尔近似系数。
const KAPPA: f64 = 0.552_284_749_830_793_6;

/// 步目标方位（ExTourStep::Placement）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TourStepPlacement {
    /// 自适应（Bottom > Top > Right > Left > Bottom 兜底）。
    #[default]
    Auto,
    Top,
    Bottom,
    Left,
    Right,
}

/// 箭头方向（ArrowDirection；Top = 卡片在目标下方、三角在卡片顶沿指向
/// 目标）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TourArrow {
    #[default]
    None,
    Top,
    Bottom,
    Left,
    Right,
}

/// 步目标外扩边距（QMargins(6,4,6,4)）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TourTargetMargin {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Default for TourTargetMargin {
    fn default() -> Self {
        Self { left: 6.0, top: 4.0, right: 6.0, bottom: 4.0 }
    }
}

/// 引导步（ExTourStep）。
#[derive(Clone, Debug)]
pub struct TourStep {
    /// 目标键（调用方 prepaint 经 [`TourState::register_target`] 注册
    /// bounds；未注册/空 = 失效步，展示时跳过）。
    pub target: SharedString,
    pub title: SharedString,
    pub description: SharedString,
    pub placement: TourStepPlacement,
    pub target_margin: TourTargetMargin,
    pub target_radius: f64,
}

impl TourStep {
    pub fn new(
        target: impl Into<SharedString>,
        title: impl Into<SharedString>,
        description: impl Into<SharedString>,
    ) -> Self {
        Self {
            target: target.into(),
            title: title.into(),
            description: description.into(),
            placement: TourStepPlacement::Auto,
            target_margin: TourTargetMargin::default(),
            target_radius: 3.0,
        }
    }

    pub fn placement(mut self, p: TourStepPlacement) -> Self {
        self.placement = p;
        self
    }

    pub fn target_margin(mut self, m: TourTargetMargin) -> Self {
        self.target_margin = m;
        self
    }

    pub fn target_radius(mut self, r: f64) -> Self {
        self.target_radius = r;
        self
    }
}

// ---------------------------------------------------------------------------
// 纯函数（单测锚点）
// ---------------------------------------------------------------------------

fn qbound(min: f64, val: f64, max: f64) -> f64 {
    debug_assert!(min <= max, "qbound 下界 > 上界");
    val.max(min).min(max)
}

/// 定位结果（CardPlacementResult）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TourCardPlacement {
    pub pos: (f64, f64),
    pub arrow: TourArrow,
}

/// 气泡卡片自适应定位（calculateCardPlacement 逐式直译）：四向空间检测
/// 与对侧翻转，箭头尖端与镂空保持 6px 呼吸间距，终局钳入容器安全边距。
pub fn tour_card_placement(
    hole: &TeachingTipRect,
    card_w: f64,
    card_h: f64,
    preferred: TourStepPlacement,
    container_w: f64,
    container_h: f64,
) -> TourCardPlacement {
    let gap = TOUR_PLACE_GAP;
    let margin = TOUR_PLACE_MARGIN;

    let can_bottom = hole.bottom() + gap + card_h <= container_h - margin;
    let can_top = hole.y - gap - card_h >= margin;
    let can_right = hole.right() + gap + card_w <= container_w - margin;
    let can_left = hole.x - gap - card_w >= margin;

    let mut actual = preferred;
    if actual == TourStepPlacement::Auto {
        actual = if can_bottom {
            TourStepPlacement::Bottom
        } else if can_top {
            TourStepPlacement::Top
        } else if can_right {
            TourStepPlacement::Right
        } else if can_left {
            TourStepPlacement::Left
        } else {
            TourStepPlacement::Bottom
        };
    } else if actual == TourStepPlacement::Top && !can_top && can_bottom {
        actual = TourStepPlacement::Bottom;
    } else if actual == TourStepPlacement::Bottom && !can_bottom && can_top {
        actual = TourStepPlacement::Top;
    } else if actual == TourStepPlacement::Left && !can_left && can_right {
        actual = TourStepPlacement::Right;
    } else if actual == TourStepPlacement::Right && !can_right && can_left {
        actual = TourStepPlacement::Left;
    }

    let mut x = hole.center().0 - card_w / 2.0;
    let mut y = hole.center().1 - card_h / 2.0;
    let mut arrow = TourArrow::None;
    match actual {
        TourStepPlacement::Bottom => {
            y = hole.bottom() + gap;
            arrow = TourArrow::Top;
        }
        TourStepPlacement::Top => {
            y = hole.y - gap - card_h;
            arrow = TourArrow::Bottom;
        }
        TourStepPlacement::Left => {
            x = hole.x - gap - card_w;
            arrow = TourArrow::Right;
        }
        TourStepPlacement::Right => {
            x = hole.right() + gap;
            arrow = TourArrow::Left;
        }
        TourStepPlacement::Auto => {}
    }

    x = qbound(margin, x, (margin).max(container_w - card_w - margin));
    y = qbound(margin, y, (margin).max(container_h - card_h - margin));
    TourCardPlacement { pos: (x, y), arrow }
}

/// 卡片实际宽（morphTo 的 qMin(500, qMax(320, width−32))）。
pub fn tour_card_width(container_w: f64) -> f64 {
    TOUR_CARD_WIDTH.min((container_w - 32.0).max(TOUR_CARD_MIN_WIDTH))
}

/// 圆点指示器宽（setCount：total ≤ 0 → 24）。
pub fn tour_dots_width(total: usize) -> f64 {
    if total == 0 {
        return 24.0;
    }
    (2.0 * TOUR_DOTS_PADDING_H
        + total as f64 * TOUR_DOTS_SIZE
        + (total - 1) as f64 * TOUR_DOTS_SPACING)
        .round()
        .max(24.0)
}

/// 第 i 个圆点中心 x（paintEvent：paddingH + dotSize/2 + i×(dotSize+spacing)）。
pub fn tour_dots_cx(i: usize) -> f64 {
    TOUR_DOTS_PADDING_H + TOUR_DOTS_SIZE / 2.0 + i as f64 * (TOUR_DOTS_SIZE + TOUR_DOTS_SPACING)
}

/// 卡片悬浮阴影（TourMask::paintEvent 5 环：外扩 i、笔宽 1.5+0.5i、
/// α 暗 22−4i / 亮 16−3i、色 暗 #000000 / 亮 #8C8C8C；box-shadow 实带
/// 近似笔环——spread = i + 笔宽/2、blur 0；外环在前）。
pub fn tour_shadow_layers(dark: bool) -> Vec<BoxShadow> {
    let (base, alphas): (f64, [f64; 5]) = if dark {
        (0.0, [22.0, 18.0, 14.0, 10.0, 6.0])
    } else {
        (140.0, [16.0, 13.0, 10.0, 7.0, 4.0])
    };
    (0..5)
        .rev()
        .map(|i| {
            let pen = 1.5 + 0.5 * i as f64;
            BoxShadow {
                color: DtkColor::rgba(base / 255.0, base / 255.0, base / 255.0, alphas[i] / 255.0)
                    .to_hsla(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px((i as f64 + pen / 2.0) as f32),
                inset: false,
            }
        })
        .collect()
}

/// 箭头三角形几何（卡片盒坐标）：origin = 突出三角 canvas 的盒内原点，
/// a/tip/b = canvas 局部三顶点（底边 a→b 不描边，两斜边 a→tip→b 描边）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TourTailTri {
    pub origin: (f64, f64),
    pub a: (f64, f64),
    pub tip: (f64, f64),
    pub b: (f64, f64),
}

impl TourTailTri {
    /// 三角 canvas 的盒尺寸（横箭头 16×8、竖箭头 8×16；按底边 a→b 方向判）。
    pub fn canvas_size(&self) -> (f64, f64) {
        if (self.b.0 - self.a.0).abs() > f64::EPSILON {
            (TOUR_TRI_W, TOUR_TRI_H)
        } else {
            (TOUR_TRI_H, TOUR_TRI_W)
        }
    }
}

/// 箭头三角（paintEvent 段直译）：体矩形先按箭头侧内缩 triH，锚点钳
/// `体缘 + kRadius + triW/2`；arrow = None → 无三角。
pub fn tour_tail_tri(
    arrow: TourArrow,
    card_w: f64,
    card_h: f64,
    anchor: (f64, f64),
) -> Option<TourTailTri> {
    let r = TOUR_CARD_RADIUS;
    let hw = TOUR_TRI_W / 2.0;
    match arrow {
        TourArrow::Top => {
            // 体 = (0, triH, w, h−triH)；三角在体顶沿。
            let tx = qbound(r + hw, anchor.0, card_w - r - hw);
            Some(TourTailTri {
                origin: (tx - hw, 0.0),
                a: (0.0, TOUR_TRI_H),
                tip: (hw, 0.0),
                b: (TOUR_TRI_W, TOUR_TRI_H),
            })
        }
        TourArrow::Bottom => {
            // 体 = (0, 0, w, h−triH)；三角在体底沿。
            let tx = qbound(r + hw, anchor.0, card_w - r - hw);
            Some(TourTailTri {
                origin: (tx - hw, card_h - TOUR_TRI_H),
                a: (0.0, 0.0),
                tip: (hw, TOUR_TRI_H),
                b: (TOUR_TRI_W, 0.0),
            })
        }
        TourArrow::Left => {
            // 体 = (triH, 0, w−triH, h)；三角在体左沿。
            let ty = qbound(r + hw, anchor.1, card_h - r - hw);
            Some(TourTailTri {
                origin: (0.0, ty - hw),
                a: (TOUR_TRI_H, 0.0),
                tip: (0.0, hw),
                b: (TOUR_TRI_H, TOUR_TRI_W),
            })
        }
        TourArrow::Right => {
            // 体 = (0, 0, w−triH, h)；三角在体右沿。
            let ty = qbound(r + hw, anchor.1, card_h - r - hw);
            Some(TourTailTri {
                origin: (card_w - TOUR_TRI_H, ty - hw),
                a: (0.0, 0.0),
                tip: (TOUR_TRI_H, hw),
                b: (0.0, TOUR_TRI_W),
            })
        }
        TourArrow::None => None,
    }
}

/// 体矩形（卡片盒内，箭头侧内缩 triH；paintEvent body.adjust 分支）。
pub fn tour_card_body(arrow: TourArrow, card_w: f64, card_h: f64) -> (f64, f64, f64, f64) {
    let t = TOUR_TRI_H;
    match arrow {
        TourArrow::Top => (0.0, t, card_w, card_h - t),
        TourArrow::Bottom => (0.0, 0.0, card_w, card_h - t),
        TourArrow::Left => (t, 0.0, card_w - t, card_h),
        TourArrow::Right => (0.0, 0.0, card_w - t, card_h),
        TourArrow::None => (0.0, 0.0, card_w, card_h),
    }
}

/// 内容边距（setArrowDirection 逐分支：base 22/20 + 箭头侧 +triH）。
pub fn tour_content_padding(arrow: TourArrow) -> (f64, f64, f64, f64) {
    let (l, t, r, b) = (TOUR_MARGIN_H, TOUR_MARGIN_V, TOUR_MARGIN_H, TOUR_MARGIN_V);
    match arrow {
        TourArrow::Top => (l, t + TOUR_TRI_H, r, b),
        TourArrow::Bottom => (l, t, r, b + TOUR_TRI_H),
        TourArrow::Left => (l + TOUR_TRI_H, t, r, b),
        TourArrow::Right => (l, t, r + TOUR_TRI_H, b),
        TourArrow::None => (l, t, r, b),
    }
}

/// 步目标镂空（calculateHoleRect）：目标 bounds（窗口坐标）外扩
/// targetMargin；未注册/空 → None（= Qt 目标失效，展示时跳步）。
pub fn tour_hole_rect(
    step: &TourStep,
    targets: &HashMap<SharedString, Bounds<Pixels>>,
) -> Option<TeachingTipRect> {
    let b = targets.get(&step.target)?;
    let (x, y) = (f64::from(b.origin.x), f64::from(b.origin.y));
    let (w, h) = (f64::from(b.size.width), f64::from(b.size.height));
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let m = &step.target_margin;
    Some(TeachingTipRect::new(
        x - m.left,
        y - m.top,
        w + m.left + m.right,
        h + m.top + m.bottom,
    ))
}

fn lerp(from: f64, to: f64, p: f64) -> f64 {
    from + (to - from) * p
}

fn lerp_rect(from: &TeachingTipRect, to: &TeachingTipRect, p: f64) -> TeachingTipRect {
    TeachingTipRect::new(
        lerp(from.x, to.x, p),
        lerp(from.y, to.y, p),
        lerp(from.w, to.w, p),
        lerp(from.h, to.h, p),
    )
}

// ---------------------------------------------------------------------------
// 状态实体
// ---------------------------------------------------------------------------

type TourStepCallback = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type TourDoneCallback = Rc<dyn Fn(&mut Window, &mut App)>;

/// 步进补间（QVariantAnimation 260ms OutCubic 的状态位）。
#[derive(Clone, Debug)]
pub(crate) struct TourTween {
    pub(crate) hole_from: TeachingTipRect,
    pub(crate) card_from: (f64, f64),
    pub(crate) radius_from: f64,
    pub(crate) arrow_from: TourArrow,
    pub(crate) epoch: u64,
    pub(crate) started: Instant,
}

impl TourTween {
    /// 已播进度（eased；QVariantAnimation valueChanged 语义）。
    pub(crate) fn eased_progress(&self) -> f64 {
        let t = (Instant::now() - self.started).as_secs_f64() / (TOUR_TWEEN_MS as f64 / 1000.0);
        ease_out_cubic(t.clamp(0.0, 1.0) as f32) as f64
    }
}

/// 漫游引导状态（ExTour 直译）。steps + 目标键注册表 + 当前步 + 补间。
pub struct TourState {
    pub(crate) steps: Vec<TourStep>,
    pub(crate) targets: HashMap<SharedString, Bounds<Pixels>>,
    /// 当前步（−1 = 未运行；Qt currentIndex）。
    pub(crate) current: isize,
    pub(crate) close_on_mask_click: bool,
    pub(crate) animated: bool,
    pub(crate) epoch: u64,
    /// 当前步镂空目标（运行中恒 Some——show_step 已验证目标）。
    pub(crate) hole_to: Option<TeachingTipRect>,
    pub(crate) radius_to: f64,
    /// 卡片贴位 + 箭头（渲染期定位帧计算回写；Qt morphTo）。
    pub(crate) placement: Option<((f64, f64), TourArrow)>,
    /// 定位缓存键（步序、卡宽、容器尺寸）——任一变化即重算。
    pub(crate) placement_key: Option<(usize, u64, u64, u64)>,
    pub(crate) tween: Option<TourTween>,
    /// 步卡片自然高缓存（测高帧回写；setContent adjustSize 同源）。
    pub(crate) measured: HashMap<usize, f32>,
    pub(crate) last_container: Option<(f32, f32)>,
    /// 实际方位回写（gallery 状态行 / 冒烟判据）。
    pub actual_placement: Option<TourStepPlacement>,
    pub actual_arrow: Option<TourArrow>,
    pub(crate) on_step_change: Option<TourStepCallback>,
    pub(crate) on_finished: Option<TourDoneCallback>,
    pub(crate) on_cancelled: Option<TourDoneCallback>,
    /// Esc/方向键拦截订阅（开层即订、cleanup 落订；单订阅位）。
    pub(crate) _intercept: Option<Subscription>,
}

impl Default for TourState {
    fn default() -> Self {
        Self::new()
    }
}

impl TourState {
    /// 参照构造缺省：closeOnMaskClick **false**、animated **true**。
    pub fn new() -> Self {
        Self {
            steps: Vec::new(),
            targets: HashMap::new(),
            current: -1,
            close_on_mask_click: false,
            animated: true,
            epoch: 0,
            hole_to: None,
            radius_to: 2.0,
            placement: None,
            placement_key: None,
            tween: None,
            measured: HashMap::new(),
            last_container: None,
            actual_placement: None,
            actual_arrow: None,
            on_step_change: None,
            on_finished: None,
            on_cancelled: None,
            _intercept: None,
        }
    }

    pub fn add_step(&mut self, step: TourStep) {
        self.steps.push(step);
    }

    /// addStep(target, title, description, placement) 便捷重载。
    pub fn add_step_to(
        &mut self,
        target: impl Into<SharedString>,
        title: impl Into<SharedString>,
        description: impl Into<SharedString>,
        placement: TourStepPlacement,
    ) {
        let mut step = TourStep::new(target, title, description);
        step.placement = placement;
        self.steps.push(step);
    }

    pub fn set_steps(&mut self, steps: Vec<TourStep>) {
        self.steps = steps;
        // 内容/步数变化：卡片高与定位缓存失效（渲染期自然重测重贴）。
        self.measured.clear();
        self.placement = None;
        self.placement_key = None;
    }

    pub fn step_count(&self) -> usize {
        self.steps.len()
    }

    pub fn current_step(&self) -> Option<usize> {
        (self.current >= 0).then(|| self.current as usize)
    }

    pub fn is_running(&self) -> bool {
        self.current >= 0
    }

    pub fn set_close_on_mask_click(&mut self, v: bool) {
        self.close_on_mask_click = v;
    }

    pub fn set_animated(&mut self, v: bool) {
        self.animated = v;
    }

    /// 目标 bounds 回写（prepaint 捕获；窗口坐标）。
    ///
    /// 运行中且为当前步目标且变化 → 立即贴位（Qt 目标事件过滤器
    /// Resize/Move → updateTargetHole：**不动画**，与步进补间相区别）。
    pub fn register_target(
        &mut self,
        key: impl Into<SharedString>,
        bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let key = key.into();
        let changed = self.targets.get(&key) != Some(&bounds);
        self.targets.insert(key.clone(), bounds);
        if !changed || !self.is_running() {
            return;
        }
        let Some(step) = self.steps.get(self.current as usize) else {
            return;
        };
        if step.target != key {
            return;
        }
        let Some(hole) = tour_hole_rect(step, &self.targets) else {
            return;
        };
        self.hole_to = Some(hole);
        self.radius_to = step.target_radius;
        self.tween = None;
        self.placement_key = None;
        cx.notify();
    }

    pub fn on_step_change(&mut self, cb: impl Fn(usize, &mut Window, &mut App) + 'static) {
        self.on_step_change = Some(Rc::new(cb));
    }

    pub fn on_finished(&mut self, cb: impl Fn(&mut Window, &mut App) + 'static) {
        self.on_finished = Some(Rc::new(cb));
    }

    pub fn on_cancelled(&mut self, cb: impl Fn(&mut Window, &mut App) + 'static) {
        self.on_cancelled = Some(Rc::new(cb));
    }

    /// 当前展示帧（QVariantAnimation 运行中的 m_currentHole 语义）：tween
    /// 存续 → 按已播时长求插值；静止 → 贴位值。供「快速连打时新补间从
    /// 当前帧出发」。
    pub(crate) fn displayed_now(&self) -> Option<(TeachingTipRect, (f64, f64), f64, TourArrow)> {
        let hole_to = self.hole_to.as_ref()?;
        let (card, arrow) = self.placement?;
        let radius_to = self.radius_to;
        match &self.tween {
            Some(t) => {
                let p = t.eased_progress();
                let arrow = if p >= 0.5 { arrow } else { t.arrow_from };
                Some((
                    lerp_rect(&t.hole_from, hole_to, p),
                    (lerp(t.card_from.0, card.0, p), lerp(t.card_from.1, card.1, p)),
                    lerp(t.radius_from, radius_to, p),
                    arrow,
                ))
            }
            None => Some((*hole_to, card, radius_to, arrow)),
        }
    }

    /// 开启（start(initialIndex)）：钳 `[0, n−1]`；空表 no-op；运行中
    /// 再 start = 跳步（Qt 无运行守卫）。
    pub fn start(&mut self, initial_index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.steps.is_empty() {
            return;
        }
        let idx = initial_index.min(self.steps.len() - 1);
        self.show_step(idx as isize, window, cx);
    }

    pub fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_running() {
            return;
        }
        self.show_step(self.current + 1, window, cx);
    }

    pub fn previous(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_running() || self.current <= 0 {
            return;
        }
        self.show_step(self.current - 1, window, cx);
    }

    /// 退出（exit / X / Esc / 遮罩点击）→ cleanup + cancelled。
    pub fn exit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_running() {
            return;
        }
        self.cleanup(cx);
        if let Some(cb) = self.on_cancelled.clone() {
            cb(window, cx);
        }
    }

    /// showStep 逐分支直译：越界 → cleanup + finished；目标失效 → 递归
    /// 跳步；补间/贴位决策；stepChanged 最后发。
    pub(crate) fn show_step(&mut self, index: isize, window: &mut Window, cx: &mut Context<Self>) {
        if index < 0 || index >= self.steps.len() as isize {
            self.cleanup(cx);
            if let Some(cb) = self.on_finished.clone() {
                cb(window, cx);
            }
            return;
        }
        let step = self.steps[index as usize].clone();
        let Some(hole) = tour_hole_rect(&step, &self.targets) else {
            // 目标失效或未显示，则跳过到下一步。
            self.show_step(index + 1, window, cx);
            return;
        };

        // 单窗应用：宿主窗口寻址/切换（Qt hostWindow）不建模。
        if self._intercept.is_none() {
            let weak = cx.weak_entity();
            self._intercept = Some(cx.intercept_keystrokes(move |event, window, cx| {
                enum Act {
                    Exit,
                    Next,
                    Prev,
                }
                let act = match event.keystroke.key.as_str() {
                    "escape" => Some(Act::Exit),
                    "right" | "down" => Some(Act::Next),
                    "left" | "up" => Some(Act::Prev),
                    "enter" | "space" => Some(Act::Next),
                    _ => None,
                };
                if let Some(act) = act {
                    cx.stop_propagation();
                    if let Some(tour) = weak.upgrade() {
                        tour.update(cx, |s, cx| match act {
                            Act::Exit => s.exit(window, cx),
                            Act::Next => s.next(window, cx),
                            Act::Prev => s.previous(window, cx),
                        });
                    }
                }
            }));
        }

        self.current = index;
        self.hole_to = Some(hole);
        self.radius_to = step.target_radius;
        self.placement = None;
        self.placement_key = None;

        // 补间决策（morphTo）：!animated 或无当前帧 → 直接贴位（渲染帧
        // placement 回写后即终态）；否则从当前插值帧补间到新步。
        let from = self.displayed_now();
        match (self.animated, from) {
            (true, Some((hole_f, card_f, radius_f, arrow_f))) => {
                self.epoch += 1;
                self.tween = Some(TourTween {
                    hole_from: hole_f,
                    card_from: card_f,
                    radius_from: radius_f,
                    arrow_from: arrow_f,
                    epoch: self.epoch,
                    started: Instant::now(),
                });
            }
            _ => {
                self.tween = None;
            }
        }

        cx.notify();
        if let Some(cb) = self.on_step_change.clone() {
            cb(index as usize, window, cx);
        }
    }

    pub(crate) fn cleanup(&mut self, cx: &mut Context<Self>) {
        self.current = -1;
        self.tween = None;
        self.hole_to = None;
        self.placement = None;
        self.placement_key = None;
        self._intercept = None;
        cx.notify();
    }
}

// ---------------------------------------------------------------------------
// 层元素
// ---------------------------------------------------------------------------

/// 漫游引导层（ExTour/TourMask 直译）。挂载在页面任意容器内；运行时经
/// `deferred(anchored)` 以窗口坐标铺满视口（teachingtip 同机制——独立
/// 命中链 + 弹层优先级）。目标捕获配方见模块文档。
#[derive(gpui_kit::IntoElement)]
pub struct Tour {
    id: ElementId,
    state: Entity<TourState>,
}

impl Tour {
    pub fn new(id: impl Into<ElementId>, state: &Entity<TourState>) -> Self {
        Self { id: id.into(), state: state.clone() }
    }
}

/// 渲染期快照（避免跨 update 借用）。
struct TourSnapshot {
    steps: Vec<TourStep>,
    current: isize,
    close_on_mask_click: bool,
    animated: bool,
    hole_to: Option<TeachingTipRect>,
    radius_to: f64,
    placement: Option<((f64, f64), TourArrow)>,
    placement_key: Option<(usize, u64, u64, u64)>,
    tween: Option<TourTween>,
    measured_h: Option<f32>,
}

/// 补间帧上下文（owns 全部捕获；动画闭包内零 cx 依赖——硬约束）。
struct FrameCtx {
    id: ElementId,
    entity: Entity<TourState>,
    step: TourStep,
    idx: usize,
    total: usize,
    hole_to: TeachingTipRect,
    radius_to: f64,
    card_pos: (f64, f64),
    arrow_to: TourArrow,
    tween: Option<TourTween>,
    card_w: f64,
    card_h: f64,
    vw: f64,
    vh: f64,
    colors: TourColors,
    close_on_mask: bool,
}

/// 主题色快照（render 期一次取齐；动画闭包内只读）。
#[derive(Clone, Copy)]
struct TourColors {
    dark: bool,
    bg: Hsla,
    border: Option<Hsla>,
    text: Hsla,
    glyph: Hsla,
    x_hover: Hsla,
    accent: Hsla,
    dots_inactive: Hsla,
}

impl TourColors {
    fn from(cx: &App) -> Self {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette();
        Self {
            dark,
            bg: if dark {
                DtkColor::from_rgba8(0x27, 0x27, 0x27, 0xFF)
            } else {
                DtkColor::from_rgba8(0xFB, 0xFB, 0xFD, 0xFF)
            }
            .to_hsla(),
            border: (!dark).then(|| {
                DtkColor::rgba(210.0 / 255.0, 210.0 / 255.0, 210.0 / 255.0, 160.0 / 255.0)
                    .to_hsla()
            }),
            text: p.q(ColorGroup::Normal, Role::WindowText).to_hsla(),
            glyph: p.q(ColorGroup::Normal, Role::ButtonText).to_hsla(),
            x_hover: generated_brush(
                p.q(ColorGroup::Normal, Role::Button),
                BrushRole::Button,
                BrushState::Hover,
                dark,
                p.q(ColorGroup::Normal, Role::Highlight),
            )
            .to_hsla(),
            accent: p.q(ColorGroup::Normal, Role::Highlight).to_hsla(),
            dots_inactive: if dark {
                DtkColor::from_rgba8(99, 99, 99, 0xFF).to_hsla()
            } else {
                DtkColor::from_rgba8(214, 214, 214, 0xFF).to_hsla()
            },
        }
    }
}

fn key_bits(v: f64) -> u64 {
    (v as f32).to_bits() as u64
}

impl FrameCtx {
    /// 展示帧值（p = eased 进度；tween 缺失 = 贴位终态）。
    fn display(&self, p: f64) -> (TeachingTipRect, f64, (f64, f64), TourArrow, (f64, f64)) {
        let (hole, radius, pos, arrow) = match &self.tween {
            Some(t) => (
                lerp_rect(&t.hole_from, &self.hole_to, p),
                lerp(t.radius_from, self.radius_to, p),
                (lerp(t.card_from.0, self.card_pos.0, p), lerp(t.card_from.1, self.card_pos.1, p)),
                // 过渡过半平滑切换箭头（QVariantAnimation valueChanged 段逐字）。
                if p >= 0.5 { self.arrow_to } else { t.arrow_from },
            ),
            None => (self.hole_to, self.radius_to, self.card_pos, self.arrow_to),
        };
        // 锚点 = 镂空中心 − 卡片位置（卡片盒坐标，喂三角钳制）。
        let anchor = (hole.center().0 - pos.0, hole.center().1 - pos.1);
        (hole, radius, pos, arrow, anchor)
    }
}

impl RenderOnce for Tour {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let entity = self.state.clone();
        let (snap, last_container) = {
            let st = entity.read(cx);
            (
                TourSnapshot {
                    steps: st.steps.clone(),
                    current: st.current,
                    close_on_mask_click: st.close_on_mask_click,
                    animated: st.animated,
                    hole_to: st.hole_to,
                    radius_to: st.radius_to,
                    placement: st.placement,
                    placement_key: st.placement_key,
                    tween: st.tween.clone(),
                    measured_h: st.current_step().and_then(|i| st.measured.get(&i).copied()),
                },
                st.last_container,
            )
        };
        if snap.current < 0 {
            return div().into_any_element();
        }
        let idx = snap.current as usize;
        let Some(step) = snap.steps.get(idx).cloned() else {
            return div().into_any_element();
        };
        let Some(hole_to) = snap.hole_to else {
            return div().into_any_element();
        };

        let vp = window.viewport_size();
        let (vw, vh) = (f64::from(vp.width), f64::from(vp.height));
        if last_container != Some((f32::from(vp.width), f32::from(vp.height))) {
            // 宿主 resize（Qt 事件过滤 Resize → syncTargetPosition）：镂空
            // 回读目标注册表、立即贴位（tween 取消）、卡片高缓存失效。
            entity.update(cx, |s, cx| {
                s.last_container = Some((f32::from(vp.width), f32::from(vp.height)));
                if s.is_running() {
                    if let Some(step) = s.steps.get(s.current as usize) {
                        if let Some(hole) = tour_hole_rect(step, &s.targets) {
                            s.hole_to = Some(hole);
                            s.radius_to = step.target_radius;
                        }
                    }
                    s.tween = None;
                    s.placement_key = None;
                    s.measured.clear();
                }
                cx.notify();
            });
        }

        let card_w = tour_card_width(vw);
        let card_w_f32 = card_w as f32;

        // 测量帧：卡片自然高未测 → 遮罩照画 + 0×0 裁剪容器内绝对定位
        // 自然宽卡片测高（menu/teachingtip 同款两阶段），量得后 defer 刷新。
        // 边距用 tween.arrow_from（无 tween = ArrowTop——Qt quirk：setContent
        // adjustSize 用上一步箭头方向的边距，见模块文档）。
        let Some(measured_h) = snap.measured_h else {
            let arrow_measure = snap
                .tween
                .as_ref()
                .map(|t| t.arrow_from)
                .unwrap_or(TourArrow::Top);
            let colors = TourColors::from(cx);
            let content = tour_card_content(
                &self.id,
                &entity,
                idx,
                snap.steps.len(),
                &step,
                colors,
            );
            let (pl, pt, pr, pb) = tour_content_padding(arrow_measure);
            let entity_measure = entity.clone();
            let idx_measure = idx;
            return div()
                .relative()
                .w_full()
                .h_full()
                .child(
                    div()
                        .relative()
                        .w(px(vw as f32))
                        .h(px(vh as f32))
                        .child(tour_mask_canvas(hole_to, snap.radius_to.max(0.0))),
                )
                .child(
                    div()
                        .w(px(0.))
                        .h(px(0.))
                        .overflow_hidden()
                        .on_children_prepainted(move |bounds, window, cx| {
                            if let Some(b) = bounds.first() {
                                let sh = f32::from(b.size.height);
                                if sh > 0.0 {
                                    entity_measure.update(cx, |s, _| {
                                        s.measured.insert(idx_measure, sh);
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
                                .w(px(card_w_f32))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .w_full()
                                        .pl(px(pl as f32))
                                        .pt(px(pt as f32))
                                        .pr(px(pr as f32))
                                        .pb(px(pb as f32))
                                        .gap(px(TOUR_LAYOUT_SPACING as f32))
                                        .child(content),
                                ),
                        ),
                )
                .into_any_element();
        };
        let card_h = f64::from(measured_h);

        // 定位帧：定位缓存键（步序、卡宽、容器）不匹配 → 重算贴位 + 回写
        // （Qt morphTo 的 CardPlacementResult）。
        let key = (idx, key_bits(card_w), key_bits(vw), key_bits(vh));
        let (card_pos, arrow_to) = if snap.placement_key == Some(key) {
            snap.placement.expect("定位缓存键命中即有贴位")
        } else {
            let placed = tour_card_placement(&hole_to, card_w, card_h, step.placement, vw, vh);
            entity.update(cx, |s, _| {
                s.placement = Some((placed.pos, placed.arrow));
                s.placement_key = Some(key);
                s.actual_placement = Some(step.placement);
                s.actual_arrow = Some(placed.arrow);
            });
            (placed.pos, placed.arrow)
        };

        let animated =
            snap.tween.is_some() && snap.animated && effective_ms(TOUR_TWEEN_MS, cx) > 0;
        let ctx = FrameCtx {
            id: self.id.clone(),
            entity,
            step,
            idx,
            total: snap.steps.len(),
            hole_to,
            radius_to: snap.radius_to.max(0.0),
            card_pos,
            arrow_to,
            tween: snap.tween.clone(),
            card_w,
            card_h,
            vw,
            vh,
            colors: TourColors::from(cx),
            close_on_mask: snap.close_on_mask_click,
        };

        // 定位帧容器：deferred(anchored) 窗口坐标铺满视口。
        let layer: AnyElement = if animated {
            let epoch = snap.tween.as_ref().expect("animated 即有 tween").epoch;
            div()
                .relative()
                .w(px(vw as f32))
                .h(px(vh as f32))
                .with_animation(
                    child_id(&ctx.id, format!("tween-{epoch}")),
                    Animation::new(ms(effective_ms(TOUR_TWEEN_MS, cx))).with_easing(ease_out_cubic),
                    move |el, t| {
                        let p = t as f64;
                        el.child(build_frame(&ctx, p))
                    },
                )
                .into_any_element()
        } else {
            div()
                .relative()
                .w(px(vw as f32))
                .h(px(vh as f32))
                .child(build_frame(&ctx, 1.0))
                .into_any_element()
        };

        div()
            .child(
                deferred(
                    anchored()
                        .position(point(px(0.), px(0.)))
                        .anchor(Anchor::TopLeft)
                        .child(layer),
                )
                .with_priority(TOUR_POPUP_PRIORITY)
                .into_any(),
            )
            .into_any_element()
    }
}

/// 展示帧（遮罩 + 镂空描边 + 卡片；一帧内全部几何由 p 决定）。
fn build_frame(ctx: &FrameCtx, p: f64) -> AnyElement {
    let (hole, radius, pos, arrow, anchor) = ctx.display(p);

    // 暗色镂空边缘白指引 1px（paintEvent 第 2 段）。
    let stroke_hole = ctx.colors.dark.then(|| {
        div()
            .absolute()
            .left(px(hole.x as f32))
            .top(px(hole.y as f32))
            .w(px(hole.w as f32))
            .h(px(hole.h as f32))
            .rounded(px(radius as f32))
            .border_1()
            .border_color(DtkColor::rgba(1.0, 1.0, 1.0, TOUR_HOLE_STROKE_ALPHA).to_hsla())
    });

    let card = tour_card(ctx, pos, arrow, anchor);

    // 轻关闭（mousePressEvent：closeOnMaskClick 且点不在镂空内 → exit）；
    // 遮罩层恒吞按（Qt 模态遮罩：点击不穿透）。
    let entity_mask = ctx.entity.clone();
    let close_on_mask = ctx.close_on_mask;
    div()
        .id(child_id(&ctx.id, "overlay"))
        .relative()
        .w(px(ctx.vw as f32))
        .h(px(ctx.vh as f32))
        .a11y_role(a11y::Role::Dialog)
        .a11y_id(a11y::id("tour", "mask"))
        .when(!ctx.step.title.is_empty(), |d| d.a11y_label(ctx.step.title.clone()))
        .child(tour_mask_canvas(hole, radius))
        .children(stroke_hole)
        .child(card)
        .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            let ex = f64::from(event.position.x);
            let ey = f64::from(event.position.y);
            let in_hole =
                ex >= hole.x && ex < hole.right() && ey >= hole.y && ey < hole.bottom();
            if close_on_mask && !in_hole {
                entity_mask.update(cx, |s, cx| s.exit(window, cx));
            }
        })
        .into_any_element()
}

/// 遮罩 + 镂空（偶奇填充单路径：整视口外矩形 − 圆角矩形子路径；
/// TourMask::paintEvent 第 1 段直译）。
fn tour_mask_canvas(hole: TeachingTipRect, radius: f64) -> AnyElement {
    let fill = DtkColor::rgba(0.0, 0.0, 0.0, TOUR_MASK_ALPHA).to_hsla();
    let hole = (hole.x, hole.y, hole.w, hole.h, radius);
    canvas(
        move |b, _, _| b,
        move |b, _, window, _| {
            let ox = f64::from(b.origin.x);
            let oy = f64::from(b.origin.y);
            let w = f64::from(b.size.width);
            let h = f64::from(b.size.height);
            let mut path = PathBuilder::fill();
            // 外矩形。
            path.move_to(point(px(ox as f32), px(oy as f32)));
            path.line_to(point(px((ox + w) as f32), px(oy as f32)));
            path.line_to(point(px((ox + w) as f32), px((oy + h) as f32)));
            path.line_to(point(px(ox as f32), px((oy + h) as f32)));
            path.close();
            // 镂空圆角矩形子路径（偶奇填充抵消）。
            let (hx, hy, hw, hh, hr) = hole;
            if hw > 0.0 && hh > 0.0 {
                add_rounded_rect(
                    &mut path,
                    ox + hx,
                    oy + hy,
                    hw,
                    hh,
                    hr.min(hw / 2.0).min(hh / 2.0),
                );
            }
            if let Ok(p) = path.build() {
                window.paint_path(p, fill);
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// 圆角矩形子路径（四段三次贝塞尔近似圆弧，顺时针）。
fn add_rounded_rect(path: &mut PathBuilder, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let p = |dx: f64, dy: f64| point(px((x + dx) as f32), px((y + dy) as f32));
    let (k, rr) = (KAPPA * r, r);
    path.move_to(p(rr, 0.0));
    path.line_to(p(w - rr, 0.0));
    path.cubic_bezier_to(p(w, rr), p(w - rr + k, 0.0), p(w, rr - k));
    path.line_to(p(w, h - rr));
    path.cubic_bezier_to(p(w, h - rr), p(w, h - rr + k), p(w - rr + k, h));
    path.line_to(p(rr, h));
    path.cubic_bezier_to(p(0.0, h - rr), p(rr - k, h), p(0.0, h - rr + k));
    path.line_to(p(0.0, rr));
    path.cubic_bezier_to(p(rr, 0.0), p(0.0, rr - k), p(rr - k, 0.0));
    path.close();
}

/// 卡片（TourCard）：阴影 5 环 + 箭头三角 canvas + 体（圆角 5、底色、
/// 亮色描边）+ 内容栈。
fn tour_card(ctx: &FrameCtx, pos: (f64, f64), arrow: TourArrow, anchor: (f64, f64)) -> AnyElement {
    let (card_w, card_h) = (ctx.card_w, ctx.card_h);
    let colors = ctx.colors;

    // 箭头三角（底色填充 + 两斜边描边；暗色无描边）。锚钳在体坐标域。
    let tri = tour_tail_tri(arrow, card_w, card_h, anchor);
    let tri_canvas = tri.map(|t| {
        let (tw, th) = t.canvas_size();
        let fill = colors.bg;
        let line = colors.border;
        let (a, tip, b) = (t.a, t.tip, t.b);
        canvas(
            move |bounds, _, _| bounds,
            move |bounds, _, window, _| {
                let ox = f64::from(bounds.origin.x);
                let oy = f64::from(bounds.origin.y);
                let at = |p: (f64, f64)| point(px((ox + p.0) as f32), px((oy + p.1) as f32));
                let mut fill_path = PathBuilder::fill();
                fill_path.move_to(at(a));
                fill_path.line_to(at(tip));
                fill_path.line_to(at(b));
                fill_path.close();
                if let Ok(p) = fill_path.build() {
                    window.paint_path(p, fill);
                }
                if let Some(line) = line {
                    // 开放路径：两斜边，底边不描（参照联合路径逐字）。
                    let mut line_path = PathBuilder::stroke(px(1.0));
                    line_path.move_to(at(a));
                    line_path.line_to(at(tip));
                    line_path.line_to(at(b));
                    if let Ok(p) = line_path.build() {
                        window.paint_path(p, line);
                    }
                }
            },
        )
        .absolute()
        .left(px(t.origin.0 as f32))
        .top(px(t.origin.1 as f32))
        .w(px(tw as f32))
        .h(px(th as f32))
    });

    // 体矩形 + 内容边距（箭头侧 +triH）。
    let (bx, by, bw, bh) = tour_card_body(arrow, card_w, card_h);
    let (pl, pt, pr, pb) = tour_content_padding(arrow);
    let content = tour_card_content(&ctx.id, &ctx.entity, ctx.idx, ctx.total, &ctx.step, colors);

    div()
        .id(child_id(&ctx.id, "card"))
        .absolute()
        .left(px(pos.0 as f32))
        .top(px(pos.1 as f32))
        .w(px(card_w as f32))
        .h(px(card_h as f32))
        // 卡片体吞按（Qt 卡为不透件；缺省 ignore 冒泡至 mask 的 quirk
        // 不复刻——见差异区）。
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .shadow(tour_shadow_layers(colors.dark))
        .children(tri_canvas)
        .child(
            div()
                .absolute()
                .left(px(bx as f32))
                .top(px(by as f32))
                .w(px(bw as f32))
                .h(px(bh as f32))
                .rounded(px(TOUR_CARD_RADIUS as f32))
                .bg(colors.bg)
                .when_some(colors.border, |d, c| d.border_1().border_color(c))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .h_full()
                        .overflow_hidden()
                        .pl(px(pl as f32))
                        .pt(px(pt as f32))
                        .pr(px(pr as f32))
                        .pb(px(pb as f32))
                        .gap(px(TOUR_LAYOUT_SPACING as f32))
                        .child(content),
                ),
        )
        .into_any_element()
}

/// 卡片内容栈（构造器布局树直译）：header（标题 bold 14px + 关闭钮
/// 26×26，行距 8）→ 描述 12px → footer（圆点指示器 + stretch +
/// [上一步][下一步(accent)]，上边距 8、间距 14）。行间 gap 由外层给。
fn tour_card_content(
    id: &ElementId,
    entity: &Entity<TourState>,
    idx: usize,
    total: usize,
    step: &TourStep,
    colors: TourColors,
) -> AnyElement {
    // header：标题（bold 14px，可折行）+ 关闭钮（AlignTop）。
    let x_id = child_id(id, "close-x");
    let entity_close = entity.clone();
    let x_hover = colors.x_hover;
    let close_btn = div()
        .id(x_id)
        .relative()
        .w(px(TOUR_CLOSE_SIZE as f32))
        .h(px(TOUR_CLOSE_SIZE as f32))
        .flex_shrink_0()
        .self_start()
        .rounded(px(4.))
        .cursor_pointer()
        // autoRaise hover subtle 底（样式细化——动画闭包无 cx，flags 读法
        // 不可用，见差异区）。
        .hover(move |mut s| {
            s.background = Some(x_hover.into());
            s
        })
        .a11y_role(a11y::Role::Button)
        .a11y_id(a11y::id("tour", "close"))
        .a11y_label_key(a11y::KEY_TOUR_CLOSE)
        .on_click(move |_, window, cx| {
            entity_close.update(cx, |s, cx| s.exit(window, cx));
        })
        .child(canvas_x_glyph(colors.glyph));

    let header = div()
        .flex()
        .flex_row()
        .gap(px(TOUR_HEADER_SPACING as f32))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(TOUR_TITLE_PX))
                .font_weight(FontWeight::BOLD)
                .text_color(colors.text)
                .child(step.title.clone()),
        )
        .child(close_btn);

    // 描述（QLabel word wrap；gpui 折行内建）。
    let desc = div()
        .text_size(px(TOUR_DESC_PX))
        .text_color(colors.text)
        .child(step.description.clone());

    // footer：圆点 + stretch + prev/next（setContent 逐字）。
    let entity_prev = entity.clone();
    let entity_next = entity.clone();
    let mut footer = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(TOUR_FOOTER_SPACING as f32));
    footer = footer.child(tour_dots(id, idx, total, colors));
    footer = footer.child(div().flex_1());
    if idx > 0 {
        footer = footer.child(
            PushButton::new(child_id(id, "prev"), i18n::t(KEY_PREV)).on_click(
                move |_, window, cx| {
                    entity_prev.update(cx, |s, cx| s.previous(window, cx));
                },
            ),
        );
    }
    let next_text = if idx + 1 == total {
        i18n::t(KEY_FINISH)
    } else {
        i18n::t(KEY_NEXT)
    };
    footer = footer.child(
        PushButton::suggest(child_id(id, "next"), next_text).on_click(move |_, window, cx| {
            entity_next.update(cx, |s, cx| s.next(window, cx));
        }),
    );

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(TOUR_LAYOUT_SPACING as f32))
        .child(header)
        .child(desc)
        .child(div().pt(px(TOUR_FOOTER_TOP_GAP as f32)).child(footer))
        .into_any_element()
}

/// X 字形 canvas（ChromeClose @10px 字形近似：中心 ±3.5 对角双线，
/// 笔宽 1.2 圆帽）。
fn canvas_x_glyph(glyph: Hsla) -> AnyElement {
    canvas(
        |b, _, _| b,
        move |b, _, window, _| {
            let ox = f64::from(b.origin.x);
            let oy = f64::from(b.origin.y);
            let bw = f64::from(b.size.width);
            let bh = f64::from(b.size.height);
            let cxp = ox + bw / 2.0;
            let cyp = oy + bh / 2.0;
            let mut path = PathBuilder::stroke(px(1.2));
            let segs = [
                (cxp - 3.5, cyp - 3.5, cxp + 3.5, cyp + 3.5),
                (cxp + 3.5, cyp - 3.5, cxp - 3.5, cyp + 3.5),
            ];
            for (x0, y0, x1, y1) in segs {
                path.move_to(point(px(x0 as f32), px(y0 as f32)));
                path.line_to(point(px(x1 as f32), px(y1 as f32)));
            }
            if let Ok(p) = path.build() {
                window.paint_path(p, glyph);
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// 圆点指示器（TourDotsIndicator 直译）：槽宽 8、激活点 10 同心放大
/// （left −1）、非激活半径 4；宽 = tour_dots_width(total)。
fn tour_dots(id: &ElementId, current: usize, total: usize, colors: TourColors) -> AnyElement {
    let mut row = div()
        .id(child_id(id, "dots"))
        .relative()
        .w(px(tour_dots_width(total) as f32))
        .h(px(TOUR_DOTS_HEIGHT as f32))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .gap(px(TOUR_DOTS_SPACING as f32))
        .pl(px(TOUR_DOTS_PADDING_H as f32))
        .a11y_role(a11y::Role::Label)
        .a11y_id(a11y::id("tour", "dots"))
        .a11y_label(a11y::label_with(
            a11y::KEY_TOUR_STEP,
            &[("index", (current + 1).to_string()), ("total", total.to_string())],
        ));
    for i in 0..total {
        let active = i == current;
        let size = if active { TOUR_DOTS_ACTIVE_SIZE } else { TOUR_DOTS_SIZE };
        let dot_color = if active { colors.accent } else { colors.dots_inactive };
        row = row.child(
            div()
                .relative()
                .w(px(TOUR_DOTS_SIZE as f32))
                .h(px(TOUR_DOTS_HEIGHT as f32))
                .flex_shrink_0()
                .child(
                    div()
                        .absolute()
                        .left(px(if active { -1.0 } else { 0.0 }))
                        .top(px((TOUR_DOTS_HEIGHT - size) as f32 / 2.0))
                        .w(px(size as f32))
                        .h(px(size as f32))
                        .rounded_full()
                        .bg(dot_color),
                ),
        );
    }
    row.into_any_element()
}

// ---------------------------------------------------------------------------
// 单测（几何/定位纯函数）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::size;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> TeachingTipRect {
        TeachingTipRect::new(x, y, w, h)
    }

    #[test]
    fn placement_auto_prefers_bottom() {
        // 宽敞容器：Auto 恒 Bottom（首见胜）。
        let placed = tour_card_placement(&rect(100.0, 100.0, 200.0, 100.0), 320.0, 200.0, TourStepPlacement::Auto, 800.0, 600.0);
        assert_eq!(placed.arrow, TourArrow::Top);
        assert_eq!(placed.pos, (40.0, 206.0)); // x = 200−160、y = 200+6
    }

    #[test]
    fn placement_auto_fallback_chain() {
        // 贴底目标：Bottom 无空间 → Top。
        let placed = tour_card_placement(&rect(100.0, 500.0, 200.0, 80.0), 320.0, 200.0, TourStepPlacement::Auto, 800.0, 600.0);
        assert_eq!(placed.arrow, TourArrow::Bottom);
        assert!((placed.pos.1 - (500.0 - 6.0 - 200.0)).abs() < 1e-9);

        // 垂直都放不下、水平充裕 → Right（箭头 Left）。
        let placed = tour_card_placement(&rect(100.0, 200.0, 350.0, 200.0), 320.0, 200.0, TourStepPlacement::Auto, 800.0, 600.0);
        assert_eq!(placed.arrow, TourArrow::Left);
        assert!((placed.pos.0 - (450.0 + 6.0)).abs() < 1e-9);
        assert!((placed.pos.1 - 200.0).abs() < 1e-9);
    }

    #[test]
    fn placement_flip_on_overflow() {
        // preferred Top 但上方无空间、下方有 → 翻 Bottom。
        let placed = tour_card_placement(&rect(100.0, 60.0, 200.0, 100.0), 320.0, 200.0, TourStepPlacement::Top, 800.0, 600.0);
        assert_eq!(placed.arrow, TourArrow::Top); // 卡片落到目标下方 → 箭头朝上

        // preferred Right 但右侧无空间、左侧有 → 翻 Left。
        let placed = tour_card_placement(&rect(600.0, 100.0, 100.0, 100.0), 320.0, 200.0, TourStepPlacement::Right, 800.0, 600.0);
        assert_eq!(placed.arrow, TourArrow::Right);
    }

    #[test]
    fn placement_keeps_preferred_when_neither_fits() {
        // 两侧都放不下 → 保持 preferred 并钳入安全边距。
        let placed = tour_card_placement(&rect(200.0, 100.0, 400.0, 400.0), 320.0, 200.0, TourStepPlacement::Top, 800.0, 600.0);
        assert_eq!(placed.arrow, TourArrow::Bottom);
        assert_eq!(placed.pos.1, 16.0); // y 钳 margin
        assert!((placed.pos.0 - 240.0).abs() < 1e-9); // 切向居中不钳
    }

    #[test]
    fn placement_clamps_tangential() {
        // 左缘目标：切向 x 钳到 margin。
        let placed = tour_card_placement(&rect(10.0, 100.0, 120.0, 60.0), 320.0, 200.0, TourStepPlacement::Bottom, 800.0, 600.0);
        assert_eq!(placed.pos.0, 16.0);
        assert_eq!(placed.arrow, TourArrow::Top);
    }

    #[test]
    fn card_width_clamp() {
        assert_eq!(tour_card_width(1000.0), 500.0);
        assert_eq!(tour_card_width(500.0), 468.0); // qMax(320, 468)
        assert_eq!(tour_card_width(300.0), 320.0); // qMax(320, 268)
    }

    #[test]
    fn dots_width_matrix() {
        assert_eq!(tour_dots_width(0), 24.0);
        assert_eq!(tour_dots_width(1), 24.0); // round(12+8)=20 → max 24
        assert_eq!(tour_dots_width(2), 38.0); // 12+16+10
        assert_eq!(tour_dots_width(5), 92.0); // 12+40+40
    }

    #[test]
    fn dots_cx_slots() {
        assert_eq!(tour_dots_cx(0), 10.0);
        assert_eq!(tour_dots_cx(2), 46.0); // 6+4+2×18
    }

    #[test]
    fn shadow_layers_five_rings() {
        let dark = tour_shadow_layers(true);
        let light = tour_shadow_layers(false);
        assert_eq!(dark.len(), 5);
        assert_eq!(light.len(), 5);
        // 外环在前；外环 spread = 4 + (1.5+2.0)/2 = 5.75。
        assert!((f32::from(dark[0].spread_radius) - 5.75).abs() < 1e-3);
        assert!((f32::from(dark[4].spread_radius) - 0.75).abs() < 1e-3);
        // α 差：暗外环 α22 大于亮外环 α16。
        assert!(dark[0].color.a > light[0].color.a);
    }

    #[test]
    fn tail_tri_top_geometry() {
        // ArrowTop：锚 (50, −30)（镂空中心在卡片上方），钳域 [13, 307]。
        let tri = tour_tail_tri(TourArrow::Top, 320.0, 200.0, (50.0, -30.0)).expect("有三角");
        assert_eq!(tri.origin, (42.0, 0.0));
        assert_eq!(tri.a, (0.0, 8.0));
        assert_eq!(tri.tip, (8.0, 0.0));
        assert_eq!(tri.b, (16.0, 8.0));
        assert_eq!(tri.canvas_size(), (16.0, 8.0));

        // 锚钳：锚 x=2 → 钳到 13。
        let tri = tour_tail_tri(TourArrow::Top, 320.0, 200.0, (2.0, 0.0)).expect("有三角");
        assert_eq!(tri.origin, (5.0, 0.0));
    }

    #[test]
    fn tail_tri_side_variants() {
        // ArrowLeft：竖三角 8×16，锚 y 钳域 [13, h−13]；锚 y=200 → 钳 187。
        let tri = tour_tail_tri(TourArrow::Left, 320.0, 200.0, (-100.0, 200.0)).expect("有三角");
        assert_eq!(tri.origin, (0.0, 179.0));
        assert_eq!(tri.canvas_size(), (8.0, 16.0));

        // ArrowRight：体右沿。
        let tri = tour_tail_tri(TourArrow::Right, 320.0, 200.0, (400.0, 50.0)).expect("有三角");
        assert_eq!(tri.origin, (312.0, 42.0));

        // ArrowNone → 无三角。
        assert!(tour_tail_tri(TourArrow::None, 320.0, 200.0, (0.0, 0.0)).is_none());
    }

    #[test]
    fn body_and_padding_by_arrow() {
        assert_eq!(tour_card_body(TourArrow::Top, 320.0, 200.0), (0.0, 8.0, 320.0, 192.0));
        assert_eq!(tour_card_body(TourArrow::Left, 320.0, 200.0), (8.0, 0.0, 312.0, 200.0));
        assert_eq!(tour_card_body(TourArrow::None, 320.0, 200.0), (0.0, 0.0, 320.0, 200.0));
        assert_eq!(tour_content_padding(TourArrow::Top), (22.0, 28.0, 22.0, 20.0));
        assert_eq!(tour_content_padding(TourArrow::Right), (22.0, 20.0, 30.0, 20.0));
        assert_eq!(tour_content_padding(TourArrow::None), (22.0, 20.0, 22.0, 20.0));
    }

    #[test]
    fn hole_rect_expands_by_margin() {
        let mut targets = HashMap::new();
        targets.insert(
            "a".into(),
            Bounds {
                origin: point(px(10.), px(20.)),
                size: size(px(100.), px(50.)),
            },
        );
        let step = TourStep::new("a", "t", "d");
        let hole = tour_hole_rect(&step, &targets).expect("目标已注册");
        assert_eq!((hole.x, hole.y, hole.w, hole.h), (4.0, 16.0, 112.0, 58.0));

        // 未注册 → None（跳步语义）。
        let step = TourStep::new("missing", "t", "d");
        assert!(tour_hole_rect(&step, &targets).is_none());
    }
}
