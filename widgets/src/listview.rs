//! DTK 列表族（T15/T43）——DStyledItemDelegate 等价 + DListView + DBounceAnimation。
//!
//! 真值来源（T43 探针 `tools/probe/t43_listview.cpp` + 参考源码）：
//! - 委托背景：dstyleditemdelegate.cpp paint + dstyle.cpp PE_ItemBackground——
//!   背景型 NoBackground/ClipCornerBackground/RoundedBackground（默认 RoundedBackground，
//!   构造函数置入）；圆角 PM_FrameRadius（普通 8/紧凑 6，buttons.frame_radius_for 同源）；
//!   非 RoundedBackground 走 directions=Vertical 分段：首项上圆角、中项直角、末项下圆角
//!   （ItemDelegate.qml getCornersForBackground 同语义）；内容 margins =
//!   (PM_ContentsMargins 10, FrameRadius, 10, FrameRadius)（setBackgroundType；
//!   NoBackground 清空为 0）。
//! - 行几何：itemSize 204×40；initStyleOption 把 rect 底边减 itemSpacing(10) → 背景带
//!   30 高、底部 10px 行距。选中由 PE_PanelItemViewItem 画 Highlight（恒全圆角，30 高）；
//!   未选中走 PE_ItemBackground。RoundedBackground hover 顶边再内缩 1px（30→29）。
//!   ItemBackground hover brush 实测 light #191919 α31 / dark #E5E5E5 α36
//!   （见 item_background_hover 注释）；选中行文本 HighlightedText（paint L996）。
//! - 行规格：FlowStyle.qml itemDelegate——高 40、宽 204、图标 24、文本 t9 = 12pt/16px、
//!   行高 24；文本矩形 x = margins.left + 9（空图标矩形 right()+PM_ContentsSpacing），
//!   垂直在 30 带内居中（墨迹 y=8..23）。
//! - DBounceAnimation：dbounceanimation.cpp——eventFilter 装在 scroll area 上，滚轮在
//!   滚动边界时累计 **pixelDelta**，bounceBack 先 QTimer::singleShot(100) 再以
//!   deltaSum/16 px（C++ int 截断，方向即越界方向）做 100ms InQuart（t⁴）去程 +
//!   1000ms 回程；本移植用自管 offset 滚动 + 越界触发回弹动画（触发即重放，deltaSum
//!   随事件清零的简化见 bounce_delta）。

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, Animation, AnimationExt as _, App, ClickEvent, ElementId, Entity, IntoElement,
    RenderOnce, SharedString, Window,
};

use theme::color::DtkColor;
use theme::state::SizeMode;
use theme::ActiveDtkTheme;

use crate::a11y::{self, A11yExt as _};
use crate::buttons::child_id;
use crate::motion::{IndicatorRect, SelectionIndicator};

// ---------------------------------------------------------------------------
// 真值纯函数（单测锚点）
// ---------------------------------------------------------------------------

/// 列表项高（FlowStyle itemDelegate.height）。
pub const LIST_ITEM_HEIGHT: f64 = 40.0;
/// 列表项宽（FlowStyle itemDelegate.width）。
pub const LIST_ITEM_WIDTH: f64 = 204.0;
/// 列表项图标尺寸（FlowStyle itemDelegate.iconSize）。
pub const LIST_ICON_SIZE: f64 = 24.0;

/// 委托 itemSpacing（DListView 构造默认 RoundedBackground → setItemSpacing(10)；
/// T43 探针：ClipCorner 在构造后再切换仍保留 10）。
pub const LIST_ITEM_SPACING: f64 = 10.0;
/// 背景带高：initStyleOption 把 `option->rect` 底边减去 spacing（dstyleditemdelegate.cpp
/// L1362）→ 40-10=30；即行顶部 30px 为背景，底部 10px 留空（视觉上的行间距）。
pub const LIST_BACKGROUND_HEIGHT: f64 = LIST_ITEM_HEIGHT - LIST_ITEM_SPACING;
/// 文本相对内容区左缘的额外缩进：viewItemLayout 用空图标矩形 right()+PM_ContentsSpacing。
/// 实测文本矩形 x = margins.left + 9（margins.left 10→19，NoBackground 0→9）。
pub const LIST_TEXT_INDENT: f64 = 9.0;
/// 文本字号：DFontSizeManager t9 = 12pt = 16px @96dpi（探针 QFontInfo.pixelSize）。
pub const LIST_TEXT_SIZE: f64 = 16.0;
/// 文本行高：QFontMetrics.height() = 24（ascent 19 / descent 5）。
pub const LIST_TEXT_LINE_HEIGHT: f64 = 24.0;

/// 回弹起播延迟（DBounceAnimation::bounceBack 的 QTimer::singleShot(100)）。
pub const BOUNCE_DELAY_MS: u64 = 100;
/// 回弹去程时长（QPropertyAnimation 100ms InQuart）。
pub const BOUNCE_FORWARD_MS: u64 = 100;
/// 回弹回程时长（Backward 方向 1000ms）。
pub const BOUNCE_BACK_MS: u64 = 1000;

/// 委托背景型（DStyledItemDelegate::BackgroundType；构造函数默认 RoundedBackground）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BackgroundType {
    NoBackground,
    ClipCornerBackground,
    #[default]
    RoundedBackground,
}

/// 项在分组中的位置（DStyleOptionBackgroundGroup::ItemBackgroundPosition）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemPosition {
    OnlyOne,
    Beginning,
    Middle,
    End,
}

/// 四角圆角半径（tl, tr, br, bl）。
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct CornerRadii {
    pub tl: f64,
    pub tr: f64,
    pub br: f64,
    pub bl: f64,
}

impl CornerRadii {
    fn all(r: f64) -> Self {
        Self { tl: r, tr: r, br: r, bl: r }
    }
}

/// 委托内容 margins（setBackgroundType：(10, FrameRadius, 10, FrameRadius)）。
pub fn delegate_margins(mode: SizeMode) -> (f64, f64, f64, f64) {
    let r = crate::buttons::frame_radius_for(mode);
    (
        10.0,
        r,
        10.0,
        r,
    )
}

/// 实际生效的委托 margins：NoBackground 时 setBackgroundType 把 margins 清空为 0
/// （T43 探针：d->margins fresh/rounded/clip=(10,8,10,8)，nobg=(0,0,0,0)）。
pub fn effective_delegate_margins(bg: BackgroundType, mode: SizeMode) -> (f64, f64, f64, f64) {
    if bg == BackgroundType::NoBackground {
        (0.0, 0.0, 0.0, 0.0)
    } else {
        delegate_margins(mode)
    }
}

/// 项背景四角圆角（dstyle.cpp PE_ItemBackground：Rounded 全圆角；
/// ClipCorner 垂直分段——OnlyOne 全、Beginning 上、Middle 0、End 下；NoBackground 0）。
pub fn item_corner_radii(bg: BackgroundType, pos: ItemPosition, mode: SizeMode) -> CornerRadii {
    let r = crate::buttons::frame_radius_for(mode);
    match bg {
        BackgroundType::NoBackground => CornerRadii::default(),
        BackgroundType::RoundedBackground => CornerRadii::all(r),
        BackgroundType::ClipCornerBackground => match pos {
            ItemPosition::OnlyOne => CornerRadii::all(r),
            ItemPosition::Beginning => CornerRadii { tl: r, tr: r, br: 0.0, bl: 0.0 },
            ItemPosition::Middle => CornerRadii::default(),
            ItemPosition::End => CornerRadii { tl: 0.0, tr: 0.0, br: r, bl: r },
        },
    }
}

/// 项位置推导（首/中/末/唯一）。
pub fn item_position(index: usize, count: usize) -> ItemPosition {
    if count <= 1 {
        ItemPosition::OnlyOne
    } else if index == 0 {
        ItemPosition::Beginning
    } else if index == count - 1 {
        ItemPosition::End
    } else {
        ItemPosition::Middle
    }
}

/// ItemBackground hover 色（DStyle::generatedBrush ItemBackground hover）。
///
/// 真值（T43 探针直接采 generatedBrush 结果 + 合成像素）：
/// - light：base #000000 α7 → brush **#191919 α31**（over #F8F8F8 = #DDDDDD）；
/// - dark：base #FFFFFF α12 → brush **#E5E5E5 α36**（over #252525 = #404040）。
/// 注意 light 分支不是纯黑：本机 dtkgui 的 adjustColorValue 负增量实现会把 L=0 的
/// 黑色抬起 ~10%（#191919），与 reference 源码公式不一致；以像素真值为准。
pub fn item_background_hover(_base: DtkColor, dark: bool) -> DtkColor {
    if dark {
        DtkColor::from_rgba8(0xE5, 0xE5, 0xE5, 36)
    } else {
        DtkColor::from_rgba8(0x19, 0x19, 0x19, 31)
    }
}

/// 选中条矩形（相对行容器：x=0、y=选中下标×行高、宽=列表宽、高=背景带高）。
/// 越界/无选中返回 `None`（指示器不挂载）。
pub fn list_selection_rect(selected: Option<usize>, count: usize, width: f64) -> Option<IndicatorRect> {
    selected.filter(|i| *i < count).map(|i| {
        IndicatorRect::new(
            0.0,
            i as f32 * LIST_ITEM_HEIGHT as f32,
            width as f32,
            LIST_BACKGROUND_HEIGHT as f32,
        )
    })
}

/// 回弹位移（deltaSum/16，C++ int 截断；限幅 ±40 防异常滚轮数据）。
pub fn bounce_delta(delta_sum_px: f64) -> f64 {
    (delta_sum_px / 16.0).trunc().clamp(-40.0, 40.0)
}

/// InQuart 缓动（QEasingCurve::InQuart：t⁴）。
pub fn in_quart(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * t
}

// ---------------------------------------------------------------------------
// ListView（DListView + DStyledItemDelegate + DBounceAnimation）
// ---------------------------------------------------------------------------

/// 滚动列表状态（调用方持有；滚轮事件在分发期不能建 keyed state，与
/// `SliderState` 同一模式）。
#[derive(Clone, Debug, Default)]
pub struct ListViewState {
    /// 滚动偏移 [0, content_h - view_h]。
    pub offset: f64,
    /// 回弹触发代数（+1 重放动画）。
    pub bounce_gen: u32,
    /// 最近一次越界回弹位移（带方向，bounce_delta）。
    pub bounce_shift: f64,
}

/// `DListView`：委托背景型列表。给定 `state` + `view_height` 后为自管滚动的视口
/// （内容超高可滚，边界越界触发 [`bounce_delta`] 回弹动画，DBounceAnimation 移植）；
/// 两者缺省时全部平铺。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct ListView {
    id: ElementId,
    items: Vec<SharedString>,
    selected: Option<usize>,
    background_type: BackgroundType,
    width: f64,
    view_height: Option<f64>,
    state: Option<Entity<ListViewState>>,
    on_select: Option<Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>>,
}

impl ListView {
    pub fn new(id: impl Into<ElementId>, items: Vec<SharedString>) -> Self {
        Self {
            id: id.into(),
            items,
            selected: None,
            background_type: BackgroundType::RoundedBackground,
            width: LIST_ITEM_WIDTH,
            view_height: None,
            state: None,
            on_select: None,
        }
    }

    /// 当前选中项。
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// 委托背景型（默认 RoundedBackground，DStyledItemDelegate 构造真值）。
    pub fn background_type(mut self, bg: BackgroundType) -> Self {
        self.background_type = bg;
        self
    }

    /// 视口高度（配合 [`ListView::state`] 启用自管滚动 + 越界回弹）。
    pub fn view_height(mut self, h: f64) -> Self {
        self.view_height = Some(h);
        self
    }

    /// 滚动状态（调用方持有，`ListViewState::default()` 即可）。
    pub fn state(mut self, state: &Entity<ListViewState>) -> Self {
        self.state = Some(state.clone());
        self
    }

    pub fn width(mut self, w: f64) -> Self {
        self.width = w;
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ListView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let p = cx.dtk_palette().clone();
        let mode = cx.dtk_theme().size_mode();
        let id = self.id.clone();
        let count = self.items.len();
        let content_h = count as f64 * LIST_ITEM_HEIGHT;
        let highlight = p.highlight();
        let highlighted_text = p.highlighted_text().to_hsla();
        let text_color = p.window_text().to_hsla();
        let hover_color = item_background_hover(p.item_background(), dark).to_hsla();
        let (bg_type, width, view_h, selected) =
            (self.background_type, self.width, self.view_height, self.selected);
        let a11y_id = a11y::id("list", &id.to_string());
        let a11y_label = a11y::label(a11y::KEY_LIST);

        // 行内容：委托 margins (10, r, 10, r)；文本左缘 = margins.left + 9（viewItemLayout）。
        let (ml, _mt, _mr, _mb) = effective_delegate_margins(bg_type, mode);
        let text_left = ml + LIST_TEXT_INDENT;
        let radius = crate::buttons::frame_radius_for(mode);
        let item_bg = p.item_background().to_hsla();
        let has_band = bg_type != BackgroundType::NoBackground;

        let rows: Vec<gpui_kit::AnyElement> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                let radii = item_corner_radii(bg_type, item_position(i, count), mode);
                let is_sel = selected == Some(i);
                let row_id = child_id(&id, SharedString::from(format!("row-{i}")));
                let group_name = SharedString::from(format!("{}", row_id));
                let row_a11y_id = a11y::id("list_item", &row_id.to_string());
                let a11y_label = label.clone();
                let on_select = self.on_select.clone();

                div()
                    .id(row_id)
                    .a11y_role(a11y::Role::ListItem)
                    .a11y_id(row_a11y_id)
                    .a11y_label(a11y_label)
                    .a11y_selected(is_sel)
                    .aria_position_in_set(i + 1)
                    .aria_size_of_set(count)
                    .relative()
                    .w_full()
                    .h(px(LIST_ITEM_HEIGHT as f32))
                    .group(group_name.clone())
                    .cursor_pointer()
                    .when_some(on_select, |d, cb| {
                        d.on_click(move |_: &ClickEvent, w, cx| cb(&i, w, cx))
                    })
                    .when(!is_sel && has_band, move |d| {
                        // 普通态 ItemBackground + hover 覆盖层。RoundedBackground
                        // （directions=0）的 hover 在 dstyle.cpp L1108 把 rect 顶边内缩
                        // 1px（30→29，y+1，顶部 1px 露出页面底）；ClipCorner
                        // （directions=Vertical）不缩。hover 只改 opacity（布局属性在
                        // gpui hover 样式里不重排，实测 top/h 无效）。
                        let is_rounded = bg_type == BackgroundType::RoundedBackground;
                        let corners = move |el: gpui_kit::Div| {
                            el.rounded_tl(px(radii.tl as f32))
                                .rounded_tr(px(radii.tr as f32))
                                .rounded_br(px(radii.br as f32))
                                .rounded_bl(px(radii.bl as f32))
                        };
                        d.child(corners(
                            div()
                                .absolute()
                                .top(px(0.))
                                .left(px(0.))
                                .w_full()
                                .h(px(LIST_BACKGROUND_HEIGHT as f32))
                                .bg(item_bg)
                                .group_hover(group_name.clone(), |s| s.opacity(0.0)),
                        ))
                        .child(corners(
                            div()
                                .absolute()
                                .top(px(if is_rounded { 1. } else { 0. }))
                                .left(px(0.))
                                .w_full()
                                .h(px(if is_rounded {
                                    (LIST_BACKGROUND_HEIGHT - 1.0) as f32
                                } else {
                                    LIST_BACKGROUND_HEIGHT as f32
                                }))
                                .bg(hover_color)
                                .opacity(0.0)
                                .group_hover(group_name, |s| s.opacity(1.0)),
                        ))
                    })
                    .child(
                        // 文本：Qt 文本矩形 x=margins.left+9、墨迹 y=8..23（行高 24 在 30
                        // 带内居中）。gpui 16px 字在 24 行高内墨迹上缘约 +1/+4，故盒位置
                        // 左移 1px 后逐像素对齐（垂直由 30 带内居中）（T43 gallery diff 标定）。
                        div()
                            .absolute()
                            .top(px(0.))
                            .left(px((text_left - 1.0) as f32))
                            .h(px(LIST_BACKGROUND_HEIGHT as f32))
                            .flex()
                            .items_center()
                            .text_size(px(LIST_TEXT_SIZE as f32))
                            .line_height(px(LIST_TEXT_LINE_HEIGHT as f32))
                            .text_color(if is_sel { highlighted_text } else { text_color })
                            .child(label),
                    )
                    .into_any_element()
            })
            .collect();

        // 选中条：容器级绝对定位层（行之下），选中变化时四维 spring 滑动
        //（SelectionIndicator；reduce_motion 直接落位、收敛即停帧）。
        let indicator = list_selection_rect(selected, count, width).map(|rect| {
            SelectionIndicator::new(child_id(&id, "selection-indicator"), rect, highlight.to_hsla())
                .radius(radius as f32)
        });
        let rows_stack = div()
            .relative()
            .flex()
            .flex_col()
            .w(px(width as f32))
            .children(indicator)
            .children(rows);

        match (view_h, self.state) {
            (None, _) => div()
                .id(id)
                .a11y_role(a11y::Role::List)
                .a11y_id(a11y_id)
                .a11y_label(a11y_label)
                .w(px(width as f32))
                .child(rows_stack)
                .into_any_element(),
            (Some(view_h), None) => {
                // 未提供 state：不滚动，直接平铺（视口高度裁切）
                div()
                    .id(id)
                    .a11y_role(a11y::Role::List)
                    .a11y_id(a11y_id)
                    .a11y_label(a11y_label)
                    .w(px(width as f32))
                    .h(px(view_h as f32))
                    .overflow_hidden()
                    .child(rows_stack)
                    .into_any_element()
            }
            (Some(view_h), Some(state)) => {
                // 自管滚动：offset ∈ [0, content_h - view_h]；边界越界 → 回弹动画
                //（DBounceAnimation：位移 deltaSum/16，去程 100ms InQuart、回程 1000ms）。
                let st = state.read(cx);
                let (offset_v, gen_v, shift_v) = (st.offset, st.bounce_gen, st.bounce_shift);
                let max_offset = (content_h - view_h).max(0.0);

                let stack = div()
                    .id(child_id(&id, "scroller"))
                    .a11y_role(a11y::Role::List)
                    .a11y_id(a11y_id)
                    .a11y_label(a11y_label)
                    .w(px(width as f32))
                    .h(px(view_h as f32))
                    .overflow_hidden()
                    .on_scroll(move |event, _window, cx| {
                        let dy = match event.delta {
                            gpui_kit::ScrollDelta::Pixels(pt) => f64::from(pt.y),
                            gpui_kit::ScrollDelta::Lines(lines) => f64::from(lines.y) * 40.0,
                        };
                        state.update(cx, |s, cx| {
                            let next = (s.offset - dy).clamp(0.0, max_offset);
                            // 边界越界：记下本次回弹位移（带方向）并重放动画
                            let bounced = ((next <= 0.0 && dy > 0.0)
                                || (next >= max_offset && dy < 0.0))
                                && max_offset > 0.0;
                            s.offset = next;
                            if bounced {
                                s.bounce_shift = bounce_delta(dy);
                                s.bounce_gen = s.bounce_gen.wrapping_add(1);
                            }
                            cx.notify();
                        });
                    });

                // 回弹动画壳：延迟 100ms → shift（100ms InQuart）→ 0（1000ms InQuart）。
                // DBounceAnimation：bounceBack 先 QTimer::singleShot(100) 再启动去程。
                let content = div().child(div().top(px(-(offset_v as f32))).child(rows_stack));
                let bounce_el = if gen_v > 0 && shift_v.abs() > f64::EPSILON {
                    content
                        .with_animations(
                            child_id(&id, "bounce-ani"),
                            vec![
                                Animation::new(std::time::Duration::from_millis(BOUNCE_DELAY_MS)),
                                Animation::new(std::time::Duration::from_millis(
                                    BOUNCE_FORWARD_MS,
                                ))
                                .with_easing(in_quart),
                                Animation::new(std::time::Duration::from_millis(
                                    BOUNCE_BACK_MS,
                                ))
                                .with_easing(in_quart),
                            ],
                            move |el, stage, t| {
                                let v = match stage {
                                    0 => 0.0,
                                    1 => shift_v * f64::from(in_quart(t)),
                                    _ => shift_v * (1.0 - f64::from(in_quart(t))),
                                };
                                el.top(px(v as f32))
                            },
                        )
                        .into_any_element()
                } else {
                    content.into_any_element()
                };

                stack.child(bounce_el).into_any_element()
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use theme::palette::standard_palette;

    #[test]
    fn list_item_metrics_match_flow_style() {
        assert_eq!(LIST_ITEM_HEIGHT, 40.0);
        assert_eq!(LIST_ITEM_WIDTH, 204.0);
        assert_eq!(LIST_ICON_SIZE, 24.0);
        // T43 探针：spacing 10 → 背景带 30 高；文本 t9 12pt/16px，行高 24
        assert_eq!(LIST_ITEM_SPACING, 10.0);
        assert_eq!(LIST_BACKGROUND_HEIGHT, 30.0);
        assert_eq!(LIST_TEXT_INDENT, 9.0);
        assert_eq!(LIST_TEXT_SIZE, 16.0);
        assert_eq!(LIST_TEXT_LINE_HEIGHT, 24.0);
    }

    #[test]
    fn delegate_margins_truth() {
        // (PM_ContentsMargins 10, FrameRadius, 10, FrameRadius)；普通 8 / 紧凑 6
        assert_eq!(delegate_margins(SizeMode::Normal), (10.0, 8.0, 10.0, 8.0));
        assert_eq!(delegate_margins(SizeMode::Compact), (10.0, 6.0, 10.0, 6.0));
        // NoBackground 清空 margins；其余型保持
        let no = BackgroundType::NoBackground;
        let round = BackgroundType::RoundedBackground;
        let clip = BackgroundType::ClipCornerBackground;
        assert_eq!(effective_delegate_margins(no, SizeMode::Normal), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(effective_delegate_margins(round, SizeMode::Normal), (10.0, 8.0, 10.0, 8.0));
        assert_eq!(effective_delegate_margins(clip, SizeMode::Compact), (10.0, 6.0, 10.0, 6.0));
    }

    #[test]
    fn item_corner_radii_truth() {
        let r = item_corner_radii(BackgroundType::RoundedBackground, ItemPosition::Middle, SizeMode::Normal);
        assert_eq!(r, CornerRadii { tl: 8.0, tr: 8.0, br: 8.0, bl: 8.0 });
        // ClipCorner 垂直分段（ItemDelegate.qml getCornersForBackground 语义）
        let c = |pos| item_corner_radii(BackgroundType::ClipCornerBackground, pos, SizeMode::Normal);
        assert_eq!(c(ItemPosition::Beginning), CornerRadii { tl: 8.0, tr: 8.0, br: 0.0, bl: 0.0 });
        assert_eq!(c(ItemPosition::Middle), CornerRadii::default());
        assert_eq!(c(ItemPosition::End), CornerRadii { tl: 0.0, tr: 0.0, br: 8.0, bl: 8.0 });
        assert_eq!(c(ItemPosition::OnlyOne), CornerRadii::all(8.0));
        // 紧凑 6；NoBackground 0
        assert_eq!(
            item_corner_radii(BackgroundType::ClipCornerBackground, ItemPosition::OnlyOne, SizeMode::Compact),
            CornerRadii::all(6.0)
        );
        assert_eq!(
            item_corner_radii(BackgroundType::NoBackground, ItemPosition::OnlyOne, SizeMode::Normal),
            CornerRadii::default()
        );
    }

    #[test]
    fn item_position_derivation() {
        use ItemPosition::*;
        assert_eq!(item_position(0, 1), OnlyOne);
        assert_eq!(item_position(0, 3), Beginning);
        assert_eq!(item_position(1, 3), Middle);
        assert_eq!(item_position(2, 3), End);
    }

    #[test]
    fn item_background_hover_truth() {
        // generatedBrush ItemBackground hover 像素真值（T43 探针实测 brush）：
        // light #191919 α31 / dark #E5E5E5 α36（α+10 从 7→31、12→36）
        let base = standard_palette(theme::ColorType::Light).item_background();
        assert_eq!(base.to_hex(), "#00000007");
        let hover = item_background_hover(base, false);
        assert_eq!(hover.to_hex(), "#1919191F");
        let base_d = standard_palette(theme::ColorType::Dark).item_background();
        assert_eq!(base_d.to_hex(), "#FFFFFF0C");
        let hover_d = item_background_hover(base_d, true);
        assert_eq!(hover_d.to_hex(), "#E5E5E524");
    }

    #[test]
    fn bounce_truth() {
        // deltaSum/16 C++ int 截断，限幅 ±40；InQuart t⁴
        assert_eq!(bounce_delta(160.0), 10.0);
        assert_eq!(bounce_delta(-320.0), -20.0);
        assert_eq!(bounce_delta(120.0), 7.0); // 7.5 → 7（trunc）
        assert_eq!(bounce_delta(4000.0), 40.0);
        assert_eq!(bounce_delta(-4000.0), -40.0);
        assert_eq!(in_quart(0.0), 0.0);
        assert_eq!(in_quart(0.5), 0.0625);
        assert_eq!(in_quart(1.0), 1.0);
        assert_eq!(in_quart(2.0), 1.0); // 截断
        assert_eq!(BOUNCE_DELAY_MS, 100);
        assert_eq!(BOUNCE_FORWARD_MS, 100);
        assert_eq!(BOUNCE_BACK_MS, 1000);
    }

    #[test]
    fn list_selection_rect_truth() {
        // 选中条 = 行容器坐标：x0、y=下标×行高(40)、宽=列表宽、高=背景带(30)
        let r = list_selection_rect(Some(2), 8, 204.0).unwrap();
        assert_eq!(r, IndicatorRect::new(0.0, 80.0, 204.0, 30.0));
        assert_eq!(r.right(), 204.0);
        assert_eq!(r.bottom(), 110.0);
        // 越界 / 无选中 / 空列表 → 指示器不挂载
        assert_eq!(list_selection_rect(Some(8), 8, 204.0), None);
        assert_eq!(list_selection_rect(None, 8, 204.0), None);
        assert_eq!(list_selection_rect(Some(0), 0, 204.0), None);
    }

    #[test]
    fn background_type_default_is_rounded() {
        // DStyledItemDelegate 构造函数置 RoundedBackground
        assert_eq!(BackgroundType::default(), BackgroundType::RoundedBackground);
    }
}
