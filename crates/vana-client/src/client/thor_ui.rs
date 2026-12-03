//! The companion's pages, drawn with the client's menu frames and font (`GameUi`), never generic widgets.
//! Touches become commands here. Nothing in this module sends a packet.

use super::game_ui::GameUi;
use super::iteminfo::{self, Ctx};
use super::thor_logic::{self, Bag};
use crate::inventory::{self, ItemInfo};
const WHITE: [u8; 4] = [0x80, 0x80, 0x80, 0x80];
const YELLOW: [u8; 4] = [0x30, 0x78, 0x80, 0x80];
const GREY: [u8; 4] = [0x60, 0x60, 0x60, 0x80];
const TABS: [&str; 7] = ["Map", "Gear", "Party", "Items", "Keyboard", "Wiki", "GM"];
const CHANNELS: [&str; 6] = ["Say", "Party", "LS", "LS2", "Shout", "Tell"];
const STATS: [&str; 7] = ["STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"];
const ELEMS: [&str; 8] = ["Fire", "Ice", "Wind", "Earth", "Thund.", "Water", "Light", "Dark"];
const LETTERS: &str = "1234567890qwertyuiopasdfghjklzxcvbnm";
const SYMBOLS: &[&str] = &[
    "!", "@", "#", "$", "%", "^", "&", "*", "(", ")", "-", "=", "[", "]", "\\", ";", "'", ",", ".", "/", "<", ">", "?",
    "{", "}", "|", "_", "+", "~", "`",
];

/// Who a map dot is, in retail name-colour order. Shapes differ so the colours are not the only cue.
#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    Party,
    Alliance,
    Pc,
    Npc,
    /// Unclaimed monster.
    Mob,
    /// Claimed by us or our party.
    Ours,
    /// Claimed by someone else.
    Other,
    /// Call for help.
    Aggro,
    Dead,
}

#[derive(Clone, Copy)]
pub struct Dot {
    pub x: f32,
    pub z: f32,
    pub kind: Mark,
    pub target: bool,
    pub nm: Option<&'static str>,
}

pub struct MapIn<'a> {
    pub name: &'a str,
    pub size: [usize; 2],
    pub rgba: &'a [u8],
    pub region: super::map::Region,
    pub pos: (f32, f32),
    pub facing: f32,
    pub dots: &'a [Dot],
}

/// One companion frame's touch, in device pixels. A cancel or a second finger never sets `tap`.
#[derive(Clone, Copy, Default)]
pub struct Gesture {
    pub down: Option<[f32; 2]>,
    pub tap: Option<[f32; 2]>,
    pub drag: Option<[f32; 2]>,
    pub long: bool,
    pub cancelled: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Tab(u8),
    Menu,
    Zoom(i8),
    Gear(u8),
    Page(i8),
    Close,
    Bag(u8),
    Sort,
    Item(u8, u8),
    List,
    Channel(u8),
    Char(char),
    Back,
    Enter,
    Shift,
    Caps,
    Sym,
    Space,
    Recent(u8),
    Pin(u8),
    WikiBack,
    WikiFwd,
    WikiHome,
    WikiGo,
    Quest(u8),
    Search,
}

pub struct WikiCmd {
    pub show: bool,
    pub url: String,
    pub back: bool,
    pub forward: bool,
    pub home: bool,
    pub rect: [i32; 4],
}

pub struct Model {
    pub tab: u8,
    hits: Vec<([f32; 4], Kind)>,
    press: Option<Kind>,
    gear: Option<u8>,
    help: Option<(u16, u8, u8, bool)>,
    help_page: usize,
    pub(super) bag: u8,
    sort_name: bool,
    scroll: f32,
    /// List row height from the last layout (at least a 7 mm target). Drag uses it.
    row_h: f32,
    menu_open: bool,
    key_scroll: f32,
    key_max: f32,
    keys_overflow: bool,
    /// Visible rows, and how many rows the list has. Drag clamps to `list_len - list_rows`.
    list_rows: f32,
    list_len: usize,
    channel: u8,
    shift: bool,
    caps: bool,
    sym: bool,
    tell: Option<String>,
    search: String,
    search_on: bool,
    recent: Vec<String>,
    pins: Vec<String>,
    loaded: bool,
    links: Vec<String>,
    web: [f32; 4],
    wiki_url: Option<String>,
    wiki_back: bool,
    wiki_fwd: bool,
    wiki_home: bool,
    /// The map texture last given to the UI. The previous one is released when the zone changes.
    map_tex: String,
    /// Companion item icons, oldest first, capped so a long session does not keep every icon.
    icons: Vec<String>,
}

impl Model {
    pub const fn new() -> Self {
        Self {
            tab: 0,
            hits: Vec::new(),
            press: None,
            gear: None,
            help: None,
            help_page: 0,
            bag: 0,
            sort_name: false,
            scroll: 0.0,
            row_h: 16.0,
            menu_open: false,
            key_scroll: 0.0,
            key_max: 0.0,
            keys_overflow: false,
            list_rows: 1.0,
            list_len: 0,
            channel: 0,
            shift: false,
            caps: false,
            sym: false,
            tell: None,
            search: String::new(),
            search_on: false,
            recent: Vec::new(),
            pins: Vec::new(),
            loaded: false,
            links: Vec::new(),
            web: [0.0; 4],
            wiki_url: None,
            wiki_back: false,
            wiki_fwd: false,
            wiki_home: false,
            map_tex: String::new(),
            icons: Vec::new(),
        }
    }

    pub fn stamp(&self) -> u64 {
        let mut h = self.tab as u64;
        h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(self.bag as u64);
        h ^= (self.scroll as u32) as u64;
        h ^= self.gear.unwrap_or(99) as u64;
        h ^= (self.help.map(|h| h.0).unwrap_or(0) as u64) << 16;
        h ^= self.help_page as u64;
        h ^=
            (self.shift as u64) | ((self.caps as u64) << 1) | ((self.sym as u64) << 2) | ((self.sort_name as u64) << 3);
        h ^= self.search.len() as u64 ^ self.tell.as_ref().map(|s| s.len() as u64).unwrap_or(0) << 8;
        h ^= self.recent.len() as u64 ^ (self.pins.len() as u64) << 4 ^ (self.search_on as u64) << 12;
        h ^= (self.menu_open as u64) << 20;
        h
    }

    /// Pulls pinned and recent commands out of config once, then folds in newly sent ones.
    pub fn absorb(&mut self, cmds: Vec<String>, cfg: &mut crate::config::Config) {
        if !self.loaded {
            self.recent = cfg.thor_recent.clone();
            self.pins = cfg.thor_pins.clone();
            self.recent.truncate(8);
            self.pins.truncate(16);
            self.loaded = true;
        }
        let mut changed = false;
        // `note_command` stores newest first. Inserting that order at index 0 would leave the oldest on top.
        for c in cmds.into_iter().rev() {
            if self.recent.first().is_some_and(|r| r == &c) {
                continue;
            }
            self.recent.retain(|r| r != &c);
            self.recent.insert(0, c);
            self.recent.truncate(8);
            changed = true;
        }
        if changed {
            cfg.thor_recent = self.recent.clone();
            if let Err(e) = cfg.save() {
                log::warn!("thor: saving recent commands: {e:#}");
            }
        }
    }

    pub fn apply(
        &mut self,
        w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
        g: &Gesture,
        layout: [u32; 2],
        screen: [u32; 2],
        span: &mut f32,
    ) -> bool {
        if g.cancelled {
            self.press = None;
        }
        let at = |px: [f32; 2]| thor_logic::to_layout(px, screen, layout);
        if let Some(px) = g.down {
            self.press = self.hit(at(px));
        }
        if let Some(delta) = g.drag
            && matches!(self.press, Some(Kind::List | Kind::Item(_, _)))
            && self.help.is_none()
        {
            let dy = delta[1] * layout[1] as f32 / screen[1].max(1) as f32;
            let max = (self.list_len as f32 - self.list_rows).max(0.0);
            self.scroll = (self.scroll - dy / self.row_h.max(1.0)).clamp(0.0, max);
        }
        if let Some(delta) = g.drag
            && self.keys_overflow
            && matches!(
                self.press,
                Some(
                    Kind::Char(_)
                        | Kind::Shift
                        | Kind::Caps
                        | Kind::Sym
                        | Kind::Space
                        | Kind::Back
                        | Kind::Enter
                        | Kind::Channel(_)
                )
            )
        {
            let dy = delta[1] * layout[1] as f32 / screen[1].max(1) as f32;
            self.key_scroll = (self.key_scroll - dy).clamp(0.0, self.key_max);
        }
        let mut took_long = false;
        if g.long
            && let Some(kind) = self.press
        {
            took_long = match kind {
                Kind::Recent(i) => {
                    self.pin(i, cfg);
                    true
                }
                Kind::Pin(i) => {
                    self.unpin(i, cfg);
                    true
                }
                _ => false,
            };
            if took_long {
                self.press = None;
            }
        }
        if !took_long
            && let Some(px) = g.tap
            && let Some(kind) = self.press.take().or_else(|| self.hit(at(px)))
        {
            self.act(kind, w, span);
        }
        took_long
    }

    fn hit(&self, p: [f32; 2]) -> Option<Kind> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3])
            .map(|(_, k)| *k)
    }

    fn pin(&mut self, i: u8, cfg: &mut crate::config::Config) {
        let Some(cmd) = self.recent.get(i as usize).cloned() else { return };
        if self.pins.iter().any(|p| p == &cmd) {
            return;
        }
        self.pins.insert(0, cmd);
        self.pins.truncate(16);
        cfg.thor_pins = self.pins.clone();
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving pinned commands: {e:#}");
        }
    }

    fn unpin(&mut self, i: u8, cfg: &mut crate::config::Config) {
        let i = i as usize;
        if i >= self.pins.len() {
            return;
        }
        self.pins.remove(i);
        cfg.thor_pins = self.pins.clone();
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving pinned commands: {e:#}");
        }
    }

    fn act(&mut self, kind: Kind, w: Option<&mut super::World>, span: &mut f32) {
        match kind {
            Kind::Menu => self.menu_open = !self.menu_open,
            Kind::Tab(t) => {
                self.tab = t;
                self.menu_open = false;
                self.help = None;
                self.gear = None;
                self.scroll = 0.0;
                self.key_scroll = 0.0;
                self.search_on = false;
                self.tell = None;
                if t != 5 {
                    self.wiki_url = None;
                }
            }
            Kind::Zoom(n) if self.tab == 0 => *span = super::thor::zoom_span(*span, n as f32),
            Kind::Gear(slot) => {
                self.gear = Some(slot);
                self.help_page = 0;
                self.help = None;
            }
            Kind::Page(d) => {
                if d < 0 {
                    self.help_page = self.help_page.saturating_sub(1);
                } else {
                    self.help_page = self.help_page.saturating_add(1);
                }
            }
            Kind::Close => {
                self.help = None;
                self.gear = None;
            }
            Kind::Bag(c) => {
                self.bag = c;
                self.scroll = 0.0;
                self.help = None;
            }
            Kind::Sort => self.sort_name = !self.sort_name,
            Kind::Item(c, i) => {
                self.help = Some((0, c, i, false));
                self.help_page = 0;
                self.gear = None;
            }
            Kind::Channel(c) => {
                self.channel = c;
                self.sym = false;
                if c == 5 {
                    self.tell = Some(String::new());
                } else if let Some(world) = w {
                    self.tell = None;
                    let prefix = [" /say ", "/party ", "/linkshell ", "/linkshell2 ", "/shout "][c as usize];
                    super::chat_prefix(world, prefix.trim_start());
                    world.typing = true;
                }
            }
            Kind::Char(ch) => self.type_char(w, ch),
            Kind::Space => self.type_char(w, ' '),
            Kind::Back => self.backspace(w),
            Kind::Enter => self.enter(w),
            Kind::Shift => {
                self.shift = !self.shift;
                self.sym = false;
            }
            Kind::Caps => self.caps = !self.caps,
            Kind::Sym => self.sym = !self.sym,
            Kind::Recent(i) => {
                if let Some(world) = w
                    && let Some(cmd) = self.recent.get(i as usize)
                {
                    world.chat_input = cmd.clone();
                    world.chat_caret = None;
                    world.chat_anchor = None;
                    world.typing = true;
                    self.tell = None;
                }
            }
            Kind::Pin(i) => {
                if let Some(world) = w
                    && let Some(cmd) = self.pins.get(i as usize)
                {
                    world.chat_input = cmd.clone();
                    world.chat_caret = None;
                    world.chat_anchor = None;
                    world.typing = true;
                    self.tell = None;
                }
            }
            Kind::WikiBack => self.wiki_back = true,
            Kind::WikiFwd => self.wiki_fwd = true,
            Kind::WikiHome => {
                self.wiki_home = true;
                self.wiki_url = Some(thor_logic::WIKI_HOME.to_string());
            }
            Kind::WikiGo => {
                let q = self.search.trim().to_string();
                if !q.is_empty() {
                    self.wiki_url = Some(thor_logic::search_url(&q));
                }
                self.search_on = false;
            }
            Kind::Quest(i) => {
                if let Some(title) = self.links.get(i as usize) {
                    self.wiki_url = Some(thor_logic::wiki_url(title));
                    self.search_on = false;
                }
            }
            Kind::Search => {
                self.search_on = true;
                self.tell = None;
            }
            Kind::List | Kind::Zoom(_) => {}
        }
    }

    fn typing_search(&self) -> bool {
        self.tab == 5 && self.search_on
    }

    fn type_char(&mut self, w: Option<&mut super::World>, ch: char) {
        if self.typing_search() {
            if self.search.chars().count() < 48 {
                self.search.push(ch);
            }
            return;
        }
        if self.tell.is_some() {
            if let Some(t) = self.tell.as_mut()
                && t.chars().count() < 20
            {
                t.push(ch);
            }
            return;
        }
        let Some(world) = w else { return };
        world.typing = true;
        world.swkbd_out.push(egui::Event::Text(ch.to_string()));
        if self.shift {
            self.shift = false;
        }
    }

    fn backspace(&mut self, w: Option<&mut super::World>) {
        if self.typing_search() {
            self.search.pop();
            return;
        }
        if let Some(t) = self.tell.as_mut() {
            t.pop();
            return;
        }
        self.key(w, egui::Key::Backspace);
    }

    fn enter(&mut self, w: Option<&mut super::World>) {
        if self.typing_search() {
            let q = self.search.trim().to_string();
            if !q.is_empty() {
                self.wiki_url = Some(thor_logic::search_url(&q));
            }
            self.search_on = false;
            return;
        }
        if let Some(name) = self.tell.take() {
            let name = name.trim().to_string();
            if let Some(world) = w
                && !name.is_empty()
            {
                let body = super::strip_channel(&world.chat_input);
                world.chat_input =
                    if body.is_empty() { format!("/tell {name} ") } else { format!("/tell {name} {body}") };
                world.chat_caret = None;
                world.chat_anchor = None;
                world.typing = true;
            }
            return;
        }
        self.key(w, egui::Key::Enter);
    }

    fn key(&mut self, w: Option<&mut super::World>, key: egui::Key) {
        let Some(world) = w else { return };
        world.typing = true;
        let ev = |pressed| egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: Default::default(),
        };
        world.swkbd_out.extend([ev(true), ev(false)]);
    }

    pub fn take_wiki(&mut self, screen: [u32; 2], layout: [u32; 2]) -> WikiCmd {
        let show = self.tab == 5;
        let url = self.wiki_url.take().unwrap_or_default();
        let cmd = WikiCmd {
            show,
            url,
            back: self.wiki_back,
            forward: self.wiki_fwd,
            home: self.wiki_home,
            rect: if show { thor_logic::to_px(self.web, screen, layout) } else { [0; 4] },
        };
        self.wiki_back = false;
        self.wiki_fwd = false;
        self.wiki_home = false;
        cmd
    }

    pub fn draw(
        &mut self,
        w: Option<&super::World>,
        gu: &mut GameUi,
        layout: &thor_logic::ScreenLayout,
        _screen: [u32; 2],
        span: f32,
        map: Option<MapIn<'_>>,
        set_name: Option<&str>,
        external: bool,
    ) {
        self.hits.clear();
        self.keys_overflow = false;
        self.row_h = layout.target;
        let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
        gu.plain_frame(0.0, 0.0, lw, lh);
        self.tabs(gu, layout);
        let body = layout.body;
        match self.tab {
            0 => self.map_page(gu, w, body, span, map, layout.target),
            1 => self.gear_page(gu, w, body, set_name, layout.target),
            2 => self.party_page(gu, w, body),
            3 => self.items_page(gu, w, body, layout.target),
            4 => self.keys_page(gu, w, body, false, layout.target),
            5 => self.wiki_page(gu, w, body, external, layout.target),
            _ => {
                gu.plain_frame(body[0] + 8.0, body[1] + 24.0, 160.0, 36.0);
                gu.text("coming soon", body[0] + 88.0, body[1] + 34.0, 1, WHITE);
            }
        }
        if self.tab != 4 && self.typing_search() {
            let h = (layout.target * 5.0).min(body[3] * 0.55).max(layout.target * 2.0);
            let kb = [body[0], body[1] + body[3] - h, body[2], h];
            self.keys_page(gu, w, kb, true, layout.target);
        }
        if self.menu_open && matches!(layout.tabs, thor_logic::TabMode::Menu) {
            self.tab_menu(gu, layout);
        }
        self.help_window(gu, w, lw, lh, layout.target);
    }

    fn tabs(&mut self, gu: &mut GameUi, layout: &thor_logic::ScreenLayout) {
        let t = layout.target;
        let lw = layout.size[0] as f32;
        match layout.tabs {
            thor_logic::TabMode::Menu => {
                let label = format!("{}  …", TABS[self.tab as usize]);
                let w = (gu.text_width(&label) + t).clamp(t * 3.0, lw - 8.0);
                let r = [4.0, 2.0, w, t - 2.0];
                gu.plain_frame(r[0], r[1], r[2], r[3]);
                let ink = if self.menu_open { YELLOW } else { WHITE };
                gu.text(&label, r[0] + r[2] / 2.0, r[1] + (t - 16.0).max(1.0) / 2.0, 1, ink);
                self.hits.push((r, Kind::Menu));
            }
            thor_logic::TabMode::Wrap { rows, cols } => {
                let w = (lw - 8.0) / cols as f32;
                for i in 0..TABS.len() {
                    let row = i as u32 / cols;
                    let col = i as u32 % cols;
                    if row >= rows {
                        break;
                    }
                    let r = [4.0 + col as f32 * w, 2.0 + row as f32 * t, w - 2.0, t - 2.0];
                    gu.plain_frame(r[0], r[1], r[2], r[3]);
                    let ink = if self.tab == i as u8 { YELLOW } else { WHITE };
                    gu.text(TABS[i], r[0] + r[2] / 2.0, r[1] + (t - 16.0).max(1.0) / 2.0, 1, ink);
                    self.hits.push((r, Kind::Tab(i as u8)));
                }
            }
        }
    }

    fn tab_menu(&mut self, gu: &mut GameUi, layout: &thor_logic::ScreenLayout) {
        let t = layout.target;
        let body = layout.body;
        let h = t * TABS.len() as f32;
        let w = body[2].min(t * 8.0);
        gu.plain_frame(body[0], body[1], w, h);
        for (i, name) in TABS.iter().enumerate() {
            let r = [body[0] + 2.0, body[1] + i as f32 * t, w - 4.0, t - 2.0];
            let ink = if self.tab == i as u8 { YELLOW } else { WHITE };
            gu.text(name, r[0] + t * 0.4, r[1] + (t - 16.0).max(1.0) / 2.0, 0, ink);
            self.hits.push((r, Kind::Tab(i as u8)));
        }
    }

    fn map_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        body: [f32; 4],
        span: f32,
        map: Option<MapIn<'_>>,
        target: f32,
    ) {
        // The map fills the panel. North stays up and the player stays in the middle. Zoom sits on top.
        let area = body;
        if w.is_none() {
            self.watch_map(gu, "");
            gu.text("The map is here once you are in game.", area[0] + 4.0, area[1] + target, 0, WHITE);
            self.zoom_controls(gu, area, span, target);
            return;
        }
        let Some(map) = map else {
            self.watch_map(gu, "");
            gu.text("No map for this area.", area[0] + 4.0, area[1] + target, 0, WHITE);
            self.zoom_controls(gu, area, span, target);
            return;
        };
        self.watch_map(gu, map.name);
        if !gu.has_image(map.name) {
            gu.image(map.name, map.size[0] as u32, map.size[1] as u32, map.rgba.to_vec());
        }
        {
            let (b, _, _, _) = gu.parts();
            b.set_clip(Some(area));
            b.push_rect(area[0], area[1], area[2], area[3], [0.09, 0.08, 0.06, 1.0]);
        }
        let z = area[2] / span.max(1.0);
        let s = super::minimap::px_per_unit(&map.region);
        let (cx, cy) = (area[0] + area[2] / 2.0, area[1] + area[3] / 2.0);
        let (px, py) = (map.pos.0 * s, -map.pos.1 * s);
        let origin_x = cx + (map.region.ox as f32 - px) * z;
        let origin_y = cy + (map.region.oy as f32 - py) * z;
        // `modern_image` is the sharpest source the overlay has (an HD pack replaces the DAT). Nearest
        // sampling keeps a 512 map from smearing when the panel shows it larger than a texel.
        gu.image_rect_sharp(map.name, origin_x, origin_y, 512.0 * z, 512.0 * z, [1.0; 4]);
        let mut labels = Vec::new();
        for d in map.dots {
            let at = [cx + (d.x * s - px) * z, cy + (-d.z * s - py) * z];
            if at[0] < area[0] - 8.0
                || at[1] < area[1] - 8.0
                || at[0] > area[0] + area[2] + 8.0
                || at[1] > area[1] + area[3] + 8.0
            {
                continue;
            }
            draw_mark(gu, at, d.kind, d.target, d.nm.is_some());
            if let Some(name) = d.nm {
                let dist = (d.x - map.pos.0).hypot(d.z - map.pos.1);
                labels.push((at[0], at[1], dist, gu.text_width(name), name));
            }
        }
        let placed = thor_logic::place_labels(
            &labels.iter().map(|(x, y, dist, w, _)| (*x, *y, *dist, *w)).collect::<Vec<_>>(),
            13.0,
        );
        for (i, (_, _, _, _, name)) in labels.iter().enumerate() {
            if let Some((x, y)) = placed.get(i).copied().flatten() {
                gu.text(name, x, y, 0, YELLOW);
            }
        }
        let (fx, fz) = (map.facing.cos(), -map.facing.sin());
        let dir = [fx, -fz];
        let side_v = [-dir[1], dir[0]];
        let tip = [cx + dir[0] * 10.0, cy + dir[1] * 10.0];
        let left = [cx - dir[0] * 5.0 + side_v[0] * 5.0, cy - dir[1] * 5.0 + side_v[1] * 5.0];
        let right = [cx - dir[0] * 5.0 - side_v[0] * 5.0, cy - dir[1] * 5.0 - side_v[1] * 5.0];
        let orange = [0.86, 0.43, 0.16, 1.0];
        {
            let (b, _, _, _) = gu.parts();
            b.push_corners([tip, left, right, right], [orange; 4]);
            b.set_clip(None);
        }
        self.zoom_controls(gu, area, span, target);
    }

    fn zoom_controls(&mut self, gu: &mut GameUi, area: [f32; 4], span: f32, target: f32) {
        // Retail zoom is a factor of the whole map (fit = ×1, closest = ×4), not a raw pixel span.
        let s = target;
        self.button(gu, [area[0] + 4.0, area[1] + 4.0, s, s], "−", Kind::Zoom(-1));
        self.button(gu, [area[0] + s + 6.0, area[1] + 4.0, s, s], "+", Kind::Zoom(1));
        let label = format!("×{:.1}", 512.0 / span.max(1.0));
        gu.text(&label, area[0] + s * 2.0 + 12.0, area[1] + (s - 13.0).max(4.0) / 2.0, 0, WHITE);
    }

    fn watch_map(&mut self, gu: &mut GameUi, name: &str) {
        if self.map_tex == name {
            return;
        }
        if !self.map_tex.is_empty() {
            gu.release_image(&self.map_tex);
        }
        self.map_tex = name.to_string();
    }

    fn gear_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        body: [f32; 4],
        set_name: Option<&str>,
        target: f32,
    ) {
        let Some(world) = w else {
            gu.text("Equipment is here once you are in game.", body[0], body[1], 0, WHITE);
            return;
        };
        let (grid, status) = thor_logic::gear_place(body, target);
        let cell = grid[2] / 4.0;
        for slot in 0..16u8 {
            let (col, row) = super::thor::grid_cell(slot as usize);
            let r = [grid[0] + col as f32 * cell, grid[1] + row as f32 * cell, cell - 1.0, cell - 1.0];
            gu.plain_frame(r[0], r[1], r[2], r[3]);
            if let Some(id) = worn(world, slot as usize) {
                self.icon(
                    gu,
                    world.item_info.as_deref().map(|c| c as &dyn ItemInfo),
                    id,
                    r[0] + (r[2] - cell * 0.55) / 2.0,
                    r[1] + (r[3] - cell * 0.55) / 2.0,
                    cell * 0.55,
                );
            }
            self.hits.push((r, Kind::Gear(slot)));
        }
        let label = set_name.unwrap_or("No equip set matches");
        gu.text(label, body[0], body[1], 0, if set_name.is_some() { YELLOW } else { GREY });
        self.status(gu, world, status);
        if let Some(slot) = self.gear {
            self.help = worn(world, slot as usize).and_then(|id| {
                let (c, i) = world.inv.equip.get(slot as usize).copied().flatten()?;
                Some((id, c, i, true))
            });
        }
    }

    fn status(&mut self, gu: &mut GameUi, w: &super::World, area: [f32; 4]) {
        gu.plain_frame(area[0], area[1], area[2], area[3]);
        let p = super::items::persona(w);
        let mut y = area[1] + 4.0;
        let x = area[0] + 6.0;
        gu.text(&p.name, x, y, 0, WHITE);
        y += 14.0;
        if !p.ready {
            return;
        }
        let job = |slot: &Option<(String, u8)>| {
            slot.as_ref().map(|(lv, j)| {
                let name = super::items::JOBS.get(*j as usize).copied().unwrap_or("");
                format!("{lv}{name}")
            })
        };
        let line = match (job(&p.main), job(&p.sub)) {
            (Some(m), Some(s)) => format!("{m} / {s}"),
            (Some(m), None) => m,
            _ => String::new(),
        };
        let ink = if p.main_blue { [0xa0, 0x60, 0x20, 0x80] } else { WHITE };
        gu.text(&line, x, y, 0, ink);
        y += 14.0;
        gu.text(&format!("HP {}{}", p.hp.0, p.hp.1), x, y, 0, WHITE);
        y += 12.0;
        let hp_frac = frac(&p.hp.0, &p.hp.1);
        gu.retail_gauge(x, y, hp_frac);
        y += 14.0;
        gu.text(&format!("MP {}{}", p.mp.0, p.mp.1), x, y, 0, WHITE);
        y += 12.0;
        gu.retail_gauge(x, y, frac(&p.mp.0, &p.mp.1));
        y += 14.0;
        gu.text(&format!("TP {}", p.tp.trim()), x, y, 0, WHITE);
        y += 14.0;
        for (i, (base, bonus)) in p.stats.iter().enumerate() {
            gu.text(STATS[i], x, y, 0, WHITE);
            gu.text(base.trim(), x + 36.0, y, 0, WHITE);
            if let Some((s, tint)) = bonus {
                gu.text(s.trim(), x + 64.0, y, 0, tint.to_le_bytes());
            }
            y += 12.0;
        }
        if let Some(st) = w.stats.as_ref() {
            y += 2.0;
            gu.text(&format!("Atk {}", st.atk), x, y, 0, WHITE);
            gu.text(&format!("Def {}", st.def), x + area[2] / 2.0, y, 0, WHITE);
            y += 13.0;
            for (i, name) in ELEMS.iter().enumerate() {
                let col = i % 2;
                let row = i / 2;
                gu.text(
                    &format!("{name} {}", st.elem[i]),
                    x + col as f32 * area[2] / 2.0,
                    y + row as f32 * 12.0,
                    0,
                    WHITE,
                );
            }
        }
    }

    fn party_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, body: [f32; 4]) {
        let Some(world) = w else {
            gu.text("Party and status are here once you are in game.", body[0], body[1], 0, WHITE);
            return;
        };
        let mut y = body[1];
        if let Some((name, hpp)) = world.target.and_then(|id| world.entities.get(&id).map(|e| (e.name.clone(), e.hpp)))
        {
            let shown = if name.is_empty() { format!("{hpp}%") } else { format!("{name}  {hpp}%") };
            gu.text(&format!("Target  {shown}"), body[0], y, 0, YELLOW);
        } else {
            gu.text("No target", body[0], y, 0, GREY);
        }
        y += 18.0;
        let members: Vec<_> = world.party.party().take(6).collect();
        if members.is_empty() {
            gu.text("No party", body[0], y, 0, GREY);
            return;
        }
        for m in members {
            let away = m.away != 0 || m.zone != world.pos_zone;
            let name = if m.name.is_empty() { format!("{:#x}", m.id) } else { m.name.clone() };
            gu.text(&name, body[0], y, 0, if away { GREY } else { WHITE });
            gu.text(&format!("HP {:>3}%", m.hpp), body[0] + 90.0, y, 0, WHITE);
            gu.retail_gauge(body[0] + 140.0, y + 2.0, m.hpp as f32 / 100.0);
            gu.text(
                &format!("MP {:>3}%  TP {:>4}", m.mpp, m.tp),
                body[0] + 200.0,
                y,
                0,
                if away { GREY } else { WHITE },
            );
            y += 20.0;
        }
    }

    fn items_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, body: [f32; 4], target: f32) {
        let Some(world) = w else {
            gu.text("Items are here once you are in game.", body[0], body[1], 0, WHITE);
            return;
        };
        let bags = thor_logic::open_bags(&world.inv.sizes, world.inv.sizes2[4] != 0, world.mh_floors);
        if !bags.iter().any(|b| b.container == self.bag) {
            self.bag = bags.first().map(|b| b.container).unwrap_or(0);
        }
        let mut x = body[0];
        let mut y = body[1];
        let chip_h = target;
        for b in &bags {
            let tw = (gu.text_width(b.name) + target * 0.6).max(target);
            if x + tw > body[0] + body[2] && x > body[0] {
                x = body[0];
                y += chip_h;
            }
            let r = [x, y, tw, chip_h - 2.0];
            gu.plain_frame(r[0], r[1], r[2], r[3]);
            let ink = if b.container == self.bag { YELLOW } else { WHITE };
            gu.text(b.name, r[0] + r[2] / 2.0, r[1] + (chip_h - 16.0).max(1.0) / 2.0, 1, ink);
            self.hits.push((r, Kind::Bag(b.container)));
            x += tw + 2.0;
        }
        y += chip_h;
        let gil = inventory::gil_text(world.inv.gil() as i64);
        gu.text(&gil, body[0] + body[2] - gu.text_width(&gil), body[1], 0, YELLOW);
        let used = used_of(&world.inv, self.bag);
        let max = world.inv.sizes.get(self.bag as usize).copied().unwrap_or(0).saturating_sub(1);
        gu.text(&format!("{used}/{max}"), body[0], y, 0, WHITE);
        let sort = if self.sort_name { "By name" } else { "As stored" };
        let sw = (gu.text_width(sort) + target * 0.5).max(target);
        let sr = [body[0] + target * 3.2, y, sw, chip_h - 2.0];
        self.button(gu, sr, sort, Kind::Sort);
        y += chip_h;
        self.item_list(gu, world, &bags, [body[0], y, body[2], body[1] + body[3] - y]);
    }

    fn item_list(&mut self, gu: &mut GameUi, w: &super::World, bags: &[Bag], area: [f32; 4]) {
        let mut rows = w.inv.viewed(self.bag);
        if self.bag == 0 {
            rows.retain(|s| s.index != 0);
        }
        if self.sort_name {
            rows.sort_by(|a, b| item_name(w, a.id).cmp(&item_name(w, b.id)));
        }
        // Whole rows: item_list draws only those, so a fraction here left the last item out of reach.
        self.list_rows = (area[3] / self.row_h.max(1.0)).floor().max(1.0);
        self.list_len = rows.len();
        let max = (self.list_len as f32 - self.list_rows).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
        let start = self.scroll.floor() as usize;
        self.hits.push((area, Kind::List));
        if rows.is_empty() {
            gu.text("Empty", area[0], area[1], 0, GREY);
            return;
        }
        let mut y = area[1];
        for slot in rows.iter().skip(start) {
            if y + self.row_h > area[1] + area[3] {
                break;
            }
            let r = [area[0], y, area[2], self.row_h - 1.0];
            let icon = (self.row_h * 0.7).min(24.0);
            self.icon(gu, w.item_info.as_deref().map(|c| c as &dyn ItemInfo), slot.id, r[0], r[1], icon);
            let name = item_name(w, slot.id);
            gu.text(
                &name,
                r[0] + icon + 4.0,
                r[1] + (self.row_h - 16.0).max(1.0) / 2.0,
                0,
                if slot.equipped { YELLOW } else { WHITE },
            );
            if slot.count > 1 {
                let c = slot.count.to_string();
                gu.text(&c, r[0] + r[2] - gu.text_width(&c) - 4.0, r[1] + 2.0, 0, WHITE);
            }
            self.hits.push((r, Kind::Item(self.bag, slot.index)));
            y += self.row_h;
        }
        let _ = bags;
    }

    fn keys_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, body: [f32; 4], search: bool, target: f32) {
        let preview = if self.tell.is_some() {
            format!("Tell to: {}", self.tell.as_deref().unwrap_or(""))
        } else if search {
            format!("Search: {}", self.search)
        } else {
            w.map(|world| world.chat_input.clone()).unwrap_or_default()
        };
        let mut y = body[1];
        if !search {
            let mut x = body[0];
            for (i, name) in CHANNELS.iter().enumerate() {
                let tw = (gu.text_width(name) + target * 0.45).max(target);
                if x + tw > body[0] + body[2] && x > body[0] {
                    x = body[0];
                    y += target;
                }
                let r = [x, y, tw, target - 2.0];
                gu.plain_frame(r[0], r[1], r[2], r[3]);
                let ink = if self.channel == i as u8 { YELLOW } else { WHITE };
                gu.text(name, r[0] + r[2] / 2.0, r[1] + (target - 16.0).max(1.0) / 2.0, 1, ink);
                self.hits.push((r, Kind::Channel(i as u8)));
                x += tw + 2.0;
            }
            y += target;
        }
        gu.plain_frame(body[0], y, body[2], target - 2.0);
        gu.text(&tail(gu, &preview, body[2] - 8.0), body[0] + 4.0, y + (target - 16.0).max(1.0) / 2.0, 0, WHITE);
        y += target;
        let retail = if self.sym { symbol_rows() } else { letter_rows(self.shift || self.caps) };
        let widest = retail.iter().map(|r| r.len()).max().unwrap_or(1) as u32;
        let fits = widest as f32 * target <= body[2] + 1.0;
        let rows = if fits {
            retail
        } else {
            let (per, _) = thor_logic::key_plan(body[2], body[3], target, 36);
            let flat: Vec<_> = retail.into_iter().flatten().collect();
            chunk_keys(flat, per as usize)
        };
        let avail = (body[1] + body[3] - y).max(target);
        let block = rows.len() as f32 * target;
        self.keys_overflow = block > avail + 0.5;
        self.key_max = (block - avail).max(0.0);
        self.key_scroll = self.key_scroll.clamp(0.0, self.key_max);
        let top = y - self.key_scroll;
        for (ri, row) in rows.iter().enumerate() {
            let gap = 2.0;
            let kw = ((body[2] - gap * (row.len().saturating_sub(1) as f32)) / row.len().max(1) as f32).max(target);
            let ry = top + ri as f32 * target;
            if ry + target < y || ry > body[1] + body[3] {
                continue;
            }
            for (ci, (label, kind)) in row.iter().enumerate() {
                let r = [body[0] + ci as f32 * (kw + gap), ry, kw.min(body[2]), target - 2.0];
                let ink = match kind {
                    Kind::Shift if self.shift => YELLOW,
                    Kind::Caps if self.caps => YELLOW,
                    Kind::Sym if self.sym => YELLOW,
                    _ => WHITE,
                };
                gu.plain_frame(r[0], r[1], r[2], r[3]);
                gu.text(label, r[0] + r[2] / 2.0, r[1] + (target - 16.0).max(1.0) / 2.0, 1, ink);
                self.hits.push((r, *kind));
            }
        }
        if search || self.keys_overflow {
            return;
        }
        let chips_y = y + block + 2.0;
        self.chips(gu, body[0], chips_y, body[2], &self.pins.clone(), true, target);
        self.chips(gu, body[0], chips_y + target, body[2], &self.recent.clone(), false, target);
    }

    fn chips(&mut self, gu: &mut GameUi, x0: f32, y: f32, width: f32, cmds: &[String], pinned: bool, target: f32) {
        let mut x = x0;
        let mut y = y;
        for (i, cmd) in cmds.iter().take(8).enumerate() {
            let label: String = cmd.chars().take(18).collect();
            let tw = (gu.text_width(&label) + target * 0.4).max(target);
            if x + tw > x0 + width && x > x0 {
                x = x0;
                y += target;
            }
            let r = [x, y, tw, target - 2.0];
            gu.plain_frame(r[0], r[1], r[2], r[3]);
            gu.text(&label, r[0] + 4.0, r[1] + (target - 16.0).max(1.0) / 2.0, 0, if pinned { YELLOW } else { WHITE });
            let kind = if pinned { Kind::Pin(i as u8) } else { Kind::Recent(i as u8) };
            self.hits.push((r, kind));
            x += tw + 2.0;
        }
    }

    fn wiki_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, body: [f32; 4], external: bool, target: f32) {
        gu.text("BG-Wiki describes retail; this server can differ.", body[0], body[1], 0, GREY);
        let y = body[1] + target * 0.7;
        let btn = target;
        let go = [body[0] + body[2] - btn * 1.4, y, btn * 1.3, btn];
        let home = [go[0] - btn * 1.6, y, btn * 1.5, btn];
        let field_w = (home[0] - body[0] - 4.0).max(btn);
        let field = [body[0], y, field_w, btn];
        gu.plain_frame(field[0], field[1], field[2], field[3]);
        let shown = if self.search.is_empty() { "Search".to_string() } else { self.search.clone() };
        gu.text(
            &shown,
            field[0] + 4.0,
            field[1] + (btn - 16.0).max(1.0) / 2.0,
            0,
            if self.search.is_empty() { GREY } else { WHITE },
        );
        self.hits.push((field, Kind::Search));
        self.button(gu, go, "Go", Kind::WikiGo);
        self.button(gu, home, "Home", Kind::WikiHome);
        let nav_y = y + btn + 2.0;
        self.button(gu, [body[0], nav_y, btn, btn], "<", Kind::WikiBack);
        self.button(gu, [body[0] + btn + 4.0, nav_y, btn, btn], ">", Kind::WikiFwd);
        self.links = quest_titles(w);
        let mut ly = nav_y + btn + 4.0;
        let list_w = (body[2] * 0.34).clamp(target * 3.0, body[2] * 0.5);
        for (i, title) in self.links.iter().take(12).enumerate() {
            if ly + target > body[1] + body[3] {
                break;
            }
            let r = [body[0], ly, list_w, target - 2.0];
            let shown: String = title.chars().take(22).collect();
            gu.text(&shown, r[0], r[1] + (target - 16.0).max(0.0) / 2.0, 0, YELLOW);
            self.hits.push((r, Kind::Quest(i as u8)));
            ly += target;
        }
        let web_top = nav_y + btn + 4.0;
        let kb = if self.search_on { target * 5.0 } else { 0.0 };
        let side = body[0] + list_w + 4.0;
        self.web = [side, web_top, (body[0] + body[2] - side).max(1.0), (body[1] + body[3] - web_top - kb).max(target)];
        if external {
            gu.text("External site", self.web[0], (self.web[1] - 14.0).max(body[1]), 0, YELLOW);
        }
    }

    fn help_window(&mut self, gu: &mut GameUi, w: Option<&super::World>, lw: f32, lh: f32, target: f32) {
        let Some(world) = w else { return };
        let Some((mut id, c, i, equipped)) = self.help else { return };
        if id == 0 {
            id = world.inv.slots.get(&(c, i)).map(|s| s.0).unwrap_or(0);
            if id == 0 {
                self.help = None;
                return;
            }
            self.help = Some((id, c, i, equipped));
        }
        let Some(cache) = world.item_info.as_ref() else { return };
        let Some(it) = cache.item(id) else { return };
        let ext = world.inv.ext.get(&(c, i)).copied();
        let cx = Ctx {
            now: super::vana_now(world) as u32,
            equipped,
            shop: false,
            container: Some(c),
            flags: 0,
            voucher: super::maze::tabula_voucher(world, &it, ext.as_ref()),
        };
        let info = {
            let aug = gu.aug_ctx();
            iteminfo::build(&it, ext.as_ref(), &cx, &|g, k| gu.item_msg(g, k), &|s| gu.text_width(s), aug.as_ref())
        };
        let pages = info.pages.len().max(1);
        self.help_page = self.help_page.min(pages - 1);
        let rows = iteminfo::rows(&info, self.help_page);
        let (fw, fh) = ((lw - 8.0).min(target * 12.0), 8.0 + 16.0 * rows as f32 + target);
        let x = (lw - fw).max(4.0) / 2.0;
        let y = (lh - fh - target).max(target);
        gu.plain_frame(x, y, fw, fh);
        let icon = self.cache_icon(gu, Some(cache.as_ref() as &dyn ItemInfo), id);
        iteminfo::draw(gu, &info, self.help_page, icon.as_deref(), x, y);
        let close = [x + fw - target - 2.0, y + 2.0, target, target * 0.85];
        self.button(gu, close, "x", Kind::Close);
        if pages > 1 {
            self.button(gu, [x + 4.0, y + fh - target, target, target * 0.85], "<", Kind::Page(-1));
            self.button(gu, [x + target + 8.0, y + fh - target, target, target * 0.85], ">", Kind::Page(1));
        }
    }

    fn button(&mut self, gu: &mut GameUi, r: [f32; 4], label: &str, kind: Kind) {
        gu.plain_frame(r[0], r[1], r[2], r[3]);
        gu.text(label, r[0] + r[2] / 2.0, r[1] + 1.0, 1, WHITE);
        self.hits.push((r, kind));
    }

    fn icon(&mut self, gu: &mut GameUi, cache: Option<&dyn ItemInfo>, id: u16, x: f32, y: f32, size: f32) {
        if let Some(name) = self.cache_icon(gu, cache, id) {
            gu.image_rect(&name, x, y, size, size, [1.0; 4]);
        }
    }

    /// Uploads an item icon once, under a companion name, and drops the oldest past the cap. The main UI's
    /// own icons are left alone.
    fn cache_icon(&mut self, gu: &mut GameUi, cache: Option<&dyn ItemInfo>, id: u16) -> Option<String> {
        const CAP: usize = 128;
        let name = format!("thor-icon {id}");
        if !gu.has_image(&name) {
            let rgba = cache.and_then(|c| c.icon(id))?;
            if rgba.len() != 32 * 32 * 4 {
                return None;
            }
            gu.image(&name, 32, 32, rgba);
        }
        if let Some(i) = self.icons.iter().position(|n| n == &name) {
            let kept = self.icons.remove(i);
            self.icons.push(kept);
        } else {
            while self.icons.len() >= CAP {
                let old = self.icons.remove(0);
                gu.release_image(&old);
            }
            self.icons.push(name.clone());
        }
        Some(name)
    }
}

fn draw_mark(gu: &mut GameUi, at: [f32; 2], kind: Mark, target: bool, nm: bool) {
    let [x, y] = at;
    let k = if nm { 1.45 } else { 1.0 };
    let edge = [0.05, 0.04, 0.02, 0.95];
    if target {
        gu.rect(x - 7.0 * k, y - 7.0 * k, 14.0 * k, 14.0 * k, [0.75, 0.12, 0.1, 1.0]);
    }
    if nm {
        gu.rect(x - 6.2 * k, y - 6.2 * k, 12.4 * k, 12.4 * k, [0.95, 0.78, 0.2, 1.0]);
    }
    match kind {
        Mark::Party => diamond(gu, x, y, 5.0 * k, [0.35, 0.9, 1.0, 1.0], edge),
        Mark::Alliance => {
            diamond(gu, x, y, 4.6 * k, [0.45, 0.55, 1.0, 1.0], edge);
            diamond(gu, x, y, 2.0 * k, [0.95, 0.95, 0.95, 1.0], edge);
        }
        Mark::Pc => diamond(gu, x, y, 3.0 * k, [0.95, 0.95, 0.95, 1.0], edge),
        Mark::Npc => triangle(gu, x, y, 4.2 * k, [0.25, 0.82, 0.32, 1.0], edge),
        Mark::Mob => square(gu, x, y, 2.4 * k, [0.93, 0.88, 0.4, 1.0], edge),
        Mark::Ours => square(gu, x, y, 3.2 * k, [0.9, 0.18, 0.14, 1.0], edge),
        Mark::Other => square(gu, x, y, 3.2 * k, [0.82, 0.28, 0.75, 1.0], edge),
        Mark::Aggro => triangle(gu, x, y, 5.0 * k, [1.0, 0.52, 0.12, 1.0], edge),
        Mark::Dead => square(gu, x, y, 1.6, [0.4, 0.4, 0.4, 1.0], edge),
    }
}

fn square(gu: &mut GameUi, x: f32, y: f32, s: f32, rgba: [f32; 4], edge: [f32; 4]) {
    gu.rect(x - s - 0.8, y - s - 0.8, (s + 0.8) * 2.0, (s + 0.8) * 2.0, edge);
    gu.rect(x - s, y - s, s * 2.0, s * 2.0, rgba);
}

fn diamond(gu: &mut GameUi, x: f32, y: f32, s: f32, rgba: [f32; 4], edge: [f32; 4]) {
    let mut d = |s: f32, c: [f32; 4]| gu.quad([[x, y - s], [x + s, y], [x - s, y], [x, y + s]], [c; 4]);
    d(s + 0.9, edge);
    d(s, rgba);
}

fn triangle(gu: &mut GameUi, x: f32, y: f32, s: f32, rgba: [f32; 4], edge: [f32; 4]) {
    let mut tri = |s: f32, c: [f32; 4]| {
        gu.quad([[x, y - s], [x + s, y + s * 0.75], [x - s, y + s * 0.75], [x - s, y + s * 0.75]], [c; 4]);
    };
    tri(s + 0.9, edge);
    tri(s, rgba);
}

fn worn(w: &super::World, slot: usize) -> Option<u16> {
    let (c, i) = w.inv.equip.get(slot).copied().flatten()?;
    let (id, _) = w.inv.slots.get(&(c, i)).copied()?;
    (id != 0).then_some(id)
}

fn used_of(inv: &super::items::Inventory, c: u8) -> usize {
    inv.slots.range((c, 0)..=(c, 255)).filter(|&(&(cc, i), &(id, _))| id != 0 && !(cc == 0 && i == 0)).count()
}

fn item_name(w: &super::World, id: u16) -> String {
    w.item_info.as_ref().and_then(|c| c.item(id)).map(|it| it.name.clone()).unwrap_or_else(|| format!("{id}"))
}

fn frac(cur: &str, max: &str) -> f32 {
    let c: f32 = cur.chars().filter(|ch| ch.is_ascii_digit()).collect::<String>().parse().unwrap_or(0.0);
    let m: f32 = max.chars().filter(|ch| ch.is_ascii_digit()).collect::<String>().parse().unwrap_or(0.0);
    if m <= 0.0 { 0.0 } else { (c / m).clamp(0.0, 1.0) }
}

fn tail(gu: &GameUi, s: &str, max_w: f32) -> String {
    if gu.text_width(s) <= max_w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    for i in 0..chars.len() {
        let t: String = chars[i..].iter().collect();
        if gu.text_width(&t) <= max_w {
            return t;
        }
    }
    String::new()
}

fn chunk_keys(keys: Vec<(String, Kind)>, per: usize) -> Vec<Vec<(String, Kind)>> {
    let n = per.max(1);
    keys.chunks(n).map(|c| c.to_vec()).collect()
}

fn letter_rows(upper: bool) -> Vec<Vec<(String, Kind)>> {
    let case = |ch: char| if upper { ch.to_ascii_uppercase() } else { ch };
    let chars: Vec<char> = LETTERS.chars().map(case).collect();
    let mut rows = Vec::new();
    let mut at = 0;
    for n in [10, 10, 9, 7] {
        let row = chars[at..at + n].iter().map(|ch| (ch.to_string(), Kind::Char(*ch))).collect();
        rows.push(row);
        at += n;
    }
    rows.push(vec![
        ("Shift".into(), Kind::Shift),
        ("Caps".into(), Kind::Caps),
        ("#&".into(), Kind::Sym),
        ("space".into(), Kind::Space),
        ("del".into(), Kind::Back),
        ("Enter".into(), Kind::Enter),
    ]);
    rows
}

fn symbol_rows() -> Vec<Vec<(String, Kind)>> {
    let chars: Vec<(String, Kind)> =
        SYMBOLS.iter().map(|s| (s.to_string(), Kind::Char(s.chars().next().unwrap_or('?')))).collect();
    let mut rows = Vec::new();
    let mut at = 0;
    for n in [10, 10, 10] {
        let end = (at + n).min(chars.len());
        if at >= end {
            break;
        }
        rows.push(chars[at..end].to_vec());
        at = end;
    }
    rows.push(vec![
        ("ABC".into(), Kind::Sym),
        ("space".into(), Kind::Space),
        ("del".into(), Kind::Back),
        ("Enter".into(), Kind::Enter),
    ]);
    rows
}

pub(super) fn quest_titles(w: Option<&super::World>) -> Vec<String> {
    let Some(w) = w else { return Vec::new() };
    let Some(logs) = w.logs.as_ref() else { return Vec::new() };
    let mut out = Vec::new();
    for area in 0..logs.quests.len().min(11) {
        if !super::quests::area_on(w.expansions, area) {
            continue;
        }
        for idx in super::quests::rows(w, area, 0) {
            if let Some(e) = logs.quests[area].entries.get(idx) {
                let name = e.name.trim_start_matches(['+', '_']).trim();
                if !name.is_empty() {
                    out.push(name.to_string());
                }
            }
        }
    }
    for (log, file) in logs.missions.iter().enumerate().take(15) {
        if let Ok(idx) = super::journal::current(&w.journal, log, file)
            && let Some(e) = file.entries.get(idx)
        {
            let name = e.name.trim_matches('_').trim();
            if !name.is_empty() {
                out.push(name.to_string());
            }
        }
    }
    out.truncate(12);
    out
}
