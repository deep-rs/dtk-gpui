//! SelectionIndicator：选中项背后的滑动指示条（下划线 / 高亮胶囊）。
//!
//! 纯几何（[`IndicatorRect`]）+ 四维 spring 驱动的绝对定位层：选中项变化时
//! x / y / width / height 各自重定向，保留速度、可中途改选；弹簧收敛即停帧。
//!
//! 用法：放在 `relative` 容器里、作为**第一个子元素**（位于内容之下），
//! `target` 取选中项相对该容器的矩形。容器尺寸变化时 target 也要跟着重算。
//! reduce_motion 下直接跳到新矩形（gpui 弹簧层处理）。

use gpui_kit::prelude::*;
use gpui_kit::{
    AnimationExt as _, App, ElementId, Hsla, IntoElement, RenderOnce, SharedString,
    SpringAnimation, Window, div, px,
};

use super::spring_fast;

/// 指示器矩形（相对父容器的像素坐标）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IndicatorRect {
    /// 左边缘。
    pub x: f32,
    /// 上边缘。
    pub y: f32,
    /// 宽度。
    pub width: f32,
    /// 高度。
    pub height: f32,
}

impl IndicatorRect {
    /// 由左上角与尺寸构造。
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// 右边缘坐标。
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    /// 下边缘坐标。
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    /// 水平中心。
    pub fn center_x(&self) -> f32 {
        self.x + self.width * 0.5
    }

    /// 零面积（不渲染）。
    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// 线性插值（测试与不走 spring 的场合；`t` 在 0..=1 内）。
pub fn lerp_rect(from: IndicatorRect, to: IndicatorRect, t: f32) -> IndicatorRect {
    let t = t.clamp(0.0, 1.0);
    IndicatorRect {
        x: from.x + (to.x - from.x) * t,
        y: from.y + (to.y - from.y) * t,
        width: from.width + (to.width - from.width) * t,
        height: from.height + (to.height - from.height) * t,
    }
}

/// 取选中项矩形；越界或无选中返回 `None`。
pub fn rect_for_selected(rects: &[IndicatorRect], selected: Option<usize>) -> Option<IndicatorRect> {
    selected.and_then(|index| rects.get(index)).copied()
}

/// 选中指示条。
#[derive(gpui_kit::IntoElement)]
pub struct SelectionIndicator {
    id: ElementId,
    target: IndicatorRect,
    color: Hsla,
    radius: f32,
}

impl SelectionIndicator {
    /// `id` 在当前视图内必须唯一（四个方向的 spring 都按它缓存）。
    pub fn new(id: impl Into<ElementId>, target: IndicatorRect, color: Hsla) -> Self {
        Self {
            id: id.into(),
            target,
            color,
            radius: 8.0,
        }
    }

    /// 圆角（像素，默认 8）。
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.0);
        self
    }

    /// 新目标矩形（构件重建时传入即可；相同值不会触发动画）。
    pub fn target(mut self, target: IndicatorRect) -> Self {
        self.target = target;
        self
    }

    /// 覆盖颜色（默认由构造参数给出）。
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = color;
        self
    }
}

fn dim_id(base: &ElementId, dim: &'static str) -> ElementId {
    ElementId::from((base.clone(), SharedString::from(dim)))
}

impl RenderOnce for SelectionIndicator {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let target = self.target;
        if target.is_empty() {
            return div().into_any_element();
        }
        let static_dot = div()
            .absolute()
            .left(px(target.x))
            .top(px(target.y))
            .w(px(target.width))
            .h(px(target.height))
            .rounded(px(self.radius))
            .bg(self.color);
        if !super::enabled(cx) {
            // 全局动效关闭：直接落到目标矩形，不挂四条 spring。
            return static_dot.into_any_element();
        }

        let config = spring_fast();
        let base = div()
            .absolute()
            .left(px(target.x))
            .top(px(target.y))
            .w(px(target.width))
            .h(px(target.height))
            .child(
                div()
                    .size_full()
                    .rounded(px(self.radius))
                    .bg(self.color),
            );

        // 四条路径各自一个 spring：目标变化时保留位置/速度，互不干扰。
        let element = base
            .with_spring(
                dim_id(&self.id, "x"),
                SpringAnimation::new(config).to(px(target.x)),
                |el, x| el.left(x),
            )
            .with_spring(
                dim_id(&self.id, "y"),
                SpringAnimation::new(config).to(px(target.y)),
                move |el, y| el.map_element(move |inner| inner.top(y)),
            )
            .with_spring(
                dim_id(&self.id, "width"),
                SpringAnimation::new(config).to(px(target.width)),
                move |el, width| {
                    el.map_element(move |inner| inner.map_element(move |inner| inner.w(width)))
                },
            )
            .with_spring(
                dim_id(&self.id, "height"),
                SpringAnimation::new(config).to(px(target.height)),
                move |el, height| {
                    el.map_element(move |inner| {
                        inner.map_element(move |inner| {
                            inner.map_element(move |inner| inner.h(height))
                        })
                    })
                },
            );

        element.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> IndicatorRect {
        IndicatorRect::new(x, y, w, h)
    }

    #[test]
    fn rect_helpers() {
        let r = rect(10.0, 4.0, 40.0, 32.0);
        assert_eq!(r.right(), 50.0);
        assert_eq!(r.bottom(), 36.0);
        assert_eq!(r.center_x(), 30.0);
        assert!(!r.is_empty());
        assert!(rect(0.0, 0.0, 0.0, 10.0).is_empty());
    }

    #[test]
    fn lerp_rect_endpoints_and_midpoint() {
        let from = rect(0.0, 0.0, 20.0, 10.0);
        let to = rect(100.0, 20.0, 40.0, 30.0);
        assert_eq!(lerp_rect(from, to, 0.0), from);
        assert_eq!(lerp_rect(from, to, 1.0), to);
        assert_eq!(lerp_rect(from, to, 0.5), rect(50.0, 10.0, 30.0, 20.0));
        // 越界钳制
        assert_eq!(lerp_rect(from, to, -1.0), from);
        assert_eq!(lerp_rect(from, to, 2.0), to);
    }

    #[test]
    fn rect_for_selected_bounds() {
        let rects = [rect(0.0, 0.0, 10.0, 10.0), rect(10.0, 0.0, 20.0, 10.0)];
        assert_eq!(rect_for_selected(&rects, Some(1)), Some(rects[1]));
        assert_eq!(rect_for_selected(&rects, Some(2)), None);
        assert_eq!(rect_for_selected(&rects, None), None);
        assert_eq!(rect_for_selected(&[], Some(0)), None);
    }
}
