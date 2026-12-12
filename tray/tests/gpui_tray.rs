//! GPUI ↔ SNI 全链路：私有会话总线上注册托盘，D-Bus 点击回到 GPUI 回调。

#![cfg(target_os = "linux")]

use std::{
    cell::RefCell,
    collections::HashMap,
    io::BufRead as _,
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use futures::executor::block_on;
use gpui_kit::TestAppContext;
use tray::{TrayIcon, TrayItem, TrayLook};
use zbus::{
    Proxy,
    zvariant::{OwnedValue, Type, Value},
};

/// 测试期间的总线；drop 即杀。
struct Bus(Child);

impl Drop for Bus {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

fn bus() -> Option<(Bus, String)> {
    let child = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--nopidfile", "--print-address=1"])
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut bus = Bus(child);
    let mut address = String::new();
    std::io::BufReader::new(bus.0.stdout.as_mut()?)
        .read_line(&mut address)
        .ok()?;
    Some((bus, address.trim().to_string()))
}

/// 替身托盘宿主：记录注册名。
struct Watcher(Arc<Mutex<Vec<String>>>);

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: String) {
        self.0.lock().expect("the list").push(service);
    }
}

#[derive(serde::Deserialize, Type, Value, zbus::zvariant::OwnedValue)]
struct ReadNode {
    _id: i32,
    properties: HashMap<String, OwnedValue>,
    children: Vec<OwnedValue>,
}

fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([10, 20, 30, 255]));
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("the test PNG encodes");
    out.into_inner()
}

/// 跑 GPUI 直到 `picked` 等于 `want`（最多 2 秒）。
fn wait_for(cx: &mut TestAppContext, picked: &RefCell<Vec<usize>>, want: &[usize]) {
    cx.executor().allow_parking();
    let deadline = Instant::now() + Duration::from_secs(2);
    while picked.borrow().as_slice() != want && Instant::now() < deadline {
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(picked.borrow().as_slice(), want);
}

#[gpui_kit::test]
fn tray_picks_reach_the_gpui_app(cx: &mut TestAppContext) {
    let Some((_bus, address)) = bus() else {
        eprintln!("SKIP: no dbus-daemon");
        return;
    };
    let registered = Arc::new(Mutex::new(Vec::new()));
    let _watcher = block_on(async {
        zbus::connection::Builder::address(address.as_str())
            .expect("the daemon address parses")
            .name("org.kde.StatusNotifierWatcher")
            .expect("the watcher name")
            .serve_at("/StatusNotifierWatcher", Watcher(registered.clone()))
            .expect("the watcher serves")
            .build()
            .await
            .expect("the watcher connects")
    });
    // TrayIcon::new 走 zbus 的会话总线默认路径；本测试进程独占这条地址。
    // SAFETY: 集成测试二进制只跑这一条测试，设置发生在任何 zbus 会话连接之前。
    unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };

    let picked = Rc::new(RefCell::new(Vec::new()));
    let seen = picked.clone();
    let png: &'static [u8] = Box::leak(png().into_boxed_slice());
    let tray = cx
        .update(|cx| {
            TrayIcon::new(
                TrayLook {
                    symbol: "envelope",
                    png,
                    name: "DTK Tray Test".into(),
                },
                vec![
                    TrayItem::Action("Open".into()),
                    TrayItem::Separator,
                    TrayItem::Action("Quit".into()),
                ],
                move |index, _| seen.borrow_mut().push(index),
                cx,
            )
        })
        .expect("the tray shows");

    let name = registered
        .lock()
        .expect("the list")
        .last()
        .cloned()
        .expect("an item registered");
    let client = block_on(
        zbus::connection::Builder::address(address.as_str())
            .expect("the daemon address")
            .build(),
    )
    .expect("the client connects");

    block_on(async {
        let item = Proxy::new(
            &client,
            name.as_str(),
            "/StatusNotifierItem",
            "org.kde.StatusNotifierItem",
        )
        .await
        .expect("the item proxy");
        item.call_method("Activate", &(0i32, 0i32))
            .await
            .expect("the activate");
        let menu = Proxy::new(&client, name.as_str(), "/MenuBar", "com.canonical.dbusmenu")
            .await
            .expect("the menu proxy");
        let reply = menu
            .call_method("GetLayout", &(0i32, -1i32, Vec::<String>::new()))
            .await
            .expect("the layout");
        let (_, root): (u32, ReadNode) = reply.body().deserialize().expect("the layout body");
        assert_eq!(root.children.len(), 3, "three menu entries");
        menu.call_method("Event", &(3i32, "clicked", Value::from(0i32), 0u32))
            .await
            .expect("the menu click");
    });
    wait_for(cx, &picked, &[0, 2]);
    drop(tray);
}
