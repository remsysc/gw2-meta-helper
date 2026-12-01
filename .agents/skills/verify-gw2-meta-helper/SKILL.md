---
name: verify-gw2-meta-helper
description: "Verify gw2-meta-helper event watching, UTC scheduling, 5m/1m alerts, MumbleLink map suppression, daily/weekly resets, and custom event validation using the isolated Linux verification driver and persisted JSON state."
---

# Verify gw2-meta-helper

Drives the `gw2-meta-helper` scheduling, alerting, reset, and persistence engine (`gw2-meta-helper-core`) through the headless `gw2-meta-helper-driver` binary using isolated per-run `state.json` and `runtime.json` files.

Read [`features/README.md`](features/README.md) before running a verification journey.

## Launch

Build the driver and initialize an isolated verification workspace and proof directory for `<run_id>`:

```bash
.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh launch <run_id>
```

What readiness looks like:
- `cargo build` exits `0` and produces `target/debug/gw2-meta-helper-driver`.
- `/tmp/gw2-meta-helper-verify-<run_id>` exists for disposable `state.json` and `runtime.json`.
- `/tmp/gw2-meta-helper-proofs/<run_id>` exists for proof artifacts.
- `storage::load_state` initializes `PersistedState::default()` and embeds all 78 built-in GW2 events from `catalog.json`.

Teardown is handled by **Cleanup** below.

## Doctor

Run the read-only health check before driving any feature:

```bash
.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh doctor <run_id>
```

Confirm exit code `0` and JSON output showing `"status": "ok"`, `"catalog_count": 78`, and `"state_path": "/tmp/gw2-meta-helper-verify-<run_id>/state.json"`. Do not share `<run_id>` across concurrent runs.

## Drive

Run any feature journey through the helper's `exec` subcommand:

```bash
.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> <subcommand> [args...]
```

Available driver subcommands:
- `catalog [--search <text>] [--category <snake_case>] [--kind world_boss|meta_event]`
- `watch --event <id> [--repeat always|daily|weekly]`
- `unwatch --event <id>`
- `add-custom --name <name> --zone <zone> --map-id <u32> --waypoint <wp> (--cycle <offset:interval> | --fixed <HH:MM,...>) --duration <min> [--repeat always|daily|weekly]`
- `tick --now-utc <unix_sec> [--map-id <u32>]`
- `done --event <id> --now-utc <unix_sec>`
- `undo --event <id>`
- `status --now-utc <unix_sec> [--map-id <u32>]`

Follow the exact journeys in [`features/`](features/README.md):
- [Watchlist and catalog](features/watchlist-and-catalog.md)
- [Timeline](features/timeline.md)
- [Alerts and map suppression](features/alerts-and-map-suppression.md)
- [Daily and weekly resets](features/daily-weekly-resets.md)
- [Custom events](features/custom-events.md)

## Evidence

Save every proof run's command transcripts (command, stdout, stderr, exit code) and a copy of `/tmp/gw2-meta-helper-verify-<run_id>/state.json` into `/tmp/gw2-meta-helper-proofs/<run_id>/` before cleanup.

Proof standards:
- Drive the real `gw2-meta-helper-driver` CLI against real persisted JSON (`state.json` and `runtime.json`) rather than calling internal test-only functions.
- Capture both the triggering action (`tick`, `watch`, `done`, `add-custom`) and a second read-only view (`status` or saved `state.json`).

### Stand-in boundary (Linux driver vs. live GW2 + Raidcore Nexus)

| Surface | Verified by this skill | Requires live GW2 + Raidcore Nexus (`.dll`) |
| --- | --- | --- |
| Built-in 78-event catalog, search & kind filter | Yes (`catalog`, `--kind`) | In-game `All Types` / `World Bosses` / `Meta Events` UI buttons |
| Wiki-style horizontal Timeline (`occurrences_in_window`) | `cargo test` unit test only | Horizontal ImGui bars, `NOW` line, and bar clicks |
| Custom event validation & persistence | Yes | Custom form `Use Current Map (<id>)` button & `Event Type` combo |
| UTC schedule math & midnight wrap | Yes | — |
| 5m / 1m alert firing & deduplication | Yes | Floating ImGui alert banner & arrival auto-dismiss |
| MumbleLink `map_id` suppression & auto-complete | Simulated via `--map-id` flag | Live shared-memory read from `Gw2-64.exe` |
| `CopyWaypoint` action emission | Yes (`AlertAction::CopyWaypoint`) | Win32 `CF_UNICODETEXT` + `ui.set_clipboard_text` via Wine/Windows |
| Daily (`00:00 UTC`) & Weekly (`Mon 07:30 UTC`) resets | Yes | — |

Any row with an entry in the right-hand column remains unverified at the OS/game boundary until `gw2_meta_helper.dll` is built with `scripts/build-dll.sh` and loaded inside Raidcore Nexus.

## Cleanup

Tear down disposable run state while preserving proof artifacts:

```bash
.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh cleanup <run_id>
```

Never delete `/tmp/gw2-meta-helper-proofs/<run_id>` during cleanup. Verify after cleanup that `/tmp/gw2-meta-helper-verify-<run_id>` is gone and `/tmp/gw2-meta-helper-proofs/<run_id>` still contains your captured evidence.

## Helpers

- [verify-gw2-meta-helper.sh](scripts/verify-gw2-meta-helper.sh): builds the driver, initializes isolated `/tmp/gw2-meta-helper-verify-<run_id>` state, runs `doctor` and `exec` subcommands against that isolated state, and cleans up without touching `/tmp/gw2-meta-helper-proofs/<run_id>`.
