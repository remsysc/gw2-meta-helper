# gw2-meta-helper

A Raidcore Nexus addon for Guild Wars 2 that tracks meta events and world bosses, fires 5-minute and 1-minute alerts, copies waypoints to your clipboard while staying quiet on the target map, and resets daily or weekly completions on UTC boundaries.

## Features

- Built-in catalog of 78 events synced from the Guild Wars 2 Wiki [Event timers](https://wiki.guildwars2.com/wiki/Event_timers) schedule across Core Tyria, Living World Seasons 2 to 4, Heart of Thorns, Path of Fire, The Icebrood Saga, End of Dragons, Secrets of the Obscure, Janthir Wilds, Visions of Eternity, and Public Instances.
- Filter controls for **All Types**, **World Bosses**, and **Meta Events** across the watchlist, Timeline view, and Catalog browser.
- Horizontal GW2 Wiki-style **Timeline** tab displaying grouped event and world boss bars in UTC order with a live `NOW` line, `-2h` and `+2h` shifting, left-click watch toggle, and right-click waypoint copy.
- Custom event form supporting repeating UTC cycles, fixed UTC start times, and a **Use Current Map** button populated from MumbleLink.
- Consolidated compact alert tray for 5-minute warning and 1-minute urgent notifications (capped at 3 visible rows with `+N more` expansion, `WP`, `Done`, and `X` controls, and automatic dismissal upon arriving on the event map).
- Automatic waypoint clipboard copy when an alert fires (via Win32 clipboard and ImGui), with a global toggle in Nexus options.
- MumbleLink `map_id` suppression that silences alerts and skips clipboard overwrites when you are already on the event map.
- `Always`, `Daily` (00:00 UTC), and `Weekly` (Monday 07:30 UTC) repeat modes, optional auto-completion when you are on the target map while an event is live, optional 1-minute on-map reminders, and background GW2 API completion sync for world bosses and Hero's Choice chests.

## Install

1. Install [Raidcore Nexus](https://raidcore.gg/Nexus) in your Guild Wars 2 directory.
2. Download `gw2_meta_helper.dll` from [GitHub Releases](https://github.com/remsysc/gw2-meta-helper/releases).
3. Copy `gw2_meta_helper.dll` into your Guild Wars 2 `addons` folder.
	- Linux Steam Proton path: `~/.local/share/Steam/steamapps/common/Guild Wars 2/addons/gw2_meta_helper.dll`
	- Windows path: `<Guild Wars 2>\addons\gw2_meta_helper.dll`
4. Launch Guild Wars 2 and press `ALT+SHIFT+M` (or open the Nexus Quick Access menu) to open **GW2 Meta Helper**.

## Develop and test on Linux

Run the core unit tests and linter natively on Linux:

```bash
cargo test
cargo clippy -p gw2-meta-helper-core --all-targets -- -D warnings
```

Run an isolated headless verification journey against the core engine and JSON persistence:

```bash
.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh launch local-check
.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh doctor local-check
.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh exec local-check catalog --search octovine
.agents/skills/verify-gw2-meta-helper/scripts/verify-gw2-meta-helper.sh cleanup local-check
```

Refresh `crates/core/data/catalog.json` from the Guild Wars 2 Wiki and official API:

```bash
python3 scripts/sync-wiki-catalog.py
```

Cross-compile the Windows and Proton DLL from Linux after installing `rustup` and `cargo-xwin`:

```bash
rustup target add x86_64-pc-windows-msvc
cargo install --locked cargo-xwin
./scripts/build-dll.sh
```

The script writes the DLL to `target/x86_64-pc-windows-msvc/release/gw2_meta_helper.dll`.

## Release

Workspace crates inherit their semantic version from `[workspace.package].version` in `Cargo.toml`.

1. Update `[workspace.package].version` in `Cargo.toml` and move unreleased notes into a versioned heading in `CHANGELOG.md`.
2. Commit the version bump and tag the commit as `vX.Y.Z`.
3. Push `main` and the `vX.Y.Z` tag to GitHub. The release workflow tests `crates/core` on Linux, builds `gw2_meta_helper.dll` on `windows-latest`, and publishes the DLL as a GitHub Release asset.
