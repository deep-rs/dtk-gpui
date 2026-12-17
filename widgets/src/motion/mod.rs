//! 动效语义组件（M13/T5）——presence / selection_indicator / animated_number / collapse。
//!
//! 契约（T6 接入、T7 文档化）：
//!
//! - **静止不耗帧**：动画统一交给 gpui 的 `with_spring` / `with_animation` 驱动，
//!   弹簧收敛或一次性动画结束后不再请求动画帧；本模块不引入逐帧定时器。
//! - **可中断**：目标变化直接改写 spring 的 target（保留当前位置与速度），
//!   不排队、不重置；反向操作（展开中收起、退场中显示）从当前值继续。
//! - **reduce_motion**：`App::reduce_motion()` 为真时，gpui 动画层对
//!   `with_spring` / `with_animation` 直接落到终态；不经过动画层的纯逻辑用
//!   [`effective_ms`] 把时长归零。gallery 截图模式统一 `set_reduce_motion(true)`。
//! - **卸载语义**：presence 的退场由 spring 播完 + 一次性卸载超时完成；
//!   其余组件自身常驻，由调用方决定是否渲染。
//!
//! 时长/弹簧参数是 DTK 观感的近似值（120/180/240ms；临界阻尼、无过冲），
//! 不作为逐像素 oracle 的一部分。

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gpui_kit::{App, SpringConfig, SpringState};

pub mod animated_number;
pub mod collapse;
pub mod presence;
pub mod selection_indicator;

pub use animated_number::{AnimatedNumber, format_number, format_percent};
pub use collapse::{Collapse, collapse_height};
pub use presence::{Presence, PresenceState};
pub use selection_indicator::{IndicatorRect, SelectionIndicator, lerp_rect, rect_for_selected};

/// 快速反馈（hover/press）的标准时长。
pub const DURATION_FAST_MS: u64 = 120;
/// 常规进出场的标准时长。
pub const DURATION_NORMAL_MS: u64 = 180;
/// 较大位移 / 展开收起的标准时长。
pub const DURATION_SLOW_MS: u64 = 240;

/// 与 gpui `SpringAnimation` 默认收敛阈值一致。
pub const SPRING_EPSILON: f32 = 0.001;

/// 标准减速曲线（OutCubic）：起步快、收尾稳，`t` 在 0..=1 内。
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

/// reduce_motion 下的“有效时长”：归零。
///
/// 只给不经过 gpui 动画层的纯逻辑分支使用；动画元素本身由 gpui 处理。
pub fn effective_ms(ms: u64, cx: &App) -> u64 {
    if enabled(cx) { ms } else { 0 }
}

/// 标准弹簧：临界阻尼（阻尼比 = 1，无过冲），适合透明度/位移/尺寸。
pub fn spring_standard() -> SpringConfig {
    // c = 2√(k·m) = 2√400
    SpringConfig::new(400.0, 40.0, 1.0)
}

/// 快速弹簧：临界阻尼、收敛更快，适合选中指示器等短距离移动。
pub fn spring_fast() -> SpringConfig {
    // c = 2√(k·m) = 2√600
    SpringConfig::new(600.0, 48.989_795, 1.0)
}

/// 弹簧从 `from` 收敛到 `to` 的时长（毫秒；固定 `SPRING_EPSILON`）。
///
/// presence 用它给退场卸载定时器一个上界：弹簧停帧后最多再等一帧即卸载。
pub fn spring_settle_ms(config: SpringConfig, from: f32, to: f32) -> u64 {
    config
        .settle_time(
            SpringState {
                position: from,
                velocity: 0.0,
            },
            to,
            SPRING_EPSILON,
        )
        .as_millis() as u64
}

/// presence 退场（1 → 0）的卸载超时上界。
pub fn presence_exit_ms() -> u64 {
    // 多等一帧，避免定时器与最后一帧渲染抢跑。
    spring_settle_ms(spring_standard(), 1.0, 0.0) + 16
}

/// 时长毫秒 → `Duration`（0 也合法：无动画）。
pub fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

// ---------------------------------------------------------------------------
// 全局动效开关（M14：ui-moments 风格互动动效）
// ---------------------------------------------------------------------------

/// 进程级 UI 动效开关（默认开启）。
///
/// 与系统级 `App::reduce_motion()`（无障碍「减少动态」）是两个独立来源，
/// 对外统一用 [`enabled`] 判断：只有全局开关打开且系统未要求减少动态时，
/// 动效才播放。gallery 标题栏菜单「动效」同时改写本开关与
/// `App::set_reduce_motion`，因此既有控件的 `with_animation` / `with_spring`
/// 也会一起关闭。
static MOTION_ENABLED: AtomicBool = AtomicBool::new(true);

/// 设置全局动效开关；返回旧值。
pub fn set_enabled(enabled: bool) -> bool {
    MOTION_ENABLED.swap(enabled, Ordering::Relaxed)
}

/// 读取全局动效开关（不检查 `App::reduce_motion`）。
pub fn is_enabled() -> bool {
    MOTION_ENABLED.load(Ordering::Relaxed)
}

/// 翻转全局动效开关，返回新值。
pub fn toggle_enabled() -> bool {
    !MOTION_ENABLED.fetch_xor(true, Ordering::Relaxed)
}

/// 一键设置全局 UI 动效开关：同时改写库级开关与 `App::set_reduce_motion()`。
///
/// 推荐宿主应用用这一个入口——库内自研互动动效检查 [`enabled`]，既有基于
/// gpui `with_animation` / `with_spring` 的控件则随 `reduce_motion` 一起
/// 冻结/恢复；`set_enabled` 单独调用只影响自研动效与 `effective_ms`。
pub fn set_enabled_global(cx: &mut App, enabled: bool) -> bool {
    let prev = set_enabled(enabled);
    cx.set_reduce_motion(!enabled);
    prev
}

/// 当前是否允许 UI 动效：全局开关开启且 `reduce_motion` 为假。
pub fn enabled(cx: &App) -> bool {
    is_enabled() && !cx.reduce_motion()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_out_cubic_endpoints_and_shape() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        // 越界钳制
        assert_eq!(ease_out_cubic(-1.0), 0.0);
        assert_eq!(ease_out_cubic(2.0), 1.0);
        // OutCubic 中点 0.875
        assert!((ease_out_cubic(0.5) - 0.875).abs() < 1e-6);
        // 单调递增
        let mut prev = 0.0;
        for i in 0..=100 {
            let v = ease_out_cubic(i as f32 / 100.0);
            assert!(v >= prev, "ease_out_cubic 非单调：{v} < {prev}");
            prev = v;
        }
    }

    #[test]
    fn standard_spring_is_critically_damped_without_overshoot() {
        let config = spring_standard();
        let (_, damping_ratio) = config.canonical();
        assert!(
            (damping_ratio - 1.0).abs() < 1e-4,
            "标准弹簧应为临界阻尼，实际 ζ={damping_ratio}"
        );

        // 0 → 1 逐步推进，不得过冲，最终收敛。
        let mut state = SpringState {
            position: 0.0,
            velocity: 0.0,
        };
        for _ in 0..600 {
            state = config.step(state, 1.0, 1.0 / 60.0);
            assert!(
                state.position <= 1.0 + 1e-4,
                "临界阻尼弹簧过冲：{}",
                state.position
            );
        }
        assert!((state.position - 1.0).abs() < 1e-3);
    }

    #[test]
    fn spring_settle_times_are_bounded() {
        let enter = spring_settle_ms(spring_standard(), 0.0, 1.0);
        let exit = spring_settle_ms(spring_standard(), 1.0, 0.0);
        assert!(enter > 0 && enter <= 600, "进场收敛时长异常：{enter}ms");
        assert!(exit > 0 && exit <= 600, "退场收敛时长异常：{exit}ms");
        assert!(presence_exit_ms() >= exit);
    }

    #[test]
    fn global_switch_roundtrip_and_restores_default() {
        let old = set_enabled(false);
        assert!(!is_enabled());
        let previous = set_enabled(old);
        assert!(!previous, "set_enabled 返回旧值");
        assert_eq!(is_enabled(), old);
        assert!(!toggle_enabled(), "toggle 返回新值");
        // 恢复默认开启，避免影响其他测试。
        set_enabled(true);
        assert!(is_enabled());
    }

    #[test]
    fn fast_spring_is_faster_than_standard() {
        let standard = spring_settle_ms(spring_standard(), 0.0, 1.0);
        let fast = spring_settle_ms(spring_fast(), 0.0, 1.0);
        assert!(fast < standard, "快速弹簧应收敛更快：{fast} vs {standard}");
    }
}
