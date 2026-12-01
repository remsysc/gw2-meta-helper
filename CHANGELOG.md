# Changelog

All notable changes to `gw2-meta-helper` live in this file. The project follows semantic versioning.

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
