//! 互动动效组件（M14）——参考 UI Moments（github.com/guanmo-ai/ui-moments，
//! MIT）的一组可复用微交互；交互模型与视觉为本项目在 GPUI 上的独立实现。
//!
//! 设计目标与既有 motion 契约一致：
//! - **全局开关**：[`crate::motion::set_enabled`] + `App::reduce_motion()`；
//!   任一关闭时组件直接渲染终态，不启动后台节拍。
//! - **静止不耗帧**：交互触发的本地 `16ms` 节拍在有物理量未收敛时运行，
//!   收敛/结束立即停机；没有常驻 tick。
//! - **可中断**：弹簧保留位置与速度，目标改写直接重定向。
//! - **纯函数可测**：几何/缓动/物理步进拆成纯函数，单测覆盖边界与收敛。
//!
//! 组件列表：
//! - [`InkSwitch`]：墨滴开关——圆点从旋钮处晕开填满轨道 + 三枚飞溅水滴；
//! - [`LikeBurst`]：点赞爆发——心形弹跳 + 光环扩散 + 八向星火 + 数字滚动；
//! - [`CopyButton`]：复制按钮——剪贴板缩小退场、对勾描线揭示 + 文案上滑；
//! - [`HoldConfirm`]：长按确认——按住 1.1s 填充推进，提前松手弹簧回退，
//!   完成后收起为圆形对勾；
//! - [`RipplePad`]：涟漪画板——按下出现种子点（按住越久越大），松手放三圈
//!   同心涟漪；
//! - [`TideProgress`]：潮汐进度——点击 +25%，液面弹簧 + 波浪倾斜/振幅随速度
//!   变化，双层水位分别给文字上色。

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, Context, Corners, Edges, ElementId, Entity, FontWeight,
    LineCap, LineJoin, MouseButton, MouseDownEvent, PathBuilder, PathStyle, Pixels, RenderOnce,
    SharedString, SpringConfig, SpringState, StrokeOptions, Window, canvas, div, hsla, point, px,
    quad, size, transparent_black,
};

use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};
use crate::motion;

/// 本地节拍间隔（毫秒；≈60fps）。
pub const MOMENT_TICK_MS: u64 = 16;
/// 每拍固定步长（秒）。
pub const MOMENT_TICK_DT: f32 = 1.0 / 60.0;

// ---------------------------------------------------------------------------
// 公共：节拍门 + 颜色/绘制辅助
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Copy)]
struct Ticker {
    running: bool,
    epoch: u64,
}

/// 带本地节拍的互动状态：事件方法内调用 [`MomentAnim::ensure_tick`]。
trait MomentAnim: Sized + 'static {
    fn ticker_mut(&mut self) -> &mut Ticker;
    /// 是否仍需下一拍（纯判定，不产生副作用）。
    fn wants_tick(&self) -> bool;
    /// 推进一帧；可顺带更新状态并整理收敛。
    fn tick(&mut self, dt: f32, cx: &mut Context<Self>);

    fn ensure_tick(&mut self, cx: &mut Context<Self>) {
        let active = self.wants_tick();
        if active && !self.ticker_mut().running {
            let t = self.ticker_mut();
            t.running = true;
            t.epoch = t.epoch.wrapping_add(1);
            let epoch = t.epoch;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(MOMENT_TICK_MS))
                        .await;
                    let keep = this.update(cx, |s: &mut Self, cx| {
                        {
                            let t = s.ticker_mut();
                            if !t.running || t.epoch != epoch {
                                return false;
                            }
                        }
                        s.tick(MOMENT_TICK_DT, cx);
                        if s.wants_tick() {
                            cx.notify();
                            true
                        } else {
                            s.ticker_mut().running = false;
                            false
                        }
                    });
                    if !matches!(keep, Ok(true)) {
                        break;
                    }
                }
            })
            .detach();
        } else if !active {
            self.ticker_mut().running = false;
        }
    }
}

fn with_alpha(mut c: gpui_kit::Hsla, a: f32) -> gpui_kit::Hsla {
    c.a = (c.a * a).clamp(0.0, 1.0);
    c
}

fn mix_hsla(a: gpui_kit::Hsla, b: gpui_kit::Hsla, t: f32) -> gpui_kit::Hsla {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    // 色相走最短弧，避免红→蓝绕一圈。
    let mut dh = b.h - a.h;
    if dh > 0.5 {
        dh -= 1.0;
    } else if dh < -0.5 {
        dh += 1.0;
    }
    gpui_kit::Hsla {
        h: (a.h + dh * t).rem_euclid(1.0),
        s: lerp(a.s, b.s),
        l: lerp(a.l, b.l),
        a: lerp(a.a, b.a),
    }
}

fn fill_rect(window: &mut Window, x: f32, y: f32, w: f32, h: f32, r: f32, color: gpui_kit::Hsla) {
    if w <= 0.0 || h <= 0.0 || color.a <= 0.001 {
        return;
    }
    window.paint_quad(quad(
        Bounds::new(point(px(x), px(y)), size(px(w), px(h))),
        Corners::all(px(r.max(0.0).min(w * 0.5).min(h * 0.5))),
        color,
        Edges::all(px(0.0)),
        transparent_black(),
        BorderStyle::default(),
    ));
}

fn stroke_rect(
    window: &mut Window,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    width: f32,
    color: gpui_kit::Hsla,
) {
    if w <= 0.0 || h <= 0.0 || width <= 0.0 || color.a <= 0.001 {
        return;
    }
    window.paint_quad(quad(
        Bounds::new(point(px(x), px(y)), size(px(w), px(h))),
        Corners::all(px(r.max(0.0).min(w * 0.5).min(h * 0.5))),
        transparent_black(),
        Edges::all(px(width)),
        color,
        BorderStyle::default(),
    ));
}

fn fill_circle(window: &mut Window, cx: f32, cy: f32, r: f32, color: gpui_kit::Hsla) {
    fill_rect(window, cx - r, cy - r, r * 2.0, r * 2.0, r, color);
}

fn fill_ellipse(window: &mut Window, cx: f32, cy: f32, rx: f32, ry: f32, color: gpui_kit::Hsla) {
    if rx <= 0.0 || ry <= 0.0 || color.a <= 0.001 {
        return;
    }
    let k = 0.552_284_8;
    let mut b = PathBuilder::fill();
    b.move_to(point(px(cx + rx), px(cy)));
    b.cubic_bezier_to(
        point(px(cx), px(cy + ry)),
        point(px(cx + rx), px(cy + k * ry)),
        point(px(cx + k * rx), px(cy + ry)),
    );
    b.cubic_bezier_to(
        point(px(cx - rx), px(cy)),
        point(px(cx - k * rx), px(cy + ry)),
        point(px(cx - rx), px(cy + k * ry)),
    );
    b.cubic_bezier_to(
        point(px(cx), px(cy - ry)),
        point(px(cx - rx), px(cy - k * ry)),
        point(px(cx - k * rx), px(cy - ry)),
    );
    b.cubic_bezier_to(
        point(px(cx + rx), px(cy)),
        point(px(cx + k * rx), px(cy - ry)),
        point(px(cx + rx), px(cy - k * ry)),
    );
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn stroke_style(width: f32) -> PathStyle {
    PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        miter_limit: 4.0,
    })
}

fn stroke_polyline(window: &mut Window, pts: &[(f32, f32)], width: f32, color: gpui_kit::Hsla) {
    if pts.len() < 2 || color.a <= 0.001 {
        return;
    }
    let mut b = PathBuilder::stroke(px(width)).with_style(stroke_style(width));
    b.move_to(point(px(pts[0].0), px(pts[0].1)));
    for &(x, y) in &pts[1..] {
        b.line_to(point(px(x), px(y)));
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn fill_polygon(window: &mut Window, pts: &[(f32, f32)], color: gpui_kit::Hsla) {
    if pts.len() < 3 || color.a <= 0.001 {
        return;
    }
    let mut b = PathBuilder::fill();
    b.move_to(point(px(pts[0].0), px(pts[0].1)));
    for &(x, y) in &pts[1..] {
        b.line_to(point(px(x), px(y)));
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

/// 双轮廓填充（EvenOdd）：outer △ inner = outer \ inner，用于绘制裁剪后的波前环。
fn fill_polygon_ring(
    window: &mut Window,
    outer: &[(f32, f32)],
    inner: &[(f32, f32)],
    color: gpui_kit::Hsla,
) {
    if outer.len() < 3 || color.a <= 0.001 {
        return;
    }
    let mut b = PathBuilder::fill();
    b.move_to(point(px(outer[0].0), px(outer[0].1)));
    for &(x, y) in &outer[1..] {
        b.line_to(point(px(x), px(y)));
    }
    b.close();
    if inner.len() >= 3 {
        b.move_to(point(px(inner[0].0), px(inner[0].1)));
        for &(x, y) in &inner[1..] {
            b.line_to(point(px(x), px(y)));
        }
        b.close();
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn stroke_circle(window: &mut Window, cx: f32, cy: f32, r: f32, width: f32, color: gpui_kit::Hsla) {
    if r <= 0.0 || color.a <= 0.001 {
        return;
    }
    let mut b = PathBuilder::stroke(px(width)).with_style(stroke_style(width));
    b.move_to(point(px(cx + r), px(cy)));
    b.arc_to(point(px(r), px(r)), px(0.0), false, true, point(px(cx), px(cy + r)));
    b.arc_to(point(px(r), px(r)), px(0.0), false, true, point(px(cx - r), px(cy)));
    b.arc_to(point(px(r), px(r)), px(0.0), false, true, point(px(cx), px(cy - r)));
    b.arc_to(point(px(r), px(r)), px(0.0), false, true, point(px(cx + r), px(cy)));
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn step_spring(
    pos: &mut f32,
    vel: &mut f32,
    target: f32,
    config: SpringConfig,
    dt: f32,
) -> bool {
    if config.is_settled(
        SpringState {
            position: *pos,
            velocity: *vel,
        },
        target,
        0.001,
    ) {
        *pos = target;
        *vel = 0.0;
        return true;
    }
    let next = config.step(
        SpringState {
            position: *pos,
            velocity: *vel,
        },
        target,
        dt,
    );
    *pos = next.position;
    *vel = next.velocity;
    false
}

// ===========================================================================
// 1. InkSwitch（墨滴开关）
// ===========================================================================

/// 墨滴开关尺寸（逻辑像素）。
pub const INK_SWITCH_SIZE: (f32, f32) = (84.0, 46.0);
/// 旋钮直径。
pub const INK_KNOB_DIAMETER: f32 = 36.0;
/// 关闭时旋钮左缘 / 开启时旋钮左缘。
pub const INK_KNOB_OFF_X: f32 = 5.0;
pub const INK_KNOB_ON_X: f32 = 43.0;
/// 墨滴填满时的圆半径（需覆盖 84×46 整个胶囊）。
pub const INK_FILL_ON_RADIUS: f32 = 80.0;

/// 旋钮横向目标位置。
pub fn ink_knob_x(checked: bool) -> f32 {
    if checked { INK_KNOB_ON_X } else { INK_KNOB_OFF_X }
}

/// 墨滴填充圆目标半径。
pub fn ink_fill_radius(checked: bool) -> f32 {
    if checked { INK_FILL_ON_RADIUS } else { 0.0 }
}

/// 旋钮挤压关键帧（t∈0..=1）：1 → (1.3,.84) → (.94,1.06) → 1。
pub fn ink_squash(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    const KEYS: [(f32, f32, f32); 4] = [
        (0.0, 1.0, 1.0),
        (0.32, 1.3, 0.84),
        (0.68, 0.94, 1.06),
        (1.0, 1.0, 1.0),
    ];
    for w in KEYS.windows(2) {
        let (t0, sx0, sy0) = w[0];
        let (t1, sx1, sy1) = w[1];
        if t <= t1 {
            let k = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return (sx0 + (sx1 - sx0) * k, sy0 + (sy1 - sy0) * k);
        }
    }
    (1.0, 1.0)
}

/// 胶囊形轨道（左半圆 + 右半圆 + 上下直边）采样点（顺时针即可，内部统一按有向面积校正）。
fn stadium_polygon(w: f32, h: f32) -> Vec<(f32, f32)> {
    let r = h * 0.5;
    let cy = h * 0.5;
    let lcx = r;
    let rcx = w - r;
    let mut pts = Vec::with_capacity(64);
    let seg = 16;
    // 左半圆：从底 (π/2) 到顶 (3π/2)（经左侧 π）
    for i in 0..=seg {
        let a = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / seg as f32;
        pts.push((lcx + r * a.cos(), cy + r * a.sin()));
    }
    // 右半圆：从顶 (-π/2) 到底 (π/2)
    for i in 0..=seg {
        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / seg as f32;
        pts.push((rcx + r * a.cos(), cy + r * a.sin()));
    }
    pts
}

fn polygon_signed_area(pts: &[(f32, f32)]) -> f32 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..n {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % n];
        sum += x0 * y1 - x1 * y0;
    }
    sum * 0.5
}

fn cross2(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

fn clip_convex(subject: &[(f32, f32)], clip: &[(f32, f32)]) -> Vec<(f32, f32)> {
    if subject.len() < 3 || clip.len() < 3 {
        return Vec::new();
    }
    let mut clip = clip.to_vec();
    if polygon_signed_area(&clip) < 0.0 {
        clip.reverse();
    }
    let mut out = subject.to_vec();
    for i in 0..clip.len() {
        let a = clip[i];
        let b = clip[(i + 1) % clip.len()];
        let input = out;
        out = Vec::new();
        if input.is_empty() {
            break;
        }
        let mut prev = *input.last().unwrap();
        let mut prev_in = cross2(a, b, prev) >= -1e-4;
        for &cur in &input {
            let cur_in = cross2(a, b, cur) >= -1e-4;
            if cur_in != prev_in {
                let d1 = cross2(a, b, prev);
                let d2 = cross2(a, b, cur);
                let denom = d1 - d2;
                if denom.abs() > 1e-6 {
                    let k = (d1 / denom).clamp(0.0, 1.0);
                    out.push((prev.0 + (cur.0 - prev.0) * k, prev.1 + (cur.1 - prev.1) * k));
                }
            }
            if cur_in {
                out.push(cur);
            }
            prev = cur;
            prev_in = cur_in;
        }
    }
    out
}

/// 墨滴圆 ∩ 轨道胶囊多边形（局部坐标，原点 = 开关左上角）。
pub fn ink_clip_polygon(
    center_x: f32,
    center_y: f32,
    radius: f32,
    w: f32,
    h: f32,
) -> Vec<(f32, f32)> {
    if radius <= 0.5 {
        return Vec::new();
    }
    let circle: Vec<(f32, f32)> = (0..48)
        .map(|i| {
            let a = i as f32 / 48.0 * std::f32::consts::TAU;
            (center_x + radius * a.cos(), center_y + radius * a.sin())
        })
        .collect();
    let stadium = stadium_polygon(w, h);
    clip_convex(&circle, &stadium)
}

/// 圆角矩形凸多边形采样（用于「圆 ∩ 圆角矩形」裁剪）。
fn rounded_rect_polygon(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<(f32, f32)> {
    let r = r.max(0.0).min(w * 0.5).min(h * 0.5);
    let mut pts = Vec::with_capacity(40);
    let seg = 6;
    // 四个角的圆弧，顺时针依次采样（内部按有向面积校正方向）。
    let corners = [
        (x + r, y + r, std::f32::consts::PI, 1.5 * std::f32::consts::PI),
        (x + w - r, y + r, 1.5 * std::f32::consts::PI, 2.0 * std::f32::consts::PI),
        (x + w - r, y + h - r, 0.0, std::f32::consts::FRAC_PI_2),
        (x + r, y + h - r, std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
    ];
    for (cx, cy, a0, a1) in corners {
        for i in 0..=seg {
            let a = a0 + (a1 - a0) * i as f32 / seg as f32;
            pts.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    pts
}

/// 墨滴/涟漪圆 ∩ 圆角矩形（局部坐标原点 = 矩形左上角）。
pub(crate) fn clip_disc_round_rect(
    center_x: f32,
    center_y: f32,
    radius: f32,
    w: f32,
    h: f32,
    corner_radius: f32,
) -> Vec<(f32, f32)> {
    if radius <= 0.5 || w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    let circle: Vec<(f32, f32)> = (0..48)
        .map(|i| {
            let a = i as f32 / 48.0 * std::f32::consts::TAU;
            (center_x + radius * a.cos(), center_y + radius * a.sin())
        })
        .collect();
    let rect = rounded_rect_polygon(0.0, 0.0, w, h, corner_radius);
    clip_convex(&circle, &rect)
}

/// 按压反馈（水墨晕染）时长（秒）。
pub const PRESS_RIPPLE_SECS: f32 = 0.48;

/// 单枚按压墨滴：局部坐标 + 已播放时长。
#[derive(Clone, Copy, Debug)]
pub(crate) struct InkPulse {
    pub x: f32,
    pub y: f32,
    pub elapsed: f32,
    pub duration: f32,
}

#[derive(Default)]
pub(crate) struct PressRippleState {
    pulses: Vec<InkPulse>,
    ticker: Ticker,
}

impl MomentAnim for PressRippleState {
    fn ticker_mut(&mut self) -> &mut Ticker {
        &mut self.ticker
    }
    fn wants_tick(&self) -> bool {
        !self.pulses.is_empty()
    }
    fn tick(&mut self, dt: f32, cx: &mut Context<Self>) {
        if !motion::enabled(cx) {
            self.pulses.clear();
            return;
        }
        for p in self.pulses.iter_mut() {
            p.elapsed += dt;
        }
        self.pulses.retain(|p| p.elapsed < p.duration);
    }
}

/// 基础控件共用的按压反馈层：按下时从指针位置晕开一团墨色，
/// 裁剪在控件圆角矩形内；静止不绘制任何像素（不破坏静态 oracle）。
pub(crate) struct PressRipple {
    state: Entity<PressRippleState>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    color: gpui_kit::Hsla,
    max_alpha: f32,
}

impl PressRipple {
    pub(crate) fn new(
        key: ElementId,
        window: &mut Window,
        cx: &mut App,
        color: gpui_kit::Hsla,
        max_alpha: f32,
    ) -> Self {
        let state = window.use_keyed_state(
            ElementId::from((key, SharedString::from("press-ripple"))),
            cx,
            |_, _| PressRippleState::default(),
        );
        Self {
            state,
            bounds: Rc::new(Cell::new(Bounds::default())),
            color,
            max_alpha,
        }
    }

    /// 按下事件处理器：记录指针局部坐标并起拍（全局关闭时直接忽略）。
    pub(crate) fn on_press(&self) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        let state = self.state.clone();
        let bounds = self.bounds.clone();
        move |event: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
            if !motion::enabled(cx) {
                return;
            }
            let b = bounds.get();
            let x = f32::from(event.position.x - b.origin.x);
            let y = f32::from(event.position.y - b.origin.y);
            state.update(cx, |s, cx| {
                s.pulses.push(InkPulse {
                    x,
                    y,
                    elapsed: 0.0,
                    duration: PRESS_RIPPLE_SECS,
                });
                if s.pulses.len() > 4 {
                    s.pulses.remove(0);
                }
                s.ensure_tick(cx);
                cx.notify();
            });
        }
    }

    /// 生成绝对定位的覆盖层（需作为控件子元素；`radius` 为控件圆角/圆半径）。
    pub(crate) fn layer(self, radius: f32, cx: &App) -> AnyElement {
        let pulses: Vec<InkPulse> = if motion::enabled(cx) {
            self.state.read(cx).pulses.clone()
        } else {
            Vec::new()
        };
        let bounds_pre = self.bounds;
        let color = self.color;
        let max_alpha = self.max_alpha;
        let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            if pulses.is_empty() {
                return;
            }
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            if w <= 0.0 || h <= 0.0 {
                return;
            }
            for p in &pulses {
                let t = (p.elapsed / p.duration).clamp(0.0, 1.0);
                if t >= 1.0 {
                    continue;
                }
                // 最大半径覆盖按下点到最远角。
                let max_r = p
                    .x
                    .hypot(p.y)
                    .max((w - p.x).hypot(p.y))
                    .max(p.x.hypot(h - p.y))
                    .max((w - p.x).hypot(h - p.y));
                let e = motion::ease_out_cubic(t);
                let r = max_r * e;
                let poly = clip_disc_round_rect(p.x, p.y, r, w, h, radius);
                if poly.is_empty() {
                    continue;
                }
                let abs: Vec<(f32, f32)> = poly
                    .iter()
                    .map(|&(x, y)| (ox + x, oy + y))
                    .collect();
                // 墨晕填充：从浅到透明。
                let fill_alpha = max_alpha * (1.0 - t).powf(1.15);
                fill_polygon(window, &abs, with_alpha(color, fill_alpha));
                // 波前亮环：内圆被同一圆角矩形裁剪，双轮廓差集即「圆环 ∩ 控件」。
                let ring_w = 3.2f32.max(r * 0.16);
                let inner_r = r - ring_w;
                if inner_r > 1.0 {
                    let inner = clip_disc_round_rect(p.x, p.y, inner_r, w, h, radius);
                    if !inner.is_empty() {
                        let abs_inner: Vec<(f32, f32)> = inner
                            .iter()
                            .map(|&(x, y)| (ox + x, oy + y))
                            .collect();
                        let ring_alpha =
                            (max_alpha * 2.4 * (1.0 - t).powf(0.72)).min(0.86);
                        fill_polygon_ring(
                            window,
                            &abs,
                            &abs_inner,
                            with_alpha(color, ring_alpha),
                        );
                    }
                }
            }
        };
        canvas(
            move |b: Bounds<Pixels>, _, _| bounds_pre.set(b),
            paint,
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }
}

// ---------------------------------------------------------------------------
// 选择态一次性爆发（CheckBox / RadioButton / SwitchButton 共用）
// ---------------------------------------------------------------------------

/// 选择态爆发动画时长（秒）。
pub const SELECTION_BURST_SECS: f32 = 0.45;

/// 一次性选择爆发的状态机：`observe` 检测 false→true 跳变并起播。
pub(crate) struct SelectionBurstState {
    was_checked: bool,
    progress: Option<f32>,
    ticker: Ticker,
}

impl SelectionBurstState {
    pub(crate) fn new(checked: bool) -> Self {
        Self {
            was_checked: checked,
            progress: None,
            ticker: Ticker::default(),
        }
    }

    pub(crate) fn observe(&mut self, checked: bool, animate: bool, cx: &mut Context<Self>) {
        let start = animate && checked && !self.was_checked;
        self.was_checked = checked;
        if !animate {
            self.progress = None;
        } else if start {
            self.progress = Some(0.0);
            self.ticker.running = false;
            self.ensure_tick(cx);
        }
    }

    /// 任意状态跳变都起播（开关类控件：开→关与关→开都要有墨晕反馈）。
    pub(crate) fn observe_change(&mut self, checked: bool, animate: bool, cx: &mut Context<Self>) {
        let start = animate && checked != self.was_checked;
        self.was_checked = checked;
        if !animate {
            self.progress = None;
        } else if start {
            self.progress = Some(0.0);
            self.ticker.running = false;
            self.ensure_tick(cx);
        }
    }

    /// 当前爆发进度（0..1；未播放为 None）。
    pub(crate) fn progress(&self) -> Option<f32> {
        self.progress
    }
}

impl MomentAnim for SelectionBurstState {
    fn ticker_mut(&mut self) -> &mut Ticker {
        &mut self.ticker
    }
    fn wants_tick(&self) -> bool {
        self.progress.is_some()
    }
    fn tick(&mut self, dt: f32, cx: &mut Context<Self>) {
        if !motion::enabled(cx) {
            self.progress = None;
            return;
        }
        if let Some(p) = self.progress.as_mut() {
            *p += dt / SELECTION_BURST_SECS;
            if *p >= 1.0 {
                self.progress = None;
            }
        }
    }
}

/// 选择态爆发覆盖层（48×48，中心对齐 18×18 指示器中心；调用方应放在
/// `left(-15) top(-15)` 的绝对层里）。光环扩散 + 六向星点。
pub(crate) fn selection_burst_layer(progress: f32, color: gpui_kit::Hsla) -> AnyElement {
    let t = progress.clamp(0.0, 1.0);
    let side = 48.0f32;
    let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
        let ox = f32::from(bounds.origin.x);
        let oy = f32::from(bounds.origin.y);
        let cx0 = ox + side * 0.5;
        let cy0 = oy + side * 0.5;
        let e = motion::ease_out_cubic(t);
        let fade = (1.0 - t).powf(0.8);
        // 主光环 + 柔光外晕
        let r = 9.0 + 15.5 * e;
        stroke_circle(window, cx0, cy0, r, 3.4, with_alpha(color, 0.18 * fade));
        stroke_circle(window, cx0, cy0, r, 2.2, with_alpha(color, 0.92 * fade));
        for i in 0..6 {
            let ang = (30.0 + i as f32 * 60.0).to_radians();
            let dist = 13.0 + 13.0 * e;
            let dot_r = 2.5 * (1.0 - 0.8 * t);
            if dot_r <= 0.0 {
                continue;
            }
            fill_circle(
                window,
                cx0 + ang.cos() * dist,
                cy0 + ang.sin() * dist,
                dot_r,
                with_alpha(color, (1.0 - t) * 0.98),
            );
        }
    };
    canvas(|_, _, _| (), paint)
        .absolute()
        .left(px(-15.0))
        .top(px(-15.0))
        .w(px(side))
        .h(px(side))
        .into_any_element()
}

/// 开关轨道墨晕覆盖层（按调用方尺寸绘制；内部绝对铺满父容器）。
pub(crate) fn track_bloom_canvas(
    progress: f32,
    w: f32,
    h: f32,
    corner_radius: f32,
    color: gpui_kit::Hsla,
) -> AnyElement {
    let t = progress.clamp(0.0, 1.0);
    let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
        let ox = f32::from(bounds.origin.x);
        let oy = f32::from(bounds.origin.y);
        let e = motion::ease_out_cubic(t);
        let fade = (1.0 - t).powf(0.8);
        let r = w.hypot(h) * 0.58 * e;
        let poly = clip_disc_round_rect(w * 0.5, h * 0.5, r, w, h, corner_radius);
        if poly.is_empty() {
            return;
        }
        let abs: Vec<(f32, f32)> = poly.iter().map(|&(x, y)| (ox + x, oy + y)).collect();
        fill_polygon(window, &abs, with_alpha(color, 0.46 * fade));
        let inner_r = r - 3.2;
        if inner_r > 1.0 {
            let inner = clip_disc_round_rect(w * 0.5, h * 0.5, inner_r, w, h, corner_radius);
            if !inner.is_empty() {
                let abs_inner: Vec<(f32, f32)> =
                    inner.iter().map(|&(x, y)| (ox + x, oy + y)).collect();
                fill_polygon_ring(
                    window,
                    &abs,
                    &abs_inner,
                    with_alpha(color, 0.88 * fade),
                );
            }
        }
    };
    canvas(|_, _, _| (), paint)
        .absolute()
        .inset_0()
        .into_any_element()
}

struct InkState {
    checked: bool,
    knob_x: f32,
    knob_vel: f32,
    fill_r: f32,
    fill_r_vel: f32,
    fill_cx: f32,
    fill_cx_vel: f32,
    blob: f32,
    blob_vel: f32,
    squash_t: f32,
    squash_on: bool,
    splash: f32,
    splash_on: bool,
    hovered: bool,
    ticker: Ticker,
}

impl InkState {
    fn new(checked: bool) -> Self {
        Self {
            checked,
            knob_x: ink_knob_x(checked),
            knob_vel: 0.0,
            fill_r: ink_fill_radius(checked),
            fill_r_vel: 0.0,
            fill_cx: if checked { 23.0 } else { 61.0 },
            fill_cx_vel: 0.0,
            blob: if checked { 0.0 } else { 1.0 },
            blob_vel: 0.0,
            squash_t: 1.0,
            squash_on: false,
            splash: 0.0,
            splash_on: false,
            hovered: false,
            ticker: Ticker::default(),
        }
    }

    fn settle(&mut self) {
        self.knob_x = ink_knob_x(self.checked);
        self.knob_vel = 0.0;
        self.fill_r = ink_fill_radius(self.checked);
        self.fill_r_vel = 0.0;
        self.fill_cx = if self.checked { 23.0 } else { 61.0 };
        self.fill_cx_vel = 0.0;
        self.blob = if self.checked { 0.0 } else { 1.0 };
        self.blob_vel = 0.0;
        self.squash_t = 1.0;
        self.squash_on = false;
        self.splash_on = false;
    }

    fn toggle(&mut self, animate: bool, cx: &mut Context<Self>) {
        self.checked = !self.checked;
        if animate {
            self.squash_t = 0.0;
            self.squash_on = true;
            if self.checked {
                self.splash = 0.0;
                self.splash_on = true;
            } else {
                self.splash_on = false;
            }
        } else {
            self.settle();
        }
        self.ensure_tick(cx);
    }
}

fn ink_springs() -> (SpringConfig, SpringConfig, SpringConfig) {
    // 旋钮稍带过冲（ζ≈0.57），填充与晕染平滑（临界阻尼附近），内滴快速收起。
    (
        SpringConfig::new(520.0, 26.0, 1.0),
        SpringConfig::new(380.0, 36.0, 1.0),
        SpringConfig::new(700.0, 42.0, 1.0),
    )
}

impl MomentAnim for InkState {
    fn ticker_mut(&mut self) -> &mut Ticker {
        &mut self.ticker
    }
    fn wants_tick(&self) -> bool {
        self.squash_on
            || self.splash_on
            || (self.knob_x - ink_knob_x(self.checked)).abs() > 0.01
            || (self.fill_r - ink_fill_radius(self.checked)).abs() > 0.01
    }
    fn tick(&mut self, dt: f32, cx: &mut Context<Self>) {
        if !motion::enabled(cx) {
            self.settle();
            return;
        }
        let (kc, fc, bc) = ink_springs();
        let (kx_t, fr_t, fcx_t, blob_t) = if self.checked {
            (ink_knob_x(true), INK_FILL_ON_RADIUS, 23.0, 0.0)
        } else {
            (ink_knob_x(false), 0.0, 61.0, 1.0)
        };
        step_spring(&mut self.knob_x, &mut self.knob_vel, kx_t, kc, dt);
        step_spring(&mut self.fill_r, &mut self.fill_r_vel, fr_t, fc, dt);
        step_spring(&mut self.fill_cx, &mut self.fill_cx_vel, fcx_t, fc, dt);
        step_spring(&mut self.blob, &mut self.blob_vel, blob_t, bc, dt);
        if self.squash_on {
            self.squash_t += dt / 0.52;
            if self.squash_t >= 1.0 {
                self.squash_t = 1.0;
                self.squash_on = false;
            }
        }
        if self.splash_on {
            self.splash += dt;
            if self.splash >= 0.56 {
                self.splash_on = false;
            }
        }
    }
}

/// 墨滴开关（84×46，点击切换；`on_change` 回调新值）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct InkSwitch {
    id: ElementId,
    checked: bool,
    on_change: Option<Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>>,
}

impl InkSwitch {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            on_change: None,
        }
    }
    /// 初始状态（无控件外部状态时等同于受控初值；后续点击组件内部维护）。
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
    pub fn on_change(mut self, cb: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(cb));
        self
    }
}

impl RenderOnce for InkSwitch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), SharedString::from("ink"))),
            cx,
            |_, _| InkState::new(self.checked),
        );
        let animate = motion::enabled(cx);
        let p = cx.dtk_palette();
        let accent = p.highlight().to_hsla();
        let ink = p.text().to_hsla();
        let track = p.obvious_background().to_hsla();
        let knob_color = hsla(0.0, 0.0, 1.0, 1.0);
        let checked = state.read(cx).checked;
        let (knob_x, fill_r, fill_cx, blob, squash_t, splash_on, splash, hovered) = {
            let s = state.read(cx);
            let squash_t = if animate { s.squash_t } else { 1.0 };
            let (knob_x, fill_r, fill_cx, blob) = if animate {
                (s.knob_x, s.fill_r, s.fill_cx, s.blob)
            } else {
                (
                    ink_knob_x(s.checked),
                    ink_fill_radius(s.checked),
                    if s.checked { 23.0 } else { 61.0 },
                    if s.checked { 0.0 } else { 1.0 },
                )
            };
            (
                knob_x,
                fill_r,
                fill_cx,
                blob,
                squash_t,
                animate && s.splash_on && s.checked,
                s.splash,
                s.hovered,
            )
        };
        let (sx, sy) = ink_squash(squash_t);

        let click_state = state.clone();
        let click_cb = self.on_change.clone();
        let hover_state = state.clone();

        let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            // 轨道
            fill_rect(window, ox, oy, 84.0, 46.0, 23.0, track);
            stroke_rect(window, ox + 0.5, oy + 0.5, 83.0, 45.0, 22.5, 1.0, with_alpha(ink, 0.08));
            // 墨滴填充（圆 ∩ 胶囊）
            if fill_r > 0.5 {
                let poly = ink_clip_polygon(fill_cx, 23.0, fill_r, 84.0, 46.0);
                let abs: Vec<(f32, f32)> = poly.into_iter().map(|(x, y)| (ox + x, oy + y)).collect();
                fill_polygon(window, &abs, accent);
            }
            // 悬停光晕
            let knob_cx = ox + knob_x + 18.0;
            let knob_cy = oy + 23.0;
            if hovered {
                fill_circle(window, knob_cx, knob_cy, 22.0, with_alpha(accent, 0.16));
            }
            // 旋钮投影 + 本体（挤压形变）
            fill_ellipse(
                window,
                knob_cx,
                knob_cy + 2.2,
                17.4 * sx,
                17.0 * sy,
                with_alpha(hsla(0.0, 0.0, 0.0, 1.0), 0.16),
            );
            fill_ellipse(window, knob_cx, knob_cy, 18.0 * sx, 18.0 * sy, knob_color);
            // 关闭态旋钮内的小墨滴
            if blob > 0.02 {
                fill_ellipse(
                    window,
                    knob_cx,
                    knob_cy,
                    5.2 * blob,
                    6.2 * blob,
                    with_alpha(accent, blob.clamp(0.0, 1.0)),
                );
            }
            // 开启瞬间三枚飞溅水滴
            if splash_on {
                for i in 0..3 {
                    let delay = 0.04 + i as f32 * 0.03;
                    let dur = 0.46;
                    let q = ((splash - delay) / dur).clamp(0.0, 1.0);
                    if q <= 0.0 || q >= 1.0 {
                        continue;
                    }
                    let angle = (-60.0 + i as f32 * 60.0).to_radians();
                    let dx = angle.cos() * (22.0 + i as f32 * 4.0);
                    let dy = angle.sin() * 14.0;
                    let e = motion::ease_out_cubic(q);
                    let alpha = if q <= 0.55 {
                        1.0
                    } else {
                        1.0 - (q - 0.55) / 0.45
                    };
                    let r = 2.6 * (1.0 - 0.8 * q);
                    fill_circle(
                        window,
                        ox + 23.0 + dx * e,
                        oy + 23.0 + dy * e,
                        r,
                        with_alpha(accent, alpha),
                    );
                }
            }
        };

        div()
            .id(self.id.clone())
            .a11y(
                a11y::Role::Switch,
                a11y::id("moment", &self.id.to_string()),
                "墨滴开关",
            )
            .a11y_toggled(checked)
            .relative()
            .w(px(INK_SWITCH_SIZE.0))
            .h(px(INK_SWITCH_SIZE.1))
            .cursor_pointer()
            .on_hover(move |entered: &bool, _window, cx| {
                hover_state.update(cx, |s, cx| {
                    if s.hovered != *entered {
                        s.hovered = *entered;
                        cx.notify();
                    }
                });
            })
            .on_click(move |_, window, cx| {
                let animate = motion::enabled(cx);
                let new_checked = click_state.update(cx, |s, cx| {
                    s.toggle(animate, cx);
                    cx.notify();
                    s.checked
                });
                if let Some(cb) = click_cb.as_ref() {
                    cb(new_checked, window, cx);
                }
            })
            .child(canvas(|_, _, _| (), paint).absolute().inset_0())
    }
}

// ===========================================================================
// 2. LikeBurst（点赞爆发）
// ===========================================================================

/// 按钮直径 / 画布扩展半径（星火与光环超出按钮圆的绘制空间）。
pub const LIKE_BUTTON_SIZE: f32 = 54.0;
pub const LIKE_CANVAS_PAD: f32 = 12.0;
/// 爆发动画时长（秒）。
pub const LIKE_BURST_SECS: f32 = 0.56;

/// 心形弹跳关键帧（t∈0..=1）。
pub fn like_heart_scale(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    const KEYS: [(f32, f32); 5] = [
        (0.0, 1.0),
        (0.15, 0.7),
        (0.45, 1.28),
        (0.72, 0.95),
        (1.0, 1.0),
    ];
    for w in KEYS.windows(2) {
        let (t0, s0) = w[0];
        let (t1, s1) = w[1];
        if t <= t1 {
            let k = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return s0 + (s1 - s0) * k;
        }
    }
    1.0
}

/// 第 `index` 枚星火在爆发进度 `t` 的位置/半径/不透明度（相对按钮中心）。
pub fn like_spark(index: usize, t: f32) -> (f32, f32, f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let q = ((t - 0.107) / 0.893).clamp(0.0, 1.0);
    if q <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let angle = index as f32 / 8.0 * std::f32::consts::TAU + 0.2;
    let dist = if index % 2 == 0 { 42.0 } else { 34.0 };
    let e = motion::ease_out_cubic(q);
    let r = 3.0 * if index % 2 == 0 { 1.0 } else { 0.7 } * (1.0 - 0.8 * q);
    (angle.cos() * dist * e, angle.sin() * dist * e, r, 1.0 - q)
}

fn push_heart_path(b: &mut PathBuilder, cx: f32, cy: f32, s: f32) {
    // 参考 24×24 心形（中心 12,12），按 s 缩放平移到 (cx,cy)。
    let p = |x: f32, y: f32| point(px(cx + (x - 12.0) * s), px(cy + (y - 12.0) * s));
    let radii = point(px(4.3 * s), px(4.3 * s));
    b.move_to(p(12.0, 20.5));
    b.cubic_bezier_to(p(4.5, 10.3), p(12.0, 20.5), p(4.5, 15.9));
    b.arc_to(radii, px(0.0), false, true, p(12.0, 7.4));
    b.arc_to(radii, px(0.0), false, true, p(19.5, 10.3));
    b.cubic_bezier_to(p(12.0, 20.5), p(19.5, 15.9), p(12.0, 20.5));
    b.close();
}

struct LikeState {
    liked: bool,
    target_count: f32,
    count: f32,
    count_vel: f32,
    burst: Option<f32>,
    ticker: Ticker,
}

impl LikeState {
    fn new() -> Self {
        Self {
            liked: false,
            target_count: 128.0,
            count: 128.0,
            count_vel: 0.0,
            burst: None,
            ticker: Ticker::default(),
        }
    }

    fn settle(&mut self) {
        self.count = self.target_count;
        self.count_vel = 0.0;
        self.burst = None;
    }
}

impl MomentAnim for LikeState {
    fn ticker_mut(&mut self) -> &mut Ticker {
        &mut self.ticker
    }
    fn wants_tick(&self) -> bool {
        self.burst.is_some() || (self.count - self.target_count).abs() > 0.01
    }
    fn tick(&mut self, dt: f32, cx: &mut Context<Self>) {
        if !motion::enabled(cx) {
            self.settle();
            return;
        }
        let config = SpringConfig::new(380.0, 28.0, 1.0);
        if step_spring(&mut self.count, &mut self.count_vel, self.target_count, config, dt) {
            self.count = self.target_count;
        }
        if let Some(t) = self.burst.as_mut() {
            *t += dt / LIKE_BURST_SECS;
            if *t >= 1.0 {
                self.burst = None;
            }
        }
    }
}

/// 点赞按钮（54×54 圆形 + 计数；点击切换并播放爆发动画）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct LikeBurst {
    id: ElementId,
}

impl LikeBurst {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into() }
    }
}

impl RenderOnce for LikeBurst {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), SharedString::from("like"))),
            cx,
            |_, _| LikeState::new(),
        );
        let animate = motion::enabled(cx);
        let p = cx.dtk_palette();
        let ink = p.text().to_hsla();
        let surface = p.base().to_hsla();
        let accent = p.highlight().to_hsla();
        let rose = hsla(0.98, 0.78, 0.66, 1.0);
        let (liked, count, burst) = {
            let s = state.read(cx);
            let burst = if animate { s.burst } else { None };
            let count = if animate { s.count } else { s.target_count };
            (s.liked, count, burst)
        };
        let click_state = state.clone();
        let paint_liked = liked;
        let paint_burst = burst;
        let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let c = 39.0; // 54 按钮 + 两侧 12 扩展 → 中心 (39,39)
            let cx0 = ox + c;
            let cy0 = oy + c;
            // 按钮圆底 + 描边
            fill_circle(window, cx0, cy0, 27.0, surface);
            stroke_circle(window, cx0, cy0, 26.5, 1.2, with_alpha(ink, 0.14));
            // 心形
            let scale = if paint_burst.map_or(false, |t| t < 1.0) {
                like_heart_scale(paint_burst.unwrap())
            } else {
                1.0
            };
            let heart_color = if paint_liked { rose } else { with_alpha(ink, 0.55) };
            if paint_liked {
                let mut b = PathBuilder::fill();
                push_heart_path(&mut b, cx0, cy0, scale);
                if let Ok(path) = b.build() {
                    window.paint_path(path, heart_color);
                }
            } else {
                let mut b = PathBuilder::stroke(px(1.8)).with_style(stroke_style(1.8));
                push_heart_path(&mut b, cx0, cy0, scale);
                if let Ok(path) = b.build() {
                    window.paint_path(path, heart_color);
                }
            }
            // 爆发光环 + 星火
            if let Some(t) = paint_burst {
                let t = t.clamp(0.0, 1.0);
                let r = 10.8 + (41.8 - 10.8) * motion::ease_out_cubic(t);
                stroke_circle(window, cx0, cy0, r, 2.4, with_alpha(rose, 0.9 * (1.0 - t)));
                for i in 0..8 {
                    let (dx, dy, rad, alpha) = like_spark(i, t);
                    if alpha <= 0.0 || rad <= 0.0 {
                        continue;
                    }
                    let color = if i % 2 == 0 { rose } else { accent };
                    fill_circle(window, cx0 + dx, cy0 + dy, rad, with_alpha(color, alpha));
                }
            }
        };
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .id(self.id.clone())
                    .a11y(
                        a11y::Role::Button,
                        a11y::id("moment", &self.id.to_string()),
                        "点赞",
                    )
                    .a11y_toggled(liked)
                    .relative()
                    .w(px(LIKE_BUTTON_SIZE))
                    .h(px(LIKE_BUTTON_SIZE))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        let animate = motion::enabled(cx);
                        click_state.update(cx, |s, cx| {
                            s.liked = !s.liked;
                            s.target_count = if s.liked { 129.0 } else { 128.0 };
                            if s.liked {
                                if animate {
                                    s.burst = Some(0.0);
                                    s.ensure_tick(cx);
                                } else {
                                    s.settle();
                                }
                            } else {
                                s.burst = None;
                                if !animate {
                                    s.settle();
                                } else {
                                    s.ensure_tick(cx);
                                }
                            }
                            cx.notify();
                        });
                    })
                    .child(
                        canvas(|_, _, _| (), paint)
                            .absolute()
                            .left(px(-LIKE_CANVAS_PAD))
                            .top(px(-LIKE_CANVAS_PAD))
                            .w(px(LIKE_BUTTON_SIZE + LIKE_CANVAS_PAD * 2.0))
                            .h(px(LIKE_BUTTON_SIZE + LIKE_CANVAS_PAD * 2.0)),
                    ),
            )
            .child(
                div()
                    .min_w(px(34.))
                    .text_size(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(ink)
                    .child(format!("{:.0}", count.round())),
            )
    }
}

// ===========================================================================
// 3. CopyButton（复制按钮）
// ===========================================================================

/// 复制按钮尺寸与时序。
pub const COPY_BUTTON_SIZE: (f32, f32) = (150.0, 42.0);
pub const COPY_SWAP_SECS: f32 = 0.38;
pub const COPY_RESET_MS: u64 = 1600;

/// 对勾描线揭示进度（t=过渡进度：0.22 后开始，0.78 内画满）。
pub fn copy_check_fraction(t: f32) -> f32 {
    ((t.clamp(0.0, 1.0) - 0.22) / 0.78).clamp(0.0, 1.0)
}

fn partial_polyline(pts: &[(f32, f32)], frac: f32) -> Vec<(f32, f32)> {
    let frac = frac.clamp(0.0, 1.0);
    if pts.len() < 2 || frac <= 0.0 {
        return Vec::new();
    }
    let mut total = 0.0;
    for w in pts.windows(2) {
        total += ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
    }
    let mut remain = total * frac;
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        let seg = ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
        if remain >= seg {
            out.push(w[1]);
            remain -= seg;
        } else if seg > 0.0 {
            let k = remain / seg;
            out.push((w[0].0 + (w[1].0 - w[0].0) * k, w[0].1 + (w[1].1 - w[0].1) * k));
            break;
        }
    }
    out
}

struct CopyState {
    done: bool,
    progress: f32,
    token: u64,
    ticker: Ticker,
}

impl CopyState {
    fn new() -> Self {
        Self {
            done: false,
            progress: 0.0,
            token: 0,
            ticker: Ticker::default(),
        }
    }
}

impl MomentAnim for CopyState {
    fn ticker_mut(&mut self) -> &mut Ticker {
        &mut self.ticker
    }
    fn wants_tick(&self) -> bool {
        let target = if self.done { 1.0 } else { 0.0 };
        (self.progress - target).abs() > 0.001
    }
    fn tick(&mut self, dt: f32, cx: &mut Context<Self>) {
        if !motion::enabled(cx) {
            self.progress = if self.done { 1.0 } else { 0.0 };
            return;
        }
        let target = if self.done { 1.0 } else { 0.0 };
        let step = dt / COPY_SWAP_SECS;
        if self.progress < target {
            self.progress = (self.progress + step).min(target);
        } else if self.progress > target {
            self.progress = (self.progress - step).max(target);
        }
    }
}

/// 复制按钮：剪贴板 → 对勾 + 文案上滑，1.6s 后自动复位。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct CopyButton {
    id: ElementId,
    label: SharedString,
    copied_label: SharedString,
}

impl CopyButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: SharedString::from("复制链接"),
            copied_label: SharedString::from("已复制"),
        }
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
    pub fn copied_label(mut self, label: impl Into<SharedString>) -> Self {
        self.copied_label = label.into();
        self
    }
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), SharedString::from("copy"))),
            cx,
            |_, _| CopyState::new(),
        );
        let animate = motion::enabled(cx);
        let p = cx.dtk_palette();
        let ink = p.text().to_hsla();
        let surface = p.base().to_hsla();
        let tips = p.text_tips().to_hsla();
        let success = hsla(0.40, 0.68, 0.44, 1.0);
        let accent = p.highlight().to_hsla();
        let (done, progress) = {
            let s = state.read(cx);
            let progress = if animate {
                s.progress
            } else if s.done {
                1.0
            } else {
                0.0
            };
            (s.done, progress)
        };
        let border = mix_hsla(with_alpha(ink, 0.18), success, progress);
        let text_color = mix_hsla(ink, success, progress);

        let click_state = state.clone();
        let paint_surface = surface;
        let paint_ink = ink;
        let paint_accent = accent;
        let paint_success = success;
        let paint_progress = progress;
        let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            // 画布 28×28，位于按钮内 left 14 top 7；图标中心 (14,14)
            let cx0 = ox + 14.0;
            let cy0 = oy + 14.0;
            let p = paint_progress.clamp(0.0, 1.0);
            // 点击脉冲圆环
            if p > 0.0 && p < 1.0 {
                let r = 10.0 + 9.0 * motion::ease_out_cubic(p);
                stroke_circle(window, cx0, cy0, r, 1.6, with_alpha(paint_accent, 0.35 * (1.0 - p)));
            }
            // 剪贴板：缩小 + 淡出
            if p < 0.99 {
                let s = 1.0 - 0.6 * motion::ease_out_cubic(p);
                let alpha = (1.0 - p).clamp(0.0, 1.0);
                let c = with_alpha(paint_ink, 0.72 * alpha);
                // 后板（略微左上偏移）
                let bx = cx0 + (-1.5) * s;
                let by = cy0 + (-2.0) * s;
                // 用背景色遮住前板内的后板线条，再描前板
                stroke_rect(window, bx - 4.5 * s, by - 5.0 * s, 10.0 * s, 10.0 * s, 2.4 * s, 1.7 * s, c);
                fill_rect(window, cx0 - 5.0 * s, cy0 - 1.5 * s, 10.4 * s, 10.4 * s, 2.5 * s, paint_surface);
                stroke_rect(window, cx0 - 5.0 * s, cy0 - 1.5 * s, 10.4 * s, 10.4 * s, 2.5 * s, 1.7 * s, c);
            }
            // 对勾描线
            let q = copy_check_fraction(p);
            if q > 0.0 {
                let pts = [
                    (cx0 - 5.5, cy0 + 0.5),
                    (cx0 - 2.2, cy0 + 3.8),
                    (cx0 + 5.5, cy0 - 4.0),
                ];
                let partial = partial_polyline(&pts, q);
                stroke_polyline(window, &partial, 2.2, paint_success);
            }
        };
        div()
            .id(self.id.clone())
            .a11y(
                a11y::Role::Button,
                a11y::id("moment", &self.id.to_string()),
                if done { "已复制" } else { "复制链接" },
            )
            .relative()
            .w(px(COPY_BUTTON_SIZE.0))
            .h(px(COPY_BUTTON_SIZE.1))
            .rounded(px(COPY_BUTTON_SIZE.1 * 0.5))
            .bg(surface)
            .border_1()
            .border_color(border)
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                let animate = motion::enabled(cx);
                let token = click_state.update(cx, |s, cx| {
                    s.done = true;
                    if animate {
                        s.ensure_tick(cx);
                    } else {
                        s.progress = 1.0;
                    }
                    s.token = s.token.wrapping_add(1);
                    cx.notify();
                    s.token
                });
                // 1.6s 后自动复位（重复点击刷新 token）。
                let reset_state = click_state.clone();
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(COPY_RESET_MS))
                        .await;
                    let _ = reset_state.update(cx, |s, cx| {
                        if s.token != token || !s.done {
                            return;
                        }
                        s.done = false;
                        if motion::enabled(cx) {
                            s.ensure_tick(cx);
                        } else {
                            s.progress = 0.0;
                        }
                        cx.notify();
                    });
                })
                .detach();
            })
            .child(
                canvas(|_, _, _| (), paint)
                    .absolute()
                    .left(px(14.))
                    .top(px(7.))
                    .w(px(28.))
                    .h(px(28.)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(50.))
                    .top(px(0.))
                    .w(px(90.))
                    .h(px(COPY_BUTTON_SIZE.1))
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .top(px(-progress * COPY_BUTTON_SIZE.1))
                            .w(px(90.))
                            .h(px(COPY_BUTTON_SIZE.1))
                            .flex()
                            .items_center()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(text_color)
                            .child(self.label.clone()),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .top(px(COPY_BUTTON_SIZE.1 - progress * COPY_BUTTON_SIZE.1))
                            .w(px(90.))
                            .h(px(COPY_BUTTON_SIZE.1))
                            .flex()
                            .items_center()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(text_color)
                            .child(self.copied_label.clone()),
                    ),
            )
            .when(progress <= 0.001, |d| d.text_color(tips))
    }
}

// ===========================================================================
// 4. HoldConfirm（长按确认）
// ===========================================================================

/// 按钮区域 / 完成后圆形直径。
pub const HOLD_WIDTH: f32 = 168.0;
pub const HOLD_HEIGHT: f32 = 50.0;
pub const HOLD_DONE_SIZE: f32 = 50.0;
/// 长按判定时长（秒）。
pub const HOLD_SECS: f32 = 1.1;
/// 提前松手提示阈值（秒）：少于该值松手提示「再按住久一点」。
pub const HOLD_EARLY_SECS: f32 = 0.24;
/// 完成后自动复位时长（秒）。
pub const HOLD_RESET_SECS: f32 = 1.8;

/// 填充进度缓动（cubic-bezier(.45,0,.6,1) 的平滑近似）。
pub fn hold_fill_ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum HoldPhase {
    Idle,
    Holding,
    Draining,
    Done,
}

struct HoldState {
    phase: HoldPhase,
    progress: f32,
    elapsed: f32,
    drain_vel: f32,
    done_anim: f32,
    done_timer: f32,
    hint: Option<SharedString>,
    hint_timer: f32,
    pending_reset: bool,
    ticker: Ticker,
}

impl HoldState {
    fn new() -> Self {
        Self {
            phase: HoldPhase::Idle,
            progress: 0.0,
            elapsed: 0.0,
            drain_vel: 0.0,
            done_anim: 0.0,
            done_timer: 0.0,
            hint: None,
            hint_timer: 0.0,
            pending_reset: false,
            ticker: Ticker::default(),
        }
    }

    fn press(&mut self, animate: bool, cx: &mut Context<Self>) {
        if self.phase == HoldPhase::Holding || self.phase == HoldPhase::Done {
            return;
        }
        self.phase = HoldPhase::Holding;
        self.elapsed = 0.0;
        self.drain_vel = 0.0;
        self.done_anim = 0.0;
        self.done_timer = 0.0;
        self.hint = None;
        self.hint_timer = 0.0;
        self.pending_reset = false;
        if !animate {
            // 无动效：填充瞬间到位，但仍需要按满时长。
            self.progress = 1.0;
        }
        self.ensure_tick(cx);
    }

    fn release(&mut self, animate: bool, cx: &mut Context<Self>) {
        if self.phase != HoldPhase::Holding {
            return;
        }
        if self.elapsed < HOLD_EARLY_SECS {
            self.hint = Some(SharedString::from("再按住久一点"));
            self.hint_timer = 1.4;
        }
        self.phase = HoldPhase::Draining;
        if !animate {
            self.progress = 0.0;
            self.phase = HoldPhase::Idle;
        }
        self.ensure_tick(cx);
    }
}

impl MomentAnim for HoldState {
    fn ticker_mut(&mut self) -> &mut Ticker {
        &mut self.ticker
    }
    fn wants_tick(&self) -> bool {
        match self.phase {
            HoldPhase::Idle => self.hint_timer > 0.0 || self.done_anim > 0.0,
            HoldPhase::Holding | HoldPhase::Draining => true,
            HoldPhase::Done => true,
        }
    }
    fn tick(&mut self, dt: f32, cx: &mut Context<Self>) {
        let animate = motion::enabled(cx);
        if self.hint_timer > 0.0 {
            self.hint_timer = (self.hint_timer - dt).max(0.0);
            if self.hint_timer == 0.0 {
                self.hint = None;
            }
        }
        match self.phase {
            HoldPhase::Holding => {
                self.elapsed += dt;
                if animate {
                    self.progress = (self.progress + dt / HOLD_SECS).min(1.0);
                } else {
                    self.progress = 1.0;
                }
                if self.elapsed >= HOLD_SECS {
                    self.phase = HoldPhase::Done;
                    self.progress = 1.0;
                    self.done_anim = if animate { 0.0 } else { 1.0 };
                    self.done_timer = HOLD_RESET_SECS;
                    self.hint = Some(SharedString::from("已删除"));
                    self.hint_timer = HOLD_RESET_SECS;
                    self.pending_reset = true;
                }
            }
            HoldPhase::Draining => {
                if !animate {
                    self.progress = 0.0;
                    self.phase = HoldPhase::Idle;
                    return;
                }
                // 临界阻尼弹簧回退到 0。
                let config = SpringConfig::new(420.0, 32.0, 1.0);
                if step_spring(&mut self.progress, &mut self.drain_vel, 0.0, config, dt) {
                    self.progress = 0.0;
                    self.drain_vel = 0.0;
                    self.phase = HoldPhase::Idle;
                }
            }
            HoldPhase::Done => {
                if animate {
                    self.done_anim = (self.done_anim + dt / 0.45).min(1.0);
                } else {
                    self.done_anim = 1.0;
                }
                self.done_timer = (self.done_timer - dt).max(0.0);
                if self.pending_reset && self.done_timer <= 0.0 {
                    self.pending_reset = false;
                    self.phase = HoldPhase::Idle;
                    self.progress = if animate { 0.0 } else { 0.0 };
                    self.done_anim = 0.0;
                    self.hint = None;
                    self.hint_timer = 0.0;
                }
            }
            HoldPhase::Idle => {
                if animate && self.done_anim > 0.0 {
                    // 复位后残留形变收回。
                    self.done_anim = (self.done_anim - dt / 0.25).max(0.0);
                } else {
                    self.done_anim = 0.0;
                }
            }
        }
    }
}

/// 长按确认删除按钮（按住 1.1s 完成；松手早于 1.1s 回退）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct HoldConfirm {
    id: ElementId,
    label: SharedString,
}

impl HoldConfirm {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: SharedString::from("长按确认删除"),
        }
    }
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
}

impl RenderOnce for HoldConfirm {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), SharedString::from("hold"))),
            cx,
            |_, _| HoldState::new(),
        );
        let animate = motion::enabled(cx);
        let p = cx.dtk_palette();
        let tips = p.text_tips().to_hsla();
        let surface = p.base().to_hsla();
        let danger = hsla(0.98, 0.70, 0.62, 1.0);
        let danger_soft = with_alpha(danger, 0.16);
        let (phase, progress, done_anim, hint, hint_timer) = {
            let s = state.read(cx);
            let progress = if animate {
                s.progress
            } else if s.phase == HoldPhase::Holding || s.phase == HoldPhase::Done {
                1.0
            } else {
                0.0
            };
            let done_anim = if animate {
                s.done_anim
            } else if s.phase == HoldPhase::Done {
                1.0
            } else {
                0.0
            };
            (s.phase, progress, done_anim, s.hint.clone(), s.hint_timer)
        };
        let done = phase == HoldPhase::Done;
        let width = HOLD_WIDTH + (HOLD_DONE_SIZE - HOLD_WIDTH) * motion::ease_out_cubic(done_anim);
        let fill_w = if done {
            0.0
        } else {
            width * hold_fill_ease(progress)
        };
        let bg = mix_hsla(surface, danger, motion::ease_out_cubic(done_anim));
        let border = mix_hsla(with_alpha(danger, 0.32), danger, motion::ease_out_cubic(done_anim));
        let fg = mix_hsla(danger, hsla(0.0, 0.0, 1.0, 1.0), motion::ease_out_cubic(done_anim));
        let label_opacity = (1.0 - done_anim * 1.4).clamp(0.0, 1.0);
        let tremble = if phase == HoldPhase::Holding && progress > 0.55 {
            (progress * std::f32::consts::TAU * 22.0).sin() * 0.6
        } else {
            0.0
        };

        let down_state = state.clone();
        let up_state = state.clone();
        let up_out_state = state.clone();

        let mut root = div()
            .id(self.id.clone())
            .a11y(
                a11y::Role::Button,
                a11y::id("moment", &self.id.to_string()),
                "长按确认删除",
            )
            .relative()
            .w(px(HOLD_WIDTH))
            .h(px(72.))
            .flex()
            .flex_col()
            .items_center()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                let animate = motion::enabled(cx);
                down_state.update(cx, |s, cx| {
                    s.press(animate, cx);
                    cx.notify();
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                let animate = motion::enabled(cx);
                up_state.update(cx, |s, cx| {
                    s.release(animate, cx);
                    cx.notify();
                });
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                let animate = motion::enabled(cx);
                up_out_state.update(cx, |s, cx| {
                    s.release(animate, cx);
                    cx.notify();
                });
            });

        let btn = div()
            .relative()
            .w(px(width))
            .h(px(HOLD_HEIGHT))
            .rounded(px(HOLD_HEIGHT * 0.5))
            .overflow_hidden()
            .bg(bg)
            .border_1()
            .border_color(border)
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(0.))
                    .w(px(fill_w))
                    .h(px(HOLD_HEIGHT))
                    .bg(danger_soft),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(label_opacity)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(px(13.))
                            .text_color(fg)
                            .ml(px(tremble))
                            .child(trash_icon(fg))
                            .child(self.label.clone()),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity((1.0 - label_opacity).clamp(0.0, 1.0))
                    .child(check_icon(fg, motion::ease_out_cubic(
                        ((done_anim - 0.22) / 0.78).clamp(0.0, 1.0),
                    ))),
            );
        root = root.child(btn);
        if let Some(hint) = hint {
            let alpha = if hint_timer <= 0.4 { hint_timer / 0.4 } else { 1.0 };
            root = root.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .top(px(54.))
                    .flex()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(with_alpha(tips, alpha.clamp(0.0, 1.0)))
                    .child(hint),
            );
        }
        root
    }
}

fn trash_icon(color: gpui_kit::Hsla) -> gpui_kit::AnyElement {
    let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
        let ox = f32::from(bounds.origin.x);
        let oy = f32::from(bounds.origin.y);
        // 16×16 图标（线 1.6）
        stroke_polyline(window, &[(ox + 3.5, oy + 5.0), (ox + 12.5, oy + 5.0)], 1.6, color);
        stroke_polyline(window, &[(ox + 6.5, oy + 4.0), (ox + 9.5, oy + 4.0)], 1.6, color);
        stroke_polyline(
            window,
            &[(ox + 5.0, oy + 6.0), (ox + 5.8, oy + 13.0), (ox + 10.2, oy + 13.0), (ox + 11.0, oy + 6.0)],
            1.6,
            color,
        );
        stroke_polyline(window, &[(ox + 7.0, oy + 8.0), (ox + 7.0, oy + 11.0)], 1.4, color);
        stroke_polyline(window, &[(ox + 9.0, oy + 8.0), (ox + 9.0, oy + 11.0)], 1.4, color);
    };
    canvas(|_, _, _| (), paint)
        .w(px(16.))
        .h(px(16.))
        .into_any_element()
}

fn check_icon(color: gpui_kit::Hsla, reveal: f32) -> gpui_kit::AnyElement {
    let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
        let ox = f32::from(bounds.origin.x);
        let oy = f32::from(bounds.origin.y);
        let pts = [
            (ox + 5.0, oy + 12.5),
            (ox + 9.5, oy + 17.0),
            (ox + 19.0, oy + 7.5),
        ];
        let partial = partial_polyline(&pts, reveal);
        stroke_polyline(window, &partial, 2.4, color);
    };
    canvas(|_, _, _| (), paint)
        .w(px(24.))
        .h(px(24.))
        .into_any_element()
}

// ===========================================================================
// 5. RipplePad（涟漪画板）
// ===========================================================================

/// 画板尺寸。
pub const RIPPLE_PAD_SIZE: (f32, f32) = (240.0, 150.0);
/// 按住长到最大强度的时间（秒）。
pub const RIPPLE_CHARGE_SECS: f32 = 1.2;

/// 一圈涟漪在进度 `t` 的半径与透明度（size 为最大直径）。
pub fn ripple_ring(size: f32, t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let e = motion::ease_out_cubic(t);
    let radius = size * 0.5 * (0.05 + 0.95 * e);
    (radius, 0.9 * (1.0 - t))
}

#[derive(Clone, Copy)]
struct RippleRing {
    x: f32,
    y: f32,
    size: f32,
    duration: f32,
    delay: f32,
    age: f32,
}

struct RippleHold {
    x: f32,
    y: f32,
    elapsed: f32,
}

struct RippleState {
    rings: Vec<RippleRing>,
    hold: Option<RippleHold>,
    hovered: bool,
    ticker: Ticker,
}

impl RippleState {
    fn new() -> Self {
        Self {
            rings: Vec::new(),
            hold: None,
            hovered: false,
            ticker: Ticker::default(),
        }
    }
}

impl MomentAnim for RippleState {
    fn ticker_mut(&mut self) -> &mut Ticker {
        &mut self.ticker
    }
    fn wants_tick(&self) -> bool {
        if self.hold.is_some() {
            return true;
        }
        self.rings
            .iter()
            .any(|r| r.age < r.delay + r.duration)
    }
    fn tick(&mut self, dt: f32, cx: &mut Context<Self>) {
        let animate = motion::enabled(cx);
        if !animate {
            self.rings.clear();
            self.hold = None;
            return;
        }
        if let Some(h) = self.hold.as_mut() {
            h.elapsed += dt;
            h.elapsed = h.elapsed.min(RIPPLE_CHARGE_SECS);
        }
        for r in self.rings.iter_mut() {
            r.age += dt;
        }
        self.rings
            .retain(|r| r.age < r.delay + r.duration);
    }
}

/// 涟漪画板（点按/长按松开产生三层同心涟漪；按住越久越大）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct RipplePad {
    id: ElementId,
}

impl RipplePad {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into() }
    }
}

impl RenderOnce for RipplePad {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), SharedString::from("ripple"))),
            cx,
            |_, _| RippleState::new(),
        );
        let animate = motion::enabled(cx);
        let p = cx.dtk_palette();
        let accent = p.highlight().to_hsla();
        let tips = p.text_tips().to_hsla();
        let rings: Vec<RippleRing> = {
            let s = state.read(cx);
            if animate { s.rings.clone() } else { Vec::new() }
        };
        let seed = {
            let s = state.read(cx);
            if animate {
                s.hold.as_ref().map(|h| {
                    let grow = 1.0 + (h.elapsed / RIPPLE_CHARGE_SECS).min(1.0) * 2.4;
                    (h.x, h.y, 5.0 * grow)
                })
            } else {
                None
            }
        };
        let hovered = state.read(cx).hovered;
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
        let bounds_pre = bounds.clone();
        let idle = rings.is_empty() && seed.is_none();
        let paint_rings = rings;
        let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            // 静止底纹：中心三圈淡淡的涟漪（无动效时也保持构图）。
            if paint_rings.is_empty() && seed.is_none() {
                for (r, a) in [(26.0, 0.16), (46.0, 0.11), (66.0, 0.07)] {
                    stroke_circle(window, ox + 120.0, oy + 76.0, r, 1.6, with_alpha(accent, a));
                }
            }
            for r in &paint_rings {
                let t = (r.age - r.delay) / r.duration;
                if t <= 0.0 || t >= 1.0 {
                    continue;
                }
                let (radius, alpha) = ripple_ring(r.size, t);
                stroke_circle(window, ox + r.x, oy + r.y, radius, 2.0, with_alpha(accent, alpha));
            }
            if let Some((x, y, radius)) = seed {
                fill_circle(window, ox + x, oy + y, radius, with_alpha(accent, 0.88));
            }
        };
        let down_state = state.clone();
        let up_state = state.clone();
        let up_out_state = state.clone();
        let hover_state = state.clone();

        div()
            .id(self.id.clone())
            .a11y(
                a11y::Role::Button,
                a11y::id("moment", &self.id.to_string()),
                "涟漪画板",
            )
            .relative()
            .w(px(RIPPLE_PAD_SIZE.0))
            .h(px(RIPPLE_PAD_SIZE.1))
            .rounded(px(20.))
            .overflow_hidden()
            .bg(with_alpha(accent, if hovered { 0.10 } else { 0.07 }))
            .border_1()
            .border_color(with_alpha(accent, 0.22))
            .cursor_pointer()
            .on_hover(move |entered: &bool, _window, cx| {
                hover_state.update(cx, |s, cx| {
                    if s.hovered != *entered {
                        s.hovered = *entered;
                        cx.notify();
                    }
                });
            })
            .on_mouse_down(MouseButton::Left, {
                let bounds = bounds.clone();
                move |event, _, cx| {
                    let animate = motion::enabled(cx);
                    let b = bounds.get();
                    let lx = f32::from(event.position.x - b.origin.x).clamp(0.0, RIPPLE_PAD_SIZE.0);
                    let ly = f32::from(event.position.y - b.origin.y).clamp(0.0, RIPPLE_PAD_SIZE.1);
                    down_state.update(cx, |s, cx| {
                        if animate {
                            s.hold = Some(RippleHold { x: lx, y: ly, elapsed: 0.0 });
                            s.ensure_tick(cx);
                        } else {
                            s.hold = Some(RippleHold { x: lx, y: ly, elapsed: 0.0 });
                        }
                        cx.notify();
                    });
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let bounds = bounds.clone();
                move |_, _, cx| {
                    let _ = &bounds;
                    release_ripple(&up_state, cx);
                }
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                release_ripple(&up_out_state, cx);
            })
            .child(
                canvas(
                    move |b: Bounds<Pixels>, _, _| bounds_pre.set(b),
                    paint,
                )
                .absolute()
                .inset_0(),
            )
            .when(idle, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .text_color(with_alpha(tips, 0.9))
                        .child("点按或长按，激起涟漪"),
                )
            })
    }
}

fn release_ripple(state: &Entity<RippleState>, cx: &mut App) {
    let animate = motion::enabled(cx);
    state.update(cx, |s, cx| {
        let Some(hold) = s.hold.take() else {
            return;
        };
        if animate {
            let strength = (hold.elapsed / RIPPLE_CHARGE_SECS).clamp(0.0, 1.0);
            let size = 40.0 + strength * 150.0;
            let duration = 0.9 + strength * 0.6;
            for ring in 0..3 {
                s.rings.push(RippleRing {
                    x: hold.x,
                    y: hold.y,
                    size,
                    duration,
                    delay: ring as f32 * 0.14,
                    age: 0.0,
                });
            }
            s.ensure_tick(cx);
        }
        cx.notify();
    });
}

// ===========================================================================
// 6. TideProgress（潮汐进度）
// ===========================================================================

/// 控件直径（画布正方形）。
pub const TIDE_SIZE: f32 = 160.0;
/// 点击一次增加的比例。
pub const TIDE_STEP: f32 = 0.25;

/// 液面物理量（与 ui-moments 的 Tide Progress 同调）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TidePhysics {
    pub target: f32,
    pub level: f32,
    pub velocity: f32,
    pub slosh: f32,
    pub phase: f32,
}

impl TidePhysics {
    pub fn new(initial: f32) -> Self {
        Self {
            target: initial.clamp(0.0, 1.0),
            level: initial.clamp(0.0, 1.0),
            velocity: 0.0,
            slosh: 0.016,
            phase: 0.0,
        }
    }

    /// 推进一帧；返回是否已静止（level 收敛、速度归零后停机）。
    pub fn step(&mut self, dt: f32) -> bool {
        let accel = 46.0 * (self.target - self.level) - 10.5 * self.velocity;
        self.velocity += accel * dt;
        self.level = (self.level + self.velocity * dt).clamp(0.0, 1.0);
        let wanted_slosh = 0.016 + (self.velocity.abs() * 0.22).min(0.09 - 0.016);
        self.slosh += (wanted_slosh - self.slosh) * (dt * 3.2).min(1.0);
        self.phase += dt * (2.2 + self.velocity.abs() * 6.0);
        if (self.level - self.target).abs() < 0.0008 && self.velocity.abs() < 0.004 {
            self.level = self.target;
            self.velocity = 0.0;
            self.slosh = 0.016;
            true
        } else {
            false
        }
    }

    /// 水面某横向比例处的 y（相对高度 0..1）。
    pub fn surface_y(&self, t: f32, offset: f32, amplitude: f32, tilt: f32) -> f32 {
        let base = 1.0 - self.level;
        let amp = if self.level <= 0.002 || self.level >= 0.998 {
            0.0
        } else {
            amplitude
        };
        base + (t * std::f32::consts::PI * 2.2 + self.phase + offset).sin() * amp
            + (t - 0.5) * tilt
    }
}

struct TideState {
    physics: TidePhysics,
    ticker: Ticker,
}

impl MomentAnim for TideState {
    fn ticker_mut(&mut self) -> &mut Ticker {
        &mut self.ticker
    }
    fn wants_tick(&self) -> bool {
        (self.physics.level - self.physics.target).abs() > 0.0008
            || self.physics.velocity.abs() > 0.004
    }
    fn tick(&mut self, dt: f32, cx: &mut Context<Self>) {
        if !motion::enabled(cx) {
            self.physics.level = self.physics.target;
            self.physics.velocity = 0.0;
            self.physics.slosh = 0.016;
            return;
        }
        let settled = self.physics.step(dt);
        if settled {
            self.physics.phase = self.physics.phase.rem_euclid(std::f32::consts::TAU);
        }
    }
}

/// 潮汐进度圆（点击 +25%，满后点击归零；液面弹簧晃动）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct TideProgress {
    id: ElementId,
    initial: f32,
}

impl TideProgress {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            initial: 0.4,
        }
    }
    pub fn initial(mut self, initial: f32) -> Self {
        self.initial = initial.clamp(0.0, 1.0);
        self
    }
}

impl RenderOnce for TideProgress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), SharedString::from("tide"))),
            cx,
            |_, _| TideState {
                physics: TidePhysics::new(self.initial),
                ticker: Ticker::default(),
            },
        );
        let animate = motion::enabled(cx);
        let p = cx.dtk_palette();
        let accent = p.highlight().to_hsla();
        let ink = p.text().to_hsla();
        let on_accent = p.highlighted_text().to_hsla();
        let mut phys = state.read(cx).physics;
        if !animate {
            phys.level = phys.target;
            phys.velocity = 0.0;
            phys.slosh = 0.016;
            phys.phase = 0.0;
        }
        let click_state = state.clone();
        let paint = move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let size = TIDE_SIZE;
            let amp = phys.slosh;
            let tilt = (phys.velocity * 0.5).clamp(-0.25, 0.25);
            // 后浪（更淡）
            let mut back = PathBuilder::fill();
            back.move_to(point(px(ox), px(oy + size)));
            let mut x = 0.0;
            while x <= size {
                let t = x / size;
                let y = phys.surface_y(t, 1.6, amp * 0.8, -tilt * 0.6) * size;
                back.line_to(point(px(ox + x), px(oy + y)));
                x += 2.0;
            }
            back.line_to(point(px(ox + size), px(oy + size)));
            back.close();
            if let Ok(path) = back.build() {
                window.paint_path(path, with_alpha(accent, 0.35));
            }
            // 前浪
            let mut front = PathBuilder::fill();
            front.move_to(point(px(ox), px(oy + size)));
            let mut x = 0.0;
            while x <= size {
                let t = x / size;
                let y = phys.surface_y(t, 0.0, amp, tilt) * size;
                front.line_to(point(px(ox + x), px(oy + y)));
                x += 2.0;
            }
            front.line_to(point(px(ox + size), px(oy + size)));
            front.close();
            if let Ok(path) = front.build() {
                window.paint_path(path, accent);
            }
        };
        let pct = (phys.level * 100.0).round() as i32;
        let water_h = phys.level * TIDE_SIZE;
        let text_style = move |color: gpui_kit::Hsla| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(30.))
                .font_weight(FontWeight::BOLD)
                .text_color(color)
                .child(format!("{pct}%"))
        };
        let water_style = text_style(on_accent);
        let base_style = text_style(ink);
        div()
            .id(self.id.clone())
            .a11y(
                a11y::Role::Button,
                a11y::id("moment", &self.id.to_string()),
                format!("潮汐进度 {pct}%"),
            )
            .relative()
            .w(px(TIDE_SIZE + 8.0))
            .h(px(TIDE_SIZE + 8.0))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                let animate = motion::enabled(cx);
                click_state.update(cx, |s, cx| {
                    let target = if s.physics.target >= 0.999 {
                        0.0
                    } else {
                        ((s.physics.target + TIDE_STEP + 0.001) * 4.0).floor() / 4.0
                    };
                    s.physics.target = target.clamp(0.0, 1.0);
                    if animate {
                        s.ensure_tick(cx);
                    } else {
                        s.physics.level = s.physics.target;
                        s.physics.velocity = 0.0;
                        s.physics.slosh = 0.016;
                        s.physics.phase = 0.0;
                    }
                    cx.notify();
                });
            })
            .child(
                div()
                    .relative()
                    .w(px(TIDE_SIZE))
                    .h(px(TIDE_SIZE))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(with_alpha(accent, 0.10))
                    .child(
                        canvas(|_, _, _| (), paint)
                            .absolute()
                            .inset_0(),
                    )
                    .child(div().absolute().inset_0().child(base_style))
                    .child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .right(px(0.))
                            .bottom(px(0.))
                            .h(px(water_h))
                            .overflow_hidden()
                            .child(
                                div()
                                    .absolute()
                                    .left(px(0.))
                                    .top(px(-(TIDE_SIZE - water_h)))
                                    .w(px(TIDE_SIZE))
                                    .h(px(TIDE_SIZE))
                                    .child(water_style),
                            ),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .left(px(4.))
                    .top(px(4.))
                    .w(px(TIDE_SIZE))
                    .h(px(TIDE_SIZE))
                    .rounded_full()
                    .border_1()
                    .border_color(with_alpha(ink, 0.10)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ink_geometry_targets_and_squash() {
        assert_eq!(ink_knob_x(false), 5.0);
        assert_eq!(ink_knob_x(true), 43.0);
        assert_eq!(ink_fill_radius(false), 0.0);
        assert_eq!(ink_fill_radius(true), 80.0);
        assert_eq!(ink_squash(0.0), (1.0, 1.0));
        assert_eq!(ink_squash(0.32), (1.3, 0.84));
        assert_eq!(ink_squash(0.68), (0.94, 1.06));
        assert_eq!(ink_squash(1.0), (1.0, 1.0));
        assert_eq!(ink_squash(-1.0), (1.0, 1.0));
        assert_eq!(ink_squash(2.0), (1.0, 1.0));
    }

    #[test]
    fn ink_clip_polygon_fills_pill_and_clips() {
        // 半径 0 不产生多边形。
        assert!(ink_clip_polygon(23.0, 23.0, 0.0, 84.0, 46.0).is_empty());
        // 小半径完全在胶囊内。
        let small = ink_clip_polygon(23.0, 23.0, 10.0, 84.0, 46.0);
        let area_small = polygon_signed_area(&small).abs();
        let expected_small = std::f32::consts::PI * 10.0 * 10.0;
        assert!((area_small - expected_small).abs() / expected_small < 0.02, "area={area_small}");
        // 大半径被胶囊裁剪：面积趋近胶囊面积 πr² + (w−2r)·h。
        let big = ink_clip_polygon(23.0, 23.0, 80.0, 84.0, 46.0);
        let area_big = polygon_signed_area(&big).abs();
        let r = 23.0;
        let stadium_area = std::f32::consts::PI * r * r + (84.0 - 2.0 * r) * 46.0;
        assert!(
            (area_big - stadium_area).abs() / stadium_area < 0.02,
            "area={area_big} stadium={stadium_area}"
        );
        // 图元都在胶囊范围内。
        for &(x, y) in &big {
            assert!(x >= -0.1 && x <= 84.1 && y >= -0.1 && y <= 46.1, "outside: {x},{y}");
        }
    }

    #[test]
    fn disc_clip_round_rect_respects_corners_and_area() {
        assert!(clip_disc_round_rect(10.0, 10.0, 0.0, 40.0, 20.0, 6.0).is_empty());
        // 小圆完全在矩形内部。
        let small = clip_disc_round_rect(20.0, 10.0, 5.0, 40.0, 20.0, 6.0);
        let a_small = polygon_signed_area(&small).abs();
        let want = std::f32::consts::PI * 25.0;
        assert!((a_small - want).abs() / want < 0.03, "area={a_small}");
        // 大圆被圆角矩形裁剪：结果全部落在边界内。
        let big = clip_disc_round_rect(20.0, 10.0, 50.0, 40.0, 20.0, 6.0);
        let a_big = polygon_signed_area(&big).abs();
        let r = 6.0f32;
        let rect_area = 40.0 * 20.0 - (4.0 - std::f32::consts::PI) * r * r;
        assert!((a_big - rect_area).abs() / rect_area < 0.03, "area={a_big}");
        for &(x, y) in &big {
            assert!(x >= -0.1 && x <= 40.1 && y >= -0.1 && y <= 20.1);
        }
    }

    #[test]
    fn like_profiles_endpoints() {
        assert_eq!(like_heart_scale(0.0), 1.0);
        assert_eq!(like_heart_scale(1.0), 1.0);
        assert!((like_heart_scale(0.45) - 1.28).abs() < 1e-4);
        assert!(like_heart_scale(0.2) < 1.0);
        // 未到延迟时间不出星火。
        assert_eq!(like_spark(0, 0.0), (0.0, 0.0, 0.0, 0.0));
        // 爆发末尾星火淡出。
        let (_, _, r, a) = like_spark(0, 1.0);
        assert!(a < 0.01 && r < 0.7);
    }

    #[test]
    fn copy_check_reveals_after_swap_begins() {
        assert_eq!(copy_check_fraction(0.0), 0.0);
        assert_eq!(copy_check_fraction(0.22), 0.0);
        assert!(copy_check_fraction(0.6) > 0.4);
        assert_eq!(copy_check_fraction(1.0), 1.0);
        // 折线部分揭示：终点与全段一致。
        let pts = [(0.0, 0.0), (3.0, 4.0)];
        assert_eq!(partial_polyline(&pts, 0.5), vec![(0.0, 0.0), (1.5, 2.0)]);
        assert_eq!(partial_polyline(&pts, 1.0), vec![(0.0, 0.0), (3.0, 4.0)]);
    }

    #[test]
    fn hold_ease_and_phases() {
        assert_eq!(hold_fill_ease(0.0), 0.0);
        assert_eq!(hold_fill_ease(1.0), 1.0);
        assert!((hold_fill_ease(0.5) - 0.5).abs() < 1e-6);
        assert!(hold_fill_ease(0.2) < 0.2);
    }

    #[test]
    fn ripple_ring_expands_and_fades() {
        let (r0, a0) = ripple_ring(100.0, 0.0);
        let (r1, a1) = ripple_ring(100.0, 1.0);
        assert!(r0 < r1);
        assert!((a0 - 0.9).abs() < 1e-4);
        assert!(a1.abs() < 1e-4);
    }

    #[test]
    fn tide_physics_converges_without_overshoot_far() {
        let mut phys = TidePhysics::new(0.4);
        phys.target = 0.65;
        let mut settled = false;
        for _ in 0..400 {
            if phys.step(1.0 / 60.0) {
                settled = true;
                break;
            }
        }
        assert!(settled, "tide 物理未在 6.6s 内收敛");
        assert!((phys.level - 0.65).abs() < 1e-4);
        assert!(phys.velocity.abs() < 1e-4);
        // 水面在静止时仍然可计算，且满/空振幅为 0。
        phys.level = 1.0;
        let a = phys.surface_y(0.3, 0.0, 0.05, 0.0);
        let b = phys.surface_y(0.6, 0.0, 0.05, 0.0);
        assert!((a - 0.0).abs() < 1e-6 && (b - 0.0).abs() < 1e-6);
    }

}
