//! T3 Linux X11 后端测试：token 解析 + 可用显示下的真实 X11 嵌入/摘出往返。

use dock::backend::{DockBackend, PointerSample};
use dock::protocol::ScreenRect;
use x11rb::connection::Connection as _;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::protocol::xproto::{ConnectionExt as _, MapState};

#[test]
fn xid_token_format_and_parse_roundtrip() {
    use dock::backend::x11::{format_xid, parse_xid};
    assert_eq!(format_xid(0x00b0_0001), "0xb00001");
    assert_eq!(parse_xid("0xb00001"), Some(0x00b0_0001));
    assert_eq!(parse_xid("b00001"), Some(0x00b0_0001));
    assert_eq!(parse_xid("0X00B00001"), Some(0x00b0_0001));
    assert_eq!(parse_xid("0x0"), None);
    assert_eq!(parse_xid("not-hex"), None);
    assert_eq!(parse_xid(""), None);
}

#[test]
fn x11_backend_availability_and_geometry_roundtrip_if_display() {
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        eprintln!("skip: no X11 display available");
        return;
    };
    let root = conn.setup().roots[screen_num].root;
    let Some(backend) = dock::backend::x11::X11Backend::new() else {
        eprintln!("skip: X11Backend connect failed");
        return;
    };
    assert!(backend.available());
    assert_eq!(backend.name(), "x11");

    let Some(host) = dock::backend::x11::create_test_window(&conn, root, 100, 100, 400, 300) else {
        panic!("create host test window failed");
    };
    let Some(guest) = dock::backend::x11::create_test_window(&conn, root, 250, 150, 200, 150) else {
        panic!("create guest test window failed");
    };
    conn.sync().unwrap();
    let host_tok = dock::backend::x11::format_xid(host);
    let guest_tok = dock::backend::x11::format_xid(guest);

    // 初始屏幕矩形（override-redirect 窗口不受窗管影响）。
    let g0 = backend.screen_rect(&guest_tok).expect("guest screen rect");
    assert_eq!(g0, ScreenRect::new(250, 150, 200, 150), "guest initial rect");
    let h0 = backend.screen_rect(&host_tok).expect("host screen rect");
    assert_eq!(h0, ScreenRect::new(100, 100, 400, 300), "host initial rect");

    // 指针查询可用。
    assert!(matches!(backend.query_pointer(), Some(PointerSample { .. })));

    // prepare_embed 不再要求 unmap（避免窗管异步 withdraw 竞态）；embed 直接
    // 从 mapped 状态 reparent 进 host。
    backend.prepare_embed(&guest_tok).expect("prepare_embed");

    // embed → guest 成为 host 子窗口，位置/尺寸为 host 本地设备像素。
    let rect = ScreenRect::new(10, 20, 220, 160);
    backend.embed(&guest_tok, &host_tok, rect).expect("embed");
    conn.sync().unwrap();
    let tree = conn.query_tree(guest).unwrap().reply().unwrap();
    assert_eq!(tree.parent, host, "guest parent must be host");
    let tr = conn
        .translate_coordinates(guest, host, 0, 0)
        .unwrap()
        .reply()
        .unwrap();
    assert_eq!((i32::from(tr.dst_x), i32::from(tr.dst_y)), (10, 20));
    let geom = conn.get_geometry(guest).unwrap().reply().unwrap();
    assert_eq!((geom.width, geom.height), (220, 160));
    assert_eq!(
        conn.get_window_attributes(guest)
            .unwrap()
            .reply()
            .unwrap()
            .map_state,
        MapState::VIEWABLE,
        "guest must be mapped inside host"
    );
    let embedded = backend.screen_rect(&guest_tok).unwrap();
    assert_eq!(embedded, ScreenRect::new(110, 120, 220, 160));

    // configure → 更新 host 本地位置/尺寸。
    backend
        .configure(&guest_tok, &host_tok, ScreenRect::new(30, 40, 180, 120))
        .expect("configure");
    conn.sync().unwrap();
    let tr = conn
        .translate_coordinates(guest, host, 0, 0)
        .unwrap()
        .reply()
        .unwrap();
    assert_eq!((i32::from(tr.dst_x), i32::from(tr.dst_y)), (30, 40));
    let geom = conn.get_geometry(guest).unwrap().reply().unwrap();
    assert_eq!((geom.width, geom.height), (180, 120));

    // 焦点设置（设置后恢复，不依赖 WM）。
    backend.set_focus(&guest_tok).expect("set focus guest");
    conn.sync().unwrap();
    let focus = conn.get_input_focus().unwrap().reply().unwrap().focus;
    assert_eq!(focus, guest, "input focus must be guest window");
    backend.set_focus(&host_tok).expect("set focus host");
    conn.sync().unwrap();
    let focus = conn.get_input_focus().unwrap().reply().unwrap().focus;
    assert_eq!(focus, host);

    // 焦点监听返回取消句柄。
    let cancel = backend.watch_pointer_press(&guest_tok, Box::new(|| {}));
    assert!(cancel.is_some(), "watch_pointer_press should attach on X11");
    if let Some(cancel) = cancel {
        cancel();
    }

    // detach → 回到 root 顶层并定位到目标屏幕矩形。
    let target = ScreenRect::new(300, 220, 200, 150);
    backend.detach(&guest_tok, target).expect("detach");
    conn.sync().unwrap();
    let tree = conn.query_tree(guest).unwrap().reply().unwrap();
    assert_eq!(tree.parent, root, "guest back to root");
    let tr = conn
        .translate_coordinates(guest, root, 0, 0)
        .unwrap()
        .reply()
        .unwrap();
    assert_eq!((i32::from(tr.dst_x), i32::from(tr.dst_y)), (300, 220));
    let geom = conn.get_geometry(guest).unwrap().reply().unwrap();
    assert_eq!((geom.width, geom.height), (200, 150));
    assert_eq!(
        conn.get_window_attributes(guest)
            .unwrap()
            .reply()
            .unwrap()
            .map_state,
        MapState::VIEWABLE
    );
    backend
        .activate(&guest_tok);

    let _ = conn.destroy_window(guest);
    let _ = conn.destroy_window(host);
    let _ = conn.flush();
}
