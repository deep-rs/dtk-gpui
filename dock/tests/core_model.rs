//! T1 抽象核心单测：协议（含 CloseRequest）、固定尺寸外扩区域树、命中/策略/槽位、
//! 菜单模型与锚点。

use dock::layout::{Axis, LayoutNode, PaneRef, PaneSizes, RectF};
use dock::menu::{menu_button_left_inset, menu_panel_right_inset, to_titlebar_items};
use dock::protocol::{
    DockEdge, DockEdges, Envelope, MenuItem, Message, PeerInfo, ScreenRect, SizeI, SlotSpec,
    WindowMeta, PROTOCOL_VERSION,
};
use dock::target::{
    accepts_kind, effective_snap_distance, find_any_slot_candidate, find_candidate,
    find_candidate_at, find_edge_candidate, find_slot_candidate, request_allowed,
    slot_screen_rect, Candidate, SnapConfig,
};

fn peer(id: &str) -> PeerInfo {
    PeerInfo { peer_id: id.into(), pid: 100 + id.len() as u32, app_id: "test-app".into() }
}

fn meta(window: &str, bounds: ScreenRect) -> WindowMeta {
    WindowMeta::minimal(window, peer("p1"), bounds)
}

// ---------------------------------------------------------------------------
// protocol
// ---------------------------------------------------------------------------

#[test]
fn protocol_envelope_roundtrips_all_core_messages() {
    let from = peer("peer-a");
    let wmeta = WindowMeta {
        title: "终端".into(),
        kind: "terminal".into(),
        menu: vec![
            MenuItem::new("主题").children(vec![
                MenuItem::new("深色").action(1).checked(true),
                MenuItem::new("浅色").action(2),
            ]),
            MenuItem::new("关于").action(3).separator_before(),
        ],
        slots: vec![SlotSpec::new("clock", ScreenRect::new(0, 0, 200, 80))
            .accept_kinds(["widget"])],
        ..meta("0xabc", ScreenRect::new(10, 20, 300, 400))
    };

    let messages = vec![
        Message::Hello {
            proto: PROTOCOL_VERSION,
            peer: from.clone(),
            windows: vec![wmeta.clone()],
        },
        Message::WindowUpsert { meta: wmeta.clone() },
        Message::WindowGeometry {
            window: "0xabc".into(),
            bounds: ScreenRect::new(11, 22, 333, 444),
            scale: 1.5,
            embedded_into: Some("0xdef".into()),
        },
        Message::WindowClosed { window: "0xabc".into() },
        Message::Preview {
            source: "0xabc".into(),
            target: "0xdef".into(),
            edge: Some(DockEdge::Bottom),
            source_size: SizeI::new(400, 300),
            slot: None,
        },
        Message::PreviewClear { source: "0xabc".into(), target: "0xdef".into() },
        Message::DockRequest {
            source: "0xabc".into(),
            target: "0xdef".into(),
            edge: None,
            slot: Some("clock".into()),
            meta: wmeta.clone(),
        },
        Message::DockAccept {
            source: "0xabc".into(),
            target: "0xdef".into(),
            edge: Some(DockEdge::Left),
            slot: None,
            layout_rect: ScreenRect::new(0, 50, 300, 400),
        },
        Message::DockReject {
            source: "0xabc".into(),
            target: "0xdef".into(),
            reason: "insufficient space".into(),
        },
        Message::DockCommitted {
            source: "0xabc".into(),
            target: "0xdef".into(),
            layout_rect: ScreenRect::new(0, 50, 300, 400),
        },
        Message::PaneConfigure {
            source: "0xabc".into(),
            layout_rect: ScreenRect::new(0, 50, 300, 400),
        },
        Message::DetachRequest {
            source: "0xabc".into(),
            screen_rect: ScreenRect::new(500, 200, 400, 300),
        },
        Message::Detached {
            source: "0xabc".into(),
            host: "0xdef".into(),
            screen_rect: ScreenRect::new(500, 200, 400, 300),
        },
        Message::MenuAction { target: "0xabc".into(), action: 21 },
        Message::CloseRequest { target: "0xabc".into() },
        Message::SlotEditRequest { target: "0xabc".into() },
        Message::ThemeSync { target: "0xabc".into(), theme: "dark".into() },
        Message::HostClosing { host: "0xdef".into() },
        Message::Bye { peer: from.clone() },
    ];

    for msg in messages {
        let env = Envelope::new(from.clone(), msg);
        let line = env.to_line().expect("serialize");
        assert!(!line.contains('\n'));
        let back = Envelope::from_line(&line).expect("deserialize");
        assert_eq!(back, env);
    }
}

#[test]
fn protocol_message_tag_is_stable_and_unknown_fields_default() {
    let json = r#"{"type":"window_upsert","meta":{"window":"0x1","owner":{"peer_id":"p","pid":1,"app_id":"a"},"bounds":{"x":0,"y":0,"width":10,"height":20},"scale":1.0}}"#;
    let msg: Message = serde_json::from_str(json).expect("parse");
    match msg {
        Message::WindowUpsert { meta } => {
            assert_eq!(meta.window, "0x1");
            assert_eq!(meta.host_edges, DockEdges::ALL.bits());
            assert_eq!(meta.min_size, SizeI::new(160, 120));
            assert!(meta.snap_distance.is_none());
            assert!(meta.menu.is_empty());
            assert!(meta.embedded_into.is_none());
        }
        other => panic!("unexpected {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// layout（固定尺寸外扩区域树）
// ---------------------------------------------------------------------------

fn sizes_local_guest() -> PaneSizes {
    PaneSizes::new((1000.0, 760.0)).with_remote("0xguest", (400.0, 300.0))
}

#[test]
fn layout_inserts_all_four_edges_outside_with_fixed_sizes() {
    let root = LayoutNode::local();
    let sizes = sizes_local_guest();

    for edge in DockEdge::ALL {
        let tree = root.insert_edge(edge, "0xguest");
        let result = tree.compute(&sizes);
        let local = result.pane(&PaneRef::Local).expect("local");
        let remote = result.pane(&PaneRef::Remote("0xguest".into())).expect("remote");
        // 区域保持各自固定尺寸，绝不压缩。
        assert_eq!((local.rect.width, local.rect.height), (1000.0, 760.0));
        assert_eq!((remote.rect.width, remote.rect.height), (400.0, 300.0));
        let seam = result.seam(&[]).expect("root seam");
        match edge {
            DockEdge::Left => {
                assert_eq!(result.size, (1400.0, 760.0));
                assert_eq!(remote.rect.x, 0.0);
                assert_eq!(local.rect.x, 400.0);
                assert_eq!(seam.axis, Axis::Horizontal);
                assert_eq!(seam.x, 400.0);
                assert_eq!(seam.length, 760.0);
                assert_eq!(tree.direct_remote_side_at_path(&[]), Some(("0xguest".into(), true)));
            }
            DockEdge::Right => {
                assert_eq!(result.size, (1400.0, 760.0));
                assert_eq!(local.rect.x, 0.0);
                assert_eq!(remote.rect.x, 1000.0);
                assert_eq!(seam.x, 1000.0);
                assert_eq!(tree.direct_remote_side_at_path(&[]), Some(("0xguest".into(), false)));
            }
            DockEdge::Top => {
                assert_eq!(result.size, (1000.0, 1060.0));
                assert_eq!(remote.rect.y, 0.0);
                assert_eq!(local.rect.y, 300.0);
                assert_eq!(seam.axis, Axis::Vertical);
                assert_eq!(seam.y, 300.0);
                assert_eq!(seam.length, 1000.0);
                assert_eq!(tree.direct_remote_side_at_path(&[]), Some(("0xguest".into(), true)));
            }
            DockEdge::Bottom => {
                assert_eq!(result.size, (1000.0, 1060.0));
                assert_eq!(local.rect.y, 0.0);
                assert_eq!(remote.rect.y, 760.0);
                assert_eq!(seam.y, 760.0);
                assert_eq!(tree.direct_remote_side_at_path(&[]), Some(("0xguest".into(), false)));
            }
        }
    }
}

#[test]
fn layout_nested_insert_remove_and_seams() {
    let sizes = PaneSizes::new((1000.0, 760.0))
        .with_remote("0xg1", (400.0, 300.0))
        .with_remote("0xg2", (500.0, 200.0));
    let tree = LayoutNode::local()
        .insert_edge(DockEdge::Right, "0xg1")
        .insert_edge(DockEdge::Bottom, "0xg2");
    let result = tree.compute(&sizes);
    // 根：Vertical，first=旧树(1400x760)，second=g2(500x200) → 宽取 max=1400，高 960。
    assert_eq!(result.size, (1400.0, 960.0));
    assert_eq!(result.panes.len(), 3);
    assert_eq!(result.seams.len(), 2);
    let g2 = result.pane(&PaneRef::Remote("0xg2".into())).unwrap();
    assert_eq!((g2.rect.x, g2.rect.y), (0.0, 760.0));
    assert_eq!((g2.rect.width, g2.rect.height), (500.0, 200.0));
    let root_seam = result.seam(&[]).expect("root seam");
    assert_eq!(root_seam.axis, Axis::Vertical);
    assert_eq!(root_seam.y, 760.0);
    assert_eq!(root_seam.length, 1400.0);
    let inner = result.seam(&[0]).expect("inner seam");
    assert_eq!(inner.axis, Axis::Horizontal);
    assert_eq!(inner.x, 1000.0);
    assert_eq!(inner.length, 760.0);
    assert_eq!(inner.id, "seam:0");

    assert_eq!(tree.direct_remote_side_at_path(&[]), Some(("0xg2".into(), false)));
    assert_eq!(tree.direct_remote_side_at_path(&[0]), Some(("0xg1".into(), false)));

    // 移除 g2 → 折叠回只含 local+g1；再移除 g1 → 只剩 local。
    let removed = tree
        .remove_pane(&PaneRef::Remote("0xg2".into()))
        .unwrap()
        .unwrap();
    assert_eq!(removed.remote_panes(), vec!["0xg1".to_string()]);
    let single = removed
        .remove_pane(&PaneRef::Remote("0xg1".into()))
        .unwrap()
        .unwrap();
    assert!(single.is_single_local());
    assert!(tree.remove_pane(&PaneRef::Remote("0xmissing".into())).is_err());
}

#[test]
fn layout_unequal_cross_axis_aligns_top_left_and_uses_union() {
    let sizes = PaneSizes::new((1000.0, 760.0))
        .with_remote("0xsmall", (300.0, 200.0))
        .with_remote("0xtall", (200.0, 900.0));
    let right = LayoutNode::local()
        .insert_edge(DockEdge::Right, "0xsmall")
        .compute(&sizes);
    assert_eq!(right.size, (1300.0, 760.0));
    assert_eq!(
        right.pane(&PaneRef::Remote("0xsmall".into())).unwrap().rect.y,
        0.0
    );
    let bottom = LayoutNode::local()
        .insert_edge(DockEdge::Bottom, "0xtall")
        .compute(&sizes);
    assert_eq!(bottom.size, (1000.0, 1660.0));
    assert_eq!(
        bottom.pane(&PaneRef::Remote("0xtall".into())).unwrap().rect.x,
        0.0
    );
}

#[test]
fn layout_content_only_aligns_horizontal_content_and_stacks_vertical() {
    let sizes = PaneSizes::new((1000.0, 760.0))
        .with_titlebar(50.0)
        .with_remote("0xg", (400.0, 250.0));
    // 右：客人内容区对齐宿主内容顶边 y=50；总高保持 760（A 标题栏横向扩展）。
    let right = LayoutNode::local()
        .insert_edge(DockEdge::Right, "0xg")
        .compute(&sizes);
    assert_eq!(right.size, (1400.0, 760.0));
    assert_eq!(
        right.pane(&PaneRef::Remote("0xg".into())).unwrap().rect,
        RectF::new(1000.0, 50.0, 400.0, 250.0)
    );
    assert_eq!(
        right.pane(&PaneRef::Local).unwrap().rect,
        RectF::new(0.0, 0.0, 1000.0, 760.0)
    );
    // 左：客人内容区在左，宿主标题栏仍占顶边 50（客人内容从 y=50 开始）。
    let left = LayoutNode::local()
        .insert_edge(DockEdge::Left, "0xg")
        .compute(&sizes);
    assert_eq!(left.size, (1400.0, 760.0));
    assert_eq!(
        left.pane(&PaneRef::Remote("0xg".into())).unwrap().rect,
        RectF::new(0.0, 50.0, 400.0, 250.0)
    );
    assert_eq!(
        left.pane(&PaneRef::Local).unwrap().rect,
        RectF::new(400.0, 0.0, 1000.0, 760.0)
    );
    // 下：客人内容区紧贴宿主完整窗口下方（无额外标题条占位）。
    let bottom = LayoutNode::local()
        .insert_edge(DockEdge::Bottom, "0xg")
        .compute(&sizes);
    assert_eq!(bottom.size, (1000.0, 1010.0));
    assert_eq!(
        bottom.pane(&PaneRef::Remote("0xg".into())).unwrap().rect,
        RectF::new(0.0, 760.0, 400.0, 250.0)
    );
    // 上：客人内容区在顶，宿主完整窗口（含标题栏）在下方。
    let top = LayoutNode::local()
        .insert_edge(DockEdge::Top, "0xg")
        .compute(&sizes);
    assert_eq!(top.size, (1000.0, 1010.0));
    assert_eq!(
        top.pane(&PaneRef::Remote("0xg".into())).unwrap().rect,
        RectF::new(0.0, 0.0, 400.0, 250.0)
    );
    assert_eq!(
        top.pane(&PaneRef::Local).unwrap().rect,
        RectF::new(0.0, 250.0, 1000.0, 760.0)
    );
}

// ---------------------------------------------------------------------------
// target / hit-test / policy
// ---------------------------------------------------------------------------

#[test]
fn edge_candidate_threshold_all_four_edges_and_scale() {
    let cfg = SnapConfig::default();
    let host = meta("0xhost", ScreenRect::new(0, 0, 1000, 800));

    let cases = [
        (ScreenRect::new(-410, 100, 400, 300), DockEdge::Left),
        (ScreenRect::new(1010, 100, 400, 300), DockEdge::Right),
        (ScreenRect::new(100, -310, 300, 300), DockEdge::Top),
        (ScreenRect::new(100, 810, 300, 300), DockEdge::Bottom),
    ];
    for (rect, expect) in cases {
        let src = meta("0xsrc", rect);
        let cand = find_edge_candidate(&src, &[host.clone()], &cfg).expect("candidate");
        assert_eq!(cand, Candidate::Edge { target: "0xhost".into(), edge: expect });
    }

    let inside = meta("0xsrc", ScreenRect::new(1010, 100, 400, 300));
    assert_eq!(
        find_edge_candidate(&inside, &[host.clone()], &cfg),
        Some(Candidate::Edge { target: "0xhost".into(), edge: DockEdge::Right })
    );
    let outside = meta("0xsrc", ScreenRect::new(1031, 100, 400, 300));
    assert_eq!(find_edge_candidate(&outside, &[host.clone()], &cfg), None);
    let overlapping = meta("0xsrc", ScreenRect::new(990, 100, 400, 300));
    assert_eq!(find_edge_candidate(&overlapping, &[host.clone()], &cfg), None);
    let miss_overlap = meta("0xsrc", ScreenRect::new(1010, 900, 400, 300));
    assert_eq!(find_edge_candidate(&miss_overlap, &[host.clone()], &cfg), None);

    let mut src2 = meta("0xsrc", ScreenRect::new(1060, 100, 400, 300));
    src2.scale = 2.0;
    assert!(find_edge_candidate(&src2, &[host.clone()], &cfg).is_some());
    src2.bounds.x = 1061;
    assert!(find_edge_candidate(&src2, &[host], &cfg).is_none());
}

#[test]
fn edge_candidate_respects_policy_embedded_and_nearest() {
    let cfg = SnapConfig::default();
    let src = WindowMeta {
        kind: "app".into(),
        ..meta("0xsrc", ScreenRect::new(1010, 100, 400, 300))
    };

    let mut disabled_edges = meta("0xhost", ScreenRect::new(0, 0, 1000, 800));
    disabled_edges.host_edges = DockEdges::LEFT.bits();
    assert_eq!(find_edge_candidate(&src, &[disabled_edges], &cfg), None);

    let mut only_widget = meta("0xhost", ScreenRect::new(0, 0, 1000, 800));
    only_widget.accept_kinds = vec!["widget".into()];
    assert_eq!(find_edge_candidate(&src, &[only_widget.clone()], &cfg), None);
    let widget_src = WindowMeta {
        kind: "widget".into(),
        ..meta("0xw", ScreenRect::new(1010, 100, 400, 300))
    };
    assert!(find_edge_candidate(&widget_src, &[only_widget], &cfg).is_some());

    let mut embedded_target = meta("0xhost", ScreenRect::new(0, 0, 1000, 800));
    embedded_target.embedded_into = Some("0xother".into());
    assert_eq!(find_edge_candidate(&src, &[embedded_target], &cfg), None);

    let near = meta("0xnear", ScreenRect::new(1420, 0, 500, 800));
    let far = meta("0xfar", ScreenRect::new(0, 0, 1000, 800));
    let src_between = meta("0xsrc", ScreenRect::new(1015, 100, 400, 300));
    let cand = find_edge_candidate(&src_between, &[far, near], &cfg).unwrap();
    assert_eq!(cand, Candidate::Edge { target: "0xnear".into(), edge: DockEdge::Left });

    let mut embedded_src = src;
    embedded_src.embedded_into = Some("0xhost".into());
    let host = meta("0xhost", ScreenRect::new(0, 0, 1000, 800));
    assert_eq!(find_candidate(&embedded_src, &[host], &cfg), None);
}

#[test]
fn slots_take_priority_over_edges_and_filter_kinds() {
    let cfg = SnapConfig::default();
    let mut host = meta("0xdesktop", ScreenRect::new(0, 0, 1000, 800));
    host.slots = vec![
        SlotSpec::new("clock", ScreenRect::new(500, 100, 200, 120)).accept_kinds(["widget"]),
        SlotSpec::new("todo", ScreenRect::new(720, 100, 200, 120)),
    ];
    let widget = WindowMeta {
        kind: "widget".into(),
        ..meta("0xw", ScreenRect::new(320, 120, 160, 100))
    };
    assert_eq!(
        find_slot_candidate(&widget, &host, &cfg).map(|(_, c)| c),
        Some(Candidate::Slot { target: "0xdesktop".into(), slot: "clock".into() })
    );
    assert_eq!(
        find_any_slot_candidate(&widget, &[host.clone()], &cfg),
        Some(Candidate::Slot { target: "0xdesktop".into(), slot: "clock".into() })
    );
    let mut edge_widget = WindowMeta {
        kind: "widget".into(),
        ..meta("0xw2", ScreenRect::new(1010, 500, 200, 150))
    };
    assert_eq!(
        find_candidate(&edge_widget, &[host.clone()], &cfg),
        Some(Candidate::Edge { target: "0xdesktop".into(), edge: DockEdge::Right })
    );
    edge_widget.kind = "app".into();
    let app_near_clock = WindowMeta {
        kind: "app".into(),
        ..meta("0xa", ScreenRect::new(560, 120, 160, 100))
    };
    assert_eq!(
        find_slot_candidate(&app_near_clock, &host, &cfg).map(|(_, c)| c),
        Some(Candidate::Slot { target: "0xdesktop".into(), slot: "todo".into() })
    );
    let slot = &host.slots[0];
    assert_eq!(slot_screen_rect(&host.bounds, slot), ScreenRect::new(500, 100, 200, 120));
    assert!(request_allowed(&widget, &host, None, Some("clock")).is_ok());
    assert!(request_allowed(&app_near_clock, &host, None, Some("clock")).is_err());
    assert!(request_allowed(&widget, &host, Some(DockEdge::Left), None).is_ok());
    assert!(request_allowed(&widget, &host, None, None).is_err());
    assert!(accepts_kind(&[], "anything"));
    assert!(accepts_kind(&["widget".into()], "widget"));
    assert!(!accepts_kind(&["widget".into()], "app"));
}


#[test]
fn snap_distance_is_configurable_per_window() {
    let cfg = SnapConfig::default();
    assert_eq!(cfg.distance, 30.0);
    assert_eq!(cfg.edit_hold_ms, 3000);

    let host = meta("0xhost", ScreenRect::new(0, 0, 1000, 800));
    // 间隙 80px：默认 30 不命中。
    let src = meta("0xsrc", ScreenRect::new(1080, 100, 400, 300));
    assert_eq!(find_edge_candidate(&src, std::slice::from_ref(&host), &cfg), None);
    assert_eq!(effective_snap_distance(&src, &host, &cfg), 30.0);

    // 拖拽源应用自定义 100px → 命中。
    let mut src_custom = src.clone();
    src_custom.snap_distance = Some(100.0);
    assert_eq!(
        find_edge_candidate(&src_custom, std::slice::from_ref(&host), &cfg),
        Some(Candidate::Edge { target: "0xhost".into(), edge: DockEdge::Right })
    );
    assert_eq!(effective_snap_distance(&src_custom, &host, &cfg), 100.0);

    // 源未配置时宿主窗口配置生效。
    let mut host_custom = host.clone();
    host_custom.snap_distance = Some(100.0);
    assert_eq!(
        find_edge_candidate(&src, std::slice::from_ref(&host_custom), &cfg),
        Some(Candidate::Edge { target: "0xhost".into(), edge: DockEdge::Right })
    );
    // 源配置优先于宿主配置（20 < 80 → 不命中）。
    let mut src_small = src.clone();
    src_small.snap_distance = Some(20.0);
    assert_eq!(find_edge_candidate(&src_small, std::slice::from_ref(&host_custom), &cfg), None);

    // 槽位命中同样遵循窗口自定义距离。
    let mut slot_host = host.clone();
    slot_host.slots = vec![SlotSpec::new("clock", ScreenRect::new(500, 100, 200, 120))];
    let widget = WindowMeta {
        kind: "widget".into(),
        ..meta("0xw", ScreenRect::new(260, 140, 80, 80))
    };
    // 槽位左缘 500 - 窗口右缘 340 = 160 > 30。
    assert_eq!(find_slot_candidate(&widget, &slot_host, &cfg), None);
    let mut widget_custom = widget.clone();
    widget_custom.snap_distance = Some(180.0);
    assert!(find_slot_candidate(&widget_custom, &slot_host, &cfg).is_some());
}

#[test]
fn overlapping_slots_pick_nearest_to_pointer() {
    let cfg = SnapConfig::default();
    let mut host = meta("0xdesk", ScreenRect::new(0, 0, 1000, 800));
    // 两个重叠区域：left 覆盖 x=100..400，right 覆盖 x=300..600。
    host.slots = vec![
        SlotSpec::new("left", ScreenRect::new(100, 100, 300, 200)),
        SlotSpec::new("right", ScreenRect::new(300, 100, 300, 200)),
    ];
    // 源窗口同时覆盖两个槽位。
    let widget = WindowMeta {
        kind: "widget".into(),
        ..meta("0xw", ScreenRect::new(150, 120, 400, 160))
    };
    // 无指针时按源窗口距离（都为 0）→ id 排序（left）。
    assert_eq!(
        find_candidate(&widget, &[host.clone()], &cfg),
        Some(Candidate::Slot { target: "0xdesk".into(), slot: "left".into() })
    );
    // 指针靠近右侧 → 选 right。
    assert_eq!(
        find_candidate_at(&widget, &[host.clone()], &cfg, Some((560, 180))),
        Some(Candidate::Slot { target: "0xdesk".into(), slot: "right".into() })
    );
    // 指针靠近左侧 → 选 left。
    assert_eq!(
        find_candidate_at(&widget, &[host.clone()], &cfg, Some((150, 180))),
        Some(Candidate::Slot { target: "0xdesk".into(), slot: "left".into() })
    );
    // 指针落在两个区域重叠带（300..400）时，按到区域中心距离选更近者：
    // x=310 距 left 中心 250 为 60，距 right 中心 450 为 140 → left。
    assert_eq!(
        find_candidate_at(&widget, &[host], &cfg, Some((310, 180))),
        Some(Candidate::Slot { target: "0xdesk".into(), slot: "left".into() })
    );
}

// ---------------------------------------------------------------------------
// menu
// ---------------------------------------------------------------------------

#[test]
fn menu_model_conversion_and_anchor_geometry() {
    let items = vec![
        MenuItem::new("主题")
            .children(vec![
                MenuItem::new("浅色").action(10),
                MenuItem::new("深色").action(11).checked(true),
            ]),
        MenuItem::new("动效").action(13).checked(true),
        MenuItem::new("退出").separator_before().action(21).disabled(true),
    ];
    let converted = to_titlebar_items(&items);
    assert_eq!(converted.len(), 3);
    assert!(converted[0].is_submenu());
    assert_eq!(converted[0].children_items()[1].action_id(), Some(11));
    assert!(converted[0].children_items()[1].is_checked());
    assert_eq!(converted[1].action_id(), Some(13));
    assert!(converted[1].is_checked());
    assert_eq!(converted[2].action_id(), Some(21));

    // 3 window buttons + 2 menu buttons (host + pane), 50px each, menu 162.
    assert_eq!(menu_panel_right_inset(3, 2, 0, 50.0, 162.0), 88.0);
    assert_eq!(menu_panel_right_inset(3, 2, 1, 50.0, 162.0), 38.0);
    assert_eq!(menu_button_left_inset(3, 2, 0, 50.0), 250.0);
    assert_eq!(menu_button_left_inset(3, 2, 1, 50.0), 200.0);
}
