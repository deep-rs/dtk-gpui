//! SNI + dbusmenu 端到端：起一个临时 dbus-daemon 和替身 Watcher，
//! 直接读回图标/菜单并模拟点击。

use std::{
    collections::HashMap,
    io::BufRead as _,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
};

use futures::executor::block_on;
use zbus::{
    Proxy,
    zvariant::{OwnedValue, Type, Value},
};

use super::{Item, MENU, Menu, PIXELS, announce, pixmap, serve};
use crate::TrayItem;

/// 测试期间的总线；drop 即杀。
struct Bus(Child);

impl Drop for Bus {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

/// 起一个私有会话总线并读回地址；无 dbus-daemon 时返回 None（跳过）。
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

/// 替身托盘宿主：只记录注册名。
struct Watcher(Arc<Mutex<Vec<String>>>);

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: String) {
        self.0.lock().expect("the list").push(service);
    }
}

/// 菜单节点（从 D-Bus 读回的形状）。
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

#[test]
fn sni_and_menu_round_trip_on_a_session_bus() {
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

    let (sender, mut picks) = futures::channel::mpsc::unbounded();
    let icon = pixmap(&png()).expect("the test PNG decodes");
    let item = Item {
        id: "Tray Test".into(),
        tip: "Tray Test".into(),
        pixmap: icon,
        picks: sender.clone(),
        first: Some(0),
    };
    let menu = Menu {
        items: vec![
            TrayItem::Action("Open".into()),
            TrayItem::Separator,
            TrayItem::Action("Quit".into()),
        ],
        picks: sender,
    };
    let name = format!("org.kde.StatusNotifierItem-{}-test", std::process::id());
    let connection = block_on(async {
        let connection = serve(
            zbus::connection::Builder::address(address.as_str()).expect("the daemon address"),
            &name,
            item,
            menu,
        )
        .await
        .expect("the tray serves");
        announce(&connection, &name)
            .await
            .expect("the watcher takes the item");
        connection
    });
    assert_eq!(
        registered.lock().expect("the list").last(),
        Some(&name),
        "the watcher saw the registration"
    );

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
        let mut pixmaps: Vec<(i32, i32, Vec<u8>)> =
            item.get_property("IconPixmap").await.expect("the icon");
        let (width, height, data) = pixmaps.remove(0);
        assert_eq!(
            (width, height, data.len()),
            (PIXELS as i32, PIXELS as i32, (PIXELS * PIXELS * 4) as usize)
        );
        item.call_method("Activate", &(0i32, 0i32))
            .await
            .expect("the activate");
        assert_eq!(
            picks.try_recv().expect("the pick"),
            0,
            "activate picks the first action"
        );

        let menu = Proxy::new(&client, name.as_str(), MENU, "com.canonical.dbusmenu")
            .await
            .expect("the menu proxy");
        let reply = menu
            .call_method("GetLayout", &(0i32, -1i32, Vec::<String>::new()))
            .await
            .expect("the layout");
        let (_, root): (u32, ReadNode) = reply.body().deserialize().expect("the layout body");
        let labels: Vec<String> = root
            .children
            .into_iter()
            .map(|child| {
                let child = ReadNode::try_from(child).expect("a node");
                let (key, value) = child.properties.into_iter().next().expect("one property");
                format!("{key}={}", String::try_from(value).expect("text"))
            })
            .collect();
        assert_eq!(labels, ["label=Open", "type=separator", "label=Quit"]);

        menu.call_method("Event", &(3i32, "clicked", Value::from(0i32), 0u32))
            .await
            .expect("the menu click");
        assert_eq!(
            picks.try_recv().expect("the pick"),
            2,
            "menu node 3 is the second action"
        );
    });

    drop(connection);
    drop(client);
}
