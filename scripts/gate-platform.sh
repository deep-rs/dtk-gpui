#!/usr/bin/env bash
# 可移植性静态门禁 gate-platform（T4）—— M1/M6 适用。
#
# 检查项：
#   1. cargo metadata 可解析（工作区依赖图健康）
#   2. 全目标编译通过（--skip-build 可跳过，CI/已编译场景提速）
#   3. 平台专属依赖（x11rb/raw-window-handle）必须锁在
#      [target.'cfg(target_os = "linux")'] 段
#   4. 库代码（widgets/theme）不直接读 $HOME —— 平台目录必须走
#      widgets::platform_paths（icons 的系统图标链是 Linux 可选增强，T11 加开关）
#   5. webview 系统依赖（gtk/gdkx11/webkit2gtk）只许在 webview crate，
#      默认构建不得拉起 WebKitGTK 依赖图（M6/T5）
#   6. 平台矩阵 spike 文档在位（docs/platform-matrix.md）
#
# 用法: bash scripts/gate-platform.sh [--skip-build]
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

fails=0
ok()  { printf '  \033[32mPASS\033[0m %s\n' "$1"; }
bad() { printf '  \033[31mFAIL\033[0m %s\n' "$1"; fails=$((fails + 1)); }

echo "[gate-platform] 1/6 cargo metadata"
if cargo metadata --format-version 1 >/dev/null 2>&1; then
  ok "cargo metadata 可解析"
else
  bad "cargo metadata 解析失败"
fi

echo "[gate-platform] 2/6 全目标编译"
if [[ "${1:-}" == "--skip-build" ]]; then
  echo "    (skipped by --skip-build)"
elif cargo check --workspace --all-targets >/dev/null 2>&1; then
  ok "cargo check --workspace --all-targets"
else
  bad "cargo check --workspace --all-targets"
fi

echo "[gate-platform] 3/6 平台专属依赖 cfg 门控"
for manifest in widgets/Cargo.toml dock/Cargo.toml; do
  [[ -f "$manifest" ]] || continue
  for dep in x11rb raw-window-handle; do
    bad_hits=""
    while IFS= read -r ln; do
      [[ -z "$ln" ]] && continue
      line_no="${ln%%:*}"
      # 该行所属段头：向上最后一个 [ 开头的段
      section="$(head -n "$line_no" "$manifest" | grep '^\[' | tail -1)"
      case "$section" in
        *'cfg(target_os = "linux")'*) ;;
        *) bad_hits="$bad_hits L$line_no" ;;
      esac
    done < <(grep -n "^${dep} *=" "$manifest" 2>/dev/null)
    if [[ -z "$bad_hits" ]]; then
      ok "$manifest: $dep 仅出现在 cfg(target_os = \"linux\") 段"
    else
      bad "$manifest: $dep 泄漏到非 linux 门控段:$bad_hits"
    fi
  done
done

echo "[gate-platform] 4/6 库代码不直接读 \$HOME"
if grep -rnq 'env::var(_os)\? *(" *HOME" *)\|var_os *(" *HOME" *)' widgets/src theme/src 2>/dev/null; then
  bad "widgets/theme 存在直接 \$HOME 读取（应走 widgets::platform_paths）"
else
  ok "widgets/theme 无直接 \$HOME 读取"
fi

echo "[gate-platform] 5/6 webview 系统依赖隔离（M6/T5）"
# gtk/gdkx11/webkit2gtk 只允许出现在 webview crate（feature 默认关）；
# 泄漏到 widgets/theme/icons/根 facade 即默认构建拉起 WebKitGTK 依赖图。
for dep in gtk gdkx11 webkit2gtk; do
  leaks=""
  for f in widgets/Cargo.toml theme/Cargo.toml icons/Cargo.toml dock/Cargo.toml Cargo.toml; do
    if grep -q "^${dep}" "$f" 2>/dev/null; then
      leaks="$leaks $f"
    fi
  done
  if [[ -z "$leaks" ]]; then
    ok "$dep 仅限定在 webview crate（默认构建不拉）"
  else
    bad "$dep 泄漏到非 webview 清单:$leaks"
  fi
done

echo "[gate-platform] 6/6 平台矩阵文档"
if [[ -s docs/platform-matrix.md ]]; then
  ok "docs/platform-matrix.md 在位"
else
  bad "docs/platform-matrix.md 缺失"
fi

echo
if [[ "$fails" -eq 0 ]]; then
  printf '\033[32mgate-platform: PASS\033[0m\n'
  exit 0
else
  printf '\033[31mgate-platform: FAIL（%d 项）\033[0m\n' "$fails"
  exit 1
fi
