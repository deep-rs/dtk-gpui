//! Presence：挂载/卸载的“在场”语义（相当于 CSS transition + 条件渲染的组合）。
//!
//! 用法约定：**组件本身始终在父元素里渲染**，由 `visible` 驱动内容是否在场；
//! 不要在 `if visible { ... }` 里包 `Presence`，否则组件一消失状态就没了，退场
//! 动画也无从播放。
//!
//! - 显示：内容挂载，透明度从 `initial_opacity`（默认 0）弹到 1；
//! - 隐藏：内容继续渲染，透明度弹回 0；弹簧收敛（[`presence_exit_ms`] 上界）
//!   后卸载内容，期间不请求多余帧；
//! - 打断：退场中再次显示 → spring 直接改回目标 1，从当前透明度继续；
//! - reduce_motion：显示/隐藏都立即落到终态（隐藏时同步卸载）。

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, ElementId, IntoElement, RenderOnce, SharedString,
    SpringAnimation, Window, div,
};

use super::{presence_exit_ms, spring_standard};

/// 在场状态机：内容是否渲染 + 目标可见性 + 退场卸载调度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresenceState {
    rendered: bool,
    visible: bool,
    generation: u64,
    exit_scheduled: Option<u64>,
}

impl PresenceState {
    /// 以初始目标可见性创建；可见时内容已挂载，首帧即播进场。
    pub fn new(visible: bool) -> Self {
        Self {
            rendered: visible,
            visible,
            generation: 0,
            exit_scheduled: None,
        }
    }

    /// 内容当前是否在树里（退场期间仍为 true）。
    pub fn rendered(&self) -> bool {
        self.rendered
    }

    /// 目标是否可见。
    pub fn visible(&self) -> bool {
        self.visible
    }

    /// 相位代次：每次显示/隐藏切换自增，可用于调试或强制重建动画元素。
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// 驱动目标可见性；返回状态是否发生变化（调用方应重绘）。
    pub fn set_visible(&mut self, visible: bool) -> bool {
        if self.visible == visible {
            return false;
        }
        self.visible = visible;
        if visible {
            self.rendered = true;
            self.generation += 1;
            self.exit_scheduled = None;
        } else if self.rendered {
            self.generation += 1;
            self.exit_scheduled = None;
        }
        true
    }

    /// 退场卸载超时：目标隐藏、内容仍在场且尚未安排时返回一次 `Some(ms)`。
    ///
    /// 重复调用（同一代次）返回 `None`，避免每帧重复 spawn 定时器。
    pub fn take_exit_deadline(&mut self, after_ms: u64) -> Option<u64> {
        if self.visible || !self.rendered || self.exit_scheduled == Some(self.generation) {
            return None;
        }
        self.exit_scheduled = Some(self.generation);
        Some(after_ms)
    }

    /// 退场结束：卸载内容。幂等；只在“不可见但仍在场”时返回 true。
    pub fn finish_exit(&mut self) -> bool {
        if !self.visible && self.rendered {
            self.rendered = false;
            self.exit_scheduled = None;
            true
        } else {
            false
        }
    }
}

/// 进场/退场淡入淡出容器。
#[derive(gpui_kit::IntoElement)]
pub struct Presence {
    id: ElementId,
    visible: bool,
    initial_opacity: f32,
    content: Option<AnyElement>,
}

impl Presence {
    /// `id` 在当前视图内必须唯一（状态与弹簧都按它缓存）。
    pub fn new(id: impl Into<ElementId>, visible: bool, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            visible,
            initial_opacity: 0.0,
            content: Some(content.into_any_element()),
        }
    }

    /// 首次挂载时的起始透明度（默认 0；设 1 可只做退场淡出）。
    pub fn initial_opacity(mut self, opacity: f32) -> Self {
        self.initial_opacity = opacity.clamp(0.0, 1.0);
        self
    }
}

impl RenderOnce for Presence {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| {
            PresenceState::new(self.visible)
        });

        let reduce = !super::enabled(cx);
        let exit_ms = presence_exit_ms();
        let mut deadline = None;
        state.update(cx, |state, cx| {
            let changed = state.set_visible(self.visible);
            if !self.visible {
                if reduce {
                    // 无障碍“减少动态”：隐藏立即生效，不排卸载定时器。
                    if state.finish_exit() {
                        cx.notify();
                    }
                } else {
                    deadline = state.take_exit_deadline(exit_ms);
                }
            }
            if changed {
                cx.notify();
            }
        });

        if let Some(after_ms) = deadline {
            let state = state.clone();
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(after_ms))
                    .await;
                let _ = state.update(cx, |state, cx| {
                    if state.finish_exit() {
                        cx.notify();
                    }
                });
            })
            .detach();
        }

        let (rendered, visible) = {
            let state = state.read(cx);
            (state.rendered(), state.visible())
        };
        if !rendered {
            return div().into_any_element();
        }

        let content = self
            .content
            .take()
            .expect("Presence 内容只应在渲染时取一次");
        if reduce {
            // 全局开关关闭或 reduce_motion：不挂 spring，直接渲染终态。
            return div().child(content).into_any_element();
        }

        let target = if visible { 1.0 } else { 0.0 };
        let spring = SpringAnimation::new(spring_standard())
            .to(target)
            .from(self.initial_opacity);

        div()
            .child(content)
            .with_spring(
                ElementId::from((self.id.clone(), SharedString::from("opacity"))),
                spring,
                |el, opacity| el.opacity(opacity),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_presence_renders_nothing() {
        let state = PresenceState::new(false);
        assert!(!state.rendered());
        assert!(!state.visible());
    }

    #[test]
    fn visible_presence_mounts_and_tracks_target() {
        let mut state = PresenceState::new(true);
        assert!(state.rendered());
        assert_eq!(state.generation(), 0);

        assert!(!state.set_visible(true), "目标未变化不应产生新代次");
        assert_eq!(state.generation(), 0);
    }

    #[test]
    fn hiding_keeps_content_until_exit_finishes() {
        let mut state = PresenceState::new(true);
        assert!(state.set_visible(false));
        assert_eq!(state.generation(), 1);
        assert!(state.rendered(), "退场期间内容必须仍在树里");
        assert!(!state.visible());

        // 卸载超时只安排一次
        assert_eq!(state.take_exit_deadline(180), Some(180));
        assert_eq!(state.take_exit_deadline(180), None);

        assert!(state.finish_exit());
        assert!(!state.rendered());
        assert!(!state.finish_exit(), "finish_exit 必须幂等");
    }

    #[test]
    fn showing_again_interrupts_exit() {
        let mut state = PresenceState::new(true);
        state.set_visible(false);
        state.take_exit_deadline(180);

        assert!(state.set_visible(true));
        assert!(state.rendered());
        assert!(state.visible());
        assert_eq!(state.generation(), 2);

        // 打断后退场超时不再生效
        assert_eq!(state.take_exit_deadline(180), None);
    }

    #[test]
    fn hide_before_first_render_is_a_noop() {
        let mut state = PresenceState::new(false);
        assert!(!state.set_visible(false));
        assert_eq!(state.take_exit_deadline(180), None);
        assert!(!state.finish_exit());
        assert!(!state.rendered());
    }
}
