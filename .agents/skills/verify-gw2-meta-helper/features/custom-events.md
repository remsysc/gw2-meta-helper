# Custom events

Custom events lets a user define new repeating-cycle or fixed-UTC timers with a map ID and waypoint link, rejects invalid inputs before saving, and persists custom definitions across restarts.

## Sub-features

- `custom-add-cycle` creates and watches a custom repeating-cycle event.
- `custom-add-fixed` creates and watches a custom fixed-UTC-times event.
- `custom-validation` rejects empty names, malformed waypoint links, zero durations, zero cycle intervals, empty fixed-UTC schedules, out-of-range UTC times, or duplicate event IDs.
- `custom-persistence` preserves custom definitions in `state.json` across `status` and `tick` invocations.

## How to get to it (user POV)

- Open `+ Add Event` -> `Custom Event`, fill the form (selecting `Event Type` and optionally clicking `Use Current Map (<map_id>)` when in a map), and click `Save & Watch`.
- Drive `add-custom`, `status`, and `tick` via `verify-gw2-meta-helper.sh exec`.

## Driving it with verify-gw2-meta-helper

Preconditions:

- Isolated run initialized via `launch <run_id>` and verified via `doctor <run_id>`.

- **Reject invalid waypoint.** Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> add-custom --name "Bad WP" --zone "Test" --map-id 1509 --waypoint "bad-wp" --fixed "01:00" --duration 15`. Exit code is `1` and stderr contains `Waypoint code must look like [&BNABAAA=] or be empty.`.
- **Add valid fixed-UTC custom event.** Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> add-custom --name "Wizard Convergence" --zone "Wizard's Tower" --map-id 1509 --waypoint "[&BB8OAAA=]" --fixed "01:30, 13:30" --duration 20 --repeat daily`. Exit code is `0` and stdout shows `"id": "custom_wizard_convergence"` and `"is_custom": true`.
- **Confirm persistence and alerting.** Run `exec <run_id> status --now-utc 1700011700` (`01:28:20 UTC`, 100s before `01:30 UTC`) and `exec <run_id> tick --now-utc 1700011700 --map-id 15`. `status` lists `custom_wizard_convergence` with `seconds_until_next: 100`, and `tick` emits `copy_waypoint` (`"[&BB8OAAA=]"`) and `show_alert` (`lead_time_minutes: 5`).
- **Proof.** Capture the validation error stderr, `add-custom` JSON, `status` JSON, `tick` JSON, and `/tmp/gw2-meta-helper-verify-<run_id>/state.json` in `/tmp/gw2-meta-helper-proofs/<run_id>/`.

## Gotchas

- `add-custom` also inserts a `WatchEntry` into `watchlist` automatically, matching the UI's `Save & Watch` button.
- Removing a custom event from the watchlist via `unwatch` removes the `WatchEntry`, while keeping the `EventDefinition` inside `state.json`'s `custom_events` array.
- The UI's `Use Current Map (<map_id>)` button reads `AddonState.current_map_id` (populated from `MumbleLink`; disabled as `(Join a map to auto-fill)` when off-map) and the UI lets you choose `Event Type` (`Meta Event` / `World Boss`), whereas the headless CLI `add-custom` defaults to `meta_event`.
