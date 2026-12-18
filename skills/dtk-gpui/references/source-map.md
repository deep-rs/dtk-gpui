# Source map and local-first lookup

The skill ships no copied API snapshots. This file explains where to resolve
the current library definition and how to read it locally or from GitHub.

## 1. Using the source helper

All commands are relative to the skill root.

```bash
bash scripts/dtk-source.sh root
bash scripts/dtk-source.sh list widgets/src
bash scripts/dtk-source.sh read widgets/src/lib.rs
bash scripts/dtk-source.sh read gallery/src/main.rs
```

- `root` prints the resolved local checkout path, or a marker such as
  `github:deep-rs/dtk-gpui@main` when falling back to GitHub.
- `list <dir>` lists entries (dirs marked with `/`) from the local checkout or
  via the GitHub contents API.
- `read <file>` prints the file from the local checkout or fetches it from
  `raw.githubusercontent.com`.

Environment overrides:

| Variable | Effect |
|---|---|
| `DTK_GPUI_DIR` | Force a specific local checkout root. |
| `DTK_GPUI_REF` | Branch, tag, or commit for GitHub fallback (default `main`). |
| `DTK_GPUI_RAW_BASE` | Raw-content base URL override for mirrors/proxies. |
| `DTK_GPUI_API_BASE` | GitHub contents API base URL override for mirrors. |
| `DTK_GPUI_REPO` | Override `owner/repo` (default `deep-rs/dtk-gpui`). |

Resolution order:

1. `DTK_GPUI_DIR` (if it looks like the workspace: `Cargo.toml`, `widgets/`,
   `theme/`).
2. Nearest ancestor of the working directory containing a `Cargo.toml` with
   `name = "dtk-gpui"` and the expected crate directories.
3. Common local locations under `$HOME` (`deeprs/dtk-gpui`, `dtk-gpui`,
   `src/dtk-gpui`, `projects/dtk-gpui`).
4. GitHub repository `deep-rs/dtk-gpui` at `DTK_GPUI_REF` (default `main`).

GitHub fallback requires `curl`; `list` also requires `python3` to parse the
contents response. If both local and remote lookup fail, report the failure and
ask the user for a checkout or clone URL instead of guessing APIs.

## 2. Choosing the right revision

- Inside the library repository, use the working tree; check `git status` and
  `git log -1` when the working tree may contain uncommitted changes.
- Inside an application depending on `dtk-gpui`, inspect its `Cargo.toml` and
  `Cargo.lock` first. If the app pins a version/path, prefer that local path.
  When only a remote lookup is available, set `DTK_GPUI_REF` to the matching
  tag or commit rather than blindly using `main`.
- If a task spans both the library and an app, state which checkout/ref was
  consulted in the final response.

## 3. Where to look

Verify the current workspace layout from the root `Cargo.toml` and each
crate's `src/lib.rs`; crate responsibilities to look for:

| Area | Start here | Use it for |
|---|---|---|
| Overview and features | `README.md`, root `Cargo.toml` | Project purpose, current status, feature flags, dependency wiring |
| DTK theme | `theme/src/lib.rs`, then `theme/src/state.rs`, `palette.rs`, `font.rs`, `scale.rs`, `theme_json.rs` | Palette roles, light/dark, size mode, fonts, HiDPI helpers, gpui-kit theme mapping |
| Icons | `icons/src/lib.rs`, `lookup.rs`, `registry.rs`, `render.rs`, `layout.rs`; `docs/icon-assets.md` | Icon lookup chain, state initialization, palette/tint, DCI/SVG assets, custom registration |
| Widgets | `widgets/src/lib.rs`, then the module file and its tests; `docs/a11y.md`, `docs/motion.md` | Current exported widgets, constructors, state/events, design constraints, called-out DTK calibration notes |
| Metrics/size mode | `widgets/src/sizemode.rs`, `theme/src/state.rs` | Compact/normal metrics, pixel metrics, HiDPI helpers |
| Reference app wiring | `gallery/src/main.rs`, `shell.rs`, `app.rs`, `prelude.rs`, `pages/*.rs` | Exact startup order, window options, root shell usage, live usage of widgets and theme switching |
| Motion | `docs/motion.md`, `widgets/src/motion/`, `widgets/src/moments.rs`, `widgets/src/flags.rs` | Motion contract, semantic components, global switch, interaction-state storage |
| Accessibility | `docs/a11y.md`, `widgets/src/a11y.rs`, `scripts/gate-a11y.sh` | Role/id/label conventions, localization keys, gate expectations |
| i18n | `widgets/src/i18n.rs`, `widgets/locales/` | Locale switching, translation keys, per-locale files |
| Webview/tray/platform | `webview/`, `tray/`, `docs/webview.md`, `docs/platform-matrix.md`, `docs/portability.md`, `docs/hidpi.md`, `docs/fonts.md` | Feature-gated integration, platform constraints, known boundaries |
| Quality gates | `scripts/` (`gate-*.sh`), `.github/workflows/` | What must pass for the touched area; list the directory to get current names |

## 4. Discovery recipes

### Find the current component API

1. Read `widgets/src/lib.rs` to see exported modules and `pub use` items.
2. Identify the owning module, then read the module header comment and the
   public struct/function/enum plus builder methods in that file.
3. Search that module's `#[cfg(test)]` tests for behavior and edge cases.
4. Find an existing `gallery/src/pages/*.rs` file that uses the widget and copy
   its current composition/state/event wiring rather than inventing a new one.

Avoid reading the whole crate; open only the relevant module and the gallery
page. If a name is absent from `lib.rs`, it may be internal or have been
renamed — check exports instead of assuming a path.

### Find startup wiring

Read `gallery/src/main.rs` for the application bootstrap order and window
options, and `gallery/src/shell.rs` plus `gallery/src/app.rs` for the root
view, theme/motion/locale switching, and menu/overlay behavior. Match the
current order; initialization order matters (theme/icon state before rendering).

### Find behavior and design constraints

- Module-level `//!` comments often record the DTK truth source, calibration
  details, and known simplifications for that widget. They are more current
  than prose docs.
- Tests encode edge cases and pure-function invariants.
- `docs/*.md` provide broader contracts (motion, a11y, webview, HiDPI, fonts,
  portability), but cross-check against source when a recent migration is
  likely; documentation can lag.

### Remote GitHub fallback

When no local checkout exists:

1. `bash scripts/dtk-source.sh list <dir>` to confirm current paths rather than
   guessing.
2. `bash scripts/dtk-source.sh read <path>` for each needed file; keep requests
   small and targeted.
3. Set `DTK_GPUI_REF` when matching a specific app version or tag.
4. If raw fetch rate-limits or fails, fall back to `gh api` / `WebFetch` on the
   repository URL or ask for a local clone; do not write code from memory.
