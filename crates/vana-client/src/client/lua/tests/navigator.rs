mod audit;

use super::repo_mod_vm;
use crate::client::ground::Ground;
use crate::dat::zone;
use glam::Vec3;
use mlua::Table;
use std::path::Path;

#[cfg(target_os = "android")]
#[test]
fn android_adds_navigator_disabled_and_keeps_player_choices() {
    use super::super::{android_defaults_at, ensure_touch_controls, manifest, read_json};
    use std::fs;
    let root = std::env::temp_dir().join(format!("vana-gps-{}-{}", std::process::id(), getrandom::u64().unwrap()));
    let mods = root.join("mods");
    let data = root.join("mod-data");
    let mut cfg = crate::config::Config::default();
    assert!(ensure_touch_controls(&mods, &data, &mut cfg));
    let grants = data.join("grants.json");
    let prior = read_json(&grants);
    assert!(android_defaults_at(&mods, &data, &mut cfg));
    let dir = mods.join("navigator");
    let m = manifest::read(&dir).unwrap();
    assert_eq!(m.name, "Navigator");
    assert_eq!(m.id, "navigator");
    assert_eq!(m.permissions, ["input.capture"]);
    assert!(cfg.mods.iter().any(|r| r.name == m.id && !r.enabled));
    let mut granted = read_json(&grants);
    assert_eq!(granted["touch-controls"], prior["touch-controls"]);
    assert_eq!(granted["navigator"], serde_json::json!(["input.capture"]));
    let vm = repo_mod_vm(&dir);
    vm.lua.load(std::fs::read(dir.join("init.lua")).unwrap()).exec().unwrap();
    assert!(!dir.join("tests").exists());
    cfg.mods.iter_mut().find(|r| r.name == m.id).unwrap().enabled = true;
    assert!(!android_defaults_at(&mods, &data, &mut cfg));
    assert!(cfg.mods.iter().any(|r| r.name == m.id && r.enabled));
    cfg.mods.iter_mut().find(|r| r.name == m.id).unwrap().enabled = false;
    granted["navigator"] = serde_json::json!([]);
    fs::write(&grants, serde_json::to_vec(&granted).unwrap()).unwrap();
    assert!(!android_defaults_at(&mods, &data, &mut cfg));
    assert!(!cfg.mods.iter().any(|r| r.name == m.id && r.enabled));
    assert_eq!(read_json(&grants), granted);
    fs::remove_dir_all(&root).unwrap();
}

#[cfg(target_os = "android")]
#[test]
fn zone_links_match_the_clients_walking_exits() {
    let vm = repo_mod_vm(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/navigator"));
    let links = vm.lua.load("return require('links')").eval::<Table>().unwrap();
    let mut rows = Vec::new();
    for pair in links.pairs::<u16, Table>() {
        let (from, row) = pair.unwrap();
        for i in (1..=row.raw_len()).step_by(2) {
            let token = row.get::<String>(i).unwrap();
            let to = row.get::<u16>(i + 1).unwrap();
            rows.push(format!("{from} {token} {to}"));
        }
    }
    let mut want: Vec<_> = include_str!("../../../../data/zonelines.txt")
        .lines()
        .filter(|s| !s.starts_with('#') && s.split_whitespace().next() != s.split_whitespace().last())
        .collect();
    rows.sort();
    want.sort();
    assert_eq!(rows, want);
}

#[test]
#[ignore = "requires a local FFXI installation"]
fn port_jeuno_direct_exits() {
    for start in [[52.5, -1.58, 0.], [0., 0., 0.], [-13., 8., -36.]] {
        eprintln!("Lower Jeuno from {start:?}");
        check_crossing_at(246, 245, "z6u2", start);
    }
    check_crossing_at(246, 126, "z6u4", [-13., 8., -36.]);
}

#[test]
#[ignore = "requires a local FFXI installation"]
fn qufim_to_lower_delkfutts_from_port_jeuno() {
    // Zone-in point from Port Jeuno, on the tunnel floor below the island.
    check_crossing_at(126, 184, "z3i4", [139.997, 8.903, -476.956]);
}

/// An offline crossing with the player's own collision files. No game session or movement input.
#[test]
#[ignore = "requires a local FFXI installation"]
fn west_ronfaure_exit_on_local_ground() {
    check_crossing(230, 100, "z6e2", None);
}

#[test]
#[ignore = "requires a local FFXI installation"]
fn east_sarutabaruta_to_windurst_woods() {
    // Near the gate, across the river, and beyond the ridges at different elevations.
    for start in [[-80., -400.], [-80., 0.], [200., -200.], [80., 120.], [-240., -120.]] {
        check_crossing(116, 241, "z380", Some(start));
    }
}

#[test]
#[ignore = "requires a local FFXI installation"]
fn tahrongi_to_woods_via_east_sarutabaruta() {
    check_crossing(117, 116, "z390", None);
    check_crossing(116, 241, "z380", None);
}

#[test]
#[ignore = "requires a local FFXI installation"]
fn destinations_in_installed_region_groups() {
    use crate::dat::names::{NameSource, Names};
    let dir = crate::config::Config::load().ffxi_dir();
    let index = crate::dat::DatIndex::open(&dir).unwrap();
    let dll = std::fs::read(crate::dat::ffximain(&dir)).unwrap();
    let groups = crate::client::map::region_groups(&dll);
    let source = Names::load(&index, crate::dat::items::Lang::En).unwrap();
    let mut names = vana_navigation::places::Places::default();
    for id in 1..=299u16 {
        if let Some(name) = source.place(id.into()) {
            names.add(id, &name);
        }
    }
    for (query, id) in [("Winders Woods", 241), ("East Hartford Connecticut", 116), ("Tarungi Canyon", 117)] {
        assert!(groups.iter().any(|(_, row)| row.contains(&id)), "no group for {id}");
        assert_eq!(names.ranked(query, 117, &[116]).first(), Some(&id), "{query}");
    }
}

/// Both city entrances must reach the public side of the Windurst airship gate
/// using the installed collision mesh. The destination is beyond Port Jeuno.
#[test]
#[ignore = "requires a local FFXI installation"]
fn port_windurst_airship_to_rolanberry() -> mlua::Result<()> {
    check_airship_stops(
        240,
        &[
            ([219.815, -10.453, 176.514], [203.7, -6.2, 128.3], "Enter departures"),
            ([-117.255, -9.874, 208.127], [203.7, -6.2, 128.3], "Enter departures"),
            ([206.7, -5.6, 125.2], [220.671, -5.898, 114.196], "Get ticket"),
            ([222.1, -6.2, 110.], [229.2, -2.5, 74.9], "Board Airship"),
        ],
    )?;
    check_airship_stops(
        240,
        &[
            ([229.228, -2.523, 74.884], [211.45, -6.25, 97.86], "Enter arrivals"),
            ([208., -6.25, 101.], [196.25, -6.25, 113.1], "Exit arrivals"),
        ],
    )?;
    check_airship_stops(
        246,
        &[
            ([16., 12., -117.], [-13., 8., -60.], "Enter arrivals"),
            ([-13., 8., -56.], [-13., 8., -40.], "Exit arrivals"),
        ],
    )
}

fn check_airship_stops(zone_id: u16, legs: &[([f32; 3], [f32; 3], &str)]) -> mlua::Result<()> {
    let dir = crate::config::Config::load().ffxi_dir();
    let index = crate::dat::DatIndex::open(&dir).unwrap();
    let keys = zone::Keys::from_ffximain(&std::fs::read(crate::dat::ffximain(&dir)).unwrap()).unwrap();
    let scene = zone::load_scene(&keys, &index.read(zone::file_id(zone_id.into())).unwrap()).unwrap();
    let ground = Ground::build(&scene);
    let vm = repo_mod_vm(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/navigator"));
    let lua = &vm.lua;
    let game = lua.globals().get::<Table>("game")?;
    let nav = lua.globals().get::<Table>("nav")?;
    let point = |t: Table| -> mlua::Result<Vec3> { Ok(Vec3::new(t.get("x")?, t.get("y")?, t.get("z")?)) };
    lua.scope(|scope| {
        let mut planner = super::super::navigation::Planner::default();
        let terrain = &ground;
        nav.set(
            "step",
            scope.create_function_mut(move |lua, (a, b): (Option<Table>, Option<Table>)| {
                let result = planner.step(lua, terrain, a, b, false)?;
                if !result.0 {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                Ok(result)
            })?,
        )?;
        game.set("floor", scope.create_function(|_, (x, z, y): (f32, f32, f32)| Ok(ground.settle(x, z, y)))?)?;
        nav.set(
            "reaches",
            scope.create_function(|_, (a, b): (Table, Table)| {
                use vana_navigation::Terrain;
                Ok(ground.traverse(point(a)?, point(b)?).is_some())
            })?,
        )?;
        game.set(
            "raycast",
            scope.create_function(|_, (a, b): (Table, Table)| Ok(ground.raycast(point(a)?, point(b)?)))?,
        )?;
        lua.globals().set("port", zone_id)?;
        // This replay lends the terrain but has no live World. Start ashore.
        nav.set("sub_area", mlua::Value::Nil)?;
        for &([x, y, z], target, action) in legs {
            let mut p = Vec3::new(x, ground.settle(x, z, y).unwrap(), z);
            eprintln!("Approach {action} from {p:?}");
            lua.globals().set("action", action)?;
            lua.globals().set("pos", lua.create_table_from([("x", x), ("y", p.y), ("z", z)])?)?;
            let path = lua
                .load(
                    r#"
                game.key_items=function() return {8} end
                game.zone_lines=function()
                    if port==246 then return {{name="z6u2",centre={x=0,y=0,z=0},size={y=5},corners={}}} end
                    return {{name="z6o0"},{name="z6o2"},{name="z6o4"}}
                end
                local me={zone=port,pos=pos}
                local outbound=port==240 and action~="Enter arrivals" and action~="Exit arrivals"
                local pin=port==240 and not outbound and {zone=184} or {zone=110,travel="ship",landing=246}
                local g=require("guide").new(pin)
                for i=1,30000 do
                    local v=g:update(me)
                    if not g.search then
                        assert(g.path,v.status or "no gate path")
                        if outbound then assert(v.zones[2]==246 and v.zones.rides[1].label=="Airship") end
                        assert(v.point and v.trail,"missing turn guidance")
                        me.pos=g.path[#g.path]
                        local arrived=g:update(me)
                        assert(arrived.status==action,arrived.status or "no stop prompt")
                        return g.path
                    end
                end
                error("airship search did not finish")
            "#,
                )
                .eval::<Table>()?;
            for i in 1..=path.raw_len() {
                let b = point(path.get(i)?)?;
                assert!(ground.walk(p, b, 1.2).distance(b) < 0.2, "blocked approach {p:?} to {b:?}");
                p = b;
            }
            eprintln!("Approach ends at {p:?}, toward {target:?}");
            assert!(p.distance(Vec3::from_array(target)) < 4., "wrong side of gate");
        }
        let (gangway, destination) = match zone_id {
            240 => ([235.8, -4.98, 68.42], 246),
            246 => ([4.94, 9.08, -117.02], 240),
            _ => unreachable!(),
        };
        let interior = zone::sub_area_at(&scene.regions, gangway).expect("airship boarding trigger");
        nav.set("sub_area", lua.create_function(move |_, ()| Ok(interior))?)?;
        lua.globals().set("landing", destination)?;
        lua.load(
            r#"
            local guide=require("guide").new({zone=landing,travel="ship",landing=landing})
            local v=guide:update({zone=port,pos=pos})
            assert(v.status=="Ride Airship" and v.at_stop and not v.point and not v.trail)
            "#,
        )
        .exec()?;
        Ok(())
    })
}

fn check_crossing(from: u16, to: u16, token: &str, origin: Option<[f32; 2]>) {
    verify_crossing(from, to, token, origin, None);
}

fn check_crossing_at(from: u16, to: u16, token: &str, [x, y, z]: [f32; 3]) {
    verify_crossing(from, to, token, Some([x, z]), Some(y));
}

fn verify_crossing(from: u16, to: u16, token: &str, origin: Option<[f32; 2]>, height: Option<f32>) {
    let dir = crate::config::Config::load().ffxi_dir();
    let index = crate::dat::DatIndex::open(&dir).unwrap();
    let keys = zone::Keys::from_ffximain(&std::fs::read(crate::dat::ffximain(&dir)).unwrap()).unwrap();
    let scene =
        zone::load_scene(&keys, &index.read(zone::file_id(crate::client::preload::map_of(from).into())).unwrap())
            .unwrap();
    let ground = Ground::build(&scene);
    let exit = scene.regions.iter().find(|r| r.name.starts_with(token)).unwrap();
    let vm = repo_mod_vm(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/navigator"));
    let lua = &vm.lua;
    let game = lua.globals().get::<Table>("game").unwrap();
    let [x, y, z] = exit.pos;
    let [w, h, d] = exit.scale.map(f32::abs);
    // For the second leg start on the East Sarutabaruta side of the Tahrongi crossing.
    let [sx, sy, sz] = match origin {
        Some([x, z]) => [x, height.unwrap_or(y), z],
        None if from == 116 => {
            let entry = scene.regions.iter().find(|r| r.name.starts_with("z386")).unwrap();
            let [px, py, pz] = entry.pos;
            [px, py, pz - 12.]
        }
        None => [x, y, z + 12.],
    };
    for (k, v) in [("sx", sx), ("sy", sy), ("sz", sz), ("from", from as f32), ("to", to as f32)] {
        lua.globals().set(k, v).unwrap();
    }
    let corners = lua.create_table().unwrap();
    for [cx, cz] in exit.corners() {
        corners.push(lua.create_table_from([("x", cx), ("z", cz)]).unwrap()).unwrap();
    }
    let line = lua.create_table().unwrap();
    line.set("corners", corners).unwrap();
    line.set("name", exit.name.clone()).unwrap();
    line.set("centre", lua.create_table_from([("x", x), ("y", y), ("z", z)]).unwrap()).unwrap();
    line.set("size", lua.create_table_from([("x", w), ("y", h), ("z", d)]).unwrap()).unwrap();
    lua.globals().set("line", line).unwrap();
    let point = |t: Table| -> mlua::Result<Vec3> { Ok(Vec3::new(t.get("x")?, t.get("y")?, t.get("z")?)) };
    lua.scope(|scope| {
        let mut planner = super::super::navigation::Planner::default();
        let mut calls = 0;
        let mut total = std::time::Duration::ZERO;
        let mut slowest = total;
        let since = std::time::Instant::now();
        let terrain = &ground;
        let nav = lua.globals().get::<Table>("nav")?;
        nav.set(
            "step",
            scope.create_function_mut(move |lua, (a, b, rejoin): (Option<Table>, Option<Table>, Option<bool>)| {
                let start = std::time::Instant::now();
                let result = planner.step(lua, terrain, a, b, rejoin.unwrap_or(false))?;
                let elapsed = start.elapsed();
                total += elapsed;
                slowest = slowest.max(elapsed);
                calls += 1;
                if !result.0 {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                } else {
                    eprintln!("Time to guidance {:?}", since.elapsed());
                    eprintln!("route {from} to {to} from {sx},{sz}: {calls} slices, {total:?} total, {slowest:?} max");
                }
                Ok(result)
            })?,
        )?;
        game.set("floor", scope.create_function(|_, (a, b, c): (f32, f32, f32)| Ok(ground.settle(a, b, c)))?)?;
        game.set(
            "raycast",
            scope.create_function(|_, (a, b): (Table, Table)| Ok(ground.raycast(point(a)?, point(b)?)))?,
        )?;
        nav.set(
            "reaches",
            scope.create_function(|_, (a, b): (Table, Table)| {
                use vana_navigation::Terrain;
                Ok(ground.traverse(point(a)?, point(b)?).is_some())
            })?,
        )?;
        let path = lua
            .load(
                r#"
            local Guide = require("guide")
            game.zone_lines=function() return {line} end
            local me={zone=from,pos={x=sx,z=sz,y=assert(game.floor(sx,sz,sy),"no ground at start")}}
            local guide=Guide.new({zone=to})
            for i=1,70000 do
              local view=guide:update(me)
              if not guide.search then
                local path=assert(guide.path,view.status or "no path to exit")
                for j=1,#path do
                  me.pos=path[j]
                  view=guide:update(me)
                  assert(guide.path==path and not guide.search,"replanned a checked step at "..j)
                  if view.status~="Cross the exit" then
                    assert(view.point and nav.reaches(me.pos,view.point),"obstructed heading at "..j)
                    assert(view.trail and nav.reaches(me.pos,view.trail[1]),"unreachable ribbon at "..j)
                  end
                end
                return path
              end
            end
            error("search did not finish")
        "#,
            )
            .eval::<Table>()?;
        let mut p = point(path.get(1)?)?;
        assert!(!exit.contains(p.to_array()), "start inside trigger");
        for i in 2..=path.raw_len() {
            let b = point(path.get(i)?)?;
            let got = ground.walk(p, b, 1.2);
            assert!(got.distance(b) < 0.2, "{p:?} to {b:?} reached {got:?}");
            p = got;
        }
        assert!(exit.contains(p.to_array()), "route misses trigger at {p:?}");
        Ok(())
    })
    .unwrap();
}
