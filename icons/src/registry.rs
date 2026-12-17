//! 图标注册表（T11）：运行时注册与解析优先级开关。
//!
//! 解析优先级（[`crate::lookup::ResolvedIcon::resolve`]）：
//! 1. **运行时注册**（应用扩展，最高优先级）
//! 2. **系统图标**（仅 Linux；检测到 DSG/bloom 时默认开启：UOS/deepin）
//! 3. **内嵌 builtin**（[`crate::bundled_icons`]，无系统主题平台的兜底）
//!
//! 进程级全局表（非 gpui Global）：图标与窗口生命周期解耦，
//! 注册后全局生效；测试用独立名字避免串扰。

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, OnceLock, RwLock};

use crate::IconFormat;

/// 注册失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IconError {
    /// 字节为空。
    EmptyBytes,
    /// 字节与声明格式不符（魔数校验）。
    BadFormat(String),
}

impl fmt::Display for IconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IconError::EmptyBytes => write!(f, "icon bytes 为空"),
            IconError::BadFormat(name) => write!(f, "icon {name} 字节与声明格式不符"),
        }
    }
}

impl std::error::Error for IconError {}

struct Registry {
    runtime: HashMap<String, (IconFormat, Arc<[u8]>)>,
    system_enabled: bool,
}

static REGISTRY: OnceLock<RwLock<Registry>> = OnceLock::new();

fn registry() -> &'static RwLock<Registry> {
    REGISTRY.get_or_init(|| {
        RwLock::new(Registry {
            runtime: HashMap::new(),
            system_enabled: system_theme_available(),
        })
    })
}

/// 系统图标主题是否可用：仅 Linux 且检测到 DSG DCI / bloom XDG 目录。
///
/// bloom 是 UOS/deepin 的图标主题（由 `deepin-icon-theme` 等包安装）；
/// 其他发行版没有这些目录，系统链自动落到内嵌 Aurora Line 集。
fn system_theme_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        cfg!(target_os = "linux")
            && (Path::new("/usr/share/dsg/icons/bloom").is_dir()
                || Path::new("/usr/share/icons/bloom").is_dir())
    })
}

/// 运行时注册图标（最高优先级，覆盖内嵌/系统同名项）。
///
/// 字节经格式魔数校验（DCI `DCI` / SVG `<` / PNG `\x89PNG`）；
/// 同名重复注册按覆盖处理（应用侧更新扩展图标）。
pub fn register_icon(
    name: impl Into<String>,
    format: IconFormat,
    bytes: Arc<[u8]>,
) -> Result<(), IconError> {
    let name = name.into();
    validate(&name, format, &bytes)?;
    registry()
        .write()
        .unwrap()
        .runtime
        .insert(name, (format, bytes));
    Ok(())
}

/// 注销运行时图标（内嵌/系统同名项恢复接管）。
pub fn unregister_icon(name: &str) {
    registry().write().unwrap().runtime.remove(name);
}

/// 系统图标链开关（默认值见 [`system_theme_available`]）。
///
/// 检测到 DSG/bloom 的 Linux（UOS/deepin）默认开启，其他平台默认关闭；
/// 应用可显式覆盖。仅 Linux 支持（DSG DCI → XDG SVG → pixmaps）；
/// 其他平台 `true` 是 no-op 并告警——Windows/macOS 没有对应目录约定，
/// 内嵌集合兜底。
pub fn set_system_icons(enabled: bool) {
    if enabled && !cfg!(target_os = "linux") {
        log::warn!("set_system_icons(true)：系统图标链仅 Linux 支持，本平台已忽略");
        return;
    }
    registry().write().unwrap().system_enabled = enabled;
}

/// 系统图标链是否生效（非 Linux 恒为 false）。
pub fn system_icons_enabled() -> bool {
    registry().read().unwrap().system_enabled && cfg!(target_os = "linux")
}

/// 跨模块测试串行锁：解析链测试与开关测试共享全局 registry。
#[cfg(test)]
pub(crate) static SYSTEM_SWITCH_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// 运行时表查询（解析链第一优先级）。
pub(crate) fn lookup_runtime(name: &str) -> Option<(IconFormat, Arc<[u8]>)> {
    registry().read().unwrap().runtime.get(name).cloned()
}

fn validate(name: &str, format: IconFormat, bytes: &[u8]) -> Result<(), IconError> {
    if bytes.is_empty() {
        return Err(IconError::EmptyBytes);
    }
    let magic_ok = match format {
        IconFormat::Dci => bytes.starts_with(b"DCI"),
        IconFormat::Svg => bytes
            .iter()
            .find(|b| !b.is_ascii_whitespace())
            .is_some_and(|b| *b == b'<'),
        IconFormat::Png => bytes.starts_with(&[0x89, b'P', b'N', b'G']),
    };
    if !magic_ok {
        return Err(IconError::BadFormat(name.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 独立测试名，避免并发测试与全局表串扰。
    const T_NAME: &str = "zz-registry-test-icon";
    const T_NAME_BAD: &str = "zz-registry-bad-bytes-icon";

    #[test]
    fn registry_register_lookup_unregister() {
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec();
        assert!(register_icon(T_NAME, IconFormat::Svg, svg.clone().into()).is_ok());
        let hit = lookup_runtime(T_NAME).expect("注册后可查");
        assert_eq!(hit.0, IconFormat::Svg);
        assert_eq!(&*hit.1, svg.as_slice());
        unregister_icon(T_NAME);
        assert!(lookup_runtime(T_NAME).is_none(), "注销后不可查");
    }

    #[test]
    fn registry_rejects_bad_bytes() {
        assert_eq!(
            register_icon(T_NAME_BAD, IconFormat::Dci, b"not-dci".to_vec().into()),
            Err(IconError::BadFormat(T_NAME_BAD.to_string()))
        );
        assert_eq!(
            register_icon(T_NAME_BAD, IconFormat::Png, Vec::new().into()),
            Err(IconError::EmptyBytes)
        );
        // SVG 前导空白容忍（XML 声明/换行）。
        assert!(register_icon(T_NAME_BAD, IconFormat::Svg, b"\n  <svg/>".to_vec().into()).is_ok());
        unregister_icon(T_NAME_BAD);
    }

    #[test]
    fn registry_system_switch_overrides_default() {
        let _guard = SYSTEM_SWITCH_LOCK.lock().unwrap();
        let default = system_icons_enabled();
        assert_eq!(default, system_theme_available() && cfg!(target_os = "linux"));
        set_system_icons(false);
        assert!(!system_icons_enabled());
        set_system_icons(true);
        assert_eq!(system_icons_enabled(), cfg!(target_os = "linux"));
        set_system_icons(default);
    }
}
