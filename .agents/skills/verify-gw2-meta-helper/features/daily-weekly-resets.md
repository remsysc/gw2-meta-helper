# Daily and weekly resets

Daily and weekly resets silences completed events for the rest of the current reward window and automatically re-arms them when the daily (`00:00 UTC`) or weekly (Monday `07:30 UTC`) reset passes.

## Sub-features

- `reset-manual-done` marks an event done and supports `Undo`.
- `reset-auto-complete` marks a `daily` or `weekly` event done when on the target map while the event is live.
- `reset-daily-boundary` re-arms `daily` events for occurrences at or after `00:00 UTC`.
- `reset-weekly-boundary` holds `weekly` events silent across daily resets until Monday `07:30 UTC`.

## How to get to it (user POV)

- Click `Done` or `Undo` on a watched event row in `GW2 Meta Helper`, or click `Mark Done` on an active alert banner.
- Enter the target map while a watched `daily` or `weekly` event is `LIVE` with auto-complete enabled.
- Drive `done`, `undo`, `tick`, and `status` via `verify-gw2-meta-helper.sh exec`.

## Driving it with verify-gw2-meta-helper

Preconditions:

- Isolated run initialized via `launch <run_id>` and verified via `doctor <run_id>`.
- `1700006400` is `00:00:00 UTC` (daily reset); `1700465400` is Monday `07:30:00 UTC` (weekly reset).

- **Auto-complete on target map during live window.** Watch `core_hwb_tequatl_the_sunless` as `daily` and tick at `1700006430` (30s after start) with `--map-id 53`. Run `exec <run_id> watch --event core_hwb_tequatl_the_sunless --repeat daily` then `exec <run_id> tick --now-utc 1700006430 --map-id 53`. Output emits `auto_completed` with `"completed_at_utc": 1700006430`.
- **Silence within same daily window.** Tick 50s before Tequatl's `03:00 UTC` spawn (`1700017150`) off-map (`--map-id 15`). Output is `[]`, and `status --now-utc 1700017150` shows `"is_done": true`.
- **Re-arm for next daily reset.** Tick 50s before the next day's `00:00 UTC` spawn (`1700092750`, whose `next_start_utc` is `1700092800`). Output emits `copy_waypoint` and `show_alert` (`lead_time_minutes: 1`) because `next_start_utc` falls in the new daily window.
- **Weekly reset hold and release.** Watch `core_wb_the_shatterer` as `weekly`, run `exec <run_id> done --event core_wb_the_shatterer --now-utc 1700465399` (1s before Monday `07:30 UTC`), check `status --now-utc 1700465399` (`"is_done": true`), then check `status --now-utc 1700465400` (`"is_done": false`).
- **Proof.** Capture `tick`, `done`, and `status` outputs alongside `state.json` in `/tmp/gw2-meta-helper-proofs/<run_id>/`.

## Gotchas

- Being on the target map *before* the event starts suppresses alerts without triggering `auto_completed`; auto-complete only triggers when `active_start_utc` is present.
- `Always` repeat events never auto-complete and never enter the `Done` state.
- An event completed on Day 1 still alerts at `23:55 UTC` if its `next_start_utc` is `00:00 UTC` of Day 2, because the next spawn lands in the fresh reset window.
