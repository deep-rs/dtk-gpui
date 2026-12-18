---
name: dtk-gpui
description: Use when building or modifying Rust/GPUI desktop UI with dtk-gpui or wanting a DTK 6 / Deepin/DDE look, including DTK 控件/主题/图标、DtkTheme、DtkIcon、DMainWindow, palette tokens, window shell, size mode, motion, accessibility, i18n, HiDPI, webview/tray, or gallery pages. Discover current components and APIs from the local checkout first or the GitHub repository as fallback; pairs with gpui-kit and gpui-kit-design-guides.
version: "0.1.0"
license: MIT
author: sumdoll
---

# dtk-gpui

`dtk-gpui` is a DTK 6 appearance layer on top of GPUI Kit: DTK palettes and
sizing modes, the icon-theme pipeline, DTK-styled widgets, and a gallery app
used as the visual/reference implementation. Interaction behavior and
architecture belong to GPUI Kit / GPUI; DTK owns colors, metrics, icons, and
widget appearance.

This skill deliberately contains **no hardcoded component catalog or API
tables**. Component names, constructors, and docs change; the workflow below
resolves them from the current source every time.

## Scope

Use this skill for:

- Building or changing an application that depends on `dtk-gpui`.
- Adding, composing, styling, or reviewing DTK widgets and windows.
- Wiring theme, dark/light, compact mode, fonts, icons, motion, a11y, i18n,
  HiDPI, or feature-gated webview/tray support.
- Working inside the `dtk-gpui` repository itself (crates, gallery, gates).

Do not use this skill for:

- Pure `gpui-kit` apps with no DTK appearance — use the `gpui-kit` and
  `gpui-kit-design-guides` skills.
- Upstream GPUI mechanics such as entities, focus, actions, async, layout, or
  custom elements — those belong to the `gpui-kit` skill.
- C++ `dtkwidget` / `dtkgui` development — this skill is Rust/GPUI only.

## Source of truth first

Find the library before answering or editing anything. Paths below are
relative to this skill's directory. The default is local-first, GitHub
fallback:

```bash
bash scripts/dtk-source.sh root                  # local checkout path, or github:…@ref
bash scripts/dtk-source.sh list widgets/src      # current files in a directory
bash scripts/dtk-source.sh read README.md        # read one file from local or GitHub
```

Resolution order: `DTK_GPUI_DIR` → nearest ancestor workspace/checkout of the
current directory → common local checkout paths → `deep-rs/dtk-gpui` on GitHub
(`DTK_GPUI_REF`, default `main`). For an app that pins a version, prefer the
matching local checkout/tag or Cargo.lock source over `main`; a different ref
may have different signatures.

When facts conflict, trust in this order:

1. Crate source, module-level docs, types/functions, and tests.
2. `gallery` wiring and pages (the compile-checked reference usage).
3. `README.md` and `docs/*.md` prose.

Prose can lag recent refactors; say so when you find a mismatch instead of
copying stale prose into code. If neither local nor remote source is reachable,
stop and ask for a checkout path or clone URL — do not invent APIs.

Read `references/source-map.md` before doing broader discovery or relying on
the remote fallback.

## Default workflow

1. Locate the source with `scripts/dtk-source.sh`; note the path/ref you used.
2. Read `references/design-contract.md` before any visible UI, theme, widget,
   motion, or accessibility decision. Read `references/gotchas.md` before
   finishing or when debugging unexpected behavior.
3. Discover the current API for the task instead of guessing:
   - Public exports and module docs: `widgets/src/lib.rs`, then the relevant
     module file; `theme/src/lib.rs`, `icons/src/lib.rs` for those layers.
   - Current startup wiring and complete usage: `gallery/src/main.rs`,
     `gallery/src/shell.rs`, and the matching page under `gallery/src/pages/`.
   - Exact behavior/constraints: module header comments, tests in the module,
     and the relevant `docs/*.md`. For GPUI behavior rules, use the `gpui-kit`
     skill if installed.
   - If using remote files, list the directory first when unsure of a path.
4. Implement the smallest change that matches surrounding code and existing
   library patterns. Reuse library widgets and helpers before drawing new
   primitives; do not fork upstream behavior into `dtk-gpui` or the app.
5. Validate with the commands appropriate to the task (below), including
   light/dark and compact mode visually when a display is available.
6. Report the source path/ref inspected, what changed, what was verified, and
   any platform/feature boundaries left untested.

## Non-negotiables

- **Never invent an API.** Search the live source for the real path, signature,
  builder, enum variant, and default. Do not translate from C++ DTK or old
  GPUI examples by analogy.
- **Use the current source, not this skill's memory.** This package describes
  method; component names and signatures live in the repository.
- **DTK appearance on GPUI Kit behavior.** Theme tokens, metrics, and icons
  come from `dtk-gpui`; scrolling, focus, actions, entities, layout, and state
  patterns follow GPUI Kit. Do not recreate the wheel or fork upstream.
- **Semantic tokens before raw values.** Read colors from the DTK palette roles
  through the active theme; use size-mode/pixel-metric helpers. Raw hex/rgb or
  magic pixel numbers are only justified when implementing the palette/metric
  truth itself or a documented DTK alpha overlay.
- **Icons go through the icon-theme pipeline.** Use the library's theme icon
  type/name lookup so light/dark, DCI layers, palette tinting, and system/
  built-in fallback work. Do not embed arbitrary emoji or hand-drawn SVGs as UI
  glyphs.
- **Use the DTK top-level window shell for DTK windows.** Follow the gallery's
  current window options and opening path; a wrapper root can add a second
  border/radius layer. Check the live shell name/API.
- **State must be visible.** Hover, pressed, selected, disabled, focused, and
  validation states use the library's palette/brush conventions consistently.
- **Motion honors `reduce_motion` and the global motion switch.** Resting UI
  renders no extra frames, animations are interruptible, and screenshot/static
  modes land on a deterministic terminal state.
- **Accessibility and copy are part of the change.** Interactive/stateful
  controls need a role, stable id, and localized label; new user-facing text
  needs entries in every shipped locale. Run the relevant gates.
- **Verify, do not assert.** Compile and run the narrowest meaningful tests;
  for visible work, exercise both color types and both size modes.

## Validation

For library changes (run from the library root):

```bash
cargo check --workspace --all-targets
cargo test --workspace
cargo run -p gallery -- --smoke        # when a window can be created
```

Run the relevant `scripts/gate-*.sh` for touched areas (icons, i18n, a11y,
perf, platform), or `scripts/gate-all.sh` before release. Gate names and checks
are source-defined; list `scripts/` first if unsure.

For app changes that depend on `dtk-gpui`:

```bash
cargo check
cargo test
```

Then, with a display, verify the app and, if using the gallery, capture
deterministic screenshots via its current `--screenshot`/`--no-motion` flags.
Screenshot mode freezes finite motion at its terminal state; on X11 make sure
no stale instance is still open before capturing, and verify deep links/pages
actually render the requested content.

For a new or changed widget, also verify: light and dark palettes, compact and
normal size modes, disabled/hover/press/focus/selected states, icon rendering,
a11y id/label, both locales, and idle frame behavior if motion was added.

## Output

Unless the user asks for something else, finish with:

- The source path or `github:deep-rs/dtk-gpui@<ref>` inspected.
- Files changed and why.
- Commands/tests run and their results, plus which visual modes were checked.
- Anything not verified (platform, display, optional feature, network) and the
  manual check still needed.

## Read next

- `references/source-map.md` — when locating files/APIs, using the GitHub
  fallback, or checking an app's pinned version.
- `references/design-contract.md` — before any screen, widget, theme, icon,
  motion, a11y, i18n, HiDPI, or platform-feature work.
- `references/gotchas.md` — before finishing, or when debugging window,
  theme, motion, a11y, screenshot, or gate surprises.
- `scripts/dtk-source.sh` — local-first/GitHub-fallback source access.
- `evals/evals.json`, `evals/trigger-evals.json` — when revising the skill
  and checking trigger coverage.

## Maintenance rule

Keep this skill's component knowledge dynamic. Do not add per-component API
lists, default value tables, or copy-pasted catalogs here; they become wrong
after library updates. Update the workflow, discovery rules, or durable design
principles only when the method itself changes.
