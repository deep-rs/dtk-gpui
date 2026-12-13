//! bridge::assets —— 自定义协议静态资源服务（M6/T9）。
//!
//! 前端源码构建产物（dist）经 wry 自定义协议加载：`dtkasset://localhost/<entry>`，
//! 页面同源下的 `assets/…` 由本模块按扩展名给 MIME；未命中且无扩展名的路径
//! 回退 `index.html`（SPA history 路由）。不用 `file://`：历史 lb-wry 的 IPC handler
//! 用页面 URI 构造 `http::Request`，`file://` 页面发 `window.ipc` 会 panic
//! （见 docs/portability.md §4）。
//!
//! 路径解析为纯逻辑（单测覆盖）：解码百分号 → 拒绝 `..`/绝对路径 → 拼根目录 →
//! canonicalize 后必须仍在根内（防符号链接逃逸）。

use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use wry::http::{Request, Response, StatusCode};

/// 自定义协议 scheme（小写、无保留字符）。
pub const ASSET_SCHEME: &str = "dtkasset";

/// 静态资源根：dist 目录 + 入口文件（相对根，如 `index.html`）。
#[derive(Clone, Debug)]
pub struct AssetServer {
    root: Arc<PathBuf>,
    entry: String,
}

impl AssetServer {
    /// `root` 须存在；`entry` 为相对 root 的入口（缺省 `index.html`）。
    pub fn new(root: impl Into<PathBuf>, entry: impl Into<String>) -> Self {
        Self {
            root: Arc::new(root.into()),
            entry: entry.into(),
        }
    }

    /// 初始加载 URL：`dtkasset://localhost/<entry>`。
    pub fn initial_url(&self) -> String {
        format!(
            "{ASSET_SCHEME}://localhost/{}",
            self.entry.trim_start_matches('/')
        )
    }

    /// 同源放行前缀（白名单用）。
    pub fn origin_prefix(&self) -> String {
        format!("{ASSET_SCHEME}://localhost/")
    }

    /// URL 路径 → 磁盘文件（纯逻辑，不做 IO；`None` = 越界/非法）。
    ///
    /// 空路径与 `/` 映射入口；未命中且无扩展名回退入口（SPA 路由）。
    pub fn resolve(&self, url_path: &str) -> Option<PathBuf> {
        let decoded = percent_decode(url_path)?;
        // `//…` 是 authority 形式而非资源路径，直接拒绝。
        if decoded.starts_with("//") {
            return None;
        }
        let relative = decoded.trim_start_matches('/');
        if relative.contains('\0') {
            return None;
        }
        if relative.is_empty() {
            return Some(self.root.join(&self.entry));
        }
        let candidate = Path::new(relative);
        if candidate.is_absolute()
            || candidate
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return None;
        }
        let mut path = self.root.join(candidate);
        if !path.is_file() {
            if path.extension().is_some() {
                return Some(path);
            }
            // SPA history 路由：`/settings` 之类无扩展名 → 入口文档。
            path = self.root.join(&self.entry);
        }
        Some(path)
    }

    /// wry 自定义协议处理：读文件并给 MIME；404/403 走状态码。
    pub fn respond(&self, request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
        let path = request.uri().path();
        let Some(file) = self.resolve(path) else {
            return response(
                StatusCode::FORBIDDEN,
                "text/plain; charset=utf-8",
                b"forbidden".to_vec(),
            );
        };
        let canonical_root = match std::fs::canonicalize(&*self.root) {
            Ok(root) => root,
            Err(_) => return not_found(),
        };
        let canonical_file = match std::fs::canonicalize(&file) {
            Ok(file) => file,
            Err(_) => return not_found(),
        };
        if !canonical_file.starts_with(&canonical_root) {
            return response(
                StatusCode::FORBIDDEN,
                "text/plain; charset=utf-8",
                b"forbidden".to_vec(),
            );
        }
        match std::fs::read(&canonical_file) {
            Ok(body) => response(StatusCode::OK, content_type_for(&canonical_file), body),
            Err(_) => not_found(),
        }
    }
}

fn not_found() -> Response<Cow<'static, [u8]>> {
    response(
        StatusCode::NOT_FOUND,
        "text/plain; charset=utf-8",
        b"not found".to_vec(),
    )
}

fn response(
    status: StatusCode,
    content_type: &'static str,
    body: Vec<u8>,
) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header("content-type", content_type)
        // 构建产物文件名带内容哈希；入口/未哈希资源仍按 no-cache 校验。
        .header("cache-control", "no-cache")
        .body(Cow::Owned(body))
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(b"internal error" as &'static [u8])))
}

/// 扩展名 → MIME（构建产物常见类型）。
pub fn content_type_for(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "wasm" => "application/wasm",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "pdf" => "application/pdf",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

/// `%XX` 解码；非法转义 → `None`（不猜测路径）。
fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                let hi = hex_digit(*bytes.get(index + 1)?)?;
                let lo = hex_digit(*bytes.get(index + 2)?)?;
                out.push(hi * 16 + lo);
                index += 3;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn initial_url_and_origin() {
        let server = AssetServer::new("/tmp/dist", "index.html");
        assert_eq!(server.initial_url(), "dtkasset://localhost/index.html");
        assert_eq!(server.origin_prefix(), "dtkasset://localhost/");
        assert_eq!(
            server.resolve("/"),
            Some(PathBuf::from("/tmp/dist/index.html"))
        );
        assert_eq!(
            server.resolve("/index.html"),
            Some(PathBuf::from("/tmp/dist/index.html"))
        );
    }

    #[test]
    fn nested_entry_url_spa_and_prefix() {
        // BitFun 式 dist 入口可能在子目录：URL/SPA 回退/同源前缀三层都要对。
        let server = AssetServer::new("/tmp/dist", "app/shell/index.html");
        assert_eq!(
            server.initial_url(),
            "dtkasset://localhost/app/shell/index.html"
        );
        assert_eq!(server.origin_prefix(), "dtkasset://localhost/");
        assert_eq!(
            server.resolve("/app/shell/index.html"),
            Some(PathBuf::from("/tmp/dist/app/shell/index.html"))
        );
        // 无扩展名未命中仍回退到嵌套入口（不是根 index.html）。
        assert_eq!(
            server.resolve("/settings/workspace"),
            Some(PathBuf::from("/tmp/dist/app/shell/index.html"))
        );
    }

    #[test]
    fn rejects_traversal_and_absolute_paths() {
        let server = AssetServer::new("/tmp/dist", "index.html");
        assert_eq!(server.resolve("/../etc/passwd"), None);
        assert_eq!(server.resolve("/assets/../../etc/passwd"), None);
        assert_eq!(server.resolve("/assets/%2e%2e/%2e%2e/etc/passwd"), None);
        assert_eq!(server.resolve("//etc/passwd"), None, "绝对路径");
        assert_eq!(server.resolve("/a%zz"), None, "非法转义");
    }

    #[test]
    fn rejects_null_bytes_raw_and_encoded() {
        // NUL 可截断路径（C 侧语义），原始与百分号编码形态都必须拒。
        let server = AssetServer::new("/tmp/dist", "index.html");
        assert_eq!(server.resolve("/index.html\0.evil"), None);
        assert_eq!(server.resolve("/index.html%00.css"), None);
        assert_eq!(server.resolve("/%00"), None);
    }

    #[test]
    fn uppercase_hex_traversal_rejected() {
        // hex 解码大小写不敏感，%2E 同样还原为 '.'——必须一并拒绝。
        let server = AssetServer::new("/tmp/dist", "index.html");
        assert_eq!(server.resolve("/assets/%2E%2E/secret"), None);
        assert_eq!(server.resolve("/%2E%2E/etc/passwd"), None);
    }

    #[test]
    fn empty_path_maps_to_entry() {
        // 协议 handler 也可能收到空 path（无尾斜杠的 origin 形式）。
        let server = AssetServer::new("/tmp/dist", "index.html");
        assert_eq!(
            server.resolve(""),
            Some(PathBuf::from("/tmp/dist/index.html"))
        );
    }

    #[test]
    fn percent_decodes_utf8_filenames() {
        // 构建产物可能含非 ASCII 文件名：%E4%BD%A0 = 你（UTF-8 三字节）。
        let server = AssetServer::new("/tmp/dist", "index.html");
        assert_eq!(
            server.resolve("/assets/%E4%BD%A0%E5%A5%BD.json"),
            Some(PathBuf::from("/tmp/dist/assets/你好.json"))
        );
    }

    #[test]
    fn respond_forbids_symlink_escape_and_bad_entry() {
        use wry::http::StatusCode;

        #[cfg(unix)]
        fn request(server: &AssetServer, path: &str) -> wry::http::StatusCode {
            let req = wry::http::Request::builder()
                .uri(format!("dtkasset://localhost{path}"))
                .body(Vec::new())
                .unwrap();
            server.respond(req).status()
        }

        let root = std::env::temp_dir().join(format!("dtkasset-sym-{}", std::process::id()));
        let _ = std::fs::create_dir_all(root.join("assets"));
        std::fs::write(root.join("index.html"), b"<html>ok</html>").unwrap();
        std::fs::write(root.join("assets/app.js"), b"1").unwrap();
        let secret = std::env::temp_dir().join(format!("dtkasset-secret-{}", std::process::id()));
        std::fs::write(&secret, b"top secret").unwrap();

        // 根内符号链接指向根外 → canonicalize 校验必须 403（穿越防线第二道）。
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&secret, root.join("assets/leak.js")).unwrap();
            std::os::unix::fs::symlink(root.join("assets/app.js"), root.join("assets/alias.js"))
                .unwrap();
            let server = AssetServer::new(&root, "index.html");
            assert_eq!(
                request(&server, "/assets/alias.js"),
                StatusCode::OK,
                "根内符号链接应放行"
            );
            assert_eq!(
                request(&server, "/assets/leak.js"),
                StatusCode::FORBIDDEN,
                "根外符号链接必须拒"
            );
        }

        // 入口本身带 ..（宿主侧配置错误）→ canonical 越界 → 403。
        let evil = AssetServer::new(&root, "../secret.html");
        std::fs::write(root.parent().unwrap().join("secret.html"), b"outside").unwrap();
        let req = wry::http::Request::builder()
            .uri("dtkasset://localhost/")
            .body(Vec::new())
            .unwrap();
        assert_eq!(evil.respond(req).status(), StatusCode::FORBIDDEN);

        // 根目录不存在 → 404（canonicalize 失败路径）。
        let missing = AssetServer::new("/tmp/dtkasset-no-such-root", "index.html");
        let req = wry::http::Request::builder()
            .uri("dtkasset://localhost/index.html")
            .body(Vec::new())
            .unwrap();
        assert_eq!(missing.respond(req).status(), StatusCode::NOT_FOUND);

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_file(&secret);
        let _ = std::fs::remove_file(root.parent().unwrap().join("secret.html"));
    }

    #[test]
    fn maps_entry_and_spa_fallback() {
        let root = std::env::temp_dir().join(format!("dtkasset-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(root.join("assets"));
        std::fs::write(root.join("index.html"), b"<html></html>").unwrap();
        std::fs::write(root.join("assets/app.js"), b"console.log(1)").unwrap();
        let server = AssetServer::new(&root, "index.html");
        assert_eq!(
            server.resolve("/assets/app.js"),
            Some(root.join("assets/app.js"))
        );
        // 无扩展名未命中 → SPA 回退入口。
        assert_eq!(
            server.resolve("/settings/workspace"),
            Some(root.join("index.html"))
        );
        // 有扩展名未命中 → 原样（respond 给 404）。
        assert_eq!(
            server.resolve("/assets/missing.js"),
            Some(root.join("assets/missing.js"))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn mime_by_extension() {
        assert_eq!(
            content_type_for(Path::new("a.html")),
            "text/html; charset=utf-8"
        );
        assert_eq!(
            content_type_for(Path::new("a.js")),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(
            content_type_for(Path::new("a.mjs")),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(
            content_type_for(Path::new("a.css")),
            "text/css; charset=utf-8"
        );
        assert_eq!(content_type_for(Path::new("a.woff2")), "font/woff2");
        assert_eq!(content_type_for(Path::new("a.wasm")), "application/wasm");
        assert_eq!(
            content_type_for(Path::new("a.unknown")),
            "application/octet-stream"
        );
    }
}
