//! DTK 图标子系统。
//!
//! 真值来源：`~/work/repo/dde/dtkcore/src/dci/ddcifile.cpp`（容器格式）、
//! `.reference/dtkgui/src/util/ddciicon.cpp`（布局/匹配/渲染）、
//! `.reference/dtkgui/src/util/dicontheme.cpp`（查找链）。

pub mod dci;
pub mod layout;
pub mod lookup;
pub mod registry;
pub mod render;

pub use layout::{DciTheme, IconSet, Mode, PaletteRole};
pub use lookup::{DtkIcon, DtkIconState};
pub use registry::{register_icon, set_system_icons, system_icons_enabled, unregister_icon, IconError};
pub use render::DciIconPalette;

// ---------------------------------------------------------------------------
// 内嵌资产包（T10）：清单由 Aurora Line 图标集维护（历史审计脚本见 scripts/inventory-icons.sh），
// build.rs 构建期校验 sha256 并生成内嵌表；运行期零解析。
// ---------------------------------------------------------------------------

/// 内嵌图标字节格式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconFormat {
    /// DCI 容器（多尺寸 × 亮暗双主题，按 `DciTheme` 匹配渲染）。
    Dci,
    /// SVG（内嵌颜色，仅显式 `DtkIcon::color()` 才走 ColorScheme 替换）。
    Svg,
    /// PNG 位图，原样绘制。
    Png,
}

/// 一个内嵌图标资产（静态字节，随库分发）。
pub struct IconAsset {
    pub name: &'static str,
    pub format: IconFormat,
    pub bytes: &'static [u8],
}

mod bundled {
    include!(concat!(env!("OUT_DIR"), "/bundled_assets.rs"));
}

/// 全部内嵌图标（跨平台一致的基础集合）。
pub fn bundled_icons() -> &'static [IconAsset] {
    bundled::BUNDLED_ICONS
}

/// 内嵌图标名索引（按字典序）。
pub fn bundled_icon_names() -> &'static [&'static str] {
    bundled::BUNDLED_ICON_NAMES
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T10 验收：内嵌表与 MANIFEST.json 逐项一致。
    #[test]
    fn bundled_manifest() {
        let manifest: serde_json::Value =
            serde_json::from_str(include_str!("../assets/MANIFEST.json")).unwrap();
        let listed = manifest["icons"].as_array().unwrap();
        assert_eq!(
            listed.len(),
            bundled_icons().len(),
            "内嵌表与 manifest 数量不符"
        );
        for item in listed {
            let name = item["name"].as_str().unwrap();
            let idx = bundled_icon_names()
                .binary_search(&name)
                .unwrap_or_else(|_| panic!("{name} 不在内嵌表中"));
            let asset = &bundled_icons()[idx];
            assert_eq!(asset.name, name);
            assert!(!asset.bytes.is_empty(), "{name}: 内嵌字节为空");
            let want = item["format"].as_str().unwrap();
            let got = match asset.format {
                IconFormat::Dci => "dci",
                IconFormat::Svg => "svg",
                IconFormat::Png => "png",
            };
            assert_eq!(got, want, "{name}: 格式不符");
            assert_eq!(
                asset.bytes.len() as u64,
                item["bytes"].as_u64().unwrap(),
                "{name}: 字节数不符"
            );
            // DCI 容器魔数（ddcifile.cpp）：文件头 "DCI"。
            if asset.format == IconFormat::Dci {
                assert_eq!(&asset.bytes[..3], b"DCI", "{name}: DCI 魔数不符");
            }
        }
        // 名单唯一且有序（build.rs 生成保证；这里双检）。
        assert!(bundled_icon_names().windows(2).all(|w| w[0] < w[1]));
    }

    /// 全部内嵌 SVG 必须能被 usvg 解析并栅格化（含自绘 svg 的路径合法性），
    /// 且 currentColor 按给定前景色替换后不透明像素非零。
    #[test]
    fn bundled_svgs_rasterize() {
        let fg = theme::DtkColor::from_rgba8(0, 0, 0, 255);
        let hl = theme::DtkColor::from_rgba8(0, 0, 0, 255);
        for asset in bundled_icons()
            .iter()
            .filter(|a| a.format == IconFormat::Svg)
        {
            let frame = crate::render::rasterize_svg(asset.bytes, Some((&fg, &hl)), 24)
                .unwrap_or_else(|| panic!("{}: SVG 解析/栅格化失败", asset.name));
            assert!(
                frame.buffer().pixels().any(|p| p.0[3] > 0),
                "{}: 栅格化结果全透明",
                asset.name
            );
        }
    }

    /// 小尺寸可读性冒烟：16/24/32px 栅格化后都必须有足够的有效墨迹像素
    /// （防止内符号过细在 16px 糊掉或整体为空；v2 图标集收紧 16px 细节后的门禁）。
    #[test]
    fn bundled_svgs_readable_at_small_sizes() {
        let fg = theme::DtkColor::from_rgba8(0, 0, 0, 255);
        let hl = theme::DtkColor::from_rgba8(0, 0, 0, 255);
        for asset in bundled_icons()
            .iter()
            .filter(|a| a.format == IconFormat::Svg)
        {
            for size in [16u32, 24, 32] {
                let frame = crate::render::rasterize_svg(asset.bytes, Some((&fg, &hl)), size)
                    .unwrap_or_else(|| panic!("{}: {size}px 栅格化失败", asset.name));
                let ink = frame
                    .buffer()
                    .pixels()
                    .filter(|p| p.0[3] > 24)
                    .count();
                let min_ink = match size {
                    16 => 12, // 16px 下至少 12 个可见覆盖像素（单线 icon 约 10–20）
                    24 => 20,
                    _ => 40,
                };
                assert!(
                    ink >= min_ink,
                    "{}: {size}px 墨迹像素 {ink} < {min_ink}（图标过淡或细节丢失）",
                    asset.name
                );
            }
        }
    }

    /// T12 验收：widgets/gallery 引用到的图标名全部已内嵌
    /// （无系统主题平台走内嵌集的硬前提）。
    #[test]
    fn referenced_icons_are_bundled() {
        let mut refs = std::collections::BTreeSet::new();
        for dir in ["widgets/src", "gallery/src"] {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join(dir);
            collect_icon_refs(&root, &mut refs);
        }
        assert!(
            refs.len() >= 20,
            "引用扫描异常（{len} 个）——扫描模式或目录变动",
            len = refs.len()
        );
        let bundled = bundled_icon_names();
        for name in &refs {
            assert!(
                bundled.binary_search(&name.as_str()).is_ok(),
                "图标 {name} 被引用但未内嵌（重跑 scripts/inventory-icons.sh）"
            );
        }
    }

    /// 源码图标引用收集：from_theme 字面量 / ICON_* 常量 / entry_icon_name 表。
    fn collect_icon_refs(dir: &std::path::Path, out: &mut std::collections::BTreeSet<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_icon_refs(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                // 1) DtkIcon::from_theme("name")
                let mut rest = &text[..];
                while let Some(i) = rest.find("from_theme(") {
                    rest = &rest[i + "from_theme(".len()..];
                    if let Some(v) = quoted_literal(rest) {
                        out.insert(v);
                    }
                }
                // 2) const ICON_*: &str = "name"
                for line in text.lines() {
                    if line.trim_start().starts_with("const ICON_") {
                        if let Some(pos) = line.find("= \"") {
                            if let Some(v) = quoted_literal(&line[pos + 1..]) {
                                out.insert(v);
                            }
                        }
                    }
                }
                // 3) filedialog::entry_icon_name 表：`=> "name"`（中文标签不匹配小写集）
                if path.ends_with("filedialog.rs") {
                    for line in text.lines() {
                        if let Some(pos) = line.find("=> \"") {
                            if let Some(v) = quoted_literal(&line[pos + 3..]) {
                                if v.bytes().all(|b| {
                                    b.is_ascii_lowercase() || b == b'-' || b.is_ascii_digit()
                                }) && !v.is_empty()
                                {
                                    out.insert(v);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// 取 `rest` 开头的 `"..."` 字面量内容。
    fn quoted_literal(rest: &str) -> Option<String> {
        let s = rest.trim_start();
        s.strip_prefix('"')?
            .split('"')
            .next()
            .map(str::to_owned)
    }

}
