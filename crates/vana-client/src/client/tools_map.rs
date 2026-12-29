//! Android map surface and a read-only mirror of the current Navigator leg.
#[cfg(target_os = "android")]
use super::{World, event, map, minimap, radar};
use egui::Vec2;
#[cfg(target_os = "android")]
use egui::vec2;
use mlua::{Lua, Table};
use vana_touch_pad::{Marker, MiniFrame};

type Point = [f32; 2];

#[derive(PartialEq)]
struct Pin {
    at: Point,
    page: Option<u8>,
}

fn position(t: &Table) -> Option<Point> {
    let p = [t.raw_get::<f32>("x").ok()?, t.raw_get::<f32>("z").ok()?];
    p.iter().all(|v| v.is_finite() && v.abs() < 32768.).then_some(p)
}
fn pin(t: &Table, zone: u16) -> Option<Pin> {
    if t.raw_get::<u16>("zone").ok() != Some(zone) {
        return None;
    }
    Some(Pin { at: position(t)?, page: t.raw_get("map").ok()? })
}

/// Stored inside the Navigator VM so unloading the mod also removes the path and pins.
#[derive(Default)]
struct Trace {
    zone: u16,
    path: Vec<Point>,
    connected: bool,
    destination: Option<Pin>,
    pins: Vec<Pin>,
}
impl Trace {
    fn read(zone: u16, view: Option<Table>, goal: Option<Table>, pins: Option<Table>) -> Self {
        let destination = goal.as_ref().and_then(|t| pin(t, zone));
        let mut trace = Self { zone, destination, ..Default::default() };
        if let Some(pins) = pins {
            for i in 1..=pins.raw_len().min(512) {
                if let Some(p) = pins.raw_get::<Table>(i).ok().and_then(|t| pin(&t, zone))
                    && Some(&p) != trace.destination.as_ref()
                {
                    trace.pins.push(p);
                }
            }
        }
        let (Some(view), Some(goal)) = (view, goal) else { return trace };
        let path = view.raw_get::<Table>("path").ok();
        trace.connected = path.is_some();
        let Some(line) = path.or_else(|| view.raw_get("leg").ok()) else { return trace };
        let first = view.raw_get::<usize>("first").unwrap_or(1).max(1);
        let entry = view.raw_get::<Table>("entry").ok().and_then(|t| position(&t));
        // Take the visible end of very long paths; never shortcut across a missing point.
        for i in first..=line.raw_len().min(first.saturating_add(1023)) {
            let at = if i == first && entry.is_some() {
                entry
            } else {
                line.raw_get::<Table>(i).ok().and_then(|t| position(&t))
            };
            let Some(p) = at else { break };
            trace.path.push(p);
        }
        // The exit is always the last checked point, even if the local drawing stops much sooner.
        if goal.raw_get::<u16>("zone").is_ok_and(|z| z != zone)
            && !trace.path.is_empty()
            && let Some(at) = line.raw_get::<Table>(line.raw_len()).ok().and_then(|p| position(&p))
        {
            trace.destination = Some(Pin { at, page: None });
        }
        trace
    }
    fn apply(&self, frame: &mut MiniFrame, zone: u16, page: u8, offset: impl Fn(Point) -> Vec2) {
        if zone != self.zone {
            return;
        }
        let here = |pin: &Pin| pin.page.is_none_or(|n| n == page);
        for p in &self.pins {
            if here(p) {
                frame.dots.push((offset(p.at), Marker::Pin));
            }
        }
        if let Some(p) = &self.destination {
            if !here(p) {
                return;
            }
            frame.dots.push((offset(p.at), Marker::Destination));
        }
        if self.connected && !self.path.is_empty() {
            frame.route.push(Vec2::ZERO);
        }
        frame.route.extend(self.path.iter().copied().map(offset));
    }
}
pub(super) fn install(lua: &Lua, nav: &Table) -> mlua::Result<()> {
    nav.set(
        "minimap",
        lua.create_function(|lua, (zone, view, goal, pins): (u16, Option<Table>, Option<Table>, Option<Table>)| {
            lua.set_app_data(Trace::read(zone, view, goal, pins));
            Ok(())
        })?,
    )
}

/// Keep one asynchronously decoded, owned map. Never claim or change the Lua minimap's panel.
#[cfg(target_os = "android")]
#[derive(Default)]
pub(super) struct ToolsMap {
    chart: Option<map::Overlay>,
    texture: Option<(String, egui::TextureHandle)>,
}
#[cfg(target_os = "android")]
impl ToolsMap {
    pub(super) fn frame(
        &mut self,
        ctx: &egui::Context,
        w: &World,
        regions: &[map::Region],
        navigator: Option<&Lua>,
    ) -> Option<MiniFrame> {
        if event::active(w) || w.map.is_some() || w.cnq.is_some() || w.zone != Some(w.pos_zone) || w.loading.is_some() {
            return None;
        }
        if self.chart.as_ref().is_none_or(|m| m.zone != w.pos_zone) {
            self.chart = Some(map::Overlay::open(w, regions));
        }
        let chart = self.chart.as_mut()?;
        chart.follow(w, regions);
        let img = chart.modern_image()?;
        if self.texture.as_ref().is_none_or(|(key, _)| key != &img.name) {
            let image = egui::ColorImage::from_rgba_unmultiplied(img.size, &img.rgba);
            self.texture = Some((img.name, ctx.load_texture("tools-mini-map", image, egui::TextureOptions::LINEAR)));
        }
        let k = minimap::px_per_unit(&img.region);
        let me = w.pos;
        let offset = |[x, z]: Point| vec2(x - me.x, me.z - z) * k;
        let mut frame = MiniFrame {
            texture: self.texture.as_ref()?.1.id(),
            uv: egui::pos2((me.x * k - img.region.ox as f32) / 512., (-me.z * k - img.region.oy as f32) / 512.),
            facing: w.net.me.lock().map_or(0., |m| event::rad_of(m.dir)),
            dots: Vec::new(),
            route: Vec::new(),
        };
        for (&id, e) in &w.entities {
            if id == w.my_id || !radar::shown(e) {
                continue;
            }
            let delta = offset([e.pos.x, e.pos.z]);
            if delta.x.abs().max(delta.y.abs()) > 128. {
                continue;
            }
            let bits = radar::kind_bits(w, id, e);
            let kind = if bits & 12 != 0 {
                Marker::Party
            } else if bits & 1 != 0 {
                Marker::Player
            } else if bits & 16 != 0 {
                Marker::Mob
            } else {
                Marker::Npc
            };
            frame.dots.push((delta, kind));
        }
        if let Some(trace) = navigator.and_then(|lua| lua.app_data_ref::<Trace>()) {
            trace.apply(&mut frame, w.pos_zone, img.region.num, offset);
        }
        Some(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tools_map_shares_checked_path_pins_and_current_floor_only() -> mlua::Result<()> {
        let lua = Lua::new();
        let nav = lua.create_table()?;
        install(&lua, &nav)?;
        lua.globals().set("nav", nav)?;
        lua.load(
            r#"
      local pins={{zone=116,x=5,z=2,map=1},{zone=116,x=6,z=4,map=1},{zone=116,x=7,z=3,map=2},{zone=9,x=9,z=1}}
      local path={{x=2,z=1},{x=3,z=2},{x=5,z=2}}
      nav.minimap(116,{path=path,first=2,entry={x=4,z=3}},pins[1],pins)
    "#,
        )
        .exec()?;
        let read = |zone, page| {
            let mut frame = MiniFrame {
                texture: egui::TextureId::default(),
                uv: egui::Pos2::ZERO,
                facing: 0.,
                dots: vec![],
                route: vec![],
            };
            lua.app_data_ref::<Trace>().unwrap().apply(&mut frame, zone, page, |p| egui::vec2(p[0], -p[1]));
            frame
        };
        let f = read(116, 1);
        assert_eq!(f.route, [Vec2::ZERO, egui::vec2(4., -3.), egui::vec2(5., -2.)]);
        assert_eq!(f.dots, [(egui::vec2(6., -4.), Marker::Pin), (egui::vec2(5., -2.), Marker::Destination)]);
        assert_eq!(read(116, 2).dots.len(), 1);
        assert!(read(116, 2).route.is_empty());
        assert!(read(9, 1).dots.is_empty());
        lua.load("nav.minimap(116,{leg={{x=4,z=5},{x=8,z=10}},first=1},{zone=9},nil)").exec()?;
        assert_eq!(read(116, 1).route.len(), 2, "no shortcut from the player through terrain");
        lua.load("local path={} for i=1,1025 do path[i]={x=i,z=3} end nav.minimap(116,{path=path},{zone=9},nil)")
            .exec()?;
        let long = read(116, 1);
        assert_eq!(long.dots, [(egui::vec2(1025., -3.), Marker::Destination)], "keep the exit beyond the local sample");
        assert_eq!(long.route.len(), 1025, "player and at most 1024 checked samples");
        lua.load("nav.minimap(116,nil,nil,{{zone=116,x=3,z=3}})").exec()?;
        assert!(read(116, 1).route.is_empty());
        assert_eq!(read(116, 1).dots.len(), 1);
        Ok(())
    }
}
