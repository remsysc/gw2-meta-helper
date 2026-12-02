# Changelog

All notable changes to `gw2-meta-helper` live in this file. The project follows semantic versioning.

## [0.4.0] - 2026-12-02

### Added

- Clickable event names in the watchlist and catalog to copy waypoint chat links, plus an inline **Auto-copy WP** toggle in the tracker window.
- Background Guild Wars 2 API completion sync (`worldbosses` and `mapchests`) with two-way daily completion reconciliation when entries clear on reset.
- Optional **1 min reminder even when already on map** setting (without overwriting the clipboard).
- **Test Multi Alert** button in Nexus Options to preview simultaneous event alerts.

### Changed

- Consolidated simultaneous 5-minute and 1-minute event alerts into a single compact top-center tray (`##meta_alert_tray`) instead of stacking separate floating boxes down the screen.
- Capped the collapsed tray to 3 rows with an inline `+N more` / `Less` toggle, compact `WP` / `Done` / `X` row actions, and a single header `X` button to dismiss all alerts at once.

### Fixed

- Skipped automatic waypoint clipboard overwrite when multiple events alert in the same tick so simultaneous alerts do not race the clipboard; clicking an event row or `WP` button copies its waypoint on demand.

## [0.3.0] - 2026-12-02

### Added

- `EventKind` (`world_boss` and `meta_event`) and `bar_name` metadata across all 78 events in `catalog.json` plus `--kind` filtering in `gw2-meta-helper-driver`.
- **All Types**, **World Bosses**, and **Meta Events** filter buttons in the main tracker window, Timeline view, and Catalog browser, plus an **Event Type** selector on custom events.
- GW2 Wiki-style horizontal **Timeline** tab in the main window showing grouped event and world boss bars in chronological UTC order with a live red `NOW` line, `-2h` / `Now` / `+2h` controls, `Watched only` toggle, hover tooltips, left-click watch toggle, and right-click waypoint copy.

## [0.2.0] - 2026-12-02

### Added

- Full Guild Wars 2 Wiki `Event timers` catalog (78 events across Core Tyria, Living World Seasons 2 to 4, Heart of Thorns, Path of Fire, The Icebrood Saga, End of Dragons, Secrets of the Obscure, Janthir Wilds, Visions of Eternity, and Public Instances).
- Reproducible catalog generator script at `scripts/sync-wiki-catalog.py` using `Widget:Event_timer/data.json` and the official Guild Wars 2 API.
- Direct Win32 `CF_UNICODETEXT` clipboard writes alongside ImGui clipboard copy so waypoint links copy reliably on Windows and Proton even when the main tracker window is closed.
- Automatic alert banner dismissal when MumbleLink reports arrival on the event's `map_id`.

### Changed

- Expanded `EventCategory` to match every non-festival category on the Guild Wars 2 Wiki `Event timers` page, keeping `"world_boss"` as a deserialization alias for `core_tyria`.
- Sorted the catalog browser by live and upcoming countdown and updated starter pack IDs to match the Wiki catalog.

## [0.1.0] - 2026-12-02

### Added

- Workspace and Raidcore Nexus `cdylib` addon crate (`gw2_meta_helper.dll`) using `nexus-rs` and MumbleLink.
- Built-in catalog of 20 Guild Wars 2 world bosses and expansion meta events with UTC schedules and waypoint chat links.
- Watchlist window (`ALT+SHIFT+M` or Nexus Quick Access menu) with `Upcoming`, `All`, and `Done` tabs, color-coded countdowns, `[On map]` status badges, and one-click `WP`, `Done`, `Mute`, and remove actions.
- Add event modal with searchable catalog filters and a custom event form supporting repeating cycles, fixed UTC start times, and MumbleLink current-map auto-fill.
- Floating 5-minute warning and 1-minute urgent alert banners with automatic waypoint clipboard copy, `Copy WP`, `Mark Done`, and `Dismiss` actions.
- MumbleLink `map_id` suppression that skips alerts and clipboard writes when you are already on the target map.
- `Always`, `Daily` (`00:00 UTC`), and `Weekly` (Monday `07:30 UTC`) completion resets, plus optional active-window auto-completion when you are on the target map.
- Headless Linux verification driver (`gw2-meta-helper-driver`) and `.agents/skills/verify-gw2-meta-helper/`.
