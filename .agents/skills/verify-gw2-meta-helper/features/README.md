# GW2 Meta Helper verification map

This directory is the maintained source for verifying the user-facing behavior of `gw2-meta-helper`. Read this index before driving the app, then follow the matching feature file as the recipe.

## Baseline preconditions

- Launch an isolated verification workspace with `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh launch <run_id>`.
- Use a unique `<run_id>` per concurrent run so `/tmp/gw2-meta-helper-verify-<run_id>` is never shared.
- Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh doctor <run_id>` and confirm `"status": "ok"` and `"catalog_count": 78`.
- Never point a verification run at a live Raidcore Nexus `addons/gw2_meta_helper/state.json` directory.

## Driving conventions

- Start every recipe from a clean `launch <run_id>` baseline unless its preconditions state otherwise.
- Run all actions through `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> ...`.
- Treat quoted flags, UTC timestamps, and event IDs as literal.
- Verify mutations through both the command output and a second read-only view (`status` or `/tmp/gw2-meta-helper-verify-<run_id>/state.json`).
- Keep proof artifacts in `/tmp/gw2-meta-helper-proofs/<run_id>/` and never delete them during cleanup.

## Proof and skip reporting

- Capture the command, stdout, stderr, and exit code for every action in `/tmp/gw2-meta-helper-proofs/<run_id>/`.
- Capture a copy of `state.json` alongside command transcripts before running `cleanup <run_id>`.
- Record the feature ID and driver subcommand for each proof artifact.
- Report any unreached in-game surface (ImGui UI, live MumbleLink shared memory, Win32/Wine clipboard) honestly as unverified at the OS/game boundary.

## Feature entry contract

Each feature file starts with an H1 title and one paragraph describing the user-visible behavior. It then uses exactly four H2 sections in this order:

1. `Sub-features` lists short IDs with one line for each behavior.
2. `How to get to it (user POV)` lists every user entry point.
3. `Driving it with verify-gw2-meta-helper` starts with `Preconditions:` and pairs each action with an exact command and observable result.
4. `Gotchas` lists traps that can waste or invalidate a verification run.

## Features

- [Watchlist and catalog](./watchlist-and-catalog.md) covers searching the 78-event catalog, filtering by kind (`world_boss` or `meta_event`), adding events with a repeat mode, reading countdown status, and removing watched events.
- [Timeline](./timeline.md) covers the GW2 Wiki-style horizontal timeline view, time-shifting, kind/search filtering, and verified-unreachable in-game prerequisites.
- [Alerts and map suppression](./alerts-and-map-suppression.md) covers 5-minute warning and 1-minute urgent alerts, deduplication, waypoint auto-copy emission, MumbleLink map suppression, and arrival banner auto-dismissal.
- [Daily and weekly resets](./daily-weekly-resets.md) covers manual `Done`, active-window on-map auto-complete, `00:00 UTC` daily reset, Monday `07:30 UTC` weekly reset, and `Always` repeat behavior.
- [Custom events](./custom-events.md) covers adding cycle and fixed-UTC custom events, input validation errors, and persistence across reloads.
