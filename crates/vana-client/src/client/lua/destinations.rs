//! Navigator's destination browser. The journal and search open the same route preview.
pub mod names;

use super::super::{World, event, journal, missions, quests};
use crate::dat::journal::LogFile;
use crate::dat::names::NameSource;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    zone: u16,
    pos: Option<[f32; 3]>,
    #[serde(default)]
    npc: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Guide {
    version: u8,
    places: BTreeMap<String, Place>,
    guides: BTreeMap<String, Vec<[String; 2]>>,
    #[serde(default)]
    pages: BTreeMap<String, String>,
    #[serde(default)]
    notes: BTreeMap<String, String>,
}

#[derive(Clone)]
pub(super) struct Pin {
    pub zone: u16,
    pub pos: Option<[f32; 3]>,
    pub label: String,
    // Resolve a nearby entity again on selection. Never send its ID to Android.
    entity: Option<u32>,
}

pub(super) struct Row {
    kind: &'static str,
    distance: Option<u32>,
    pub key: String,
    title: String,
    detail: String,
    area: String,
    pin: Option<Pin>,
    page: Option<String>,
}

impl Guide {
    fn parse(bytes: &[u8]) -> Option<Self> {
        let g: Self = serde_json::from_slice(bytes).ok()?;
        let valid = |s: &str| !s.trim().is_empty() && s.len() <= 80 && !s.chars().any(char::is_control);
        if g.version != 1
            || g.places.len() > 8192
            || g.guides.len() > 4096
            || g.notes.len() > 4096
            || g.notes.iter().any(|(key, note)| !valid(key) || !valid(note))
            || g.pages.len() > 4096
            || g.pages.iter().any(|(key, page)| {
                !valid(key)
                    || page.is_empty()
                    || page.len() > 240
                    || page.split('/').any(|part| matches!(part, "" | "." | ".."))
                    || page.contains(['\\', '?', '#'])
                    || page.chars().any(|c| c.is_control() || c.is_whitespace())
            })
            || g.places.iter().any(|(name, p)| {
                !valid(name)
                    || p.zone == 0
                    || (p.pos.is_none() && p.npc)
                    || !p.pos.iter().flatten().all(|x| x.abs() < 32768.)
            })
            || g.guides.iter().any(|(key, steps)| {
                !valid(key)
                    || steps.is_empty()
                    || steps.len() > 128
                    || steps.iter().any(|[place, hint]| !g.places.contains_key(place) || !valid(hint))
            })
        {
            return None;
        }
        Some(g)
    }

    fn bundled() -> Self {
        Self::parse(include_bytes!(env!("VANA_COMPILED_GUIDE"))).expect("valid bundled Navigator guide")
    }

    pub fn load() -> Self {
        use std::io::Read;
        let path = crate::config::data_dir().join("navigator.json");
        if let Ok(file) = std::fs::File::open(path) {
            let mut bytes = Vec::new();
            const LIMIT: u64 = 2 * 1024 * 1024;
            if file.take(LIMIT + 1).read_to_end(&mut bytes).is_ok()
                && bytes.len() <= LIMIT as usize
                && let Some(guide) = Self::parse(&bytes)
            {
                return guide;
            }
            log::warn!("Ignoring invalid navigator.json, using built-in destinations");
        }
        Self::bundled()
    }

    pub fn supports(&self, key: &str) -> bool {
        self.guides.contains_key(key)
    }

    pub fn multiple(&self, key: &str) -> bool {
        self.guides.get(key).is_some_and(|stops| stops.len() > 1)
    }

    fn steps(&self, kind: &'static str, key: String, title: &str, description: &str) -> Vec<Row> {
        let row = |detail, pin| Row {
            kind,
            distance: None,
            key: key.clone(),
            page: self.pages.get(&key).cloned(),
            title: title.into(),
            detail,
            area: String::new(),
            pin,
        };
        let Some(steps) = self.guides.get(&key) else {
            let reason = self.notes.get(&key).map(String::as_str).unwrap_or("No guide yet · Search manually");
            let mut reference = row(reason.into(), None);
            reference.area = crate::dat::font::plain(description).chars().take(400).collect();
            return vec![reference];
        };
        steps
            .iter()
            .map(|[name, hint]| {
                let p = &self.places[name];
                row(
                    format!("{hint} · {name}"),
                    Some(Pin { zone: p.zone, pos: p.pos, label: name.clone(), entity: None }),
                )
            })
            .collect()
    }

    /// Only materialise the full log on demand. Completed and unstarted entries must
    /// never appear as active just because a catalogue contains a destination.
    pub fn catalogue(
        &self,
        logs: &crate::dat::journal::Logs,
        missions: bool,
        zones: &BTreeMap<u16, String>,
    ) -> Vec<Row> {
        let mut rows = Vec::new();
        let files = if missions { &logs.missions } else { &logs.quests };
        let kind = if missions { "Missions" } else { "Quests" };
        for (area, file) in files.iter().enumerate() {
            for (i, entry) in file.entries.iter().enumerate() {
                let title = if missions { journal::indent(&entry.name).0 } else { entry.name.trim_start_matches('+') };
                if title.trim().is_empty() || names::reserved(title) {
                    continue;
                }
                let key = if missions { format!("m:{area}:{i}") } else { format!("q:{area}:{}", entry.number) };
                rows.extend(self.steps(kind, key, title, &entry.desc));
            }
        }
        for row in &mut rows {
            if let Some(pin) = &row.pin {
                if let Some(name) = zones.get(&pin.zone) {
                    row.area = name.clone();
                } else {
                    row.detail = "Zone unavailable".into();
                    row.pin = None;
                }
            }
        }
        rows.sort_by(|a, b| a.title.cmp(&b.title));
        rows
    }

    fn mission(&self, journal: &journal::Store, log: usize, file: &LogFile) -> Vec<Row> {
        let Ok(i) = journal::current(journal, log, file) else { return vec![] };
        let Some(entry) = file.entries.get(i) else { return vec![] };
        self.steps("Missions", format!("m:{log}:{i}"), journal::indent(&entry.name).0, &entry.desc)
    }

    fn quests(&self, journal: &journal::Store, area: usize, file: &LogFile) -> Vec<Row> {
        let mut rows = Vec::new();
        for e in &file.entries {
            if quests::has(journal, area, e.number, false)
                && (e.name.starts_with('+') || !quests::has(journal, area, e.number, true))
            {
                rows.extend(self.steps(
                    "Quests",
                    format!("q:{area}:{}", e.number),
                    e.name.trim_start_matches('+'),
                    &e.desc,
                ));
            }
        }
        rows
    }

    pub fn rows(&self, w: &World) -> Vec<Row> {
        let mut rows = Vec::new();
        if w.journal.complete()
            && let Some(logs) = quests::names(w)
        {
            for log in missions::shown_logs(w) {
                if let Some(file) = logs.missions.get(log) {
                    rows.extend(self.mission(&w.journal, log, file));
                }
            }
            for (area, file) in logs.quests.iter().take(11).enumerate() {
                if quests::area_on(w.expansions, area) {
                    rows.extend(self.quests(&w.journal, area, file));
                }
            }
        }
        let here = w.zone.unwrap_or_default();
        let mut nearby = Vec::new();
        for (&id, e) in &w.entities {
            let Some(kind) = visible_kind(w, id) else { continue };
            let pin =
                Pin { zone: here, pos: Some([e.pos.x, e.pos.y, e.pos.z]), label: e.name.clone(), entity: Some(id) };
            let distance = e.pos.distance(w.pos) as u32;
            nearby.push((
                distance,
                Row {
                    kind,
                    distance: Some(distance),
                    key: String::new(),
                    page: None,
                    title: e.name.clone(),
                    detail: format!("{distance} yalms away"),
                    area: String::new(),
                    pin: Some(pin),
                },
            ));
        }
        nearby.sort_by(|(a, x), (b, y)| a.cmp(b).then_with(|| x.title.cmp(&y.title)));
        rows.extend(nearby.into_iter().map(|(_, row)| row));
        // Keep the displayed rows first. Distant NPCs in a large pack are looked up on demand.
        for (name, p) in
            self.places.iter().filter(|(_, p)| p.zone == here).chain(self.places.iter().filter(|(_, p)| p.zone != here))
        {
            if !p.npc || (p.zone == here && rows.iter().any(|r| r.kind == "NPCs" && r.title == *name)) {
                continue;
            }
            rows.push(Row {
                kind: "NPCs",
                distance: None,
                key: String::new(),
                page: None,
                title: name.clone(),
                detail: "Guide location".into(),
                area: String::new(),
                pin: Some(Pin { zone: p.zone, pos: p.pos, label: name.clone(), entity: None }),
            });
        }
        for row in &mut rows {
            if let Some(pin) = &row.pin {
                if row.remote(here).is_some() && self.places.len() > 250 {
                    continue;
                }
                row.area = w.names.as_ref().and_then(|names| names.place(pin.zone.into())).unwrap_or_default();
                if row.area.is_empty() {
                    row.detail = "Zone unavailable".into();
                    row.pin = None;
                }
            }
        }
        rows
    }
}

fn visible_kind(w: &World, id: u32) -> Option<&'static str> {
    let e = w.entities.get(&id)?;
    if id == w.my_id
        || e.name.trim().is_empty()
        || e.mob
        || !super::super::radar::shown(e)
        || event::hides(w, id)
        || e.target_off
        || e.flags & 6 != 0
        || !e.pos.is_finite()
    {
        return None;
    }
    Some(if matches!(e.kind, super::super::net::EntityKind::Player) { "Players" } else { "NPCs" })
}

impl Row {
    pub fn index_only(&self) -> bool {
        self.area.is_empty()
    }

    pub fn remote(&self, here: u16) -> Option<(u16, &str)> {
        let p = self.pin.as_ref()?;
        (self.kind == "NPCs" && p.zone != here && p.entity.is_none()).then_some((p.zone, &self.title))
    }

    pub fn item(&self) -> serde_json::Value {
        serde_json::json!({"kind":self.kind, "key":self.key, "title":self.title, "detail":self.detail,
            "area":self.area, "page":self.page, "available":self.available(),
            "zone":self.pin.as_ref().map(|pin| pin.zone), "distance":self.distance})
    }

    pub fn available(&self) -> bool {
        self.pin.is_some()
    }

    pub fn resolve(&self, w: &World) -> Option<Pin> {
        let mut pin = self.pin.clone()?;
        if let Some(id) = pin.entity {
            if w.zone != Some(pin.zone) || visible_kind(w, id)? != self.kind {
                return None;
            }
            let e = w.entities.get(&id)?;
            if e.name != self.title {
                return None;
            }
            pin.pos = Some([e.pos.x, e.pos.y, e.pos.z]);
        }
        Some(pin)
    }
}

/// Only an active entry has a destination. Modern merges the current and completed lists.
pub(super) fn selected(w: &World) -> Option<String> {
    if w.ui_hidden
        || w.typing
        || w.journal_roe.is_some()
        || w.list_search.is_some()
        || w.keyitems.is_some()
        || !w.journal.complete()
        || event::cinema(w)
    {
        return None;
    }
    if let Some(l) = w.missions.as_ref().and_then(|m| m.list.as_ref()) {
        if !w.modern && l.state != 2 {
            return None;
        }
        let journal::Row::Current(i) = l.rows.get(l.cursor)? else { return None };
        return Some(format!("m:{}:{i}", l.log));
    }
    let q = w.quests.as_ref()?;
    let l = q.list.as_ref()?;
    if q.roe.is_some() || l.mode == 1 || (!w.modern && l.state != 1) {
        return None;
    }
    let i = *l.rows.get(l.cursor)?;
    let file = w.logs.as_ref()?.quests.get(l.area)?;
    let entry = file.entries.get(i)?;
    if !quests::has(&w.journal, l.area, entry.number, false)
        || (l.mode == 2 && l.cursor >= quests::rows(w, l.area, 0).len())
    {
        return None;
    }
    Some(format!("q:{}:{}", l.area, entry.number))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::journal::Store;
    use crate::dat::journal::{Entry, LogFile};

    #[test]
    fn current_windurst_mission_offers_the_first_stop_and_a_return_trip() {
        let journal = Store { nation: 2, nation_mission: 0, received: 0x83ff_ffff, ..Default::default() };
        let mission =
            LogFile { entries: vec![Entry { name: "The Horutoto Ruins Experiment".into(), ..Default::default() }] };
        let guide = Guide::bundled();
        let rows = guide.mission(&journal, 2, &mission);
        assert_eq!(rows.first().unwrap().title, "The Horutoto Ruins Experiment");
        assert_eq!(rows.first().unwrap().pin.as_ref().unwrap().zone, 240);
        assert_eq!(rows.last().unwrap().pin.as_ref().unwrap().zone, 240);
        assert!(rows.iter().any(|row| row.pin.as_ref().is_some_and(|p| p.zone == 192)));
        assert!(guide.mission(&journal, 0, &mission).is_empty());
    }

    #[test]
    fn active_quests_use_the_number_not_the_position_and_unknown_steps_are_unavailable() {
        let guide = Guide::parse(include_bytes!("../../../data/navigator.json")).unwrap();
        let file = LogFile {
            entries: vec![
                Entry { number: 28, name: "+Teacher's Pet".into(), ..Default::default() },
                Entry { number: 19, name: "Other quest".into(), ..Default::default() },
            ],
        };
        let mut journal = Store::default();
        journal.current[2][0] = (1 << 28) | (1 << 19);
        journal.completed[2][0] = 1 << 28;
        let rows = guide.quests(&journal, 2, &file);
        assert_eq!(rows[0].title, "Teacher's Pet");
        assert_eq!(rows[0].pin.as_ref().unwrap().label, "Moreno-Toeno");
        assert!(!rows[1].available());
        journal.completed[2][0] |= 1 << 19;
        assert_eq!(guide.quests(&journal, 2, &file).len(), 1);
    }

    #[test]
    fn completion_and_cutscene_entries_explain_why_there_is_no_pin() {
        let data = br#"{"version":1,"places":{},"guides":{},"notes":{"m:4:63":"Completion record"},
            "pages":{"m:4:63":"Promathia_Mission_8-5"}}"#;
        let guide = Guide::parse(data).unwrap();
        let rows = guide.steps("Missions", "m:4:63".into(), "The Last Verse", "Story complete");
        assert_eq!(rows[0].detail, "Completion record");
        assert_eq!(rows[0].page.as_deref(), Some("Promathia_Mission_8-5"));
        assert!(!rows[0].available());
    }

    #[test]
    fn no_guess_on_dangling_or_unbounded_guide_data() {
        for bad in [
            r#"{"version":1,"places":{},"guides":{"m:2:0":[["missing","Visit"]]}}"#,
            r#"{"version":1,"places":{"npc":{"zone":0,"pos":[0,1,2]}},"guides":{}}"#,
            r#"{"version":1,"places":{},"guides":{},"pages":{"m:0:1":"//other.example"}}"#,
            r#"{"version":1,"places":{},"guides":{},"pages":{"m:0:1":"p/../bad"}}"#,
            r#"{"version":2,"places":{},"guides":{}}"#,
        ] {
            assert!(Guide::parse(bad.as_bytes()).is_none());
        }
    }

    #[test]
    #[ignore = "requires a local FFXI installation"]
    fn starter_targets_match_installed_journal() {
        let dir = crate::config::Config::load().ffxi_dir();
        let index = crate::dat::DatIndex::open_stock(&dir).unwrap();
        let logs = crate::dat::journal::Logs::load(&index);
        let names = crate::dat::names::Names::load(&index, crate::dat::items::Lang::En).unwrap();
        let zones: Vec<_> = (1..names.place_count() as u16)
            .filter(|&id| names.place(id.into()).is_some_and(|s| !s.trim().is_empty() && s != "none" && s != "???"))
            .collect();
        let journal_rows: usize = logs.missions.iter().chain(&logs.quests).map(|l| l.entries.len()).sum();
        let tables = zones.iter().filter(|&&id| super::super::super::read_npc_names(&index, id).is_ok()).count();
        eprintln!("{} named zones, {journal_rows} log entries, {tables} readable NPC tables", zones.len());
        assert!(zones.contains(&241));
        let guide = Guide::bundled();
        let areas = zones.iter().map(|&z| (z, names.place(z.into()).unwrap())).collect();
        for missions in [true, false] {
            let rows = guide.catalogue(&logs, missions, &areas);
            let keys: std::collections::BTreeSet<_> = rows.iter().map(|r| &r.key).collect();
            assert!(keys.len() > 200);
            assert!(rows.iter().all(|r| !r.title.is_empty()));
            let kind = if missions { "Missions" } else { "Quests" };
            let links =
                rows.iter().filter(|r| r.page.is_some()).map(|r| &r.key).collect::<std::collections::BTreeSet<_>>();
            let stops =
                rows.iter().filter(|r| r.available()).map(|r| &r.key).collect::<std::collections::BTreeSet<_>>();
            eprintln!("{kind}: {} distinct entries, {} linked, {} with leads", keys.len(), links.len(), stops.len());
        }
        for (key, title) in [
            ("m:2:0", "The Horutoto Ruins Experiment"),
            ("m:2:1", "The Heart of the Matter"),
            ("q:2:25", "Mihgo's Amigo"),
            ("q:2:28", "Teacher's Pet"),
            ("q:4:10", "The Old Lady"),
            ("q:4:24", "Elder Memories"),
        ] {
            let bits: Vec<_> = key.split(':').collect();
            let area: usize = bits[1].parse().unwrap();
            let n: usize = bits[2].parse().unwrap();
            let entry = if bits[0] == "m" {
                logs.missions[area].entries.get(n)
            } else {
                logs.quests[area].entries.iter().find(|e| e.number == n as u32)
            };
            assert_eq!(entry.map(|e| e.name.trim_start_matches('+')), Some(title), "{key}");
        }
    }

    /// Cross-check the generated catalogue against the actual game, with no game resources in the repository.
    #[test]
    #[ignore = "requires FFXI data and a local server source checkout"]
    fn generate_local_guide() {
        use crate::dat::{DatIndex, items::Lang, journal::Logs, names::Names};
        use std::io::Write;
        let index = DatIndex::open_stock(&crate::config::Config::load().ffxi_dir()).unwrap();
        let logs = Logs::load(&index);
        let names = Names::load(&index, Lang::En).unwrap();
        let mut entries = BTreeMap::new();
        for (kind, files) in [("m", logs.missions), ("q", logs.quests)] {
            for (area, file) in files.into_iter().enumerate() {
                for (i, e) in file.entries.into_iter().enumerate() {
                    let n = if kind == "m" { i } else { e.number as usize };
                    if !e.name.trim().is_empty() {
                        entries.insert(format!("{kind}:{area}:{n}"), (e.number, e.name, e.desc));
                    }
                }
            }
        }
        let mut zones = BTreeMap::new();
        let mut actors = BTreeMap::new();
        for id in 1..names.place_count() as u16 {
            if let Some(name) = names.place(id.into()).filter(|s| !s.trim().is_empty() && s != "none" && s != "???") {
                zones.insert(id, name);
                actors.insert(id, super::super::super::read_npc_names(&index, id).unwrap_or_default());
            }
        }
        let mut child = std::process::Command::new("python")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/data/navigator_gen.py"))
            .arg(std::env::var_os("VANA_SERVER_SOURCE").expect("Set VANA_SERVER_SOURCE"))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let game = serde_json::json!({"entries":entries,"zones":zones,"actors":actors});
        child.stdin.take().unwrap().write_all(&serde_json::to_vec(&game).unwrap()).unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        let guide = Guide::parse(&output.stdout).expect("valid generated guide");
        assert!(guide.guides.len() > 100 && guide.places.len() > 1000);
        assert!(guide.guides.keys().all(|key| game["entries"].get(key).is_some()));
        assert!(guide.places.values().all(|p| game["zones"].get(p.zone.to_string()).is_some()));
        assert!(output.stdout.len() <= 2 * 1024 * 1024);
        eprintln!("{} entries, {} places", guide.guides.len(), guide.places.len());
        if let Some(dest) = std::env::var_os("VANA_GUIDE_OUTPUT") {
            std::fs::File::create_new(dest).unwrap().write_all(&output.stdout).unwrap();
        }
    }
}
