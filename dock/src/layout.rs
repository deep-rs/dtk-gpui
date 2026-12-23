//! 合并窗口的区域树（纯逻辑，无 GPUI/平台依赖）。
//!
//! 外扩拼接语义：叶子保持各自固定尺寸（`PaneSizes`），`Split` 只决定左右/上下
//! 相邻拼接顺序；合并窗口外框总尺寸 = 区域树并集尺寸（横向求和宽、取最大高；
//! 纵向求和、取最大宽），不做内部压缩/比例分割。根永远是宿主本地区域
//! （`PaneRef::Local`），每个客人窗口作为完整区域拼在外侧。

use std::collections::HashMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::protocol::DockEdge;

/// 分割方向：`Horizontal` = 左右并排（缝是竖线）；`Vertical` = 上下排列（缝是横线）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// 区域引用：宿主本地区域 or 某个已拼接的客人窗口。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PaneRef {
    Local,
    Remote(String),
}

impl PaneRef {
    pub fn remote(token: impl Into<String>) -> Self {
        Self::Remote(token.into())
    }
}

/// 区域树节点。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LayoutNode {
    Pane(PaneRef),
    Split {
        axis: Axis,
        first: Box<LayoutNode>,
        second: Box<LayoutNode>,
    },
}

/// 各区域固定逻辑尺寸（逻辑像素）。
///
/// `local` = 宿主本窗口完整尺寸（含标题栏）；`remote` = 客人内容区尺寸（不含其
/// 标题栏，内容-only 拼接）；`titlebar` = 宿主标题栏高度，用于横向拼接时把客人
/// 内容顶边对齐到宿主内容顶边（标题栏横向扩展覆盖客人区域上方）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaneSizes {
    pub local: (f32, f32),
    pub remote: HashMap<String, (f32, f32)>,
    /// 宿主标题栏高度（逻辑像素；0 表示不做内容顶对齐）。
    pub titlebar: f32,
}

impl PaneSizes {
    pub fn new(local: (f32, f32)) -> Self {
        Self {
            local,
            remote: HashMap::new(),
            titlebar: 0.0,
        }
    }

    pub fn with_titlebar(mut self, titlebar: f32) -> Self {
        self.titlebar = if titlebar.is_finite() {
            titlebar.max(0.0)
        } else {
            0.0
        };
        self
    }

    pub fn with_remote(mut self, token: impl Into<String>, size: (f32, f32)) -> Self {
        self.remote.insert(token.into(), size);
        self
    }

    pub fn size_of(&self, pane: &PaneRef) -> (f32, f32) {
        match pane {
            PaneRef::Local => self.local,
            PaneRef::Remote(token) => self
                .remote
                .get(token)
                .copied()
                .unwrap_or((self.local.0.max(1.0), self.local.1.max(1.0))),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    pub fn translate(&self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.width, self.height)
    }
}

/// 一个区域在合并窗口坐标系里的局部矩形（逻辑像素）。
#[derive(Clone, Debug, PartialEq)]
pub struct PaneRect {
    pub pane: PaneRef,
    pub rect: RectF,
}

/// 区域之间的拼接边界（`axis` 是父 Split 方向）。
#[derive(Clone, Debug, PartialEq)]
pub struct Seam {
    pub id: String,
    /// Horizontal 时缝是竖线（x 固定），Vertical 时是横线（y 固定）。
    pub axis: Axis,
    /// 缝线起点：Horizontal = (边界 x, 0)；Vertical = (0, 边界 y)。
    pub x: f32,
    pub y: f32,
    /// 缝线长度（沿垂直于分割轴的方向）。
    pub length: f32,
    /// 从根到该 Split 的子索引路径（空 = 根 Split）。
    pub path: Vec<u8>,
}

impl Seam {
    /// 以缝线为中心的命中矩形（保留给旧调用/测试；UI 用宿主侧条带）。
    pub fn hit_rect(&self, thickness: f32) -> RectF {
        match self.axis {
            Axis::Horizontal => {
                RectF::new(self.x - thickness / 2.0, self.y, thickness, self.length)
            }
            Axis::Vertical => {
                RectF::new(self.x, self.y - thickness / 2.0, self.length, thickness)
            }
        }
    }
}

/// `compute` 的结果。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayoutResult {
    pub panes: Vec<PaneRect>,
    pub seams: Vec<Seam>,
    /// 合并窗口区域树逻辑总尺寸。
    pub size: (f32, f32),
}

impl LayoutResult {
    pub fn pane(&self, pane: &PaneRef) -> Option<&PaneRect> {
        self.panes.iter().find(|p| &p.pane == pane)
    }

    pub fn seam(&self, path: &[u8]) -> Option<&Seam> {
        self.seams.iter().find(|s| s.path.as_slice() == path)
    }

    pub fn seam_at(&self, x: f32, y: f32, thickness: f32) -> Option<&Seam> {
        self.seams
            .iter()
            .find(|s| s.hit_rect(thickness).contains(x, y))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LayoutError {
    PaneNotFound,
    InvalidPath,
    InvalidSize,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutError::PaneNotFound => write!(f, "pane not found"),
            LayoutError::InvalidPath => write!(f, "invalid seam path"),
            LayoutError::InvalidSize => write!(f, "invalid region size"),
        }
    }
}

impl std::error::Error for LayoutError {}

impl LayoutNode {
    pub fn local() -> Self {
        Self::Pane(PaneRef::Local)
    }

    pub fn remote(token: impl Into<String>) -> Self {
        Self::Pane(PaneRef::Remote(token.into()))
    }

    pub fn is_single_local(&self) -> bool {
        matches!(self, Self::Pane(PaneRef::Local))
    }

    /// 把 `remote` 作为新区域拼到当前整棵树的外侧（外扩）。
    ///
    /// Left/Top → 新区域在 first；Right/Bottom → 新区域在 second。
    pub fn insert_edge(&self, edge: DockEdge, remote: &str) -> Self {
        let remote_node = Self::remote(remote);
        match edge {
            DockEdge::Left => Self::Split {
                axis: Axis::Horizontal,
                first: Box::new(remote_node),
                second: Box::new(self.clone()),
            },
            DockEdge::Right => Self::Split {
                axis: Axis::Horizontal,
                first: Box::new(self.clone()),
                second: Box::new(remote_node),
            },
            DockEdge::Top => Self::Split {
                axis: Axis::Vertical,
                first: Box::new(remote_node),
                second: Box::new(self.clone()),
            },
            DockEdge::Bottom => Self::Split {
                axis: Axis::Vertical,
                first: Box::new(self.clone()),
                second: Box::new(remote_node),
            },
        }
    }

    /// 移除某个区域；移除后父 Split 折叠为兄弟节点。根若被移除返回 `Ok(None)`。
    pub fn remove_pane(&self, pane: &PaneRef) -> Result<Option<Self>, LayoutError> {
        match self {
            Self::Pane(p) => {
                if p == pane {
                    Ok(None)
                } else {
                    Err(LayoutError::PaneNotFound)
                }
            }
            Self::Split { axis, first, second } => match first.remove_pane(pane) {
                Ok(Some(new_first)) => Ok(Some(Self::Split {
                    axis: *axis,
                    first: Box::new(new_first),
                    second: second.clone(),
                })),
                Ok(None) => Ok(Some((**second).clone())),
                Err(LayoutError::PaneNotFound) => match second.remove_pane(pane) {
                    Ok(Some(new_second)) => Ok(Some(Self::Split {
                        axis: *axis,
                        first: first.clone(),
                        second: Box::new(new_second),
                    })),
                    Ok(None) => Ok(Some((**first).clone())),
                    Err(e) => Err(e),
                },
                Err(e) => Err(e),
            },
        }
    }

    /// 按各区域固定尺寸计算区域矩形、缝与合并总尺寸（原点 = 合并窗口左上角）。
    pub fn compute(&self, sizes: &PaneSizes) -> LayoutResult {
        let mut out = LayoutResult::default();
        let mut path = Vec::new();
        let (w, h, _content_top) =
            compute_node(self, 0.0, 0.0, &mut path, sizes, &mut out);
        out.size = (w, h);
        out
    }

    /// 每个 `insert_edge` 产生的 Split 恰有一个直接子节点是单个 Remote 区域；
    /// 返回该 Remote token 以及它是否是 first 子节点。
    pub fn direct_remote_side_at_path(&self, path: &[u8]) -> Option<(String, bool)> {
        fn direct(node: &LayoutNode) -> Option<(String, bool)> {
            match node {
                LayoutNode::Split { first, second, .. } => {
                    if let LayoutNode::Pane(PaneRef::Remote(t)) = &**first {
                        return Some((t.clone(), true));
                    }
                    if let LayoutNode::Pane(PaneRef::Remote(t)) = &**second {
                        return Some((t.clone(), false));
                    }
                    None
                }
                _ => None,
            }
        }
        let mut node = self;
        for (i, step) in path.iter().enumerate() {
            match node {
                LayoutNode::Split { first, second, .. } => {
                    node = match *step {
                        0 => first,
                        1 => second,
                        _ => return None,
                    };
                    if i + 1 == path.len() {
                        return direct(node);
                    }
                }
                LayoutNode::Pane(_) => return None,
            }
        }
        direct(node)
    }

    pub fn direct_remote_at_path(&self, path: &[u8]) -> Option<String> {
        self.direct_remote_side_at_path(path).map(|(t, _)| t)
    }

    /// 收集所有 Remote token（用于断连/关闭清理）。
    pub fn remote_panes(&self) -> Vec<String> {
        fn walk(node: &LayoutNode, out: &mut Vec<String>) {
            match node {
                LayoutNode::Pane(PaneRef::Remote(t)) => out.push(t.clone()),
                LayoutNode::Pane(PaneRef::Local) => {}
                LayoutNode::Split { first, second, .. } => {
                    walk(first, out);
                    walk(second, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(self, &mut out);
        out
    }
}

fn seam_id(path: &[u8]) -> String {
    if path.is_empty() {
        "seam:root".to_string()
    } else {
        format!(
            "seam:{}",
            path.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(".")
        )
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Metrics {
    w: f32,
    h: f32,
    /// 子树内容区顶边相对子树外框顶边的偏移（本地 = 标题栏高度，客人 = 0）。
    content_top: f32,
}

fn measure_node(node: &LayoutNode, sizes: &PaneSizes) -> Metrics {
    match node {
        LayoutNode::Pane(PaneRef::Local) => {
            let (w, h) = sizes.size_of(&PaneRef::Local);
            let w = w.max(0.0);
            let h = h.max(0.0);
            Metrics {
                w,
                h,
                content_top: sizes.titlebar.clamp(0.0, h),
            }
        }
        LayoutNode::Pane(PaneRef::Remote(_)) => {
            let (w, h) = match node {
                LayoutNode::Pane(p) => sizes.size_of(p),
                _ => (0.0, 0.0),
            };
            Metrics {
                w: w.max(0.0),
                h: h.max(0.0),
                content_top: 0.0,
            }
        }
        LayoutNode::Split { axis, first, second } => {
            let fm = measure_node(first, sizes);
            let sm = measure_node(second, sizes);
            match axis {
                Axis::Horizontal => {
                    // 内容顶边对齐：first 外框顶=0，second 下移 (fm.content_top - sm.content_top)。
                    let y2 = fm.content_top - sm.content_top;
                    let min_y = 0.0_f32.min(y2);
                    let max_bottom = fm.h.max(y2 + sm.h);
                    Metrics {
                        w: fm.w + sm.w,
                        h: (max_bottom - min_y).max(0.0),
                        content_top: fm.content_top - min_y,
                    }
                }
                Axis::Vertical => Metrics {
                    w: fm.w.max(sm.w),
                    h: fm.h + sm.h,
                    content_top: fm.content_top,
                },
            }
        }
    }
}

/// 递归计算；返回 (外接逻辑尺寸 w,h, 内容顶边相对本节点顶边偏移)。
fn compute_node(
    node: &LayoutNode,
    x: f32,
    y: f32,
    path: &mut Vec<u8>,
    sizes: &PaneSizes,
    out: &mut LayoutResult,
) -> (f32, f32, f32) {
    match node {
        LayoutNode::Pane(pane) => {
            let (w, h) = sizes.size_of(pane);
            let w = w.max(0.0);
            let h = h.max(0.0);
            let content_top = match pane {
                PaneRef::Local => sizes.titlebar.clamp(0.0, h),
                PaneRef::Remote(_) => 0.0,
            };
            out.panes.push(PaneRect {
                pane: pane.clone(),
                rect: RectF::new(x, y, w, h),
            });
            (w, h, content_top)
        }
        LayoutNode::Split { axis, first, second } => match axis {
            Axis::Horizontal => {
                let fm = measure_node(first, sizes);
                let sm = measure_node(second, sizes);
                let y2 = fm.content_top - sm.content_top;
                let min_y = 0.0_f32.min(y2);
                let first_y = 0.0 - min_y;
                let second_y = y2 - min_y;
                let total_w = fm.w + sm.w;
                let total_h = (fm.h.max(y2 + sm.h) - min_y).max(0.0);
                path.push(0);
                let (fw, _fh, fct) =
                    compute_node(first, x, y + first_y, path, sizes, out);
                path.pop();
                path.push(1);
                let (_sw, _sh, _sct) =
                    compute_node(second, x + fw, y + second_y, path, sizes, out);
                path.pop();
                out.seams.push(Seam {
                    id: seam_id(path),
                    axis: *axis,
                    x: x + fw,
                    y,
                    length: total_h,
                    path: path.clone(),
                });
                (total_w, total_h, first_y + fct)
            }
            Axis::Vertical => {
                let fm = measure_node(first, sizes);
                let sm = measure_node(second, sizes);
                let total_w = fm.w.max(sm.w);
                let total_h = fm.h + sm.h;
                path.push(0);
                let (fw, fh, fct) = compute_node(first, x, y, path, sizes, out);
                path.pop();
                path.push(1);
                compute_node(second, x, y + fh, path, sizes, out);
                path.pop();
                out.seams.push(Seam {
                    id: seam_id(path),
                    axis: *axis,
                    x,
                    y: y + fh,
                    length: total_w,
                    path: path.clone(),
                });
                let _ = (fw, sm);
                (total_w, total_h, fct)
            }
        },
    }
}
