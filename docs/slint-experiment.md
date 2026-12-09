# Slint UI experiment

Goal: port the egui UI (`src/ui/`, ~6.7k lines) to Slint, to compare the two toolkits. This is an experiment branch (`exp/slint-ui`). It is not meant to replace egui on main.

## Ground rules
- The egui app stays untouched and keeps building: `cargo run` = egui.
- The Slint app is a second binary behind the cargo feature `slint-ui`: `cargo run --features slint-ui --bin parabole`.
- Rust glue lives in `src/slint_ui/`, with one concern per file and files under 300 lines (CLAUDE.md rules apply). `.slint` markup lives in `ui-slint/`, one component per file, and `app.slint` composes them.
- Reuse `model.rs`, `db/`, `sources/`, `player/` and `worker/` unchanged where possible. The UI talks to the worker only through `Command`/`Event`, exactly as egui does. If shared code is egui-coupled (e.g. `player/embed` takes `eframe::CreationContext`), split out a toolkit-neutral core and keep the egui path working.
- Visual target: `docs/redesign.html` and the tokens in `src/ui/theme/mod.rs`, mirrored as a Slint `global Theme`.
- Feature parity with the egui UI is the target. Anything skipped goes in the "Gaps" list below.
- Gates: `cargo fmt`, plus `cargo clippy --all-targets -- -D warnings` in all three configs (default, `--no-default-features`, `--features slint-ui`), plus `cargo test`.

## Phases
1. Foundation: deps, binary, theme, worker bridge, image loading, main window (top bar, tabs, sidebar, stream list, status bar, toasts), external-player playback.
2. In parallel:
   - (a) the embedded mpv player pane;
   - (b) the browse views: poster grid, series, details, empty states, menus, edit mode;
   - (c) the dialogs: sources, settings, profiles, groups.
3. Merge, then measure and write the comparison below.

## Gaps
(each agent appends skipped features here)
- Phase 1: edit mode, alternates, search filter chips, series/details views, row context menu, sort selector (saved sort is applied, not changeable), playing-row highlight, window-size/sidebar persistence.
- Phase 1: `UrlReady` (copy URL) ignored: no clipboard crate in deps. `PlayEmbedded` falls back to external mpv with a toast.
- Phase 1: `InfoLoaded`/`SeriesLoaded`/`TestResult`/`AccountChecked` ignored (phase 2).
- Phase 1: persisted state is saved only on window close.
- Dialogs: account panel is one coloured text line (not separate labelled fields); dropdowns use the std-widgets `ComboBox` (platform style, not `dialog-kit` styled). (Body height now follows the window, see "UI review passes".)
- Dialogs: saving settings does not call the embedded player's `apply_mpv_args` (player area owns that); group dialog is only reachable via `DialogApi.open-dialog("group")` with the context properties set by browse.
- Dialogs: the appearance pane is now driven headless, sources/settings/profiles forms are only snapshotted. Clicks and typing are covered headless (see "Headless UI tests"); the sources, settings and profiles forms are only snapshotted, not driven.
- Zap carousel: on a short docked pane (band under ~140px) only the current card shows and it is clipped to the band; `AccentSlider` has arrow-key support (as std Slider did) but `AccentSwitch` toggles on Space/Enter only when focused (click does not focus it).
- Player: mini mode is not always-on-top (needs the `unstable-winit-*` slint feature); the window just shrinks to 480x270 and restores.
- Player: status-bar "Stop" (`Core.stop-playback`) only stops external players, the pane has its own stop; mpv args from Settings are read per play, not applied live.
- Player: `slint-ui` needs the default `embedded-mpv` feature (no `--no-default-features --features slint-ui` build). Fullscreen was not screenshotted (macOS Space changes the window id); mini/docked right/bottom/stats were.
- Player: key handling uses a `PlayerApi.hover` flag (pointer over video) in place of egui's hover rect; arrows seek/volume only act while the pointer is over the video or in fullscreen/mini.
- browse: context-menu submenus (Play with / Add to group / Play from) are flattened into section headers; menu can overflow the window edge.
- browse: no connection-full warning (needs accounts from the dialogs area); list rows lack the edit-mode eye (tiles have it).
- browse: drag reorder is ▲▼ buttons; sidebar "Hide matching…" prefills the edit filter with the name prefix; filter chips don't wrap.
- browse: group dialog is `BrowseApi.request-dialog("group")` + `group-ctx-*` + `group-submit`; orchestrator must wire it to the dialogs area.
- browse: series page also fetches info on open (egui doesn't); verified only with fake data (no Xtream offline).
- browse: posters look blurry (`images.rs` THUMB=96, not browse-owned). Cmd+Left sidebar focus not verified via automation (Cmd+D verified).

## Headless UI tests
Two test binaries drive the real `AppWindow` (via `slint_ui::build`) with no window, no focus change and no OS input. Both use a scratch DB with `HOME`/`XDG_*` pointed at a temp dir, so the real library, config and image cache are never touched.
- Run: `cargo test --features slint-ui --test slint_behaviour --test slint_snapshots` (about 2 s and 13 s in a debug build, plus compile).
- `tests/slint_behaviour.rs`: `i-slint-backend-testing`; finds elements by id, clicks, types, checks state. Covers startup, sidebar, palette (search, Down, Esc, activating a category), appearance (accent, reduce motion, persisted state file), dialog focus after Esc, profile switch via palette.
- `tests/slint_snapshots.rs`: software renderer (`tests/common/sw_platform.rs`, 1280x800 at 2x, manual clock, reduce motion on). Renders 11 screens to `tests/fixtures/slint-snapshots/*.png` and compares: a pixel differs if a channel differs by more than 8; fail above 0.3% differing pixels. On failure it writes `target/slint-snapshots/<name>.actual.png` and `.diff.png`. It also asserts that the player control icons and one sidebar badge are vertically aligned within 1 physical px.
- Update goldens: `UPDATE_SNAPSHOTS=1 cargo test --features slint-ui --test slint_snapshots`, then review the PNGs. A missing golden is written and the test fails once.
- Limits: the software renderer differs from femtovg (fonts, shadows, blur), so goldens only catch layout regressions, not final look. Goldens depend on the bundled fonts; the text-heavy screens may need re-recording on another OS. There is no mpv video (the video notifier fails on the software renderer and the player area just reports it), so playback, Enter on a stream result, fullscreen and PiP are untested. The ElementHandle API needs Slint debug info, which `build.rs` emits only in debug builds.

Dev experience:
- `build()` split out of `run()` was the only production change needed; `slint::include_modules!` already makes the window and globals public.
- `ElementHandle` ids ("Component::id") work for repeater rows too: one match per row, in model order. Unnamed `TouchArea`s needed ids first.
- Keyboard chords need the modifier held: press Control, press `k`, release Control. Pressing and releasing Control first does nothing.
- Animations make positions move: wait for a dialog to settle before clicking inside it, or turn reduce-motion on.
- A custom `Platform` with a manual clock and queue-backed event loop proxy makes `Timer`s, worker events and animations fully deterministic for snapshots.
- A `slint` dev-dependency needs `std`, `compat-1-2` and `software-renderer-path` (path rendering) next to `renderer-software`, otherwise the default `cargo test` build fails.

## Ambient redesign (summary)
Branches `exp/ambient-{s1,hero,palette,player}` plus the follow-ups (vcenter, headless, polish) are merged into `exp/slint-ui`. The UI no longer mirrors egui:
- runtime theme (accent, dark/OLED/light, density, radius, font scale, reduce-motion), with a live Appearance dialog;
- icon rail shell and sliding selection pill;
- living rows (equalizer on the playing row);
- ambient hero (logo-colour glow for Live, blurred backdrop for VOD) and poster wall focus;
- Cmd+K palette (streams, categories, actions, profile switch);
- player chrome scrims and real PiP;
- zap carousel: neighbours only in fullscreen, the current card alone in docked and mini.

Slint features that carried it:
- states and transitions;
- `transform-scale`;
- drop shadows;
- radial and linear gradients;
- `always-on-top`/`no-frame` (PiP);
- `cross-axis-alignment`;
- the fontique fallback;
- the testing backend plus the software renderer for headless tests.

## Comparison
Measured 2026-11-15 on an M-series Mac, macOS, both builds with embedded mpv. The runtime numbers come from a copy of the real DB (290,693 streams, 906 categories, auto-refresh off). The script is `/tmp/cmp/measure.sh` (not committed).

| | egui | Slint |
|---|---|---|
| UI code | 6,673 lines Rust (60 files) | parity port: 4,570 Rust (33) + 2,681 `.slint` (38) = 7,251; after Ambient: 5,840 Rust (45) + 3,734 `.slint` (48) = 9,574 |
| Headless UI tests | none | 923 lines: behaviour (testing backend, 1.7 s) + 13 PNG snapshots (software renderer, 14 s) |
| Clean release build | 83 s | 145 s |
| Incremental debug build, one UI file touched | 1 s | 4 s (`.slint`), 3 s (Rust glue) |
| Crates in the dependency graph | 350 | 497 |
| Release binary, stripped | 20.8 MB | 23.8 MB |
| RSS, idle, after 10 s and after 40 s | 155 MB / 155 MB | 134 MB / 134 MB |
| CPU time, idle, 10 s to 40 s | 0.00 s | 0.10 s |

Notes:
- **Feature coverage:** the Slint port is not at parity yet (see Gaps). In particular, the Slint "items" status counts the whole tab, and egui counts the current category.
- **Text:**
  - Slint shapes Arabic RTL correctly (word order is right). egui renders Arabic words in reversed order, because it has no bidi.
  - Superscript letters (`ᵁᴴᴰ`) render once DejaVu is added to the fontique fallback chain (`slint_ui/fonts.rs`, `unstable-fontique-011` feature); a `.slint` font import alone only registers a named family.
- **Idle cost:** egui is fully idle when nothing changes. The Slint port wakes up a little, probably from the toast timer, which repeats even with no toasts.
- **Scrolling:** smoothness wasn't measured, because synthetic input doesn't reach the app on this machine.
- **Screenshots:** `/tmp/cmp/parabole.png` (egui) and `/tmp/cmp/parabole.png` (Slint), same DB, same first category.

## Dev-experience notes
(each agent appends 2–5 terse bullets: what was easier or harder than egui, and any Slint pitfalls hit)
- Phase 1: a lazy `Model` impl (`StreamModel`) gives virtualised lists for free; rows stay as `StreamRow` and `StreamItem` is built per visible row.
- Phase 1: all UI state lives behind one `thread_local` + `with_app`; callbacks and worker events re-enter it, so `try_borrow_mut` guards against re-entrancy.
- Phase 1: `ListView.viewport-y` is deprecated in 1.18; use `content-y`.
- Phase 1: images decode off-thread into `SharedPixelBuffer` (Send); `slint::Image` is not Send, so it is built on the UI thread.
- Phase 1: setting `HOME` breaks rustup; build first, then run the binary with `HOME=/tmp/...`.
- Dialogs: a `FocusScope` in `DialogHost` is needed for Esc, because the overlay is a sibling of the main `keys` scope and key events never bubble to it; focus is handed back to `keys` via a `closed` callback.
- Dialogs: `slint::include_modules!` only exports structs exported from `app.slint`, so new row structs must be added to its export line.
- Dialogs: a component cannot override a built-in `focus()`; use a differently named public function. `viewport-height` is deprecated for `content-height`.
- Player: mpv renders into its own FBO texture sized to the pane's physical px; `BorrowedOpenGLTextureBuilder` with `flip_y=false` + `BottomLeft` origin shows it upright. Rebuilding the `Image` only on resize is enough, since femtovg re-reads the texture each redraw.
- Player: femtovg keeps GL state, so the mpv render is wrapped in a save/restore of fbo, program, VAO, buffers, texture, viewport and the blend/scissor/depth/stencil/cull toggles.
- Player: `parent` is not allowed on a component's root element in `.slint`; position it at the instantiation site. A `PopupWindow` track menu and `Timer`-based control auto-hide (compare `animation-tick()`) both worked without Rust help.
- Player: `mod core;` next to the `core` crate works if you import with `self::core`; python's `http.server` can't seek, so test media needs `-movflags +faststart`.

- browse: Slint maps Cmd to `modifiers.control` on macOS; a `meta||control` check covers both.
- browse: a child without x/y inside a Rectangle is centered; PopupWindow x/y can't be set from a function (bind to root properties).
- browse: osascript can't send modifier combos; a small CGEvent swift helper can.

## Ambient S2b
- Done: `images.rs` size classes (`Logo`/`Poster`/`Backdrop`, per-class LRU, dominant colour in `images/fx.rs`), hero (`browse-hero.slint`, `browse/hero.rs`), poster focus scale/ring/shadow, hero collapse on scroll.
- Gaps: Live hero shows a `PLAYING` chip, not a progress bar (no EPG data). Movie resume time is `duration × progress` only when the provider duration is `HH:MM:SS`; otherwise plain "Resume". M3U movies have no info, so the hero uses the blurred poster as backdrop. Hover focus is not cleared if a hovered tile is destroyed by scrolling until the pointer moves. Hover focus applies to tiles only; list rows use the cursor. Hover cross-fade, collapse and tile scale were not exercised interactively (no input synthesis); only static screenshots.
- Deviations: `stream-list.slint` got 3 lines (scroll-y/scroll-room forwarding to `BrowseApi`); `stream_model.rs` got a `set_reset_hook` so the hero rebuilds after `set_rows`.
- Dev experience:
  - A component inside a `VerticalLayout` whose height follows `root.height` creates a binding loop (layoutinfo); place it outside the layout with absolute `y` and offset the layout.
  - `changed` handlers only attach to a component's own properties; forward child state (scroll position) through a global.
  - `ListView.viewport-height` is deprecated for `content-height`; slint-build warnings only show when the build script fails.
  - `transform-scale` + `drop-shadow-*` on a `clip: true` rectangle work, but the ListView clips scaled tiles at its edges; inset tiles by the overflow.
  - A fake Xtream server (python, ~40 lines, generated PNG posters) on 127.0.0.1 plus a sqlite `insert into sources` is the quickest offline smoke seed; `pkill -f` can kill the invoking shell, use `killall`.

## Ambient S2c
Gaps / deviations:
- `PaletteItem` has no `icon` field: the row icon is picked from `kind` in Slint. `PaletteApi.close` is a public function, not a callback.
- Touched outside the owned files, all minimal: `worker/mod.rs` (`Command::Search` / `Event::SearchResults`), `ui/events.rs` (empty arm for the new event), `slint_ui/events.rs`, `state.rs` + `mod.rs` (`palette` field, `palette::connect`), `browse/mod.rs` (`pub use series::open as open_series`), `dialog-host.slint` and `dialog-settings.slint` (appearance dialog + button).
- `Core.open-palette` is handled in `palette::connect`, not `callbacks.rs`. Cmd+K is in `PaletteApi.key` (toggles).
- The overlay component is `CommandPalette`, because `Palette` clashes with the std-widgets global.
- Appearance sliders/switch use the std-widgets colours (blue), not `Theme.accent`. Persistence saves on every change (slider drag writes the JSON per tick).
- Not exercised: keyboard nav and activating results in the running app (no accessibility rights to inject keys); search, rendering and the appearance dialog were verified by screenshot via a temporary env hook (removed).

Dev experience:
- Callbacks invoked from inside `with_app` are silently dropped (`try_borrow_mut`); every action that fires a Slint callback needs a `Timer::single_shot(ZERO)`.
- A user component named `Palette` shadows the `std-widgets` global of the same name with "Cannot access id", an error that points at the wrong file.
- `ListView.viewport-y` is deprecated for `content-y`; the error says so, so the fix was quick.
- Animating a derived `t` (0..1) bound to `open` gives enter and exit animation without state machines, and `Theme.motion` = 0 makes it snap.
- Slint runs no synthetic input without OS accessibility rights, so an env-var smoke hook was the practical way to screenshot overlays.
- `HorizontalLayout` defaults to `cross-axis-alignment: stretch`, so a child with a fixed `height` sits at the TOP of the row (an explicit `y` there is overwritten by the layout). Set `cross-axis-alignment: center` on rows with mixed heights; children without a height then shrink to preferred, so use `cross-axis-self-alignment: stretch` where one must fill.

## Ambient S2a
Gaps: VOD chrome (seek bar thumb/tooltip, remaining time), the "Go live" pill (behind-live >= 3 s) and `reduce-motion` were implemented but not exercised in a smoke run. PiP from fullscreen waits a fixed 900 ms for macOS' fullscreen-exit animation (`// shortcut:` in `controls.rs`). `app.slint` also drops `min-width/min-height` while `PlayerApi.pip` (needed to shrink to 480x270).
- Player: `BorrowedOpenGLTextureBuilder` with `flip_y=false` showed the video upside-down on femtovg; `flip_y=true` is correct (checked against an ffmpeg source frame).
- Player: window APIs beyond `set_fullscreen`/position (`drag_window`, `current_monitor`) need the `unstable-winit-030` Cargo feature plus `WinitWindowAccessor`; `always-on-top`/`no-frame` are plain `Window` properties bindable from `.slint`.
- Player: `states` with `in`/`out` transitions on `x` + `opacity` give the zap carousel slide-in/out with no Rust timers other than the 2 s auto-close; `Theme.motion` = 0 collapses them.
- Player: Slint callbacks must not run inside `with_app`; the PiP/fullscreen window calls are deferred with `Timer::single_shot(ZERO)`.
- Smoke: keyboard tests need a list row clicked first, otherwise the search box keeps focus and the `keys` FocusScope never sees the key.

## VM end-to-end tests
Real Slint app + embedded libmpv + real keyboard/pointer input, inside the UTM "Xubuntu" guest (aarch64, Linux, software GL). Nothing touches the host display, focus or input.

Run: `scripts/vm/e2e.sh all` (up, sync, build, test, fetch; exit code = test result). Steps also run alone: `up | sync | build | test | fetch | down`. `VM_HOST` overrides the guest IP (default: newest `xubuntu-vm` lease in `/var/db/dhcpd_leases`). Screenshots and logs land in `/tmp/vm-e2e/`. Run time: about 45 s for the tests, plus a 15-60 s incremental build.

What it does (`scripts/vm/guest-e2e.sh`, in the guest):
- Starts Xvfb `:99` (1600x1000) with xfwm4, three local HLS live channels (`ffmpeg -re`: ch1 `testsrc2`, ch2 blue, ch3 green), and a Range-capable server for the VOD mp4. It seeds a scratch `HOME` through `examples/vm_seed.rs` (M3U file source, embedded player, mpv args `--ao=null`, bilinear scaling, `--log-file`).
- Scenarios, each PASS/FAIL: `play-live`, `zap-down` (PgDn: blue), `zap-up`, `pause`, `fullscreen` (window = screen size, zap carousel shot), `mini` (<=500x300), `vod-seek` (seek bar shot, Right while paused changes the frame), `stop`, `mpv-args` (mpv.log exists, so stored `mpv_args` were applied).
- Player keys are only handled while the pointer is over the video (or fullscreen/mini), so each step moves the pointer there first. The docked video rect comes from the fixed layout (420 px pane at the right edge, 16 px padding, 16:9); the probe box is its middle band.

Limits:
- Linux/X11 + llvmpipe only: no macOS PiP, Spaces or Metal, and no real audio (`--ao=null`).
- llvmpipe renders mpv's default scaler as black lines (stock `mpv --vo=gpu` too), hence `--scale=bilinear --cscale=bilinear --dither=no`.
- Colours are checked on solid test channels; real provider streams only get the opt-in `E2E_REAL=1` run below.
- Needs no sudo in the guest. Only one build at a time (`-j3`, one bin): the guest has 3.4 GB RAM.

### Real source
`E2E_REAL=1 scripts/vm/e2e.sh test` plays the guest's own provider instead of the local media. Needs `~/.config/iptv-e2e/source.url` in the guest: one line, an Xtream `get.php?username=...&password=...&type=m3u_plus` URL, mode 0600. Optional `E2E_REAL_LIVE` / `E2E_REAL_VOD` (name substrings, searched with Ctrl+F; default: the first live row, the first movie). Pick the live name yourself: a provider's first row is often a separator or a stream that ends after 2 s, and the next one may burst faster than real time. Scenarios: `play-live`, `zap-down` (the frame changes), `pause`, `fullscreen`, `vod-seek`, `stop`, with only "not black" and "changes over time" checks (`zap-down` can't tell channels apart on moving video, so it waits 6 s and needs a lit, moving picture; `vod-seek` compares the seek bar and time text because movies often open on a still card); one stream at a time, about 3 min of playback.

Safety rules:
- The URL file is read only by the scripts: `vm_seed --real <file>` parses it and adds the source through `sources::detect` and `db.add_source`; the guest script keeps the username, password and host in shell variables (builtins only, never argv or env of a child).
- The DB lives in the per-run scratch `HOME`, which the exit trap removes, even on failure. mpv runs at its default log level with no log file; `app.log` is only counted for `panicked|ERROR`, never printed.
- Before anything is fetched, `redact.py` rewrites every text file in `~/e2e-out` with `***` for those values (also percent-encoded) and scans the screenshots; any leftover match deletes the output and fails with "credential leak in output".
- Nothing prints stream URLs, channel URL lists or playlist content; channel names are fine. If the ssh session itself dies mid-run, the guest may skip the redaction: do not fetch then.

### Watching a run
`E2E_DISPLAY=:0 scripts/vm/e2e.sh test` runs the same scenarios on the guest's own logged-in Xfce desktop (seat 0, `:0`) so you can watch them in the UTM window. It starts no Xvfb or WM and never kills the desktop's xfwm4; it only stops the app, the encoders and the http servers it started. It looks for the session's `XAUTHORITY` (`~/.Xauthority`, then `/run/user/<uid>/...`) and fails with a clear message if `xdpyinfo -display :0` cannot connect. Screen size is read from `xdpyinfo`, so fullscreen is checked against the real display (1280x800 here; xfwm4 maximizes the window into the 775 px work area).

Do not click or type inside the VM window during a run: the script injects keys and pointer moves on the same display, and your input would race with it.

Bugs this found (all fixed): stored `mpv_args` ignored by the Slint player, the video Image not repainted on X11 until something else dirtied it, PiP not shrinking a maximized window.

## UI review passes
Branches `ui/{nav-search,browse-density,dialogs,player-pane}` are merged into `exp/slint-ui`. Supersedes the older notes above where they differ.
- Shell: fixed 64px rail with labels (no hover expansion, no Favorites button); header search filters the current tab, Cmd/Ctrl+K palette searches everything; source, sort and season pickers share `DropPill`; status bar no longer repeats the profile.
- Palette: stream rows show their category (`Db::category_names`), plus the source when there are several.
- Browse: no hero on Live; VOD hero is 34% of the height (180–320px) and appears only once a backdrop loads; rows are 48px with the star on hover/favorite; sidebar has a filter field, is resizable (200–460px, saved) and shows the pin star in place of the count on hover. Dominant-colour code is gone.
- Dialogs: `DialogFrame`/`DialogBody`/`DialogFooter` (`dialog-frame.slint`) keep the footer fixed and scroll the body, max `min(600px, window - 220px)`. Sources is a list view plus an add/edit form; Settings has Playback/Players/Appearance tabs (no standalone Appearance dialog); Profiles has Switch, an Active badge and a "⋯" menu.
- Player: tooltips (`tip.slint`) with real shortcuts; docked pane shows tech line, position and a live channel list (±25 around the current one); shortcut help popover (`player-help.slint`); volume bar when the row is ≥360px; dock side and pane size are saved. Controls drop out by priority when the row is too narrow.
- Accessibility (`ui/a11y`): every custom control has `accessible-role`, a label and a default action; toggles, sliders and selected rows expose their state. Episode rows (`episode-row.slint`) have a keyboard cursor (arrows, PageUp/Down, Home/End, Enter) and a play button. Counts use correct singulars.

Pitfalls found:
- Slint 1.18 has no menu / menu-item accessible role; menu rows are `list-item`.
- `Tip` is clipped inside a `ListView` or `Flickable`, so the sidebar "+" and the profile "⋯" have a label but no tooltip.
- A layout inside the overlay host feeds the dialog's height into the window's size limits (layout loop); `DialogHost` centres with absolute x/y instead.
- `alignment: end` on a `HorizontalLayout` overrides stretch; use a zero-stretch spacer.
- `Persisted` has a hand-written `Default`; a new field must be added there too.

Gaps:
- Accessibility was only checked headless (`find_by_accessible_label`), never with a screen reader. The series tests fill the episode model directly (the fixture is M3U).
- Not exercised interactively (no input synthesis): tooltip delay, help popover open/close, channel-list click and scroll-into-view, star on hover, two-line row, equalizer, Compact density, the Profiles "⋯" menu, state restore across a restart.
- Sidebar width and dock settings are read back only on window close.
- Hero latch (keyed on tab + list title) was only checked in snapshots; its timing against late backdrops is unverified.
- Channel-list logos update on the next zap, not when the image loads. Help card key column is 96px; long Ctrl combos may be cut on Linux/Windows.
- Sources auto-refresh saves on every edit; an empty field saves 0.

## Default UI
The Slint UI is the default: `slint-ui` is in the default features (and implies `embedded-mpv`), `src/main.rs` is the Slint binary `parabole`, and the egui UI is `parabole-egui` (`src/bin/`). `--no-default-features` builds only the egui binary. Older commands above that pass `--features slint-ui` or `--bin` no longer need either.

- Player modes: one `VideoSurface` lives in `PlayerOverlay` for the whole session; docked it sits on the pane's `DockSlot` rect (published through `PlayerApi.dock-*`), in fullscreen/PiP it covers the window, so switching modes never recreates it. macOS fullscreen is winit's simple (non-space) fullscreen: no animation to wait for. The mpv render context is rebuilt only when the scale factor changes (display change); that re-selects `vid`, because freeing the context shuts mpv's video output down.
