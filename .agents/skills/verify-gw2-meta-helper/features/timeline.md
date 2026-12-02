# Timeline

Timeline displays all matching Guild Wars 2 events and world bosses on horizontal grouped UTC bars with a live red `NOW` cursor line, time-shifting (`-2h` / `Now` / `+2h`), type/search/watched filtering, left-click watch toggling, and right-click waypoint copying.

## Sub-features

- `timeline-window` computes event occurrence spans overlapping a 2-hour UTC window (`occurrences_in_window`), including events crossing `00:00 UTC` midnight.
- `timeline-bars` groups events by category and `display_bar_name()` in GW2 Wiki `Event timers` order.
- `timeline-filters` filters bars by `All Types` / `World Bosses` / `Meta Events`, `Watched only`, and text search, and shifts the 2-hour window via `-2h`, `Now`, and `+2h`.
- `timeline-actions` toggles watch state on left-click and copies the segment's waypoint on right-click.

## How to get to it (user POV)

- Press `ALT+SHIFT+M` or choose `Open Meta Helper` in the Raidcore Nexus Quick Access menu, then click the `Timeline` tab in the `GW2 Meta Helper` header bar.
- Hover any colored block to view its UTC start/end time, countdown, and waypoint; left-click to watch/unwatch or right-click to copy its waypoint.

## Driving it with verify-gw2-meta-helper

Preconditions:

- Full interactive Timeline rendering and mouse interactions (`crates/addon/src/ui/timeline_view.rs`) are `verified-unreachable` from the Linux CLI driver because they require a Windows/Proton Guild Wars 2 client running Raidcore Nexus with `gw2_meta_helper.dll` loaded.
- Underlying UTC window-span math and kind filtering can be verified on Linux.

- **Verify timeline span math.** Run `cargo test --offline -p gw2-meta-helper-core occurrences_in_window`. Test `schedule::tests::occurrences_in_window_handles_midnight_overlap_and_cycle` passes (`exit 0`).
- **Verify kind-filtered event set.** Run `.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec <run_id> catalog --kind world_boss` and `exec <run_id> catalog --kind meta_event`. Outputs return 13 world bosses (`bar_name`: `"World bosses"` / `"Hard world bosses"`) and 65 meta events across all Wiki categories.
- **Proof.** Record the `cargo test` output and `catalog --kind` outputs in `/tmp/gw2-meta-helper-proofs/<run_id>/`, and mark live ImGui rendering/clicks as `verified-unreachable` unless tested inside Guild Wars 2.

## Gotchas

- `Timeline` has no headless CLI renderer; never claim the horizontal ImGui drawing or mouse click handlers were verified from `verify-gw2-meta-helper.sh`.
- Custom events without a `bar_name` fall back to `zone` via `EventDefinition::display_bar_name()`.
