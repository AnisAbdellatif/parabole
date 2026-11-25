# Core split — phase 2 extraction plan (from audit of src/slint_ui, 2026-11-25)

Goal: everything a second UI (e.g. SwiftUI over FFI) would otherwise re-implement lives in `crates/core`.
The Slint side keeps only: property/model setting, callbacks wiring, timers, window/GL code, and mapping
plain core view structs → Slint structs. Line refs are approximate (pre-split paths under src/slint_ui/).

General rules for every wave
- New core code takes/returns plain Rust types (model.rs, std, core structs). No slint, no closures over UI.
- Pattern: core returns a plain *view struct* or a `Vec<Effect>`; the Slint adapter applies it.
- Move existing tests with the logic; add a test for any newly pure function that has a branch.
- Duplicates get ONE core copy: `initials` (stream_model.rs:29, carousel.rs:16, push.rs:31 — check the
  third differs), `fmt_time`/`fmt_hms` (sync.rs, hero.rs:29), `now()` (sports/mod.rs:100, sources.rs:15,
  scan.rs:69, epg::format::now_secs), `sort_key` (filters.rs:9, sidebar.rs:141). `ago` in dialogs/sources.rs:21
  and dialogs/guides.rs:20 differ in wording: keep both, name them distinctly in one core `text.rs`.
  `matches` sidebar.rs:27 (substring) vs scan.rs:18 (all words) differ: name distinctly.
- Shared helpers go in `crates/core/src/text.rs` (initials, fmt_hms, ago_*, count/plural, MOD_LABEL).

## Wave 1 (parallel-safe, disjoint files)
W1a images: I1 `Lru` (images.rs:17-50) → core images/lru.rs; I2 job queue + Size classes (images.rs:56-111)
  → core images/queue.rs; I3 pending/failed-retry(600s)/`is_http` validation + `decode(&[u8], Size) -> Option<RgbaImage>`
  (thumbnail rules) → core images/loader.rs generic over the cached value; I4 images/fx.rs as-is.
  Slint keeps `RgbaImage -> slint::Image` conversion + invoke_from_event_loop. Merge into existing `imgcache` module
  (core/src/imgcache/) rather than a new `images` module.
W1b epg+sports: E1 epg/mod.rs:21-54 (now_next_for, player_line), E2 epg/guide.rs:9-73 (guide_view), E3
  epg/guide_pick.rs:8-93 (search/link/unlink) → core epg/view.rs, epg/pick.rs. S1-S3 sports/mod.rs + push.rs
  non-Slint parts → core sports/view/state.rs (SportsState, wants_tick, on_update, select_row, step_day,
  apply_settings, request_cmd, view()). Timers stay in UI.
W1c dialogs: D3 settings form validate/apply/load (dialogs/settings.rs:14-83,135-188) → core settings/form.rs;
  D4/D5 source rows/account_text/submit/parse_hours → core sources/dialog.rs; D6 guides dialog (incl. `scrub`
  — security: hides URLs in errors) → core epg/guides_dialog.rs; D7 profiles flows → core profiles/dialog.rs;
  D8 scan picker → core smart/scan_picker.rs; D9 trakt dialog state machine + https-only open_url → core
  trakt/dialog.rs; D10 group save → core browse/groups.rs; D12 Appearance (appearance.rs:7-54, dialogs/appearance.rs:13-24)
  → core settings/appearance.rs, Slint keeps apply()/rgb().
W1d palette: D1 palette/mod.rs:53-185 (PaletteState, rebuild, on_edit) → core palette/build.rs; D2
  palette/run.rs:20-72 → core palette/run.rs returning Vec<Effect>.

## Wave 2 (player; after wave 1 merged)
P1 playback.rs:109-191 tick → core playback/tick.rs `step(...) -> Vec<TickAction>`;
P2 on_embed_play/stop_embedded → playback/lifecycle.rs; P3 save_position/autonext_choice/autonext_due → Session methods;
P4 switch_to_alternate → playback/alternate.rs; P5 keys.rs key→action map, clamps (VOL_MAX dup in controls.rs:13),
help rows, zap helpers → playback/keys.rs (UI keeps Slint Key → PlayerKey); P6 sync.rs view model → playback/view.rs
`PlayerView`; P7 carousel indices/pane_rows → playback/carousel.rs; P9 player/mod.rs:118-131 event routing.
Worker scan-handle flags written from UI (playback.rs:41,68) → methods on worker::Handle.

## Wave 3 (browse + app state; last, cross-cutting)
A1 `Sel` + `Persisted` (state.rs:17-105) → core app/state.rs. A2 split `SlintApp` into core `AppCore` (db, writer,
worker, state, profiles, sources, categories, groups, smart, scan_status, play_req, playing_id, search_applied,
refreshing, browse) + Slint `SlintApp { core, win, models, timers, images }`. A3 toasts queue → core app/toasts.rs;
Writer gets a completion-callback form. A4 bootstrap (mod.rs:46-152) → core app/bootstrap.rs `init(path, wake)`.
B1 data.rs:95-228 reload_* + selection validity + query dispatch → core app/browse_state.rs. B2/B3 push.rs titles,
status, profile/source view → app/text.rs, app/profiles.rs. B4 callbacks.rs nav (Tab enum, switch_tab, select).
B5/B6 sidebar rows + category menu; B7 row menu; B8 browse/rows.rs RowAction::run → Effects; B9 filters (grid_view,
chips); B10 edit mode; B11 empty states; B12 series state; B13 details InfoStore (enum InfoState instead of 0..3);
B14 hero_view; B15 smart view; B16 scan view; B17 groups jobs; B18 stream_model row_view; P10 events.rs reduce.
Platform services become host callbacks: clipboard (browse/mod.rs:143-161 arboard), file picker
(dialogs/source_callbacks.rs:61 rfd).

Out of scope (pure widget/window wiring): callbacks wiring, wiring.rs, fonts.rs, dock_icon.rs, player/video.rs,
player/pip.rs, controls.rs.
