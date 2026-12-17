//! icons 页（控件陈列）。

use crate::prelude::*;

/// 从系统图标目录取样：DCI 取前若干个，XDG SVG 取前若干个。
fn system_icon_samples() -> (Vec<String>, Vec<String>) {
    // 系统图标目录不会在进程生命周期内变化；缓存避免每次渲染都 read_dir + 排序。
    static SAMPLES: std::sync::OnceLock<(Vec<String>, Vec<String>)> = std::sync::OnceLock::new();
    SAMPLES.get_or_init(system_icon_samples_uncached).clone()
}

fn system_icon_samples_uncached() -> (Vec<String>, Vec<String>) {
    let dci: Vec<String> = std::fs::read_dir("/usr/share/dsg/icons/bloom")
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let n = e.file_name().into_string().ok()?;
                    n.strip_suffix(".dci").map(str::to_owned)
                })
                .collect()
        })
        .unwrap_or_default();
    let mut dci = dci;
    dci.sort();
    let mut dci: Vec<String> = dci
        .into_iter()
        .filter(|n| n.len() < 40)
        .take(12)
        .collect();
    if dci.is_empty() {
        dci.push("App".into());
    }
    // SVG 名单**固定**（按 T58 复核：14 个 bloom 动作图标全部可解析）。
    // 旧实现用 read_dir 扫描填充，目录顺序不同会让回归截图漂移。
    let svg_names: Vec<String> = [
        "search",
        "media-eject-symbolic",
        "view-list-icons",
        "view-refresh",
        "media-playback-start",
        "media-seek-backward",
        "go-down",
        "folder-new",
        "go-next",
        "help-contents",
        "window-close",
        "document-save",
        "go-up",
        "media-playback-pause",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    (dci, svg_names)
}

/// 内嵌 Aurora Line 图标栅格化（按 dark + 物理像素缓存；亮暗主题各一套）。
fn embedded_icon_image(
    name: &str,
    bytes: &[u8],
    size_px: u32,
    dark: bool,
    fg: theme::DtkColor,
    hl: theme::DtkColor,
) -> Option<Arc<gpui_kit::RenderImage>> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<(String, u32, bool), Option<Arc<gpui_kit::RenderImage>>>>> =
        OnceLock::new();
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap();
    let key = (name.to_string(), size_px, dark);
    if let Some(hit) = guard.get(&key) {
        return hit.clone();
    }
    let image = icons::render::rasterize_svg(bytes, Some((&fg, &hl)), size_px).map(|frame| {
        Arc::new(gpui_kit::RenderImage::new(vec![
            icons::render::to_gpui_frame(frame),
        ]))
    });
    guard.insert(key, image.clone());
    image
}

/// 图标矩阵页：系统 DCI / XDG SVG / DCI palette 着色 + 内嵌 Aurora Line 原创集。
pub(crate) fn build_icons_page(p: &theme::Palette) -> gpui_kit::AnyElement {
    use gpui_kit::Styled;
    let (dci_names, svg_names) = system_icon_samples();

    let cell = |name: String, icon: gpui_kit::AnyElement, p: &theme::Palette| {
        gpui_kit::div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .w(px(96.))
            .p(px(8.))
            .rounded(px(6.))
            .hover(|s| s.bg(p.item_background().to_hsla()))
            .child(icon)
            .child(
                gpui_kit::div()
                    .text_size(px(9.))
                    .text_color(p.text_tips().to_hsla())
                    .max_w(px(88.))
                    .truncate()
                    .child(name),
            )
    };

    let dark = p.color_type == ColorType::Dark;
    let target_px = ((24.0 * crate::assets::ui_scale()).round() as u32).max(1);
    let fg = p.text();
    let hl = p.highlight();
    let embedded_row = icons::bundled_icons()
        .iter()
        .map(|asset| {
            let icon = match embedded_icon_image(
                asset.name,
                asset.bytes,
                target_px,
                dark,
                fg,
                hl,
            ) {
                Some(image) => gpui_kit::img(image)
                    .w(px(24.))
                    .h(px(24.))
                    .into_any_element(),
                None => gpui_kit::div().w(px(24.)).h(px(24.)).into_any_element(),
            };
            cell(asset.name.to_string(), icon, p)
        })
        .collect::<Vec<_>>();


    let dci_row = dci_names
        .into_iter()
        .map(|n| {
            let icon = DtkIcon::from_theme(n.clone())
                .size(px(32.))
                .into_any_element();
            cell(n, icon, p)
        })
        .collect::<Vec<_>>();

    let svg_row = svg_names
        .into_iter()
        .map(|n| {
            let icon = DtkIcon::from_theme(n.clone())
                .size(px(24.))
                .into_any_element();
            cell(n, icon, p)
        })
        .collect::<Vec<_>>();

    // 符号 DCI：真实 palette 绑定（role 0 = Foreground），由 DtkIcon 按
    // DDciIconEngine::dciPalettle 自动绑 windowText——亮态深字 / 暗态白字。
    let symbolic_names: Vec<String> = [
        "network-wireless-6-high-symbolic",
        "network-vpn-active-symbolic",
        "network-error-symbolic",
        "network-offline-symbolic",
        "keyboard-symbolic",
        "network-hotspot",
        "network-mobile-4g-on",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let symbolic_row = symbolic_names
        .into_iter()
        .map(|n| {
            let icon = DtkIcon::from_theme(n.clone())
                .size(px(24.))
                .into_any_element();
            cell(n, icon, p)
        })
        .collect::<Vec<_>>();

    // palette 着色演示：系统 bloom 图标的图层均无 palette 绑定（实测 0/1756），
    // 着色填充是 DTK 内置图标的机制——这里克隆真实图层并强制绑定 4 个角色
    // 走 paint_layer 管线展示角色→颜色映射（Foreground/Background/
    // HighlightForeground/Highlight）。
    fn first_dci_name() -> String {
        // 优先取真实 role-0 绑定的符号图标（root 级 dsg 图标），退回 bloom 首项。
        for cand in [
            "network-wireless-6-high-symbolic",
            "network-vpn-active-symbolic",
            "keyboard-symbolic",
        ] {
            if std::path::Path::new(&format!("/usr/share/dsg/icons/{cand}.dci")).is_file() {
                return cand.to_string();
            }
        }
        let mut names: Vec<String> = std::fs::read_dir("/usr/share/dsg/icons/bloom")
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let n = e.file_name().into_string().ok()?;
                        n.strip_suffix(".dci").map(str::to_owned)
                    })
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names.into_iter().next().unwrap_or_else(|| "App".into())
    }

    let demo_row = palette_demo_cells(p, &first_dci_name(), &|n, el, p| {
        cell(n, el, p).into_any_element()
    });

    gpui_kit::div()
        .id("icons-page")
        .h_full()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(16.))
        .min_h_0()
        .overflow_y_scroll()
        .child(
            gpui_kit::div()
                .text_size(px(20.))
                .text_color(p.text_title().to_hsla())
                .child("Icons"),
        )
        .child(
            gpui_kit::div()
                .text_size(px(13.))
                .text_color(p.text_tips().to_hsla())
                .child("内嵌 Aurora Line 原创图标集（MIT，91 个）+ 系统图标：DCI（dsg/bloom）、XDG SVG 兜底与 palette 4 角色着色。"),
        )
        .child(section(
            "内嵌图标 Aurora Line（原创 24×24 线性集，currentColor 自动随主题着色）",
            embedded_row,
            p,
        ))
        .child(section("DCI（dsg icons）", dci_row, p))
        .child(section(
            "DCI 符号图标（palette Foreground 自动绑 windowText，亮暗两态）",
            symbolic_row,
            p,
        ))
        .child(section(
            "XDG SVG（/usr/share/icons/bloom，内嵌 ColorScheme 原色）",
            svg_row,
            p,
        ))
        .child(section(
            "DCI palette 4 角色（克隆真实图层，强制绑定角色）",
            demo_row,
            p,
        ))
        .into_any_element()
}

/// 着色演示：克隆一个真实 DCI 图层，绑定 palette 角色，按 4 个角色分别填充。
fn palette_demo_cells(
    p: &theme::Palette,
    dci_name: &str,
    cell: &dyn Fn(String, gpui_kit::AnyElement, &theme::Palette) -> gpui_kit::AnyElement,
) -> Vec<gpui_kit::AnyElement> {
    use icons::layout::{IconSet, PaletteRole};
    use icons::render::{paint_layer, DciIconPalette};
    use icons::{dci::DciFile, lookup::find_dci_icon_file};

    let Some(path) = find_dci_icon_file(dci_name, "bloom") else {
        return vec![];
    };
    let Ok(dci) = DciFile::from_file(&path) else {
        return vec![];
    };
    let set = IconSet::from_dci(&dci);
    let Some(layer) = set
        .nodes
        .first()
        .and_then(|n| n.entries.first())
        .and_then(|e| e.scalable_layers.first())
        .and_then(|s| s.layers.values().next().cloned())
    else {
        return vec![];
    };

    // 4 角色各取一个高区分度主题色（仅为可视演示；真实 role-0 绑定见符号 DCI 行）。
    let variants: Vec<(&str, PaletteRole, theme::DtkColor)> = vec![
        ("Foreground", PaletteRole::Foreground, p.highlight()),
        ("Background", PaletteRole::Background, p.text_warning()),
        ("HighlightFG", PaletteRole::HighlightForeground, p.text()),
        ("Highlight", PaletteRole::Highlight, p.text_title()),
    ];
    variants
        .into_iter()
        .filter_map(|(label, role, color)| {
            let mut l = layer.clone();
            l.role = role;
            l.hue = 0;
            l.saturation = 0;
            l.lightness = 0;
            l.red = 0;
            l.green = 0;
            l.blue = 0;
            l.alpha = 0;
            // 把演示色放进**该角色对应**的槽位（否则 color_for 取不到色，
            // 蒙版保持白色，在浅色底上不可见）。
            let palette = DciIconPalette {
                foreground: (role == PaletteRole::Foreground).then_some(color),
                background: (role == PaletteRole::Background).then_some(color),
                highlight_foreground: (role == PaletteRole::HighlightForeground).then_some(color),
                highlight: (role == PaletteRole::Highlight).then_some(color),
            };
            let frames = paint_layer(&l, Some(&palette), 1.0).ok()?;
            let frame = frames.into_iter().next()?;
            let el = gpui_kit::img(Arc::new(gpui_kit::RenderImage::new(vec![
                icons::render::to_gpui_frame(image::Frame::new(frame.image)),
            ])))
            .w(px(32.))
                .h(px(32.))
                .object_fit(gpui_kit::ObjectFit::Contain)
                .into_any_element();
            Some(cell(label.to_string(), el, p))
        })
        .collect()
}
