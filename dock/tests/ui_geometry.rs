//! T4 UI 几何单测：30px 外扩预览偏移/预览带/窗口 bounds 外扩、合并窗锚定、
//! 客人子窗落点、槽位几何、缝命中几何、幽灵矩形与区域菜单锚点。

use std::collections::HashMap;
use std::time::Instant;

use dock::controller::{
    clamp_move_rect, clamp_slot_rect, combined_window_bounds, expand_bounds_for_edge,
    expand_content_to_window, logical_rect_to_device, preview_band_rect, preview_offset,
    rect_from_drag, remote_child_rect_local, resize_slot_rect, GestureKind, GesturePhase,
    HostGesture, RemoteRegion, SlotResizeHandle, MIN_SLOT_SIZE_LOGICAL,
    PREVIEW_OUTER_LOGICAL,
};
use dock::layout::{Axis, PaneRef, RectF, Seam};
use dock::protocol::{DockEdge, PeerInfo, ScreenRect, SizeI, SlotSpec, WindowMeta};
use dock::ui::{
    ghost_content_rect, host_seam_geometry, menu_button_specs, region_menu_right_inset,
    slot_edit_handles, slot_guest_rect, slot_rect_logical,
};

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.02
}

fn peer() -> PeerInfo {
    PeerInfo { peer_id: "p".into(), pid: 1, app_id: "a".into() }
}

fn meta(token: &str) -> WindowMeta {
    WindowMeta::minimal(token, peer(), ScreenRect::new(0, 0, 400, 300))
}

#[test]
fn preview_offset_and_outer_band_for_all_four_edges() {
    let base = (1000.0, 750.0);
    assert_eq!(preview_offset(DockEdge::Left, PREVIEW_OUTER_LOGICAL), (30.0, 0.0));
    assert_eq!(preview_offset(DockEdge::Top, PREVIEW_OUTER_LOGICAL), (0.0, 30.0));
    assert_eq!(preview_offset(DockEdge::Right, PREVIEW_OUTER_LOGICAL), (0.0, 0.0));
    assert_eq!(preview_offset(DockEdge::Bottom, PREVIEW_OUTER_LOGICAL), (0.0, 0.0));

    // 预览带永远位于宿主原内容外围：左/上随偏移平移后仍在原内容外侧。
    assert_eq!(
        preview_band_rect(base, DockEdge::Left, PREVIEW_OUTER_LOGICAL),
        RectF::new(0.0, 0.0, 30.0, 750.0)
    );
    assert_eq!(
        preview_band_rect(base, DockEdge::Right, PREVIEW_OUTER_LOGICAL),
        RectF::new(1000.0, 0.0, 30.0, 750.0)
    );
    assert_eq!(
        preview_band_rect(base, DockEdge::Top, PREVIEW_OUTER_LOGICAL),
        RectF::new(0.0, 0.0, 1000.0, 30.0)
    );
    assert_eq!(
        preview_band_rect(base, DockEdge::Bottom, PREVIEW_OUTER_LOGICAL),
        RectF::new(0.0, 750.0, 1000.0, 30.0)
    );
    // 左/上预览带 + 偏移后宿主原内容屏幕位置不变。
    let (dx, dy) = preview_offset(DockEdge::Left, 60.0);
    assert_eq!(
        preview_band_rect(base, DockEdge::Left, 60.0).translate(dx, dy),
        RectF::new(60.0, 0.0, 60.0, 750.0)
    );
    let (dx, dy) = preview_offset(DockEdge::Top, 60.0);
    assert_eq!(
        preview_band_rect(base, DockEdge::Top, 60.0).translate(dx, dy),
        RectF::new(0.0, 60.0, 1000.0, 60.0)
    );
}

#[test]
fn expand_bounds_for_edge_grows_window_outward() {
    let bounds = ScreenRect::new(100, 200, 1000, 750);
    assert_eq!(
        expand_bounds_for_edge(bounds, DockEdge::Left, 60),
        ScreenRect::new(40, 200, 1060, 750)
    );
    assert_eq!(
        expand_bounds_for_edge(bounds, DockEdge::Right, 60),
        ScreenRect::new(100, 200, 1060, 750)
    );
    assert_eq!(
        expand_bounds_for_edge(bounds, DockEdge::Top, 60),
        ScreenRect::new(100, 140, 1000, 810)
    );
    assert_eq!(
        expand_bounds_for_edge(bounds, DockEdge::Bottom, 60),
        ScreenRect::new(100, 200, 1000, 810)
    );
    // 0 厚度不变；负厚度钳制为 0。
    assert_eq!(expand_bounds_for_edge(bounds, DockEdge::Left, 0), bounds);
    assert_eq!(expand_bounds_for_edge(bounds, DockEdge::Top, -10), bounds);
}

#[test]
fn combined_window_bounds_keeps_local_region_screen_position_fixed() {
    // B 拼在 A 左侧：A 在合并窗内偏移 (400,0)，窗口原点左移 400。
    let local_rect = RectF::new(400.0, 0.0, 1000.0, 750.0);
    let combined = combined_window_bounds((100, 100), &local_rect, (1400.0, 750.0), 1.0);
    assert_eq!(combined, ScreenRect::new(-300, 100, 1400, 750));
    assert_eq!(
        ScreenRect::new(
            combined.x + local_rect.x as i32,
            combined.y + local_rect.y as i32,
            local_rect.width as i32,
            local_rect.height as i32,
        ),
        ScreenRect::new(100, 100, 1000, 750)
    );

    // B 拼在 A 上方：A 在合并窗内偏移 (0,300)，窗口原点上移 300。
    let local_top = RectF::new(0.0, 300.0, 1000.0, 750.0);
    assert_eq!(
        combined_window_bounds((100, 100), &local_top, (1000.0, 1050.0), 1.0),
        ScreenRect::new(100, -200, 1000, 1050)
    );

    // 2x：设备像素 = 逻辑 * 2，本地原点仍锚定。
    let local_hi = RectF::new(400.0, 0.0, 1000.0, 750.0);
    assert_eq!(
        combined_window_bounds((200, 200), &local_hi, (1400.0, 750.0), 2.0),
        ScreenRect::new(-600, 200, 2800, 1500)
    );

    // 非法 scale 退回 1。
    assert_eq!(
        combined_window_bounds((100, 100), &RectF::new(0.0, 0.0, 1000.0, 750.0), (1000.0, 750.0), 0.0),
        ScreenRect::new(100, 100, 1000, 750)
    );
}

#[test]
fn remote_child_rect_is_content_only_and_detach_expands_titlebar() {
    // 内容-only 拼接：区域矩形本身就是客人内容区，子窗直接覆盖整个区域。
    let region = RectF::new(400.0, 50.0, 1000.0, 710.0);
    assert_eq!(
        remote_child_rect_local(&region, 50.0, 1.0),
        ScreenRect::new(400, 50, 1000, 710)
    );
    assert_eq!(
        remote_child_rect_local(&region, 50.0, 2.0),
        ScreenRect::new(800, 100, 2000, 1420)
    );
    // 解吸附/宿主退出恢复：内容矩形向上补回标题栏高度 → 完整独立窗口。
    assert_eq!(
        expand_content_to_window(ScreenRect::new(1100, 150, 1000, 710), 50.0, 1.0),
        ScreenRect::new(1100, 100, 1000, 760)
    );
    assert_eq!(
        expand_content_to_window(ScreenRect::new(264, 304, 292, 192), 50.0, 1.0),
        ScreenRect::new(264, 254, 292, 242)
    );
    // 2x：标题栏 50 逻辑 → 100 设备像素。
    assert_eq!(
        expand_content_to_window(ScreenRect::new(800, 100, 2000, 1420), 50.0, 2.0),
        ScreenRect::new(800, 0, 2000, 1520)
    );
}

#[test]
fn slot_geometry_in_guest_and_logical_coordinates() {
    let slot = SlotSpec::new("clock", ScreenRect::new(100, 200, 240, 160));
    // 1x：内缩 4px gutter。
    assert_eq!(slot_guest_rect(&slot, 1.0), ScreenRect::new(104, 204, 232, 152));
    // 2x：gutter 8 设备像素，尺寸为 240-16=224 × 160-16=144。
    assert_eq!(slot_guest_rect(&slot, 2.0), ScreenRect::new(108, 208, 224, 144));
    // 槽位转窗口本地逻辑坐标。
    assert_eq!(slot_rect_logical(&slot, 1.0), RectF::new(100.0, 200.0, 240.0, 160.0));
    assert_eq!(slot_rect_logical(&slot, 2.0), RectF::new(50.0, 100.0, 120.0, 80.0));
}

#[test]
fn host_seam_geometry_stays_in_host_drawable_bands() {
    let horizontal = Seam {
        id: "seam:root".into(),
        axis: Axis::Horizontal,
        x: 400.0,
        y: 0.0,
        length: 750.0,
        path: vec![],
    };
    let local = RectF::new(0.0, 0.0, 1400.0, 760.0);
    let (hit, line) = host_seam_geometry(&horizontal, 50.0, &local, 6.0, false);
    assert_eq!(hit, RectF::new(394.0, 50.0, 6.0, 710.0));
    assert_eq!(line, RectF::new(399.5, 50.0, 1.0, 710.0));
    // 客人在左侧（remote_is_first）：命中带落在宿主本地区域左缘内侧（标题栏下方）。
    let (hit, line) = host_seam_geometry(&horizontal, 50.0, &local, 6.0, true);
    assert_eq!(hit, RectF::new(400.0, 50.0, 6.0, 710.0));
    assert_eq!(line, RectF::new(400.5, 50.0, 1.0, 710.0));

    let vertical = Seam {
        id: "seam:root".into(),
        axis: Axis::Vertical,
        x: 0.0,
        y: 750.0,
        length: 1400.0,
        path: vec![],
    };
    // 客人在下方（remote_is_first=false）：命中带在宿主内容底边上方。
    let (hit, line) = host_seam_geometry(&vertical, 50.0, &local, 6.0, false);
    assert_eq!(hit, RectF::new(0.0, 744.0, 1400.0, 6.0));
    assert_eq!(line, RectF::new(0.0, 749.5, 1400.0, 1.0));
    // 客人在上方（remote_is_first=true）：命中带在宿主标题栏顶边下方。
    let (hit, line) = host_seam_geometry(&vertical, 50.0, &local, 6.0, true);
    assert_eq!(hit, RectF::new(0.0, 750.0, 1400.0, 6.0));
    assert_eq!(line, RectF::new(0.0, 750.5, 1400.0, 1.0));
}

#[test]
fn ghost_rect_converts_screen_pointer_into_window_local_coords() {
    let g = HostGesture {
        kind: GestureKind::Seam {
            path: vec![],
            axis: Axis::Horizontal,
            remote: Some("0xg".into()),
        },
        phase: GesturePhase::Detaching,
        started_at: Instant::now(),
        start_pointer: Some((280, 190)),
        last_pointer: (300, 200),
        grab_offset: (20.0, 10.0),
        pane_size: SizeI::new(200, 100),
        initial_remote_size: (0.0, 0.0),
    };
    // host 窗口屏幕原点 (100,50)，scale=2。
    let r = ghost_content_rect(&g, (100, 50), 2.0).expect("ghost rect");
    // 屏幕顶左 = (300-20, 200-10) = (280,190)；相对 host = (180,140)；
    // /2 → 窗口逻辑 (90,70)；尺寸 200×100 /2 = 100×50。
    assert_eq!(r, RectF::new(90.0, 70.0, 100.0, 50.0));

    // 非 Detaching 阶段不画幽灵。
    let mut armed = g.clone();
    armed.phase = GesturePhase::Armed;
    assert!(ghost_content_rect(&armed, (100, 50), 2.0).is_none());
}


#[test]
fn slot_edit_geometry_draw_move_resize_clamp() {
    let bounds = RectF::new(0.0, 50.0, 1000.0, 750.0);

    // 逻辑矩形 → 设备像素（1x / 2x）。
    assert_eq!(
        logical_rect_to_device(RectF::new(10.0, 60.0, 200.0, 100.0), 1.0),
        ScreenRect::new(10, 60, 200, 100)
    );
    assert_eq!(
        logical_rect_to_device(RectF::new(10.5, 60.0, 200.0, 100.0), 2.0),
        ScreenRect::new(21, 120, 400, 200)
    );

    // 拖拽绘制：任意方向归一化，并约束到内容区。
    assert_eq!(
        rect_from_drag((300.0, 200.0), (100.0, 100.0), bounds),
        RectF::new(100.0, 100.0, 200.0, 100.0)
    );
    assert_eq!(
        rect_from_drag((-50.0, 0.0), (1200.0, 900.0), bounds),
        RectF::new(0.0, 50.0, 1000.0, 750.0)
    );
    assert!(clamp_slot_rect(RectF::new(10.0, 60.0, 79.0, 100.0), bounds, MIN_SLOT_SIZE_LOGICAL).is_none());
    assert_eq!(
        clamp_slot_rect(RectF::new(10.0, 60.0, 200.0, 100.0), bounds, MIN_SLOT_SIZE_LOGICAL),
        Some(RectF::new(10.0, 60.0, 200.0, 100.0))
    );

    // 移动：保持尺寸，不允许越过边界或标题栏。
    let orig = RectF::new(100.0, 100.0, 200.0, 120.0);
    assert_eq!(
        clamp_move_rect(orig, 50.0, -20.0, bounds),
        RectF::new(150.0, 80.0, 200.0, 120.0)
    );
    assert_eq!(clamp_move_rect(orig, -500.0, -500.0, bounds), RectF::new(0.0, 50.0, 200.0, 120.0));
    assert_eq!(
        clamp_move_rect(orig, 5000.0, 5000.0, bounds),
        RectF::new(800.0, 680.0, 200.0, 120.0)
    );

    // 缩放：右/下拉伸、左/上拉伸，最小尺寸与边界钳制。
    let min = MIN_SLOT_SIZE_LOGICAL;
    assert_eq!(
        resize_slot_rect(orig, SlotResizeHandle::BottomRight, 100.0, 50.0, min, bounds),
        RectF::new(100.0, 100.0, 300.0, 170.0)
    );
    assert_eq!(
        resize_slot_rect(orig, SlotResizeHandle::TopLeft, 50.0, 30.0, min, bounds),
        RectF::new(150.0, 130.0, 150.0, 90.0)
    );
    // 左侧拖过右边界 → 宽度钳到最小 80。
    let clamped = resize_slot_rect(orig, SlotResizeHandle::Left, 500.0, 0.0, min, bounds);
    assert_eq!((clamped.x, clamped.width), (220.0, 80.0));
    // 右/下拖出边界 → 停在边界。
    let clamped2 = resize_slot_rect(orig, SlotResizeHandle::BottomRight, 5000.0, 5000.0, min, bounds);
    assert_eq!(clamped2, RectF::new(100.0, 100.0, 900.0, 700.0));
    // 上边拖到标题栏上方 → 钳到 bounds.y=50。
    let clamped3 = resize_slot_rect(orig, SlotResizeHandle::Top, 0.0, -500.0, min, bounds);
    assert_eq!(clamped3, RectF::new(100.0, 50.0, 200.0, 170.0));

    // 8 向手柄齐全（四边 + 四角）。
    assert_eq!(slot_edit_handles(200.0, 120.0).len(), 8);
}

#[test]
fn menu_buttons_and_anchor_per_region() {
    let mut remotes = HashMap::new();
    let mut r1 = meta("0xt1");
    r1.title = "终端".into();
    r1.menu = vec![dock::protocol::MenuItem::new("主题").action(1)];
    remotes.insert("0xt1".to_string(), RemoteRegion { meta: r1, size_logical: (400.0, 300.0) });
    let mut r2 = meta("0xt2");
    r2.title = "无菜单".into();
    remotes.insert("0xt2".to_string(), RemoteRegion { meta: r2, size_logical: (400.0, 300.0) });

    let specs = menu_button_specs(
        &[dock::protocol::MenuItem::new("窗口").action(9)],
        &remotes,
    );
    assert_eq!(specs.len(), 2);
    assert_eq!(specs[0].0, dock::controller::MenuTarget::Host);
    assert_eq!(specs[1].0, dock::controller::MenuTarget::Pane("0xt1".into()));

    // A 区域在窗口左半 (0..1000)，窗口总宽 1400（B 在右）。
    let a_rect = RectF::new(0.0, 0.0, 1000.0, 750.0);
    // A 尾随 3 窗口按钮 + 1 菜单按钮 = 200；菜单宽 162 → 面板左缘对齐菜单按钮左缘。
    let a_inset = region_menu_right_inset(1400.0, &a_rect, 200.0, 162.0);
    assert_eq!(a_inset, 438.0);
    assert_eq!(1400.0 - a_inset - 162.0, 800.0);

    // B 区域在窗口右半 (1000..1400)，顶部条只有 三+X = 100；菜单宽 162 时
    // 偏移钳制到 0，面板不超出窗口右缘。
    let b_rect = RectF::new(1000.0, 0.0, 400.0, 300.0);
    let b_inset = region_menu_right_inset(1400.0, &b_rect, 100.0, 162.0);
    assert_eq!(b_inset, 0.0);
    assert_eq!(1400.0 - b_inset - 162.0, 1238.0);
    assert!(approx(1238.0, 1400.0 - 162.0));

    // 宽窗口 + 宽菜单时正常对齐按钮左缘（不触发钳制）。
    let b_wide = region_menu_right_inset(1400.0, &b_rect, 100.0, 80.0);
    assert_eq!(b_wide, 20.0);
    assert_eq!(1400.0 - b_wide - 80.0, 1300.0);

    // 没有菜单的客人不产生按钮规格。
    let no_menu = menu_button_specs(&[], &HashMap::new());
    assert!(no_menu.is_empty());

    // 布局区域引用辅助（确保 UI 查找 remote pane 的路径一致）。
    let layout = dock::layout::LayoutNode::local()
        .insert_edge(DockEdge::Right, "0xt1")
        .compute(&dock::layout::PaneSizes::new((1000.0, 750.0)).with_remote("0xt1", (400.0, 300.0)));
    assert!(layout.pane(&PaneRef::Remote("0xt1".into())).is_some());
}
