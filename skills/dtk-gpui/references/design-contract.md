# DTK-on-GPUI design contract

This is the durable design/normative guidance for building with `dtk-gpui`.
Exact API names, constants, and component availability must be verified from
the live source using `references/source-map.md`; do not treat examples in this
file as literal signatures.

## 1. Ownership and layering

- **GPUI Kit owns behavior; dtk-gpui owns DTK appearance.** Use GPUI Kit for
  window/app lifecycle, actions, focus, entities, layout primitives, and
  scrolling semantics. Use `dtk-gpui` for DTK colors, metrics, icons, and
  widgets.
- **Prefer the library widget.** Check the current exports and gallery usage
  before composing a look-alike from divs. If a widget is missing, compose
  from GPUI/gpui-kit primitives using the same palette/metric/state rules as
  nearby library modules; do not fork upstream behavior.
- **Application owns product state; library owns visual behavior.** Pass state
  and callbacks through the public builders/state handles. Keep interaction
  logic out of ad-hoc color constants.
- When both skills apply, load the `gpui-kit` skill for coding mechanics and
  `dtk-gpui` for DTK visual/component conventions. If the `gpui-kit-design-guides`
  skill is available, follow its desktop-first, semantic-token, visible-state,
  overlay-dismissal, and copy principles alongside this contract.

## 2. Theme and color

- Use the active DTK theme/palette semantic roles for all widget and app
  surfaces, text, borders, highlights, and states. Resolve them from the
  current context in views rather than hardcoding hex/rgb values.
- Derive hover/press/disabled/selected tints with the palette's existing
  derivation rules/helpers (DTK color algorithms and generated brush behavior).
  Do not invent one-off hover colors.
- Light/dark changes and accent changes are runtime switches through the theme
  API; they also re-apply the mapped gpui-kit theme for built-in gpui-kit
  components. After switching, let the theme mechanism propagate instead of
  manually re-coloring each widget.
- Never assume light-only. Verify all new surfaces in both `ColorType` modes.
- A raw value is acceptable only in theme/palette implementation code encoding
  DTK's measured truth, or an explicitly documented alpha overlay from the DTK
  source. Annotate why.

## 3. Sizing, size mode, and HiDPI

- DTK has compact and normal size modes. Read metrics/radii/heights from the
  library's size-mode/pixel-metric helpers or the active theme rather than
  fixing pixel literals in each widget.
- The active size mode also affects theme radii for gpui-kit components; use
  the runtime switch API so both layers stay in sync.
- HiDPI: the window's `scale_factor` (dpr) is the single scaling truth for
  bitmap/icon rasterization and glyph caches in library code. Use the theme's
  scale helpers for physical/logical conversion and snapping; include dpr in
  cache keys. Do not introduce process-wide scale environment variables as a
  library scaling source. (A host/app may use them only for its own CLI
  startup path, as the gallery does for explicit `--scale`.)
- Prefer vectors/logical layout at 1x. Avoid design-time assumptions that
  look correct only at integer scale factors.

## 4. Typography

- The library does not hard-bind a font family by default: use the theme's
  font configuration (system default plus CJK fallback chain) for family,
  weight, size, and line height. Read line height/text metrics from the theme
  when laying out text vertically.
- For a pixel-fidelity DTK baseline, the application may explicitly inject a
  font configuration at startup, as the gallery does; keep such injection at
  the app layer, not hardcoded in widgets.
- Support Chinese and English copy cleanly: no truncation-only layouts that
  break with CJK width, and no hardcoded strings in new reusable widgets.

## 5. Window shell and layout

- For a DTK-styled top-level window, use the library's window shell
  (`WindowFrame`/`Titlebar` today — confirm the live export) as root, following
  the gallery's current window options (transparent background, client
  decorations) and opening path. Open the window through GPUI directly when
  advised by the gallery/bootstrap; wrapping the shell in another app root can
  add a second border/radius layer.
- Do not hand-draw server-side titlebars or re-implement window controls; use
  the shell's titlebar/menu/window-button API and its callbacks for
  minimize/maximize/close/double-click.
- **Do not re-add an XShape window mask.** Current Linux rounding/decorations
  use the decoration hints/attributes and client-side AA rounded corners with
  compositor alpha; system radius and no-compositor square fallback are
  handled by the shell. Verify current behavior in `widgets/src/window_shape.rs`
  and `window.rs` if touching this area.
- Use library spacing/margin constants where exposed, and match existing
  layout conventions in gallery pages. Support resizable regions and
  scrolling with explicit constraints rather than clipping content.
- Desktop conventions: keyboard access, predictable focus, Escape dismisses
  the topmost overlay and returns focus to its trigger, destructive actions
  name object and verb in both label and button.

## 6. Icons

- Use the library's theme icon abstraction/name lookup rather than raw images
  or emoji for UI glyphs. It resolves the lookup chain (registered icons,
  platform theme icons where available, built-in fallback), caches results,
  and handles light/dark DCI variants.
- Initialize the icon state once at startup before rendering, following the
  current gallery bootstrap.
- Pass logical icon size; rendering handles dpr and palette tinting. Use
  explicit color/palette overrides only when the design requires a semantic
  override, not as a default.
- Verify an icon name actually exists in the current built-in set or is
  registered/wired to a platform theme. When adding a built-in icon, update the
  icon assets/manifest and run the icon gate so references stay covered.
- Custom assets should be registered through the library registry or placed in
  the platform icon theme location; do not scatter ad-hoc SVG bytes in widgets.

## 7. Motion

Read `docs/motion.md` and the motion/state modules for the current APIs.

- **Resting UI draws no extra frames.** Animations only schedule frames while
  not settled; no always-on timers for idle effects.
- **Interruptible.** Retarget from the current value/velocity; do not reset to
  the start or queue conflicting animations.
- **Respect reduce-motion and the global motion switch.** Both the library
  switch and GPUI's reduce-motion state must freeze/finish animations and skip
  frame scheduling; screenshot modes rely on this for deterministic output.
- Use the shared durations/curves/springs and semantic motion helpers where
  they fit; avoid bespoke per-widget curves or hardcoded loops.
- When adding an animation to a widget, verify static/terminal appearance is
  unchanged when motion is disabled, and verify idle CPU does not remain active.
- Data-driven tickers should tick only while their physics/state is active and
  stop when settled.

## 8. Accessibility and i18n

- Interactive/stateful controls need an accessibility role, stable id, and
  label (visible text or localized label/icon-name fallback). Use the library
  a11y facade/helpers and follow the naming convention `dtk.<area>.<name>`
  from `docs/a11y.md`; keep ids unique per tree and stable for tests.
- Prefer accessible state annotations (selected/expanded/toggled/value) when
  the widget exposes them. Inputs use the built-in text input accessibility
  ids/labels from their constructors/variants.
- New user-facing widget strings must use i18n keys and be added to every
  shipped locale file. The library fallback locale is English; the gallery
  uses Chinese as visual baseline.
- Run the a11y/i18n gates when adding/renaming labels, widgets, or keys.
  Remember that the test platform does not populate a real a11y tree; gates
  combine source checks with localization tests instead.

## 9. Platform boundaries and optional features

- Gate Linux-only code with `cfg(target_os = "linux")`; keep cross-platform
  builds compiling and use platform path abstractions instead of direct home
  directory assumptions in library code.
- Optional features (such as webview and tray) are feature-gated and may be
  off by default. Enable/verify their system dependencies only when the
  feature is required. Read the feature docs and crate source before using
  them.
- Webview is a native child view with real constraints: it can cover GPUI
  content inside its bounds, hidden tree removal requires explicit hiding
  through the wrapper, it requires X11/XWayland on Linux and has platform
  quirks. Follow `docs/webview.md` and `webview/src/` rather than placing
  overlays over it or assuming Wayland support.
- Prefer the existing platform abstractions and fallbacks for assets, fonts,
  directories, and locale detection; do not claim pixel-identical rendering
  across macOS/Windows/Linux.

## 10. Design review checklist

Before finishing visible work:

- [ ] Current source/ref consulted; every API and import verified from live
      exports or gallery usage (none invented).
- [ ] All colors from DTK palette/theme roles; state colors follow the
      library's hover/press/disabled/focus/selected conventions.
- [ ] Light and dark modes both verified; compact and normal size modes
      checked for layout, controls, and radii.
- [ ] Typography uses theme font config/metrics; CJK and long text do not
      clip or overlap unexpectedly.
- [ ] Icons resolve through the theme icon pipeline and render correctly in
      both color types; any new icon name is covered by assets/tests.
- [ ] Top-level DTK window shell and its opening path match current gallery
      guidance; titlebar drag/menu/window buttons behave correctly.
- [ ] Overlays/menus/tooltips follow desktop focus/dismissal behavior; keyboard
      navigation works for new interactive controls.
- [ ] New controls have a11y role/id/label; new strings exist in all locales;
      relevant a11y/i18n gates pass.
- [ ] Motion (if any) is retargetable, stops at rest, freezes under
      reduce-motion/global-off, and leaves static screenshots deterministic.
- [ ] HiDPI scaling uses the theme/scale helpers and is correct at fractional
      factors; no library-level env-scale assumption.
- [ ] Tests/gates for the touched area pass; manual platform/feature checks
      that could not be run are stated plainly.
