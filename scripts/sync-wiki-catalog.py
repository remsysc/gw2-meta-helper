#!/usr/bin/env python3
import argparse
import base64
import json
import re
import urllib.request
from pathlib import Path

WIKI_DATA_URL = "https://wiki.guildwars2.com/index.php?title=Widget:Event_timer/data.json&action=raw"
API_MAPS_URL = "https://api.guildwars2.com/v2/maps?ids=all"
EXCLUDED_BARS = {"t", "festival-lc", "festival-ha", "festival-db"}

CATEGORY_MAP = {
    "Core Tyria": "core_tyria",
    "Living World Season 2": "living_world_season_2",
    "Heart of Thorns": "heart_of_thorns",
    "Living World Season 3": "living_world_season_3",
    "Path of Fire": "path_of_fire",
    "Living World Season 4": "living_world_season_4",
    "The Icebrood Saga": "icebrood_saga",
    "End of Dragons": "end_of_dragons",
    "Secrets of the Obscure": "secrets_of_the_obscure",
    "Janthir Wilds": "janthir_wilds",
    "Visions of Eternity": "visions_of_eternity",
    "Public Instances": "public_instances",
    "Special Events": "special_events",
}

PREFIX_WITH_BAR_NAME = {"core-la", "core-fi", "lws3-ld", "pof-co", "public-con"}

ZONE_ALIASES = {
    "convergence: mount balrior": "Mount Balrior",
    "convergence: outer nayos": "Outer Nayos",
    "convergence: nexus of eternity": "Wizard's Tower",
}


def fetch_json(url: str):
    req = urllib.request.Request(url, headers={"User-Agent": "gw2-meta-helper-sync/1.0"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.loads(resp.read().decode("utf-8"))


def decode_waypoint_id(chatlink: str):
    cleaned = chatlink.strip()
    if not (cleaned.startswith("[&") and cleaned.endswith("]")):
        return None
    try:
        raw = base64.b64decode(cleaned[2:-1])
    except Exception:
        return None
    if len(raw) < 5 or raw[0] != 0x04:
        return None
    return int.from_bytes(raw[1:5], "little")


def build_api_lookup():
    wp_to_map = {}
    for continent in (1, 2):
        url = f"https://api.guildwars2.com/v2/continents/{continent}/floors/1/regions?ids=all"
        try:
            regions = fetch_json(url)
        except Exception:
            continue
        for region in regions:
            for map_id_str, map_obj in region.get("maps", {}).items():
                map_id = int(map_id_str)
                map_name = map_obj.get("name", "")
                for poi_id_str, poi in map_obj.get("points_of_interest", {}).items():
                    if poi.get("type") == "waypoint":
                        wp_to_map[int(poi_id_str)] = (map_id, map_name)

    maps_by_name = {}
    for m in fetch_json(API_MAPS_URL):
        name = m.get("name", "").strip()
        if name and name.lower() not in maps_by_name:
            maps_by_name[name.lower()] = (int(m["id"]), name)

    return wp_to_map, maps_by_name


def slugify(text: str) -> str:
    slug = re.sub(r"[^a-z0-9]+", "_", text.lower()).strip("_")
    return slug or "event"


def expand_daily_occurrences(sequences: dict) -> list[tuple[int, int, int]]:
    partial = sequences.get("partial", [])
    pattern = sequences.get("pattern", [])
    timeline = []
    minute = 0

    for item in partial:
        dur = int(item["d"])
        timeline.append((str(item["r"]), minute, dur))
        minute += dur
        if minute >= 1440:
            break

    if pattern:
        while minute < 1440:
            progressed = False
            for item in pattern:
                dur = int(item["d"])
                if dur <= 0:
                    continue
                progressed = True
                timeline.append((str(item["r"]), minute, dur))
                minute += dur
                if minute >= 1440:
                    break
            if not progressed:
                break

    return [(seg_id, start, dur) for seg_id, start, dur in timeline if start < 1440]


def infer_schedule(starts: list[int]) -> dict:
    unique_starts = sorted(set(starts))
    if len(unique_starts) >= 2:
        diffs = {b - a for a, b in zip(unique_starts, unique_starts[1:])}
        if len(diffs) == 1:
            interval = diffs.pop()
            if interval > 0 and (1440 % interval == 0) and len(unique_starts) == (1440 // interval):
                return {
                    "type": "cycle",
                    "offset_minutes": unique_starts[0] % interval,
                    "interval_minutes": interval,
                }
    return {
        "type": "fixed_utc_minutes",
        "minutes_of_day": unique_starts,
    }


def main():
    parser = argparse.ArgumentParser(description="Sync catalog.json from GW2 Wiki Event_timers.")
    parser.add_argument("--wiki-json", help="Optional local path to Widget:Event_timer/data.json")
    parser.add_argument(
        "--output",
        default=str(Path(__file__).resolve().parent.parent / "crates" / "core" / "data" / "catalog.json"),
    )
    args = parser.parse_args()

    if args.wiki_json:
        with open(args.wiki_json, encoding="utf-8") as f:
            wiki = json.load(f)
    else:
        wiki = fetch_json(WIKI_DATA_URL)

    wp_to_map, maps_by_name = build_api_lookup()

    catalog = []
    seen_ids = set()
    unresolved = []

    for bar_key, bar in wiki.get("events", {}).items():
        if bar_key in EXCLUDED_BARS:
            continue
        category_raw = bar.get("category", "")
        category = CATEGORY_MAP.get(category_raw)
        if not category:
            continue

        bar_name = bar.get("name", "").strip()
        segments = bar.get("segments", {})
        occurrences = expand_daily_occurrences(bar.get("sequences", {}))

        by_seg = {}
        for seg_id, start_min, dur_min in occurrences:
            by_seg.setdefault(seg_id, []).append((start_min, dur_min))

        for seg_id, seg in segments.items():
            seg_name = seg.get("name", "").strip()
            chatlink = seg.get("chatlink", "").strip()
            if not seg_name or not chatlink:
                continue
            seg_occ = by_seg.get(str(seg_id), [])
            if not seg_occ:
                continue

            if bar_key in PREFIX_WITH_BAR_NAME:
                display_name = f"{bar_name}: {seg_name}"
            elif bar_key == "core-in":
                display_name = f"Scarlet's Invasions ({seg_name})"
            else:
                display_name = seg_name

            wp_id = decode_waypoint_id(chatlink)
            map_info = wp_to_map.get(wp_id) if wp_id is not None else None
            if not map_info:
                map_info = maps_by_name.get(bar_name.lower())
            if not map_info:
                map_info = maps_by_name.get(seg_name.lower())
            if not map_info:
                alias_zone = ZONE_ALIASES.get(display_name.lower())
                if alias_zone:
                    map_info = maps_by_name.get(alias_zone.lower())

            if not map_info:
                unresolved.append((bar_key, display_name, chatlink, wp_id))
                continue

            map_id, zone_name = map_info
            starts = [s for s, _ in seg_occ]
            duration_minutes = max(1, min(d for _, d in seg_occ))

            base_id = f"{slugify(bar_key)}_{slugify(seg_name)}"
            event_id = base_id
            suffix = 2
            while event_id in seen_ids:
                event_id = f"{base_id}_{suffix}"
                suffix += 1
            seen_ids.add(event_id)

            event_kind = "world_boss" if bar_key in ("core-wb", "core-hwb") else "meta_event"

            catalog.append({
                "id": event_id,
                "name": display_name,
                "zone": zone_name,
                "bar_name": bar_name,
                "category": category,
                "kind": event_kind,
                "map_id": map_id,
                "waypoint_code": chatlink,
                "schedule": infer_schedule(starts),
                "duration_minutes": duration_minutes,
            })

    out_path = Path(args.output)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(catalog, f, indent=2)
        f.write("\n")

    print(f"Wrote {len(catalog)} events to {out_path}")
    if unresolved:
        print(f"Unresolved ({len(unresolved)}): {unresolved}")


if __name__ == "__main__":
    main()
