# Watchlist and catalog

Watchlist and catalog lets a user search built-in Guild Wars 2 world bosses and meta events, add events to their personal watchlist with a repeat schedule, inspect live countdown status, and remove events.

## Sub-features

- `catalog-search` filters built-in events by name, zone, category, or kind (`world_boss` / `meta_event`).
- `watchlist-add` adds an event with `always`, `daily`, or `weekly` repeat mode and default `[5, 1]` minute reminders.
- `watchlist-status` displays upcoming countdowns, UTC start times, and live status.
- `watchlist-remove` removes a watched event without affecting other entries.

## How to get to it (user POV)

- Press `ALT+SHIFT+M` or choose `Open Meta Helper` in the Raidcore Nexus Quick Access menu, filter by `All Types` / `World Bosses` / `Meta Events`, and click `+ Add Event` -> `Catalog`.
- Click `Quick Add Popular Bosses & Metas` when the watchlist is empty.
- Run `catalog`, `watch`, `status`, and `unwatch` via `verify-gw2-meta-helper.sh exec`.

## Driving it with verify-gw2-meta-helper

Preconditions:

- Isolated run initialized via `launch <run_id>` and verified via `doctor <run_id>`.
- `state.json` has an empty `watchlist`.

- **Search catalog.** Filter for Heart of Thorns meta events matching `octovine` and verify world-boss filtering. Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> catalog --category heart_of_thorns --kind meta_event --search octovine` and `exec <run_id> catalog --kind world_boss`. First output includes `hot_ab_battle_in_tarir_octovine` (`map_id: 1043`, `"[&BAIIAAA=]"`), and the world boss filter returns 13 world bosses (`core-wb` + `core-hwb`).
- **Watch an event.** Add `hot_ab_battle_in_tarir_octovine` as a `daily` event. Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> watch --event hot_ab_battle_in_tarir_octovine --repeat daily`. Stdout shows `"event_id": "hot_ab_battle_in_tarir_octovine"`, `"repeat_mode": "daily"`, and `"lead_times_minutes": [5, 1]`.
- **Confirm status view.** Inspect the watchlist at `2023-11-15T00:50:00Z` (`1700009400`). Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> status --now-utc 1700009400`. Stdout lists `hot_ab_battle_in_tarir_octovine` with `seconds_until_next: 600` (`01:00 UTC`), `is_live: false`, `is_done: false`.
- **Remove watched event.** Remove `hot_ab_battle_in_tarir_octovine`. Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> unwatch --event hot_ab_battle_in_tarir_octovine`, then re-run `status --now-utc 1700009400`. First output shows `"removed": true`; `status` outputs `[]`.
- **Proof.** Save the stdout of `catalog`, `watch`, `status`, `unwatch`, and a copy of `/tmp/gw2-meta-helper-verify-<run_id>/state.json` to `/tmp/gw2-meta-helper-proofs/<run_id>/`.

## Gotchas

- In the CLI driver, watching an already-watched event updates its `repeat_mode`; in the addon UI, `watch_event` is a no-op for already-watched entries and repeat mode is edited inline in the watchlist table.
- Category names on the CLI use `snake_case`: `core_tyria` (legacy alias `world_boss`), `living_world_season_2` (or `living_world_season2`), `heart_of_thorns`, `living_world_season_3` (`living_world_season3`), `path_of_fire`, `living_world_season_4` (`living_world_season4`), `icebrood_saga`, `end_of_dragons`, `secrets_of_the_obscure`, `janthir_wilds`, `visions_of_eternity`, `public_instances`, `special_events`, and `custom`.
- Use `--kind world_boss` or `--kind meta_event` to filter world bosses vs. meta events.
- `status` sorts in watchlist insertion order in the CLI output, while the in-game UI sorts live and nearest-countdown events first.
