//! 图标查找链与 `DtkIcon` 元素。
//!
//! 对照 `dtkgui/src/util/dicontheme.cpp`：
//! - DCI 路径序：`$XDG_DATA_HOME/dsg/icons`（默认 `~/.local/share/dsg/icons`）→
//!   `$DSG_DATA_DIRS`（空则 `/usr/share/dsg`）每项拼 `/icons`
//! - 名字降级：`<theme>/<组>/<name>.dci` → `<theme>/<name>.dci`（去组）→
//!   `<name>.dci`（去主题）→ built-in 兜底
//! - XDG 兜底：`/usr/share/icons/<theme>` → `hicolor` → `/usr/share/pixmaps`
//!
//! 渲染策略：
//! - DCI：IconSet 匹配 + 图层合成（prior 顺序）→ `img(RenderImage)`
//! - SVG：`svg().data(bytes)` 单色染色（跟随文本色）
//! - PNG：解码后 `img(RenderImage)`

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use gpui_kit::{
    AnyElement,
    div, img, px, App, Global, Hsla, IntoElement, ObjectFit, Pixels, RenderImage, RenderOnce,
    SharedString, Styled as _, StyledImage as _, Window,
};
use image::Frame;
use theme::{ActiveDtkTheme as _, DtkColor};

use crate::dci::{DciError, DciFile};
use crate::IconFormat;
use crate::layout::{DciTheme, IconSet, Mode, ScalableLayer};
use crate::render::{paint_layer, DciIconPalette};

// ---------- 路径表（getDciThemePaths 等价） ----------

pub fn user_dci_theme_path() -> PathBuf {
    let xdg = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_default();
            PathBuf::from(home).join(".local/share")
        });
    xdg.join("dsg/icons")
}

pub fn system_dci_theme_paths() -> Vec<PathBuf> {
    match std::env::var("DSG_DATA_DIRS") {
        Ok(dirs) if !dirs.is_empty() => dirs
            .split(':')
            .filter(|s| !s.is_empty())
            .map(|d| PathBuf::from(d).join("icons"))
            .collect(),
        _ => vec![PathBuf::from("/usr/share/dsg/icons")],
    }
}

/// `getDciThemePaths`：用户级 → 系统级（去重）。应用内 `:/dsg/icons` 资源路径
/// 由应用以 [`built_in_dci_path`] 注入（Rust 无 qrc，默认 None）。
pub fn dci_theme_paths(built_in: Option<&Path>) -> Vec<PathBuf> {
    let user = user_dci_theme_path();
    let mut paths = vec![user.clone()];
    for p in system_dci_theme_paths() {
        if p != user {
            paths.push(p);
        }
    }
    if let Some(b) = built_in {
        paths.push(b.to_path_buf());
    }
    paths
}

/// 亮暗对应的图标主题名（DPlatformTheme `Net/IconThemeName` 的默认值）。
pub fn icon_theme_name(dark: bool) -> &'static str {
    if dark {
        "bloom-dark"
    } else {
        "bloom"
    }
}

fn find_dci_from_path(icon_name: &str, theme: Option<&str>, base: &Path) -> Option<PathBuf> {
    if icon_name.is_empty() {
        return None;
    }
    let theme_path = match theme {
        Some(t) => {
            let p = base.join(t);
            if !p.is_dir() {
                return None; // C++：主题目录不存在直接跳过
            }
            p
        }
        None => base.to_path_buf(),
    };
    let icon_path = theme_path.join(format!("{icon_name}.dci"));
    if icon_path.is_file() {
        Some(icon_path)
    } else {
        None
    }
}

/// `findDciIconFile`：完整降级链。
pub fn find_dci_icon_file(icon_name: &str, theme: &str) -> Option<PathBuf> {
    // 合法性（C++：拒绝绝对路径/结尾斜杠/..）
    if icon_name.is_empty()
        || icon_name.starts_with('/')
        || icon_name.ends_with('/')
        || icon_name.contains("..")
    {
        return None;
    }
    // 组名：`org.deepin.app/accounts` → 组 org.deepin.app，名 accounts
    let (group, base_name) = match icon_name.split_once('/') {
        Some((g, n)) if !g.is_empty() && !n.is_empty() => (Some(g), n),
        _ => (None, icon_name),
    };

    let paths = dci_theme_paths(built_in_dci_path().as_deref());

    // 1) 主题 + 组名
    if let Some(g) = group {
        for base in &paths {
            if let Some(p) = find_dci_from_path(&format!("{g}/{base_name}"), Some(theme), base) {
                return Some(p);
            }
        }
    }
    // 2) 主题 + 去组
    for base in &paths {
        if let Some(p) = find_dci_from_path(base_name, Some(theme), base) {
            return Some(p);
        }
    }
    // 3) 无主题
    for base in &paths {
        if let Some(p) = find_dci_from_path(base_name, None, base) {
            return Some(p);
        }
    }
    // 4) built-in 兜底（默认 None → 直接失败）
    None
}

/// 应用内 built-in DCI 目录（Rust 无 qrc；可在启动时设置）。
static BUILT_IN_DCI_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();

pub fn set_built_in_dci_path(path: Option<PathBuf>) {
    let _ = BUILT_IN_DCI_PATH.set(path);
}

fn built_in_dci_path() -> Option<PathBuf> {
    BUILT_IN_DCI_PATH.get().cloned().flatten()
}

// ---------- XDG 兜底（findQIcon 的 XdgIconProxyEngine 等价物的路径层） ----------

const XDG_CONTEXTS: [&str; 9] = [
    "actions", "apps", "devices", "emblems", "mimetypes", "places", "status", "panel", "categories",
];

/// XDG 图标查找：`<theme>/<context>/<size>/<name>.svg|.png`，
/// 主题缺失回退 hicolor；size 目录取 ≥ 期望的最小值，否则最大。
/// 解析 XDG 主题的 Inherits 链（含自身，去重，深度上限 8；解析失败只含自身）。
/// 根目录可注入（生产 = `/usr/share/icons`，测试造 fixture 树）。
fn xdg_theme_inherits_in(icons_root: &Path, theme: &str) -> Vec<String> {
    let mut chain = vec![theme.to_string()];
    let mut current = theme.to_string();
    for _ in 0..8 {
        let index = icons_root.join(&current).join("index.theme");
        let Ok(content) = std::fs::read_to_string(&index) else {
            break;
        };
        // index.theme: [Icon Theme] 段内 Inherits=a,b（简易行解析足够）
        let mut in_header = false;
        let mut next = None;
        for line in content.lines().map(str::trim) {
            if line.starts_with('[') {
                in_header = line == "[Icon Theme]";
                continue;
            }
            if in_header {
                if let Some(v) = line.strip_prefix("Inherits=") {
                    next = Some(v.to_string());
                    break;
                }
            }
        }
        let next = next.map(|l| {
            l.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        });
        let Some(parents) = next else { break };
        let mut advanced = false;
        for parent in parents {
            if !chain.contains(&parent) {
                chain.push(parent.clone());
                current = parent;
                advanced = true;
            }
        }
        if !advanced {
            break;
        }
    }
    chain
}

pub fn find_xdg_icon(icon_name: &str, theme: &str, size_pref: u32) -> Option<PathBuf> {
    find_xdg_icon_in(Path::new("/usr/share/icons"), icon_name, theme, size_pref)
}

/// `find_xdg_icon` 的根目录可注入核心（测试/未来多根目录用）。
/// 沿 `icons_root/<theme>/<context>/<size>/<name>.{svg,png}` 查找，
/// Inherits 链从 `icons_root/<theme>/index.theme` 读取。
pub fn find_xdg_icon_in(
    icons_root: &Path,
    icon_name: &str,
    theme: &str,
    size_pref: u32,
) -> Option<PathBuf> {
    // XDG 图标主题规范：按 Inherits 继承链查找，最后回退 hicolor
    // （bloom-dark Inherits=bloom,bloom-classic；Qt/DTK 同样逐级回退）
    let mut chain = xdg_theme_inherits_in(icons_root, theme);
    chain.push("hicolor".to_string());
    for t in chain {
        for context in XDG_CONTEXTS {
            let ctx_dir = icons_root.join(&t).join(context);
            if !ctx_dir.is_dir() {
                continue;
            }
            let mut sizes: Vec<(u32, PathBuf)> = std::fs::read_dir(&ctx_dir)
                .ok()?
                .filter_map(|e| e.ok())
                .filter_map(|e| {
                    let name = e.file_name().into_string().ok()?;
                    name.parse::<u32>().ok().map(|v| (v, e.path()))
                })
                .collect();
            // XDG/Qt 语义：先查 ≥ 期望尺寸的目录（由小到大），再查更小的（由大到小）
            sizes.sort_by_key(|(v, _)| *v);
            let mut ordered: Vec<PathBuf> = sizes
                .iter()
                .filter(|(v, _)| *v >= size_pref)
                .map(|(_, p)| p.clone())
                .collect();
            ordered.extend(
                sizes
                    .iter()
                    .rev()
                    .filter(|(v, _)| *v < size_pref)
                    .map(|(_, p)| p.clone()),
            );
            for dir in ordered {
                for ext in ["svg", "png"] {
                    let p = dir.join(format!("{icon_name}.{ext}"));
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }
    // pixmaps 兜底
    let p = PathBuf::from("/usr/share/pixmaps").join(format!("{icon_name}.png"));
    if p.is_file() {
        return Some(p);
    }
    None
}

// ---------- 解析结果与缓存 ----------

#[derive(Clone, Debug)]
pub enum ResolvedIcon {
    /// 系统 DCI（按文件路径解析，`DtkIconState::icon_set` 缓存）。
    Dci(PathBuf),
    /// 字节 DCI（运行时注册/内嵌；key 带来源前缀进 icon_sets 缓存）。
    DciBytes { key: String, bytes: Arc<Vec<u8>> },
    Svg { path: PathBuf, bytes: Arc<Vec<u8>> },
    Png { path: PathBuf, bytes: Arc<Vec<u8>> },
}

/// 全链未命中的名字告警去重（每名一次，避免热路径刷屏）。
fn warn_missing(name: &str) {
    static WARNED: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    let set = WARNED.get_or_init(|| Mutex::new(std::collections::HashSet::new()));
    if set.lock().unwrap().insert(name.to_string()) {
        log::warn!("DtkIcon: 图标 {name} 运行时/内嵌/系统链均未命中，渲染空盒子");
    }
}

impl ResolvedIcon {
    /// 字节图标 → 解析结果（key 前缀区分缓存来源）。
    fn from_bytes(icon_name: &str, source: &str, format: IconFormat, bytes: Arc<Vec<u8>>) -> Self {
        match format {
            IconFormat::Dci => Self::DciBytes {
                key: format!("{source}:{icon_name}"),
                bytes,
            },
            IconFormat::Svg => Self::Svg {
                path: PathBuf::from(format!("{source}:{icon_name}")),
                bytes,
            },
            IconFormat::Png => Self::Png {
                path: PathBuf::from(format!("{source}:{icon_name}")),
                bytes,
            },
        }
    }

    /// 解析优先级（T11）：运行时注册 > 系统链（Linux + DSG/bloom 默认开）
    /// > 内嵌 builtin（无系统主题平台的兜底）。
    pub fn resolve(icon_name: &str, theme: &str, size_pref: u32) -> Option<Self> {
        // 1) 运行时注册
        if let Some((format, bytes)) = crate::registry::lookup_runtime(icon_name) {
            let bytes = Arc::new(Vec::from(&bytes[..]));
            return Some(Self::from_bytes(icon_name, "runtime", format, bytes));
        }
        // 2) 系统图标链（仅 Linux；检测到 DSG/bloom 时默认开启，即 UOS/deepin）
        if crate::registry::system_icons_enabled() {
            if let Some(path) = find_dci_icon_file(icon_name, theme) {
                return Some(Self::Dci(path));
            }
            if let Some(path) = find_xdg_icon(icon_name, theme, size_pref) {
                let bytes = std::fs::read(&path).ok()?;
                let bytes = Arc::new(bytes);
                return Some(match path.extension().and_then(|e| e.to_str()) {
                    Some("svg") => Self::Svg { path, bytes },
                    _ => Self::Png { path, bytes },
                });
            }
        }
        // 3) 内嵌 builtin（bundled_icon_names 有序，二分）——无系统主题平台的兜底
        if let Ok(idx) = crate::bundled_icon_names().binary_search(&icon_name) {
            let asset = &crate::bundled_icons()[idx];
            let bytes = Arc::new(Vec::from(asset.bytes));
            return Some(Self::from_bytes(icon_name, "bundled", asset.format, bytes));
        }
        warn_missing(icon_name);
        None
    }
}

/// 已栅格化图标的缓存键。
///
/// 键必须覆盖**决定像素结果的全部输入**：
/// - `size_pref`：XDG 尺寸目录的解析结果（`resolved` 的键）；
/// - `requested` / `raster_size`：DCI 的 `pixmapScale` 与画布，或 SVG/PNG 的
///   目标位图边长（已含 dpr 取整）；
/// - `dark`：DCI 的 Light/Dark 模式（自定义主题名相同也不串味）；
/// - `binding`：实际参与着色的颜色（调色板/显式换色）。
///
/// 缓存 Value 是 `Arc<RenderImage>`：复用同一 Arc 也就复用了 gpui 的 ImageId
/// 与 GPU 纹理；若每帧新建 `RenderImage`（ImageId 自增），gpui 会每帧重新
/// 上传纹理，弱 GPU 上仅 PCIe 传输就足以让 30/60fps 重绘卡顿。
///
/// 颜色用 f64 通道的 `to_bits()` 参与键比较：主题调色板/显式换色一变即 miss，
/// 不需要额外的失效钩子。
#[derive(Clone, PartialEq, Eq, Hash)]
struct PixmapKey {
    name: SharedString,
    theme: SharedString,
    size_pref: u32,
    /// DCI：`round(logical size)`；SVG/PNG：目标物理边长。
    requested: u32,
    /// DCI：合成画布边长；SVG/PNG：目标物理边长。
    raster_size: u32,
    dark: bool,
    binding: ColorBinding,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum ColorBinding {
    /// DCI：四个角色色（`None` = 该角色不绑定）。
    Dci(DciPaletteKey),
    /// XDG SVG：ColorScheme 替换用的 Text/Highlight 两色。
    Svg { text: [u64; 4], highlight: [u64; 4] },
    /// PNG：无颜色输入（原样绘制）。
    None,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct DciPaletteKey {
    foreground: Option<[u64; 4]>,
    background: Option<[u64; 4]>,
    highlight_foreground: Option<[u64; 4]>,
    highlight: Option<[u64; 4]>,
}

fn color_bits(color: &DtkColor) -> [u64; 4] {
    [color.r.to_bits(), color.g.to_bits(), color.b.to_bits(), color.a.to_bits()]
}

impl DciPaletteKey {
    fn new(palette: &DciIconPalette) -> Self {
        Self {
            foreground: palette.foreground.as_ref().map(color_bits),
            background: palette.background.as_ref().map(color_bits),
            highlight_foreground: palette.highlight_foreground.as_ref().map(color_bits),
            highlight: palette.highlight.as_ref().map(color_bits),
        }
    }
}

/// 栅格化图标缓存上限（典型 16–48px 图标 <10MB；超出整表清空，避免无界增长）。
const MAX_ICON_PIXMAPS: usize = 1024;

/// 全局状态：主题名 + 三级缓存（解析结果 / DCI 图标集 / 栅格化图标）。
pub struct DtkIconState {
    pub theme_light: SharedString,
    pub theme_dark: SharedString,
    resolved: Mutex<HashMap<(String, String, u32), Option<Arc<ResolvedIcon>>>>,
    icon_sets: Mutex<HashMap<PathBuf, Result<Arc<IconSet>, Arc<String>>>>,
    pixmaps: Mutex<HashMap<PixmapKey, Option<Arc<RenderImage>>>>,
}

impl Global for DtkIconState {}

impl DtkIconState {
    pub fn init(cx: &mut App) {
        cx.set_global(Self {
            theme_light: SharedString::from(icon_theme_name(false)),
            theme_dark: SharedString::from(icon_theme_name(true)),
            resolved: Mutex::new(HashMap::new()),
            icon_sets: Mutex::new(HashMap::new()),
            pixmaps: Mutex::new(HashMap::new()),
        });
    }

    /// 覆盖亮暗主题名（跟随 DConfig / 窗口属性时由应用层调用）。
    pub fn set_icon_theme(cx: &mut App, light: &str, dark: &str) {
        let g = cx.global_mut::<Self>();
        g.theme_light = SharedString::from(light);
        g.theme_dark = SharedString::from(dark);
        g.resolved.lock().unwrap().clear();
        g.pixmaps.lock().unwrap().clear();
    }

    /// 取（或构建）已栅格化图标。构建在锁外进行，渲染线程并发 miss 时
    /// 最多重复一次光栅化，不阻塞其他图标的缓存命中。
    fn pixmap(
        &self,
        key: PixmapKey,
        build: impl FnOnce() -> Option<Arc<RenderImage>>,
    ) -> Option<Arc<RenderImage>> {
        if let Some(hit) = self.pixmaps.lock().unwrap().get(&key).cloned() {
            return hit;
        }
        let value = build();
        let mut cache = self.pixmaps.lock().unwrap();
        if cache.len() >= MAX_ICON_PIXMAPS {
            cache.clear();
        }
        cache.entry(key).or_insert(value).clone()
    }

    fn resolved(&self, name: &str, theme: &str, size: u32) -> Option<Arc<ResolvedIcon>> {
        let key = (name.to_string(), theme.to_string(), size);
        let mut cache = self.resolved.lock().unwrap();
        cache
            .entry(key)
            .or_insert_with(|| ResolvedIcon::resolve(name, theme, size).map(Arc::new))
            .clone()
    }

    fn icon_set(&self, path: &Path) -> Result<Arc<IconSet>, Arc<String>> {
        let mut cache = self.icon_sets.lock().unwrap();
        cache
            .entry(path.to_path_buf())
            .or_insert_with(|| {
                DciFile::from_file(path)
                    .map(|f| Arc::new(IconSet::from_dci(&f)))
                    .map_err(|e: DciError| Arc::new(e.to_string()))
            })
            .clone()
    }

    /// 字节 DCI 的 IconSet 缓存（key = "runtime:name"/"bundled:name" 伪路径）。
    fn icon_set_bytes(
        &self,
        key: &Path,
        bytes: Arc<Vec<u8>>,
    ) -> Result<Arc<IconSet>, Arc<String>> {
        let mut cache = self.icon_sets.lock().unwrap();
        cache
            .entry(key.to_path_buf())
            .or_insert_with(|| {
                DciFile::from_bytes(bytes.to_vec())
                    .map(|f| Arc::new(IconSet::from_dci(&f)))
                    .map_err(|e: DciError| Arc::new(e.to_string()))
            })
            .clone()
    }
}

// ---------- 图层合成（DDciIconPrivate::paint 的多 prior 层叠加） ----------

/// 按层合成一个 ScalableLayer 的全部 prior 层（动图层取首帧）。
pub fn composite_layers(
    scalable: &ScalableLayer,
    palette: Option<&DciIconPalette>,
) -> Option<Frame> {
    let mut painted: Vec<image::RgbaImage> = Vec::new();
    for layer in scalable.layers.values() {
        let frames = paint_layer(layer, palette, 1.0).ok()?;
        painted.push(frames.into_iter().next()?.image);
    }
    if painted.is_empty() {
        return None;
    }
    let (w, h) = painted
        .iter()
        .fold((0u32, 0u32), |(w, h), img| (w.max(img.width()), h.max(img.height())));
    let mut canvas = image::RgbaImage::new(w.max(1), h.max(1));
    for img in painted {
        let x = canvas.width().saturating_sub(img.width()) / 2;
        let y = canvas.height().saturating_sub(img.height()) / 2;
        image::imageops::overlay(&mut canvas, &img, x as i64, y as i64);
    }
    Some(Frame::new(canvas))
}

/// `DDciIconPrivate::paint` 的完整等价物：每层先按 `pixmapScale`
/// （KeepAspectRatio + Qt SmoothTransformation）缩放到画布，再居中叠加。
///
/// T58：Qt 在 `readImageData` 里**先缩放每一层**再 `drawImage` 合成；旧实现
/// 先按原生尺寸合成、最后一次缩放——多层图标（阴影层 + 主体层）会得到不同的
/// AA/叠色结果。`box_px` = `round((iconSize + 2×maxPaddings) × iconSize/节点尺寸 × dpr)`。
pub fn composite_layers_scaled(
    scalable: &ScalableLayer,
    palette: Option<&DciIconPalette>,
    box_px: u32,
) -> Option<Frame> {
    let box_px = box_px.max(1);
    let mut painted: Vec<image::RgbaImage> = Vec::new();
    for layer in scalable.layers.values() {
        let frames = paint_layer(layer, palette, 1.0).ok()?;
        let img = frames.into_iter().next()?.image;
        let (w, h) = (img.width(), img.height());
        let max_dim = w.max(h);
        if max_dim == 0 {
            continue;
        }
        // Qt：scaledSize = scaledSize.scaled(..., KeepAspectRatio)
        let s = box_px as f64 / max_dim as f64;
        let nw = ((w as f64) * s).round().max(1.0) as u32;
        let nh = ((h as f64) * s).round().max(1.0) as u32;
        painted.push(crate::render::resize_rgba(&img, nw, nh));
    }
    if painted.is_empty() {
        return None;
    }
    let mut canvas = image::RgbaImage::new(box_px, box_px);
    for img in painted {
        let x = canvas.width().saturating_sub(img.width()) / 2;
        let y = canvas.height().saturating_sub(img.height()) / 2;
        image::imageops::overlay(&mut canvas, &img, x as i64, y as i64);
    }
    Some(Frame::new(canvas))
}

// ---------- DtkIcon 元素 ----------

/// DTK 系统图标元素（`DDciIcon::fromTheme` + XDG 兜底的 GPUI 版本）。
#[derive(Clone, gpui_kit::IntoElement)]
pub struct DtkIcon {
    name: SharedString,
    size: Pixels,
    palette: Option<DciIconPalette>,
    color: Option<Hsla>,
}

impl DtkIcon {
    /// 空盒子占位（缺图标不崩溃；warn 在 resolve 层已做去重）。
    fn empty_icon(&self) -> AnyElement {
        div().w(self.size).h(self.size).into_any_element()
    }

    pub fn from_theme(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            size: px(16.),
            palette: None,
            color: None,
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    /// 当前图标查找名（DCI/XDG 资源名；a11y 标签回退用）。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 当前图标渲染尺寸（getter；builder 同名方法为 [`Self::size`]）。
    pub fn icon_size(&self) -> Pixels {
        self.size
    }

    /// DCI 调色板（Foreground/Background/HighlightForeground/Highlight）。
    /// 未设置时按 DTK `DDciIconEngine::dciPalettle()` 从当前主题调色板派生。
    pub fn palette(mut self, palette: DciIconPalette) -> Self {
        self.palette = Some(palette);
        self
    }

    /// 显式换色（仅 XDG SVG；对应 DTK `ColorScheme` 替换机制）。
    /// 缺省不改色：本机实测 DTK 的 XdgIconLoader::followColorScheme=false，
    /// XDG SVG 保持内嵌颜色（T58）。
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for DtkIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = cx.dtk_is_dark();
        let theme_name: SharedString = cx
            .try_global::<DtkIconState>()
            .map(|s| {
                if dark {
                    s.theme_dark.clone()
                } else {
                    s.theme_light.clone()
                }
            })
            .unwrap_or_else(|| SharedString::from(icon_theme_name(dark)));
        let size_pref = (f64::from(self.size) as u32).max(1);
        let dpr = window.scale_factor() as f64;
        let empty = || div().w(self.size).h(self.size).into_any_element();

        let Some(state) = cx.try_global::<DtkIconState>() else {
            return empty();
        };
        let Some(icon) = state.resolved(&self.name, &theme_name, size_pref) else {
            return empty();
        };

        match &*icon {
            ResolvedIcon::Svg { path, bytes } => {
                self.render_svg(path, state, bytes.clone(), &theme_name, size_pref, dark, dpr, cx)
            }
            ResolvedIcon::Png { bytes, .. } => {
                self.render_png(state, bytes.clone(), &theme_name, size_pref, dark, dpr)
            }
            ResolvedIcon::Dci(_) | ResolvedIcon::DciBytes { .. } => {
                // T11：路径 DCI 与字节 DCI（运行时/内嵌）共用同一渲染体，
                // 仅 IconSet 的获取方式不同（文件缓存 vs 字节伪路径缓存）。
                let icon_set = match &*icon {
                    ResolvedIcon::Dci(path) => state.icon_set(path),
                    ResolvedIcon::DciBytes { key, bytes } => {
                        state.icon_set_bytes(&PathBuf::from(key), bytes.clone())
                    }
                    _ => unreachable!("match 已收窄"),
                };
                let Ok(set) = icon_set else {
                    return empty();
                };
                let dci_theme = if dark { DciTheme::Dark } else { DciTheme::Light };
                // C++ DDciIcon::pixmap 用**逻辑** iconSize 匹配节点（不是物理像素）；
                // 节点尺寸再决定 pixmapScale 与画布。
                let requested = f64::from(self.size).round().max(1.0);
                let icon_size = requested as i32;
                // C++ toDciIconMode：QIcon Normal 优先，找不到再回退（mode 内置回退链）
                let entry = set
                    .try_match_node(icon_size, dci_theme, Mode::Normal, false, false)
                    .or_else(|| set.try_match_node(icon_size, dci_theme, Mode::Hover, false, false));
                let Some((node_size, entry)) = entry else {
                    return empty();
                };
                let Some(scalable) = IconSet::find_scalable_layer(entry, dpr) else {
                    return empty();
                };
                // DDciIconEngine::dciPalettle：Foreground=windowText、Background=window、
                // Highlight=highlight、HighlightForeground=highlightedText。
                // 未显式给 palette 时按此派生——符号图标（role 0 白色蒙版）才不会
                // 在浅色底上「白底白图」消失（T58）。
                let palette = self.palette.clone().or_else(|| {
                    let pal = cx.dtk_palette();
                    Some(DciIconPalette {
                        foreground: Some(pal.window_text()),
                        background: Some(pal.window()),
                        highlight_foreground: Some(pal.highlighted_text()),
                        highlight: Some(pal.highlight()),
                    })
                });
                // DDciIcon::image：imageSize = (iconSize + 2×maxPaddings) × pixmapScale，
                // pixmapScale = 请求尺寸 / 节点 iconSize；物理画布再 × dpr。
                let pixmap_scale = requested / node_size as f64;
                let canvas_logical =
                    (node_size as f64 + 2.0 * f64::from(entry.max_paddings)) * pixmap_scale;
                let box_px = (canvas_logical * dpr).round().max(1.0) as u32;
                // 栅格化结果按（名称/主题/解析尺寸/请求尺寸/画布/暗色/调色板）
                // 缓存并复用 Arc，否则每帧都重解码 WebP 图层 + 缩放 + 上传新纹理。
                let key = PixmapKey {
                    name: self.name.clone(),
                    theme: theme_name.clone(),
                    size_pref,
                    requested: requested as u32,
                    raster_size: box_px,
                    dark,
                    binding: match palette.as_ref() {
                        Some(palette) => ColorBinding::Dci(DciPaletteKey::new(palette)),
                        None => ColorBinding::None,
                    },
                };
                let Some(image) = state.pixmap(key, || {
                    let frame = composite_layers_scaled(scalable, palette.as_ref(), box_px)?;
                    Some(Arc::new(RenderImage::new(vec![
                        crate::render::to_gpui_frame(image::Frame::new(frame.into_buffer())),
                    ])))
                }) else {
                    return empty();
                };
                img(image)
                    .w(self.size)
                    .h(self.size)
                    .object_fit(ObjectFit::Contain)
                    .into_any_element()
            }
        }
    }

}


impl DtkIcon {
    /// SVG 渲染（T11 重构：字节来源统一；内嵌 SVG 走主题前景色）。
    fn render_svg(
        &self,
        path: &Path,
        state: &DtkIconState,
        bytes: Arc<Vec<u8>>,
        theme_name: &SharedString,
        size_pref: u32,
        dark: bool,
        dpr: f64,
        cx: &App,
    ) -> AnyElement {

        // 内嵌 SVG（Aurora Line, stroke=currentColor）默认按 DTK 窗口前景色着色：
        // 单套资产在亮/暗主题下各得一档颜色（不自带 fill，避免「亮底看不见」）。
        // 系统 XDG SVG 仍遵循 DTK followColorScheme=false：缺省原样渲染，
        // 只有显式 `.color()` 时才替换（ColorScheme style 或 currentColor）。
        let bundled = path.to_string_lossy().starts_with("bundled:");
        let scheme = self
            .color
            .map(|color| {
                let rgb = color.to_rgb();
                (
                    DtkColor::rgba(
                        f64::from(rgb.r),
                        f64::from(rgb.g),
                        f64::from(rgb.b),
                        f64::from(rgb.a),
                    ),
                    cx.dtk_palette().highlight(),
                )
            })
            .or_else(|| {
                if !bundled {
                    return None;
                }
                let pal = cx.dtk_palette();
                Some((pal.window_text(), pal.highlight()))
            });
        let target = ((f64::from(self.size)) * dpr).round().max(1.0) as u32;
        let key = PixmapKey {
            name: self.name.clone(),
            theme: theme_name.clone(),
            size_pref,
            requested: target,
            raster_size: target,
            dark,
            binding: match scheme.as_ref() {
                Some((text, highlight)) => ColorBinding::Svg {
                    text: color_bits(text),
                    highlight: color_bits(highlight),
                },
                None => ColorBinding::None,
            },
        };
        let image = state.pixmap(key, || {
            crate::render::rasterize_svg(
                &bytes,
                scheme.as_ref().map(|(text, highlight)| (text, highlight)),
                target,
            )
            .map(|frame| {
                Arc::new(RenderImage::new(vec![
                    crate::render::to_gpui_frame(frame),
                ]))
            })
        });
        match image {
            Some(image) => img(image)
                .w(self.size)
                .h(self.size)
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            None => self.empty_icon(),
        }
    }
    /// PNG 渲染（T11 重构：字节来源统一，正文与原分支一致）。
    fn render_png(
        &self,
        state: &DtkIconState,
        bytes: Arc<Vec<u8>>,
        theme_name: &SharedString,
        size_pref: u32,
        dark: bool,
        dpr: f64,
    ) -> AnyElement {

        let target = ((f64::from(self.size)) * dpr).round().max(1.0) as u32;
        let key = PixmapKey {
            name: self.name.clone(),
            theme: theme_name.clone(),
            size_pref,
            requested: target,
            raster_size: target,
            dark,
            binding: ColorBinding::None,
        };
        let image = state.pixmap(key, || {
            let frame = image::ImageReader::new(std::io::Cursor::new(&bytes[..]))
                .with_guessed_format()
                .map_err(|e| e.to_string())
                .and_then(|r| r.decode().map_err(|e| e.to_string()))
                .map(|d| {
                    // T35：PNG 兜底同样按请求尺寸 CPU 预缩放（同 DCI 路径）
                    image::Frame::new(crate::render::resize_rgba(&d.to_rgba8(), target, target))
                })
                .map(|f| crate::render::to_gpui_frame(f))
                .ok()?;
            Some(Arc::new(RenderImage::new(vec![frame])))
        });
        match image {
            Some(image) => img(image)
                .w(self.size)
                .h(self.size)
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            None => self.empty_icon(),
        }
    }

}

/// 查找链冒烟：真实系统能找到 bloom DCI 与 XDG SVG。
#[cfg(test)]
mod tests {
    use super::*;


    /// 无 bloom 的机器（CI ubuntu/macos/windows、非 deepin 环境）跳过真实系统
    /// 图标测试：跨平台一致性由内嵌包测试（bundled_manifest 等）覆盖，
    /// deepin 开发机不受影响仍全量跑。返回 true = 应跳过。
    fn skip_without_system_bloom() -> bool {
        fn has_dci(p: &Path) -> bool {
            // 目录存在且含 .dci（空目录/半安装状态同样按未安装处理）
            std::fs::read_dir(p)
                .map(|mut rd| rd.any(|e| e.ok().is_some_and(|e| e.path().extension().map(|x| x == "dci").unwrap_or(false))))
                .unwrap_or(false)
        }
        let ok = has_dci(Path::new("/usr/share/dsg/icons/bloom"))
            || std::fs::read_dir("/usr/share/icons/bloom")
                .map(|rd| rd.count() > 0)
                .unwrap_or(false);
        if !ok {
            eprintln!("skip: 系统未安装 bloom（真实图标链测试跳过）");
        }
        !ok
    }

    #[test]
    fn find_real_bloom_dci() {
        if skip_without_system_bloom() {
            return;
        }
        // 列出系统里真实存在的 .dci 文件名，验证降级链
        let dir = Path::new("/usr/share/dsg/icons/bloom");
        let Ok(rd) = std::fs::read_dir(dir) else {
            panic!("系统未安装 bloom");
        };
        let names: Vec<String> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let n = e.file_name().into_string().ok()?;
                n.strip_suffix(".dci").map(str::to_owned)
            })
            .collect();
        assert!(!names.is_empty());

        for name in names.iter().take(5) {
            let p = find_dci_icon_file(name, "bloom").expect("bloom 主题内必须命中");
            assert!(p.is_file(), "{p:?}");
            assert_eq!(p.parent().unwrap().file_name().unwrap(), "bloom");
        }
        // 不存在的名字必须 miss
        assert!(find_dci_icon_file("__no_such_icon_zz__", "bloom").is_none());
        // 非法名字
        assert!(find_dci_icon_file("", "bloom").is_none());
        assert!(find_dci_icon_file("../escape", "bloom").is_none());
    }

    #[test]
    fn find_xdg_svg_fallback() {
        if skip_without_system_bloom() {
            return;
        }
        // bloom XDG 主题里真实存在的 SVG（此前 ls 实测：actions/16/search.svg）
        let p = find_xdg_icon("search", "bloom", 16).expect("bloom XDG search.svg 应存在");
        assert_eq!(p.extension().and_then(|e| e.to_str()), Some("svg"));
        // 不存在 → hicolor → None
        assert!(find_xdg_icon("__no_such_icon_zz__", "bloom", 16).is_none());
    }

    #[test]
    fn find_xdg_icon_walks_inherits_chain() {
        // bloom-dark 自己没有 search.svg，但 Inherits=bloom,bloom-classic
        // → 必须沿继承链在 bloom 命中（深色模式系统图标不消失）
        if skip_without_system_bloom() {
            return;
        }
        let chain = xdg_theme_inherits_in(Path::new("/usr/share/icons"), "bloom-dark");
        assert_eq!(chain.first().map(String::as_str), Some("bloom-dark"));
        assert!(chain.contains(&"bloom".to_string()), "chain: {chain:?}");
        let p = find_xdg_icon("search", "bloom-dark", 16).expect("继承链应命中 bloom 的 search.svg");
        assert!(p.starts_with("/usr/share/icons/bloom/"), "{p:?}");
    }

    #[test]
    fn find_xdg_icon_walks_all_size_dirs() {
        // bloom/actions 的 visibility.svg 只在 24 目录；按 16 请求时必须继续
        // 尝试其它尺寸目录（Qt QIcon 同语义），而不是只查第一个 ≥16 的目录
        if skip_without_system_bloom() {
            return;
        }
        let p = find_xdg_icon("visibility", "bloom", 16).expect("应跨尺寸目录命中 visibility.svg");
        assert!(p.to_string_lossy().contains("24"), "{p:?}");
    }

    /// 临时目录造一棵最小 XDG 主题树（CI 无 bloom 也全量覆盖查找机制）。
    fn temp_dir_unique(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "dtk-icons-fixture-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn write_fixture(path: &Path, content: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn find_xdg_icon_in_fixture_walks_chain_sizes_hicolor() {
        let root = temp_dir_unique("xdg");
        // bloom-dark Inherits=bloom；bloom 只在 actions/24 放 search.svg
        //（按 16 请求 → 必须跨尺寸目录命中）
        write_fixture(&root.join("bloom-dark/index.theme"), b"[Icon Theme]\nInherits=bloom\n");
        write_fixture(&root.join("bloom/actions/24/search.svg"), b"<svg/>");
        // bloom 没有 view-hidden → 链尾 hicolor 兜底
        write_fixture(&root.join("hicolor/status/16/view-hidden.png"), b"png");

        let chain = xdg_theme_inherits_in(&root, "bloom-dark");
        assert_eq!(chain, vec!["bloom-dark".to_string(), "bloom".to_string()]);

        let p = find_xdg_icon_in(&root, "search", "bloom-dark", 16)
            .expect("继承链 + 跨尺寸目录应命中");
        assert!(p.ends_with("bloom/actions/24/search.svg"), "{p:?}");

        let p = find_xdg_icon_in(&root, "view-hidden", "bloom-dark", 16)
            .expect("hicolor 兜底应命中");
        assert!(p.ends_with("hicolor/status/16/view-hidden.png"), "{p:?}");

        assert!(find_xdg_icon_in(&root, "__no_such_icon_zz__", "bloom-dark", 16).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn resolution_chain_runtime_system_then_bundled() {
        // T11 优先级链：运行时注册 > 系统（检测到 bloom 时默认开）> 内嵌。
        // 测试固定关闭系统链验证内嵌/运行时；再按需验证系统优先。
        let _guard = crate::registry::SYSTEM_SWITCH_LOCK.lock().unwrap();
        let default = crate::registry::system_icons_enabled();
        crate::set_system_icons(false);

        let r = ResolvedIcon::resolve("search", "bloom", 16).expect("search 必须可解析");
        assert!(matches!(r, ResolvedIcon::Svg { .. }));
        // 系统链关闭时 "folder" 命中内嵌 Aurora Line SVG。
        let r = ResolvedIcon::resolve("folder", "bloom", 16).unwrap();
        let ResolvedIcon::Svg { path, .. } = &r else {
            panic!("folder 应命中内嵌 SVG");
        };
        assert!(path.to_string_lossy().contains("bundled"), "{path:?}");
        // 运行时注册覆盖内嵌同名项；注销后内嵌接管。
        crate::register_icon("folder", IconFormat::Svg, b"<svg/>".to_vec().into()).unwrap();
        let r = ResolvedIcon::resolve("folder", "bloom", 16).unwrap();
        let ResolvedIcon::Svg { path, .. } = &r else {
            panic!("folder 应命中运行时注册");
        };
        assert!(path.to_string_lossy().contains("runtime"), "{path:?}");
        crate::unregister_icon("folder");
        let r = ResolvedIcon::resolve("folder", "bloom", 16).unwrap();
        assert!(matches!(r, ResolvedIcon::Svg { .. }));
        // 未内嵌 + 系统链关闭 → None（渲染空盒子，warn_once 去重）。
        assert!(ResolvedIcon::resolve("zz-not-bundled-anywhere", "bloom", 16).is_none());

        // UOS/deepin 等有 bloom 的 Linux：系统链优先于内嵌。
        if cfg!(target_os = "linux") && !skip_without_system_bloom() {
            crate::set_system_icons(true);
            let r = ResolvedIcon::resolve("folder", "bloom", 16).expect("系统链应命中");
            match &r {
                ResolvedIcon::Dci(path) => assert!(!path.to_string_lossy().contains("bundled")),
                ResolvedIcon::Svg { path, .. } | ResolvedIcon::Png { path, .. } => {
                    assert!(!path.to_string_lossy().contains("bundled"), "{path:?}")
                }
                _ => panic!("系统链不应返回字节内嵌项"),
            }
        }
        crate::set_system_icons(default);
    }

    #[test]
    fn composite_layers_smoke() {
        // 用系统图标验证多 prior 层合成（至少有 1 层的图标）
        if skip_without_system_bloom() {
            return;
        }
        let dir = Path::new("/usr/share/dsg/icons/bloom");
        let Ok(rd) = std::fs::read_dir(dir) else { panic!() };
        for e in rd.filter_map(|e| e.ok()).take(20) {
            let Ok(dci) = DciFile::from_file(e.path()) else { continue };
            let set = IconSet::from_dci(&dci);
            if let Some(node) = set.nodes.first() {
                if let Some(entry) = node.entries.first() {
                    if let Some(scalable) = IconSet::find_scalable_layer(entry, 1.0) {
                        if let Some(frame) = composite_layers(scalable, None) {
                            assert!(frame.buffer().width() > 0);
                            return; // 一个成功即过
                        }
                    }
                }
            }
        }
        panic!("前 20 个系统图标均无法合成图层");
    }

    #[test]
    fn pixmap_cache_reuses_identical_arc() {
        let state = DtkIconState {
            theme_light: SharedString::from("bloom"),
            theme_dark: SharedString::from("bloom-dark"),
            resolved: Mutex::new(HashMap::new()),
            icon_sets: Mutex::new(HashMap::new()),
            pixmaps: Mutex::new(HashMap::new()),
        };
        let key = |binding| PixmapKey {
            name: SharedString::from("test"),
            theme: SharedString::from("bloom"),
            size_pref: 16,
            requested: 16,
            raster_size: 16,
            dark: false,
            binding,
        };
        let build = || {
            Some(Arc::new(RenderImage::new(vec![
                crate::render::to_gpui_frame(image::Frame::new(image::RgbaImage::new(1, 1))),
            ])))
        };
        let a = state.pixmap(key(ColorBinding::None), build).unwrap();
        // 第二次必须命中缓存（build 不应被调用），且返回同一个 Arc —— 这是
        // gpui 复用 GPU 纹理的前提。
        let b = state
            .pixmap(key(ColorBinding::None), || panic!("cache hit expected"))
            .unwrap();
        assert!(Arc::ptr_eq(&a, &b));

        // 颜色绑定不同 → 不同键（主题/调色板切换后不会命中旧像素）。
        let tinted = DciPaletteKey {
            foreground: Some([1, 2, 3, 4]),
            background: None,
            highlight_foreground: None,
            highlight: None,
        };
        let c = state.pixmap(key(ColorBinding::Dci(tinted)), build).unwrap();
        assert!(!Arc::ptr_eq(&a, &c));
    }
}
