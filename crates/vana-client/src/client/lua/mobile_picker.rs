//! The zone browser and pin editor hand a single confirmed choice back to the requesting VM.
use super::{World, api, destinations};
use crate::dat::names::NameSource;
use destinations::names::Directory;
use jni::objects::{JClass, JString, JValue};
use mlua::{Lua, Table};
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicI64, Ordering},
};
use vana_navigation::places::Places;

struct Picker {
    id: i64,
    here: u16,
    nearby: Vec<u16>,
    names: Places,
    targets: Vec<destinations::Row>,
    exact: Arc<std::collections::HashMap<(u16, String), i32>>,
    remote: Arc<Vec<(u16, String, i32)>>,
    directory: Arc<OnceLock<Directory>>,
    logs: Option<Arc<crate::dat::journal::Logs>>,
    zones: std::collections::BTreeMap<u16, String>,
    guide: Arc<destinations::Guide>,
    reply: Option<(i32, String)>,
}
static PICKER: Mutex<Option<Picker>> = Mutex::new(None);
static NEXT: AtomicI64 = AtomicI64::new(1);

#[derive(Default)]
struct Panel {
    visible: bool,
    available: bool,
    requested: Option<std::time::Instant>,
    opening: Option<std::time::Instant>,
    points_requested: Option<std::time::Instant>,
    entry: Option<String>,
    directory: Option<Arc<OnceLock<Directory>>>,
    request: Option<i64>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        if let Ok(mut slot) = PICKER.lock()
            && slot.as_ref().is_some_and(|p| Some(p.id) == self.request)
        {
            *slot = None;
        }
    }
}

pub(in crate::client) fn panel(w: &World) -> Option<&Lua> {
    if w.lua.all_hidden.get() {
        return None;
    }
    w.lua
        .vms
        .iter()
        .find(|vm| {
            vm.manifest.id == "navigator"
                && vm.suspended.is_none()
                && vm.st.borrow().granted.iter().any(|g| g == "input.capture")
        })
        .map(|vm| &vm.lua)
}

pub(in crate::client) fn open(w: &World) -> bool {
    if w.ui_hidden || super::super::event::cinema(w) || !presenting(w) {
        return false;
    }
    let frame = w.lua.info.borrow();
    super::android_navigator::can_take_input(&frame.hud_rects, frame.window)
}

// The first draw must go to the foreground before the host has its hit rectangles.
pub(super) fn presenting(w: &World) -> bool {
    panel(w).is_some_and(|lua| lua.app_data_ref::<Panel>().is_some_and(|p| p.visible))
}

/// Keep all three copies of the Mods list in sync, then let the normal mod change handler
/// load or unload the VM. Opening the map never dispatches a line to chat or the server.
pub(in crate::client) fn tools(
    w: &mut World,
    mods: &mut [crate::config::ModRef],
    pad: &mut vana_touch_pad::Overlay,
) -> Option<bool> {
    use vana_touch_pad::ToolRequest;
    let request = pad.take_tool_request();
    if request.is_none() && !pad.drawer_open() {
        return None;
    }
    let (name, job) = super::super::uiconf::at(w);
    let job = job.as_deref();
    let state = mods.iter().find(|m| m.name == "navigator").and_then(|m| m.active(Some(&name), job));
    let ready = !w.ui_hidden
        && !super::super::event::cinema(w)
        && panel(w).is_some_and(|lua| lua.app_data_ref::<Panel>().is_some_and(|p| p.available));
    pad.navigator(state, ready);
    match request? {
        ToolRequest::OpenNavigator => {
            if state == Some(true)
                && ready
                && let Some(mut p) = panel(w)?.app_data_mut::<Panel>()
            {
                log::info!("Navigator drawer requested map");
                p.requested = Some(std::time::Instant::now());
            }
            None
        }
        ToolRequest::NavigatorEnabled(on) => {
            let switch = |list: &mut [crate::config::ModRef]| super::android_navigator::switch(list, &name, job, on);
            if !switch(mods) {
                return None;
            }
            if let Some(s) = w.settings.as_mut() {
                switch(&mut s.s.mods);
            }
            if let Some(mm) = w.modmgr.as_mut() {
                switch(&mut mm.s.s.mods);
            }
            Some(on)
        }
    }
}

/// A single action over both journal styles. It is only present for a running, opted-in Navigator.
pub(in crate::client) fn journal_button(ctx: &egui::Context, w: &mut World) {
    if w.missions.is_none() && w.quests.is_none() {
        return;
    }
    let Some(key) = destinations::selected(w) else { return };
    let Some(lua) = panel(w) else { return };
    let supported = lua.app_data_ref::<Arc<destinations::Guide>>().is_some_and(|g| g.supports(&key));
    let scale = (ctx.content_rect().height() / 480.).clamp(0.8, 2.5);
    let click = egui::Area::new(egui::Id::unique("Navigator journal directions"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, [0., 9. * scale])
        .show(ctx, |ui| {
            let accent = egui::Color32::from_rgb(127, 238, 238);
            let title = if supported { "Get directions" } else { "Find a place" };
            let button = egui::Button::new(egui::RichText::new(title).size(17. * scale).color(accent))
                .min_size(egui::vec2(166. * scale, 44. * scale))
                .fill(egui::Color32::from_rgb(15, 31, 52))
                .stroke(egui::Stroke::new(1.5 * scale, accent))
                .corner_radius(12.);
            ui.add(button).clicked()
        })
        .inner;
    if !click {
        return;
    }
    let Some(mut p) = lua.app_data_mut::<Panel>() else { return };
    p.entry = Some(key);
    drop(p);
    w.quests = None;
    w.missions = None;
    w.journal_on_list = false;
    w.menu = None;
}

pub(super) fn install(lua: &Lua, nav: &Table) -> mlua::Result<()> {
    super::super::tools_map::install(lua, nav)?;
    lua.set_app_data(Panel::default());
    lua.set_app_data(Arc::new(destinations::Guide::load()));
    nav.set(
        "drawer",
        lua.create_function(|lua, available: bool| {
            let Some(mut p) = lua.app_data_mut::<Panel>() else { return Ok((false, None)) };
            p.available = available;
            let entry = p.entry.take().filter(|_| available);
            if let Some(start) = p.requested.take().filter(|_| available) {
                p.opening = Some(start);
                return Ok((true, entry));
            }
            Ok((entry.is_some(), entry))
        })?,
    )?;
    nav.set(
        "visible",
        lua.create_function(|lua, visible: bool| {
            if let Some(mut p) = lua.app_data_mut::<Panel>() {
                if let Some(start) = p.opening.take() {
                    log::info!("Navigator panel prepared={visible} after {} ms", start.elapsed().as_millis());
                }
                p.visible = visible;
            }
            Ok(())
        })?,
    )?;
    nav.set(
        "home_points",
        lua.create_function(|lua, ()| {
            api::need(lua, "input.capture")?;
            let w = api::world(lua)?;
            let Some(masks) = &w.point_masks else {
                // Like Map → Points, request the character's registration flags. Never
                // block a frame waiting for them, or keep asking an unsupported server.
                if let Some(mut panel) = lua.app_data_mut::<Panel>()
                    && panel.visible
                    && panel.points_requested.is_none_or(|t| t.elapsed().as_secs() >= 30)
                {
                    panel.points_requested = Some(std::time::Instant::now());
                    let _ = w.net.commands.send(super::super::NetCommand::Packet { id: 0x114, body: Vec::new() });
                }
                return Ok(None);
            };
            let rows = lua.create_table()?;
            if let Some(info) = &w.item_info {
                for p in info
                    .points()
                    .iter()
                    .filter(|p| p.kind == 0 && crate::dat::tpoints::registered(masks, p.kind, p.bit))
                {
                    let point = lua.create_table()?;
                    point.set("zone", p.zone)?;
                    point.set("x", p.x)?;
                    point.set("y", p.y)?;
                    point.set("z", p.z)?;
                    rows.push(point)?;
                }
            }
            Ok(Some(rows))
        })?,
    )?;
    type Request = (Table, Vec<u16>, Option<String>, Option<String>, Option<bool>);
    nav.set(
        "picker",
        lua.create_function(|lua, (_zones, near, label, focus, saving): Request| {
            api::need(lua, "input.capture")?;
            let world = api::world(lua)?;
            let gu = api::gu(lua).ok();
            let mut names = Places::default();
            let mut rows = Vec::new();
            let mut zones = std::collections::BTreeMap::new();
            if label.is_none() {
                let mut regions = std::collections::HashMap::new();
                if let Some(ui) = gu {
                    for (key, ids) in ui.region_groups() {
                        if let Some(name) = ui.item_msg(0x13, *key as usize).filter(|s| !s.is_empty()) {
                            for &id in ids {
                                regions.entry(id).or_insert_with(|| name.clone());
                            }
                        }
                    }
                }
                let Some(source) = world.names.as_ref() else { return Ok(false) };
                for id in 1..source.place_count().min(u16::MAX as usize) as u16 {
                    let Some(name) =
                        source.place(id.into()).filter(|s| !s.trim().is_empty() && s != "none" && s != "???")
                    else {
                        continue;
                    };
                    zones.insert(id, name.clone());
                    names.add(id, &name);
                    let area = regions.get(&id).map(String::as_str).unwrap_or("Other areas");
                    rows.push(serde_json::json!([id, name, area]));
                }
            }
            // Read the installed name tables once for this world, away from the render and UI threads.
            let zone_ids: Vec<_> = zones.keys().copied().collect();
            let directory = if label.is_none() {
                let Some(mut panel) = lua.app_data_mut::<Panel>() else { return Ok(false) };
                panel
                    .directory
                    .get_or_insert_with(|| {
                        let result = Arc::new(OnceLock::new());
                        let out = Arc::clone(&result);
                        if let Some(index) = world.index.clone()
                            && std::thread::Builder::new()
                                .name("navigator-names".into())
                                .spawn(move || {
                                    let entries = zone_ids.into_iter().flat_map(|z| {
                                        super::super::read_npc_names(&index, z)
                                            .unwrap_or_default()
                                            .into_values()
                                            .map(move |name| (z, name))
                                    });
                                    let _ = out.set(Directory::build(entries));
                                })
                                .is_ok()
                        {
                            return result;
                        }
                        let _ = result.set(Directory::default());
                        result
                    })
                    .clone()
            } else {
                Arc::default()
            };
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let Some(guide) = lua.app_data_ref::<Arc<destinations::Guide>>().map(|g| g.clone()) else {
                return Ok(false);
            };
            let logs = if label.is_none() { super::super::quests::names(world) } else { None };
            let targets = if label.is_none() { guide.rows(world) } else { Vec::new() };
            let here = world.zone.unwrap_or_default();
            let mut exact = std::collections::HashMap::new();
            let mut shown = targets.len();
            let mut remote = Vec::new();
            for (i, row) in targets.iter().enumerate() {
                if let Some((zone, name)) = row.remote(here)
                    && row.index_only()
                {
                    shown = shown.min(i);
                    let choice = -2 - i as i32;
                    exact.insert((zone, destinations::names::lookup(name)), choice);
                    remote.push((zone, name.to_owned(), choice));
                }
            }
            let request = serde_json::json!({
                "label":label, "saving":saving.unwrap_or(false), "here":world.zone, "near":near, "zones":rows, "focus":focus,
                "items":targets[..shown].iter().map(destinations::Row::item).collect::<Vec<_>>(),
                "ready":world.journal.complete()
            })
            .to_string();
            let Ok(mut slot) = PICKER.lock() else { return Ok(false) };
            *slot = Some(Picker {
                id,
                here,
                exact: Arc::new(exact),
                remote: Arc::new(remote),
                nearby: near,
                names,
                targets,
                directory,
                logs,
                guide,
                zones,
                reply: None,
            });
            drop(slot);
            let ok = crate::android_fs::with_activity(|env, activity| {
                let payload = env.new_string(request)?;
                env.call_method(
                    activity,
                    "showNavigator",
                    "(JLjava/lang/String;)V",
                    &[JValue::Long(id), JValue::Object(&payload)],
                )?;
                Ok(())
            })
            .is_ok();
            if ok {
                if let Some(mut p) = lua.app_data_mut::<Panel>() {
                    p.request = Some(id);
                }
            } else if let Ok(mut slot) = PICKER.lock() {
                *slot = None;
            }
            Ok(ok)
        })?,
    )?;
    nav.set(
        "choice",
        lua.create_function(|lua, ()| {
            let Some(mut panel) = lua.app_data_mut::<Panel>() else { return Ok((None, None, None)) };
            if let Some(id) = panel.request
                && let Ok(mut slot) = PICKER.lock()
                && let Some(p) = slot.as_mut().filter(|p| p.id == id)
                && let Some((zone, label)) = p.reply.take()
            {
                panel.request = None;
                // -1 cancels, 0 renames, positive IDs select zones. Other choices belong to this snapshot.
                let target = if zone <= -2 { p.targets.get((-2 - zone) as usize) } else { None };
                let pin = if let Some(row) = target {
                    let world = api::world(lua)?;
                    if let Some(point) = row.resolve(world) {
                        let t = lua.create_table()?;
                        t.set("zone", point.zone)?;
                        t.set("label", point.label)?;
                        if let Some([x, y, z]) = point.pos {
                            t.set("x", x)?;
                            t.set("y", y)?;
                            t.set("z", z)?;
                        }
                        if !row.key.is_empty() && p.guide.multiple(&row.key) {
                            t.set("entry", row.key.clone())?;
                        }
                        Some(t)
                    } else {
                        None
                    }
                } else {
                    None
                };
                *slot = None;
                return Ok((Some(zone.max(-2)), Some(label), pin));
            }
            Ok((None, None, None))
        })?,
    )?;
    Ok(())
}

/// Called on the picker's worker thread. Never access the game world from Java.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_NavigatorPicker_catalogue(
    env: jni::JNIEnv<'_>,
    _: JClass<'_>,
    id: i64,
    missions: jni::sys::jboolean,
) -> jni::sys::jstring {
    let snapshot = PICKER.lock().ok().and_then(|slot| {
        let p = slot.as_ref().filter(|p| p.id == id)?;
        Some((p.guide.clone(), p.logs.clone()?, p.zones.clone()))
    });
    let Some((guide, logs, zones)) = snapshot else { return std::ptr::null_mut() };
    let rows = guide.catalogue(&logs, missions != 0, &zones);
    let items: Vec<_> = rows.iter().map(destinations::Row::item).collect();
    let Ok(mut slot) = PICKER.lock() else { return std::ptr::null_mut() };
    let Some(p) = slot.as_mut().filter(|p| p.id == id) else { return std::ptr::null_mut() };
    let offset = p.targets.len();
    p.targets.extend(rows);
    drop(slot);
    let json = serde_json::json!({"offset":offset,"items":items}).to_string();
    env.new_string(json).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

/// A zone file can contain monsters and event actors too. These matches never imply an exact position.
#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_NavigatorPicker_zoneNames(
    mut env: jni::JNIEnv<'_>,
    _: JClass<'_>,
    id: i64,
    text: JString<'_>,
    here_only: jni::sys::jboolean,
) -> jni::sys::jstring {
    let Ok(query) = env.get_string(&text) else { return std::ptr::null_mut() };
    let query: String = query.into();
    let snapshot = PICKER.lock().ok().and_then(|slot| {
        let p = slot.as_ref().filter(|p| p.id == id)?;
        Some((p.directory.clone(), p.exact.clone(), p.remote.clone(), p.here))
    });
    let Some((directory, exact, remote, here)) = snapshot else { return std::ptr::null_mut() };
    // Do not hold the render thread's completion lock during a directory search or JSON encoding.
    let scope = (here_only != 0).then_some(here);
    let result = if scope.is_none() && query.is_empty() {
        serde_json::json!(remote.as_ref()).to_string()
    } else if let Some(names) = directory.get() {
        let rows: Vec<_> = names
            .find_in(&query, scope)
            .into_iter()
            .map(|(zone, name)| {
                let target = exact.get(&(zone, destinations::names::lookup(name)));
                (zone, name, target)
            })
            .collect();
        serde_json::json!(rows).to_string()
    } else {
        String::new()
    };
    env.new_string(result).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_NavigatorPicker_matches(
    mut env: jni::JNIEnv<'_>,
    _: JClass<'_>,
    id: i64,
    text: JString<'_>,
) -> jni::sys::jintArray {
    let Ok(query) = env.get_string(&text) else { return std::ptr::null_mut() };
    let query: String = query.into();
    let Ok(slot) = PICKER.lock() else { return std::ptr::null_mut() };
    let Some(p) = slot.as_ref().filter(|p| p.id == id) else { return std::ptr::null_mut() };
    let matches: Vec<i32> = p.names.ranked(&query, p.here, &p.nearby).into_iter().map(i32::from).collect();
    let Ok(a) = env.new_int_array(matches.len() as i32) else { return std::ptr::null_mut() };
    if env.set_int_array_region(&a, 0, &matches).is_err() {
        return std::ptr::null_mut();
    }
    a.into_raw()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_org_vanaclient_NavigatorPicker_complete(
    mut env: jni::JNIEnv<'_>,
    _: JClass<'_>,
    id: i64,
    zone: i32,
    text: JString<'_>,
) {
    if let Ok(mut slot) = PICKER.lock()
        && let Some(p) = slot.as_mut().filter(|p| p.id == id && p.reply.is_none())
    {
        let label: String = env.get_string(&text).map(Into::into).unwrap_or_default();
        p.reply = Some((zone, label.chars().filter(|c| !c.is_control()).take(64).collect()));
    }
}
