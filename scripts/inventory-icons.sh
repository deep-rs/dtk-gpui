#!/usr/bin/env bash
# 图标引用清单 / 许可证 / 预算审计（T9）。
#
# 扫描 widgets/gallery 的图标引用：
#   1. DtkIcon::from_theme("...") 字面量
#   2. inputs 等模块的 `const ICON_*: &str = "..."`
#   3. filedialog::entry_icon_name 的文件类型映射表（`=> "name"`）
# 逐名在系统 bloom（DCI：$DSG_DATA_DIRS/icons/bloom；XDG SVG：/usr/share/icons/bloom）
# 定位来源，生成：
#   - icons/assets/MANIFEST.json  （T10 内嵌包的真值清单：name/format/file/source/license/sha256）
#   - docs/icon-assets.md         （审计报告：清单 + 许可证 + 体积预算）
# 退出码：引用全定位成功 0；有 missing 仍 0（报告标注，由 T10/T12 补齐），
# 但引用扫描为空（脚本失效）时 1。
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

# 2026-12-03：内嵌集曾从 bloom(GPL-2+) 换成 Lucide(ISC) 精选；
# 2026-12-17 起统一为 Aurora Line 原创图标集（MIT），本脚本仅留作历史审计。
# 本脚本仅保留 bloom 时代的审计能力；默认拒绝用系统 bloom 覆盖当前
# 非 GPL manifest，确需重跑 bloom 审计时显式传 --bloom。
if [[ "${1:-}" != "--bloom" ]] && ! grep -q '"license": "GPL-2+"' icons/assets/MANIFEST.json 2>/dev/null; then
    echo "inventory-icons: 当前 MANIFEST 不是 bloom（GPL-2+），拒绝覆盖；如确需重跑 bloom 审计加 --bloom" >&2
    exit 2
fi

mkdir -p docs icons/assets

python3 - <<'PYEOF'
import hashlib
import json
import os
import re
import subprocess
from pathlib import Path

ROOT = Path(".")
SRC_DIRS = ["widgets/src", "gallery/src"]
DSG = os.environ.get("DSG_DATA_DIRS", "/usr/share/dsg")
BLOOM_DCI = Path(DSG) / "icons" / "bloom"
BLOOM_XDG = Path("/usr/share/icons/bloom")

pat_from_theme = re.compile(r'from_theme\(\s*"([^"]+)"')
pat_const = re.compile(r'const ICON_[A-Z_]+\s*:\s*&str\s*=\s*"([^"]+)"')
pat_fdialog = re.compile(r'=>\s*"([a-z0-9-]+)"')

names: set[str] = set()
for d in SRC_DIRS:
    for f in Path(d).rglob("*.rs"):
        text = f.read_text(encoding="utf-8", errors="replace")
        names.update(pat_from_theme.findall(text))
        names.update(pat_const.findall(text))
        if f.name == "filedialog.rs":
            m = re.search(
                r"pub fn entry_icon_name.*?^\}", text, re.S | re.M
            )
            if m:
                names.update(pat_fdialog.findall(m.group(0)))
names = {n for n in names if re.fullmatch(r"[a-z0-9][a-z0-9-]*", n)}
assert names, "图标引用扫描为空——扫描模式失效"

def find_dci(name):
    p = BLOOM_DCI / f"{name}.dci"
    return p if p.exists() else None

def find_xdg(name):
    if not BLOOM_XDG.exists():
        return None
    hits = sorted(BLOOM_XDG.rglob(f"{name}.svg"))
    return hits[0] if hits else None

entries = []
missing = []
for name in sorted(names):
    dci = find_dci(name)
    xdg = find_xdg(name)
    if dci:
        src, fmt = dci, "dci"
    elif xdg:
        src, fmt = xdg, "svg"
    else:
        missing.append(name)
        continue
    data = src.read_bytes()
    entries.append({
        "name": name,
        "format": fmt,
        "file": (f"dci/{name}.dci" if fmt == "dci" else f"xdg/{name}.svg"),
        "source": str(src),
        "license": "GPL-2+",
        "upstream": "deepin-desktop-theme (bloom)",
        "sha256": hashlib.sha256(data).hexdigest(),
        "bytes": len(data),
    })

manifest = {
    "$comment": "内嵌图标资产清单（T9 审计生成；T10 拷贝字节并经 icons/build.rs 校验）",
    "license": "GPL-2+",
    "upstream": "https://github.com/linuxdeepin/deepin-desktop-theme (bloom)",
    "icons": entries,
}
Path("icons/assets/MANIFEST.json").write_text(
    json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
)

total = sum(e["bytes"] for e in entries)
lines = [
    "# 图标资产审计（T9）",
    "",
    "> 由 `scripts/inventory-icons.sh` 生成；源头 [MANIFEST.json](../icons/assets/MANIFEST.json)。",
    "> 许可证：bloom（deepin-desktop-theme）**GPL-2+**，允许再分发；本库以",
    "> 内嵌子集形式携带并在 NOTICE 中保留归属（决策：只内嵌实际引用子集）。",
    "",
    f"## 引用清单（{len(entries)} 个可定位 + {len(missing)} 个缺失）",
    "",
    "| 图标名 | 格式 | bloom 来源 | 大小 | sha256 前 8 位 |",
    "|---|---|---|---|---|",
]
for e in entries:
    lines.append(
        f"| {e['name']} | {e['format']} | `{e['source']}` | {e['bytes']:,}B | "
        f"`{e['sha256'][:8]}` |"
    )
if missing:
    lines += ["", "### 缺失（T10/T12 需补 SVG 或改名）", ""]
    lines += [f"- `{n}`" for n in missing]
lines += [
    "",
    f"## 体积预算",
    "",
    f"- DCI/SVG 合计：**{total:,} B ≈ {total/1024:.0f} KiB**"
    f"（{len(entries)} 个；DCI 为多尺寸容器，含 bitblt/渲染尺寸）。",
    "- 预算门禁：内嵌合计 ≤ 4 MiB（DCI 为多尺寸 × 亮暗双主题容器，单尺寸栅格"
    "可大幅缩小但失真；超限先删未引用项，T13 gate-icons 复核）。",
    "",
    "## 解析链与开关（T11 落地）",
    "",
    "运行时注册 > 内嵌 builtin > 系统图标（仅 Linux 显式开启，",
    "`set_system_icons(true)`，默认关）。",
]
Path("docs/icon-assets.md").write_text("\n".join(lines) + "\n", encoding="utf-8")

print(f"[inventory] 引用 {len(names)}，可定位 {len(entries)}，缺失 {len(missing)}")
if missing:
    print("[inventory] 缺失: " + ", ".join(missing))
print(f"[inventory] 体积预算 {total/1024:.0f} KiB")
PYEOF

test -s docs/icon-assets.md && test -f icons/assets/MANIFEST.json && echo "inventory-icons: PASS" || exit 1
