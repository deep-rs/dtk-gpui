//! T6 菜单迁移流程单测：各区域菜单按钮顺序/显示条件、动作路由（本地 vs IPC 回传）、
//! 菜单模型随 WindowUpsert 更新（勾选态/子菜单）、区域菜单锚点几何、CloseRequest。

use std::collections::HashMap;

use dock::controller::{route_menu_action, MenuActionRoute, MenuTarget, RemoteRegion};
use dock::menu::{menu_panel_right_inset, to_titlebar_items};
use dock::protocol::{
    Envelope, MenuItem, Message, PeerInfo, ScreenRect, WindowMeta, PROTOCOL_VERSION,
};
use dock::ui::{menu_button_specs, region_menu_right_inset};

fn meta(window: &str, title: &str, menu: Vec<MenuItem>) -> WindowMeta {
    let mut m = WindowMeta::minimal(
        window,
        PeerInfo { peer_id: "p".into(), pid: 1, app_id: "a".into() },
        ScreenRect::new(0, 0, 400, 300),
    );
    m.title = title.into();
    m.menu = menu;
    m
}

fn region(window: &str, title: &str, menu: Vec<MenuItem>) -> RemoteRegion {
    RemoteRegion { meta: meta(window, title, menu), size_logical: (400.0, 300.0) }
}

fn guest_menu(dark: bool) -> Vec<MenuItem> {
    vec![
        MenuItem::new("主题").children(vec![
            MenuItem::new("浅色").action(10).checked(!dark),
            MenuItem::new("深色").action(11).checked(dark),
        ]),
        MenuItem::new("关于").separator_before().action(20),
    ]
}

#[test]
fn remote_menu_button_appears_only_for_regions_with_menu() {
    let mut remotes = HashMap::new();
    remotes.insert("0xt1".to_string(), region("0xt1", "终端", guest_menu(false)));
    remotes.insert("0xt2".to_string(), region("0xt2", "无菜单面板", vec![]));
    remotes.insert(
        "0xt3".to_string(),
        region("0xt3", "编辑器", vec![MenuItem::new("文件").action(1)]),
    );

    // 宿主无菜单：只给带菜单的客人区域生成按钮，按 token 排序且跳过空菜单。
    let specs = menu_button_specs(&[], &remotes);
    assert_eq!(
        specs,
        vec![
            (MenuTarget::Pane("0xt1".into()), "终端 菜单".to_string()),
            (MenuTarget::Pane("0xt3".into()), "编辑器 菜单".to_string()),
        ]
    );

    // 宿主有菜单：宿主「三」在最左（index 0），客人区域依次在后面。
    let specs_host = menu_button_specs(&[MenuItem::new("窗口").action(100)], &remotes);
    assert_eq!(specs_host.len(), 3);
    assert_eq!(specs_host[0].0, MenuTarget::Host);
    assert_eq!(specs_host[1].0, MenuTarget::Pane("0xt1".into()));
    assert_eq!(specs_host[2].0, MenuTarget::Pane("0xt3".into()));

    // 都没有菜单：不渲染任何按钮。
    assert!(menu_button_specs(&[], &HashMap::new()).is_empty());

    // 空标题回退「面板」。
    let mut untitled = HashMap::new();
    untitled.insert("0x0".to_string(), region("0x0", "   ", guest_menu(false)));
    let s = menu_button_specs(&[], &untitled);
    assert_eq!(s[0].1, "面板 菜单");
}

#[test]
fn menu_action_routes_local_for_host_and_remote_for_pane() {
    assert_eq!(route_menu_action(&MenuTarget::Host, 42), MenuActionRoute::Local);
    assert_eq!(
        route_menu_action(&MenuTarget::Pane("0xguest".into()), 21),
        MenuActionRoute::Remote { window: "0xguest".into(), action: 21 }
    );

    // MenuAction IPC 消息可序列化，字段 target/action 保持。
    let msg = Message::MenuAction { target: "0xguest".into(), action: 21 };
    let env = Envelope::new(
        PeerInfo { peer_id: "host".into(), pid: 2, app_id: "host".into() },
        msg.clone(),
    );
    let back = Envelope::from_line(&env.to_line().unwrap()).unwrap();
    assert_eq!(back.msg, msg);

    // CloseRequest IPC：客人区域 X 按钮关闭客人窗口。
    let close = Message::CloseRequest { target: "0xguest".into() };
    let env = Envelope::new(
        PeerInfo { peer_id: "host".into(), pid: 2, app_id: "host".into() },
        close.clone(),
    );
    let back = Envelope::from_line(&env.to_line().unwrap()).unwrap();
    assert_eq!(back.msg, close);
}

#[test]
fn menu_model_updates_over_window_upsert_preserve_checked_and_submenus() {
    // guest 勾选从深色切到浅色：宿主通过 WindowUpsert 拿到新模型并重建菜单项。
    let old = guest_menu(true);
    let new = guest_menu(false);
    assert_ne!(old, new);

    let from = PeerInfo { peer_id: "guest".into(), pid: 3, app_id: "terminal".into() };
    let msg = Message::WindowUpsert { meta: meta("0xg", "终端", new.clone()) };
    let env = Envelope::new(from.clone(), msg);
    let line = env.to_line().unwrap();
    let decoded = Envelope::from_line(&line).unwrap();
    let menu = match decoded.msg {
        Message::WindowUpsert { meta } => meta.menu,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(menu, new);
    assert!(menu[0].children[0].checked);
    assert!(!menu[0].children[1].checked);

    // 宿主渲染远端菜单：子菜单/勾选/分隔/动作 id 原样映射。
    let items = to_titlebar_items(&menu);
    assert_eq!(items.len(), 2);
    assert!(items[0].is_submenu());
    assert_eq!(items[0].children_items().len(), 2);
    assert_eq!(items[0].children_items()[0].action_id(), Some(10));
    assert_eq!(items[0].children_items()[1].action_id(), Some(11));
    assert!(items[0].children_items()[0].is_checked());
    assert_eq!(items[1].action_id(), Some(20));
}

#[test]
fn menu_anchor_geometry_for_host_titlebar_buttons() {
    // 3 个窗口按钮（Min/Max/Close，各 50）+ 菜单按钮（Host + 2 面板）。
    let w = 50.0;
    let menu_w = 162.0;
    let host = menu_panel_right_inset(3, 3, 0, w, menu_w);
    let pane1 = menu_panel_right_inset(3, 3, 1, w, menu_w);
    let pane2 = menu_panel_right_inset(3, 3, 2, w, menu_w);
    // 越靠左的按钮（index 越小）面板 right 偏移越大；左缘与按钮左缘对齐。
    assert!(host > pane1 && pane1 > pane2);
    assert_eq!(host, (3 + 3) as f64 * w - menu_w);
    assert_eq!(pane1, (3 + 2) as f64 * w - menu_w);
    assert_eq!(pane2, (3 + 1) as f64 * w - menu_w);
    // 面板左缘 = 按钮左缘（window_width - inset - menu_w）。对 pane2：
    // 按钮左缘从右 4w=200，面板右缘 200-162=38，面板左缘 1000-38-162=800=1000-200。
    assert_eq!(pane2 as i32, 38);
}

#[test]
fn region_menu_anchor_for_concatenated_layout() {
    // A 区域（含完整标题栏：三 + 3 窗口按钮）在窗口左半，B 区域在右侧。
    let window_w = 1400.0_f32;
    let a_rect = dock::layout::RectF::new(0.0, 0.0, 1000.0, 750.0);
    // 面板左缘 = A 右缘 - (3+1)*50 = 1000 - 200 = 800。
    let inset = region_menu_right_inset(window_w, &a_rect, 4.0 * 50.0, 162.0);
    assert_eq!(inset, 438.0);
    assert_eq!(window_w as f64 - inset - 162.0, 800.0);

    // B 区域（顶部条只有 三+X）在窗口最右侧：面板不越出窗口右缘。
    let b_rect = dock::layout::RectF::new(1000.0, 0.0, 400.0, 300.0);
    let b_inset = region_menu_right_inset(window_w, &b_rect, 2.0 * 50.0, 162.0);
    assert_eq!(b_inset, 0.0);
    assert!(window_w as f64 - b_inset - 162.0 >= 0.0);

    // B 拼在 A 左侧时，A 仍在窗口右半，锚点保持 A 右上角。
    let a_right = dock::layout::RectF::new(400.0, 0.0, 1000.0, 750.0);
    let inset_left = region_menu_right_inset(window_w, &a_right, 4.0 * 50.0, 162.0);
    assert_eq!(inset_left, 38.0);
    assert_eq!(window_w as f64 - inset_left - 162.0, 1200.0);
}

#[test]
fn menu_sync_is_idempotent_at_model_level() {
    // 同内容 MenuItem 相等（Controller::set_menu 用 != 做 diff，避免每帧广播）。
    let a = guest_menu(true);
    let b = guest_menu(true);
    assert_eq!(a, b);
    let c = guest_menu(false);
    assert_ne!(a, c);
    // 空菜单与默认 WindowMeta.menu 一致。
    let empty = WindowMeta::minimal(
        "0x0",
        PeerInfo { peer_id: "p".into(), pid: 1, app_id: "a".into() },
        ScreenRect::new(0, 0, 1, 1),
    );
    assert!(empty.menu.is_empty());
    assert!(menu_button_specs(&empty.menu, &HashMap::new()).is_empty());
    // 协议版本存在（防止 Hello 校验误用常量）。
    assert!(PROTOCOL_VERSION >= 1);
}
