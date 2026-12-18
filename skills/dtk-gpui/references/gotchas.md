# Gotchas and verification notes

These are recurring traps when using or modifying `dtk-gpui`. Behavior can
change; confirm against the current source and gates when a detail matters.

## Source and docs

- **Prose docs can lag the source after refactors.** For example, README prose
  has described XShape window clipping after the source moved to decoration
  hints + client-side AA rounding, and portability notes have carried older
  icon-set/upstream details. Trust module headers, live exports, tests, and
  `gallery` usage over copied prose; if docs conflict, flag it and update docs
  when appropriate.
- **Do not guess module paths or builder names.** Read the crate `lib.rs` and
  module public items, then copy the current pattern from the matching gallery
  page. Component names and re-exports move between milestones.
- **When using GitHub fallback for a specific app, match its version.** Pass
  the app's tag/commit via `DTK_GPUI_REF`; `main` can be newer than the crate
  the app compiles against.

## Window bootstrap and shell

- **Do not wrap the DTK window shell in the generic gpui-kit window opener.**
  The current gallery opens the window directly through GPUI's `open_window`
  when using the DTK shell; the generic helper can add another gpui-kit root
  border/radius layer (double arc / extra transparent margin). Follow
  `gallery/src/main.rs` as the current reference.
- **Window options matter for rounded corners and chrome.** The gallery uses
  client decorations, a transparent window background, and a custom titlebar
  path. An opaque background or server decorations produce square corners,
  an extra titlebar, or visible corner blocks. Copy the current options rather
  than simplifying them.
- **XShape is not the current rounding mechanism.** On Linux, top-level
  decoration suppression uses window-manager hints plus `_DEEPIN_*` properties,
  while the visible rounded corners come from client AA + compositor alpha.
  System radius follows XSettings `DTK/WindowRadius`; without a compositor
  the radius falls back to square. Do not re-add a 1-bit shape mask — it clips
  the AA tail and caused jagged edges/races. Confirm current implementation in
  `widgets/src/window_shape.rs` and `window.rs`.
- **Maximize / restore / resize geometry can settle one frame late.** The
  library has a settle-repaint path; if touching window geometry or frame
  rendering, verify maximize/restore on a real composited X11 session rather
  than only in unit tests.

## Initialization and runtime switching

- **Startup order:** initialize GPUI Kit/theme integration first, then DTK
  theme/color type and size mode, font/locale as needed, and the icon
  subsystem before any view renders icons. Use the current `gallery/src/main.rs`
  sequence as the template.
- **Light/dark, accent, and size-mode changes re-apply the gpui-kit theme
  mapping.** Switch through the theme API; do not manually patch every widget
  or re-open the window. Verify both palette tokens and gpui-kit components
  after switching.
- **Fonts are app-injected, not hardwired in library widgets.** The library
  defaults to system UI fonts with a CJK fallback; the gallery injects its
  pixel-baseline family (and has a debug weight override for calibration).
  Keep explicit font choices in the app or a dedicated config step. When using
  line-height-dependent layout, read it from the theme rather than assuming a
  constant.

## Interaction, theme, and layout implementation

- **Hover/press/disabled state uses the keyed Global flags pattern, not
  `use_keyed_state` inside event callbacks.** gpui-pre's callback context can
  assert when `current_view()` is unavailable; `widgets/src/flags.rs` exists to
  hold interaction state in keyed globals. Follow the surrounding widget's
  pattern when adding states.
- **State colors are part of DTK's brush algorithms.** Use the palette roles
  and generation helpers; do not layer arbitrary opacity on top of a guessed
  color and call it hover/press.
- **Size-mode metrics are centralized.** Prefer the pixel-metric/size-mode
  helpers over local literals so compact mode and later calibration changes
  stay consistent.
- **When contributing animated/custom elements:** a canvas created inside a
  spring/animation closure must be positioned absolutely to fill its parent
  (e.g. `.absolute().inset_0()`); a 0×0 canvas silently draws nothing. Follow
  nearby custom-element patterns for paint bounds, hitboxes, and ElementId
  uniqueness. Use the `gpui-kit` skill's GPUI element machinery guides for
  low-level element work.

## Motion and screenshots

- **Screenshot mode freezes motion; interaction mode keeps it.** The gallery's
  screenshot path sets GPUI reduce-motion; `--no-motion` additionally disables
  the library-level switch. New motion must render its final static state
  under both disable paths (finite animation → end state; looping → first
  frame; springs → target), or visual regressions become non-reproducible.
- **Do not add a resident frame ticker.** Animations should request frames only
  while unsettled; add pure-state tests for physics/curves and rely on the
  performance gate for idle behavior.
- **X11 screenshot collisions:** before launching a gallery screenshot, make
  sure no stale gallery process/window is still open; otherwise tooling may
  target an old window. Use the gallery's current `--page`/`--screenshot` flags
  and wait for the process to exit.

## Accessibility, i18n, and gates

- **Real a11y trees are not testable in the test platform.** `TestPlatform`
  does not populate the AccessKit tree, so unit tests cannot assert
  `debug_a11y_tree`; follow `docs/a11y.md` plus the source-scan and locale gates
  instead, and do live AT-SPI checks only in a real desktop session if needed.
- **Add translation entries to all shipped locales.** New keys in only one
  locale will fail the i18n gate; the library fallback is English while the
  gallery visual baseline is Chinese. Prefer keys for widget defaults and keep
  app-specific copy in the app or both locale files as appropriate.
- **Icon coverage is tested.** A widget referencing a new `from_theme` icon
  name that is not in the bundled set/system assets fails the icon test/gate.
  Add/register the asset properly instead of suppressing the test.
- **Gate scripts are source-scanned.** Adding a widget or a11y helper may
  require registering coverage in the relevant gate script's expectations;
  inspect the failing gate and the existing patterns before relaxing anything.

## Platform and optional features

- **Webview is not an ordinary GPUI element.** It is a native child view: GPUI
  overlays cannot draw above it inside its bounds, it must be explicitly hidden
  before leaving the tree, Linux requires X11/XWayland plus optional system GTK
  dev libraries, and Wayland is unsupported. Read `docs/webview.md` and
  `webview/src/` before integrating; do not claim Wayland webview support.
- **Tray and other Linux-only features are gated.** Verify current feature
  flags and `cfg(target_os = "linux")` boundaries; default builds should not
  pull optional system dependency graphs unnecessarily.
- **Don't treat library tests as visual proof.** Pixel fidelity is validated by
  the gallery/oracle workflow on the target platform; cross-platform visual
  equivalence is not guaranteed for fonts, window chrome, or system dialogs.
