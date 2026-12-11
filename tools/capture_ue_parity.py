"""Capture a deterministic Unreal Engine 5.9 parity baseline fixture in PIE.

Armed inside a running PIE session on random_dungeonmagic_level5 by
run_ue_parity_capture.ps1 via claude-ue5/pipeline/blender_numpy/ue_exec.py.

Args: output_json_path tag
"""
import json
import math
import os
import sys
import traceback
import unreal

__keep__ = True

OUT_PATH = sys.argv[1] if len(sys.argv) > 1 else r"E:\code\tbc-rust\tbc-rust\fixtures\ue5-parity-baseline.json"
TAG = sys.argv[2] if len(sys.argv) > 2 else "gate3"

V = unreal.Vector
GS = unreal.GameplayStatics

w = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem).get_game_world()
assert w is not None, "PIE is not running"
gens = GS.get_all_actors_of_class(w, unreal.RDDungeonGenerator)
assert len(gens) > 0, "RDDungeonGenerator not found in PIE world"
gen = gens[0]
pc = GS.get_player_controller(w, 0)
pawn = pc.get_controlled_pawn()
assert pawn is not None, "Player pawn not found"


def r2(val):
    return round(float(val), 2)


def r4(val):
    return round(float(val), 4)


def vec3(v):
    return [r2(v.x), r2(v.y), r2(v.z)]


def vec2(v):
    return [r2(v.x), r2(v.y)]


def now():
    return float(GS.get_time_seconds(w))


def wait(sec):
    t0 = now()
    while now() - t0 < sec:
        yield


def alive(m):
    try:
        return m is not None and unreal.SystemLibrary.is_valid(m) and not m.is_dead()
    except Exception:
        return False


def clip_len(anim):
    if anim is None:
        return None
    for attr in ("get_play_length",):
        fn = getattr(anim, attr, None)
        if callable(fn):
            try:
                return r4(fn())
            except Exception:
                pass
    try:
        return r4(anim.get_editor_property("sequence_length"))
    except Exception:
        return None


def capture_walkable_grid(sec, tile_size, section_tiles):
    """Build the 84x84 walkable tile grid using room free tiles + corridor path queries."""
    smin = sec.get_section_min()
    grid = [[False] * section_tiles for _ in range(section_tiles)]

    def world_to_tile(pt):
        tx = int(math.floor((pt.x - smin.x) / tile_size))
        ty = int(math.floor((pt.y - smin.y) / tile_size))
        return tx, ty

    def tile_center(tx, ty):
        return V(smin.x + (tx + 0.5) * tile_size, smin.y + (ty + 0.5) * tile_size, 100.0)

    num_rooms = int(sec.get_num_rooms())
    for i in range(num_rooms):
        for pt in sec.get_room_free_tiles(i):
            tx, ty = world_to_tile(pt)
            if 0 <= tx < section_tiles and 0 <= ty < section_tiles:
                grid[ty][tx] = True

    start_ref = gen.get_start_room_center()
    # Mark portal paths and corridor tiles along block center lines.
    portals = list(sec.get_portal_points())
    for pp in portals:
        path = sec.find_path_world(start_ref, pp)
        for pt in path:
            tx, ty = world_to_tile(pt)
            if 0 <= tx < section_tiles and 0 <= ty < section_tiles:
                grid[ty][tx] = True

    # Check all remaining tiles on block center lanes (blocks 0..6, lanes 5 and 6)
    # and doorway tiles adjacent to rooms using FindPathWorld.
    block_tiles = int(gen.get_editor_property("block_tiles"))
    lane_indices = set()
    for b in range(section_tiles // block_tiles):
        lane_indices.add(b * block_tiles + (block_tiles // 2 - 1))
        lane_indices.add(b * block_tiles + (block_tiles // 2))

    for ty in range(section_tiles):
        for tx in range(section_tiles):
            if grid[ty][tx]:
                continue
            if tx not in lane_indices and ty not in lane_indices:
                continue
            tc = tile_center(tx, ty)
            path = sec.find_path_world(tc, start_ref)
            if len(path) > 0 and math.hypot(path[0].x - tc.x, path[0].y - tc.y) < tile_size * 0.4:
                grid[ty][tx] = True

    rows = ["".join("." if cell else "#" for cell in row) for row in grid]
    walkable_count = sum(1 for row in grid for cell in row if cell)
    return rows, walkable_count


def capture_section_summary(sec, tile_size, section_tiles, include_grid=False):
    smin = sec.get_section_min()
    coord = sec.get_editor_property("coord")
    num_rooms = int(sec.get_num_rooms())
    rooms = []
    for i in range(num_rooms):
        center = sec.get_room_center(i)
        bmin, bmax = sec.get_room_bounds(i)
        free_tiles = sec.get_room_free_tiles(i)
        rooms.append({
            "index": i,
            "kind": str(sec.get_room_kind(i)),
            "shape": str(sec.get_room_shape(i)),
            "center_cm": vec3(center),
            "bounds_min_cm": vec2(bmin),
            "bounds_max_cm": vec2(bmax),
            "free_tile_count": len(free_tiles),
        })

    portals = []
    for pp in sec.get_portal_points():
        tx = int(math.floor((pp.x - smin.x) / tile_size))
        ty = int(math.floor((pp.y - smin.y) / tile_size))
        portals.append({
            "world_cm": vec3(pp),
            "tile": [tx, ty],
        })

    monsters = []
    for m in list(sec.get_editor_property("spawned_monsters")):
        if m is None or not unreal.SystemLibrary.is_valid(m):
            continue
        loc = m.get_actor_location()
        cap = m.capsule_component
        mv = m.character_movement
        monsters.append({
            "spawn_index": int(m.get_editor_property("spawn_index")),
            "name": str(m.get_editor_property("monster_name")),
            "title": str(m.get_editor_property("title")),
            "tier": int(m.get_editor_property("tier")),
            "room_index": int(sec.room_at(loc)),
            "location_cm": vec3(loc),
            "capsule_radius_cm": r2(cap.get_scaled_capsule_radius()),
            "capsule_half_height_cm": r2(cap.get_scaled_capsule_half_height()),
            "reach_radius_cm": r2(m.get_reach_radius18()),
            "health": r2(m.get_health()),
            "max_health": r2(m.get_max_health()),
            "damage": r2(m.get_damage()),
            "walk_speed_cm_s": r2(mv.get_editor_property("max_walk_speed")),
        })

    num_containers = int(sec.get_num_containers())
    containers = []
    for i in range(min(num_containers, 12)):
        cloc = sec.get_container_location(i)
        containers.append({
            "index": i,
            "kind": str(sec.get_container_kind(i)),
            "room_index": int(sec.room_at(cloc)),
            "location_cm": vec3(cloc),
            "looted": bool(sec.is_container_looted(i)),
        })

    out = {
        "coord": [int(coord.x), int(coord.y)],
        "seed": int(sec.get_editor_property("seed")),
        "section_min_cm": vec2(smin),
        "num_rooms": num_rooms,
        "reachable_rooms": int(sec.count_reachable_rooms()),
        "num_doors": int(sec.get_num_doors()),
        "num_containers": num_containers,
        "monsters_planned": int(sec.get_editor_property("monsters_planned")),
        "portals": portals,
        "rooms": rooms,
        "monsters": monsters,
        "sample_containers": containers,
    }
    if include_grid:
        rows, walkable_count = capture_walkable_grid(sec, tile_size, section_tiles)
        out["walkable_tile_count"] = walkable_count
        out["walkable_rows"] = rows
    return out


def stand_by(m, gap=140.0):
    sec = m.get_editor_property("section")
    ml = m.get_actor_location()
    rad = float(m.capsule_component.get_scaled_capsule_radius())
    prad = float(pawn.capsule_component.get_scaled_capsule_radius())
    best = None
    for k in range(16):
        a = k * math.pi / 8.0
        q = V(ml.x + math.cos(a) * (gap + rad + prad), ml.y + math.sin(a) * (gap + rad + prad), ml.z)
        path = sec.find_path_world(q, ml)
        if sec.room_at(q) == sec.room_at(ml) and len(path) > 0 and math.hypot(path[0].x - q.x, path[0].y - q.y) < 135.0:
            if best is None or len(path) < best[0]:
                best = (len(path), q)
    if best is None:
        way = sec.find_path_world(ml, gen.get_start_room_center())
        q = way[min(1, len(way) - 1)] if len(way) > 1 else V(ml.x + rad + prad + 60.0, ml.y, ml.z)
    else:
        q = best[1]
    pawn.set_actor_location(V(q.x, q.y, 100.0), False, True)
    yaw = math.degrees(math.atan2(ml.y - q.y, ml.x - q.x))
    pawn.set_actor_rotation(unreal.Rotator(roll=0.0, pitch=0.0, yaw=yaw), True)
    pc.set_control_rotation(unreal.Rotator(roll=0.0, pitch=-15.0, yaw=yaw))
    return q


def run_capture():
    yield from wait(1.0)
    cb = gen.get_player_combat()
    assert cb is not None, "Player combat component not found"
    cb.set_scripted_only(True)

    tile_size = float(gen.get_editor_property("tile_size"))
    section_tiles = int(gen.get_editor_property("section_tiles"))
    block_tiles = int(gen.get_editor_property("block_tiles"))

    def gp(name, default=None):
        try:
            return gen.get_editor_property(name)
        except Exception:
            return default

    generator_cfg = {
        "tile_size_cm": r2(tile_size),
        "section_tiles": section_tiles,
        "block_tiles": block_tiles,
        "room_height_cm": r2(gp("room_height", 0.0)),
        "corridor_height_cm": r2(gp("corridor_height", 0.0)),
        "start_seed": int(gp("start_seed", 0)),
        "fixed_session_seed": int(gp("fixed_session_seed", 0)),
        "monster_coverage": r4(gp("monster_coverage", 0.0)),
        "b_combat": bool(gp("combat", False)),
        "player_max_health": r2(gp("player_max_health", 0.0)),
        "start_monster_health": r4(gp("start_monster_health", 0.0)),
        "start_monster_damage": r4(gp("start_monster_damage", 0.0)),
        "runtime_monster_health": r4(gp("runtime_monster_health", 0.0)),
        "runtime_monster_damage": r4(gp("runtime_monster_damage", 0.0)),
        "aggro_distance_cm": r2(gp("aggro_distance", 0.0)),
        "lose_distance_cm": r2(gp("lose_distance", 0.0)),
        "chase_speed_scale": r4(gp("chase_speed_scale", 0.0)),
        "max_chase_speed_cm_s": r2(gp("max_chase_speed", 0.0)),
        "regen_delay_s": r2(gp("regen_delay", 0.0)),
        "regen_per_second": r2(gp("regen_per_second", 0.0)),
        "respawn_seconds": r2(gp("respawn_seconds", 0.0)),
        "container_loot_chance": r4(gp("container_loot_chance", 0.0)),
        "max_items_per_container": int(gp("max_items_per_container", 0)),
        "tier_health": [r4(x) for x in (gp("tier_health", []) or [])],
        "tier_damage": [r4(x) for x in (gp("tier_damage", []) or [])],
        "tier_speed": [r4(x) for x in (gp("tier_speed", []) or [])],
        "tier_attack_interval": [r4(x) for x in (gp("tier_attack_interval", []) or [])],
    }

    # Capture Rat and all Tier-1 monster definitions from generator.
    tier1_monster_defs = []
    rat_def = None
    for md in list(gp("monsters", []) or []):
        m_tier = int(md.get_editor_property("tier"))
        m_name = str(md.get_editor_property("name"))
        m_title = str(md.get_editor_property("title"))
        if m_tier == 1 or m_name.lower() == "rat" or m_title.lower() == "rat":
            entry = {
                "name": m_name,
                "title": m_title,
                "tier": m_tier,
                "health_factor": r4(md.get_editor_property("health_factor")),
                "damage_factor": r4(md.get_editor_property("damage_factor")),
                "walk_speed_cm_s": r2(md.get_editor_property("walk_speed")),
                "capsule_radius_cm": r2(md.get_editor_property("capsule_radius")),
                "capsule_half_height_cm": r2(md.get_editor_property("capsule_half_height")),
                "attack_reach_cm": r2(md.get_editor_property("reach")),
                "attack_interval_s": r4(md.get_editor_property("attack_interval")),
                "attack_clip_durations_s": [clip_len(a) for a in list(md.get_editor_property("attacks") or [])],
                "attack_hit_times_s": [r4(t) for t in list(md.get_editor_property("hit_times") or [])],
            }
            tier1_monster_defs.append(entry)
            if m_name.lower() == "rat" or m_title.lower() == "rat":
                rat_def = entry

    # Player & weapon baseline.
    cap = pawn.capsule_component
    mv = pawn.character_movement
    start_loc = pawn.get_actor_location()
    start_center = gen.get_start_room_center()
    sec0 = gen.get_section(unreal.IntPoint(0, 0))
    assert sec0 is not None, "Start section (0, 0) not found"

    weapons = []
    for wd in list(gp("weapons", []) or []):
        weapons.append({
            "name": str(wd.get_editor_property("name")),
            "label": str(wd.get_editor_property("label")),
            "damage": r2(wd.get_editor_property("damage")),
            "reach_cm": r2(wd.get_editor_property("reach")),
            "arc_deg": r2(wd.get_editor_property("arc")),
            "play_rate": r4(wd.get_editor_property("play_rate")),
            "is_spell": bool(wd.get_editor_property("spell")),
            "attack_clip_durations_s": [clip_len(a) for a in list(wd.get_editor_property("attacks") or [])],
            "attack_starts_s": [r4(x) for x in list(wd.get_editor_property("attack_starts") or [])],
            "attack_ends_s": [r4(x) for x in list(wd.get_editor_property("attack_ends") or [])],
            "hit_times_s": [r4(x) for x in list(wd.get_editor_property("hit_times") or [])],
        })

    player_baseline = {
        "hero_name": str(gp("default_hero", "")),
        "pawn_class": pawn.get_class().get_name(),
        "capsule_radius_cm": r2(cap.get_scaled_capsule_radius()),
        "capsule_half_height_cm": r2(cap.get_scaled_capsule_half_height()),
        "max_walk_speed_cm_s": r2(mv.get_editor_property("max_walk_speed")),
        "start_location_cm": vec3(start_loc),
        "start_room_center_cm": vec3(start_center),
        "start_room_index": int(sec0.room_at(start_center)),
        "health": r2(cb.get_health()),
        "max_health": r2(cb.get_max_health()),
        "weapon_index": int(cb.get_weapon_index()),
        "weapon_name": str(cb.get_weapon_name()),
        "weapons": weapons,
    }

    # Capture start section (0, 0) BEFORE combat modifies monster state.
    start_section = capture_section_summary(sec0, tile_size, section_tiles, include_grid=True)

    # Movement / wall collision probe from start room center in 4 cardinal directions.
    wall_traces = {}
    origin = V(start_center.x, start_center.y, 100.0)
    for label, dx, dy in [("east", 1.0, 0.0), ("west", -1.0, 0.0), ("north", 0.0, 1.0), ("south", 0.0, -1.0)]:
        end = V(origin.x + dx * 4000.0, origin.y + dy * 4000.0, origin.z)
        hit = unreal.SystemLibrary.line_trace_single(
            w, origin, end, unreal.TraceTypeQuery.TRACE_TYPE_QUERY1, False, [pawn],
            unreal.DrawDebugTrace.NONE, True
        )
        if hit is not None:
            tup = hit.to_tuple()
            # (blocking_hit, initial_overlap, time, distance, location, impact_point, ...)
            wall_traces[label] = {
                "hit": bool(tup[0]),
                "distance_cm": r2(tup[3]),
                "impact_cm": vec3(tup[5]),
            }
        else:
            wall_traces[label] = {"hit": False, "distance_cm": None, "impact_cm": None}

    # Pick live monsters in (0, 0) sorted by spawn_index for deterministic combat traces.
    live0 = [
        m for m in list(sec0.get_editor_property("spawned_monsters"))
        if alive(m)
    ]
    live0.sort(key=lambda m: int(m.get_editor_property("spawn_index")))

    player_attack_trace = None
    if len(live0) >= 1:
        target = live0[0]
        m_name = str(target.get_editor_property("monster_name"))
        m_title = str(target.get_editor_property("title"))
        m_hp0 = float(target.get_health())
        m_max_hp = float(target.get_max_health())
        q = stand_by(target, gap=120.0)
        yield from wait(0.15)
        ml = target.get_actor_location()
        pl = pawn.get_actor_location()
        dist0 = math.hypot(ml.x - pl.x, ml.y - pl.y)

        # First swing timing measurement.
        t0 = now()
        started = bool(cb.start_attack())
        hit_time = None
        m_hp_after_first = m_hp0
        while cb.is_attacking() and now() - t0 < 5.0:
            cur_hp = float(target.get_health())
            if hit_time is None and cur_hp < m_hp0 - 0.01:
                hit_time = now() - t0
                m_hp_after_first = cur_hp
            yield
        attack_dur = now() - t0
        if hit_time is None and float(target.get_health()) < m_hp0 - 0.01:
            hit_time = attack_dur
            m_hp_after_first = float(target.get_health())

        # Finish killing the monster.
        swings = 1
        while alive(target) and swings < 20:
            stand_by(target, gap=120.0)
            if cb.start_attack():
                swings += 1
                ts = now()
                while cb.is_attacking() and now() - ts < 5.0:
                    yield
            yield from wait(0.1)

        player_attack_trace = {
            "spawn_index": int(target.get_editor_property("spawn_index")),
            "monster_name": m_name,
            "monster_title": m_title,
            "center_distance_cm": r2(dist0),
            "attack_started": started,
            "first_hit_time_s": r4(hit_time) if hit_time is not None else None,
            "first_attack_duration_s": r4(attack_dur),
            "monster_hp_before": r2(m_hp0),
            "monster_max_hp": r2(m_max_hp),
            "monster_hp_after_first_hit": r2(m_hp_after_first),
            "first_hit_damage": r2(m_hp0 - m_hp_after_first),
            "swings_to_kill": swings,
            "monster_dead": bool(target.is_dead()),
            "player_kills_after": int(cb.get_editor_property("kills")),
            "player_damage_dealt_total": r2(cb.get_editor_property("damage_dealt")),
        }

    # Enemy attack trace on a second live monster in (0, 0).
    enemy_attack_trace = None
    if len(live0) >= 2:
        attacker = live0[1]
        p_hp0 = float(cb.get_health())
        stand_by(attacker, gap=80.0)
        t0 = now()
        notice_time = None
        hit_time = None
        while now() - t0 < 8.0:
            if notice_time is None and attacker.is_aggro():
                notice_time = now() - t0
            if float(cb.get_health()) < p_hp0 - 0.01:
                hit_time = now() - t0
                break
            yield
        p_hp1 = float(cb.get_health())
        enemy_attack_trace = {
            "spawn_index": int(attacker.get_editor_property("spawn_index")),
            "monster_name": str(attacker.get_editor_property("monster_name")),
            "monster_title": str(attacker.get_editor_property("title")),
            "monster_damage_stat": r2(attacker.get_damage()),
            "player_hp_before": r2(p_hp0),
            "player_hp_after": r2(p_hp1),
            "damage_taken": r2(p_hp0 - p_hp1),
            "notice_time_s": r4(notice_time) if notice_time is not None else None,
            "hit_time_s": r4(hit_time) if hit_time is not None else None,
            "enemy_attacks_made": int(attacker.get_editor_property("attacks_made")),
            "enemy_hits_landed": int(attacker.get_editor_property("hits_landed")),
        }

    # Save / carry state lines from URDCombatComponent::GetStateLines.
    state_lines = [str(s) for s in list(cb.get_state_lines())]

    # Move near east portal of (0, 0) to trigger generation of adjacent section (1, 0) if not yet present.
    east_portals = [p for p in sec0.get_portal_points() if p.x > start_center.x + 10000.0]
    adjacent_section = None
    if east_portals:
        ep = east_portals[0]
        pawn.set_actor_location(V(ep.x - 600.0, ep.y, 100.0), False, True)
        t_wait = now()
        sec1 = None
        while now() - t_wait < 12.0:
            sec1 = gen.get_section(unreal.IntPoint(1, 0))
            if sec1 is not None and not sec1.is_building():
                break
            yield
        if sec1 is not None and not sec1.is_building():
            adjacent_section = capture_section_summary(sec1, tile_size, section_tiles, include_grid=False)

    result = {
        "schema_version": 1,
        "engine_version": str(unreal.SystemLibrary.get_engine_version()),
        "level": "random_dungeonmagic_level5",
        "generator": generator_cfg,
        "rat_definition": rat_def,
        "tier1_monster_definitions": tier1_monster_defs,
        "player": player_baseline,
        "start_section": start_section,
        "adjacent_section_east": adjacent_section,
        "route": {
            "wall_traces_from_start_center": wall_traces,
            "player_attack_trace": player_attack_trace,
            "enemy_attack_trace": enemy_attack_trace,
            "carry_state_lines": state_lines,
        },
    }

    os.makedirs(os.path.dirname(os.path.abspath(OUT_PATH)), exist_ok=True)
    with open(OUT_PATH, "w", encoding="utf-8") as fh:
        json.dump(result, fh, indent=2, sort_keys=True)
        fh.write("\n")

    unreal.log(f"UEPARITY done | {TAG} | ok | wrote {OUT_PATH}")


_gen = run_capture()
_handle = None


def _tick(_dt):
    global _handle
    try:
        next(_gen)
    except StopIteration:
        if _handle is not None:
            unreal.unregister_slate_post_tick_callback(_handle)
            _handle = None
    except Exception:
        tb = traceback.format_exc().replace("\n", " | ")
        unreal.log_error(f"UEPARITY error | {TAG} | {tb}")
        if _handle is not None:
            unreal.unregister_slate_post_tick_callback(_handle)
            _handle = None


_handle = unreal.register_slate_post_tick_callback(_tick)
print("ue parity capture armed")
