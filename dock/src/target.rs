//! 吸附目标命中与策略（纯函数，无平台/窗口依赖）。
//!
//! 四边规则：拖动窗口必须完全位于目标窗口该边之外侧（间隙 >= 0），间隙不超过
//! `config.distance * source_scale`，且垂直/水平投影有重叠。槽位规则：拖动窗口
//! 与槽位矩形（宿主本地物理像素 → 屏幕）的最近距离不超过阈值；槽位优先于边。

use crate::protocol::{
    DockEdge, DockEdges, ScreenRect, SlotSpec, WindowMeta,
};

/// 吸附/手势参数（默认 30px 阈值、400ms 长按解吸附、24px 拖出、4px 死区、
/// 3000ms 长按进入槽位编辑态）。各窗口可用 `WindowMeta::snap_distance` 覆盖
/// 吸附距离。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapConfig {
    /// 四边/槽位吸附距离的全局默认值（拖动窗口的逻辑像素；默认 30）。
    pub distance: f64,
    /// 长按解吸附的按住时长（毫秒）。
    pub detach_hold_ms: u64,
    /// 长按提起后拖出多少像素进入解吸附。
    pub detach_move_px: f64,
    /// 按下后小于该位移视作静止（区分 resize 与长按）。
    pub resize_deadzone_px: f64,
    /// 桌面槽位编辑态长按时长（毫秒，默认 3000 = 3 秒）。
    pub edit_hold_ms: u64,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            distance: 30.0,
            detach_hold_ms: 400,
            detach_move_px: 24.0,
            resize_deadzone_px: 4.0,
            edit_hold_ms: 3000,
        }
    }
}

/// 有效吸附距离（逻辑像素）：拖拽源窗口配置优先，其次宿主窗口配置，最后全局默认。
pub fn effective_snap_distance(
    source: &WindowMeta,
    target: &WindowMeta,
    config: &SnapConfig,
) -> f64 {
    let d = source
        .snap_distance
        .or(target.snap_distance)
        .unwrap_or(config.distance);
    if d.is_finite() {
        d.max(0.0)
    } else {
        config.distance.max(0.0)
    }
}

/// 命中结果。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Candidate {
    Edge { target: String, edge: DockEdge },
    Slot { target: String, slot: String },
}

impl Candidate {
    pub fn target(&self) -> &str {
        match self {
            Candidate::Edge { target, .. } | Candidate::Slot { target, .. } => target,
        }
    }

    pub fn edge(&self) -> Option<DockEdge> {
        match self {
            Candidate::Edge { edge, .. } => Some(*edge),
            Candidate::Slot { .. } => None,
        }
    }

    pub fn slot(&self) -> Option<&str> {
        match self {
            Candidate::Slot { slot, .. } => Some(slot),
            Candidate::Edge { .. } => None,
        }
    }

    /// 稳定比较键（供 tie-break / 状态 diff）。
    pub fn key(&self) -> String {
        match self {
            Candidate::Edge { target, edge } => {
                let e = match edge {
                    DockEdge::Left => "left",
                    DockEdge::Right => "right",
                    DockEdge::Top => "top",
                    DockEdge::Bottom => "bottom",
                };
                format!("edge:{target}:{e}")
            }
            Candidate::Slot { target, slot } => format!("slot:{target}:{slot}"),
        }
    }
}

/// host 是否接受这种 guest kind（空接受列表 = 任意）。
pub fn accepts_kind(accepted: &[String], kind: &str) -> bool {
    accepted.is_empty() || accepted.iter().any(|k| k == kind)
}

/// host 是否允许该边（`WindowMeta::host_edges` 位图）。
pub fn accepts_edge(meta: &WindowMeta, edge: DockEdge) -> bool {
    DockEdges(meta.host_edges).contains(edge)
}

fn scale_or_one(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

fn overlap_1d(a0: i32, a1: i32, b0: i32, b1: i32) -> bool {
    a0.min(a1) < b0.max(b1) && b0.min(b1) < a0.max(a1)
}

/// 槽位矩形（宿主本地物理像素）转为屏幕矩形。
pub fn slot_screen_rect(host_bounds: &ScreenRect, slot: &SlotSpec) -> ScreenRect {
    let r = slot.rect;
    ScreenRect::new(
        host_bounds.x.saturating_add(r.x),
        host_bounds.y.saturating_add(r.y),
        r.width,
        r.height,
    )
}

fn point_rect_distance(px: i32, py: i32, r: &ScreenRect) -> (i64, i64) {
    let dx = if px < r.x {
        i64::from(r.x) - i64::from(px)
    } else if px >= r.right() {
        i64::from(px) - i64::from(r.right())
    } else {
        0
    };
    let dy = if py < r.y {
        i64::from(r.y) - i64::from(py)
    } else if py >= r.bottom() {
        i64::from(py) - i64::from(r.bottom())
    } else {
        0
    };
    (dx, dy)
}

/// 槽位候选评分：有指针时优先「离鼠标最近」（指针到槽位矩形距离，其次到槽位中心
/// 距离），否则按源窗口与槽位距离。返回 (主距离, 次距离)。
fn slot_candidate_score(
    source: &WindowMeta,
    slot_rect: &ScreenRect,
    pointer: Option<(i32, i32)>,
) -> (f64, f64) {
    match pointer {
        Some((px, py)) => {
            let (dx, dy) = point_rect_distance(px, py, slot_rect);
            let pd2 = (dx * dx + dy * dy) as f64;
            let cx = slot_rect.x as f64 + slot_rect.width as f64 / 2.0;
            let cy = slot_rect.y as f64 + slot_rect.height as f64 / 2.0;
            let cd2 = (px as f64 - cx).powi(2) + (py as f64 - cy).powi(2);
            (pd2, cd2)
        }
        None => {
            let (dx, dy) = source.bounds.distance_to(slot_rect);
            ((dx * dx + dy * dy) as f64, 0.0)
        }
    }
}

fn find_slot_candidate_scored(
    source: &WindowMeta,
    target: &WindowMeta,
    config: &SnapConfig,
    pointer: Option<(i32, i32)>,
) -> Option<((f64, f64), Candidate)> {
    if source.window == target.window
        || source.embedded_into.is_some()
        || target.embedded_into.is_some()
    {
        return None;
    }
    let max_gap = effective_snap_distance(source, target, config) * scale_or_one(source.scale);
    let max_gap_sq = max_gap * max_gap;
    let mut best: Option<((f64, f64), String, Candidate)> = None;
    for slot in &target.slots {
        if !accepts_kind(&slot.accept_kinds, &source.kind) {
            continue;
        }
        let slot_rect = slot_screen_rect(&target.bounds, slot);
        let (dx, dy) = source.bounds.distance_to(&slot_rect);
        let d2 = (dx * dx + dy * dy) as f64;
        if d2 > max_gap_sq {
            continue;
        }
        let score = slot_candidate_score(source, &slot_rect, pointer);
        let cand = Candidate::Slot {
            target: target.window.clone(),
            slot: slot.id.clone(),
        };
        let replace = match &best {
            None => true,
            Some((bs, bslot, _)) => {
                score < *bs || (score == *bs && slot.id < *bslot)
            }
        };
        if replace {
            best = Some((score, slot.id.clone(), cand));
        }
    }
    best.map(|(score, _, c)| (score, c))
}

/// 在单个目标窗口的槽位中找最近候选（只看该目标；接受策略过滤）。
pub fn find_slot_candidate(
    source: &WindowMeta,
    target: &WindowMeta,
    config: &SnapConfig,
) -> Option<(f64, Candidate)> {
    find_slot_candidate_at(source, target, config, None)
}

/// 带指针位置的槽位候选：重叠多个槽位时选离鼠标最近的一个。
pub fn find_slot_candidate_at(
    source: &WindowMeta,
    target: &WindowMeta,
    config: &SnapConfig,
    pointer: Option<(i32, i32)>,
) -> Option<(f64, Candidate)> {
    find_slot_candidate_scored(source, target, config, pointer)
        .map(|((primary, _), cand)| (primary, cand))
}

/// 在多个目标窗口中选择最近的槽位候选。
pub fn find_any_slot_candidate(
    source: &WindowMeta,
    targets: &[WindowMeta],
    config: &SnapConfig,
) -> Option<Candidate> {
    find_any_slot_candidate_at(source, targets, config, None)
}

/// 带指针位置的多目标槽位候选。
pub fn find_any_slot_candidate_at(
    source: &WindowMeta,
    targets: &[WindowMeta],
    config: &SnapConfig,
    pointer: Option<(i32, i32)>,
) -> Option<Candidate> {
    let mut best: Option<((f64, f64), String, Candidate)> = None;
    for target in targets {
        if let Some((score, cand)) =
            find_slot_candidate_scored(source, target, config, pointer)
        {
            let key = cand.key();
            let replace = match &best {
                None => true,
                Some((bs, bk, _)) => score < *bs || (score == *bs && key < *bk),
            };
            if replace {
                best = Some((score, key, cand));
            }
        }
    }
    best.map(|(_, _, c)| c)
}

/// 四边候选：拖动窗口的矩形与目标窗口外缘间隙 <= 阈值且投影重叠。
pub fn find_edge_candidate(
    source: &WindowMeta,
    targets: &[WindowMeta],
    config: &SnapConfig,
) -> Option<Candidate> {
    let source_scale = scale_or_one(source.scale);
    let mut best: Option<(i64, String, Candidate)> = None;
    let s = &source.bounds;

    for target in targets {
        if source.window == target.window
            || source.embedded_into.is_some()
            || target.embedded_into.is_some()
        {
            continue;
        }
        if !accepts_kind(&target.accept_kinds, &source.kind) {
            continue;
        }
        let max_gap = effective_snap_distance(source, target, config) * source_scale;
        let t = &target.bounds;

        // 按固定边顺序枚举，保证 tie 稳定（Left, Right, Top, Bottom）。
        for edge in DockEdge::ALL {
            if !accepts_edge(target, edge) {
                continue;
            }
            let gap: i64 = match edge {
                DockEdge::Left => i64::from(t.x) - i64::from(s.right()),
                DockEdge::Right => i64::from(s.x) - i64::from(t.right()),
                DockEdge::Top => i64::from(t.y) - i64::from(s.bottom()),
                DockEdge::Bottom => i64::from(s.y) - i64::from(t.bottom()),
            };
            if gap < 0 || gap as f64 > max_gap {
                continue;
            }
            let overlap = match edge {
                DockEdge::Left | DockEdge::Right => overlap_1d(s.y, s.bottom(), t.y, t.bottom()),
                DockEdge::Top | DockEdge::Bottom => overlap_1d(s.x, s.right(), t.x, t.right()),
            };
            if !overlap {
                continue;
            }
            let cand = Candidate::Edge {
                target: target.window.clone(),
                edge,
            };
            let key = cand.key();
            let replace = match &best {
                None => true,
                Some((bg, bk, _)) => gap < *bg || (gap == *bg && key < *bk),
            };
            if replace {
                best = Some((gap, key, cand));
            }
        }
    }
    best.map(|(_, _, c)| c)
}

/// 综合候选：槽位优先，其次四边。`source` 若已被嵌入（`embedded_into` 有值）
/// 不作为拖拽源（返回 None）。
pub fn find_candidate(
    source: &WindowMeta,
    targets: &[WindowMeta],
    config: &SnapConfig,
) -> Option<Candidate> {
    find_candidate_at(source, targets, config, None)
}

/// 带指针位置的综合候选（重叠多个槽位时选离鼠标最近的一个）。
pub fn find_candidate_at(
    source: &WindowMeta,
    targets: &[WindowMeta],
    config: &SnapConfig,
    pointer: Option<(i32, i32)>,
) -> Option<Candidate> {
    if source.embedded_into.is_some() {
        return None;
    }
    if let Some(slot) = find_any_slot_candidate_at(source, targets, config, pointer) {
        return Some(slot);
    }
    find_edge_candidate(source, targets, config)
}

/// 供 host 侧校验 `DockRequest`：命中方向/槽位是否被策略允许且空间可行由
/// Controller 进一步检查布局；这里先给出策略判断。
pub fn request_allowed(
    source: &WindowMeta,
    target: &WindowMeta,
    edge: Option<DockEdge>,
    slot: Option<&str>,
) -> Result<(), &'static str> {
    if source.window == target.window {
        return Err("self dock");
    }
    if target.embedded_into.is_some() {
        return Err("target is embedded");
    }
    if !accepts_kind(&target.accept_kinds, &source.kind) {
        return Err("kind not accepted");
    }
    match (edge, slot) {
        (None, Some(slot_id)) => {
            let Some(slot) = target.slots.iter().find(|s| s.id == slot_id) else {
                return Err("unknown slot");
            };
            if !accepts_kind(&slot.accept_kinds, &source.kind) {
                return Err("slot kind not accepted");
            }
            Ok(())
        }
        (Some(e), None) => {
            if accepts_edge(target, e) {
                Ok(())
            } else {
                Err("edge not accepted")
            }
        }
        _ => Err("exactly one of edge/slot required"),
    }
}
