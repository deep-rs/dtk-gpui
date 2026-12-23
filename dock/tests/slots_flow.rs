//! T7 桌面槽位 DockSurface 单测：槽位声明/命中阈值/kind 过滤/预览几何/占用与释放。

use std::collections::HashMap;

use dock::controller::{plan_dock, GestureKind, GesturePhase, HostGesture, RemoteRegion};
use dock::layout::{LayoutNode, PaneSizes, RectF};
use dock::protocol::{
    Envelope, Message, PeerInfo, ScreenRect, SizeI, SlotSpec, WindowMeta, PROTOCOL_VERSION,
};
use dock::target::{
    find_any_slot_candidate, find_candidate, find_slot_candidate, slot_screen_rect, SnapConfig,
};
use dock::ui::{slot_guest_rect, slot_rect_logical, DockSurface};

fn peer() -> PeerInfo {
    PeerInfo { peer_id: "desk".into(), pid: 9, app_id: "desktop".into() }
}

fn desktop_meta() -> WindowMeta {
    let mut m = WindowMeta::minimal("0xdesk", peer(), ScreenRect::new(0, 0, 1280, 720));
    m.kind = "desktop".into();
    m.slots = DockSurface::new()
        .slot_with_kinds("clock", ScreenRect::new(800, 20, 220, 160), ["widget"])
        .slot("todo", ScreenRect::new(1040, 20, 220, 240))
        .into_slots();
    m
}

fn widget_meta(window: &str, bounds: ScreenRect, kind: &str) -> WindowMeta {
    let mut m = WindowMeta::minimal(window, peer(), bounds);
    m.kind = kind.into();
    m.min_size = SizeI::new(80, 60);
    m
}

#[test]
fn dock_surface_builder_produces_slots_with_kind_filters() {
    let surface = DockSurface::new()
        .slot("a", ScreenRect::new(0, 0, 10, 10))
        .slot_with_kinds("b", ScreenRect::new(20, 0, 10, 10), ["widget"])
        .accept_kinds("a", ["widget", "app"]);
    assert_eq!(surface.slots().len(), 2);
    assert_eq!(surface.slots()[0].accept_kinds, vec!["widget", "app"]);
    assert_eq!(surface.slots()[1].accept_kinds, vec!["widget"]);
    assert_eq!(
        surface.into_slots(),
        vec![
            SlotSpec::new("a", ScreenRect::new(0, 0, 10, 10)).accept_kinds(["widget", "app"]),
            SlotSpec::new("b", ScreenRect::new(20, 0, 10, 10)).accept_kinds(["widget"]),
        ]
    );

    // WindowMeta 槽位可随 WindowUpsert 协议往返。
    let desk = desktop_meta();
    let env = Envelope::new(
        peer(),
        Message::WindowUpsert { meta: desk.clone() },
    );
    let back = Envelope::from_line(&env.to_line().unwrap()).unwrap();
    match back.msg {
        Message::WindowUpsert { meta } => assert_eq!(meta.slots, desk.slots),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(PROTOCOL_VERSION, 1);
}

#[test]
fn slot_hit_testing_distance_scale_and_kind_filter() {
    let desk = desktop_meta();
    let cfg = SnapConfig::default(); // 30 px
    let clock_screen = slot_screen_rect(&desk.bounds, &desk.slots[0]);
    assert_eq!(clock_screen, ScreenRect::new(800, 20, 220, 160));

    // 窗口与槽位相交（距离 0）→ 命中 clock。
    let overlapping = widget_meta("0xw1", ScreenRect::new(820, 40, 160, 120), "widget");
    assert_eq!(
        find_slot_candidate(&overlapping, &desk, &cfg).map(|(_, c)| c),
        Some(dock::target::Candidate::Slot { target: "0xdesk".into(), slot: "clock".into() })
    );

    // 距离恰为 30（左侧 +30）仍命中；31 不命中。
    let at_30 = widget_meta("0xw2", ScreenRect::new(710, 40, 60, 100), "widget");
    assert!(find_slot_candidate(&at_30, &desk, &cfg).is_some());
    let at_31 = widget_meta("0xw3", ScreenRect::new(709, 40, 60, 100), "widget");
    assert!(find_slot_candidate(&at_31, &desk, &cfg).is_none());

    // scale=2 → 阈值 60 设备像素。
    let mut at_60 = widget_meta("0xw4", ScreenRect::new(680, 40, 60, 100), "widget");
    at_60.scale = 2.0;
    assert!(find_slot_candidate(&at_60, &desk, &cfg).is_some());
    at_60.bounds.x = 679;
    assert!(find_slot_candidate(&at_60, &desk, &cfg).is_none());

    // kind 过滤：app 不能进只收 widget 的 clock，但可进接受任意的 todo。
    let app = widget_meta("0xa", ScreenRect::new(800, 40, 100, 120), "app");
    assert!(find_slot_candidate(&app, &desk, &cfg).is_none());
    let app_near_todo = widget_meta("0xa2", ScreenRect::new(1020, 100, 100, 100), "app");
    assert_eq!(
        find_slot_candidate(&app_near_todo, &desk, &cfg).map(|(_, c)| c),
        Some(dock::target::Candidate::Slot { target: "0xdesk".into(), slot: "todo".into() })
    );

    // 多槽位取最近者（距离相同按 id 稳定排序）。
    let mid = widget_meta("0xm", ScreenRect::new(1050, 100, 20, 20), "widget");
    let (_, c) = find_slot_candidate(&mid, &desk, &cfg).unwrap();
    assert_eq!(c.slot(), Some("todo"));

    // 槽位优先于四边：源窗口贴着 desk 右边且靠近槽位时仍选槽位。
    let edge_plus_slot = widget_meta("0xe", ScreenRect::new(1260, 60, 60, 100), "widget");
    match find_candidate(&edge_plus_slot, &[desk.clone()], &cfg) {
        Some(dock::target::Candidate::Slot { .. }) => {}
        other => panic!("expected slot priority, got {other:?}"),
    }

    // 被嵌入的 host 不作为槽位目标。
    let mut embedded_desk = desk.clone();
    embedded_desk.embedded_into = Some("0xhost".into());
    assert!(find_any_slot_candidate(&overlapping, &[embedded_desk], &cfg).is_none());
}

#[test]
fn slot_plan_preview_and_occupancy_lifecycle() {
    let desk = desktop_meta();
    let sizes = PaneSizes::new((1280.0, 720.0));
    let cfg = SnapConfig::default();
    let widget = widget_meta("0xw", ScreenRect::new(820, 40, 160, 120), "widget");
    let cand = find_candidate(&widget, &[desk.clone()], &cfg).unwrap();
    let slot_id = cand.slot().unwrap().to_string();

    let mut occupied = HashMap::new();
    let plan = plan_dock(
        &LayoutNode::local(),
        &desk,
        &widget,
        None,
        Some(&slot_id),
        &sizes,
        50.0,
        1.0,
        &occupied,
    )
    .expect("slot plan");
    // 槽位吸附不改布局树；落点 = 槽位内缩 gutter；区域矩形 = 槽位本身。
    assert!(plan.layout.is_single_local());
    assert_eq!(plan.slot_id.as_deref(), Some("clock"));
    assert_eq!(plan.child_rect_local_device, slot_guest_rect(&desk.slots[0], 1.0));
    assert_eq!(
        plan.region_rect_logical,
        slot_rect_logical(&desk.slots[0], 1.0)
    );

    // 槽位矩形换算到窗口本地逻辑坐标。
    let preview = slot_rect_logical(&desk.slots[0], 1.0);
    assert_eq!(preview, RectF::new(800.0, 20.0, 220.0, 160.0));
    // guest 内缩 4px 落在槽位内部。
    assert!(plan.child_rect_local_device.x >= 800 && plan.child_rect_local_device.y >= 20);
    assert!(plan.child_rect_local_device.x + plan.child_rect_local_device.width <= 1020);
    assert!(plan.child_rect_local_device.y + plan.child_rect_local_device.height <= 180);

    // 占用后拒绝；释放后可再次吸附。
    occupied.insert("clock".to_string(), "0xw".to_string());
    let second = widget_meta("0xw2", ScreenRect::new(820, 40, 160, 120), "widget");
    let err = plan_dock(
        &LayoutNode::local(),
        &desk,
        &second,
        None,
        Some("clock"),
        &sizes,
        50.0,
        1.0,
        &occupied,
    )
    .unwrap_err();
    assert!(err.contains("slot occupied"), "{err}");
    occupied.remove("clock");
    assert!(plan_dock(
        &LayoutNode::local(),
        &desk,
        &second,
        None,
        Some("clock"),
        &sizes,
        50.0,
        1.0,
        &occupied,
    )
    .is_ok());

    // 不同槽位可同时占用。
    let plan_todo = plan_dock(
        &LayoutNode::local(),
        &desk,
        &second,
        None,
        Some("todo"),
        &sizes,
        50.0,
        1.0,
        &occupied,
    )
    .expect("todo slot free");
    assert_eq!(plan_todo.slot_id.as_deref(), Some("todo"));
    assert_eq!(plan_todo.child_rect_local_device, slot_guest_rect(&desk.slots[1], 1.0));

    // RemoteRegion 结构仍可承载带槽位的宿主元数据（供 UI 菜单规格使用）。
    let region = RemoteRegion { meta: desk.clone(), size_logical: (1280.0, 720.0) };
    assert_eq!(region.size_logical, (1280.0, 720.0));
}

#[test]
fn slot_gesture_ghost_and_helpers() {
    let slot = desktop_meta().slots[0].clone();
    let guest_rect = slot_guest_rect(&slot, 1.0);
    let g = HostGesture {
        kind: GestureKind::Slot {
            slot_id: "clock".into(),
            remote: Some("0xw".into()),
        },
        phase: GesturePhase::Detaching,
        started_at: std::time::Instant::now(),
        start_pointer: Some((900, 100)),
        last_pointer: (940, 120),
        grab_offset: (40.0, 40.0),
        pane_size: guest_rect.size(),
        initial_remote_size: (0.0, 0.0),
    };
    assert_eq!(g.kind.remote().as_deref(), Some("0xw"));
    assert_eq!(g.kind.slot_id(), Some("clock"));
    let ghost = dock::ui::ghost_content_rect(&g, (0, 0), 1.0).unwrap();
    // 指针 (940,120) - 抓取偏移 (40,40) = 左上 (900,80)。
    assert_eq!((ghost.x, ghost.y), (900.0, 80.0));
    assert_eq!(ghost.width, guest_rect.width as f32);
    assert_eq!(ghost.height, guest_rect.height as f32);
}
