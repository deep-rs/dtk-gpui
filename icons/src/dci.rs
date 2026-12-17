//! DCI 容器格式解析（只读）。
//!
//! 逐行对照 `~/work/repo/dde/dtkcore/src/dci/ddcifile.cpp`：
//! - 头部：magic `"DCI"`3B + `0x00` 填充、version 1B（=1）、fileCount 3B 小端
//! - 节点元数据固定 72B：type 1B + name UTF-8 63B（`\0` 结尾填充）+ dataSize 8B 小端
//! - FileType：File=1、Directory=2、Symlink=3（`ddcifile.h` L33-38）
//! - Directory 的子节点区 = `[start, start + dataSize)`，读取器以
//!   `end = start + dataSize - 1` 做循环边界（镜像 C++ 的 -1 语义）
//! - File/Symlink 的 data 紧跟元数据；Symlink 的 data 是目标路径 UTF-8
//! - 同目录子节点按名字排序（写侧保证；读侧不校验）
//! - 路径键以 `/` 开头；根为 `/`；`list()` 返回带目录前缀的全路径

use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;

const MAGIC: &[u8; 3] = b"DCI";
const VERSION: u8 = 1;
const MAGIC_SIZE: usize = 4;
const VERSION_SIZE: usize = 1;
const FILE_COUNT_SIZE: usize = 3;
const FILE_TYPE_SIZE: usize = 1;
const FILE_NAME_SIZE: usize = 63;
const FILE_DATA_SIZE: usize = 8;
const HEADER_SIZE: usize = MAGIC_SIZE + VERSION_SIZE + FILE_COUNT_SIZE;

/// 节点类型（`DDciFile::FileType`，字节值 File=1/Directory=2/Symlink=3）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileType {
    File,
    Directory,
    Symlink,
}

impl FileType {
    fn from_byte(b: u8) -> Option<Self> {
        match b {
            1 => Some(Self::File),
            2 => Some(Self::Directory),
            3 => Some(Self::Symlink),
            _ => None,
        }
    }
}

#[derive(Debug)]
struct Node {
    name: String,
    kind: FileType,
    parent: Option<usize>,
    /// File/Symlink：raw 内数据区间；Directory：子节点已消费区间（调试用）
    data: Range<usize>,
    children: Vec<usize>,
}

/// 解析错误（对照 C++ 的 setErrorString 分支）。
#[derive(Debug, PartialEq)]
pub enum DciError {
    BadMagic(String),
    UnsupportedVersion(u8),
    InvalidFileCount,
    InvalidFileName { offset: usize },
    InvalidFileType { offset: usize, byte: u8 },
    DataSizeMismatch { path: String },
    Truncated { expected: usize, actual: usize },
    ChildCountMismatch { expected: usize, actual: usize },
}

impl std::fmt::Display for DciError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadMagic(v) => write!(f, "Expect value is \"DCI\", but actually value is \"{v}\""),
            Self::UnsupportedVersion(v) => write!(f, "Not supported version: {v}"),
            Self::InvalidFileCount => write!(f, "Invalid file count"),
            Self::InvalidFileName { offset } => {
                write!(f, "Invalid file name, the data offset: {offset}")
            }
            Self::InvalidFileType { offset, byte } => {
                write!(f, "Invalid file type: {byte} (offset {offset})")
            }
            Self::DataSizeMismatch { path } => write!(f, "Invalid data size of \"{path}\" file"),
            Self::Truncated { expected, actual } => {
                write!(f, "Truncated: expect {expected} bytes, actual {actual}")
            }
            Self::ChildCountMismatch { expected, actual } => {
                write!(f, "Header file count {expected} != root children {actual}")
            }
        }
    }
}

impl std::error::Error for DciError {}

/// 已解析的 DCI 文件（只读视图）。
#[derive(Debug)]
pub struct DciFile {
    raw: Vec<u8>,
    version: u8,
    nodes: Vec<Node>,
    paths: HashMap<String, usize>,
}

impl DciFile {
    /// 从字节流解析。
    pub fn from_bytes(raw: Vec<u8>) -> Result<Self, DciError> {
        if raw.len() < HEADER_SIZE {
            return Err(DciError::Truncated {
                expected: HEADER_SIZE,
                actual: raw.len(),
            });
        }
        if &raw[..3] != MAGIC {
            return Err(DciError::BadMagic(
                String::from_utf8_lossy(&raw[..3]).into_owned(),
            ));
        }
        let version = raw[MAGIC_SIZE];
        if version != VERSION {
            return Err(DciError::UnsupportedVersion(version));
        }
        let file_count = (raw[MAGIC_SIZE + VERSION_SIZE] as usize)
            | ((raw[MAGIC_SIZE + VERSION_SIZE + 1] as usize) << 8)
            | ((raw[MAGIC_SIZE + VERSION_SIZE + 2] as usize) << 16);
        if file_count == 0 {
            return Err(DciError::InvalidFileCount);
        }

        let total = raw.len() as i64;
        let mut nodes = vec![Node {
            name: String::new(),
            kind: FileType::Directory,
            parent: None,
            data: 0..0,
            children: Vec::new(),
        }];
        let mut paths: HashMap<String, usize> = HashMap::new();
        paths.insert("/".to_string(), 0);

        let mut offset = HEADER_SIZE;
        load_directory(&raw, &mut nodes, &mut paths, 0, &mut offset, total - 1)?;

        let root_children = nodes[0].children.len();
        if file_count != root_children {
            return Err(DciError::ChildCountMismatch {
                expected: file_count,
                actual: root_children,
            });
        }

        Ok(Self {
            raw,
            version,
            nodes,
            paths,
        })
    }

    /// 从文件路径读取并解析。
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, DciError> {
        let raw = std::fs::read(path).map_err(|_| DciError::Truncated {
            expected: HEADER_SIZE,
            actual: 0,
        })?;
        Self::from_bytes(raw)
    }

    pub fn version(&self) -> u8 {
        self.version
    }

    /// 路径是否存在（含目录与 symlink）。
    pub fn exists(&self, path: &str) -> bool {
        self.paths.contains_key(path)
    }

    /// 节点类型；不存在返回 None。
    pub fn kind(&self, path: &str) -> Option<FileType> {
        self.paths.get(path).map(|&i| self.nodes[i].kind)
    }

    /// `list(dir)`：子节点全路径列表（C++ `onlyFileName=false` 语义）。
    pub fn list(&self, dir: &str) -> Vec<String> {
        match self.paths.get(dir) {
            Some(&i) if self.nodes[i].kind == FileType::Directory => {
                let base = if dir == "/" { String::new() } else { dir.to_string() };
                self.nodes[i]
                    .children
                    .iter()
                    .map(|&c| format!("{}/{}", base, self.nodes[c].name))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// `list(dir, onlyFileName=true)`。
    pub fn list_names(&self, dir: &str) -> Vec<String> {
        match self.paths.get(dir) {
            Some(&i) if self.nodes[i].kind == FileType::Directory => self.nodes[i]
                .children
                .iter()
                .map(|&c| self.nodes[c].name.clone())
                .collect(),
            _ => Vec::new(),
        }
    }

    /// File 节点原始数据（不解析 symlink）。
    pub fn data(&self, path: &str) -> Option<&[u8]> {
        self.paths
            .get(path)
            .map(|&i| &self.raw[self.nodes[i].data.clone()])
    }

    /// `dataRef(filePath)`：symlink 递归取目标数据（带环防护）。
    pub fn data_ref(&self, path: &str) -> Option<&[u8]> {
        let mut current = path.to_string();
        for _ in 0..16 {
            let idx = *self.paths.get(&current)?;
            let node = &self.nodes[idx];
            match node.kind {
                FileType::Symlink => {
                    current = self.symlink_target(&current, false)?;
                }
                _ => return Some(&self.raw[node.data.clone()]),
            }
        }
        None
    }

    /// `symlinkTarget(path, originData)`：originData=true 返回原始记录串，
    /// 否则返回解析后的绝对路径（`../` `./` 前缀按 C++ linkPath 语义消解）。
    pub fn symlink_target(&self, path: &str, origin_data: bool) -> Option<String> {
        let idx = *self.paths.get(path)?;
        let node = &self.nodes[idx];
        if node.kind != FileType::Symlink {
            return None;
        }
        let raw = String::from_utf8(self.raw[node.data.clone()].to_vec()).ok()?;
        if origin_data {
            return Some(raw);
        }
        if raw.starts_with('/') {
            return Some(raw);
        }
        // 相对路径：从 symlink 的父目录开始，../ 上跳、./ 跳过
        let mut base_idx = node.parent?;
        let mut rest = raw.as_str();
        loop {
            if let Some(r) = rest.strip_prefix("../") {
                rest = r;
                base_idx = self.nodes[base_idx].parent?;
            } else if let Some(r) = rest.strip_prefix("./") {
                rest = r;
            } else {
                break;
            }
        }
        let base = self.node_path(base_idx);
        Some(if base == "/" {
            format!("/{rest}")
        } else {
            format!("{base}/{rest}")
        })
    }

    fn node_path(&self, idx: usize) -> String {
        if idx == 0 {
            return "/".to_string();
        }
        let mut parts = Vec::new();
        let mut cur = idx;
        while cur != 0 {
            parts.push(self.nodes[cur].name.clone());
            cur = self.nodes[cur].parent.unwrap_or(0);
        }
        parts.reverse();
        format!("/{}", parts.join("/"))
    }
}

fn load_directory(
    raw: &[u8],
    nodes: &mut Vec<Node>,
    paths: &mut HashMap<String, usize>,
    parent: usize,
    offset: &mut usize,
    end: i64,
) -> Result<(), DciError> {
    while (*offset as i64) < end {
        let o = *offset;
        if o + FILE_TYPE_SIZE + FILE_NAME_SIZE + FILE_DATA_SIZE > raw.len() {
            return Err(DciError::Truncated {
                expected: o + FILE_META_SIZE_TOTAL,
                actual: raw.len(),
            });
        }
        let kind_byte = raw[o];
        let kind = FileType::from_byte(kind_byte).ok_or(DciError::InvalidFileType {
            offset: o,
            byte: kind_byte,
        })?;
        *offset += FILE_TYPE_SIZE;

        // 名字：从 type 后找 \0（C++ 语义：长度 1..=62）
        let name_len = raw[*offset..].iter().position(|&b| b == 0);
        let name_len = match name_len {
            Some(l) if l >= 1 && l < FILE_NAME_SIZE => l,
            _ => return Err(DciError::InvalidFileName { offset: *offset }),
        };
        let name = String::from_utf8_lossy(&raw[*offset..*offset + name_len]).into_owned();
        *offset += FILE_NAME_SIZE;

        let data_size = i64::from_le_bytes(raw[*offset..*offset + FILE_DATA_SIZE].try_into().unwrap());
        *offset += FILE_DATA_SIZE;

        let idx = nodes.len();
        nodes.push(Node {
            name: name.clone(),
            kind,
            parent: Some(parent),
            data: 0..0,
            children: Vec::new(),
        });
        nodes[parent].children.push(idx);

        let parent_path = node_path_from(nodes, parent);
        let path = if parent_path == "/" {
            format!("/{name}")
        } else {
            format!("{parent_path}/{name}")
        };
        paths.insert(path.clone(), idx);

        match kind {
            FileType::Directory => {
                let region_start = *offset;
                // C++：子目录循环 end = start + dataSize - 1
                load_directory(
                    raw,
                    nodes,
                    paths,
                    idx,
                    offset,
                    region_start as i64 + data_size - 1,
                )?;
                nodes[idx].data = region_start..*offset;
            }
            FileType::File | FileType::Symlink => {
                if data_size < 0 {
                    return Err(DciError::DataSizeMismatch { path });
                }
                let start = *offset;
                let stop = start + data_size as usize;
                if stop > raw.len() {
                    return Err(DciError::DataSizeMismatch { path });
                }
                *offset = stop;
                nodes[idx].data = start..stop;
            }
        }
    }
    Ok(())
}

const FILE_META_SIZE_TOTAL: usize = FILE_TYPE_SIZE + FILE_NAME_SIZE + FILE_DATA_SIZE;

fn node_path_from(nodes: &[Node], mut idx: usize) -> String {
    if idx == 0 {
        return "/".to_string();
    }
    let mut parts = Vec::new();
    while idx != 0 {
        parts.push(nodes[idx].name.clone());
        idx = nodes[idx].parent.unwrap_or(0);
    }
    parts.reverse();
    format!("/{}", parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 系统里任意一个 bloom .dci（dci-icon-theme 打包产物）
    /// 无 bloom 的机器跳过（同 lookup::skip_without_system_bloom）。
    fn skip_without_system_bloom() -> bool {
        let ok = std::fs::read_dir("/usr/share/dsg/icons/bloom")
            .map(|mut rd| rd.any(|e| e.ok().is_some_and(|e| e.path().extension().map(|x| x == "dci").unwrap_or(false))))
            .unwrap_or(false);
        if !ok {
            eprintln!("skip: 系统未安装 bloom（真实图标链测试跳过）");
        }
        !ok
    }

    fn any_system_dci() -> Vec<std::path::PathBuf> {
        let mut v: Vec<_> = std::fs::read_dir("/usr/share/dsg/icons/bloom")
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().map(|x| x == "dci").unwrap_or(false))
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }

    #[test]
    fn parse_system_dci_tree() {
        if skip_without_system_bloom() {
            return;
        }
        let files = any_system_dci();
        assert!(!files.is_empty(), "系统未安装 /usr/share/dsg/icons/bloom");
        let path = &files[0];
        let dci = DciFile::from_file(path).expect("系统 .dci 必须可解析");
        assert_eq!(dci.version(), 1);

        // 根下是数字尺寸目录（如 /96 /256）
        let root = dci.list("/");
        assert!(!root.is_empty());
        assert!(
            root.iter().all(|p| dci.kind(p) == Some(FileType::Directory)),
            "根下应全为尺寸目录: {root:?}"
        );

        // 递归找到尺寸目录 → mode.theme 目录 → scale 目录 → 分层文件
        let size_dir = &root[0];
        let modes = dci.list(size_dir);
        assert!(
            modes.iter().any(|m| m.contains("normal.light")),
            "应存在 normal.light: {modes:?}"
        );
        // 全树遍历：任意 File 节点的 data 可取出（webp/图层数据）
        let mut found_file = false;
        let mut stack = vec![size_dir.clone()];
        while let Some(dir) = stack.pop() {
            for f in dci.list(&dir) {
                match dci.kind(&f) {
                    Some(FileType::Directory) => stack.push(f),
                    Some(FileType::File) => {
                        let d = dci.data(&f).expect("file data");
                        assert!(!d.is_empty(), "{f} 数据为空");
                        found_file = true;
                    }
                    _ => {}
                }
            }
        }
        assert!(found_file, "未找到任何 File 节点");
    }

    #[test]
    fn data_ref_and_symlinks() {
        // symlink 遍历语义只有真实 bloom 打包产物能覆盖，无 bloom 跳过
        // （合成的相对路径消解见 synthetic_dci_roundtrip_semantics）。
        if skip_without_system_bloom() {
            return;
        }
        let files = any_system_dci();
        let path = &files[0];
        let dci = DciFile::from_file(path).unwrap();

        // 收集所有 symlink（bloom 打包时别名用 symlink 实现）
        let mut symlinks = Vec::new();
        let mut stack = vec![String::from("/")];
        let mut visited = 0;
        while let Some(dir) = stack.pop() {
            visited += 1;
            assert!(visited < 100_000, "遍历异常");
            for p in dci.list(&dir) {
                match dci.kind(&p) {
                    Some(FileType::Directory) => stack.push(p),
                    Some(FileType::Symlink) => symlinks.push(p),
                    _ => {}
                }
            }
        }

        if symlinks.is_empty() {
            // 该图标没有 symlink：至少验证 data_ref 对普通文件可用
            let mut stack = vec![String::from("/")];
            while let Some(dir) = stack.pop() {
                for p in dci.list(&dir) {
                    match dci.kind(&p) {
                        Some(FileType::Directory) => stack.push(p),
                        Some(FileType::File) => {
                            assert!(dci.data_ref(&p).is_some());
                            return;
                        }
                        _ => {}
                    }
                }
            }
            panic!("未找到 File 节点");
        }

        for s in &symlinks {
            let target = dci.symlink_target(s, true).expect("原始 target");
            assert!(!target.is_empty());
            let resolved = dci.symlink_target(s, false).expect("解析 target");
            assert!(resolved.starts_with('/'), "解析后应为绝对路径: {resolved}");
            assert!(
                dci.exists(&resolved),
                "解析目标必须存在: {s} -> {resolved}（原始 {target}）"
            );
            assert!(dci.data_ref(s).is_some(), "data_ref 应解析 symlink");
        }
    }

    #[test]
    fn rejects_bad_magic_and_version() {
        // 内嵌集全部是 Aurora Line 原创 SVG，不再提供真实
        // DCI 样本；这里用最小 8 字节 DCI 头做翻转实验（版本号在 offset 4）。
        let mut raw = [b'D', b'C', b'I', 0, 1, 0, 0, 0];
        assert_eq!(
            DciFile::from_bytes(b"NOPE".to_vec()).unwrap_err(),
            DciError::Truncated { expected: 8, actual: 4 }
        );
        raw[0] = b'X';
        assert!(matches!(
            DciFile::from_bytes(raw.to_vec()),
            Err(DciError::BadMagic(_))
        ));
        raw[0] = b'D';
        raw[4] = 2;
        assert_eq!(
            DciFile::from_bytes(raw.to_vec()).unwrap_err(),
            DciError::UnsupportedVersion(2)
        );
    }

    #[test]
    fn synthetic_dci_roundtrip_semantics() {
        // 手工构造一个最小 DCI：root 下 1 个尺寸目录 /256，内含 normal.light/1.webp
        let mut buf: Vec<u8> = Vec::new();
        buf.extend_from_slice(b"DCI\0");
        buf.push(1); // version
        buf.extend_from_slice(&[1, 0, 0]); // fileCount = 1（根下 1 个子节点）

        // /256 目录节点
        buf.push(2u8); // Directory
        let mut name = b"256".to_vec();
        name.resize(FILE_NAME_SIZE - 1, 0);
        buf.extend_from_slice(&name);
        buf.push(0); // 补足 63B 名字
        // 子区大小稍后回填（8B LE）
        let size_pos = buf.len();
        buf.extend_from_slice(&[0u8; 8]);

        // /256/normal.light 目录
        buf.push(2u8);
        let mut name = b"normal.light".to_vec();
        name.resize(FILE_NAME_SIZE - 1, 0);
        buf.extend_from_slice(&name);
        buf.push(0);
        let size_pos2 = buf.len();
        buf.extend_from_slice(&[0u8; 8]);

        // /256/normal.light/1.webp 文件
        buf.push(1u8); // File
        let mut name = b"1.webp".to_vec();
        name.resize(FILE_NAME_SIZE - 1, 0);
        buf.extend_from_slice(&name);
        buf.push(0);
        let content: &[u8] = b"RIFFxxxxWEBP";
        buf.extend_from_slice(&(content.len() as i64).to_le_bytes());
        buf.extend_from_slice(content);

        // /256/normal.light/alias.webp：Symlink 节点，data = 相对目标路径
        // （bloom 打包别名即此形态；验证 symlinkTarget/dataRef 的相对消解）
        buf.push(3u8); // Symlink
        let mut name = b"alias.webp".to_vec();
        name.resize(FILE_NAME_SIZE - 1, 0);
        buf.extend_from_slice(&name);
        buf.push(0);
        let target: &[u8] = b"1.webp";
        buf.extend_from_slice(&(target.len() as i64).to_le_bytes());
        buf.extend_from_slice(target);

        let dir2_end = buf.len() as i64;
        // 回填 normal.light 的 dataSize（子区字节数）
        let inner: i64 = dir2_end - (size_pos2 + 8) as i64;
        buf[size_pos2..size_pos2 + 8].copy_from_slice(&inner.to_le_bytes());
        let dir1_end = buf.len() as i64;
        let outer: i64 = dir1_end - (size_pos + 8) as i64;
        buf[size_pos..size_pos + 8].copy_from_slice(&outer.to_le_bytes());

        let dci = DciFile::from_bytes(buf).expect("合成 DCI 必须可解析");
        assert_eq!(dci.list("/"), vec!["/256"]);
        assert_eq!(dci.list("/256"), vec!["/256/normal.light"]);
        assert_eq!(dci.list_names("/256"), vec!["normal.light"]);
        assert_eq!(
            dci.data("/256/normal.light/1.webp"),
            Some(&b"RIFFxxxxWEBP"[..])
        );

        // symlink 语义（无 bloom 机器的覆盖来源）
        let alias = "/256/normal.light/alias.webp";
        assert_eq!(
            dci.symlink_target(alias, true),
            Some("1.webp".to_string()),
            "originData=true 返回原始记录串"
        );
        assert_eq!(
            dci.symlink_target(alias, false),
            Some("/256/normal.light/1.webp".to_string()),
            "相对目标按父目录消解为绝对路径"
        );
        assert_eq!(
            dci.data_ref(alias),
            Some(&b"RIFFxxxxWEBP"[..]),
            "dataRef 穿透 symlink 取目标数据"
        );
        assert!(
            dci.symlink_target("/256/normal.light/1.webp", true).is_none(),
            "非 symlink 节点不得返回 target"
        );
    }
}
