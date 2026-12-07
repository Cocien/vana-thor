//! Doors (XiDoorActor, FUN_100acba0 / FUN_1008c6c0): a door NPC (0x00E SubKind 2, its id at @0x34) plays its folder's
//! schedulers when its state changes, and its RID box stops blocking while it is open. The Mog House door is one too
//! (made by the client), opened through the same `open`.

use super::World;
use std::collections::HashMap;

/// Door +0x880: run once the swing's length (+0x87c) has passed.
pub type Then = Box<dyn FnOnce(&mut World)>;

/// A door's state in force (+0x170) by entity.
#[derive(Default)]
pub struct Doors {
    pub state: HashMap<u32, u8>,
    /// +0x174: states event ops 0x4c / 0x4d / 0x4f / 0x8e / 0x8f set on bound doors; they hold while an event runs.
    pub event: HashMap<u32, u8>,
    /// Door group entry +0xf0 by door id: solid (1, as FUN_10173c10 builds it) or open (0). FUN_1017ac40 always sets
    /// it; the box follows it at once unless a trigger's sub-area load runs, and FUN_10176dd0(1) applies it after.
    pub solid: HashMap<u32, bool>,
    /// +0x87c ticks left of the last swing, and +0x880, by entity.
    pub swing: HashMap<u32, (f32, Option<Then>)>,
}

fn opens(s: u8) -> bool {
    matches!(s, 8 | 0x1a | 0x1d | 0x2d)
}

fn four(s: &str) -> u32 {
    u32::from_le_bytes(crate::dat::generator::fourcc(s))
}

/// FUN_100acba0: doors with a group play open / clos (+0x884 / +0x888), the others (effects only) evst / eved.
fn names(w: &World, door: u32) -> (u32, u32) {
    if w.renderer.as_ref().is_some_and(|r| r.door_parts.contains_key(&door)) {
        (four("open"), four("clos"))
    } else {
        (four("evst"), four("eved"))
    }
}

/// FUN_100ad1e0: the open scheduler, its length as the countdown, and the box off unless `solid` (state 0x2d).
/// `then` (+0x880) runs when the countdown ends; never when the door has no open scheduler.
pub fn open(w: &mut World, id: u32, solid: bool, then: Option<Then>) {
    let Some(door) = w.entities.get(&id).map(|e| e.door).filter(|d| *d != 0) else { return };
    swing(w, id, door, names(w, door).0, then);
    if !solid {
        set_solid(w, door, false);
    }
}

/// FUN_100ad270: the close scheduler and the box back on.
pub fn close(w: &mut World, id: u32) {
    let Some(door) = w.entities.get(&id).map(|e| e.door).filter(|d| *d != 0) else { return };
    swing(w, id, door, names(w, door).1, None);
    set_solid(w, door, true);
}

fn swing(w: &mut World, id: u32, door: u32, name: u32, then: Option<Then>) {
    if !w.effects.door_scheduler(id, door, name) {
        return;
    }
    let len = w.effects.door_scheduler_len(door, name).unwrap_or(0);
    // +0x880 stays set across swings; a new one only restarts the countdown.
    let then = then.or_else(|| w.doors.swing.remove(&id).and_then(|(_, t)| t));
    w.doors.swing.insert(id, (len as f32, then));
}

/// FUN_100ac4e0: each door's countdown; +0x880 runs (once) as it reaches zero.
fn count_down(w: &mut World, dt: f32) {
    let mut due = Vec::new();
    w.doors.swing.retain(|_, (left, then)| {
        *left -= dt * 60.0;
        if *left < 1.0 {
            due.extend(then.take());
            return false;
        }
        true
    });
    for f in due {
        f(w);
    }
}

/// Per frame: each door entity's wanted state (+0x16c, or +0x174 while an event runs), first sight and changes.
pub fn update(w: &mut World, dt: f32) {
    count_down(w, dt);
    let in_event = super::event::active(w);
    if !in_event {
        w.doors.event.clear();
    }
    let doors: Vec<(u32, u32, u8, bool)> = w
        .entities
        .iter()
        .filter(|(id, e)| e.door != 0 && !super::event::is_parked(w, **id))
        .map(|(id, e)| {
            (
                *id,
                e.door,
                w.doors.event.get(id).copied().filter(|_| in_event).unwrap_or(e.motion.status),
                e.quiet_status,
            )
        })
        .collect();
    // A despawned door's machine stops with its slot's pass (FUN_10096640 skips FUN_1008e9a0): it starts again as
    // a new door.
    let parked = super::event::parked_set(w);
    w.doors.state.retain(|id, _| w.entities.contains_key(id) && !parked.contains(id));
    w.doors.swing.retain(|id, _| w.entities.contains_key(id));
    for (id, door, want, quiet) in doors {
        let grouped = w.renderer.as_ref().is_some_and(|r| r.door_parts.contains_key(&door));
        let name = |grouped_name: &str, plain: &str| four(if grouped { grouped_name } else { plain });
        match w.doors.state.get(&id).copied() {
            None => {
                // FUN_1008f740 at the first model init: the instant state, or the animated open when it is missing.
                w.doors.state.insert(id, want);
                if opens(want) {
                    if !w.effects.door_scheduler(id, door, name("into", "ints")) {
                        open(w, id, want == 0x2d, None);
                    } else if want != 0x2d {
                        set_solid(w, door, false);
                    }
                } else {
                    w.effects.door_scheduler(id, door, name("intc", "inte"));
                    set_solid(w, door, true);
                }
            }
            // Event op 0xab 5 (+0x120 bit 3): FUN_1008c6c0 returns at once, the door stays as it is *(inf: its box too)*.
            Some(s) if s != want && quiet => _ = w.doors.state.insert(id, want),
            Some(s) if s != want => {
                w.doors.state.insert(id, want);
                // FUN_1008c6c0: 8 / 0x1a / 0x1d open and let through, 0x2d opens but stays solid, 9 / 0x1b / 0x1e /
                // 0x2e close; the box changes as the swing starts.
                match want {
                    8 | 0x1a | 0x1d => open(w, id, false, None),
                    0x2d => open(w, id, true, None),
                    9 | 0x1b | 0x1e | 0x2e => close(w, id),
                    _ => {}
                }
            }
            Some(_) => {}
        }
    }
}

/// FUN_10176dd0(1) at the end of a trigger's load: every door's box from its flag (+0xf0), open ones let through.
/// Ours also runs it whenever a new ground comes in (an asked load, an unload, a failed load), since each ground keeps
/// its boxes.
pub fn reapply(w: &mut World) {
    w.sub.doors_held = false;
    for (&door, &solid) in &w.doors.solid {
        for g in w.ground.iter().chain(w.sub.home.iter()) {
            g.set_door(door, solid);
        }
    }
}

/// FUN_1017ac40: the door's flag, and its box on the ground in use and, while a sub-area is in, the zone's kept
/// ground, unless a trigger's sub-area load holds the doors (FUN_10178780).
fn set_solid(w: &mut World, door: u32, solid: bool) {
    w.doors.solid.insert(door, solid);
    if w.sub.doors_held {
        return;
    }
    for g in w.ground.iter().chain(w.sub.home.iter()) {
        g.set_door(door, solid);
    }
}

/// The frame's part moves (scheduler ops 0x0c / 0x0d) onto the door's parts.
pub fn moves(w: &mut World, gpu: &crate::render::Gpu) {
    let moves = std::mem::take(&mut w.effects.door_moves);
    let Some(r) = w.renderer.as_mut() else { return };
    for m in moves {
        let Some(door) = w.entities.get(&m.actor).map(|e| e.door).filter(|d| *d != 0) else { continue };
        if let Some(&slot) = r.door_parts.get(&door).and_then(|p| p.get(m.part as usize)) {
            r.move_part(gpu, slot, m.rotate, m.to, m.ticks);
        }
    }
}

#[cfg(test)]
mod tests {
    /// Southern San d'Oria's `_6e1` (Count's Manor): two leaves, a 12-triangle box, open / clos in t_sa/door/_6e1.
    #[test]
    fn count_manor_door() {
        let cfg = crate::config::Config::load();
        let Ok(index) = crate::dat::DatIndex::open(&cfg.ffxi_dir()) else { return };
        let Ok(keys) = std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir()))
            .map_err(anyhow::Error::from)
            .and_then(|d| crate::dat::zone::Keys::from_ffximain(&d))
        else {
            return;
        };
        let file = index.read(crate::dat::zone::file_id(230)).unwrap();
        let scene = crate::dat::zone::load_scene(&keys, &file).unwrap();
        let id = super::four("_6e1");
        let geo = crate::render::ZoneGeometry::build(&scene);
        assert_eq!(geo.door_parts.get(&id).map(Vec::len), Some(2));
        // Attach points (FUN_100acab0 -> FUN_10171030) are the parts' origins: part 0's is in the doorway (RID box at
        // -275.7, -7.9, 98.0). The target arrow uses the actor position instead (FUN_100ac390).
        let o = geo.door_bases[&id][0].w_axis.truncate();
        assert!((o - glam::Vec3::new(-275.7, -7.9, 98.0)).length() < 2.5, "{o}");
        let c = scene.collision.as_ref().unwrap();
        let boxes = c.objects.iter().filter(|o| o.door == id).count();
        assert_eq!(boxes, 1);
        let mut fx = crate::fx::Effects::new();
        fx.load_zone(crate::fx::lib::Library::load(crate::dat::zone::file_id(230), file).unwrap());
        assert!(fx.door_scheduler(1, id, super::four("open")));
        assert!(fx.door_scheduler(1, id, super::four("clos")));
        assert!(!fx.door_scheduler(1, id, super::four("into")));
    }
    /// The Mog House door (FUN_101d2ff0: door `_720`): two parts and an `open` with a length in every room, or the
    /// exit (sent when the swing ends) would never go.
    #[test]
    fn mog_house_rooms_have_door_data() {
        let cfg = crate::config::Config::load();
        let Ok(index) = crate::dat::DatIndex::open(&cfg.ffxi_dir()) else { return };
        let Ok(keys) = std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir()))
            .map_err(anyhow::Error::from)
            .and_then(|d| crate::dat::zone::Keys::from_ffximain(&d))
        else {
            return;
        };
        let id = crate::client::myroom::DOOR;
        // Not Mog Garden (0x2d4) or the Feretory (0x2d9): no `_720` there, so no door.
        let maps = [0x100u32, 0x101, 0x102, 0x120, 0x121, 0x122, 0x123, 0x124, 214, 745, 199, 219, 0x267, 0x268];
        for map in maps.into_iter().chain([0x269, 0x26a]) {
            let file = index.read(crate::dat::zone::file_id(map)).unwrap();
            let scene = crate::dat::zone::load_scene(&keys, &file).unwrap();
            let geo = crate::render::ZoneGeometry::build(&scene);
            let mut fx = crate::fx::Effects::new();
            fx.load_zone(crate::fx::lib::Library::load(crate::dat::zone::file_id(map), file).unwrap());
            assert_eq!(geo.door_parts.get(&id).map(Vec::len), Some(2), "{map:#x}");
            assert!(fx.door_scheduler_len(id, super::four("open")).is_some_and(|l| l > 0), "{map:#x}");
        }
    }
    /// Adoulin's castle hall (event area 584): three two-leaf doors, and one 'open' / 'clos' pair in the file, in
    /// `_gi0`'s folder. Event op 0x2c plays them by name on the door (Eastern Adoulin event 0x5dc, actor 0x11010b3).
    #[test]
    fn castle_hall_door_schedulers() {
        let cfg = crate::config::Config::load();
        let Ok(index) = crate::dat::DatIndex::open(&cfg.ffxi_dir()) else { return };
        let Ok(keys) = std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir()))
            .map_err(anyhow::Error::from)
            .and_then(|d| crate::dat::zone::Keys::from_ffximain(&d))
        else {
            return;
        };
        let file = index.read(crate::dat::zone::file_id(584)).unwrap();
        let scene = crate::dat::zone::load_scene(&keys, &file).unwrap();
        let geo = crate::render::ZoneGeometry::build(&scene);
        for door in ["_gi0", "_gi1", "_gi2"] {
            assert_eq!(geo.door_parts.get(&super::four(door)).map(Vec::len), Some(2), "{door}");
        }
        let mut fx = crate::fx::Effects::new();
        fx.load_zone(crate::fx::lib::Library::load(crate::dat::zone::file_id(584), file).unwrap());
        assert!(fx.zone_scheduler(1, 1, super::four("open")));
        assert!(fx.zone_scheduler(1, 1, super::four("clos")));
        assert!(!fx.zone_scheduler(1, 1, super::four("into")));
        // Ops 0x53 / 0x50 on the door: the task of that scheduler on (door, target).
        let open = super::four("open");
        assert!(fx.zone_scheduler_running(1, None, open) && fx.zone_scheduler_running(1, Some(1), open));
        assert!(!fx.zone_scheduler_running(1, Some(2), open) && !fx.zone_scheduler_running(2, None, open));
        assert!(!fx.zone_scheduler_running(1, None, super::four("into")));
        fx.stop_zone_scheduler(1, 2, open);
        assert!(fx.zone_scheduler_running(1, None, open));
        fx.stop_zone_scheduler(1, 1, open);
        assert!(!fx.zone_scheduler_running(1, None, open) && fx.zone_scheduler_running(1, None, super::four("clos")));
        // The folder search finds them for `_gi0` alone.
        assert!(fx.door_scheduler(1, super::four("_gi0"), super::four("open")));
        assert!(!fx.door_scheduler(1, super::four("_gi1"), super::four("open")));
    }
}
