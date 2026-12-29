//! Opt-in diagnostic using only the user's local files. A probe near a zone
//! line checks the physical crossing, not unlocks or the server's scripts.
use super::{Ground, Vec3, zone};
use std::collections::BTreeMap;
use vana_navigation::Terrain;

fn approach(ground: &Ground, exit: &zone::Region) -> Option<Vec3> {
    let centre = Vec3::from_array(exit.pos);
    let corners = exit.corners();
    // Use the same centre and inset edge midpoints as routes.exits. Check
    // several headings as the accessible side is not encoded in the trigger.
    for (x, z) in std::iter::once((centre.x, centre.z)).chain((0..4).map(|i| {
        let [x, z] = corners[i];
        let [u, v] = corners[(i + 1) % 4];
        (centre.x * 0.1 + (x + u) * 0.45, centre.z * 0.1 + (z + v) * 0.45)
    })) {
        let Some(y) = ground.settle(x, z, centre.y) else { continue };
        let goal = Vec3::new(x, y, z);
        if !exit.contains(goal.to_array()) {
            continue;
        }
        for radius in [5., 2., 7.] {
            for i in 0..12 {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 12.).sin_cos();
                let mut start = goal + radius * Vec3::new(s, 0., c);
                let Some(h) = ground.settle(start.x, start.z, y) else { continue };
                start.y = h;
                if exit.contains(start.to_array()) || (h - y).abs() > 2. {
                    continue;
                }
                if let Some(at) = ground.traverse(start, goal)
                    && exit.contains(at.to_array())
                {
                    return Some(start);
                }
            }
        }
    }
    None
}

// Sample a longer route across each zone with two distinct destinations.
// A sampled gate may be on a different floor or behind a scripted door.
// Record inconclusive results separately rather than treating them as passes.
fn cross_zone(ground: &Ground, a: Vec3, exit: &zone::Region) -> mlua::Result<&'static str> {
    use std::time::{Duration, Instant};
    let lua = mlua::Lua::new();
    let start = lua.create_table_from([("x", a.x), ("y", a.y), ("z", a.z)])?;
    let goals = lua.create_table()?;
    let [x, y, z] = exit.pos;
    let corners = exit.corners();
    for (x, z) in std::iter::once((x, z)).chain((0..4).map(|i| {
        let [ax, az] = corners[i];
        let [bx, bz] = corners[(i + 1) % 4];
        (x * 0.1 + (ax + bx) * 0.45, z * 0.1 + (az + bz) * 0.45)
    })) {
        goals.push(lua.create_table_from([
            ("x", x),
            ("y", y),
            ("z", z),
            ("tolerance", exit.scale[1].abs() * 0.5),
        ])?)?;
    }
    let mut planner = super::super::super::navigation::Planner::default();
    let since = Instant::now();
    let mut pair = planner.step(&lua, ground, Some(start), Some(goals), false)?;
    while !pair.0 {
        if since.elapsed() > Duration::from_secs(10) {
            return Ok("timeout");
        }
        std::thread::sleep(Duration::from_millis(2));
        pair = planner.step(&lua, ground, None, None, false)?;
    }
    let Some(path) = pair.1 else {
        return Ok("no_path");
    };
    let mut at = a;
    for p in path.sequence_values::<mlua::Table>() {
        let p = p?;
        let goal = Vec3::new(p.get("x")?, p.get("y")?, p.get("z")?);
        let Some(hit) = ground.traverse(at, goal) else {
            return Ok("blocked");
        };
        at = hit;
    }
    Ok(if exit.contains(at.to_array()) { "walked" } else { "missed" })
}

#[test]
#[ignore = "scans installed zone files and reports physical crossing coverage"]
fn installed_exit_audit() {
    let dir = crate::config::Config::load().ffxi_dir();
    let dll = std::fs::read(crate::dat::ffximain(&dir)).unwrap();
    let keys = zone::Keys::from_ffximain(&dll).unwrap();
    let index = crate::dat::DatIndex::open(&dir).unwrap();
    for region in crate::client::map::regions(&dll) {
        if matches!(region.zone, 46 | 47 | 58 | 59 | 220 | 221 | 223..=228) {
            eprintln!(
                "CHART {} {:?} scale={} file_loaded={}",
                region.zone,
                region.need(),
                region.scale,
                index.read(region.file_id()).is_ok()
            );
        }
    }
    let mut zones = BTreeMap::<u32, Vec<(&str, u32)>>::new();
    for line in include_str!("../../../../../data/zonelines.txt").lines().filter(|l| !l.starts_with('#')) {
        let mut row = line.split_whitespace();
        let Some(src) = row.next() else { continue };
        let id = src.parse().unwrap();
        let name = row.next().unwrap();
        let dest = row.next().unwrap().parse().unwrap();
        if id != dest {
            zones.entry(id).or_default().push((name, dest));
        }
    }
    let expected: usize = zones.values().map(Vec::len).sum();
    let jobs = std::sync::Mutex::new((1..=299u32).rev().collect::<Vec<_>>());
    let records = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..5 {
            scope.spawn(|| {
                let index = crate::dat::DatIndex::open(&dir).unwrap();
                loop {
                    let Some(id) = jobs.lock().unwrap().pop() else { break };
                    let links = zones.get(&id).map(Vec::as_slice).unwrap_or_default();
                    let map = crate::client::preload::map_of(id as u16);
                    let scene =
                        index.read(zone::file_id(map.into())).ok().and_then(|file| zone::load_scene(&keys, &file).ok());
                    let ground = scene.as_ref().filter(|_| !links.is_empty()).map(Ground::build);
                    let mut rows = vec![];
                    let mut starts = vec![];
                    for &(token, dest) in links {
                        let result = if let (Some(scene), Some(ground)) = (&scene, &ground) {
                            let mut found = false;
                            let passed = scene.regions.iter().filter(|r| r.name.starts_with(token)).any(|r| {
                                found = true;
                                if let Some(p) = approach(ground, r) {
                                    starts.push((dest, p, r));
                                    true
                                } else {
                                    false
                                }
                            });
                            if passed {
                                "walked"
                            } else if found {
                                "review"
                            } else {
                                "absent"
                            }
                        } else {
                            "no_scene"
                        };
                        rows.push((id, token, dest, result));
                    }
                    if let Some((first, p, src)) = starts.first()
                        && let Some((_, _, exit)) = starts
                            .iter()
                            .filter(|(d, _, _)| d != first)
                            .min_by(|(_, b, _), (_, c, _)| p.distance(*b).total_cmp(&p.distance(*c)))
                    {
                        let result = cross_zone(ground.as_ref().unwrap(), *p, exit).unwrap();
                        eprintln!("SAMPLE {id} {} {} {result}", src.name, exit.name);
                    }
                    let status = if scene.is_some() { "loaded" } else { "unavailable" };
                    eprintln!("SCENE {id} {status} {}", rows.len());
                    records.lock().unwrap().extend(rows);
                }
            });
        }
    });
    let mut records = records.into_inner().unwrap();
    records.sort();
    assert_eq!(records.len(), expected);
    assert!(expected > 0);
    for (id, token, dest, result) in records {
        eprintln!("CROSSING {id} {token} {dest} {result}");
    }
}
