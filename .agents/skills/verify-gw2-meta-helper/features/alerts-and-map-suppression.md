# Alerts and map suppression

Alerts and map suppression fires a 5-minute warning and a 1-minute urgent alert with waypoint copy emission when a watched event approaches start, deduplicates repeated ticks, and silences both the alert and clipboard write when the player is already on the target map.

## Sub-features

- `alert-warning-5m` emits `CopyWaypoint` and `ShowAlert` (`severity: "warning"`) inside the 5-minute window.
- `alert-dedup` suppresses duplicate alerts for the same `(event_id, occurrence_utc, lead_time_minutes)`.
- `alert-map-suppress` suppresses both `ShowAlert` and `CopyWaypoint` when `current_map_id` equals the event's `map_id`.
- `alert-urgent-1m` emits `CopyWaypoint` and `ShowAlert` (`severity: "urgent"`) inside the 1-minute window when off-map.

## How to get to it (user POV)

- Watch any event in the `GW2 Meta Helper` window and remain in game on another map as the event crosses 5 minutes and 1 minute before start.
- Preview the banners directly in Nexus Options -> `GW2 Meta Helper` -> `Test 5m Alert` / `Test 1m Alert`.
- Drive `watch` and `tick` with `--now-utc` and `--map-id` via `verify-gw2-meta-helper.sh exec`.

## Driving it with verify-gw2-meta-helper

Preconditions:

- Isolated run initialized via `launch <run_id>` and verified via `doctor <run_id>`.
- Reference timestamp `1700006400` (`00:00:00 UTC`), when `core_hwb_tequatl_the_sunless` (`map_id: 53`, `[&BNABAAA=]`) starts.

- **Watch Tequatl.** Add `core_hwb_tequatl_the_sunless` with `daily` repeat. Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> watch --event core_hwb_tequatl_the_sunless --repeat daily`. Exit code `0`.
- **Trigger 5-minute warning off-map.** Tick at T-295s (`1700006105`) on Queensdale (`--map-id 15`). Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> tick --now-utc 1700006105 --map-id 15`. Stdout returns `copy_waypoint` with `"[&BNABAAA=]"` and `show_alert` with `"lead_time_minutes": 5`, `"severity": "warning"`, `"copied_waypoint": true`.
- **Verify deduplication.** Tick again at T-250s (`1700006150`) on map `15`. Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> tick --now-utc 1700006150 --map-id 15`. Stdout returns `[]`.
- **Verify map suppression at 1 minute.** Tick at T-55s (`1700006345`) while already on Sparkfly Fen (`--map-id 53`). Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> tick --now-utc 1700006345 --map-id 53`. Stdout returns `[]` and does not emit `copy_waypoint`.
- **Verify urgent 1-minute alert off-map.** Tick at T-50s (`1700006350`) on map `15`. Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> tick --now-utc 1700006350 --map-id 15`. Stdout returns `copy_waypoint` with `"[&BNABAAA=]"` and `show_alert` with `"lead_time_minutes": 1`, `"severity": "urgent"`, `"copied_waypoint": true`.
- **Proof.** Save every `tick` output and `/tmp/gw2-meta-helper-verify-<run_id>/state.json` to `/tmp/gw2-meta-helper-proofs/<run_id>/`.

## Gotchas

- `runtime.json` stores fired `(event_id, occurrence_utc, lead_time_minutes)` keys across CLI calls; deleting `runtime.json` resets deduplication.
- `--map-id 0` is treated by the engine as "not in a map" (`None`) and does not suppress alerts.
- In-game, arriving on the event's `map_id` also automatically dismisses any active non-test alert banner on the next frame, and waypoint copies execute both Win32 `CF_UNICODETEXT` and ImGui `ui.set_clipboard_text`.
- Live floating ImGui rendering, arrival auto-dismissal, and actual OS clipboard writes are not tested by the Linux CLI driver and require in-game Raidcore Nexus verification.
