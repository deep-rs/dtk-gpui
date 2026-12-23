//! T2 外扩拼接流程状态单测：候选命中 → 请求校验 → plan_dock（外扩区域/固定尺寸）
//! → 合并窗 bounds 锚定宿主 → 客人子窗落点（标题条下方）→ 嵌套/移除 → 槽位 → 拒绝。

use std::collections::HashMap;

use dock::controller::{
    combined_window_bounds, plan_dock, remote_child_rect_local,
};
use dock::layout::{Axis, LayoutNode, PaneRef, PaneSizes, RectF};
use dock::protocol::{
    DockEdge, DockEdges, MenuItem, PeerInfo, ScreenRect, SizeI, SlotSpec, WindowMeta,
};
use dock::target::{
    find_candidate, find_edge_candidate, find_slot_candidate, request_allowed, SnapConfig,
};
use dock::ui::{slot_guest_rect, slot_rect_logical};

fn peer() -> PeerInfo {
    PeerInfo { peer_id: "peer".into(), pid: 7, app_id: "flow-test".into() }
}

fn host_meta() -> WindowMeta {
    let mut m = WindowMeta::minimal("0xhost", peer(), ScreenRect::new(100, 100, 1000, 750));
    m.kind = "file-manager".into();
    m.title = "文件管理器".into();
    m.accept_kinds = vec!["terminal".into(), "widget".into()];
    m.min_size = SizeI::new(160, 120);
    m.slots = vec![
        SlotSpec::new("clock", ScreenRect::new(500, 100, 200, 120)).accept_kinds(["widget"]),
        SlotSpec::new("todo", ScreenRect::new(720, 100, 200, 120)),
    ];
    m.menu = vec![MenuItem::new("关于").action(1)];
    m
}

fn guest_meta(window: &str, bounds: ScreenRect, kind: &str) -> WindowMeta {
    let mut m = WindowMeta::minimal(window, peer(), bounds);
    m.kind = kind.into();
    m.title = "终端".into();
    m.min_size = SizeI::new(160, 120);
    m.menu = vec![MenuItem::new("主题").children(vec![
        MenuItem::new("浅色").action(10),
        MenuItem::new("深色").action(11),
    ])];
    m
}

const LOCAL_SIZE: (f32, f32) = (1000.0, 750.0);
const TITLEBAR_H: f32 = 50.0;

#[test]
fn four_edge_dock_flow_external_concat_anchor_and_detach() {
    let host = host_meta();
    let cfg = SnapConfig::default();
    let empty_slots = HashMap::new();

    // 源窗口位于宿主四边外侧 20px（阈值 60 内），避开槽位。
    let placements = [
        (DockEdge::Left, ScreenRect::new(100 - 20 - 400, 300, 400, 300)),
        (DockEdge::Right, ScreenRect::new(1100 + 20, 300, 400, 300)),
        (DockEdge::Top, ScreenRect::new(100, 100 - 20 - 300, 400, 300)),
        (DockEdge::Bottom, ScreenRect::new(100, 850 + 20, 400, 300)),
    ];

    for (edge, rect) in placements {
        let guest = guest_meta("0xguest", rect, "terminal");
        let cand = find_candidate(&guest, std::slice::from_ref(&host), &cfg)
            .unwrap_or_else(|| panic!("candidate missing for {edge:?}"));
        assert_eq!(
            cand,
            dock::target::Candidate::Edge { target: "0xhost".into(), edge }
        );
        assert!(request_allowed(&guest, &host, Some(edge), None).is_ok());

        // 客人内容区 = 完整窗口 400×300 去掉 50px 标题栏 = 400×250。
        let sizes = PaneSizes::new(LOCAL_SIZE)
            .with_titlebar(TITLEBAR_H)
            .with_remote("0xguest", (400.0, 250.0));
        let plan = plan_dock(
            &LayoutNode::local(),
            &host,
            &guest,
            Some(edge),
            None,
            &sizes,
            TITLEBAR_H,
            1.0,
            &empty_slots,
        )
        .unwrap_or_else(|e| panic!("plan failed for {edge:?}: {e}"));
        assert!(plan.slot_id.is_none());
        assert_eq!(plan.region_size_logical, (400.0, 250.0));

        // 区域树：A（local 完整窗口）保持 1000×750，B 内容区保持 400×250。
        let result = plan.layout.compute(&sizes);
        let local = result.pane(&PaneRef::Local).expect("local pane").rect;
        assert_eq!((local.width, local.height), LOCAL_SIZE);
        let region = result
            .pane(&PaneRef::Remote("0xguest".into()))
            .expect("remote pane")
            .rect;
        assert_eq!(region, plan.region_rect_logical);
        assert_eq!((region.width, region.height), (400.0, 250.0));

        // 内容-only 拼接：横向与 A 内容顶边对齐（y=50）；纵向紧贴 A 完整窗口上下。
        let expect_region = match edge {
            DockEdge::Left => RectF::new(0.0, 50.0, 400.0, 250.0),
            DockEdge::Right => RectF::new(1000.0, 50.0, 400.0, 250.0),
            DockEdge::Top => RectF::new(0.0, 0.0, 400.0, 250.0),
            DockEdge::Bottom => RectF::new(0.0, 750.0, 400.0, 250.0),
        };
        assert_eq!(region, expect_region, "region mismatch for {edge:?}");
        let expect_total = match edge {
            DockEdge::Left | DockEdge::Right => (1400.0, 750.0),
            DockEdge::Top | DockEdge::Bottom => (1000.0, 1000.0),
        };
        assert_eq!(result.size, expect_total);

        // 客人 X 子窗直接覆盖客人内容区域（无顶部控制条）。
        let expect_child = match edge {
            DockEdge::Left => ScreenRect::new(0, 50, 400, 250),
            DockEdge::Right => ScreenRect::new(1000, 50, 400, 250),
            DockEdge::Top => ScreenRect::new(0, 0, 400, 250),
            DockEdge::Bottom => ScreenRect::new(0, 750, 400, 250),
        };
        assert_eq!(plan.child_rect_local_device, expect_child);
        assert_eq!(
            plan.child_rect_local_device,
            remote_child_rect_local(&region, TITLEBAR_H, 1.0)
        );

        // 合并窗外框锚定 A：A 的屏幕原点 (100,100) 和逻辑尺寸不变。
        let combined = combined_window_bounds((100, 100), &local, result.size, 1.0);
        let expect_combined = match edge {
            DockEdge::Left => ScreenRect::new(100 - 400, 100, 1400, 750),
            DockEdge::Right => ScreenRect::new(100, 100, 1400, 750),
            DockEdge::Top => ScreenRect::new(100, 100 - 250, 1000, 1000),
            DockEdge::Bottom => ScreenRect::new(100, 100, 1000, 1000),
        };
        assert_eq!(combined, expect_combined, "combined bounds mismatch for {edge:?}");
        // A 区域在合并窗内的屏幕矩形仍然等于原宿主 bounds。
        assert_eq!(
            ScreenRect::new(
                combined.x + (local.x as f64) as i32,
                combined.y + (local.y as f64) as i32,
                local.width as i32,
                local.height as i32,
            ),
            host.bounds
        );

        // 解吸附屏幕矩形 = 内容区域向上补回 50px 标题栏 = B 完整窗口 400×300。
        let detach_rect = dock::controller::expand_content_to_window(
            ScreenRect::new(
                combined.x + region.x as i32,
                combined.y + region.y as i32,
                region.width as i32,
                region.height as i32,
            ),
            TITLEBAR_H,
            1.0,
        );
        assert_eq!(
            detach_rect,
            match edge {
                DockEdge::Left => ScreenRect::new(-300, 100, 400, 300),
                DockEdge::Right => ScreenRect::new(1100, 100, 400, 300),
                DockEdge::Top => ScreenRect::new(100, -200, 400, 300),
                DockEdge::Bottom => ScreenRect::new(100, 800, 400, 300),
            }
        );

        // 缝路径 [] 直接挂客人；移除后回到 Local。
        assert_eq!(
            plan.layout.direct_remote_at_path(&[]).as_deref(),
            Some("0xguest")
        );
        let removed = plan
            .layout
            .remove_pane(&PaneRef::Remote("0xguest".into()))
            .unwrap()
            .unwrap();
        assert!(removed.is_single_local(), "detach collapses to local for {edge:?}");
    }
}

#[test]
fn nested_second_pane_seams_remove_and_anchor() {
    let host = host_meta();
    let empty = HashMap::new();
    let g1 = guest_meta("0xg1", ScreenRect::new(1120, 300, 400, 300), "terminal");
    let sizes1 = PaneSizes::new(LOCAL_SIZE)
        .with_titlebar(TITLEBAR_H)
        .with_remote("0xg1", (400.0, 250.0));
    let plan1 = plan_dock(
        &LayoutNode::local(),
        &host,
        &g1,
        Some(DockEdge::Right),
        None,
        &sizes1,
        TITLEBAR_H,
        1.0,
        &empty,
    )
    .unwrap();
    assert_eq!(plan1.region_rect_logical, RectF::new(1000.0, 50.0, 400.0, 250.0));

    let g2 = guest_meta("0xg2", ScreenRect::new(300, 880, 400, 200), "terminal");
    let sizes2 = sizes1.with_remote("0xg2", (400.0, 150.0));
    let plan2 = plan_dock(
        &plan1.layout,
        &host,
        &g2,
        Some(DockEdge::Bottom),
        None,
        &sizes2,
        TITLEBAR_H,
        1.0,
        &empty,
    )
    .unwrap();
    let result = plan2.layout.compute(&sizes2);
    assert_eq!(result.panes.len(), 3, "local + 2 remotes");
    assert_eq!(result.seams.len(), 2);
    // 根缝（path=[]，Vertical split 的 Bottom 插入）直接挂 g2；旧缝 path=[0] 挂 g1。
    let root_seam = result.seam(&[]).expect("root seam");
    assert_eq!(root_seam.axis, Axis::Vertical);
    assert_eq!(root_seam.y, 750.0);
    assert_eq!(root_seam.length, 1400.0);
    assert_eq!(
        plan2.layout.direct_remote_at_path(&[]).as_deref(),
        Some("0xg2")
    );
    let inner = result.seam(&[0]).expect("inner seam");
    assert_eq!(inner.axis, Axis::Horizontal);
    assert_eq!(inner.x, 1000.0);
    assert_eq!(inner.length, 750.0);
    assert_eq!(
        plan2.layout.direct_remote_at_path(&[0]).as_deref(),
        Some("0xg1")
    );

    // g2 拼在旧树下方（外部外扩），旧树 A 与 g1 位置不变。
    assert_eq!(result.size, (1400.0, 900.0));
    assert_eq!(plan2.region_rect_logical, RectF::new(0.0, 750.0, 400.0, 150.0));
    assert_eq!(plan2.child_rect_local_device, ScreenRect::new(0, 750, 400, 150));
    assert_eq!(
        result.pane(&PaneRef::Local).unwrap().rect,
        RectF::new(0.0, 0.0, 1000.0, 750.0)
    );
    assert_eq!(
        result.pane(&PaneRef::Remote("0xg1".into())).unwrap().rect,
        RectF::new(1000.0, 50.0, 400.0, 250.0)
    );
    let local = result.pane(&PaneRef::Local).unwrap().rect;
    assert_eq!(
        combined_window_bounds((100, 100), &local, result.size, 1.0),
        ScreenRect::new(100, 100, 1400, 900)
    );

    // 逐个摘出 g2、g1 → 回到 Local。
    let mut tree = plan2.layout;
    tree = tree
        .remove_pane(&PaneRef::Remote("0xg2".into()))
        .unwrap()
        .unwrap();
    assert_eq!(tree.remote_panes(), vec!["0xg1".to_string()]);
    tree = tree
        .remove_pane(&PaneRef::Remote("0xg1".into()))
        .unwrap()
        .unwrap();
    assert!(tree.is_single_local());
}

#[test]
fn slot_dock_flow_priority_occupancy_and_guest_rect() {
    let host = host_meta();
    let cfg = SnapConfig::default();
    let mut slots = HashMap::new();
    let sizes = PaneSizes::new(LOCAL_SIZE);

    // 源窗口 kind=widget 与 clock 槽位相交（distance 0），优先于边吸附。
    let widget = guest_meta("0xw", ScreenRect::new(520, 140, 160, 100), "widget");
    let (_, cand) = find_slot_candidate(&widget, &host, &cfg).unwrap();
    assert_eq!(
        cand,
        dock::target::Candidate::Slot { target: "0xhost".into(), slot: "clock".into() }
    );
    let plan = plan_dock(
        &LayoutNode::local(),
        &host,
        &widget,
        None,
        Some("clock"),
        &sizes,
        TITLEBAR_H,
        1.0,
        &slots,
    )
    .expect("slot plan");
    assert_eq!(plan.slot_id.as_deref(), Some("clock"));
    assert!(plan.layout.is_single_local(), "slot dock does not change split tree");
    let clock = &host.slots[0];
    assert_eq!(plan.child_rect_local_device, slot_guest_rect(clock, 1.0));
    assert_eq!(plan.child_rect_local_device, ScreenRect::new(504, 104, 192, 112));
    assert_eq!(plan.region_rect_logical, slot_rect_logical(clock, 1.0));
    assert_eq!(plan.region_rect_logical, RectF::new(500.0, 100.0, 200.0, 120.0));

    // 占用后同一槽位拒绝；换别的窗口也拒绝。
    slots.insert("clock".to_string(), "0xw".to_string());
    let widget2 = guest_meta("0xw2", ScreenRect::new(520, 140, 160, 100), "widget");
    let err = plan_dock(
        &LayoutNode::local(),
        &host,
        &widget2,
        None,
        Some("clock"),
        &sizes,
        TITLEBAR_H,
        1.0,
        &slots,
    )
    .unwrap_err();
    assert!(err.contains("slot occupied"), "err={err}");

    // 接受空 kinds 的 todo 槽位仍可用。
    let plan_todo = plan_dock(
        &LayoutNode::local(),
        &host,
        &widget2,
        None,
        Some("todo"),
        &sizes,
        TITLEBAR_H,
        1.0,
        &slots,
    )
    .expect("todo slot");
    assert_eq!(plan_todo.slot_id.as_deref(), Some("todo"));

    // app kind 不能进只收 widget 的 clock 槽位。
    let app = guest_meta("0xa", ScreenRect::new(520, 140, 160, 100), "app");
    let err = plan_dock(
        &LayoutNode::local(),
        &host,
        &app,
        None,
        Some("clock"),
        &sizes,
        TITLEBAR_H,
        1.0,
        &HashMap::new(),
    )
    .unwrap_err();
    assert!(err.contains("not accepted"), "err={err}");

    // 未知槽位 / 非法的 edge+slot 组合。
    let err = plan_dock(
        &LayoutNode::local(),
        &host,
        &widget2,
        None,
        Some("nope"),
        &sizes,
        TITLEBAR_H,
        1.0,
        &HashMap::new(),
    )
    .unwrap_err();
    assert!(err.contains("unknown slot"), "err={err}");
    let err = plan_dock(
        &LayoutNode::local(),
        &host,
        &widget2,
        Some(DockEdge::Left),
        Some("todo"),
        &sizes,
        TITLEBAR_H,
        1.0,
        &HashMap::new(),
    )
    .unwrap_err();
    assert!(err.contains("exactly one"), "err={err}");
}

#[test]
fn flow_rejections_policy_self_and_embedded() {
    let host = host_meta();
    let cfg = SnapConfig::default();
    let empty = HashMap::new();
    let sizes = PaneSizes::new(LOCAL_SIZE);

    // 不允许的边 / 不接受的 kind。
    let mut only_left = host.clone();
    only_left.host_edges = DockEdges::LEFT.bits();
    let guest = guest_meta("0xg", ScreenRect::new(1120, 300, 400, 300), "terminal");
    let err = plan_dock(
        &LayoutNode::local(),
        &only_left,
        &guest,
        Some(DockEdge::Right),
        None,
        &sizes,
        TITLEBAR_H,
        1.0,
        &empty,
    )
    .unwrap_err();
    assert!(err.contains("edge not accepted"), "err={err}");

    let app = guest_meta("0xa", ScreenRect::new(1120, 300, 400, 300), "app");
    let err = plan_dock(
        &LayoutNode::local(),
        &host,
        &app,
        Some(DockEdge::Right),
        None,
        &sizes,
        TITLEBAR_H,
        1.0,
        &empty,
    )
    .unwrap_err();
    assert!(err.contains("kind not accepted"), "err={err}");

    // 自吸附。
    let self_guest = guest_meta("0xhost", ScreenRect::new(1120, 300, 400, 300), "terminal");
    let err = plan_dock(
        &LayoutNode::local(),
        &host,
        &self_guest,
        Some(DockEdge::Right),
        None,
        &sizes,
        TITLEBAR_H,
        1.0,
        &empty,
    )
    .unwrap_err();
    assert!(err.contains("self dock"), "err={err}");

    // 已被嵌入的源窗口不再产生候选。
    let mut embedded = guest_meta("0xg", ScreenRect::new(1120, 300, 400, 300), "terminal");
    embedded.embedded_into = Some("0xhost".into());
    assert!(find_edge_candidate(&embedded, std::slice::from_ref(&host), &cfg).is_none());
    assert!(find_candidate(&embedded, std::slice::from_ref(&host), &cfg).is_none());

    // 缺 edge/slot。
    let err = plan_dock(
        &LayoutNode::local(),
        &host,
        &guest,
        None,
        None,
        &sizes,
        TITLEBAR_H,
        1.0,
        &empty,
    )
    .unwrap_err();
    assert!(err.contains("exactly one"), "err={err}");
}
