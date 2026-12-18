#!/usr/bin/env bash
# Resolve and read dtk-gpui sources local-first, falling back to GitHub.
#
# Usage:
#   dtk-source.sh root
#   dtk-source.sh list [dir]
#   dtk-source.sh read <file>
#
# Env:
#   DTK_GPUI_DIR       Explicit local checkout root (highest priority).
#   DTK_GPUI_REF       GitHub ref for fallback (default: main).
#   DTK_GPUI_REPO      GitHub owner/repo (default: deep-rs/dtk-gpui).
#   DTK_GPUI_RAW_BASE  Raw content base URL override.
#   DTK_GPUI_API_BASE  GitHub contents API base URL override.

set -euo pipefail

REPO="${DTK_GPUI_REPO:-deep-rs/dtk-gpui}"
REF="${DTK_GPUI_REF:-main}"
RAW_BASE="${DTK_GPUI_RAW_BASE:-https://raw.githubusercontent.com}"
API_BASE="${DTK_GPUI_API_BASE:-https://api.github.com}"

die() {
  printf 'dtk-source: %s\n' "$*" >&2
  exit 1
}

is_checkout_root() {
  local dir="$1"
  [[ -f "$dir/Cargo.toml" ]] || return 1
  [[ -d "$dir/widgets" && -d "$dir/theme" ]] || return 1
  grep -Eq '^[[:space:]]*name[[:space:]]*=[[:space:]]*"dtk-gpui"' "$dir/Cargo.toml" 2>/dev/null
}

find_local_root() {
  local candidate

  if [[ -n "${DTK_GPUI_DIR:-}" ]]; then
    if is_checkout_root "$DTK_GPUI_DIR"; then
      (cd "$DTK_GPUI_DIR" && pwd)
      return 0
    fi
    printf 'dtk-source: DTK_GPUI_DIR=%s is not a dtk-gpui checkout\n' "$DTK_GPUI_DIR" >&2
  fi

  candidate="$PWD"
  while :; do
    if is_checkout_root "$candidate"; then
      printf '%s\n' "$candidate"
      return 0
    fi
    [[ "$candidate" == "/" ]] && break
    candidate="$(dirname "$candidate")"
  done

  for candidate in \
    "${HOME:-}/deeprs/dtk-gpui" \
    "${HOME:-}/dtk-gpui" \
    "${HOME:-}/src/dtk-gpui" \
    "${HOME:-}/projects/dtk-gpui"; do
    if [[ -n "$candidate" && -d "$candidate" ]] && is_checkout_root "$candidate"; then
      (cd "$candidate" && pwd)
      return 0
    fi
  done

  return 1
}

resolve_root() {
  if find_local_root 2>/dev/null; then
    return 0
  fi
  printf 'github:%s@%s\n' "$REPO" "$REF"
}

clean_rel_path() {
  local path="${1#./}"
  [[ -n "$path" ]] || die "path is required"
  case "$path" in
    /*|*..*) die "path must be relative and must not contain '..': $1" ;;
  esac
  printf '%s\n' "$path"
}

remote_curl() {
  local url="$1"
  local curl_args=(-fsSL --retry 2 --connect-timeout 15 --max-time 60)
  if [[ -n "${GITHUB_TOKEN:-}" && "$url" == "${API_BASE%/}"* ]]; then
    curl_args+=(-H "Authorization: Bearer ${GITHUB_TOKEN}" -H "X-GitHub-Api-Version: 2022-11-28")
  fi
  curl "${curl_args[@]}" "$url"
}

cmd_root() {
  local root
  if root="$(find_local_root 2>/dev/null)"; then
    printf '%s\n' "$root"
  else
    printf 'github:%s@%s\n' "$REPO" "$REF"
  fi
}

cmd_read() {
  local path root
  path="$(clean_rel_path "${1:-}")"
  root="$(resolve_root)"

  if [[ "$root" != github:* ]]; then
    [[ -e "$root/$path" ]] || die "not found locally: $root/$path"
    cat "$root/$path"
    return 0
  fi

  local url="${RAW_BASE%/}/${REPO}/${REF}/${path}"
  local rc=0
  remote_curl "$url" || rc=$?
  # Exit 23 is curl's broken-pipe when the caller pipes into head/less.
  if [[ $rc -ne 0 && $rc -ne 23 ]]; then
    die "failed to fetch from GitHub: $url (set DTK_GPUI_DIR or clone the repo)"
  fi
}

cmd_list() {
  local path="${1:-}"
  if [[ -n "$path" && "$path" != "." ]]; then
    path="$(clean_rel_path "$path")"
  else
    path=""
  fi
  local root
  root="$(resolve_root)"

  if [[ "$root" != github:* ]]; then
    local target="$root/${path:-.}"
    [[ -e "$target" ]] || die "not found locally: $target"
    if [[ -f "$target" ]]; then
      printf '%s\n' "$(basename "$target")"
      return 0
    fi
    (
      cd "$target"
      find . -mindepth 1 -maxdepth 1 -printf '%f\t%y\n' | LC_ALL=C sort | while IFS=$'\t' read -r name kind; do
        if [[ "$kind" == "d" ]]; then
          printf '%s/\n' "$name"
        else
          printf '%s\n' "$name"
        fi
      done
    )
    return 0
  fi

  command -v python3 >/dev/null 2>&1 || die "python3 is required for remote directory listing"
  local api_path="${path#./}"
  local url="${API_BASE%/}/repos/${REPO}/contents/${api_path:+${api_path}/}?ref=${REF}"
  remote_curl "$url" | python3 -c '
import json
import sys

data = json.load(sys.stdin)
items = data if isinstance(data, list) else [data]
for item in sorted(items, key=lambda x: x.get("name", "")):
    name = item.get("name", "")
    suffix = "/" if item.get("type") == "dir" else ""
    print(name + suffix)
' || die "failed to list from GitHub: $url (set DTK_GPUI_DIR or clone the repo)"
}

usage() {
  cat <<EOF
Usage:
  $0 root
  $0 list [dir]
  $0 read <file>

Local-first: DTK_GPUI_DIR, nearest checkout from PWD, common paths under HOME.
GitHub fallback: ${REPO} @ ${REF} (override with DTK_GPUI_REF).
EOF
}

cmd="${1:-help}"
[[ $# -gt 0 ]] && shift

case "$cmd" in
  root) cmd_root ;;
  read) [[ $# -eq 1 ]] || die "read takes exactly one file path"; cmd_read "$1" ;;
  list) [[ $# -le 1 ]] || die "list takes at most one directory path"; cmd_list "${1:-}" ;;
  help|-h|--help) usage ;;
  *) usage >&2; exit 2 ;;
esac
