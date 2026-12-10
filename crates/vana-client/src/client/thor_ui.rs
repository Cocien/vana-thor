//! The companion's pages, drawn with the client's menu frames and font (`GameUi`), never generic widgets.
//! Touches become commands here. Nothing in this module sends a packet.

use super::game_ui::GameUi;
use super::iteminfo::{self, Ctx};
use super::thor_logic::{self, Bag};
use crate::inventory::{self, ItemInfo};
use std::collections::{BTreeMap, BTreeSet};

/// Android's touch slop, in dp. Device pixels are this times the screen density.
const SLIDE_DP: f32 = 8.0;
/// A held chip whose finger has travelled this far is sliding: a second finger down is not a rollover.
/// Keys use the density slop ([`SLIDE_DP`]); this is the chip rule's floor, for panels where 8 dp is less.
const CHIP_ROLL_PX: f32 = 12.0;
/// Shown when Pin is tapped and the row already holds 16 commands. A pin is not dropped to make room.
const PIN_FULL: &str = "16 pins: unpin one first";
const WHITE: [u8; 4] = [0x80, 0x80, 0x80, 0x80];
const YELLOW: [u8; 4] = [0x30, 0x78, 0x80, 0x80];
const GREY: [u8; 4] = [0x60, 0x60, 0x60, 0x80];
#[cfg(feature = "dev-tools")]
const CAMP_TAB_LABEL: &str = "Camps";
#[cfg(not(feature = "dev-tools"))]
const CAMP_TAB_LABEL: &str = "";
const TABS: [&str; 9] = ["Map", "Gear", "Party", "Items", "Keyboard", "Wiki", "GM", "Chat", CAMP_TAB_LABEL];
const CHANNELS: [&str; 6] = ["Say", "Party", "LS", "LS2", "Shout", "Tell"];
const STATS: [&str; 7] = ["STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"];
const ELEMS: [&str; 8] = ["Fire", "Ice", "Wind", "Earth", "Thund.", "Water", "Light", "Dark"];
const FILTERS: [&str; 4] = ["PC", "NPC", "Mob", "NM"];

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
    /// Placed from Wide Scan only (position as of the scan): drawn hollow and dimmer. Live entities are solid.
    pub scan: bool,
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

/// One pointer transition, in the order the platform delivered it. A frame may hold many.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// 1 finger, 2 stylus, 4 eraser, 0 unknown. The eraser counts as a stylus.
    Down {
        id: i32,
        pos: [f32; 2],
        tool: u8,
    },
    Move {
        id: i32,
        pos: [f32; 2],
    },
    Up {
        id: i32,
        pos: [f32; 2],
    },
    Cancel,
}

/// A contact that is still on the screen. `moved` is travel from `origin` past 8 dp.
#[derive(Clone, Copy)]
struct Contact {
    pos: [f32; 2],
    origin: [f32; 2],
    tool: u8,
    moved: bool,
    /// Where this finger was when the pinch pair locked.
    pair_from: [f32; 2],
    /// Slid after the pair locked. A drag from before the partner landed does not count.
    pair_moved: bool,
    /// Already dragging when the partner landed. That drag is not the start of a pinch.
    dragged_at_pair: bool,
}

/// Stylus or the eraser end. A finger beside either one is a palm.
fn is_stylus(tool: u8) -> bool {
    matches!(tool, 2 | 4)
}

fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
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
    /// The game's sort of the open bag (`items::auto_sort_c`, c2s 0x03A).
    Pack,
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
    Filter(u8),
    /// The Map tab's Auto Wide Scan button (Off / 15 s / 20 s).
    AutoScan,
    Status,
    Pad,
    Mode(u8),
    Undo,
    Clear,
    Cand(u8),
    /// One of the three swipe suggestions.
    Swipe(u8),
    ChatTab(u8),
    ChatLine(u16),
    ChatReply,
    ChatJump,
    /// Action row under a long-pressed chip.
    ChipEdit,
    ChipPinToggle,
    ChipDismiss,
    ChipUndoPin,
    /// A GM page button.
    Gm(u8),
    /// A camps header button.
    Camp(u8),
    /// One camp spot's button: the stable slot, then 0 on/off, 1 radius −, 2 radius +, 3 remove.
    Spot(u8, u8),
    /// A recent name on the GM page.
    Pick(u8),
    /// One row of a GM picker. The index is into the filtered list.
    GmRow(u16),
    /// "Type an id" or "Type a name" under a picker.
    GmFallback,
    /// The monster picker's zone button.
    GmZone,
    /// Leave the picker, or return from the zone list to the monsters.
    GmBack,
    /// One row of a server custom menu on the companion.
    MenuPick(u8),
    /// Cancel that menu (the same answer as Escape on the top screen).
    MenuBack,
}

/// The row under a long-pressed chip. Nothing is edited or pinned until a button is tapped.
#[derive(Clone)]
struct ChipAction {
    cmd: String,
    from_pin: bool,
    anchor: [f32; 4],
}

/// An unpin that can be put back until `until`. No extra confirm, including a default.
struct ChipUndo {
    cmd: String,
    index: usize,
    until: std::time::Instant,
}

/// A line from Android's keyboard, sorted before anything changes (`Model::ime_line`).
#[derive(Debug, PartialEq)]
enum ImeLine {
    /// Nothing but blanks while Tell asks for a name.
    Blank,
    /// The first word is not a name (letters only, up to 15).
    BadName,
    /// Goes to the chat line. `name`: a tell name that came with it; `msg` may then be empty.
    Send { name: Option<String>, msg: String },
}

/// The Keyboard tab's Android text box, as sent to Java (`setImeField`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImeCmd {
    pub show: bool,
    /// False outside the game world: the box is greyed out and refuses lines.
    pub enabled: bool,
    pub hint: &'static str,
    /// Surface pixels.
    pub rect: [i32; 4],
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
    /// The last paint's hits. A tab, symbol layer, shift, or search in this batch has moved on.
    hits_stale: bool,
    press: Option<Kind>,
    /// Fingers and styli still touching. A swallowed palm is not in here.
    contacts: BTreeMap<i32, Contact>,
    /// `dpi / 160`. Touch slop is [`SLIDE_DP`] times this. The chip-hold slop is 8 dp at this density too.
    density: f32,
    /// The contact a key, a swipe, or a stroke follows. The first down, until it lifts or a rollover.
    primary: Option<i32>,
    /// Distance of the pinch once it has started. On the map either finger sliding starts it.
    /// The first sample does not zoom.
    pinch: Option<f32>,
    /// The second finger down, with the primary. A later finger does not take its place.
    pinch_ids: Option<(i32, i32)>,
    /// Finger ids ignored because a stylus is down. Their later moves are not a pinch.
    swallowed: BTreeSet<i32>,
    /// When the current click went down. Empty during a pinch, so a resting pair is not a held key.
    down_at: Option<std::time::Instant>,
    /// The hold already opened the action row, so it is not offered again until the finger lifts.
    long_armed: bool,
    /// The long press opened the row. The release is not also a tap.
    long_sent: bool,
    /// Edit was chosen from the action row. The lift does not also send.
    /// Read by the frame stamp and by tests.
    chip_edited: bool,
    /// The finger left the press by more than the 8 dp hold slop. A long-press then does not open the row.
    chip_drift: bool,
    /// The command under the finger when it went down. A later insert into recents does not retarget it.
    chip_cmd: Option<String>,
    /// Command text painted with each chip hit. The lists can shift before the next press.
    chip_paint: Vec<(Kind, String)>,
    /// Last chip gesture: 0 none, 1 sent, 2 edited, 3 pinned. Not drawn.
    chip_did: u8,
    /// Action row under a chip, and the buttons hit before the keys.
    chip_action: Option<ChipAction>,
    chip_buttons: Vec<([f32; 4], Kind)>,
    /// Undo for the unpin that just happened.
    chip_undo: Option<ChipUndo>,
    /// A short line after Pin was refused. Drawn on the keyboard until it expires or the next press.
    chip_status: String,
    chip_status_until: Option<std::time::Instant>,
    /// Layout size from the last frame, so the action row stays on the companion.
    layout_size: [f32; 2],
    /// The line a chip tap just queued behind Enter. That Enter sends it without handwriting.
    /// Cleared once a game frame has drained `swkbd_out`, or when the line is edited.
    bare_line: Option<String>,
    /// How many times a game frame has drained `swkbd_out`, and that count when `bare_line` was set.
    swkbd_gen: u64,
    bare_gen: u64,
    gear: Option<u8>,
    help: Option<(u16, u8, u8, bool)>,
    help_page: usize,
    help_rows: usize,
    help_pages: usize,
    pub(super) bag: u8,
    sort_name: bool,
    scroll: f32,
    /// Party member scroll is in layout pixels. The item list uses `scroll` in rows, and a tab change clears it.
    party_scroll: f32,
    party_max: f32,
    /// List row height from the last layout (at least a 7 mm target). Drag uses it.
    row_h: f32,
    /// Momentum after a list drag lifts, and what it moves: 0 nothing, 1 the item list, 2 the chat log.
    fling: thor_logic::Fling,
    fling_on: u8,
    /// When the event being applied arrived (the platform sample's stamp), else the frame clock.
    ev_at: Option<std::time::Instant>,
    /// Why the last Sort tap did nothing, until then.
    pack_note: Option<(&'static str, std::time::Instant)>,
    menu_open: bool,
    key_scroll: f32,
    key_max: f32,
    keys_overflow: bool,
    gear_scroll: f32,
    gear_max: f32,
    status_scroll: f32,
    status_max: f32,
    bag_scroll: f32,
    bag_max: f32,
    bag_rail: bool,
    menu_scroll: f32,
    menu_max: f32,
    /// Map dot filters, bits PC, NPC, Mob, NM. All on until the player turns one off.
    filters: u8,
    /// Config `thor_auto_scan` (seconds, 0 Off), as the Map tab's button shows it.
    auto_scan: u16,
    /// The button was tapped: the next pass writes `auto_scan` to the config and saves it.
    auto_scan_tapped: bool,
    /// Auto Wide Scan was just turned on: `AUTO_SCAN_WARNING` shows on the map until then.
    scan_note: Option<std::time::Instant>,
    /// When the last backspace landed, so a held key can repeat.
    back_at: Option<std::time::Instant>,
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
    wiki_external: bool,
    /// The retail hand is drawn when the pad is on this screen.
    pub(super) hand: bool,
    focus: Option<super::thor_focus::Wid>,
    web_focus: bool,
    write: bool,
    /// Config `thor_handwriting`. Off skips every ink path.
    pub(super) handwriting: bool,
    /// Config `thor_gm_tab`. Off, the GM tab is not in the row.
    gm_tab: bool,
    /// Config `thor_swipe`. A drag across letters enters a word. A short tap still types.
    swipe: bool,
    /// Config `thor_android_keyboard`. The Keyboard tab shows Android's text box instead of the keys.
    android_kb: bool,
    /// Where the Android text box goes, in layout units. Zero when this paint did not place one.
    ime_rect: [f32; 4],
    /// Android keyboard, Tell channel: who each line goes to. None asks for the name (the line's first word).
    ime_tell_to: Option<String>,
    /// Android keyboard: why the last line was not taken (it stays in the box).
    ime_note: &'static str,
    trail: Vec<[f32; 2]>,
    /// When each drawn trail point was sampled. Same length as `trail`. Points older than 600 ms go.
    trail_at: Vec<std::time::Instant>,
    /// The whole swipe, including points that have faded off the drawn line. Recognition uses this.
    swipe_path: Vec<[f32; 2]>,
    swiping: bool,
    /// The key under the finger during a swipe. Cleared when the finger lifts.
    under: Option<Kind>,
    /// Pointer id that owns `trail`. A different pointer cancels the swipe.
    swipe_ptr: i32,
    /// Swipes kept while a handwriting word is still pending, in the order they were drawn.
    /// Each one is inserted after that word commits. A later swipe does not replace an earlier one.
    swipe_hold: Vec<Vec<String>>,
    /// The text last inserted for a swipe, including the trailing space.
    swipe_word: String,
    swipe_alts: Vec<String>,
    swipe_q: [f32; 2],
    swipe_p: [f32; 2],
    swipe_a: [f32; 2],
    swipe_key: f32,
    /// On the handwriting on->off edge. The Android frame calls `inkPause` and clears it.
    pub(super) ink_pause: bool,
    /// 0 unknown, 1 no Play services, 2 needs the model, 3 waiting for a network, 4 downloading, 5 ready.
    pub(super) ink_state: u8,
    /// Config `thor_ink_wifi`. State 3 is Wi-Fi when this is set, and any validated network when it is not.
    ink_wifi: bool,
    /// The one pending word. Committed whole, or left here.
    ink_text: String,
    /// Bytes of `ink_text` kept from a word that could not be committed. The rest is the live recognition.
    live_from: usize,
    cands: Vec<String>,
    strokes: Vec<Vec<[f32; 2]>>,
    live: Vec<[f32; 2]>,
    inking: bool,
    pad_rect: [f32; 4],
    pub(super) recognize: bool,
    pub(super) ink_want: bool,
    /// One-shot: cancel the recognition that is in flight.
    pub(super) ink_drop: bool,
    /// Stays set after that cancel until the next finished stroke, so a late result cannot return.
    pub(super) ink_hold: bool,
    /// The current strokes have been sent for recognition and the result is not back yet.
    ink_wait: bool,
    /// Shown when a key is not applied because the word is still pending.
    ink_note: &'static str,
    /// A finished word that belongs to the chat line while a GM or camp prompt is open.
    chat_word: String,
    /// The companion screen is up. A pending word is not written into chat while it is down.
    companion_up: bool,
    pub(super) wiki_key: Option<i32>,
    pub(super) wiki_scroll: [i32; 2],
    map_pan: [f32; 2],
    party_n: usize,
    bag_n: usize,
    bag_ids: Vec<u8>,
    hold: super::thor_focus::Hold,
    prev_pad: Vec<u8>,
    /// The map texture last given to the UI. The previous one is released when the zone changes.
    map_tex: String,
    /// Companion item icons, oldest first, capped so a long session does not keep every icon.
    icons: Vec<String>,
    pub(super) chat: super::thor_chat::Board,
    camp: super::thor_page::CampView,
    camp_lo: i32,
    camp_hi: i32,
    /// Set once from the character's level. Later stepper taps are the player's.
    camp_band: bool,
    camp_name: String,
    gm_lines: Vec<String>,
    gm_names: Vec<String>,
    /// A recent name or the last one sent, ahead of the current target.
    picked: String,
    speed: i32,
    weather: i32,
    pending: Option<super::thor_page::Pending>,
    ask: Option<super::thor_page::Ask>,
    ask_text: String,
    /// Zone the monster picker lists. Set from the zone you are in when Spawn or Goto id opens.
    mob_zone: u16,
    /// The open monster picker sends `!spawnmob` (else `!gotoid`).
    mob_spawn: bool,
    /// The zone list is choosing `mob_zone`, not sending `!zone`.
    zone_for_mob: bool,
    /// The tab the open prompt was asked from (a prompt over a prompt keeps the first one's).
    ask_from: u8,
    page_max: f32,
    /// A server custom menu is covering the page (the companion is up and `gmtell` is open).
    server_menu: bool,
    /// How many options that menu has. The pad's focus list is these rows plus Back.
    gm_menu_n: usize,
    gm_menu_scroll: f32,
    gm_menu_max: f32,
    /// Last cursor this menu revealed. `usize::MAX` until the first paint, so a new prompt scrolls to its row.
    gm_menu_cursor: usize,
    /// `/say` lines waiting on the one-second chat gate. A refresh stays last.
    queued: Vec<super::thor_page::PendingSay>,
    /// A refused say is not tried again until this instant.
    say_hold: Option<std::time::Instant>,
    /// One list refresh after a camp action's BC reply, or at this instant.
    refresh_wait: Option<super::thor_page::RefreshWait>,
    /// Spot ids in the order their buttons were first drawn. A hit stores the index, not the row.
    spot_slots: Vec<String>,
    /// The Camps page drew its lsb-bots note on a row of its own (no room beside the level band).
    camp_note_row: bool,
    /// How many times this frame's slot pass has reclaimed. Tests check it stays at one per pass.
    #[cfg(test)]
    reclaim_n: u32,
}

/// What a commit of the pending word did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InkCommit {
    /// The word is in the line, or there was nothing to add.
    Done,
    /// The word does not fit, or recognition is still running. Do not send. Nothing was cleared.
    Hold,
    /// Search, tell, no world, or the companion is off. The word stays. The typed line may still send.
    Skip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decide {
    Done,
    Hold,
    Skip,
    Insert,
}

/// The same filtering a chat-line text event applies before `fep::insert`.
fn filter_ink(text: &str, fep_open: bool, space_open: bool) -> String {
    let t = if space_open { text.strip_prefix(' ').unwrap_or(text) } else { text };
    t.chars().filter(|c| !c.is_control() && !(fep_open && *c == ' ')).collect()
}

/// Events before the first pressed Enter, and that Enter plus everything after it.
/// The game's Enter must not apply characters that were queued after it.
fn split_before_enter(queued: Vec<egui::Event>) -> (Vec<egui::Event>, Vec<egui::Event>) {
    let mut before = Vec::new();
    let mut after = Vec::new();
    let mut seen = false;
    for ev in queued {
        let enter = matches!(ev, egui::Event::Key { key: egui::Key::Enter, pressed: true, .. });
        if seen || enter {
            seen = true;
            after.push(ev);
        } else {
            before.push(ev);
        }
    }
    (before, after)
}

/// Events appended after `already` were pushed behind a queue that may already hold Enter.
/// They belong in front of that queue, as `insert_pending` places a handwriting word.
fn insert_ahead_of_enter(queued: &mut Vec<egui::Event>, already: usize) {
    if already == 0 || already >= queued.len() {
        return;
    }
    let appended = queued.split_off(already);
    let rest = std::mem::take(queued);
    queued.extend(appended);
    queued.extend(rest);
}

/// Whether `fep::insert` would take `text` whole. The line is put back either way.
fn line_fits(world: &mut super::World, text: &str) -> bool {
    let snap = (world.chat_input.clone(), world.chat_caret, world.chat_anchor, world.space_open);
    let ok = super::fep::insert(world, text);
    (world.chat_input, world.chat_caret, world.chat_anchor, world.space_open) = snap;
    ok
}

/// Camps/GM status while a queued say waits for the player to finish their chat line.
const WAIT_TYPING: &str = "Waiting: chat line open";

enum PickAct {
    Zone(u16),
    Mob { spawn: bool, id: u32 },
    Name { bring: bool, name: String },
}

struct PickChoice {
    label: String,
    nm: bool,
    act: PickAct,
}

impl Model {
    pub const fn new() -> Self {
        Self {
            tab: 0,
            hits: Vec::new(),
            hits_stale: false,
            press: None,
            contacts: BTreeMap::new(),
            density: 1.0,
            primary: None,
            pinch: None,
            pinch_ids: None,
            swallowed: BTreeSet::new(),
            down_at: None,
            long_armed: false,
            long_sent: false,
            chip_edited: false,
            chip_drift: false,
            chip_cmd: None,
            chip_paint: Vec::new(),
            chip_did: 0,
            chip_action: None,
            chip_buttons: Vec::new(),
            chip_undo: None,
            chip_status: String::new(),
            chip_status_until: None,
            layout_size: [0.0; 2],
            bare_line: None,
            swkbd_gen: 0,
            bare_gen: 0,
            gear: None,
            help: None,
            help_page: 0,
            help_rows: 4,
            help_pages: 1,
            bag: 0,
            sort_name: false,
            scroll: 0.0,
            party_scroll: 0.0,
            party_max: 0.0,
            row_h: 16.0,
            fling: thor_logic::Fling::new(),
            fling_on: 0,
            ev_at: None,
            pack_note: None,
            menu_open: false,
            key_scroll: 0.0,
            key_max: 0.0,
            keys_overflow: false,
            gear_scroll: 0.0,
            gear_max: 0.0,
            status_scroll: 0.0,
            status_max: 0.0,
            bag_scroll: 0.0,
            bag_max: 0.0,
            bag_rail: false,
            menu_scroll: 0.0,
            menu_max: 0.0,
            filters: 0x0f,
            auto_scan: 0,
            auto_scan_tapped: false,
            scan_note: None,
            back_at: None,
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
            wiki_external: false,
            hand: false,
            focus: None,
            web_focus: false,
            write: false,
            handwriting: false,
            gm_tab: false,
            swipe: true,
            android_kb: false,
            ime_rect: [0.0; 4],
            ime_tell_to: None,
            ime_note: "",
            trail: Vec::new(),
            swipe_path: Vec::new(),
            trail_at: Vec::new(),
            swiping: false,
            under: None,
            swipe_ptr: 0,
            swipe_hold: Vec::new(),
            swipe_word: String::new(),
            swipe_alts: Vec::new(),
            swipe_q: [0.0; 2],
            swipe_p: [0.0; 2],
            swipe_a: [0.0; 2],
            swipe_key: 16.0,
            ink_pause: false,
            ink_state: 0,
            ink_wifi: true,
            ink_text: String::new(),
            live_from: 0,
            cands: Vec::new(),
            strokes: Vec::new(),
            live: Vec::new(),
            inking: false,
            pad_rect: [0.0; 4],
            recognize: false,
            ink_want: false,
            ink_drop: false,
            ink_hold: false,
            ink_wait: false,
            ink_note: "",
            chat_word: String::new(),
            companion_up: false,
            wiki_key: None,
            wiki_scroll: [0; 2],
            map_pan: [0.0; 2],
            party_n: 0,
            bag_n: 1,
            bag_ids: Vec::new(),
            hold: super::thor_focus::Hold::fresh(),
            prev_pad: Vec::new(),
            map_tex: String::new(),
            icons: Vec::new(),
            chat: super::thor_chat::Board::new(),
            camp: super::thor_page::CampView::new(),
            camp_lo: 1,
            camp_hi: 3,
            camp_band: false,
            camp_name: String::new(),
            gm_lines: Vec::new(),
            gm_names: Vec::new(),
            picked: String::new(),
            speed: 0,
            weather: 0,
            pending: None,
            ask: None,
            ask_text: String::new(),
            mob_zone: 0,
            mob_spawn: false,
            zone_for_mob: false,
            ask_from: super::thor_logic::GM_TAB,
            page_max: 0.0,
            server_menu: false,
            gm_menu_n: 0,
            gm_menu_scroll: 0.0,
            gm_menu_max: 0.0,
            gm_menu_cursor: usize::MAX,
            queued: Vec::new(),
            say_hold: None,
            refresh_wait: None,
            spot_slots: Vec::new(),
            camp_note_row: false,
            #[cfg(test)]
            reclaim_n: 0,
        }
    }

    pub fn stamp(&self) -> u64 {
        let mut h = self.tab as u64;
        h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(self.bag as u64);
        h ^= ((self.scroll * 64.0) as u32 as u64) << 30;
        h ^= (self.party_scroll as u32) as u64;
        h ^= (self.pack_note.is_some() as u64) << 29;
        h ^= (self.scan_note.is_some() as u64) << 31;
        h ^= self.gear.unwrap_or(99) as u64;
        h ^= (self.help.map(|h| h.0).unwrap_or(0) as u64) << 16;
        h ^= self.help_page as u64;
        h ^=
            (self.shift as u64) | ((self.caps as u64) << 1) | ((self.sym as u64) << 2) | ((self.sort_name as u64) << 3);
        h ^= self.search.len() as u64 ^ self.tell.as_ref().map(|s| s.len() as u64).unwrap_or(0) << 8;
        h ^= self.recent.len() as u64 ^ (self.pins.len() as u64) << 4 ^ (self.search_on as u64) << 12;
        h ^= (self.chip_action.is_some() as u64) << 26
            ^ (self.chip_undo.is_some() as u64) << 27
            ^ (self.chip_edited as u64) << 28
            ^ self.chip_status.len() as u64;
        h ^= (self.menu_open as u64) << 20;
        h ^= self.filters as u64 ^ (self.auto_scan as u64) << 32;
        h ^= (self.gear_scroll as u32) as u64 ^ ((self.bag_scroll as u32) as u64) << 8;
        h ^= (self.status_scroll as u32) as u64;
        h ^= (self.menu_scroll as u32) as u64 ^ (self.key_scroll as u32 as u64) << 8;
        h ^= (self.write as u64) << 21 ^ (self.web_focus as u64) << 22 ^ self.ink_state as u64;
        h ^= (self.ink_wifi as u64) << 24;
        h ^= (self.android_kb as u64) << 25;
        h ^= (self.ime_note.len() as u64) << 26 ^ (self.ime_tell_to.as_ref().map_or(0, |n| n.len() + 1) as u64) << 34;
        h ^= (self.handwriting as u64) << 23 ^ self.ink_note.len() as u64;
        h ^= (self.gm_tab as u64) << 33;
        h ^= self.ink_text.len() as u64
            ^ (self.cands.len() as u64) << 8
            ^ self.strokes.len() as u64
            ^ self.live.len() as u64;
        h ^= self.trail.len() as u64 ^ (self.swipe_alts.len() as u64) << 4 ^ (self.swiping as u64) << 8;
        h ^= (self.swipe_hold.len() as u64) << 12;
        if self.ink_state == 4 {
            let phase = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() / 200)
                .unwrap_or(0);
            h ^= phase as u64;
        }
        h ^= (self.map_pan[0] as i32 as u32 as u64) ^ ((self.map_pan[1] as i32 as u32 as u64) << 16);
        h ^= self.chat.bits();
        h ^= self.camp.spots.len() as u64 ^ (self.camp.status.len() as u64) << 8;
        h ^= self.gm_lines.len() as u64 ^ (self.gm_names.len() as u64) << 4 ^ self.picked.len() as u64;
        h ^= self.speed as u64 ^ (self.weather as u64) << 12;
        h ^= self.ask_text.len() as u64 ^ self.camp_name.len() as u64;
        h ^= self.camp_lo as u64 ^ (self.camp_hi as u64) << 8;
        h ^= (self.pending.is_some() as u64) ^ (self.ask.is_some() as u64) << 1;
        h ^= self.mob_zone as u64 ^ (self.zone_for_mob as u64) << 20 ^ (self.mob_spawn as u64) << 21;
        h ^= match self.ask {
            Some(super::thor_page::Ask::Zones) => 3,
            Some(super::thor_page::Ask::Mobs { spawn }) => 4 + u64::from(spawn),
            Some(super::thor_page::Ask::Names { bring }) => 6 + u64::from(bring),
            Some(_) => 1,
            None => 0,
        };
        for (i, s) in self.camp.spots.iter().enumerate().take(12) {
            let mut idh = 0u64;
            for b in s.id.bytes() {
                idh = idh.wrapping_mul(131).wrapping_add(b as u64);
            }
            h = h
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add((s.on as u64) ^ ((s.zone as u64) << 1) ^ i as u64 ^ idh);
            h ^= s.r.to_bits() as u64 ^ s.dist.to_bits() as u64;
        }
        if let Some(last) = self.gm_lines.last() {
            h ^= last.len() as u64;
        }
        if let Some(id) = self.focus {
            h ^= wid_bits(id);
        }
        // The caret blinks on the keyboard, and on Find. The map tab stays idle while nothing else changes.
        if self.tab == 4 || self.search_on || self.finding() {
            let phase = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() / 500)
                .unwrap_or(0);
            h ^= phase as u64;
        }
        h
    }

    /// Pulls pinned and recent commands out of config once, then folds in newly sent ones.
    pub fn absorb(&mut self, cmds: Vec<String>, cfg: &mut crate::config::Config) {
        if !self.loaded {
            let (pins, ready) = thor_logic::seed_pins(&cfg.thor_pins, cfg.thor_pins_ready, cfg.thor_quick_prior);
            let mut recent = thor_logic::load_recents(&cfg.thor_recent);
            // A command that is already pinned is not also a recent chip.
            recent.retain(|r| !pins.iter().any(|p| p == r));
            let dirty = pins != cfg.thor_pins || ready != cfg.thor_pins_ready || recent != cfg.thor_recent;
            self.pins = pins;
            self.recent = recent;
            self.loaded = true;
            if dirty {
                self.persist_quick(cfg, ready);
            }
        }
        let mut changed = false;
        // `note_command` stores newest first. Inserting that order at index 0 would leave the oldest on top.
        for c in cmds.into_iter().rev() {
            let Some(c) = thor_logic::command_chip(&c) else { continue };
            if self.pins.iter().any(|p| p == &c) {
                continue;
            }
            if self.recent.first().is_some_and(|r| r == &c) {
                continue;
            }
            self.recent.retain(|r| r != &c);
            self.recent.insert(0, c);
            self.recent.truncate(8);
            changed = true;
        }
        if changed {
            self.persist_quick(cfg, cfg.thor_pins_ready);
        }
    }

    #[cfg(test)]
    pub fn apply(
        &mut self,
        w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
        events: &[Touch],
        layout: [u32; 2],
        screen: [u32; 2],
        span: &mut f32,
    ) -> bool {
        self.apply_at(w, cfg, events, layout, screen, span, std::time::Instant::now())
    }

    /// `apply`, with each event's arrival time (same length as `events`; a missing stamp is the frame clock).
    /// Fling speed is measured over these, so a frame that carries several samples still reads their spacing.
    #[cfg(any(test, target_os = "android"))]
    pub fn apply_stamped(
        &mut self,
        w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
        events: &[Touch],
        stamps: &[Option<std::time::Instant>],
        layout: [u32; 2],
        screen: [u32; 2],
        span: &mut f32,
    ) -> bool {
        self.apply_inner(w, cfg, events, stamps, layout, screen, span, std::time::Instant::now())
    }

    /// The companion is animating a fling: pace it like a touch.
    #[cfg(any(test, target_os = "android"))]
    pub(super) fn flinging(&self) -> bool {
        self.fling.active()
    }

    /// `now` is the frame clock. A hold repeats from it; a batch of taps does not need time to pass.
    #[cfg(test)]
    fn apply_at(
        &mut self,
        w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
        events: &[Touch],
        layout: [u32; 2],
        screen: [u32; 2],
        span: &mut f32,
        now: std::time::Instant,
    ) -> bool {
        self.apply_inner(w, cfg, events, &[], layout, screen, span, now)
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_inner(
        &mut self,
        mut w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
        events: &[Touch],
        stamps: &[Option<std::time::Instant>],
        layout: [u32; 2],
        screen: [u32; 2],
        span: &mut f32,
        now: std::time::Instant,
    ) -> bool {
        // A chip Enter stays until a game frame has drained swkbd_out. A companion pass with no
        // game frame must not drop it: that Enter is still waiting in the queue.
        self.layout_size = [layout[0] as f32, layout[1] as f32];
        self.retire_bare();
        if self.chip_status_until.is_some_and(|t| now >= t) {
            self.chip_status.clear();
            self.chip_status_until = None;
        }
        self.expire_chip_undo(now);
        self.note_gm_tab(cfg.thor_gm_tab);
        self.note_server_menu(w.as_deref());
        self.note_swipe(cfg.thor_swipe);
        self.android_kb = cfg.thor_android_keyboard;
        if !self.auto_scan_tapped {
            self.auto_scan = super::thor_logic::auto_scan_setting(cfg.thor_auto_scan);
        }
        for (i, ev) in events.iter().enumerate() {
            self.ev_at = stamps.get(i).copied().flatten().filter(|t| *t <= now);
            match *ev {
                Touch::Down { id, pos, tool } => {
                    self.on_down(id, pos, tool, layout, screen, now, w.as_deref_mut(), span, cfg)
                }
                Touch::Move { id, pos } => self.on_move(id, pos, layout, screen, span, now),
                Touch::Up { id, pos } => self.on_up(id, pos, layout, screen, now, w.as_deref_mut(), span, cfg),
                Touch::Cancel => self.on_cancel(),
            }
        }
        self.ev_at = None;
        self.step_fling(now);
        if self.pack_note.is_some_and(|(_, t)| now >= t) {
            self.pack_note = None;
        }
        if self.scan_note.is_some_and(|t| now >= t) {
            self.scan_note = None;
        }
        self.drop_palms();
        // Age the trail on the frame clock, including a finger that has paused.
        if self.swiping {
            self.retain_trail(now);
        }
        self.persist_auto_scan(cfg);
        self.tick_hold(now, w.as_deref_mut(), cfg)
    }

    /// Writes a tapped Auto Wide Scan setting. Tests skip the file so they cannot replace the player's config.
    fn persist_auto_scan(&mut self, cfg: &mut crate::config::Config) {
        if !std::mem::take(&mut self.auto_scan_tapped) {
            return;
        }
        cfg.thor_auto_scan = self.auto_scan;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving the auto Wide Scan setting: {e:#}");
        }
    }

    /// A click is in progress. A pinch clears this, the same way a second moving finger used to.
    #[cfg(any(test, target_os = "android"))]
    pub(super) fn finger_down(&self) -> bool {
        self.down_at.is_some()
    }

    /// The pinch pair has started. One finger may still be anchored. Map zoom uses that pair.
    #[cfg(any(test, target_os = "android"))]
    pub(super) fn pinching(&self) -> bool {
        self.pinch.is_some()
    }

    /// The surface was dropped or the touch queue was cleared. A finger still down is not a hold.
    pub(super) fn cancel(&mut self) {
        self.on_cancel();
    }

    /// Companion density (`dpi / 160`). Slop and a fresh key layout both read it.
    pub(super) fn note_density(&mut self, density: f32) {
        if density.is_finite() && density >= 0.5 {
            self.density = density;
        }
    }

    fn slide_px(&self) -> f32 {
        let d = if self.density.is_finite() && self.density >= 0.5 { self.density } else { 1.0 };
        SLIDE_DP * d
    }

    fn stylus_held(&self) -> bool {
        self.contacts.values().any(|c| is_stylus(c.tool))
    }

    fn on_down(
        &mut self,
        id: i32,
        pos: [f32; 2],
        tool: u8,
        layout: [u32; 2],
        screen: [u32; 2],
        now: std::time::Instant,
        mut w: Option<&mut super::World>,
        span: &mut f32,
        cfg: &mut crate::config::Config,
    ) {
        self.swallowed.remove(&id);
        // Any touch stops a fling where it is.
        self.stop_fling();
        // A stylus is already drawing. A finger, or an unknown contact, is a palm.
        if !is_stylus(tool) && self.stylus_held() {
            self.swallowed.insert(id);
            return;
        }
        // The pen lands on a finger that was down. That finger does not own the stroke.
        if is_stylus(tool)
            && self.primary.is_some_and(|pid| self.contacts.get(&pid).is_some_and(|c| !is_stylus(c.tool)))
        {
            self.stylus_takes_over();
        }
        if self.contacts.contains_key(&id) {
            return;
        }
        self.contacts.insert(
            id,
            Contact { pos, origin: pos, tool, moved: false, pair_from: pos, pair_moved: false, dragged_at_pair: false },
        );
        // A chip stays a tap until it leaves the 8 dp slop. Its rollover follows the same slop (12 px at least):
        // travel inside it is still the chip's tap, so a second finger there rolls over (its key is typed, the
        // chip is not sent) instead of being dropped on a dense panel. Past it, the travel is a slide.
        let chip = self.held_chip().is_some();
        let chip_roll = self.chip_slop().max(CHIP_ROLL_PX);
        let primary_moved = self.primary.is_some_and(|pid| {
            self.contacts.get(&pid).is_some_and(|c| c.moved || (chip && dist2(c.pos, c.origin) > chip_roll))
        });
        // A leftover finger stays where it is. It is not the click. This down is, once nothing else owns it.
        // A primary left over from a pinch (down_at cleared) owns no click: this down takes over.
        if (self.primary.is_none() || self.down_at.is_none()) && self.pinch.is_none() {
            self.begin_primary(id, pos, tool, layout, screen, now, w.as_deref());
        } else if self.primary.is_some() && !primary_moved && self.pinch.is_none() && self.down_at.is_some() {
            // The first finger has not slid, and nothing is pinching: type it now.
            // The finger that just landed becomes the one a key follows.
            self.commit_rollover(now, w.as_deref_mut(), span, layout, screen, cfg);
            self.begin_primary(id, pos, tool, layout, screen, now, w.as_deref());
        }
        // The second finger down is the pinch partner, even before it slides. A later finger does not replace it.
        self.ensure_pinch_pair();
    }

    fn on_move(
        &mut self,
        id: i32,
        pos: [f32; 2],
        layout: [u32; 2],
        screen: [u32; 2],
        span: &mut f32,
        now: std::time::Instant,
    ) {
        if self.swallowed.contains(&id) {
            return;
        }
        let is_primary = self.primary == Some(id);
        let click = self.down_at.is_some();
        let slop = self.slide_px();
        // A chip stays a tap until it leaves the 8 dp chip slop. Drift is judged against that.
        let chip_slop = self.chip_slop();
        let (delta, moved, left_origin) = {
            let Some(c) = self.contacts.get_mut(&id) else { return };
            let delta = [pos[0] - c.pos[0], pos[1] - c.pos[1]];
            c.pos = pos;
            if dist2(pos, c.origin) > slop {
                c.moved = true;
            }
            if dist2(pos, c.pair_from) > slop {
                c.pair_moved = true;
            }
            (delta, c.moved, dist2(pos, c.origin) > chip_slop)
        };
        if is_primary && left_origin {
            self.chip_drift = true;
        }
        // Ink and the swipe trail see the sample. A pinch that starts on it is not also a drag.
        if is_primary && click && self.pinch.is_none() {
            let p = thor_logic::to_layout(pos, screen, layout);
            if self.inking {
                self.push_live(p);
            }
            if self.swiping {
                self.push_trail_point(p, now);
                self.under = self.hit(p);
            }
        }
        self.note_pinch(span);
        if is_primary && click && self.pinch.is_none() && moved {
            self.scroll_by(delta, layout, screen);
            self.track_fling(delta, layout, screen, now);
        }
    }

    fn on_up(
        &mut self,
        id: i32,
        pos: [f32; 2],
        layout: [u32; 2],
        screen: [u32; 2],
        now: std::time::Instant,
        w: Option<&mut super::World>,
        span: &mut f32,
        cfg: &mut crate::config::Config,
    ) {
        if self.swallowed.remove(&id) {
            return;
        }
        let slop = self.slide_px();
        // Keep the contact until the pinch has seen this lift. A spread with no Move is still a pinch.
        let prev = if let Some(c) = self.contacts.get_mut(&id) {
            let prev = c.pos;
            c.pos = pos;
            if dist2(pos, c.origin) > slop {
                c.moved = true;
            }
            if dist2(pos, c.pair_from) > slop {
                c.pair_moved = true;
            }
            Some(prev)
        } else {
            None
        };
        let Some(prev) = prev else {
            // A stroke left open with no contact (the finger was already gone) still closes.
            if self.inking && self.primary.is_none() {
                self.push_live(thor_logic::to_layout(pos, screen, layout));
                self.close_live_stroke();
                self.inking = false;
                self.press = None;
            }
            self.end_pinch_if_broken();
            return;
        };
        let was_primary = self.primary == Some(id);
        let click = self.down_at.is_some();
        self.note_pinch(span);
        let Some(contact) = self.contacts.remove(&id) else {
            self.end_pinch_if_broken();
            return;
        };
        let moved = contact.moved;
        // Only the finger that owns the chip. Another contact lifting must not cancel its hold.
        if was_primary && dist2(pos, contact.origin) > self.chip_slop() {
            self.chip_drift = true;
        }
        if was_primary && click && self.pinch.is_none() && moved {
            let delta = [pos[0] - prev[0], pos[1] - prev[1]];
            if delta[0].abs() > 0.01 || delta[1].abs() > 0.01 {
                self.scroll_by(delta, layout, screen);
            }
            self.track_fling(delta, layout, screen, now);
            if self.fling_on != 0 {
                let t = self.ev_at.unwrap_or(now);
                if !self.fling.release(t) {
                    self.fling_on = 0;
                }
            }
        }
        if was_primary {
            if click && self.pinch.is_none() {
                self.release_primary(pos, moved, now, w, span, layout, screen, cfg);
            }
            self.primary = None;
            self.down_at = None;
            self.long_armed = false;
            self.chip_drift = false;
            if click {
                self.back_at = None;
            }
        }
        self.end_pinch_if_broken();
    }

    fn on_cancel(&mut self) {
        self.stop_fling();
        if self.inking {
            self.close_live_stroke();
        }
        self.inking = false;
        self.clear_pointer();
    }

    /// The surface is dropped and rebuilt, and the finger is still down. Drop the partial stroke.
    pub(super) fn abandon(&mut self) {
        self.live.clear();
        self.inking = false;
        self.clear_pointer();
    }

    fn clear_pointer(&mut self) {
        self.press = None;
        self.swiping = false;
        self.clear_trail();
        self.contacts.clear();
        self.swallowed.clear();
        self.primary = None;
        self.pinch = None;
        self.pinch_ids = None;
        self.down_at = None;
        self.long_armed = false;
        self.long_sent = false;
        self.chip_edited = false;
        self.chip_drift = false;
        self.close_chip_menu();
        self.back_at = None;
    }

    /// The pen replaces every finger. The finger's stroke is dropped, not recognised.
    fn stylus_takes_over(&mut self) {
        self.live.clear();
        self.inking = false;
        self.press = None;
        self.swiping = false;
        self.clear_trail();
        self.primary = None;
        self.down_at = None;
        self.pinch = None;
        self.pinch_ids = None;
        self.long_armed = false;
        self.long_sent = false;
        self.chip_edited = false;
        self.chip_drift = false;
        self.close_chip_menu();
        let fingers: Vec<i32> = self.contacts.iter().filter(|(_, c)| !is_stylus(c.tool)).map(|(id, _)| *id).collect();
        for id in fingers {
            self.contacts.remove(&id);
            self.swallowed.insert(id);
        }
    }

    /// Any finger still tracked beside a stylus is a palm, including one that arrived first.
    fn drop_palms(&mut self) {
        if !self.stylus_held() {
            return;
        }
        let palms: Vec<i32> = self.contacts.iter().filter(|(_, c)| !is_stylus(c.tool)).map(|(id, _)| *id).collect();
        for id in palms {
            if self.primary == Some(id) {
                self.live.clear();
                self.inking = false;
                self.press = None;
                self.primary = None;
                self.down_at = None;
                self.swiping = false;
                self.clear_trail();
            }
            self.contacts.remove(&id);
            self.swallowed.insert(id);
        }
    }

    fn begin_primary(
        &mut self,
        id: i32,
        pos: [f32; 2],
        tool: u8,
        layout: [u32; 2],
        screen: [u32; 2],
        now: std::time::Instant,
        w: Option<&super::World>,
    ) {
        self.primary = Some(id);
        self.down_at = Some(now);
        self.long_armed = false;
        self.long_sent = false;
        // A new press starts its own drag: no leftover part-row from the last one.
        self.chat.reset_drag();
        self.chip_edited = false;
        self.chip_drift = false;
        self.chip_status.clear();
        self.chip_status_until = None;
        let p = thor_logic::to_layout(pos, screen, layout);
        // Inventory is here, so an item row is the slot and not an empty press.
        let resolved = self.resolve(p, screen, w);
        // After a tab or Write in this batch, the pad rectangle from the last paint is the old page.
        let on_pad = if self.hits_stale {
            resolved == Some(Kind::Pad)
        } else {
            self.handwriting && self.write && self.tab == 4 && in_rect(p, self.pad_rect)
        };
        let palm = on_pad && self.stylus_held() && !is_stylus(tool);
        if on_pad && !palm {
            self.press = Some(Kind::Pad);
            self.inking = true;
            self.live = vec![p];
        } else if palm {
            self.press = Some(Kind::Pad);
        } else {
            self.press = resolved;
            self.swipe_ptr = id;
            self.arm_swipe(p, now);
        }
        self.chip_cmd = match self.press {
            Some(kind @ (Kind::Recent(_) | Kind::Pin(_))) => {
                self.painted_cmd(kind).or_else(|| self.chip_text(Some(kind)))
            }
            _ => None,
        };
        // A press that is not one of the row's buttons dismisses it. Undo goes with it.
        if !self.press.is_some_and(is_chip_button) {
            self.close_chip_menu();
        }
    }

    /// The primary has not slid. Type its key, and leave the contact down so a later pinch can see it.
    fn commit_rollover(
        &mut self,
        now: std::time::Instant,
        w: Option<&mut super::World>,
        span: &mut f32,
        layout: [u32; 2],
        screen: [u32; 2],
        cfg: &mut crate::config::Config,
    ) {
        let key = self.press.is_some_and(keyboard_key);
        if self.inking {
            self.close_live_stroke();
            self.inking = false;
            self.press = None;
        } else if self.held_chip().is_some() {
            // A second finger is not this chip's lift. Sending here would run the command under a palm.
            self.swiping = false;
            self.clear_trail();
            self.press = None;
        } else if key {
            // Armed on the down, but the finger never slid, so this is the key and not a word.
            self.swiping = false;
            self.clear_trail();
            let pos = self.primary.and_then(|id| self.contacts.get(&id)).map(|c| c.pos).unwrap_or([0.0; 2]);
            self.type_unmoved(pos, now, w, span, layout, screen, cfg);
        } else {
            // Items, gear, the map, and the tab bar are not keys. A second finger used to cancel the click.
            self.swiping = false;
            self.clear_trail();
            self.press = None;
        }
        self.primary = None;
        self.down_at = None;
        self.long_armed = false;
        self.long_sent = false;
        self.chip_drift = false;
        // That click is finished. The finger now down can delete on its own lift.
        self.back_at = None;
    }

    fn release_primary(
        &mut self,
        pos: [f32; 2],
        moved: bool,
        now: std::time::Instant,
        mut w: Option<&mut super::World>,
        span: &mut f32,
        layout: [u32; 2],
        screen: [u32; 2],
        cfg: &mut crate::config::Config,
    ) {
        let p = thor_logic::to_layout(pos, screen, layout);
        if self.inking {
            self.push_live(p);
            self.close_live_stroke();
            self.inking = false;
            self.press = None;
            return;
        }
        if self.swiping {
            self.push_trail_point(p, now);
            if self.finish_swipe(true, moved, w.as_deref_mut()) {
                self.press = None;
                return;
            }
        }
        if !moved && !self.long_sent {
            self.type_unmoved(pos, now, w, span, layout, screen, cfg);
        } else {
            // A drag release is not a tap. The key must not stay highlighted.
            self.press = None;
        }
    }

    /// A tap, or a rollover. Back deletes once here; the hold-repeat path is the frame tick.
    /// A chip lift sends. The action row is a separate tap.
    fn type_unmoved(
        &mut self,
        pos: [f32; 2],
        now: std::time::Instant,
        mut w: Option<&mut super::World>,
        span: &mut f32,
        layout: [u32; 2],
        screen: [u32; 2],
        cfg: &mut crate::config::Config,
    ) {
        if let Some(kind) = self.press
            && is_chip_button(kind)
        {
            self.press = None;
            self.chip_menu_act(kind, w, cfg, now);
            return;
        }
        if self.long_sent {
            self.press = None;
            return;
        }
        let held_ms = self.down_at.map(|t| now.saturating_duration_since(t).as_millis() as u64).unwrap_or(0);
        if self.held_chip().is_some() {
            let scrolling = self.keys_overflow && self.chip_drift;
            match thor_logic::chip_gesture(held_ms, self.chip_drift, scrolling) {
                thor_logic::ChipGesture::Send => {
                    if let Some(cmd) = self.held_chip() {
                        self.use_chip(&cmd, true, w);
                    }
                }
                thor_logic::ChipGesture::Menu => {
                    // The lift crossed the hold with no frame in between. Open the row, do not send.
                    if self.chip_action.is_none() {
                        self.open_chip_menu();
                    }
                }
                thor_logic::ChipGesture::Ignore => {}
            }
            self.press = None;
            return;
        }
        if matches!(self.press, Some(Kind::Back)) {
            if self.back_at.is_none() {
                self.backspace(w.as_deref_mut());
                self.back_at = Some(now);
            }
            self.press = None;
            return;
        }
        let p = thor_logic::to_layout(pos, screen, layout);
        // The down already chose the control. A roll inside the slop must not switch to the key under the lift.
        let kind = self.press.take().or_else(|| self.resolve(p, screen, w.as_deref()));
        if let Some(kind) = kind {
            self.act(kind, w, span);
        }
    }

    fn close_live_stroke(&mut self) {
        if self.live.len() == 1 {
            let p = self.live[0];
            self.live.push([p[0] + 0.5, p[1]]);
        }
        if self.live.len() >= 2 {
            if self.strokes.len() >= 32 {
                self.strokes.remove(0);
            }
            self.strokes.push(std::mem::take(&mut self.live));
            self.arm_recognize();
        } else {
            self.live.clear();
        }
    }

    /// The second contact down stays the partner. A third finger does not take its place.
    fn ensure_pinch_pair(&mut self) {
        if self.pinch_ids.is_some() || self.contacts.len() < 2 {
            return;
        }
        let ids: Vec<i32> = self.contacts.keys().copied().collect();
        let first = self.primary.filter(|id| self.contacts.contains_key(id)).unwrap_or(ids[0]);
        let Some(second) = ids.into_iter().find(|id| *id != first) else { return };
        self.pinch_ids = Some((first, second));
        // Travel from before the partner landed is a drag, not the pinch.
        for id in [first, second] {
            if let Some(c) = self.contacts.get_mut(&id) {
                c.pair_from = c.pos;
                c.pair_moved = false;
                c.dragged_at_pair = c.moved;
            }
        }
    }

    /// The map picture is up. A menu, a help card, or a gear card covers it.
    fn map_pinch(&self) -> bool {
        self.tab == 0 && !self.menu_open && self.help.is_none() && self.gear.is_none()
    }

    /// On the map picture, a finger that was still when its partner landed can start the pinch by sliding.
    /// A drag that was already going stays a drag. A menu or a list waits until both fingers slide.
    /// The sample that starts the pair does not zoom, and that click stops dragging.
    fn note_pinch(&mut self, span: &mut f32) {
        if self.pinch_ids.is_some_and(|(a, b)| !self.contacts.contains_key(&a) || !self.contacts.contains_key(&b)) {
            self.pinch = None;
            self.pinch_ids = None;
        }
        self.ensure_pinch_pair();
        let Some((a, b)) = self.pinch_ids else { return };
        let map = self.map_pinch();
        let (pa, pb, slid) = {
            let (Some(ca), Some(cb)) = (self.contacts.get(&a), self.contacts.get(&b)) else { return };
            let fresh = |c: &Contact| c.pair_moved && !c.dragged_at_pair;
            // Both already dragging: the pair that remains after a lift starts again. One drag and a
            // resting finger stays a drag. A finger that was still starts the pinch by sliding.
            let slid = if map {
                fresh(ca) || fresh(cb) || (ca.dragged_at_pair && cb.dragged_at_pair)
            } else {
                ca.moved && cb.moved
            };
            (ca.pos, cb.pos, slid)
        };
        if !slid {
            return;
        }
        if self.pinch.is_none() {
            // The sample that starts the pair does not zoom. The next one does.
            self.pinch = Some(dist2(pa, pb).max(1.0));
            self.stop_for_pinch();
            return;
        }
        self.zoom_pair(pa, pb, span);
    }

    fn zoom_pair(&mut self, a: [f32; 2], b: [f32; 2], span: &mut f32) {
        let d = dist2(a, b).max(1.0);
        if let Some(prev) = self.pinch
            && self.tab == 0
        {
            let ratio = d / prev;
            // The reference moves only when a zoom is applied: small per-sample steps add up instead of
            // being thrown away, so a slow or one-finger-anchored pinch still zooms.
            if (ratio - 1.0).abs() > 0.02 {
                *span = super::thor::zoom_span(*span, ratio.log(1.25));
                self.pinch = Some(d);
            }
            return;
        }
        self.pinch = Some(d);
    }

    fn stop_for_pinch(&mut self) {
        if self.inking {
            self.close_live_stroke();
            self.inking = false;
        }
        self.swiping = false;
        self.clear_trail();
        self.press = None;
        self.down_at = None;
        self.long_armed = false;
        self.chip_drift = false;
    }

    fn end_pinch_if_broken(&mut self) {
        let pair_gone =
            self.pinch_ids.is_some_and(|(a, b)| !self.contacts.contains_key(&a) || !self.contacts.contains_key(&b));
        if self.contacts.len() < 2 || pair_gone {
            self.pinch = None;
            self.pinch_ids = None;
        }
    }

    /// Backspace repeats while the finger stays down. A long press is offered once, on the same clock.
    fn tick_hold(
        &mut self,
        now: std::time::Instant,
        w: Option<&mut super::World>,
        _cfg: &mut crate::config::Config,
    ) -> bool {
        let Some(start) = self.down_at else { return false };
        let Some(id) = self.primary else { return false };
        if self.pinch.is_some() || self.long_sent {
            return false;
        }
        // A key that has slid is not a held Backspace. A chip still inside its slop is not that slide:
        // on a dense panel the 12 px flag trips before 8 dp.
        let slid = self.contacts.get(&id).is_some_and(|c| c.moved);
        if slid && self.held_chip().is_none() {
            return false;
        }
        let held = now.saturating_duration_since(start);
        let held_ms = held.as_millis() as u64;
        // The hold changes nothing. At 500 ms a still finger opens the row; a moving one never does.
        if self.held_chip().is_some() {
            let scrolling = self.keys_overflow && self.chip_drift;
            if thor_logic::chip_gesture(held_ms, self.chip_drift, scrolling) == thor_logic::ChipGesture::Menu
                && !self.long_armed
            {
                self.open_chip_menu();
            }
            return false;
        }
        if !self.long_sent && matches!(self.press, Some(Kind::Back)) {
            let gap =
                self.back_at.is_none_or(|t| now.saturating_duration_since(t) >= std::time::Duration::from_millis(70));
            if held >= std::time::Duration::from_millis(380) && gap {
                self.backspace(w);
                self.back_at = Some(now);
            }
        }
        false
    }

    /// Pad edges, through the same actions a tap uses. True when B leaves the companion.
    pub fn apply_pad(
        &mut self,
        buttons: &[u8],
        axes: [f32; 6],
        entered: bool,
        dt: f32,
        mut w: Option<&mut super::World>,
        layout: &thor_logic::ScreenLayout,
        span: &mut f32,
    ) -> bool {
        self.hand = true;
        self.wiki_key = None;
        self.wiki_scroll = [0; 2];
        if entered {
            self.prev_pad = buttons.to_vec();
            self.hold = super::thor_focus::Hold::default();
            self.web_focus = false;
            self.focus = None;
            return false;
        }
        let dt_ms = (dt.max(0.0) * 1000.0).min(250.0) as u32;
        self.note_server_menu(w.as_deref());
        if self.server_menu {
            // The wiki page had the pad inside the WebView. The menu is what the arrows move now.
            self.web_focus = false;
        }
        let cmds = super::thor_focus::commands(
            buttons,
            &self.prev_pad,
            axes,
            &mut self.hold,
            self.tab,
            self.chat.tab,
            self.write,
            self.web_focus,
            dt_ms,
        );
        self.prev_pad = buttons.to_vec();
        if self.server_menu {
            for c in cmds {
                self.menu_pad(c, w.as_deref_mut(), dt);
            }
            return false;
        }
        let spots = self.spot_hits();
        let ws = super::thor_focus::widgets_at(layout, &self.focus_in(), &spots);
        let mut release = false;
        let mut stick = false;
        for c in cmds {
            match c {
                super::thor_focus::Cmd::Move(d) if self.tab == super::thor_logic::CHAT_TAB => {
                    self.chat_move(d, &ws);
                }
                super::thor_focus::Cmd::Move(d) => {
                    let i = self.focus.and_then(|id| ws.iter().position(|w| w.id == id)).unwrap_or(0);
                    if let Some(n) = super::thor_focus::step(&ws, i, d) {
                        self.focus = Some(ws[n].id);
                    }
                }
                super::thor_focus::Cmd::Activate => self.activate(w.as_deref_mut(), span, layout, &ws),
                super::thor_focus::Cmd::Back => release = self.pad_back(),
                super::thor_focus::Cmd::Tab(d) => self.shift_tab(d, w.as_deref_mut(), span),
                super::thor_focus::Cmd::Channel(d) if self.tab == super::thor_logic::CHAT_TAB => {
                    self.chat.cycle(d as i32);
                    self.focus = Some(super::thor_focus::Wid::ChatTab(self.chat.tab));
                }
                super::thor_focus::Cmd::Channel(_) => {}
                super::thor_focus::Cmd::Zoom(n) if self.tab == 0 => {
                    *span = super::thor::zoom_span(*span, n as f32);
                }
                super::thor_focus::Cmd::Zoom(n) if self.tab == super::thor_logic::CHAT_TAB => {
                    self.chat.page(n as i32);
                }
                super::thor_focus::Cmd::Zoom(_) => {}
                super::thor_focus::Cmd::Backspace => self.backspace(w.as_deref_mut()),
                super::thor_focus::Cmd::Space => self.type_user_char(w.as_deref_mut(), ' '),
                super::thor_focus::Cmd::Send => self.enter(w.as_deref_mut()),
                super::thor_focus::Cmd::Web(d) => {
                    self.wiki_key = Some(match d {
                        super::thor_focus::Dir::Up => 19,
                        super::thor_focus::Dir::Down => 20,
                        super::thor_focus::Dir::Left => 21,
                        super::thor_focus::Dir::Right => 22,
                    });
                }
                super::thor_focus::Cmd::WebOpen => self.wiki_key = Some(66),
                super::thor_focus::Cmd::Scroll(rx, ry) => {
                    if self.tab == super::thor_logic::CHAT_TAB {
                        stick = true;
                    }
                    self.pad_scroll(rx, ry, dt);
                }
            }
        }
        // A released stick sends no Scroll (`|ry|` under 0.2). The page timer still has to start over,
        // or the next flick waits out whatever the last hold left behind.
        if !stick {
            self.chat.page_ms = 0;
        }
        release
    }

    fn shift_tab(&mut self, d: i8, w: Option<&mut super::World>, span: &mut f32) {
        let n = super::thor_logic::step_frame(self.tab, d, self.gm_tab);
        self.act(Kind::Tab(n), w, span);
    }

    fn pad_back(&mut self) -> bool {
        if self.web_focus {
            self.web_focus = false;
            return false;
        }
        if self.help.is_some() || self.gear.is_some() {
            self.help = None;
            self.gear = None;
            return false;
        }
        if self.search_on {
            self.search_on = false;
            return false;
        }
        if self.write {
            self.write = false;
            return false;
        }
        if self.menu_open {
            self.menu_open = false;
            return false;
        }
        if self.tab == super::thor_logic::CHAT_TAB && self.chat.offer {
            self.chat.offer = false;
            return false;
        }
        if self.finding() {
            self.chat.find = false;
            return false;
        }
        true
    }

    fn chat_move(&mut self, d: super::thor_focus::Dir, ws: &[super::thor_focus::Widget]) {
        use super::thor_focus::{Dir, Wid};
        self.follow_chat_focus();
        let on_line = matches!(self.focus, None | Some(Wid::ChatLine(_)) | Some(Wid::List));
        let vertical = matches!(d, Dir::Up | Dir::Down);
        if vertical && on_line {
            let delta = if matches!(d, Dir::Up) { -1 } else { 1 };
            if self.chat.step_line(delta) {
                if let Some(c) = self.chat.cursor.and_then(|i| u16::try_from(i).ok()) {
                    self.focus = Some(Wid::ChatLine(c));
                }
                return;
            }
        }
        let i = self.focus.and_then(|id| ws.iter().position(|w| w.id == id)).unwrap_or(0);
        if let Some(n) = super::thor_focus::step(ws, i, d) {
            self.focus = Some(ws[n].id);
            if let Wid::ChatTab(t) = ws[n].id {
                self.chat.set_tab(t);
            } else if let Wid::ChatLine(i) = ws[n].id {
                let idx = i as usize;
                if self.chat.cursor != Some(idx) {
                    self.chat.offer = false;
                    // `step_line` already stops following a row that is not the newest. This
                    // path has to as well, or the next sync puts the cursor back on the tail.
                    if idx + 1 < self.chat.len() {
                        self.chat.follow.follow = false;
                    }
                }
                self.chat.cursor = Some(idx);
            }
        }
    }

    /// While the log is following, sync moves the cursor onto the newest row. The focus ring follows it.
    fn follow_chat_focus(&mut self) {
        if !matches!(self.focus, Some(super::thor_focus::Wid::ChatLine(_))) {
            return;
        }
        if let Some(c) = self.chat.cursor.and_then(|i| u16::try_from(i).ok()) {
            self.focus = Some(super::thor_focus::Wid::ChatLine(c));
        }
    }

    fn activate(
        &mut self,
        w: Option<&mut super::World>,
        span: &mut f32,
        layout: &thor_logic::ScreenLayout,
        ws: &[super::thor_focus::Widget],
    ) {
        let Some(id) = self.focus.or_else(|| ws.first().map(|w| w.id)) else { return };
        self.focus = Some(id);
        use super::thor_focus::Wid;
        match id {
            Wid::Web => self.web_focus = true,
            Wid::Item(row) => {
                let Some(world) = w else { return };
                let index = self.viewed_rows(world).get(row as usize).map(|slot| slot.index);
                if let Some(index) = index {
                    self.act(Kind::Item(self.bag, index), Some(world), span);
                }
            }
            Wid::Bag(i) => {
                if let Some(c) = self.bag_ids.get(i as usize).copied() {
                    self.act(Kind::Bag(c), w, span);
                }
            }
            Wid::Key(i) => {
                if let Some(k) = self.key_kind_at(layout, i) {
                    self.act(k, w, span);
                }
            }
            Wid::ChatLine(i) => self.act(Kind::ChatLine(i), w, span),
            Wid::ChatTab(t) => self.act(Kind::ChatTab(t), w, span),
            Wid::ChatReply => self.act(Kind::ChatReply, w, span),
            Wid::ChatJump => self.act(Kind::ChatJump, w, span),
            other => {
                if let Some(k) = kind_of(other, self.pins.len()) {
                    self.act(k, w, span);
                }
            }
        }
    }

    fn key_kind_at(&self, layout: &thor_logic::ScreenLayout, index: u16) -> Option<Kind> {
        let (mut area, mut search) = if self.finding() {
            (super::thor_chat::find_keys(layout.body, layout.target), true)
        } else if self.tab == 5 && self.search_on {
            let wiki = thor_logic::wiki_layout(layout, self.links.len(), true, false);
            (wiki.keys.unwrap_or(layout.body), true)
        } else if self.ink_on() {
            (thor_logic::key_mode_row(layout).2, false)
        } else {
            (layout.body, false)
        };
        if self.picker_open() {
            let split = thor_logic::picker_split(area, layout.target, layout.gap, self.show_zone_button());
            area = split.keys;
            search = true;
        }
        let chips = if search { 0 } else { self.pins.len() + self.recent.len() };
        let placed = thor_logic::keys_layout(layout, area, search, self.sym, chips);
        let (id, _) = placed.keys.get(index as usize)?;
        Some(key_kind(*id, self.shift || self.caps))
    }

    fn push_live(&mut self, p: [f32; 2]) {
        if self.live.last().is_none_or(|q| (q[0] - p[0]).abs() > 0.2 || (q[1] - p[1]).abs() > 0.2) {
            self.live.push(p);
        }
    }

    /// A finger drag. Lists, the keyboard, and the map all read it. The picture is drawn at
    /// `-map_pan`, so subtracting the delta makes the map follow the finger.
    fn scroll_by(&mut self, delta: [f32; 2], layout: [u32; 2], screen: [u32; 2]) {
        let dy = delta[1] * layout[1] as f32 / screen[1].max(1) as f32;
        let dx = delta[0] * layout[0] as f32 / screen[0].max(1) as f32;
        if self.server_menu {
            if matches!(self.press, Some(Kind::List | Kind::MenuPick(_))) {
                self.gm_menu_scroll = (self.gm_menu_scroll - dy).clamp(0.0, self.gm_menu_max);
            }
            return;
        }
        if self.help.is_none() {
            if self.tab == 2 && matches!(self.press, Some(Kind::List)) {
                self.party_scroll = (self.party_scroll - dy).clamp(0.0, self.party_max);
            } else if self.picker_open() && matches!(self.press, Some(Kind::List)) {
                self.scroll = (self.scroll - dy).clamp(0.0, self.page_max);
            } else if matches!(self.tab, super::thor_logic::GM_TAB | super::thor_logic::CAMPS_TAB)
                && matches!(self.press, None | Some(Kind::List))
            {
                // GM and Camps scroll in pixels. The item list below counts rows.
                self.scroll = (self.scroll - dy).clamp(0.0, self.page_max);
            } else if matches!(self.press, Some(Kind::List | Kind::Item(_, _)))
                && self.tab != super::thor_logic::CHAT_TAB
            {
                self.drag_items(dy);
            } else if self.tab == 0 && self.press.is_none() {
                self.map_pan[0] = (self.map_pan[0] - dx).clamp(-400.0, 400.0);
                self.map_pan[1] = (self.map_pan[1] - dy).clamp(-400.0, 400.0);
            }
        }
        match self.press {
            Some(
                Kind::Char(_)
                | Kind::Shift
                | Kind::Caps
                | Kind::Sym
                | Kind::Space
                | Kind::Back
                | Kind::Enter
                | Kind::Channel(_)
                | Kind::Recent(_)
                | Kind::Pin(_),
            ) if self.keys_overflow && !self.swiping => {
                self.key_scroll = (self.key_scroll - dy).clamp(0.0, self.key_max);
            }
            Some(Kind::Gear(_)) => self.gear_scroll = (self.gear_scroll - dy).clamp(0.0, self.gear_max),
            Some(Kind::Status) => self.status_scroll = (self.status_scroll - dy).clamp(0.0, self.status_max),
            Some(Kind::Bag(_)) if self.bag_rail => {
                self.bag_scroll = (self.bag_scroll - dy).clamp(0.0, self.bag_max);
            }
            Some(Kind::Bag(_)) => self.bag_scroll = (self.bag_scroll - dx).clamp(0.0, self.bag_max),
            Some(Kind::Tab(_)) if self.menu_open => {
                self.menu_scroll = (self.menu_scroll - dy).clamp(0.0, self.menu_max);
            }
            Some(Kind::ChatTab(_)) => self.chat.scroll_rail(dx, dy),
            Some(Kind::ChatLine(_) | Kind::List) if self.tab == super::thor_logic::CHAT_TAB => self.chat.drag(dy),
            _ => {}
        }
    }

    /// A finger drag of `dy` layout px on the item list, sub-row. False when an end stopped it.
    fn drag_items(&mut self, dy: f32) -> bool {
        let max = (self.list_len as f32 - self.list_rows).max(0.0);
        let want = self.scroll - dy / self.row_h.max(1.0);
        self.scroll = want.clamp(0.0, max);
        (self.scroll - want).abs() < 1e-4
    }

    /// What a drag of the current press would fling: 1 the item list, 2 the chat log, 0 nothing.
    fn fling_target(&self) -> u8 {
        if self.help.is_some() {
            return 0;
        }
        match self.press {
            Some(Kind::List | Kind::Item(_, _)) if self.tab == 3 => 1,
            Some(Kind::ChatLine(_) | Kind::List) if self.tab == super::thor_logic::CHAT_TAB => 2,
            _ => 0,
        }
    }

    /// One drag sample for the fling, in layout px, stamped with the event's arrival.
    fn track_fling(&mut self, delta: [f32; 2], layout: [u32; 2], screen: [u32; 2], now: std::time::Instant) {
        let on = self.fling_target();
        if on == 0 {
            self.stop_fling();
            return;
        }
        if self.fling_on != on {
            self.fling.stop();
        }
        self.fling_on = on;
        let dy = delta[1] * layout[1] as f32 / screen[1].max(1) as f32;
        self.fling.track(self.ev_at.unwrap_or(now), dy);
    }

    fn stop_fling(&mut self) {
        self.fling.stop();
        self.fling_on = 0;
    }

    /// One frame of momentum. It stops at either end of the list, on a tab change, or once slow.
    fn step_fling(&mut self, now: std::time::Instant) {
        if !self.fling.active() {
            return;
        }
        let dy = self.fling.step(now);
        let kept = match self.fling_on {
            1 if self.tab == 3 && self.help.is_none() => self.drag_items(dy),
            2 if self.tab == super::thor_logic::CHAT_TAB => {
                if self.chat.fling_blocked(dy) {
                    false
                } else {
                    self.chat.drag(dy);
                    true
                }
            }
            _ => false,
        };
        if !kept {
            self.stop_fling();
        }
    }

    fn pad_scroll(&mut self, rx: f32, ry: f32, dt: f32) {
        let dy = -ry * 180.0 * dt;
        let dx = rx * 180.0 * dt;
        match self.tab {
            0 => {
                self.map_pan[0] = (self.map_pan[0] + dx).clamp(-400.0, 400.0);
                self.map_pan[1] = (self.map_pan[1] + dy).clamp(-400.0, 400.0);
            }
            1 => match self.focus {
                Some(super::thor_focus::Wid::Status) => {
                    self.status_scroll = (self.status_scroll + dy).clamp(0.0, self.status_max);
                }
                _ => self.gear_scroll = (self.gear_scroll + dy).clamp(0.0, self.gear_max),
            },
            2 => self.party_scroll = (self.party_scroll + dy).clamp(0.0, self.party_max),
            3 => {
                if matches!(self.focus, Some(super::thor_focus::Wid::Bag(_))) && self.bag_rail {
                    self.bag_scroll = (self.bag_scroll + dy).clamp(0.0, self.bag_max);
                } else if matches!(self.focus, Some(super::thor_focus::Wid::Bag(_))) {
                    self.bag_scroll = (self.bag_scroll + dx).clamp(0.0, self.bag_max);
                } else {
                    let max = (self.list_len as f32 - self.list_rows).max(0.0);
                    self.scroll = (self.scroll + dy / self.row_h.max(1.0)).clamp(0.0, max);
                }
            }
            4 => self.key_scroll = (self.key_scroll + dy).clamp(0.0, self.key_max),
            5 if self.search_on => self.key_scroll = (self.key_scroll + dy).clamp(0.0, self.key_max),
            super::thor_logic::GM_TAB | super::thor_logic::CAMPS_TAB => {
                self.scroll = (self.scroll + dy).clamp(0.0, self.page_max)
            }
            5 => {
                let px = (rx * 360.0 * dt) as i32;
                let py = (-ry * 360.0 * dt) as i32;
                self.wiki_scroll = [px, py];
            }
            super::thor_logic::CHAT_TAB => self.chat_stick_page(ry, dt),
            _ => {}
        }
    }

    /// Right stick pages the log. Stick up (positive Y) moves toward older lines, then repeats.
    fn chat_stick_page(&mut self, ry: f32, dt: f32) {
        if ry.abs() < 0.45 {
            self.chat.page_ms = 0;
            return;
        }
        let dir = if ry > 0.0 { -1 } else { 1 };
        let dt_ms = (dt.max(0.0) * 1000.0).min(250.0) as u32;
        if self.chat.page_ms == 0 {
            self.chat.page(dir);
            self.chat.page_ms = 1;
            return;
        }
        self.chat.page_ms = self.chat.page_ms.saturating_add(dt_ms);
        if self.chat.page_ms >= 280 {
            self.chat.page(dir);
            self.chat.page_ms = 140;
        }
    }

    fn hit(&self, p: [f32; 2]) -> Option<Kind> {
        if let Some((_, k)) = self.chip_buttons.iter().rev().find(|(r, _)| in_rect(p, *r)) {
            return Some(*k);
        }
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3])
            .map(|(_, k)| *k)
    }

    /// Painted hits, or the layout this batch has already changed.
    fn resolve(&mut self, p: [f32; 2], screen: [u32; 2], w: Option<&super::World>) -> Option<Kind> {
        let layout = thor_logic::screen_layout(screen, self.density);
        if let Some(k) = self.menu_touch(p, &layout, w) {
            return Some(k);
        }
        if self.hits_stale { self.fresh_hit(p, screen, w) } else { self.hit(p) }
    }

    /// Keys and controls from the current tab, shift, and symbol layer. Not the last paint.
    fn fresh_hit(&mut self, p: [f32; 2], screen: [u32; 2], w: Option<&super::World>) -> Option<Kind> {
        let layout = thor_logic::screen_layout(screen, self.density);
        if self.tab == 4 && self.picker_open() {
            return self.picker_touch(p, &layout, w);
        }
        let mut page = self.focus_in();
        // Item rows are counted at paint. A tab in this batch has not painted, so read the inventory.
        if self.tab == 3
            && let Some(world) = w
        {
            // Painted bag ids and the row count stay paired. Before the first paint, both come from the inventory.
            if self.bag_ids.is_empty() {
                let bags = thor_logic::open_bags(&world.inv.sizes, world.inv.sizes2[4] != 0, world.mh_floors);
                page.bags = bags.len().max(1);
            }
            page.items = self.viewed_rows(world).len();
        }
        // The Camps page lays its spot rows out from the stable slots, as its paint does (`spot_hits`), so a spot
        // tap in the same batch as a tab change still lands.
        let spots = if self.tab == super::thor_logic::CAMPS_TAB { self.spot_hits() } else { Vec::new() };
        let ws = super::thor_focus::widgets_at(&layout, &page, &spots);
        let id = ws.iter().rev().find(|w| in_rect(p, w.rect)).map(|w| w.id)?;
        use super::thor_focus::Wid;
        match id {
            Wid::Key(i) => self.key_kind_at(&layout, i),
            Wid::Bag(i) => self.bag_kind(i, w),
            Wid::Item(row) => self.item_kind(row, w).or(Some(Kind::List)),
            other => kind_of(other, self.pins.len()),
        }
    }

    /// The same rows `item_list` draws, in the same order.
    fn viewed_rows(&self, world: &super::World) -> Vec<crate::inventory::Slot> {
        let mut rows = world.inv.viewed(self.bag);
        if self.bag == 0 {
            rows.retain(|s| s.index != 0);
        }
        if self.sort_name {
            rows.sort_by(|a, b| item_name(world, a.id).cmp(&item_name(world, b.id)));
        }
        rows
    }

    fn item_kind(&self, row: u16, w: Option<&super::World>) -> Option<Kind> {
        let world = w?;
        let index = self.viewed_rows(world).get(row as usize).map(|slot| slot.index)?;
        Some(Kind::Item(self.bag, index))
    }

    fn bag_kind(&self, i: u8, w: Option<&super::World>) -> Option<Kind> {
        if let Some(c) = self.bag_ids.get(i as usize).copied() {
            return Some(Kind::Bag(c));
        }
        let world = w?;
        let bags = thor_logic::open_bags(&world.inv.sizes, world.inv.sizes2[4] != 0, world.mh_floors);
        bags.get(i as usize).map(|b| Kind::Bag(b.container))
    }

    /// Letters follow the shift and caps that are on now, not the case painted last frame.
    fn cased(&self, ch: char) -> char {
        if !ch.is_ascii_alphabetic() {
            return ch;
        }
        if self.shift || self.caps { ch.to_ascii_uppercase() } else { ch.to_ascii_lowercase() }
    }

    /// Writes the pin row. Tests skip the file so a gesture check cannot replace the player's config.
    fn persist_quick(&self, cfg: &mut crate::config::Config, ready: bool) {
        cfg.thor_pins = self.pins.clone();
        cfg.thor_recent = self.recent.clone();
        cfg.thor_pins_ready = ready;
        if cfg!(test) {
            return;
        }
        if let Err(e) = cfg.save() {
            log::warn!("thor: saving quick commands: {e:#}");
        }
    }

    fn open_chip_menu(&mut self) {
        let Some(kind) = self.press else { return };
        let Some(cmd) = self.held_chip() else { return };
        let anchor = self.hits.iter().find(|(_, k)| *k == kind).map(|(r, _)| *r).unwrap_or([0.0, 0.0, 160.0, 36.0]);
        self.chip_action = Some(ChipAction { cmd, from_pin: matches!(kind, Kind::Pin(_)), anchor });
        self.long_armed = true;
        self.long_sent = true;
        self.layout_chip_buttons();
    }

    fn layout_chip_buttons(&mut self) {
        self.chip_buttons.clear();
        let Some(action) = &self.chip_action else { return };
        let undo = self.chip_undo.is_some();
        let kinds: Vec<Kind> = if undo {
            vec![Kind::ChipUndoPin, Kind::ChipDismiss]
        } else {
            vec![Kind::ChipEdit, Kind::ChipPinToggle, Kind::ChipDismiss]
        };
        let bounds = if self.layout_size[0] < 1.0 || self.layout_size[1] < 1.0 {
            [0.0, 0.0, 10_000.0, 10_000.0]
        } else {
            [0.0, 0.0, self.layout_size[0], self.layout_size[1]]
        };
        let rects = thor_logic::chip_action_rects(action.anchor, kinds.len(), bounds);
        self.chip_buttons = rects.into_iter().zip(kinds).collect();
    }

    fn close_chip_menu(&mut self) {
        self.chip_action = None;
        self.chip_buttons.clear();
        self.chip_undo = None;
    }

    fn expire_chip_undo(&mut self, now: std::time::Instant) {
        if self.chip_undo.as_ref().is_some_and(|u| now >= u.until) {
            self.close_chip_menu();
        }
    }

    fn chip_menu_act(
        &mut self,
        kind: Kind,
        w: Option<&mut super::World>,
        cfg: &mut crate::config::Config,
        now: std::time::Instant,
    ) {
        match kind {
            Kind::ChipEdit => {
                if let Some(cmd) = self.chip_action.as_ref().map(|a| a.cmd.clone()) {
                    self.chip_edited = true;
                    self.use_chip(&cmd, false, w);
                }
                self.close_chip_menu();
            }
            Kind::ChipPinToggle => {
                let Some(action) = self.chip_action.clone() else { return };
                if action.from_pin {
                    self.unpin_cmd(&action.cmd, cfg, now);
                } else {
                    self.pin_cmd(&action.cmd, cfg, now);
                    self.close_chip_menu();
                }
            }
            Kind::ChipUndoPin => {
                self.undo_chip_unpin(cfg);
            }
            Kind::ChipDismiss => self.close_chip_menu(),
            _ => {}
        }
    }

    fn pin_cmd(&mut self, cmd: &str, cfg: &mut crate::config::Config, now: std::time::Instant) {
        if !self.pins.iter().any(|p| p == cmd) && self.pins.len() >= 16 {
            self.chip_status = PIN_FULL.to_string();
            self.chip_status_until = Some(now + std::time::Duration::from_secs(4));
            return;
        }
        self.chip_status.clear();
        self.chip_status_until = None;
        if !self.pins.iter().any(|p| p == cmd) {
            self.pins.insert(0, cmd.to_string());
        }
        self.recent.retain(|r| r != cmd);
        self.chip_did = 3;
        self.persist_quick(cfg, true);
    }

    /// Removes the pin at once. Undo puts it back for [`thor_logic::CHIP_UNDO_MS`], including a default.
    fn unpin_cmd(&mut self, cmd: &str, cfg: &mut crate::config::Config, now: std::time::Instant) {
        let Some(index) = self.pins.iter().position(|p| p == cmd) else { return };
        self.pins.remove(index);
        self.chip_undo = Some(ChipUndo {
            cmd: cmd.to_string(),
            index,
            until: now + std::time::Duration::from_millis(thor_logic::CHIP_UNDO_MS),
        });
        self.chip_did = 3;
        self.persist_quick(cfg, true);
        self.layout_chip_buttons();
    }

    fn undo_chip_unpin(&mut self, cfg: &mut crate::config::Config) {
        let Some(undo) = self.chip_undo.take() else { return };
        let index = undo.index.min(self.pins.len());
        self.pins.insert(index, undo.cmd);
        self.pins.truncate(16);
        self.persist_quick(cfg, true);
        self.close_chip_menu();
    }

    fn retire_bare(&mut self) {
        // Only after a game frame has taken `swkbd_out`. A companion pass on its own leaves the token,
        // so the Enter still queued can match when that frame finally runs.
        if self.swkbd_gen != self.bare_gen {
            self.bare_line = None;
            self.bare_gen = self.swkbd_gen;
        }
    }

    /// A game frame appended `swkbd_out` into its input. The token stays until the next companion pass.
    pub(super) fn note_swkbd_drained(&mut self) {
        self.swkbd_gen = self.swkbd_gen.wrapping_add(1);
    }

    #[cfg(test)]
    pub(super) fn set_density(&mut self, density: f32) {
        self.density = if density.is_finite() && density >= 0.5 { density } else { 1.0 };
    }

    fn chip_slop(&self) -> f32 {
        thor_logic::chip_slop_px(self.density)
    }

    fn forget_bare(&mut self) {
        self.bare_line = None;
    }

    fn chip_text(&self, kind: Option<Kind>) -> Option<String> {
        match kind {
            Some(Kind::Recent(i)) => self.recent.get(i as usize).cloned(),
            Some(Kind::Pin(i)) => self.pins.get(i as usize).cloned(),
            _ => None,
        }
    }

    /// The command painted on this chip. Empty when the hit was built by a test, not by `draw`.
    fn painted_cmd(&self, kind: Kind) -> Option<String> {
        self.chip_paint.iter().rev().find(|(k, _)| *k == kind).map(|(_, s)| s.clone())
    }

    /// The command captured at finger-down. Send and the action row use this, not a fresh lookup.
    fn held_chip(&self) -> Option<String> {
        match self.press {
            Some(Kind::Recent(_)) | Some(Kind::Pin(_)) => self.chip_cmd.clone(),
            _ => None,
        }
    }

    /// A complete chip is sent (Enter). Anything that is not a short command is left in the line.
    fn use_chip(&mut self, cmd: &str, want_send: bool, mut w: Option<&mut super::World>) {
        if self.ask.is_some() {
            // A GM/Camps prompt owns the keys: a chip would go to the chat line behind it.
            return;
        }
        let send = want_send && thor_logic::command_chip(cmd).as_deref() == Some(cmd);
        self.chip_did = if send { 1 } else { 2 };
        self.discard_swipe();
        if send {
            // The token is the Enter queued with this tap. It stays until a game frame drains
            // `swkbd_out`, so a companion pass with no game frame cannot drop it early.
            // A pad confirm's Enter is already in this game frame, before the next companion pass.
            self.bare_line = Some(cmd.to_string());
            self.bare_gen = self.swkbd_gen;
        } else {
            self.forget_bare();
        }
        let Some(world) = w.as_deref_mut() else { return };
        self.drop_ink();
        self.tell = None;
        // The command replaces the line. An open auto-translate list would eat Enter, and keys
        // already queued would land on the command before it is sent.
        world.fep = None;
        world.swkbd_out.clear();
        world.chat_input = cmd.to_string();
        world.chat_caret = None;
        world.chat_anchor = None;
        world.typing = true;
        if send {
            // Enter on Android folds in a pending handwriting word. This line is the command alone.
            self.key(Some(world), egui::Key::Enter);
        }
    }

    /// True when this Enter is the chip tap's send, and the line is still that command.
    pub(super) fn bare_chip_send(&mut self, line: &str) -> bool {
        let matched = self.bare_line.as_deref() == Some(line);
        self.forget_bare();
        matched
    }

    /// A tab change: every page's transient state reset, the prompt kept. Opening Camps does not send a list.
    fn change_tab(&mut self, t: u8, w: Option<&mut super::World>) {
        if t == super::thor_logic::GM_TAB && !self.gm_tab {
            return;
        }
        self.hits_stale = true;
        if self.tab == 4 && t != 4 {
            self.keep_ask();
        }
        self.discard_swipe();
        self.close_chip_menu();
        self.tab = t;
        self.stop_fling();
        self.menu_open = false;
        self.help = None;
        self.gear = None;
        self.scroll = 0.0;
        self.party_scroll = 0.0;
        self.key_scroll = 0.0;
        self.gear_scroll = 0.0;
        self.status_scroll = 0.0;
        self.bag_scroll = 0.0;
        self.menu_scroll = 0.0;
        self.search_on = false;
        self.tell = None;
        self.chat.find = false;
        self.web_focus = false;
        self.map_pan = [0.0; 2];
        if t != 4 {
            self.write = false;
        }
        if t != 5 {
            self.wiki_url = None;
        }
        let _ = w;
    }

    fn act(&mut self, kind: Kind, mut w: Option<&mut super::World>, span: &mut f32) {
        // The row is only its own buttons. A key, a chip tap, or a pad confirm dismisses it.
        if !is_chip_button(kind) {
            self.close_chip_menu();
        }
        match kind {
            Kind::Menu => {
                self.hits_stale = true;
                self.menu_open = !self.menu_open;
            }
            Kind::Tab(t) => self.change_tab(t, w),
            Kind::Zoom(n) if self.tab == 0 => *span = super::thor::zoom_span(*span, n as f32),
            Kind::Gear(slot) => {
                self.hits_stale = true;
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
                self.hits_stale = true;
                self.help = None;
                self.gear = None;
            }
            Kind::Bag(c) => {
                self.hits_stale = true;
                self.bag = c;
                self.scroll = 0.0;
                self.stop_fling();
                self.help = None;
            }
            Kind::Sort => {
                self.hits_stale = true;
                self.sort_name = !self.sort_name;
            }
            Kind::Pack => {
                let Some(world) = w else { return };
                let gate = pack_gate(world, self.bag);
                if gate == thor_logic::SortGate::Ready {
                    // The client's own sort: it keeps LSB's 0x03A spacing (items::send_sort) and is never bypassed.
                    super::items::auto_sort_c(world, self.bag);
                    // Show the order the server will keep, not the by-name view.
                    self.sort_name = false;
                    self.hits_stale = true;
                    self.pack_note = None;
                } else {
                    let until = std::time::Instant::now() + std::time::Duration::from_millis(2_000);
                    self.pack_note = Some((gate.hint(), until));
                }
            }
            Kind::Item(c, i) => {
                self.hits_stale = true;
                self.help = Some((0, c, i, false));
                self.help_page = 0;
                self.gear = None;
            }
            Kind::Channel(c) => {
                self.hits_stale = true;
                if self.ask.is_some() {
                    self.ink_text.clear();
                    self.live_from = 0;
                    self.clear_pad();
                }
                self.ask = None;
                self.ask_text.clear();
                self.restore_chat_word();
                self.discard_swipe();
                self.channel = c;
                self.sym = false;
                if c == 5 {
                    self.tell = Some(String::new());
                    // Android keyboard: Tell asks for the name again.
                    self.ime_tell_to = None;
                    self.ime_note = "";
                } else {
                    // Also with no World yet: a tell name left asked for would swallow the next lines.
                    self.tell = None;
                    if let Some(world) = w {
                        let prefix = [" /say ", "/party ", "/linkshell ", "/linkshell2 ", "/shout "][c as usize];
                        super::chat_prefix(world, prefix.trim_start());
                        world.typing = true;
                    }
                }
            }
            Kind::Char(ch) => self.type_user_char(w, self.cased(ch)),
            Kind::Space => self.type_user_char(w, ' '),
            Kind::Back => self.backspace(w),
            Kind::Enter => self.enter(w),
            Kind::Shift => {
                self.hits_stale = true;
                self.shift = !self.shift;
                self.sym = false;
            }
            Kind::Caps => {
                self.hits_stale = true;
                self.caps = !self.caps;
            }
            Kind::Sym => {
                self.hits_stale = true;
                self.sym = !self.sym;
            }
            Kind::Recent(_) | Kind::Pin(_) => {
                if let Some(cmd) = self.chip_text(Some(kind)) {
                    // A tap sends. The pad's confirm is that tap. The action row is the touch hold.
                    self.use_chip(&cmd, true, w);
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
                self.hits_stale = true;
                self.discard_swipe();
            }
            Kind::Quest(i) => {
                if let Some(title) = self.links.get(i as usize).cloned() {
                    self.wiki_url = Some(thor_logic::wiki_url(&title));
                    self.search_on = false;
                    self.hits_stale = true;
                    self.discard_swipe();
                }
            }
            Kind::Search => {
                self.hits_stale = true;
                self.discard_swipe();
                if self.tab == super::thor_logic::CHAT_TAB {
                    self.chat.find = true;
                    self.tell = None;
                } else {
                    self.search_on = true;
                    self.tell = None;
                }
            }
            Kind::ChatTab(t) => {
                self.chat.set_tab(t);
                self.hits_stale = true;
            }
            Kind::ChatLine(i) => {
                self.chat_pick(i, w, span);
                self.hits_stale = true;
            }
            Kind::ChatReply => {
                if let Some(reply) = self.chat.selected().and_then(|r| r.reply.clone()) {
                    self.do_reply(w, span, reply);
                }
            }
            Kind::ChatJump => {
                self.chat.jump();
                self.hits_stale = true;
            }
            Kind::Filter(i) => self.filters ^= 1 << i,
            Kind::AutoScan => {
                let was_on = thor_logic::auto_scan_every(self.auto_scan).is_some();
                self.auto_scan = thor_logic::auto_scan_next(self.auto_scan);
                self.auto_scan_tapped = true;
                // Turning it on shows the warning; 15 s -> 20 s keeps it as it was; Off clears it.
                if self.auto_scan == 0 {
                    self.scan_note = None;
                } else if !was_on {
                    let ms = std::time::Duration::from_millis(thor_logic::AUTO_SCAN_WARNING_MS);
                    self.scan_note = Some(std::time::Instant::now() + ms);
                }
            }
            Kind::Mode(1) => {
                self.hits_stale = true;
                // No model probe and no download until Write is opened, and only while the beta is on.
                self.write = self.handwriting && self.ink_state != 1;
                if self.write && self.ink_state != 5 {
                    self.ink_want = true;
                }
            }
            Kind::Mode(0) => {
                self.hits_stale = true;
                self.write = false;
            }
            Kind::Undo => self.undo_stroke(),
            Kind::Clear => self.clear_ink(),
            Kind::Swipe(i) => self.replace_swipe(w, i),
            Kind::Gm(id) => self.press_gm(w, id),
            Kind::GmRow(i) => {
                let _ = self.choose_pick(w, i as usize);
            }
            Kind::GmFallback => self.picker_fallback(),
            Kind::GmZone => self.open_zone_for_mobs(),
            Kind::GmBack => self.picker_back(),
            Kind::MenuPick(i) => {
                if let Some(world) = w.as_deref_mut() {
                    let n = world.gmtell.open.as_ref().map(|p| p.options.len()).unwrap_or(0);
                    if (i as usize) < n {
                        super::gmtell::choose(world, Some(i as usize));
                    }
                }
            }
            Kind::MenuBack => {
                if let Some(world) = w.as_deref_mut() {
                    super::gmtell::choose(world, None);
                }
            }
            Kind::Camp(id) => {
                #[cfg(feature = "dev-tools")]
                self.press_camp(w, id);
                #[cfg(not(feature = "dev-tools"))]
                let _ = (id, &mut w);
            }
            Kind::Spot(i, action) => {
                #[cfg(feature = "dev-tools")]
                self.press_spot(w, i, action);
                #[cfg(not(feature = "dev-tools"))]
                let _ = (i, action, &mut w);
            }
            Kind::Pick(i) => self.pick_name(i),
            Kind::Cand(i) => {
                if let Some(t) = self.cands.get(i as usize).cloned() {
                    self.ink_text.truncate(self.live_from);
                    self.ink_text.push_str(&t);
                    self.ink_drop = true;
                    self.ink_wait = false;
                    match self.commit_ink(w, true) {
                        // A swipe flushed after the handwriting word keeps the chips it just set.
                        // `insert_pending` already dropped the offer that belonged to the old line.
                        InkCommit::Done => {}
                        // The line cannot take the word. Strokes stay, so it can be tried again.
                        InkCommit::Hold => self.ink_hold = true,
                        // Search, tell, no world, or the companion is off. The word stays, and the next
                        // stroke's recognition is appended to it. The chat line did not change.
                        InkCommit::Skip => {
                            self.live_from = self.ink_text.len();
                            self.clear_pad();
                        }
                    }
                }
            }
            Kind::ChipEdit | Kind::ChipPinToggle | Kind::ChipDismiss | Kind::ChipUndoPin => {}
            Kind::List | Kind::Zoom(_) | Kind::Status | Kind::Pad | Kind::Mode(_) => {}
        }
    }

    fn note_swipe(&mut self, on: bool) {
        if self.swipe == on {
            return;
        }
        self.swipe = on;
        if !on {
            self.swiping = false;
            self.clear_trail();
            self.swipe_alts.clear();
            self.swipe_word.clear();
            self.swipe_hold.clear();
        }
    }

    fn arm_swipe(&mut self, p: [f32; 2], now: std::time::Instant) {
        self.swiping = false;
        self.clear_trail();
        // A keyboard that scrolls keeps the drag for scrolling: no swipe there.
        if !self.swipe || self.sym || self.keys_overflow || (self.write && self.ink_on()) {
            return;
        }
        let Some(Kind::Char(ch)) = self.press else { return };
        if !ch.is_ascii_alphabetic() {
            return;
        }
        self.swiping = true;
        self.trail = vec![p];
        self.trail_at = vec![now];
        self.swipe_path = vec![p];
        self.under = self.press;
    }

    fn clear_swipe_offer(&mut self) {
        self.swipe_alts.clear();
        self.swipe_word.clear();
    }

    /// The game is sending the line and handwriting is not part of it. Chips and a swipe still
    /// waiting would otherwise show up on the next line.
    pub(super) fn drop_swipe_for_send(&mut self) {
        self.clear_swipe_offer();
        self.swipe_hold.clear();
    }

    /// Game Enter never reaches `commit_pending` when handwriting is off. Search and a tell name
    /// are not that send, so they keep the swipe the same way `commit_pending` does.
    pub(super) fn drop_swipe_for_game_enter(&mut self) {
        if self.tell.is_none() && !self.typing_search() {
            self.drop_swipe_for_send();
        }
    }

    /// The line context went away (another tab, a chip, search). A parked swipe must not land later.
    fn discard_swipe(&mut self) {
        self.clear_swipe_offer();
        self.swipe_hold.clear();
    }

    /// True when the drag was a swipe, so the key under the finger must not also type.
    fn finish_swipe(&mut self, up: bool, moved: bool, w: Option<&mut super::World>) -> bool {
        if !self.swiping || !up {
            return false;
        }
        self.swiping = false;
        self.under = None;
        // The drawn line is only the last 600 ms. The word is the whole stroke.
        let drawn = std::mem::take(&mut self.trail);
        self.trail_at.clear();
        let path = if self.swipe_path.len() >= 2 {
            std::mem::take(&mut self.swipe_path)
        } else {
            self.swipe_path.clear();
            drawn
        };
        let long = moved && path.len() >= 2 && path_len(&path) >= self.swipe_key.max(8.0) * 0.40;
        if !long {
            return false;
        }
        let mapped = super::swipe::from_layout(&path, self.swipe_q, self.swipe_p, self.swipe_a);
        let words = if mapped.is_empty() { Vec::new() } else { super::swipe::decode(&mapped) };
        if words.is_empty() {
            // A drag, not a tap. The finger left the first letter, so that letter is not typed.
            return true;
        }
        self.insert_swipe(w, words);
        true
    }

    fn insert_swipe(&mut self, mut w: Option<&mut super::World>, words: Vec<String>) {
        if self.ask.is_some() {
            self.discard_swipe();
            return;
        }
        if words.is_empty() {
            return;
        }
        // Recognition is still running. Keep the words and insert them once that word commits.
        if self.swipe_waits_for_ink() {
            self.swipe_hold.push(words);
            self.ink_note = self.hold_note();
            return;
        }
        // A key commits the pending word first, or waits. A swipe is the same kind of key.
        // A word that does not fit is the same wait: the decoded words stay until it commits.
        if !self.prepare_line_key(w.as_deref_mut()) {
            self.swipe_hold.push(words);
            return;
        }
        self.place_swipe(w, words);
    }

    /// Handwriting is on a chat line and the word cannot be committed yet.
    fn swipe_waits_for_ink(&self) -> bool {
        if !self.handwriting || self.typing_search() || self.finding() || self.tell.is_some() {
            return false;
        }
        matches!(self.decide(true), Decide::Hold)
    }

    fn flush_swipe_hold(&mut self, w: Option<&mut super::World>, own: bool) {
        if self.swipe_hold.is_empty() {
            return;
        }
        let queued = std::mem::take(&mut self.swipe_hold);
        // The handwriting word is already in the line. The game's Enter sends `chat_input` before this
        // frame's queue is read again, so each swipe has to be in the line now, not only queued behind it.
        match w {
            Some(world) => {
                let chat = !self.typing_search() && self.tell.is_none();
                for words in queued {
                    // Apply what is already ahead of a leftover Enter, then put this swipe in
                    // front of that Enter. Appending would land the word on the next line.
                    if chat {
                        self.flush_queued(world);
                    }
                    let already = world.swkbd_out.len();
                    self.place_swipe(Some(world), words);
                    if chat {
                        insert_ahead_of_enter(&mut world.swkbd_out, already);
                        self.flush_queued(world);
                    }
                }
                // Game Enter closed the line before this commit. Putting the swipe in must not open it again.
                if chat && !own {
                    world.typing = false;
                }
            }
            None => {
                for words in queued {
                    self.place_swipe(None, words);
                }
            }
        }
    }

    fn clear_trail(&mut self) {
        self.trail.clear();
        self.trail_at.clear();
        self.swipe_path.clear();
        self.under = None;
    }

    /// Drops points older than 600 ms. The point under the finger stays, and stays visible.
    fn retain_trail(&mut self, now: std::time::Instant) {
        const KEEP: std::time::Duration = std::time::Duration::from_millis(600);
        if self.trail_at.len() != self.trail.len() {
            self.trail_at = vec![now; self.trail.len()];
        }
        let mut i = 0;
        while i + 1 < self.trail.len() {
            if now.saturating_duration_since(self.trail_at[i]) > KEEP {
                self.trail.remove(i);
                self.trail_at.remove(i);
            } else {
                i += 1;
            }
        }
        // A resting finger adds no point. The one under it must not fade off the keys.
        if let Some(t) = self.trail_at.last_mut() {
            *t = now;
        }
        if self.trail.is_empty()
            && let Some(p) = self.swipe_path.last().copied()
        {
            self.trail.push(p);
            self.trail_at.push(now);
        }
    }

    fn push_trail_point(&mut self, p: [f32; 2], now: std::time::Instant) {
        self.retain_trail(now);
        // An empty drawn line compares as if there were no previous point, so a still finger puts the dot back.
        let last = if self.trail.is_empty() { None } else { self.trail.last().copied() };
        let far = last.is_none_or(|q| (q[0] - p[0]).abs() > 0.2 || (q[1] - p[1]).abs() > 0.2);
        if !far {
            return;
        }
        // Keep the start of the stroke. A very long swipe thins the middle, not the first point.
        if self.swipe_path.len() >= 1024 {
            self.swipe_path.remove(self.swipe_path.len() / 2);
        }
        self.swipe_path.push(p);
        self.trail.push(p);
        self.trail_at.push(now);
    }

    fn place_swipe(&mut self, w: Option<&mut super::World>, words: Vec<String>) {
        let Some(best) = words.first().cloned() else { return };
        let shown = self.case_word(&best);
        self.swipe_alts = words.into_iter().skip(1).take(3).map(|s| self.case_word(&s)).collect();
        if self.tell.is_some() {
            // The name is one token. "Bo" and a swipe of "bob" is "bob", never "Bobob" or "hibob".
            let name: String = shown.chars().take(20).collect();
            self.swipe_word = name.clone();
            if let Some(t) = self.tell.as_mut() {
                *t = name;
            }
        } else {
            let text = self.spaced_word(&shown, w.as_deref());
            self.swipe_word = text.clone();
            self.push_text(w, &text);
        }
        if self.shift {
            self.shift = false;
        }
    }

    fn replace_swipe(&mut self, mut w: Option<&mut super::World>, i: u8) {
        // A chip is a key. Search, tell, and handwriting off do not take the pending word.
        if self.typing_search() || self.finding() || self.tell.is_some() || !self.handwriting {
            self.apply_swipe_alt(w, i);
            return;
        }
        // Recognition still running, or the word does not fit: the chip is not applied.
        if self.line_key_waits(w.as_deref_mut()) {
            self.ink_note = self.hold_note();
            return;
        }
        // Swap while the swipe word is still the suffix. Committing first appends the handwriting
        // word, the line no longer ends with the swipe, and the alternate never lands.
        self.apply_swipe_alt(w.as_deref_mut(), i);
        match self.commit_ink(w, true) {
            InkCommit::Hold => self.ink_note = self.hold_note(),
            _ => self.ink_note = "",
        }
    }

    fn apply_swipe_alt(&mut self, w: Option<&mut super::World>, i: u8) {
        let Some(alt) = self.swipe_alts.get(i as usize).cloned() else { return };
        let old = self.swipe_word.clone();
        if old.is_empty() {
            return;
        }
        // Keep the spaces the swipe put around the word, or the new word glues to the text before it.
        let lead = if old.starts_with(' ') { " " } else { "" };
        let trail = if old.ends_with(' ') { " " } else { "" };
        let replacement = format!("{lead}{alt}{trail}");
        if !self.swap_swipe_text(w, &old, &replacement) {
            return;
        }
        self.swipe_word = replacement;
        if let Some(slot) = self.swipe_alts.get_mut(i as usize) {
            *slot = old.trim().to_string();
        }
    }

    fn swap_swipe_text(&mut self, w: Option<&mut super::World>, old: &str, replacement: &str) -> bool {
        if self.typing_search() {
            if let Some(head) = self.search.strip_suffix(old) {
                self.search = format!("{head}{replacement}");
                return true;
            }
            return false;
        }
        if self.finding() {
            if let Some(head) = self.chat.query.strip_suffix(old) {
                self.chat.query = format!("{head}{replacement}");
                return true;
            }
            return false;
        }
        if let Some(t) = self.tell.as_mut()
            && let Some(head) = t.strip_suffix(old)
        {
            *t = format!("{head}{replacement}");
            return true;
        }
        let Some(world) = w else { return false };
        if let Some(head) = world.chat_input.strip_suffix(old) {
            world.chat_input = format!("{head}{replacement}");
            world.typing = true;
            return true;
        }
        if let Some(egui::Event::Text(t)) =
            world.swkbd_out.iter_mut().rev().find(|ev| matches!(ev, egui::Event::Text(_)))
            && t == old
        {
            *t = replacement.to_string();
            return true;
        }
        false
    }

    fn case_word(&self, word: &str) -> String {
        if self.caps {
            word.to_ascii_uppercase()
        } else if self.shift {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        } else {
            word.to_string()
        }
    }

    fn spaced_word(&self, word: &str, w: Option<&super::World>) -> String {
        // A tell name is one token. A trailing space would count against the 20-character cap
        // and would be sent as a second space before the message.
        if self.tell.is_some() {
            return word.to_string();
        }
        let ends = if self.typing_search() {
            self.search.ends_with(' ')
        } else if let Some(t) = self.tell.as_deref() {
            t.ends_with(' ')
        } else {
            w.map(|world| preview_body(&world.chat_input).ends_with(' ')).unwrap_or(false)
        };
        // Every swipe ends with a space, so the next one does not glue on. A line that already has
        // text and no space gets one in front as well (`hi` then a swipe is `hi cure `).
        let nonempty = if self.typing_search() {
            !self.search.is_empty()
        } else if let Some(t) = self.tell.as_deref() {
            !t.is_empty()
        } else {
            w.is_some_and(|world| !preview_body(&world.chat_input).is_empty())
        };
        let lead = if nonempty && !ends { " " } else { "" };
        format!("{lead}{word} ")
    }

    fn push_text(&mut self, w: Option<&mut super::World>, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.typing_search() {
            for ch in text.chars() {
                if self.search.chars().count() >= 48 {
                    break;
                }
                self.search.push(ch);
            }
            return;
        }
        if self.finding() {
            for ch in text.chars() {
                if self.chat.query.chars().count() >= 48 {
                    break;
                }
                self.chat.query.push(ch);
            }
            return;
        }
        if self.tell.is_some() {
            if let Some(t) = self.tell.as_mut() {
                for ch in text.chars() {
                    if t.chars().count() >= 20 {
                        break;
                    }
                    t.push(ch);
                }
            }
            return;
        }
        let Some(world) = w else { return };
        world.typing = true;
        world.swkbd_out.push(egui::Event::Text(text.to_string()));
    }

    fn note_swipe_anchors(&mut self, placed: &thor_logic::KeysLayout) {
        // `keys` are unscrolled. The trail is where the keys are drawn, shifted up by the scroll.
        let scroll = self.key_scroll.clamp(0.0, placed.max_scroll);
        let center = |ch: char| {
            placed
                .keys
                .iter()
                .find(|(id, _)| *id == thor_logic::KeyId::Char(ch))
                .map(|(_, r)| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5 - scroll])
        };
        if let (Some(q), Some(p), Some(a)) = (center('q'), center('p'), center('a')) {
            self.swipe_q = q;
            self.swipe_p = p;
            self.swipe_a = a;
        }
        if placed.key > 1.0 {
            self.swipe_key = placed.key;
        }
    }

    fn typing_search(&self) -> bool {
        self.tab == 5 && self.search_on
    }

    fn finding(&self) -> bool {
        self.tab == super::thor_logic::CHAT_TAB && self.chat.find
    }

    fn chat_pick(&mut self, i: u16, w: Option<&mut super::World>, span: &mut f32) {
        let idx = i as usize;
        let reply = self.chat.row(idx).and_then(|r| r.reply.clone());
        if self.chat.cursor == Some(idx) && self.chat.offer {
            if let Some(reply) = reply {
                self.do_reply(w, span, reply);
            }
            return;
        }
        self.chat.cursor = Some(idx);
        // Leave follow alone. The picked row stays the reply target through `sync`, and the
        // log keeps tracking the bottom until that row would leave the window.
        self.chat.offer = reply.is_some();
        self.focus = Some(super::thor_focus::Wid::ChatLine(i));
    }

    /// `/tell Name` plus the line being typed. Text left in the box after the line was closed is not part of it.
    fn tell_line(name: &str, typing: bool, input: &str) -> String {
        let body = if typing { super::strip_channel(input) } else { "" };
        if body.is_empty() { format!("/tell {name} ") } else { format!("/tell {name} {body}") }
    }

    fn do_reply(&mut self, mut w: Option<&mut super::World>, span: &mut f32, reply: super::thor_chat::Reply) {
        self.chat.offer = false;
        self.chat.find = false;
        self.act(Kind::Tab(4), w.as_deref_mut(), span);
        self.channel = super::thor_chat::keyboard_channel(&reply);
        self.sym = false;
        match reply {
            super::thor_chat::Reply::Tell(name) if name.is_empty() => {
                self.tell = Some(String::new());
                // Android keyboard: Tell asks for the name, as the Tell button does.
                self.ime_tell_to = None;
                self.ime_note = "";
            }
            super::thor_chat::Reply::Tell(name) => {
                self.tell = None;
                // Android keyboard: lines go to this sender, not a name kept from an earlier Tell.
                self.ime_tell_to = thor_logic::tell_name_ok(&name).then(|| name.clone());
                self.ime_note = "";
                if let Some(world) = w.as_deref_mut() {
                    world.chat_input = Self::tell_line(&name, world.typing, &world.chat_input);
                    world.chat_caret = None;
                    world.chat_anchor = None;
                    world.typing = true;
                }
            }
            other => {
                self.tell = None;
                if let Some(world) = w.as_deref_mut() {
                    super::chat_prefix(world, &super::thor_chat::keyboard_prefix(&other));
                }
            }
        }
    }

    /// A key or a space. The pending word goes into the line first. A word that is not ready is left,
    /// and this key is not applied.
    fn type_user_char(&mut self, mut w: Option<&mut super::World>, ch: char) {
        if self.ask.is_some() {
            self.push_ask(ch);
            // One-shot Shift. Leaving it down would capitalise the rest of the name.
            self.shift = false;
            return;
        }
        if !self.prepare_line_key(w.as_deref_mut()) {
            return;
        }
        self.type_char(w, ch);
    }

    fn type_char(&mut self, w: Option<&mut super::World>, ch: char) {
        // An edit is not the chip's Enter, even when the text is still that command.
        self.forget_bare();
        self.clear_swipe_offer();
        if self.ask.is_some() {
            self.push_ask(ch);
            return;
        }
        if self.typing_search() {
            if self.search.chars().count() < 48 {
                self.search.push(ch);
                self.shift = false;
            }
            return;
        }
        if self.finding() {
            if self.chat.query.chars().count() < 48 {
                self.chat.query.push(ch);
            }
            // Same as search and tell: Shift is for one letter.
            self.shift = false;
            return;
        }
        if self.tell.is_some() {
            let room = self.tell.as_ref().is_some_and(|t| t.chars().count() < 20);
            if room && let Some(t) = self.tell.as_mut() {
                t.push(ch);
            }
            if room {
                self.shift = false;
            }
            return;
        }
        let Some(world) = w else { return };
        world.typing = true;
        world.swkbd_out.push(egui::Event::Text(ch.to_string()));
        self.shift = false;
    }

    fn backspace(&mut self, mut w: Option<&mut super::World>) {
        self.forget_bare();
        if self.ask.is_some() {
            self.ask_text.pop();
            self.clear_swipe_offer();
            return;
        }
        if self.typing_search() {
            self.search.pop();
            self.clear_swipe_offer();
            return;
        }
        if self.finding() {
            self.chat.query.pop();
            self.clear_swipe_offer();
            return;
        }
        if self.tell.is_some() {
            if let Some(t) = self.tell.as_mut() {
                t.pop();
            }
            self.clear_swipe_offer();
            return;
        }
        if !self.prepare_line_key(w.as_deref_mut()) {
            return;
        }
        self.clear_swipe_offer();
        self.key(w, egui::Key::Backspace);
    }

    /// True when `prepare_line_key` would hold: the word is still being recognised, or it does not fit.
    /// This does not commit. A chip uses it so the swipe word can be rewritten before the insert.
    fn line_key_waits(&self, w: Option<&mut super::World>) -> bool {
        if self.typing_search() || self.finding() || self.tell.is_some() || !self.handwriting {
            return false;
        }
        let Some(world) = w else { return false };
        match self.decide(true) {
            Decide::Hold => true,
            Decide::Insert => {
                let text = filter_ink(&self.ink_text, world.fep.is_some(), world.space_open);
                !text.is_empty() && !line_fits(world, &text)
            }
            _ => false,
        }
    }

    /// Commits a pending word before a key, space or backspace. False: the key is not applied.
    fn prepare_line_key(&mut self, w: Option<&mut super::World>) -> bool {
        if self.typing_search() || self.finding() || self.tell.is_some() || !self.handwriting {
            return true;
        }
        match self.commit_ink(w, true) {
            InkCommit::Hold => {
                self.ink_note = self.hold_note();
                false
            }
            _ => {
                self.ink_note = "";
                true
            }
        }
    }

    fn hold_note(&self) -> &'static str {
        if !self.dispatch_ready() && (self.inking || !self.strokes.is_empty()) && !self.ink_wait {
            "Model not ready."
        } else if self.ink_wait || self.inking {
            "Wait for the word."
        } else {
            "That word does not fit."
        }
    }

    fn download_note(&self) -> &'static str {
        match self.ink_state {
            3 if self.ink_wifi => "Waiting for Wi-Fi to download handwriting.",
            3 => "Waiting for a network to download handwriting.",
            4 => "Downloading handwriting model…",
            0 | 2 => "Handwriting model downloads on first use.",
            _ => "",
        }
    }

    /// Puts the pending word into the chat line. `own` is a companion commit (a candidate, a key, Enter on
    /// the pad): that opens the line. The game's Enter passes false and does not change `typing`.
    fn commit_ink(&mut self, mut w: Option<&mut super::World>, own: bool) -> InkCommit {
        // A Goto / Bring / id / camp-name prompt is open. The word belongs in that field.
        // A stroke still being recognised stays on the pad: dropping it here would also let the
        // game's Enter send the chat line while the word is still in flight.
        if self.ask.is_some() {
            if self.ask_ink_pending() {
                return InkCommit::Hold;
            }
            self.take_ink_for_ask();
            return InkCommit::Skip;
        }
        let has_world = w.is_some();
        let inserted = match w.as_deref_mut() {
            Some(world) if matches!(self.decide(true), Decide::Insert) => self.insert_pending(world, own),
            _ => false,
        };
        let result = self.finish_commit(has_world, inserted);
        // The handwriting word is in the line (or there was nothing to add). The parked swipe follows it.
        if result == InkCommit::Done {
            self.flush_swipe_hold(w, own);
        }
        result
    }

    /// Nothing to add, recognition still running, not chat-write, or the word is ready to insert.
    fn decide(&self, has_world: bool) -> Decide {
        // The beta is off: ink is not part of the line, and it does not hold Enter.
        if !self.handwriting {
            return Decide::Done;
        }
        // Search, tell, no world, and a companion that is off never take the word. Recognition
        // still running is not a reason to hold the send in those states: the word is not part of the line.
        if !has_world || !self.companion_up || self.typing_search() || self.finding() || self.tell.is_some() {
            return if self.ink_text.is_empty() && !self.ink_wait && !self.inking && self.strokes.is_empty() {
                Decide::Done
            } else {
                Decide::Skip
            };
        }
        // Strokes drawn before the model can take them stay on this line. They are not recognised
        // into whatever the player types next.
        if !self.dispatch_ready() && (self.inking || !self.strokes.is_empty()) && !self.ink_wait {
            return Decide::Hold;
        }
        if self.ink_wait || self.inking {
            return Decide::Hold;
        }
        if self.ink_text.is_empty() {
            return Decide::Done;
        }
        Decide::Insert
    }

    /// `fits` is `fep::insert`'s result for the whole word. A false result clears nothing.
    fn finish_commit(&mut self, has_world: bool, fits: bool) -> InkCommit {
        match self.decide(has_world) {
            Decide::Done => InkCommit::Done,
            Decide::Hold => InkCommit::Hold,
            Decide::Skip => InkCommit::Skip,
            Decide::Insert if fits => {
                self.accept_clear();
                InkCommit::Done
            }
            Decide::Insert => InkCommit::Hold,
        }
    }

    /// The chat line's text path: drop a leading space just after the line opens, and spaces while the
    /// candidate list is open. Characters already in `swkbd_out` are applied first. The word then goes
    /// through that same queue and is applied before this returns, so Enter still sees it, and it cannot
    /// land ahead of a character that was already waiting. `own` opens the line. The game's Enter does not.
    fn insert_pending(&mut self, world: &mut super::World, own: bool) -> bool {
        // The chat line's own queue only. A companion commit while the line is closed leaves a window
        // field's characters queued. The game's Enter just cleared `typing`; flush then, unless some
        // other field is open and those characters belong to it.
        let flush = world.typing || (!own && !super::text_field_open(world));
        if flush {
            self.flush_queued(world);
        }
        let text = filter_ink(&self.ink_text, world.fep.is_some(), world.space_open);
        if text.is_empty() {
            world.space_open = false;
            return true;
        }
        if !line_fits(world, &text) {
            return false;
        }
        // The word is about to join the line, so chips for the previous suffix no longer match.
        self.clear_swipe_offer();
        // `text` is already filtered, including one leading space. The apply below must not strip another.
        world.space_open = false;
        if flush {
            // The word goes through the same queue, ahead of a leftover Enter, and is applied before return
            // so this Enter still sees it.
            let rest = std::mem::take(&mut world.swkbd_out);
            world.swkbd_out.push(egui::Event::Text(text));
            world.swkbd_out.extend(rest);
            self.flush_queued(world);
        } else {
            self.apply_queued_text(world, &text);
        }
        if own {
            world.typing = true;
        }
        true
    }

    /// Typed characters and backspaces waiting in `swkbd_out`, through the same filter as the chat line.
    /// Anything else (Enter) stays queued, after the text this applies.
    fn flush_queued(&mut self, world: &mut super::World) {
        let queued = std::mem::take(&mut world.swkbd_out);
        let (before, after) = split_before_enter(queued);
        let mut kept = Vec::new();
        for ev in before {
            match ev {
                egui::Event::Text(t) | egui::Event::Paste(t) => self.apply_queued_text(world, &t),
                egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => self.erase_queued(world, true),
                egui::Event::Key { key: egui::Key::Delete, pressed: true, .. } => self.erase_queued(world, false),
                egui::Event::Key { key: egui::Key::Backspace | egui::Key::Delete, pressed: false, .. } => {}
                other => kept.push(other),
            }
        }
        kept.extend(after);
        world.swkbd_out = kept;
    }

    /// Backspace and Delete. The open auto-translate list takes them; they do not delete a chat character then.
    fn erase_queued(&mut self, world: &mut super::World, back: bool) {
        let key = if back { egui::Key::Backspace } else { egui::Key::Delete };
        if world.fep.is_some() && super::fep::key(world, key, false) {
            return;
        }
        world.line_hist.edited();
        super::fep::erase(world, back);
    }

    fn apply_queued_text(&mut self, world: &mut super::World, raw: &str) {
        let t = filter_ink(raw, world.fep.is_some(), std::mem::take(&mut world.space_open));
        if t.is_empty() {
            return;
        }
        if super::fep::insert(world, &t) {
            world.line_hist.edited();
        }
    }

    fn accept_clear(&mut self) {
        self.ink_text.clear();
        self.live_from = 0;
        self.ink_wait = false;
        self.clear_pad();
    }

    fn clear_pad(&mut self) {
        self.strokes.clear();
        self.live.clear();
        self.inking = false;
        self.cands.clear();
        self.ink_drop = true;
        self.ink_hold = true;
    }

    fn drop_ink(&mut self) {
        let _ = self.take_pending_ink();
    }

    /// Drops the pending word on purpose (a chip replaces the line). A recognition still running is cancelled.
    pub(super) fn take_pending_ink(&mut self) -> String {
        // A swipe waiting on this word goes with it. Left queued, the next commit flushes it
        // into a later line. This includes the early return below, when the pad is already empty.
        self.swipe_hold.clear();
        let text = std::mem::take(&mut self.ink_text);
        self.live_from = 0;
        self.ink_wait = false;
        if text.is_empty() && self.strokes.is_empty() && self.cands.is_empty() && self.live.is_empty() && !self.inking {
            return text;
        }
        self.clear_pad();
        text
    }

    /// The game's Enter. False keeps the line open: the word does not fit, or recognition is still running.
    /// Search, tell, no world, and a companion that is off leave the word and still let the typed line send.
    pub(super) fn commit_pending(&mut self, w: Option<&mut super::World>) -> bool {
        match self.commit_ink(w, false) {
            InkCommit::Hold => {
                self.ink_note = self.hold_note();
                false
            }
            InkCommit::Done | InkCommit::Skip => {
                self.ink_note = "";
                // The game's Enter is about to send the line and clear it. Chips for that line go with it.
                // A swipe that was still waiting (Skip) must not land on the next line.
                // A tell name is not this send. Search is not the chat line either.
                if self.tell.is_none() && !self.typing_search() {
                    self.clear_swipe_offer();
                    self.swipe_hold.clear();
                }
                true
            }
        }
    }

    pub(super) fn note_screen(&mut self, up: bool) {
        self.companion_up = up;
    }

    fn undo_stroke(&mut self) {
        self.live.clear();
        self.inking = false;
        self.strokes.pop();
        if self.strokes.is_empty() {
            self.ink_text.truncate(self.live_from);
            self.cands.clear();
            self.ink_drop = true;
            self.ink_hold = true;
            self.ink_wait = false;
            self.recognize = false;
        } else {
            // A new recognition, same as a new stroke: a held candidate must not swallow this result.
            self.arm_recognize();
        }
    }

    fn clear_ink(&mut self) {
        self.strokes.clear();
        self.live.clear();
        self.inking = false;
        self.ink_text.clear();
        self.live_from = 0;
        self.cands.clear();
        self.ink_drop = true;
        self.ink_hold = true;
        self.ink_wait = false;
    }

    fn enter(&mut self, mut w: Option<&mut super::World>) {
        if self.ask.is_some_and(super::thor_page::picker_ask) {
            if self.ask_ink_pending() {
                self.ink_note = self.hold_note();
                return;
            }
            self.take_ink_for_ask();
            let _ = self.choose_pick(w, 0);
            return;
        }
        if self.ask.is_some() {
            if self.ask_ink_pending() {
                self.ink_note = self.hold_note();
                return;
            }
            self.take_ink_for_ask();
        }
        if let Some(ask) = self.ask.take() {
            let text = std::mem::take(&mut self.ask_text);
            let done = super::thor_page::finish_ask(ask, &text);
            if let Some(name) = done.camp_name {
                self.camp_name = name;
            }
            if let Some(super::thor_page::Pending::Bring(ref n)) = done.pending {
                super::thor_page::remember_name(&mut self.gm_names, n);
                self.picked = n.clone();
            }
            if let Some(line) = done.line.clone() {
                self.note_sent_name(&line);
                self.send_lines(w.as_deref_mut(), &[line], done.listen);
            }
            self.pending = done.pending;
            if done.tab == self.ask_from {
                self.tab = done.tab;
            } else {
                // Another page than the prompt came from (a camp name asked on GM lands on Camps): a real tab
                // change, with its own scroll and the Camps refresh.
                self.change_tab(done.tab, w);
            }
            // A chip menu opened over the prompt must not leave hidden buttons on the GM/Camps page.
            self.close_chip_menu();
            // The page changes: later taps in this batch must not hit the keyboard's old keys.
            self.hits_stale = true;
            self.restore_chat_word();
            self.discard_swipe();
            return;
        }
        if self.finding() {
            self.chat.find = false;
            self.clear_swipe_offer();
            // The keyboard leaves the page: later taps in this batch must not hit its old keys.
            self.hits_stale = true;
            return;
        }
        if self.typing_search() {
            let q = self.search.trim().to_string();
            if !q.is_empty() {
                self.wiki_url = Some(thor_logic::search_url(&q));
            }
            self.search_on = false;
            self.hits_stale = true;
            self.clear_swipe_offer();
            return;
        }
        if let Some(name) = self.tell.take() {
            let name = name.trim().to_string();
            if let Some(world) = w
                && !name.is_empty()
            {
                world.chat_input = Self::tell_line(&name, world.typing, &world.chat_input);
                world.chat_caret = None;
                world.chat_anchor = None;
                world.typing = true;
            }
            self.clear_swipe_offer();
            return;
        }
        let commit = self.commit_ink(w.as_deref_mut(), true);
        self.finish_enter(w, commit);
    }

    /// Chips stay while Enter is held for the handwriting word. They go when the line is actually sent.
    fn finish_enter(&mut self, w: Option<&mut super::World>, commit: InkCommit) -> bool {
        if commit == InkCommit::Hold {
            self.ink_note = self.hold_note();
            return false;
        }
        self.ink_note = "";
        self.clear_swipe_offer();
        // Done already flushed the queue into this line. Skip did not: the line is leaving without it.
        self.swipe_hold.clear();
        self.key(w, egui::Key::Enter);
        true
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

    /// The Android text box on the Keyboard tab. `in_world`: there is a chat line to type into. Outside the game
    /// world the box is shown disabled and lines are refused (the text stays in it).
    pub fn take_ime(&self, screen: [u32; 2], layout: [u32; 2], menu: bool, in_world: bool) -> ImeCmd {
        let show = self.tab == 4
            && self.android_kb
            && self.ask.is_none()
            && !(self.menu_open && menu)
            && self.help.is_none()
            && self.ime_rect[3] >= 1.0;
        if !show {
            return ImeCmd::default();
        }
        let hint = if !in_world {
            "Chat opens in the game world"
        } else if self.ime_asks_name() {
            "Tell: name first (or name and message)"
        } else {
            "Type here"
        };
        ImeCmd { show, enabled: in_world, hint, rect: thor_logic::to_px(self.ime_rect, screen, layout) }
    }

    /// The Keyboard tab is showing the Android page (not Write, not a Help card over it).
    fn ime_page_up(&self) -> bool {
        self.tab == 4 && self.android_kb && self.ask.is_none() && !(self.write && self.ink_on()) && self.help.is_none()
    }

    /// Android keyboard on the Tell channel with no name yet: the next line's first word is the name.
    fn ime_asks_name(&self) -> bool {
        self.channel == 5 && (self.tell.is_some() || self.ime_tell_to.is_none())
    }

    /// A line from Android's keyboard goes to the Tell channel (not a `/command`). Java does not join such a
    /// line with other text when it was refused and goes back into the box.
    pub(super) fn ime_tell_line(&self, text: &str) -> bool {
        self.channel == 5 && !text.trim_start().starts_with('/')
    }

    /// A line from Android's keyboard; `enter` then sends it through the companion's Enter. The selected
    /// channel applies to each line (a line starting with `/` is a command and goes as typed). On Tell, the
    /// line is the message; with no name yet, its first word is the name, and a line of just a name sets it.
    /// False: the line was not taken and stays in the box (no chat line, a bad name, or a handwriting word
    /// still being recognised). Nothing has changed then.
    pub(super) fn ime_input(&mut self, w: Option<&mut super::World>, text: &str, enter: bool) -> bool {
        // Touches in this batch may have left the Android page (Chat's Find, the wiki search, Help): the line
        // would land in that page's text. Refused, Java keeps it in the box.
        if !self.ime_page_up() {
            return false;
        }
        let Some(world) = w else { return false };
        // A tell buffer only belongs to Tell asking for a name. Left over from another channel, it would
        // swallow this line.
        if !self.ime_asks_name() {
            self.tell = None;
        }
        let (name, msg) = match self.ime_line(text) {
            // A blank line while the name is asked for: nothing to send, nothing lost.
            ImeLine::Blank => return true,
            ImeLine::BadName => {
                self.ime_note = "Name first: letters only, up to 15.";
                return false;
            }
            ImeLine::Send { name, msg } => (name, msg),
        };
        let just_name = name.is_some() && msg.trim().is_empty();
        // Check before changing anything: a held handwriting word refuses the whole line. The tell buffer is
        // out of the way for the check, and put back if the line is refused.
        let saved = self.tell.take();
        if !just_name && !msg.is_empty() {
            if self.line_key_waits(Some(&mut *world)) {
                self.tell = saved;
                self.ink_note = self.hold_note();
                return false;
            }
            if !self.prepare_line_key(Some(&mut *world)) {
                self.tell = saved;
                return false;
            }
        }
        // Taken. The buffer stays cleared: this line brought the name, or it is a command, which goes to the
        // chat line and not into the name (the name is still asked for after it).
        self.ime_note = "";
        self.ime_take_line(name);
        if just_name {
            // Just the name: the next line is the message.
            self.clear_swipe_offer();
            return true;
        }
        if !msg.is_empty() {
            self.clear_swipe_offer();
            self.ime_channel(world, msg.trim_start().starts_with('/'));
            self.push_text(Some(&mut *world), &msg);
        }
        if enter {
            self.enter(Some(world));
        }
        true
    }

    /// What a line from Android's keyboard is, before anything changes. A line starting with `/` is a command
    /// even while Tell asks for a name.
    fn ime_line(&self, text: &str) -> ImeLine {
        let command = text.trim_start().starts_with('/');
        if command || !self.ime_asks_name() {
            return ImeLine::Send { name: None, msg: text.to_string() };
        }
        let typed = self.tell.as_deref().map(str::trim).filter(|n| !n.is_empty());
        match thor_logic::ime_tell_split(typed, text) {
            None => ImeLine::Blank,
            Some((n, _)) if !thor_logic::tell_name_ok(&n) => ImeLine::BadName,
            Some((n, m)) => ImeLine::Send { name: Some(n), msg: m },
        }
    }

    /// A line was taken: the tell buffer is done with, and a name that came with the line is kept for the
    /// following ones.
    fn ime_take_line(&mut self, name: Option<String>) {
        self.tell = None;
        if let Some(n) = name {
            self.ime_tell_to = Some(n);
        }
    }

    /// Puts the selected channel in front of the line, as the companion's channel buttons do. A command line
    /// drops a channel-only prefix instead, so `/wave` is not sent as `/party /wave`.
    fn ime_channel(&self, world: &mut super::World, command: bool) {
        if command {
            if super::strip_channel(world.chat_input.trim_start()).trim().is_empty() {
                world.chat_input.clear();
                (world.chat_caret, world.chat_anchor) = (None, None);
            }
            return;
        }
        let input = if world.typing { world.chat_input.as_str() } else { "" };
        let Some(line) = self.ime_prefixed(input) else { return };
        world.chat_input = line;
        (world.chat_caret, world.chat_anchor) = (None, None);
        world.typing = true;
    }

    /// The chat line with the selected channel in front (as `chat_prefix` makes it), or None to leave `input`
    /// as it is. Shout also carries a Chat reply to a yell: a line already on `/yell` keeps it, or the prefix
    /// would stack (`/shout /yell hi`), since `/yell` is not a command `strip_channel` replaces.
    fn ime_prefixed(&self, input: &str) -> Option<String> {
        let prefix = thor_logic::ime_line_prefix(self.channel, self.ime_tell_to.as_deref())?;
        let line = input.trim_start();
        let head = line.split(' ').next().unwrap_or("");
        if self.channel == 4 && head.eq_ignore_ascii_case("/yell") {
            return None;
        }
        Some(format!("{prefix}{}", super::strip_channel(line)))
    }

    pub fn take_wiki(&mut self, screen: [u32; 2], layout: [u32; 2], menu: bool) -> WikiCmd {
        // The menu is only drawn in the menu fallback. A size change that drops the Menu button
        // must not leave the WebView hidden.
        if !menu {
            self.menu_open = false;
        }
        // A WebView under one unit tall is a stray strip over the keys: detach it instead.
        // A server menu is drawn in this body. The Wiki WebView would cover it, so the page stays hidden.
        let show = self.tab == 5
            && !(self.menu_open && menu)
            && self.help.is_none()
            && !self.server_menu
            && self.web[3] >= 1.0;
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
        self.wiki_external = external;
        self.note_server_menu(w);
        self.hits.clear();
        self.hits_stale = false;
        self.chip_paint.clear();
        self.keys_overflow = false;
        self.row_h = layout.target;
        let (lw, lh) = (layout.size[0] as f32, layout.size[1] as f32);
        self.layout_size = [lw, lh];
        if self.chip_action.is_some() {
            self.layout_chip_buttons();
        }
        gu.plain_frame(0.0, 0.0, lw, lh);
        let frame = thor_logic::bars_with(layout, self.gm_tab);
        self.draw_bars(gu, &frame);
        match self.tab {
            0 => self.map_page(gu, w, layout, span, map),
            1 => self.gear_page(gu, w, layout, set_name),
            2 => self.party_page(gu, w, layout.body),
            3 => self.items_page(gu, w, layout),
            4 => self.keyboard_page(gu, w, layout),
            5 => self.wiki_page(gu, w, layout, external),
            super::thor_logic::CHAT_TAB => self.chat_page(gu, w, layout),
            super::thor_logic::GM_TAB => self.gm_page(gu, w, layout),
            super::thor_logic::CAMPS_TAB => {
                #[cfg(feature = "dev-tools")]
                self.camps_page(gu, w, layout);
            }
            _ => {
                let body = layout.body;
                gu.companion_text("coming soon", body[0] + body[2] / 2.0, body[1] + layout.target, 1, WHITE);
            }
        }
        if !layout.menu {
            self.menu_open = false;
        }
        if layout.menu && self.menu_open {
            self.tab_menu(gu, &frame);
        }
        self.help_window(gu, w, layout);
        if self.companion_up {
            self.paint_gm_menu(gu, w, layout);
        }
        if self.hand {
            self.draw_hand(gu, layout);
        }
    }

    fn focus_in(&self) -> super::thor_focus::FocusIn {
        super::thor_focus::FocusIn {
            tab: self.tab,
            menu_open: self.menu_open,
            help: self.help.is_some() || self.gear.is_some(),
            help_rows: self.help_rows.max(1),
            help_pages: self.help_pages,
            search: self.search_on,
            write: self.write,
            ink: self.ink_on(),
            android: self.android_kb && self.ask.is_none(),
            sym: self.sym,
            external: self.wiki_external,
            bags: self.bag_n.max(1),
            party: self.party_n,
            items: self.list_len,
            chips: self.pins.len() + self.recent.len(),
            names: self.gm_names.len().min(6),
            quests: self.links.len(),
            cands: self.cands.len().min(4),
            swipes: if self.swipe && !self.sym { self.swipe_alts.len().min(3) } else { 0 },
            menu_scroll: self.menu_scroll,
            gear_scroll: self.gear_scroll,
            bag_scroll: self.bag_scroll,
            key_scroll: self.key_scroll,
            party_scroll: self.party_scroll,
            list_scroll: self.scroll,
            chat_lines: self.chat.window().1 as u16,
            chat_line0: self.chat.window().0.min(u16::MAX as usize) as u16,
            chat_reply: self.chat.offer && self.chat.selected().is_some_and(|r| r.reply.is_some()),
            chat_jump: self.chat.follow.fresh > 0,
            chat_find: self.chat.find,
            chat_tab_scroll: self.chat.tab_scroll,
            camp_note_row: self.camp_note_row,
            gm_tab: self.gm_tab,
            picker: self.picker_open(),
            picker_zone: self.show_zone_button(),
            prompt: if self.server_menu { self.gm_menu_n } else { 0 },
            prompt_scroll: self.gm_menu_scroll,
        }
    }

    fn ink_on(&self) -> bool {
        // Handwriting was removed. Write is never offered.
        let _ = self;
        false
    }

    /// The model can take a stroke. `ink_wait` is set only then, when a recognition is actually sent.
    fn dispatch_ready(&self) -> bool {
        self.handwriting && self.ink_state == 5
    }

    fn arm_recognize(&mut self) {
        self.ink_hold = false;
        if self.dispatch_ready() {
            self.recognize = true;
            self.ink_wait = true;
        } else {
            self.recognize = false;
            self.ink_wait = false;
            // The stroke ended and nothing was sent. A note from Enter during the stroke is stale.
            self.ink_note = "";
        }
    }

    /// Config `thor_gm_tab`. Turning it off while that page is showing goes back to the map.
    fn note_gm_tab(&mut self, on: bool) {
        if self.gm_tab == on {
            return;
        }
        self.gm_tab = on;
        self.hits_stale = true;
        if !on && self.tab == super::thor_logic::GM_TAB {
            self.tab = 0;
            self.scroll = 0.0;
        }
    }

    /// Config `thor_handwriting`. Turning it off drops pending ink and does not leave a recognition running.
    pub(super) fn note_handwriting(&mut self, on: bool) {
        if self.handwriting == on {
            return;
        }
        self.handwriting = on;
        if !on {
            self.write = false;
            self.ink_want = false;
            self.ink_note = "";
            // A swipe parked behind the pending word must not flush into a later line.
            self.swipe_hold.clear();
            let _ = self.take_pending_ink();
            self.recognize = false;
            self.ink_wait = false;
            // 3 and 4 are a download in flight. 1 (no recognizer) and 5 (model ready) stay,
            // and so does 2 (the model is still needed). Java reports 1 and 5 unchanged.
            if matches!(self.ink_state, 3 | 4) {
                self.ink_state = 0;
            }
            self.ink_pause = true;
        } else {
            self.ink_pause = false;
        }
    }

    /// The Android frame calls `inkPause` when this is true, then clears it.
    pub(super) fn take_ink_pause(&mut self) -> bool {
        if self.handwriting {
            self.ink_pause = false;
            false
        } else {
            std::mem::take(&mut self.ink_pause)
        }
    }

    pub(super) fn note_ink(&mut self, state: u8) {
        if !self.handwriting {
            return;
        }
        let was = self.ink_state;
        self.ink_state = state;
        if state == 1 {
            self.write = false;
        }
        // Failed or unavailable. Strokes from before a model existed must not be recognised later.
        if state == 1 || state == 2 {
            self.strokes.clear();
            self.live.clear();
            self.inking = false;
            self.recognize = false;
            self.ink_wait = false;
        }
        // Strokes drawn while the model was still downloading are recognised once it is ready.
        // Enter stays held from the moment they were drawn, so the word cannot land in a later line.
        if state == 5 && was != 5 && !self.strokes.is_empty() {
            self.arm_recognize();
        }
    }

    pub(super) fn note_ink_text(&mut self, cands: Vec<String>) {
        // ink_drop is taken once to send the cancel. ink_hold stays until the next stroke or an undo
        // that asks again, so a result that arrives after that send is still dropped. The wait ends
        // with it: a dropped result must not leave Enter blocked.
        if self.ink_drop || self.ink_hold {
            self.ink_wait = false;
            return;
        }
        // A recognition that failed, or returned nothing, drops the live word. A prefix kept
        // because the pad was not in chat-write stays.
        let best = cands.iter().find(|s| !s.is_empty()).cloned().unwrap_or_default();
        self.ink_text.truncate(self.live_from);
        if best.is_empty() {
            self.cands.clear();
            self.ink_wait = false;
            self.recognize = false;
            self.ink_note = "";
            return;
        }
        self.ink_text.push_str(&best);
        self.cands = cands.into_iter().filter(|s| !s.is_empty()).take(4).collect();
        self.ink_wait = false;
        self.recognize = false;
        self.ink_note = "";
    }

    /// Stroke points in layout units, strokes split by a NaN pair.
    pub(super) fn ink_xy(&self) -> Vec<f32> {
        let mut v = Vec::new();
        for s in &self.strokes {
            if !v.is_empty() {
                v.extend([f32::NAN, f32::NAN]);
            }
            for p in s {
                v.push(p[0]);
                v.push(p[1]);
            }
        }
        v
    }

    fn draw_hand(&mut self, gu: &mut GameUi, layout: &thor_logic::ScreenLayout) {
        let spots = self.spot_hits();
        let ws = super::thor_focus::widgets_at(layout, &self.focus_in(), &spots);
        let known = self.focus.is_some_and(|id| ws.iter().any(|w| w.id == id));
        if !known {
            self.focus = ws.first().map(|w| w.id);
        }
        if let Some(id) = self.focus
            && let Some(w) = ws.iter().find(|w| w.id == id)
        {
            gu.cursor(w.rect[0] + 2.0, w.rect[1] + w.rect[3] * 0.5);
        }
    }

    fn draw_bars(&mut self, gu: &mut GameUi, frame: &thor_logic::Bars) {
        if let Some(r) = frame.menu_button {
            let label = format!("{}  …", TABS[self.tab as usize]);
            let ink = if self.menu_open { YELLOW } else { WHITE };
            self.key_face(gu, r, &label, Kind::Menu, ink);
        }
        for (id, r) in &frame.tabs {
            let ink = if self.tab == *id { YELLOW } else { WHITE };
            self.key_face(gu, *r, TABS[*id as usize], Kind::Tab(*id), ink);
        }
    }

    fn tab_menu(&mut self, gu: &mut GameUi, frame: &thor_logic::Bars) {
        self.menu_max = frame.menu_max;
        self.menu_scroll = self.menu_scroll.clamp(0.0, self.menu_max);
        for (id, r) in frame.visible_menu(self.menu_scroll) {
            let ink = if self.tab == id { YELLOW } else { WHITE };
            self.key_face(gu, r, TABS[id as usize], Kind::Tab(id), ink);
        }
    }

    fn map_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        span: f32,
        map: Option<MapIn<'_>>,
    ) {
        let placed = thor_logic::map_layout(layout);
        let area = placed.map;
        if w.is_none() {
            self.watch_map(gu, "");
            gu.companion_text("The map is here once you are in game.", area[0] + 4.0, area[1] + 4.0, 0, WHITE);
            self.zoom_controls(gu, &placed, span, false);
            return;
        }
        let Some(map) = map else {
            self.watch_map(gu, "");
            gu.companion_text("No map for this area.", area[0] + 4.0, area[1] + 4.0, 0, WHITE);
            self.zoom_controls(gu, &placed, span, false);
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
        let origin_x = cx + (map.region.ox as f32 - px) * z - self.map_pan[0];
        let origin_y = cy + (map.region.oy as f32 - py) * z - self.map_pan[1];
        // `modern_image` is the sharpest source the overlay has (an HD pack replaces the DAT). Nearest
        // sampling keeps a 512 map from smearing when the panel shows it larger than a texel.
        gu.image_rect_sharp(map.name, origin_x, origin_y, 512.0 * z, 512.0 * z, [1.0; 4]);
        // Camp circles sit under the dots and the NM names, so a label is never covered by a radius.
        if let Some(world) = w {
            self.draw_camp_circles(gu, world.pos_zone, map.pos, &map.region, area, span);
        }
        // The arrow is under the dots. Standing on a mob used to paint the arrow over her mark and the
        // start of her name, so a fight on top of an NM looked like she was not on the map.
        let (fx, fz) = (map.facing.cos(), -map.facing.sin());
        let dir = [fx, -fz];
        let side_v = [-dir[1], dir[0]];
        let (ax, ay) = (cx - self.map_pan[0], cy - self.map_pan[1]);
        let tip = [ax + dir[0] * 10.0, ay + dir[1] * 10.0];
        let left = [ax - dir[0] * 5.0 + side_v[0] * 5.0, ay - dir[1] * 5.0 + side_v[1] * 5.0];
        let right = [ax - dir[0] * 5.0 - side_v[0] * 5.0, ay - dir[1] * 5.0 - side_v[1] * 5.0];
        let orange = [0.86, 0.43, 0.16, 1.0];
        {
            let (b, _, _, _) = gu.parts();
            b.push_corners([tip, left, right, right], [orange; 4]);
        }
        let mut labels = Vec::new();
        for d in map.dots {
            if !dot_shown(d.kind, d.nm.is_some(), self.filters) {
                continue;
            }
            let at = [cx + (d.x * s - px) * z - self.map_pan[0], cy + (-d.z * s - py) * z - self.map_pan[1]];
            if at[0] < area[0] - 8.0
                || at[1] < area[1] - 8.0
                || at[0] > area[0] + area[2] + 8.0
                || at[1] > area[1] + area[3] + 8.0
            {
                continue;
            }
            if d.scan {
                draw_scan_mark(gu, at);
            } else {
                draw_mark(gu, at, d.kind, d.target, d.nm.is_some());
            }
            if let Some(name) = d.nm {
                // Wide Scan's distance: flat (x / z), whole yalms, from where we stand now.
                let dist = (d.x - map.pos.0).hypot(d.z - map.pos.1);
                let text = thor_logic::nm_label(name, dist);
                labels.push((at[0], at[1], dist, gu.text_width(&text), text, d.scan));
            }
        }
        let label_at = thor_logic::place_labels(
            &labels.iter().map(|(x, y, dist, w, _, _)| (*x, *y, *dist, *w)).collect::<Vec<_>>(),
            13.0,
        );
        for (i, (_, _, _, _, text, scan)) in labels.iter().enumerate() {
            if let Some((x, y)) = label_at.get(i).copied().flatten() {
                gu.companion_text(text, x, y, 0, nm_ink(*scan));
            }
        }
        {
            let (b, _, _, _) = gu.parts();
            b.set_clip(None);
        }
        self.zoom_controls(gu, &placed, span, true);
    }

    fn zoom_controls(&mut self, gu: &mut GameUi, placed: &thor_logic::MapLayout, span: f32, show_label: bool) {
        // Retail zoom is a factor of the whole map (fit = ×1, closest = ×4), not a raw pixel span.
        self.button(gu, placed.zoom[0], "−", Kind::Zoom(-1));
        self.button(gu, placed.zoom[1], "+", Kind::Zoom(1));
        let map = placed.map;
        // The factor sits where the empty-map message is drawn. Leave that message alone until a map exists.
        if show_label {
            let label = format!("×{:.1}", 512.0 / span.max(1.0));
            gu.companion_text(&label, map[0] + 4.0, map[1] + 4.0, 0, WHITE);
        }
        for (i, r) in placed.filters.iter().enumerate() {
            let on = self.filters & (1 << i) != 0;
            self.key_face(gu, *r, FILTERS[i], Kind::Filter(i as u8), if on { YELLOW } else { GREY });
        }
        let on = thor_logic::auto_scan_every(self.auto_scan).is_some();
        let label = thor_logic::auto_scan_label(self.auto_scan);
        self.key_face(gu, placed.scan, &label, Kind::AutoScan, if on { YELLOW } else { GREY });
        if self.scan_note.is_some() {
            let text = fit_label(gu, thor_logic::AUTO_SCAN_WARNING, map[2] - 8.0);
            let y = map[1] + map[3] - 20.0;
            gu.rect(map[0], y - 2.0, map[2], 20.0, [0.0, 0.0, 0.0, 0.7]);
            gu.companion_text(&text, map[0] + 4.0, y, 0, YELLOW);
        }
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
        layout: &thor_logic::ScreenLayout,
        set_name: Option<&str>,
    ) {
        let placed = thor_logic::gear_layout(layout);
        let Some(world) = w else {
            gu.companion_text("Equipment is here once you are in game.", placed.name[0], placed.name[1], 0, WHITE);
            return;
        };
        let label = set_name.unwrap_or("No equip set matches");
        let ny = placed.name[1] + (placed.name[3] - 16.0).max(0.0) / 2.0;
        gu.companion_text(label, placed.name[0] + 4.0, ny, 0, if set_name.is_some() { YELLOW } else { GREY });
        self.gear_max = placed.max_scroll;
        self.gear_scroll = self.gear_scroll.clamp(0.0, self.gear_max);
        for (slot, r) in placed.visible(self.gear_scroll) {
            gu.equip_slot(r[0], r[1], r[2], slot);
            if self.gear == Some(slot as u8) {
                let c = [0.95, 0.78, 0.25, 1.0];
                gu.rect(r[0], r[1], r[2], 2.0, c);
                gu.rect(r[0], r[1] + r[3] - 2.0, r[2], 2.0, c);
                gu.rect(r[0], r[1], 2.0, r[3], c);
                gu.rect(r[0] + r[2] - 2.0, r[1], 2.0, r[3], c);
            }
            if let Some(id) = worn(world, slot) {
                let icon = (r[2] * 0.62).min(32.0);
                self.icon(
                    gu,
                    world.item_info.as_deref().map(|c| c as &dyn ItemInfo),
                    id,
                    r[0] + (r[2] - icon) / 2.0,
                    r[1] + (r[3] - icon) / 2.0,
                    icon,
                );
            }
            self.hits.push((r, Kind::Gear(slot as u8)));
        }
        self.status(gu, world, placed.status, placed.stat_cols);
        if let Some(slot) = self.gear {
            self.help = worn(world, slot as usize).and_then(|id| {
                let (c, i) = world.inv.equip.get(slot as usize).copied().flatten()?;
                Some((id, c, i, true))
            });
        }
    }

    fn status(&mut self, gu: &mut GameUi, w: &super::World, area: [f32; 4], cols: u32) {
        let laid = thor_logic::status_layout(area, cols);
        self.status_max = laid.max_scroll;
        self.status_scroll = self.status_scroll.clamp(0.0, self.status_max);
        let scroll = self.status_scroll;
        gu.plain_frame(area[0], area[1], area[2], area[3]);
        gu.parts().0.set_clip(Some(area));
        let p = super::items::persona(w);
        let step = thor_logic::STATUS_LINE;
        let y_of = |row: u32| area[1] + row as f32 * step - scroll;
        let x = area[0] + 6.0;
        let col_w = if cols >= 2 { area[2] / 2.0 } else { area[2] };
        let mut row = 0u32;
        gu.companion_text(&p.name, x, y_of(row), 0, WHITE);
        row += 1;
        if !p.ready {
            gu.parts().0.set_clip(None);
            self.hits.push((area, Kind::Status));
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
        gu.companion_text(&line, x, y_of(row), 0, ink);
        row += 1;
        let hp = format!("HP {}{}", p.hp.0, p.hp.1);
        gu.companion_text(&hp, x, y_of(row), 0, WHITE);
        // Beside the numbers when the column has room, else on its own row: never over the digits.
        const GAUGE_W: f32 = 100.0;
        let right = area[0] + area[2] - 4.0;
        let hp_x = x + gu.text_width(&hp) + 8.0;
        if hp_x + GAUGE_W > right {
            row += 1;
            gu.retail_gauge(x, y_of(row), frac(&p.hp.0, &p.hp.1));
        } else {
            gu.retail_gauge(hp_x, y_of(row), frac(&p.hp.0, &p.hp.1));
        }
        row += 1;
        let mp = format!("MP {}{}", p.mp.0, p.mp.1);
        gu.companion_text(&mp, x, y_of(row), 0, WHITE);
        let mp_x = x + gu.text_width(&mp) + 8.0;
        if mp_x + GAUGE_W > right {
            row += 1;
            gu.retail_gauge(x, y_of(row), frac(&p.mp.0, &p.mp.1));
        } else {
            gu.retail_gauge(mp_x, y_of(row), frac(&p.mp.0, &p.mp.1));
        }
        row += 1;
        gu.companion_text(&format!("TP {}", p.tp.trim()), x, y_of(row), 0, WHITE);
        row += 1;
        let stat_rows = if cols >= 2 { 4 } else { 7 };
        for (i, (base, bonus)) in p.stats.iter().enumerate() {
            let col = if cols >= 2 { i % 2 } else { 0 };
            let line_i = if cols >= 2 { i / 2 } else { i };
            let sx = x + col as f32 * col_w;
            let sy = y_of(row + line_i as u32);
            gu.companion_text(STATS[i], sx, sy, 0, WHITE);
            gu.companion_text(base.trim(), sx + 36.0, sy, 0, WHITE);
            if let Some((s, tint)) = bonus {
                gu.companion_text(s.trim(), sx + 64.0, sy, 0, tint.to_le_bytes());
            }
        }
        row += stat_rows as u32;
        if let Some(st) = w.stats.as_ref() {
            gu.companion_text(&format!("Atk {}", st.atk), x, y_of(row), 0, WHITE);
            if cols >= 2 {
                gu.companion_text(&format!("Def {}", st.def), x + col_w, y_of(row), 0, WHITE);
                row += 1;
            } else {
                row += 1;
                gu.companion_text(&format!("Def {}", st.def), x, y_of(row), 0, WHITE);
                row += 1;
            }
            let elem_cols = cols.max(1);
            for (i, name) in ELEMS.iter().enumerate() {
                let col = i % elem_cols as usize;
                let line_i = i / elem_cols as usize;
                gu.companion_text(
                    &format!("{name} {}", st.elem[i]),
                    x + col as f32 * col_w,
                    y_of(row + line_i as u32),
                    0,
                    WHITE,
                );
            }
        }
        gu.parts().0.set_clip(None);
        self.hits.push((area, Kind::Status));
    }

    fn party_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, body: [f32; 4]) {
        gu.parts().0.set_clip(Some(body));
        let Some(world) = w else {
            gu.companion_text("Party and status are here once you are in game.", body[0], body[1], 0, WHITE);
            gu.parts().0.set_clip(None);
            return;
        };
        let wide = body[2] >= 280.0;
        let step = thor_logic::party_step(body[2]);
        if let Some((name, hpp)) = world.target.and_then(|id| world.entities.get(&id).map(|e| (e.name.clone(), e.hpp)))
        {
            let shown = if name.is_empty() { format!("{hpp}%") } else { format!("{name}  {hpp}%") };
            let line = fit_label(gu, &format!("Target  {shown}"), body[2] - 8.0);
            gu.companion_text(&line, body[0] + 4.0, body[1], 0, YELLOW);
        } else {
            gu.companion_text("No target", body[0] + 4.0, body[1], 0, GREY);
        }
        let rows = thor_logic::party_rows_clip(body);
        let members: Vec<_> = world.party.party().take(6).collect();
        self.party_n = members.len();
        if members.is_empty() {
            gu.companion_text("No party", body[0] + 4.0, body[1] + 18.0, 0, GREY);
            gu.parts().0.set_clip(None);
            return;
        }
        self.party_max = thor_logic::party_max_scroll(body, members.len());
        self.party_scroll = self.party_scroll.clamp(0.0, self.party_max);
        let zone = world.pos_zone;
        gu.parts().0.set_clip(Some(rows));
        for (i, m) in members.iter().enumerate() {
            let y = thor_logic::party_member_y(body, i, self.party_scroll);
            if y + step <= rows[1] + 0.4 || y >= rows[1] + rows[3] - 0.4 {
                continue;
            }
            let away = m.away != 0 || m.zone != zone;
            let ink = if away { GREY } else { WHITE };
            let name = if m.name.is_empty() { format!("{:#x}", m.id) } else { m.name.clone() };
            let hp = format!("HP {:>3}%", m.hpp);
            let mp = format!("MP {:>3}%  TP {:>4}", m.mpp, m.tp);
            let right = body[0] + body[2] - 4.0;
            let hp_w = gu.text_width(&hp);
            let mp_w = gu.text_width(&mp);
            if wide {
                let mp_x = (right - mp_w).max(body[0] + 4.0);
                let gauge_x = mp_x - 56.0;
                let hp_x = gauge_x - 4.0 - hp_w;
                let name_w = (hp_x - body[0] - 8.0).max(8.0);
                gu.companion_text(&fit_label(gu, &name, name_w), body[0] + 4.0, y, 0, ink);
                if hp_x >= body[0] {
                    gu.companion_text(&hp, hp_x, y, 0, WHITE);
                }
                if gauge_x >= body[0] {
                    gu.retail_gauge(gauge_x, y + 2.0, m.hpp as f32 / 100.0);
                }
                gu.companion_text(&mp, mp_x, y, 0, ink);
            } else {
                let hp_x = (right - hp_w).max(body[0] + 4.0);
                let name_w = (hp_x - body[0] - 8.0).max(8.0);
                gu.companion_text(&fit_label(gu, &name, name_w), body[0] + 4.0, y, 0, ink);
                gu.companion_text(&hp, hp_x, y, 0, WHITE);
                let mp_x = (right - mp_w).max(body[0] + 4.0);
                let gauge_x = mp_x - 56.0;
                if gauge_x >= body[0] {
                    gu.retail_gauge(gauge_x, y + 18.0, m.hpp as f32 / 100.0);
                }
                gu.companion_text(&mp, mp_x, y + 16.0, 0, ink);
            }
        }
        gu.parts().0.set_clip(None);
        // The page itself is the drag target. A tap does nothing; the list scrolls.
        self.hits.push((body, Kind::List));
    }

    fn items_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let Some(world) = w else {
            gu.companion_text("Items are here once you are in game.", layout.body[0], layout.body[1], 0, WHITE);
            return;
        };
        let bags = thor_logic::open_bags(&world.inv.sizes, world.inv.sizes2[4] != 0, world.mh_floors);
        self.bag_n = bags.len().max(1);
        self.bag_ids = bags.iter().map(|b| b.container).collect();
        if !bags.iter().any(|b| b.container == self.bag) {
            self.bag = bags.first().map(|b| b.container).unwrap_or(0);
        }
        let placed = thor_logic::items_layout(layout, bags.len());
        self.bag_rail = placed.rail;
        self.bag_max = placed.bag_max;
        self.bag_scroll = self.bag_scroll.clamp(0.0, self.bag_max);
        let used = used_of(&world.inv, self.bag);
        let max = world.inv.sizes.get(self.bag as usize).copied().unwrap_or(0).saturating_sub(1);
        let count = format!("{used}/{max}");
        let gil = inventory::gil_text(world.inv.gil() as i64);
        let mid = |r: [f32; 4]| r[1] + (r[3] - 16.0) / 2.0;
        gu.companion_text(&count, placed.count[0] + 4.0, mid(placed.count), 0, WHITE);
        gu.companion_text(&gil, placed.gil[0] + placed.gil[2] - gu.text_width(&gil) - 4.0, mid(placed.gil), 0, YELLOW);
        let sort = if self.sort_name { "By name" } else { "As stored" };
        self.button(gu, placed.sort, sort, Kind::Sort);
        let gate = pack_gate(world, self.bag);
        let ready = gate == thor_logic::SortGate::Ready;
        self.key_face(gu, placed.pack, "Sort", Kind::Pack, if ready { WHITE } else { GREY });
        // The hint stays while Sort is off. A tap on it also shows it on a short page with no room beside it.
        let hint = if ready { self.pack_note.map(|n| n.0) } else { Some(gate.hint()) };
        let mut foot = None;
        if let Some(hint) = hint.filter(|h| !h.is_empty()) {
            let x = placed.pack[0] + placed.pack[2] + 6.0;
            let room = layout.body[0] + layout.body[2] - x - 4.0;
            let shown = (room >= 24.0).then(|| fit_label(gu, hint, room)).filter(|t| !t.is_empty());
            if let Some(text) = shown {
                gu.companion_text(&text, x, mid(placed.pack), 0, GREY);
            } else if self.pack_note.is_some() {
                foot = Some(hint);
            }
        }
        for (i, r) in placed.visible_bags(self.bag_scroll) {
            let Some(b) = bags.get(i) else { continue };
            let ink = if b.container == self.bag { YELLOW } else { WHITE };
            self.key_face(gu, r, b.name, Kind::Bag(b.container), ink);
        }
        self.item_list(gu, world, &bags, placed.list);
        // No room beside the button: over the list's foot, after the rows and on its own backing, so it stays legible.
        if let Some(hint) = foot {
            let r = self.pack_foot_hit(placed.list);
            gu.rect(r[0], r[1], r[2].max(1.0), r[3].max(1.0), [0.10, 0.12, 0.18, 0.94]);
            gu.companion_text(&fit_label(gu, hint, r[2] - 8.0), r[0] + 4.0, r[1] + (r[3] - 16.0) / 2.0, 0, GREY);
        }
    }

    /// The Sort hint's strip over the list's foot, with a hit of its own over the rows' (a tap on the hint does not
    /// open the item beneath it; a drag from it still scrolls the list).
    fn pack_foot_hit(&mut self, list: [f32; 4]) -> [f32; 4] {
        let r = thor_logic::pack_hint_foot(list);
        self.hits.push((r, Kind::List));
        r
    }

    fn item_list(&mut self, gu: &mut GameUi, w: &super::World, bags: &[Bag], area: [f32; 4]) {
        let mut rows = w.inv.viewed(self.bag);
        if self.bag == 0 {
            rows.retain(|s| s.index != 0);
        }
        if self.sort_name {
            rows.sort_by(|a, b| item_name(w, a.id).cmp(&item_name(w, b.id)));
        }
        // Pixel scroll: `scroll` is in rows with a fraction, and the rows cut by the edges are clipped. The end
        // stops with the last row's bottom on the list's bottom.
        self.list_rows = (area[3] / self.row_h.max(1.0)).max(1.0);
        self.list_len = rows.len();
        let max = (self.list_len as f32 - self.list_rows).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
        let start = self.scroll.floor() as usize;
        self.hits.push((area, Kind::List));
        if rows.is_empty() {
            gu.companion_text("Empty", area[0], area[1], 0, GREY);
            return;
        }
        let bottom = area[1] + area[3];
        let mut y = area[1] - self.scroll.fract() * self.row_h;
        gu.clip(Some(area));
        for slot in rows.iter().skip(start) {
            if y >= bottom {
                break;
            }
            let r = [area[0], y, area[2], self.row_h - 1.0];
            let icon = (self.row_h * 0.7).min(24.0);
            self.icon(gu, w.item_info.as_deref().map(|c| c as &dyn ItemInfo), slot.id, r[0], r[1], icon);
            let name = item_name(w, slot.id);
            gu.companion_text(
                &name,
                r[0] + icon + 4.0,
                r[1] + (self.row_h - 16.0).max(1.0) / 2.0,
                0,
                if slot.equipped { YELLOW } else { WHITE },
            );
            if slot.count > 1 {
                let c = slot.count.to_string();
                gu.companion_text(&c, r[0] + r[2] - gu.text_width(&c) - 4.0, r[1] + 2.0, 0, WHITE);
            }
            // Only the part on screen is a hit: the header above the list keeps its own taps.
            let top = r[1].max(area[1]);
            let hit = [r[0], top, r[2], (r[1] + r[3]).min(bottom) - top];
            if hit[3] > 1.0 {
                self.hits.push((hit, Kind::Item(self.bag, slot.index)));
            }
            y += self.row_h;
        }
        gu.clip(None);
        let _ = bags;
    }

    fn keyboard_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        self.ime_rect = [0.0; 4];
        let mut area = layout.body;
        if self.ink_on() {
            let (keys, write, rest) = thor_logic::key_mode_row(layout);
            self.key_face(gu, keys, "Keys", Kind::Mode(0), if self.write { WHITE } else { YELLOW });
            self.key_face(gu, write, "Write", Kind::Mode(1), if self.write { YELLOW } else { WHITE });
            area = rest;
        }
        if self.write && self.ink_on() {
            self.write_page(gu, w, layout, area);
        } else if self.picker_open() {
            let split = thor_logic::picker_split(area, layout.target, layout.gap, self.show_zone_button());
            self.paint_picker(gu, w, layout, &split);
            self.keys_page(gu, w, layout, split.keys, true);
        } else if self.android_kb && self.ask.is_none() {
            // A GM/Camps prompt (name, id, camp name) is typed on the companion keys: the Android box
            // only ever feeds the chat line.
            self.android_page(gu, w, layout, area);
        } else {
            self.keys_page(gu, w, layout, area, false);
        }
    }

    /// Config Keyboard → Android: the preview line, the channel buttons, then a box that Java covers with an
    /// `EditText`.
    fn android_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        area: [f32; 4],
    ) {
        let placed = thor_logic::ime_page(layout, area);
        if placed.preview[3] > 0.0 {
            let preview = self.ime_preview(w);
            gu.plain_frame(placed.preview[0], placed.preview[1], placed.preview[2], placed.preview[3]);
            let shown = tail(gu, &preview, placed.preview[2] - 12.0);
            let py = placed.preview[1] + (placed.preview[3] - 16.0) / 2.0;
            gu.companion_text(&shown, placed.preview[0] + 4.0, py, 0, WHITE);
        }
        for (i, r) in placed.channels.iter().enumerate() {
            let ink = if self.channel == i as u8 { YELLOW } else { WHITE };
            self.key_face(gu, *r, CHANNELS[i], Kind::Channel(i as u8), ink);
        }
        let f = placed.field;
        self.ime_rect = f;
        gu.plain_frame(f[0], f[1], f[2], f[3]);
        let bottom = area[1] + area[3];
        if placed.note_y + 36.0 <= bottom {
            let first = if self.channel == 5 {
                "Tell: the first word is the name. Tap Tell for a new name."
            } else {
                "Tap the box for Android's keyboard. Enter sends."
            };
            gu.companion_text(first, area[0] + 4.0, placed.note_y, 0, GREY);
            gu.companion_text("Config → Keyboard switches back.", area[0] + 4.0, placed.note_y + 18.0, 0, GREY);
        }
    }

    /// The preview line in Android mode: the channel lines will go to, and the line so far.
    fn ime_preview(&self, w: Option<&super::World>) -> String {
        let note = [self.ime_note, self.ink_note].into_iter().find(|n| !n.is_empty()).unwrap_or("");
        let note = if note.is_empty() { String::new() } else { format!("  {note}") };
        if self.ime_asks_name() {
            return format!("Tell: who to?{note}");
        }
        let body = w.map(|world| preview_body(&world.chat_input).to_string()).unwrap_or_default();
        let ink = if self.handwriting { self.ink_text.as_str() } else { "" };
        let channel = match (self.channel, self.ime_tell_to.as_deref()) {
            (5, Some(n)) => format!("Tell {n}"),
            (c, _) => CHANNELS.get(c as usize).copied().unwrap_or("Say").to_string(),
        };
        format!("{channel}: {body}{ink}{note}")
    }

    fn write_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        area: [f32; 4],
    ) {
        let placed = thor_logic::keys_layout(layout, area, false, false, 0);
        let preview = self.preview_line(w, false);
        gu.plain_frame(placed.preview[0], placed.preview[1], placed.preview[2], placed.preview[3]);
        let shown = tail(gu, &preview, placed.preview[2] - 12.0);
        let py = placed.preview[1] + (placed.preview[3] - 16.0) / 2.0;
        gu.companion_text(&shown, placed.preview[0] + 4.0, py, 0, WHITE);
        let below = [
            area[0],
            placed.preview[1] + placed.preview[3],
            area[2],
            (area[1] + area[3] - placed.preview[1] - placed.preview[3]).max(1.0),
        ];
        let pad = thor_logic::write_layout(below, layout.target, layout.gap, self.cands.len().min(4));
        self.pad_rect = pad.pad;
        gu.plain_frame(pad.pad[0], pad.pad[1], pad.pad[2], pad.pad[3]);
        let note = if !self.ink_note.is_empty() { self.ink_note } else { self.download_note() };
        if !note.is_empty() && self.strokes.is_empty() && self.live.is_empty() {
            gu.companion_text(note, pad.pad[0] + 6.0, pad.pad[1] + 6.0, 0, GREY);
        }
        if self.ink_state == 4 {
            let phase = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| (d.as_millis() / 200) % 8)
                .unwrap_or(0) as f32;
            let bw = (pad.pad[2] * (phase + 1.0) / 8.0).max(4.0);
            gu.rect(
                pad.pad[0] + 4.0,
                pad.pad[1] + pad.pad[3] - 8.0,
                bw.min(pad.pad[2] - 8.0),
                4.0,
                [0.85, 0.7, 0.3, 1.0],
            );
        }
        self.draw_ink(gu, &self.strokes);
        let live = self.live.clone();
        self.draw_ink(gu, &[live]);
        self.button(gu, pad.undo, "Undo", Kind::Undo);
        self.button(gu, pad.clear, "Clear", Kind::Clear);
        for (i, r) in pad.cands.iter().enumerate() {
            let label = self.cands.get(i).map(|s| fit_label(gu, s, r[2] - 6.0)).unwrap_or_default();
            self.key_face(gu, *r, &label, Kind::Cand(i as u8), YELLOW);
        }
    }

    fn draw_trail(&self, gu: &mut GameUi) {
        // Retail gold: the command-hint pick, font bytes (B, G, R) = (0x40, 0x70, 0x80) at 0x80 = 1.
        const GOLD: [f32; 3] = [1.0, 0.875, 0.5];
        const WIDE: f32 = 4.0;
        let at = std::time::Instant::now();
        let color = |age: std::time::Duration| {
            let a = (1.0 - age.as_secs_f32() / 0.600).clamp(0.0, 1.0);
            [GOLD[0], GOLD[1], GOLD[2], a]
        };
        let age_of = |i: usize| self.trail_at.get(i).map(|t| at.saturating_duration_since(*t)).unwrap_or_default();
        if self.trail.len() == 1 {
            let c = color(age_of(0));
            if c[3] > 0.04 {
                let p = self.trail[0];
                gu.rect(p[0] - WIDE / 2.0, p[1] - WIDE / 2.0, WIDE, WIDE, c);
            }
            return;
        }
        for i in 0..self.trail.len().saturating_sub(1) {
            let ca = color(age_of(i));
            let cb = color(age_of(i + 1));
            if ca[3] <= 0.04 && cb[3] <= 0.04 {
                continue;
            }
            trail_segment(gu, self.trail[i], self.trail[i + 1], ca, cb, WIDE);
        }
        if let Some(p) = self.trail.last() {
            let c = color(age_of(self.trail.len() - 1));
            if c[3] > 0.04 {
                gu.rect(p[0] - WIDE / 2.0, p[1] - WIDE / 2.0, WIDE, WIDE, c);
            }
        }
    }

    fn draw_ink(&self, gu: &mut GameUi, strokes: &[Vec<[f32; 2]>]) {
        for stroke in strokes {
            for p in stroke {
                gu.rect(p[0] - 1.5, p[1] - 1.5, 3.0, 3.0, [0.95, 0.9, 0.75, 1.0]);
            }
        }
    }

    fn chat_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let full = layout.body;
        let body = if self.chat.find {
            let band = super::thor_chat::find_keys(full, layout.target);
            [full[0], full[1], full[2], (band[1] - full[1]).max(1.0)]
        } else {
            full
        };
        let mut chrome = self.chat_chrome(layout, body);
        self.chat.reveal_tab(&chrome);
        self.chat.note_rail(chrome.rail, chrome.tab_max);
        let Some(world) = w else {
            self.paint_chat_chrome(gu, &chrome, &[0; super::thor_chat::N]);
            gu.companion_text("Chat is here once you are in game.", chrome.log[0] + 4.0, chrome.log[1] + 4.0, 0, WHITE);
            if self.chat.find {
                self.keys_page(gu, None, layout, super::thor_chat::find_keys(full, layout.target), true);
            }
            return;
        };
        let width = (chrome.log[2] - 8.0).max(8.0);
        {
            let rows = super::thor_chat::visible_rows(chrome.log[3]);
            let stamps = (world.game.get(0xb5), world.stamp_all_lines);
            let mut measure = |s: &str| gu.text_width(s);
            self.chat.sync(&world.chat, stamps, width, rows, &mut measure);
            self.follow_chat_focus();
        }
        chrome = self.chat_chrome(layout, body);
        self.chat.reveal_tab(&chrome);
        self.chat.note_rail(chrome.rail, chrome.tab_max);
        self.chat.set_visible(super::thor_chat::visible_rows(chrome.log[3]));
        let badges = self.chat.badges(world.chat.modes(), world.chat.start(), world.chat.len());
        self.paint_chat_chrome(gu, &chrome, &badges);
        self.paint_chat_rows(gu, &chrome);
        if self.chat.find {
            self.keys_page(gu, Some(world), layout, super::thor_chat::find_keys(full, layout.target), true);
        }
    }

    fn chat_chrome(&self, layout: &thor_logic::ScreenLayout, body: [f32; 4]) -> super::thor_chat::Chrome {
        let offer = self.chat.offer && self.chat.selected().is_some_and(|r| r.reply.is_some());
        let jump = self.chat.follow.fresh > 0;
        super::thor_chat::chat_layout(layout, body, offer, jump)
    }

    fn paint_chat_chrome(
        &mut self,
        gu: &mut GameUi,
        chrome: &super::thor_chat::Chrome,
        badges: &[u32; super::thor_chat::N],
    ) {
        for (id, r) in super::thor_chat::visible_tabs(chrome, self.chat.tab_scroll) {
            let ink = if self.chat.tab == id { YELLOW } else { WHITE };
            let label = self.chat.label(id as usize, badges);
            self.key_face(gu, r, &label, Kind::ChatTab(id), ink);
        }
        let find = if self.chat.query.is_empty() { "Find".to_string() } else { format!("Find: {}", self.chat.query) };
        let ink = if self.chat.find { YELLOW } else { WHITE };
        self.key_face(gu, chrome.find, &find, Kind::Search, ink);
        if chrome.jump[3] > 1.0 {
            let label = if self.chat.follow.fresh > 99 {
                "99+ new".to_string()
            } else {
                format!("{} new", self.chat.follow.fresh)
            };
            self.key_face(gu, chrome.jump, &label, Kind::ChatJump, YELLOW);
        }
        if chrome.reply[3] > 1.0 {
            self.key_face(gu, chrome.reply, "Reply", Kind::ChatReply, YELLOW);
        }
    }

    fn paint_chat_rows(&mut self, gu: &mut GameUi, chrome: &super::thor_chat::Chrome) {
        let (first, n) = self.chat.window();
        gu.parts().0.set_clip(Some(chrome.log));
        self.hits.push((chrome.log, Kind::List));
        if n == 0 {
            gu.companion_text("No lines", chrome.log[0] + 4.0, chrome.log[1] + 4.0, 0, GREY);
            gu.parts().0.set_clip(None);
            return;
        }
        let mut y = chrome.log[1] + chrome.log[3] - n as f32 * super::thor_chat::LINE;
        if y < chrome.log[1] {
            y = chrome.log[1];
        }
        for i in 0..n {
            let idx = first + i;
            let Some((text, colour)) = self.chat.row(idx).map(|row| (row.text.clone(), row.colour)) else {
                break;
            };
            let h = (super::thor_chat::LINE - 1.0).max(1.0);
            let rect = [chrome.log[0], y, chrome.log[2], h];
            if self.chat.cursor == Some(idx) {
                gu.rect(rect[0], rect[1], rect[2], rect[3], [1.0, 0.92, 0.55, 0.22]);
            }
            gu.companion_text(&text, rect[0] + 4.0, rect[1], 0, colour);
            if let Ok(id) = u16::try_from(idx) {
                self.hits.push((rect, Kind::ChatLine(id)));
            }
            y += super::thor_chat::LINE;
        }
        gu.parts().0.set_clip(None);
    }

    fn keys_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        area: [f32; 4],
        search: bool,
    ) {
        // Pins are capped at 16 and recents at 8. Both get a chip; a short page scrolls them.
        let chips = if search { 0 } else { self.pins.len() + self.recent.len() };
        let placed = thor_logic::keys_layout(layout, area, search, self.sym, chips);
        self.note_swipe_anchors(&placed);
        let suggestions = if self.swipe && !self.sym {
            thor_logic::swipe_chip_rects(placed.preview, self.swipe_alts.len())
        } else {
            Vec::new()
        };
        let text_room =
            suggestions.first().map(|r| (r[0] - placed.preview[0] - 8.0).max(12.0)).unwrap_or(placed.preview[2] - 12.0);
        let preview = self.preview_line(w, search);
        gu.plain_frame(placed.preview[0], placed.preview[1], placed.preview[2], placed.preview[3]);
        let (shown, ink) = if self.chip_status.is_empty() {
            (tail(gu, &preview, text_room), WHITE)
        } else {
            (tail(gu, &self.chip_status, text_room), YELLOW)
        };
        let py = placed.preview[1] + (placed.preview[3] - 16.0) / 2.0;
        gu.companion_text(&shown, placed.preview[0] + 4.0, py, 0, ink);
        for (i, r) in suggestions.iter().enumerate() {
            let label = self.swipe_alts.get(i).map(|s| fit_label(gu, s, r[2] - 6.0)).unwrap_or_default();
            self.key_face(gu, *r, &label, Kind::Swipe(i as u8), YELLOW);
        }
        if caret_on() {
            let right = suggestions.first().map(|r| r[0] - 4.0).unwrap_or(placed.preview[0] + placed.preview[2] - 6.0);
            let cx = (placed.preview[0] + 4.0 + gu.text_width(&shown)).min(right);
            gu.rect(cx, py, 2.0, 14.0, [0.95, 0.9, 0.75, 1.0]);
        }
        self.key_max = placed.max_scroll;
        self.keys_overflow = placed.max_scroll > 0.5;
        self.key_scroll = self.key_scroll.clamp(0.0, self.key_max);
        let scroll = self.key_scroll;
        for (i, r) in placed.visible_channels(scroll) {
            let ink = if self.channel == i as u8 { YELLOW } else { WHITE };
            self.key_face(gu, r, CHANNELS[i], Kind::Channel(i as u8), ink);
        }
        for (id, r) in placed.visible(scroll) {
            let kind = key_kind(id, self.shift || self.caps);
            let label = key_label(id, self.shift || self.caps, self.sym);
            let ink = match kind {
                Kind::Shift if self.shift => YELLOW,
                Kind::Caps if self.caps => YELLOW,
                Kind::Sym if self.sym => YELLOW,
                _ => WHITE,
            };
            self.key_face(gu, r, &label, kind, ink);
        }
        let pins = self.pins.clone();
        let recent = self.recent.clone();
        for (i, r) in placed.visible_chips(scroll) {
            let room = (r[2] - 8.0).max(1.0);
            if i < pins.len() {
                let cmd = pins[i].clone();
                self.chip_paint.push((Kind::Pin(i as u8), cmd.clone()));
                let label = ellipsize(&cmd, room, |t| gu.text_width(t));
                self.key_face(gu, r, &label, Kind::Pin(i as u8), YELLOW);
            } else {
                let j = i - pins.len();
                if j < recent.len() {
                    let cmd = recent[j].clone();
                    self.chip_paint.push((Kind::Recent(j as u8), cmd.clone()));
                    let label = ellipsize(&cmd, room, |t| gu.text_width(t));
                    self.key_face(gu, r, &label, Kind::Recent(j as u8), WHITE);
                }
            }
        }
        // On top of the keys. Only while the finger is down: the lift clears the points, and the
        // companion already repaints then (a finger down holds the active pace). The fade does not
        // keep the panel hot after the finger lifts.
        if self.swiping {
            self.draw_trail(gu);
        }
        self.draw_chip_row(gu);
    }

    fn draw_chip_row(&mut self, gu: &mut GameUi) {
        let Some(action) = self.chip_action.clone() else { return };
        if self.chip_buttons.is_empty() {
            self.layout_chip_buttons();
        }
        let buttons = self.chip_buttons.clone();
        for (r, kind) in buttons {
            self.key_face(gu, r, chip_button_label(kind, action.from_pin), kind, WHITE);
        }
    }

    fn preview_line(&self, w: Option<&super::World>, search: bool) -> String {
        if let Some(ask) = self.ask {
            // The word on the pad is part of this prompt. Show it before Enter submits it.
            let ink = if self.handwriting { self.ink_text.as_str() } else { "" };
            return format!("{}{}{ink}", super::thor_page::ask_label(ask), self.ask_text);
        }
        if let Some(name) = self.tell.as_deref() {
            return format!("Tell: {name}");
        }
        if search {
            if self.finding() {
                return format!("Find: {}", self.chat.query);
            }
            return format!("Search: {}", self.search);
        }
        let body = w.map(|world| preview_body(&world.chat_input).to_string()).unwrap_or_default();
        let channel = CHANNELS.get(self.channel as usize).copied().unwrap_or("Say");
        let ink = if self.handwriting { self.ink_text.as_str() } else { "" };
        let note = if self.ink_note.is_empty() { String::new() } else { format!("  {}", self.ink_note) };
        format!("{channel}: {body}{ink}{note}")
    }

    fn wiki_page(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        external: bool,
    ) {
        self.links = quest_titles(w);
        let placed = thor_logic::wiki_layout(layout, self.links.len(), self.search_on, external);
        let mid = |r: [f32; 4]| r[1] + (r[3] - 16.0) / 2.0;
        if placed.search[3] >= 1.0 {
            gu.plain_frame(placed.search[0], placed.search[1], placed.search[2], placed.search[3]);
            let shown = if self.search.is_empty() { "Search".to_string() } else { self.search.clone() };
            let room = match placed.banner {
                Some(b) if (b[1] - placed.search[1]).abs() < 1.0 => (b[0] - placed.search[0] - 8.0).max(4.0),
                _ => placed.search[2] - 12.0,
            };
            gu.companion_text(
                &tail(gu, &shown, room),
                placed.search[0] + 6.0,
                mid(placed.search),
                0,
                if self.search.is_empty() { GREY } else { WHITE },
            );
            self.hits.push((placed.search, Kind::Search));
        }
        if placed.back[3] >= 1.0 {
            self.button(gu, placed.back, "<", Kind::WikiBack);
            self.button(gu, placed.forward, ">", Kind::WikiFwd);
            self.button(gu, placed.home, "Home", Kind::WikiHome);
            self.button(gu, placed.go, "Go", Kind::WikiGo);
        }
        for (i, r) in placed.links.iter().enumerate() {
            if i >= self.links.len() {
                break;
            }
            let label = fit_label(gu, &self.links[i], r[2] - 8.0);
            self.key_face(gu, *r, &label, Kind::Quest(i as u8), YELLOW);
        }
        self.web = placed.web;
        if let Some(band) = placed.keys {
            self.keys_page(gu, w, layout, band, true);
        }
        if let Some(b) = placed.banner {
            gu.companion_text("External site", b[0] + 4.0, mid(b), 0, YELLOW);
        }
    }

    fn help_window(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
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
        self.help_rows = rows.max(1);
        self.help_pages = pages;
        let card = thor_logic::help_frame(layout.body, layout.target, rows);
        let [x, y, fw, fh] = card;
        // The card is drawn last. This hit sits under Close and the page buttons, and above the tab bar.
        self.hits.push((card, Kind::List));
        gu.parts().0.set_clip(Some(card));
        gu.plain_frame(x, y, fw, fh);
        let icon = self.cache_icon(gu, Some(cache.as_ref() as &dyn ItemInfo), id);
        iteminfo::draw(gu, &info, self.help_page, icon.as_deref(), x, y);
        let bh = layout.target.min(fh).max(1.0);
        let bw = bh.min(fw);
        let close_h = (bh * 0.85).min((fh - 4.0).max(1.0));
        let close = [(x + fw - bw - 2.0).max(x), y + 2.0, bw, close_h];
        self.button(gu, close, "x", Kind::Close);
        if pages > 1 {
            let by = (y + fh - bh).max(y);
            self.button(gu, [x + 4.0, by, bw, close_h], "<", Kind::Page(-1));
            let next_x = x + bw + 8.0;
            if next_x + bw <= x + fw + 0.4 {
                self.button(gu, [next_x, by, bw, close_h], ">", Kind::Page(1));
            }
        }
        gu.parts().0.set_clip(None);
    }

    fn button(&mut self, gu: &mut GameUi, r: [f32; 4], label: &str, kind: Kind) {
        self.key_face(gu, r, label, kind, WHITE);
    }

    fn key_face(&mut self, gu: &mut GameUi, r: [f32; 4], label: &str, kind: Kind, ink: [u8; 4]) {
        // A plain retail-coloured box. The 9-slice frame's edge pieces are a fixed 24 units wide,
        // so on a key they draw as short dashes above and below the label.
        let fill = [0.10, 0.12, 0.18, 0.94];
        let edge = [0.72, 0.68, 0.55, 1.0];
        gu.rect(r[0], r[1], r[2].max(1.0), r[3].max(1.0), fill);
        let b = 1.0;
        gu.rect(r[0], r[1], r[2].max(1.0), b, edge);
        gu.rect(r[0], r[1] + r[3] - b, r[2].max(1.0), b, edge);
        gu.rect(r[0], r[1], b, r[3].max(1.0), edge);
        gu.rect(r[0] + r[2] - b, r[1], b, r[3].max(1.0), edge);
        // While swiping, the key under the finger. Otherwise the key that is held.
        let hot = if self.swiping { self.under == Some(kind) } else { self.press == Some(kind) };
        if hot {
            gu.rect(r[0] + 2.0, r[1] + 2.0, (r[2] - 4.0).max(1.0), (r[3] - 4.0).max(1.0), [1.0, 0.92, 0.55, 0.28]);
        }
        let y = r[1] + (r[3] - 16.0) / 2.0;
        let room = (r[2] - 8.0).max(1.0);
        let tw = gu.text_width(label);
        let scale = if tw > room && tw > 1.0 { (room / tw).clamp(0.5, 1.0) } else { 1.0 };
        gu.companion_text_scaled(label, r[0] + r[2] / 2.0, y, 1, ink, scale);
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

    /// The mark steppers open on the character's level, two below and two above.
    pub(super) fn ensure_band(&mut self, w: Option<&super::World>) {
        if self.camp_band {
            return;
        }
        let Some(world) = w else { return };
        // Wait until a level actually arrives. Locking in 1 before the stats packet would stick.
        let level = world
            .stats
            .as_ref()
            .map(|s| s.main.1)
            .filter(|l| *l > 0)
            .or_else(|| world.party.party().find(|m| m.id == world.my_id).map(|m| m.jobs[1]))
            .filter(|l| *l > 0);
        let Some(level) = level else { return };
        (self.camp_lo, self.camp_hi) = super::thor_page::band_for(level);
        self.camp_band = true;
    }

    /// Camp JSON and GM system lines that arrived since the last frame. True when the page changed.
    pub(super) fn pull_inbox(&mut self) -> bool {
        let (camp, gm) = super::thor_page::take_mail();
        let mut changed = false;
        let mut ops = Vec::new();
        for line in camp {
            if super::thor_page::apply_camp(&mut self.camp, &line) {
                changed = true;
                ops.extend(super::thor_page::reply_op(&line));
            }
        }
        if !ops.is_empty() {
            self.fire_refresh(&ops, std::time::Instant::now());
        }
        if !gm.is_empty() {
            self.gm_lines.extend(gm);
            let extra = self.gm_lines.len().saturating_sub(6);
            if extra > 0 {
                self.gm_lines.drain(..extra);
            }
            changed = true;
        }
        changed
    }

    fn name_for(&self, w: Option<&super::World>) -> String {
        if !self.picked.is_empty() {
            return self.picked.clone();
        }
        w.and_then(target_name).unwrap_or_default()
    }

    fn open_ask(&mut self, w: Option<&mut super::World>, ask: super::thor_page::Ask, prefill: String) {
        // A prompt already open: the word handwritten for it goes on into this one (below), and this one returns
        // to the page the first was opened from.
        let over = self.ask.is_some();
        let carried = if over { self.ink_text.trim().to_string() } else { String::new() };
        if !over {
            self.ask_from = self.tab;
        }
        // A finished word belongs to the chat line. Commit it before the prompt can take the pad.
        self.keep_chat_word(w);
        self.close_chip_menu();
        self.ask = Some(ask);
        self.ask_text = prefill;
        if super::thor_page::picker_ask(ask) {
            self.scroll = 0.0;
        }
        if !carried.is_empty() {
            // In place of the prefill, as far as this prompt takes it (an id prompt keeps digits only).
            let prefill = std::mem::take(&mut self.ask_text);
            for ch in carried.chars() {
                self.push_ask(ch);
            }
            if self.ask_text.is_empty() {
                self.ask_text = prefill;
            }
        }
        self.write = false;
        self.search_on = false;
        self.tell = None;
        self.discard_swipe();
        self.tab = 4;
        // The page changes: later taps in this batch must not hit the GM/Camps buttons.
        self.hits_stale = true;
    }

    /// Puts a recognised word on the chat line. A stroke that has not finished is cancelled, so it
    /// cannot fall into the prompt. A word the line cannot take yet is kept until the prompt closes.
    /// With a prompt already up the word was written for that prompt, and goes there.
    fn keep_chat_word(&mut self, w: Option<&mut super::World>) {
        if !self.ink_text.is_empty() {
            if self.ask.is_some() {
                self.take_ink_for_ask();
                return;
            }
            let placed = matches!(self.commit_ink(w, false), InkCommit::Done) && self.ink_text.is_empty();
            if !placed {
                let word = std::mem::take(&mut self.ink_text);
                park_word(&mut self.chat_word, &word);
                self.live_from = 0;
                self.clear_pad();
            }
            return;
        }
        // No finished word. A stroke still being recognised is not the prompt's text.
        self.clear_ink();
    }

    /// The prompt is gone. The word that was waiting for the chat line is back on the pad, ahead of
    /// anything written since.
    fn restore_chat_word(&mut self) {
        if self.chat_word.is_empty() {
            return;
        }
        let later = std::mem::take(&mut self.ink_text);
        self.ink_text = std::mem::take(&mut self.chat_word);
        park_word(&mut self.ink_text, &later);
        self.live_from = 0;
        self.ink_wait = false;
        // ink_drop / ink_hold stay: a result for the strokes cancelled at open must not replace the word.
    }

    /// A stroke is still on its way into a word. Enter waits, the same as it does for chat.
    fn ask_ink_pending(&self) -> bool {
        if !self.handwriting {
            return false;
        }
        self.ink_wait || self.inking || (!self.strokes.is_empty() && self.ink_text.is_empty() && !self.ink_drop)
    }

    /// A recognised word joins the open prompt. It does not stay around to land in chat later.
    fn take_ink_for_ask(&mut self) {
        if self.ask.is_none() {
            return;
        }
        let text = std::mem::take(&mut self.ink_text);
        for ch in text.chars() {
            self.push_ask(ch);
        }
        self.live_from = 0;
        self.ink_wait = false;
        self.clear_pad();
        self.swipe_hold.clear();
        self.clear_swipe_offer();
    }

    fn keep_ask(&mut self) {
        if self.ask.is_some() {
            if self.ask_ink_pending() {
                // The stroke never finished. Drop it so a later chat commit cannot take it.
                self.ink_text.clear();
                self.live_from = 0;
                self.clear_pad();
            } else {
                self.take_ink_for_ask();
            }
        }
        let Some(ask) = self.ask.take() else {
            self.restore_chat_word();
            return;
        };
        let text = std::mem::take(&mut self.ask_text);
        if ask == super::thor_page::Ask::CampName {
            self.camp_name = text.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        self.restore_chat_word();
    }

    fn push_ask(&mut self, ch: char) {
        let Some(ask) = self.ask else { return };
        if super::thor_page::id_ask(ask) {
            if ch.is_ascii_digit() && self.ask_text.len() < 10 {
                self.ask_text.push(ch);
            }
            return;
        }
        if ch.is_control() || self.ask_text.chars().count() >= 32 {
            return;
        }
        self.ask_text.push(ch);
        if self.ask.is_some_and(super::thor_page::picker_ask) {
            self.scroll = 0.0;
        }
    }

    fn note_sent_name(&mut self, line: &str) {
        let rest = line.strip_prefix("!goto ").or_else(|| line.strip_prefix("!bring "));
        if let Some(name) = rest {
            let name = name.trim();
            super::thor_page::remember_name(&mut self.gm_names, name);
            self.picked = name.to_string();
        }
    }

    fn send_lines(&mut self, w: Option<&mut super::World>, lines: &[String], listen: bool) {
        let Some(world) = w else {
            self.camp.status = "Commands send once you are in game.".into();
            if listen {
                self.gm_lines.clear();
                self.gm_lines.push("Commands send once you are in game.".into());
            }
            return;
        };
        self.enqueue(lines, listen);
        self.pump(world, std::time::Instant::now());
    }

    /// Puts commands ahead of a refresh that is already waiting, and does not queue that refresh twice.
    /// The listen flag stays on the command until that line is actually sent.
    fn enqueue(&mut self, lines: &[String], listen: bool) {
        super::thor_page::enqueue_says(&mut self.queued, lines, listen);
    }

    /// One say when the chat gate is free, no sub-target prompt is up and the player isn't typing
    /// (an open chat line holds the queue and the page says so).
    /// What happened comes from textcmd itself (`Said`): sent leaves the queue, a full gate retries
    /// at most three times, a blocked line is dropped at once, a handled one is never sent again.
    fn pump(&mut self, world: &mut super::World, now: std::time::Instant) -> bool {
        if self.say_hold.is_some_and(|t| now < t) {
            return false;
        }
        // Only a line with words in it holds the queue (the player's Enter could lose the gate slot). An open
        // line that is just a channel prefix ('/party ') is put back around the say, chat mode included.
        let holding = world.typing && !preview_body(&world.chat_input).trim().is_empty();
        let open = super::thor_page::pump_open(chat_ready(world, now), super::target::sub_up(world), holding);
        if !self.queued.is_empty() && holding && self.camp.status != WAIT_TYPING {
            // Say why nothing goes out yet; the queue resumes when the line is sent or closed.
            self.camp.status = WAIT_TYPING.to_string();
        }
        if self.queued.is_empty() || !open {
            return false;
        }
        if self.camp.status == WAIT_TYPING {
            self.camp.status.clear();
        }
        let line = self.queued[0].line.clone();
        let listen = self.queued[0].listen;
        let tries = self.queued[0].tries;
        let said = say_through_textcmd(world, &line);
        let step = super::thor_page::on_say(&line, listen, tries, said);
        if step.retry {
            self.queued[0].tries = tries.saturating_add(1);
            self.say_hold = Some(now + std::time::Duration::from_secs(1));
            return false;
        }
        self.queued.remove(0);
        self.say_hold = None;
        if step.give_up {
            let msg = super::thor_page::couldnt_send(&line);
            self.camp.status = msg.clone();
            if listen {
                self.gm_lines.push(msg);
                let extra = self.gm_lines.len().saturating_sub(6);
                if extra > 0 {
                    self.gm_lines.drain(..extra);
                }
            }
            return true;
        }
        self.after_send(&line, step, now);
        true
    }

    /// Bookkeeping once a queued line has left: a sent list replaces the spots and drops any armed
    /// refresh (it is that refresh), a sent camp action waits for its own reply.
    fn after_send(&mut self, line: &str, step: super::thor_page::SayStep, now: std::time::Instant) {
        if step.fresh {
            self.camp.fresh = true;
            self.refresh_wait = None;
        }
        if step.arm {
            self.gm_lines.clear();
            super::thor_page::arm_gm_listen();
        }
        if step.sent
            && let Some(op) = super::thor_page::camp_action(line)
        {
            self.refresh_wait = Some(super::thor_page::arm_refresh(now, op));
        }
    }

    /// Queues the one list refresh when its BC reply has arrived, or when the wait has run out.
    fn fire_refresh(&mut self, reply_ops: &[String], now: std::time::Instant) -> bool {
        if !super::thor_page::take_refresh(&mut self.refresh_wait, reply_ops, now) {
            return false;
        }
        #[cfg(feature = "dev-tools")]
        {
            self.enqueue(&[super::thor_page::REFRESH.to_string()], false);
            return true;
        }
        #[cfg(not(feature = "dev-tools"))]
        false
    }

    /// Sends the next queued line once the chat gate will take it. Called every frame, including idle ones.
    pub(super) fn flush_camp(&mut self, w: Option<&mut super::World>, now: std::time::Instant) -> bool {
        let Some(world) = w else { return false };
        self.fire_refresh(&[], now);
        self.pump(world, now)
    }

    fn press_gm(&mut self, w: Option<&mut super::World>, id: u8) {
        let out = super::thor_page::press_gm(id, self.pending.clone(), self.speed, self.weather);
        self.pending = out.pending;
        self.speed = out.speed;
        self.weather = out.weather;
        if let Some(ask) = out.ask {
            if let super::thor_page::Ask::Mobs { spawn } = ask {
                self.mob_spawn = spawn;
                self.zone_for_mob = false;
                if let Some(world) = w.as_deref() {
                    self.mob_zone = world.pos_zone;
                }
            }
            if matches!(ask, super::thor_page::Ask::Zones) {
                self.zone_for_mob = false;
            }
            let prefill = match ask {
                super::thor_page::Ask::CampName => self.camp_name.clone(),
                super::thor_page::Ask::Goto | super::thor_page::Ask::Bring => self.name_for(w.as_deref()),
                _ => String::new(),
            };
            self.open_ask(w, ask, prefill);
            return;
        }
        if let Some(line) = out.line {
            self.note_sent_name(&line);
            self.send_lines(w, &[line], out.listen);
        }
    }

    #[cfg(feature = "dev-tools")]
    fn press_camp(&mut self, w: Option<&mut super::World>, id: u8) {
        let out = super::thor_page::press_camp(id, self.pending.clone(), self.camp_lo, self.camp_hi, &self.camp_name);
        self.camp_lo = out.lo;
        self.camp_hi = out.hi;
        self.pending = out.pending;
        if out.ask {
            self.open_ask(w, super::thor_page::Ask::CampName, self.camp_name.clone());
            return;
        }
        if !out.lines.is_empty() {
            self.send_lines(w, &out.lines, false);
        }
    }

    /// A slot a finger or the pad can still press. Its id stays put until that press has happened.
    fn slot_pinned(&self, slot: u8) -> bool {
        if matches!(self.focus, Some(super::thor_focus::Wid::Spot(s, _)) if s == slot) {
            return true;
        }
        self.hits.iter().any(|(_, k)| matches!(k, Kind::Spot(s, _) if *s == slot))
    }

    /// Ids that have left the list free their slots. A slot under a drawn button or the focus stays.
    fn reclaim_slots(&mut self) {
        #[cfg(test)]
        {
            self.reclaim_n = self.reclaim_n.saturating_add(1);
        }
        let live: std::collections::HashSet<String> = self.camp.spots.iter().map(|s| s.id.clone()).collect();
        for i in 0..self.spot_slots.len() {
            let id = self.spot_slots[i].clone();
            let gone = !id.is_empty() && !live.contains(&id);
            let pinned = self.slot_pinned(i as u8);
            if gone && !pinned {
                self.spot_slots[i].clear();
            }
        }
        while self.spot_slots.last().is_some_and(|s| s.is_empty()) {
            self.spot_slots.pop();
        }
    }

    fn slot_for(&mut self, id: &str) -> Option<u8> {
        if let Some(i) = self.spot_slots.iter().position(|s| s == id) {
            return u8::try_from(i).ok();
        }
        if let Some(i) = self.spot_slots.iter().position(|s| s.is_empty()) {
            self.spot_slots[i] = id.to_string();
            return u8::try_from(i).ok();
        }
        if self.spot_slots.len() >= 255 {
            return None;
        }
        self.spot_slots.push(id.to_string());
        u8::try_from(self.spot_slots.len() - 1).ok()
    }

    fn spot_hits(&mut self) -> Vec<super::thor_page::SpotHit> {
        self.reclaim_slots();
        let rows: Vec<(String, bool)> =
            self.camp.spots.iter().take(255).map(|s| (s.id.clone(), s.kind == "gm")).collect();
        let mut out = Vec::new();
        for (id, gm) in rows {
            if let Some(slot) = self.slot_for(&id) {
                out.push(super::thor_page::SpotHit { slot, gm });
            }
        }
        out
    }

    fn spot_labels(&self, spot: &super::thor_page::Spot) -> Vec<(u8, String)> {
        let toggle = if spot.on { "Off" } else { "On" };
        let mut out = vec![(0u8, toggle.to_string())];
        if spot.kind != "gm" {
            return out;
        }
        let remove = if matches!(&self.pending, Some(super::thor_page::Pending::Remove(id)) if id == &spot.id) {
            "Confirm"
        } else {
            "Remove"
        };
        out.push((1, "R−".into()));
        out.push((2, "R+".into()));
        out.push((3, remove.into()));
        out
    }

    #[cfg(feature = "dev-tools")]
    fn press_spot(&mut self, w: Option<&mut super::World>, slot: u8, action: u8) {
        let Some(spot) = super::thor_page::spot_by_slot(&self.spot_slots, &self.camp.spots, slot).cloned() else {
            return;
        };
        if !super::thor_page::spot_command_allowed(&spot.kind, action) {
            return;
        }
        let out = super::thor_page::press_spot(action, &spot, self.pending.clone());
        self.pending = out.pending;
        if !out.lines.is_empty() {
            self.send_lines(w, &out.lines, false);
        }
    }

    fn pick_name(&mut self, i: u8) {
        let Some(name) = self.gm_names.get(i as usize).cloned() else { return };
        self.picked = name.clone();
        if matches!(self.pending, Some(super::thor_page::Pending::Bring(_))) {
            self.pending = Some(super::thor_page::Pending::Bring(name));
        }
    }

    fn gm_label(&self, id: u8, plain: &str) -> String {
        let hot = match (id, &self.pending) {
            (5, Some(super::thor_page::Pending::Bring(_))) => true,
            (7, Some(super::thor_page::Pending::Spawn(_))) => true,
            (8, Some(super::thor_page::Pending::Zone(_))) => true,
            (9, Some(super::thor_page::Pending::Maps)) => true,
            (14, Some(super::thor_page::Pending::Weather(n))) if *n == self.weather => true,
            _ => false,
        };
        if hot { format!("Confirm {plain}") } else { plain.to_string() }
    }

    fn picker_open(&self) -> bool {
        self.ask.is_some_and(super::thor_page::picker_ask)
    }

    fn show_zone_button(&self) -> bool {
        matches!(self.ask, Some(super::thor_page::Ask::Mobs { .. }))
    }

    fn pick_choices(&self, w: Option<&super::World>) -> Vec<PickChoice> {
        let q = self.ask_text.as_str();
        match self.ask {
            Some(super::thor_page::Ask::Zones) => {
                let Some(cat) = super::gmdata::catalog() else { return Vec::new() };
                cat.zones_matching(q)
                    .into_iter()
                    .map(|z| PickChoice { label: z.name.clone(), nm: false, act: PickAct::Zone(z.id) })
                    .collect()
            }
            Some(super::thor_page::Ask::Mobs { spawn }) => {
                let Some(cat) = super::gmdata::catalog() else { return Vec::new() };
                let up = |id: u32| w.is_some_and(|world| world.entities.contains_key(&id));
                cat.mobs_in(self.mob_zone, q)
                    .into_iter()
                    .filter_map(|m| {
                        let id = super::gmdata::pick_id(&m.ids, &up)?;
                        let level = super::gmdata::level_span(m.lo, m.hi);
                        let label =
                            if m.nm { format!("NM  {}  {level}", m.name) } else { format!("{}  {level}", m.name) };
                        Some(PickChoice { label, nm: m.nm, act: PickAct::Mob { spawn, id } })
                    })
                    .collect()
            }
            Some(super::thor_page::Ask::Names { bring }) => {
                let names = w.map(people_here).unwrap_or_default();
                super::gmdata::filter_names(&names, q)
                    .into_iter()
                    .map(|name| PickChoice { label: name.clone(), nm: false, act: PickAct::Name { bring, name } })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn choose_pick(&mut self, mut w: Option<&mut super::World>, index: usize) -> bool {
        let choices = self.pick_choices(w.as_deref());
        let Some(choice) = choices.get(index) else { return false };
        match &choice.act {
            PickAct::Zone(id) => {
                let id = *id;
                if self.zone_for_mob {
                    self.mob_zone = id;
                    self.zone_for_mob = false;
                    self.ask = Some(super::thor_page::Ask::Mobs { spawn: self.mob_spawn });
                    self.ask_text.clear();
                    self.scroll = 0.0;
                    self.hits_stale = true;
                } else {
                    let line = super::thor_page::zone_command(id);
                    self.close_picker();
                    self.send_lines(w.as_deref_mut(), &[line], true);
                }
            }
            PickAct::Mob { spawn, id } => {
                let line =
                    if *spawn { super::thor_page::spawn_command(*id) } else { super::thor_page::gotoid_command(*id) };
                self.close_picker();
                self.send_lines(w.as_deref_mut(), &[line], true);
            }
            PickAct::Name { bring, name } => {
                let name = name.clone();
                if *bring {
                    super::thor_page::remember_name(&mut self.gm_names, &name);
                    self.picked = name.clone();
                    self.pending = Some(super::thor_page::Pending::Bring(name));
                    self.close_picker();
                } else {
                    let line = super::thor_page::goto_command(&name);
                    self.close_picker();
                    self.note_sent_name(&line);
                    self.send_lines(w.as_deref_mut(), &[line], true);
                }
            }
        }
        true
    }

    fn close_picker(&mut self) {
        self.ask = None;
        self.ask_text.clear();
        self.zone_for_mob = false;
        self.tab = self.ask_from;
        self.scroll = 0.0;
        self.hits_stale = true;
        self.restore_chat_word();
        self.discard_swipe();
    }

    fn picker_back(&mut self) {
        if self.zone_for_mob {
            self.zone_for_mob = false;
            self.ask = Some(super::thor_page::Ask::Mobs { spawn: self.mob_spawn });
            self.ask_text.clear();
            self.scroll = 0.0;
            self.hits_stale = true;
            return;
        }
        self.close_picker();
    }

    fn open_zone_for_mobs(&mut self) {
        self.zone_for_mob = true;
        self.ask = Some(super::thor_page::Ask::Zones);
        self.ask_text.clear();
        self.scroll = 0.0;
        self.hits_stale = true;
    }

    fn picker_fallback(&mut self) {
        let Some(ask) = self.ask else { return };
        let Some(next) = super::thor_page::picker_fallback(ask) else { return };
        self.zone_for_mob = false;
        self.ask = Some(next);
        self.ask_text.clear();
        self.scroll = 0.0;
        self.hits_stale = true;
    }

    fn picker_touch(
        &mut self,
        p: [f32; 2],
        layout: &thor_logic::ScreenLayout,
        w: Option<&super::World>,
    ) -> Option<Kind> {
        let area = if self.ink_on() { thor_logic::key_mode_row(layout).2 } else { layout.body };
        let split = thor_logic::picker_split(area, layout.target, layout.gap, self.show_zone_button());
        if split.zone[3] > 1.0 && in_rect(p, split.zone) {
            return Some(Kind::GmZone);
        }
        if in_rect(p, split.back) {
            return Some(Kind::GmBack);
        }
        if in_rect(p, split.fallback) {
            return Some(Kind::GmFallback);
        }
        if in_rect(p, split.list) {
            let choices = self.pick_choices(w);
            let row_h = layout.target.max(1.0);
            let start = (self.scroll / row_h).floor() as usize;
            let mut y = split.list[1] - (self.scroll % row_h);
            for i in start..choices.len() {
                let r = [split.list[0], y, split.list[2], row_h - 1.0];
                if in_rect(p, r) {
                    return u16::try_from(i).ok().map(Kind::GmRow);
                }
                y += row_h;
                if y > split.list[1] + split.list[3] {
                    break;
                }
            }
            return Some(Kind::List);
        }
        if in_rect(p, split.keys) {
            let placed = thor_logic::keys_layout(layout, split.keys, true, self.sym, 0);
            let scroll = self.key_scroll;
            for (id, r) in placed.visible(scroll) {
                if in_rect(p, r) {
                    return Some(key_kind(id, self.shift || self.caps));
                }
            }
        }
        None
    }

    fn paint_picker(
        &mut self,
        gu: &mut GameUi,
        w: Option<&super::World>,
        layout: &thor_logic::ScreenLayout,
        split: &thor_logic::PickerSplit,
    ) {
        let choices = self.pick_choices(w);
        if split.zone[3] > 1.0 {
            let name = super::gmdata::catalog().and_then(|c| c.zone_name(self.mob_zone)).unwrap_or("this zone");
            let label = format!("Zone  {name}");
            self.button(gu, split.zone, &fit_label(gu, &label, split.zone[2] - 8.0), Kind::GmZone);
        }
        self.hits.push((split.list, Kind::List));
        gu.parts().0.set_clip(Some(split.list));
        let row_h = layout.target.max(1.0);
        self.page_max = (choices.len() as f32 * row_h - split.list[3]).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
        if choices.is_empty() {
            let msg = match self.ask {
                Some(super::thor_page::Ask::Names { .. }) if w.is_none() => "Names are here once you are in game.",
                Some(super::thor_page::Ask::Names { .. }) => "No one in this zone.",
                _ if super::gmdata::catalog().is_none() => super::gmdata::MISSING,
                _ => "No matches.",
            };
            gu.companion_text(msg, split.list[0] + 4.0, split.list[1] + 4.0, 0, GREY);
        } else {
            let start = (self.scroll / row_h).floor() as usize;
            let mut y = split.list[1] - (self.scroll % row_h);
            let bottom = split.list[1] + split.list[3];
            for (i, choice) in choices.iter().enumerate().skip(start) {
                if y >= bottom {
                    break;
                }
                let r = [split.list[0], y, split.list[2], row_h - 1.0];
                let top = r[1].max(split.list[1]);
                let hit = [r[0], top, r[2], (r[1] + r[3]).min(bottom) - top];
                if hit[3] > 1.0 {
                    if let Ok(id) = u16::try_from(i) {
                        self.hits.push((hit, Kind::GmRow(id)));
                    }
                }
                if r[1] + 4.0 < bottom && r[1] + row_h > split.list[1] {
                    let ink = if choice.nm { YELLOW } else { WHITE };
                    let text_y = r[1] + (row_h - 16.0).max(0.0) / 2.0;
                    gu.companion_text(&fit_label(gu, &choice.label, r[2] - 8.0), r[0] + 4.0, text_y, 0, ink);
                }
                y += row_h;
            }
        }
        gu.parts().0.set_clip(None);
        self.button(gu, split.back, "Back", Kind::GmBack);
        let fallback =
            if matches!(self.ask, Some(super::thor_page::Ask::Names { .. })) { "Type a name" } else { "Type an id" };
        self.button(gu, split.fallback, fallback, Kind::GmFallback);
    }

    fn menu_touch(&self, p: [f32; 2], layout: &thor_logic::ScreenLayout, w: Option<&super::World>) -> Option<Kind> {
        if !self.companion_up {
            return None;
        }
        let prompt = w?.gmtell.open.as_ref()?;
        let split = thor_logic::menu_split(layout.body, layout.target, layout.gap, prompt.options.len());
        if in_rect(p, split.back) {
            return Some(Kind::MenuBack);
        }
        for (i, r) in split.rows.iter().enumerate() {
            let Some(hit) = menu_hit(split.list, menu_shown(*r, self.gm_menu_scroll)) else { continue };
            if in_rect(p, hit) {
                return u8::try_from(i).ok().map(Kind::MenuPick);
            }
        }
        if in_rect(p, layout.body) {
            return Some(Kind::List);
        }
        None
    }

    fn paint_gm_menu(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let Some(world) = w else { return };
        let Some(prompt) = world.gmtell.open.as_ref() else { return };
        let title = prompt.question.clone();
        let options = prompt.options.clone();
        let cursor = prompt.cursor.min(options.len().saturating_sub(1));
        let split = thor_logic::menu_split(layout.body, layout.target, layout.gap, options.len());
        let content_bottom = split.rows.last().map(|r| r[1] + r[3]).unwrap_or(split.list[1]);
        let max = (content_bottom - (split.list[1] + split.list[3])).max(0.0);
        self.gm_menu_max = max;
        if self.gm_menu_cursor != cursor {
            self.gm_menu_cursor = cursor;
            if let Some(row) = split.rows.get(cursor) {
                let top = row[1] - split.list[1];
                let bot = top + row[3];
                if top < self.gm_menu_scroll {
                    self.gm_menu_scroll = top;
                } else if bot > self.gm_menu_scroll + split.list[3] {
                    self.gm_menu_scroll = bot - split.list[3];
                }
            }
        }
        self.gm_menu_scroll = self.gm_menu_scroll.clamp(0.0, max);
        if let Ok(id) = u8::try_from(cursor) {
            self.focus = Some(super::thor_focus::Wid::Prompt(id));
        }
        gu.rect(layout.body[0], layout.body[1], layout.body[2], layout.body[3], [0.05, 0.04, 0.03, 0.92]);
        gu.companion_text(
            &fit_label(gu, &title, split.title[2] - 8.0),
            split.title[0] + 4.0,
            split.title[1] + 4.0,
            0,
            YELLOW,
        );
        gu.parts().0.set_clip(Some(split.list));
        for (i, (r, label)) in split.rows.iter().zip(options.iter()).enumerate() {
            let shown = menu_shown(*r, self.gm_menu_scroll);
            if menu_hit(split.list, shown).is_none() {
                continue;
            }
            if let Ok(id) = u8::try_from(i) {
                let ink = if i == cursor { YELLOW } else { WHITE };
                self.key_face(gu, shown, &fit_label(gu, label, shown[2] - 8.0), Kind::MenuPick(id), ink);
            }
        }
        gu.parts().0.set_clip(None);
        self.button(gu, split.back, "Back", Kind::MenuBack);
    }

    /// The companion is showing a server menu. A drag scrolls it; closing the prompt drops the scroll.
    fn note_server_menu(&mut self, w: Option<&super::World>) {
        let n = w.and_then(|world| world.gmtell.open.as_ref().map(|p| p.options.len())).unwrap_or(0);
        let up = self.companion_up && n > 0;
        if !up {
            self.server_menu = false;
            self.gm_menu_n = 0;
            self.gm_menu_scroll = 0.0;
            self.gm_menu_max = 0.0;
            self.gm_menu_cursor = usize::MAX;
            return;
        }
        if self.gm_menu_n != n {
            self.gm_menu_scroll = 0.0;
            self.gm_menu_cursor = usize::MAX;
            self.gm_menu_n = n;
        }
        self.server_menu = true;
        self.web_focus = false;
    }

    /// Pad edges while the server menu covers the page. The same answers as the top-screen window.
    fn menu_pad(&mut self, c: super::thor_focus::Cmd, w: Option<&mut super::World>, dt: f32) {
        use super::thor_focus::{Cmd, Dir};
        match c {
            Cmd::Move(Dir::Up) => self.menu_key(w, egui::Key::ArrowUp),
            Cmd::Move(Dir::Down) => self.menu_key(w, egui::Key::ArrowDown),
            Cmd::Activate | Cmd::Send => self.menu_key(w, egui::Key::Enter),
            Cmd::Back => self.menu_key(w, egui::Key::Escape),
            Cmd::Scroll(_, ry) => {
                let dy = -ry * 180.0 * dt;
                self.gm_menu_scroll = (self.gm_menu_scroll + dy).clamp(0.0, self.gm_menu_max);
            }
            _ => {}
        }
    }

    fn menu_key(&mut self, w: Option<&mut super::World>, key: egui::Key) {
        let Some(world) = w else { return };
        super::gmtell::key(world, key);
        if let Some(p) = world.gmtell.open.as_ref() {
            self.server_menu = true;
            self.gm_menu_n = p.options.len();
            if let Ok(id) = u8::try_from(p.cursor) {
                self.focus = Some(super::thor_focus::Wid::Prompt(id));
            }
        } else {
            self.server_menu = false;
            self.gm_menu_n = 0;
            self.gm_menu_scroll = 0.0;
            self.gm_menu_max = 0.0;
            self.gm_menu_cursor = usize::MAX;
        }
    }

    fn gm_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        let body = layout.body;
        let t = layout.target;
        let gap = layout.gap;
        let box_h = (t * 2.4).min(body[3] * 0.4).max(t.min(body[3]));
        let view_h = (body[3] - box_h - gap).max(1.0);
        let view = [body[0], body[1], body[2], view_h];
        let status = [body[0], body[1] + view_h + gap, body[2], (body[3] - view_h - gap).max(1.0)];
        self.hits.push((view, Kind::List));
        gu.parts().0.set_clip(Some(view));
        let scroll = self.scroll;
        let mut cy = 0.0_f32;
        let target = w.and_then(target_name);
        let using = if self.picked.is_empty() { target.clone().unwrap_or_default() } else { self.picked.clone() };
        let head = if using.is_empty() {
            "No name picked".to_string()
        } else if target.as_deref() == Some(using.as_str()) {
            format!("Target  {using}")
        } else {
            format!("Name  {using}")
        };
        if row_in(view, cy, t, scroll) {
            let y = view[1] + cy - scroll + (t - 16.0).max(0.0) / 2.0;
            let ink = if using.is_empty() { GREY } else { YELLOW };
            gu.companion_text(&fit_label(gu, &head, view[2] - 8.0), view[0] + 4.0, y, 0, ink);
        }
        cy += t;
        if !self.gm_names.is_empty() {
            let names = self.gm_names.clone();
            let n = names.len().min(6);
            let bw = ((view[2] - gap * (n.saturating_sub(1) as f32)) / n as f32).max(1.0);
            for i in 0..n {
                if row_in(view, cy, t, scroll) {
                    let r = [view[0] + i as f32 * (bw + gap), view[1] + cy - scroll, bw.min(view[2]), t];
                    let label = fit_label(gu, &names[i], r[2] - 6.0);
                    self.key_face(gu, r, &label, Kind::Pick(i as u8), WHITE);
                }
            }
            cy += t + gap;
        }
        let specs = [
            (0u8, "Pos"),
            (1, "Time"),
            (2, "Hide"),
            (3, "God mode"),
            (4, "Goto"),
            (5, "Bring"),
            (6, "Goto id"),
            (7, "Spawn"),
            (8, "Zone"),
            (9, "All maps"),
            (14, "Weather"),
        ];
        let labels: Vec<(u8, String)> = specs.iter().map(|(id, plain)| (*id, self.gm_label(*id, plain))).collect();
        cy = self.flow_gm(gu, view, cy, scroll, t, gap, &labels);
        let speed = super::thor_page::speed_label(self.speed);
        cy = self.step_row(gu, view, cy, scroll, t, gap, "Speed", &speed, 10, 11);
        let sky = self.weather.to_string();
        cy = self.step_row(gu, view, cy, scroll, t, gap, "Sky", &sky, 12, 13);
        self.page_max = (cy - view[3]).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
        gu.parts().0.set_clip(None);
        gu.plain_frame(status[0], status[1], status[2], status[3]);
        let shown = self.gm_lines.iter().rev().take(2).cloned().collect::<Vec<_>>();
        if shown.is_empty() {
            gu.companion_text("Server replies show here.", status[0] + 4.0, status[1] + 4.0, 0, GREY);
        } else {
            for (i, line) in shown.iter().rev().enumerate() {
                let yy = status[1] + 4.0 + i as f32 * 16.0;
                if yy + 14.0 <= status[1] + status[3] {
                    gu.companion_text(&fit_label(gu, line, status[2] - 8.0), status[0] + 4.0, yy, 0, WHITE);
                }
            }
        }
    }

    fn flow_gm(
        &mut self,
        gu: &mut GameUi,
        view: [f32; 4],
        mut cy: f32,
        scroll: f32,
        t: f32,
        gap: f32,
        labels: &[(u8, String)],
    ) -> f32 {
        let bw = (t * 2.6).min(view[2]).max(t.min(view[2]));
        let mut x = view[0];
        for (id, label) in labels {
            if x > view[0] + 0.4 && x + bw > view[0] + view[2] + 0.4 {
                x = view[0];
                cy += t + gap;
            }
            if row_in(view, cy, t, scroll) {
                let r = [x, view[1] + cy - scroll, bw, t];
                self.button(gu, r, label, Kind::Gm(*id));
            }
            x += bw + gap;
        }
        cy + t + gap
    }

    fn step_row(
        &mut self,
        gu: &mut GameUi,
        view: [f32; 4],
        cy: f32,
        scroll: f32,
        t: f32,
        gap: f32,
        title: &str,
        value: &str,
        down: u8,
        up: u8,
    ) -> f32 {
        let bw = t.min(view[2]);
        if row_in(view, cy, t, scroll) {
            let y = view[1] + cy - scroll;
            self.button(gu, [view[0], y, bw, t], "−", Kind::Gm(down));
            let label = format!("{title} {value}");
            gu.companion_text(&label, view[0] + bw + gap, y + (t - 16.0).max(0.0) / 2.0, 0, WHITE);
            let x = (view[0] + view[2] - bw).max(view[0]);
            self.button(gu, [x, y, bw, t], "+", Kind::Gm(up));
        }
        cy + t + gap
    }

    #[cfg(feature = "dev-tools")]
    fn camps_page(&mut self, gu: &mut GameUi, w: Option<&super::World>, layout: &thor_logic::ScreenLayout) {
        self.ensure_band(w);
        let body = layout.body;
        let t = layout.target;
        let gap = layout.gap;
        let status_h = t.min(body[3]);
        let view_h = (body[3] - status_h - gap).max(1.0);
        let view = [body[0], body[1], body[2], view_h];
        let status = [body[0], body[1] + view_h + gap, body[2], (body[3] - view_h - gap).max(1.0)];
        self.hits.push((view, Kind::List));
        gu.parts().0.set_clip(Some(view));
        let scroll = self.scroll;
        let mut cy = 0.0_f32;
        let band = format!("Levels {}-{}", self.camp_lo, self.camp_hi);
        // Camps works only on a server with the lsb-bots module: the note sits beside the band when it fits whole,
        // else on its own row below it (camp_buttons is told, so the buttons' hits move with it).
        let band = fit_label(gu, &band, view[2] - 8.0);
        let needs = super::thor_page::CAMPS_NEEDS;
        let note_x = view[0] + 4.0 + gu.text_width(&band) + 12.0;
        let beside = view[0] + view[2] - 4.0 - note_x >= gu.text_width(needs);
        if self.camp_note_row == beside {
            self.camp_note_row = !beside;
            self.hits_stale = true;
        }
        if row_in(view, cy, t, scroll) {
            let y = view[1] + cy - scroll + (t - 16.0).max(0.0) / 2.0;
            gu.companion_text(&band, view[0] + 4.0, y, 0, YELLOW);
            if beside {
                gu.companion_text(needs, note_x, y, 0, GREY);
            }
        }
        cy += t;
        if !beside {
            if row_in(view, cy, t, scroll) {
                let y = view[1] + cy - scroll + (t - 16.0).max(0.0) / 2.0;
                gu.companion_text(&fit_label(gu, needs, view[2] - 8.0), view[0] + 4.0, y, 0, GREY);
            }
            cy += t;
        }
        let name = if self.camp_name.is_empty() { "Name".to_string() } else { self.camp_name.clone() };
        let header = [
            (0u8, "Refresh".to_string()),
            (1, "Mark here".to_string()),
            (2, "Lo −".to_string()),
            (3, "Lo +".to_string()),
            (4, "Hi −".to_string()),
            (5, "Hi +".to_string()),
            (6, name),
        ];
        cy = self.flow_camp(gu, view, cy, scroll, t, gap, &header);
        let spots = self.camp.spots.clone();
        let wide = view[2] >= t * 4.0 + gap * 3.0;
        self.reclaim_slots();
        for spot in spots.iter().take(255) {
            let Some(slot) = self.slot_for(&spot.id) else { continue };
            let dist = if spot.dist < 0.0 { "other zone".to_string() } else { format!("{:.0}y", spot.dist) };
            let line = format!(
                "{}  {}-{}  r{:.0}  {dist}  {}  {} bots  {}",
                spot.name,
                spot.lo,
                spot.hi,
                spot.r,
                super::thor_page::place(spot),
                spot.bots,
                if spot.on { "on" } else { "off" },
            );
            if row_in(view, cy, t, scroll) {
                let y = view[1] + cy - scroll + (t - 16.0).max(0.0) / 2.0;
                gu.companion_text(&fit_label(gu, &line, view[2] - 8.0), view[0] + 4.0, y, 0, WHITE);
            }
            cy += t;
            let actions = self.spot_labels(spot);
            if wide {
                let bw = ((view[2] - gap * 3.0) / 4.0).max(1.0);
                if row_in(view, cy, t, scroll) {
                    let y = view[1] + cy - scroll;
                    for (n, (action, label)) in actions.iter().enumerate() {
                        let r = [view[0] + n as f32 * (bw + gap), y, bw, t];
                        self.button(gu, r, label, Kind::Spot(slot, *action));
                    }
                }
                cy += t + gap;
            } else {
                let bw = ((view[2] - gap) / 2.0).max(1.0);
                for pair in actions.chunks(2) {
                    if row_in(view, cy, t, scroll) {
                        let y = view[1] + cy - scroll;
                        for (n, (action, label)) in pair.iter().enumerate() {
                            let r = [view[0] + n as f32 * (bw + gap), y, bw, t];
                            self.button(gu, r, label, Kind::Spot(slot, *action));
                        }
                    }
                    cy += t + gap;
                }
            }
        }
        if spots.is_empty() && row_in(view, cy, t, scroll) {
            let y = view[1] + cy - scroll + (t - 16.0).max(0.0) / 2.0;
            let empty = if w.is_none() { "Camps are here once you are in game." } else { "No spots yet." };
            gu.companion_text(empty, view[0] + 4.0, y, 0, GREY);
            cy += t;
        }
        self.page_max = (cy - view[3]).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.page_max);
        gu.parts().0.set_clip(None);
        let note = if self.camp.status.is_empty() { " " } else { self.camp.status.as_str() };
        gu.companion_text(
            &fit_label(gu, note, status[2] - 8.0),
            status[0] + 4.0,
            status[1] + (status[3] - 16.0).max(0.0) / 2.0,
            0,
            WHITE,
        );
    }

    fn flow_camp(
        &mut self,
        gu: &mut GameUi,
        view: [f32; 4],
        mut cy: f32,
        scroll: f32,
        t: f32,
        gap: f32,
        labels: &[(u8, String)],
    ) -> f32 {
        let bw = (t * 2.6).min(view[2]).max(t.min(view[2]));
        let mut x = view[0];
        for (id, label) in labels {
            if x > view[0] + 0.4 && x + bw > view[0] + view[2] + 0.4 {
                x = view[0];
                cy += t + gap;
            }
            if row_in(view, cy, t, scroll) {
                self.button(gu, [x, view[1] + cy - scroll, bw, t], label, Kind::Camp(*id));
            }
            x += bw + gap;
        }
        cy + t + gap
    }

    fn draw_camp_circles(
        &self,
        gu: &mut GameUi,
        zone: u16,
        pos: (f32, f32),
        region: &super::map::Region,
        area: [f32; 4],
        span: f32,
    ) {
        let s = super::minimap::px_per_unit(region);
        let circles =
            super::thor_page::map_circles(&self.camp.spots, zone, [pos.0, pos.1], s, area, span, self.map_pan);
        for (c, on) in circles {
            let fill = if on { [0.86, 0.68, 0.22, 0.16] } else { [0.55, 0.55, 0.55, 0.14] };
            let edge = if on { [0.92, 0.76, 0.30, 0.55] } else { [0.62, 0.62, 0.62, 0.45] };
            disc(gu, [c[0], c[1]], c[2], fill);
            ring(gu, [c[0], c[1]], c[2], 2.0, edge);
        }
    }
}

/// Adds a word to a parked one (space between), so a word already waiting is never replaced.
fn park_word(parked: &mut String, word: &str) {
    let word = word.trim();
    if word.is_empty() {
        return;
    }
    if !parked.is_empty() {
        parked.push(' ');
    }
    parked.push_str(word);
}

/// `textcmd::run` for a queued say, keeping what it decided: a mod's command (`lua.takes`), the typed
/// filters (`lua::filter_typed`), then `run_unfiltered` with the chat gate's answer from textcmd's
/// hook. Same steps and order as `run` in Typed mode. An open chat line (text, caret, typing) is
/// saved first and put back, so a mod reacting to the line cannot clear what the player is writing.
fn say_through_textcmd(world: &mut super::World, line: &str) -> super::thor_page::Said {
    let line = line.trim();
    let open_line = world.typing.then(|| (world.chat_input.clone(), world.chat_caret, world.chat_anchor));
    // textcmd's /say sets the chat mode (set_chat_mode, a one-shot prefix): the player's channel is put back.
    let mode = (world.chat_prefix.clone(), world.chat_mode, world.chat_prev.clone(), world.tell_name.clone());
    let taken = line.starts_with('/') && world.lua.takes(line);
    let said = if taken {
        world.lua.type_line(line);
        super::thor_page::said(true, line, None, None)
    } else {
        let filtered = super::lua::filter_typed(world, line);
        super::thor_page::take_chat_gate();
        if let Some(f) = filtered.as_deref() {
            super::textcmd::run_unfiltered(world, f, super::textcmd::Mode::Typed);
        }
        super::thor_page::said(false, line, filtered.as_deref(), super::thor_page::take_chat_gate())
    };
    if let Some((input, caret, anchor)) = open_line {
        (world.chat_input, world.chat_caret, world.chat_anchor) = (input, caret, anchor);
        world.typing = true;
    }
    (world.chat_prefix, world.chat_mode, world.chat_prev, world.tell_name) = mode;
    said
}

/// True when a say packet will pass the chat gate. Matches `net::gate_open` (more than 1000 ms) and
/// the queue room that gate asks for (20 waiting still fits; 21 or more is refused).
fn chat_ready(w: &super::World, now: std::time::Instant) -> bool {
    let time_ok =
        w.call_gate.get(&super::net::C2S_CHAT).is_none_or(|t| now.saturating_duration_since(*t).as_millis() > 1000);
    let waiting = w.net.stats.waiting.load(std::sync::atomic::Ordering::Relaxed) as usize;
    time_ok && waiting < 21
}

fn row_in(view: [f32; 4], cy: f32, h: f32, scroll: f32) -> bool {
    let y = view[1] + cy - scroll;
    y >= view[1] - 0.4 && y + h <= view[1] + view[3] + 0.4
}

/// Players in the entity list, and party members standing in this zone.
fn people_here(w: &super::World) -> Vec<String> {
    let me = super::monstrosity::my_name(w);
    let mut names = Vec::new();
    for e in w.entities.values() {
        if e.kind == super::net::EntityKind::Player {
            let n = e.name.trim();
            if !n.is_empty() && n != me {
                names.push(n.to_string());
            }
        }
    }
    for m in w.party.members() {
        if m.id != 0 && m.away == 0 && m.zone == w.pos_zone {
            let n = m.name.trim();
            if !n.is_empty() && n != me {
                names.push(n.to_string());
            }
        }
    }
    names.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
    names.dedup();
    names
}

fn target_name(w: &super::World) -> Option<String> {
    let name = w.entities.get(&w.target?)?.name.trim();
    if name.is_empty() { None } else { Some(name.to_string()) }
}

fn disc(gu: &mut GameUi, c: [f32; 2], rad: f32, rgba: [f32; 4]) {
    if rad < 1.0 {
        return;
    }
    let n = 24;
    for i in 0..n {
        let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let p0 = [c[0] + a0.cos() * rad, c[1] + a0.sin() * rad];
        let p1 = [c[0] + a1.cos() * rad, c[1] + a1.sin() * rad];
        gu.quad([c, p0, p1, p1], [rgba; 4]);
    }
}

fn ring(gu: &mut GameUi, c: [f32; 2], rad: f32, width: f32, rgba: [f32; 4]) {
    if rad < 1.0 {
        return;
    }
    let n = 24;
    let inner = (rad - width).max(0.0);
    for i in 0..n {
        let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let o0 = [c[0] + a0.cos() * rad, c[1] + a0.sin() * rad];
        let o1 = [c[0] + a1.cos() * rad, c[1] + a1.sin() * rad];
        let i0 = [c[0] + a0.cos() * inner, c[1] + a0.sin() * inner];
        let i1 = [c[0] + a1.cos() * inner, c[1] + a1.sin() * inner];
        gu.quad([o0, o1, i1, i0], [rgba; 4]);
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

/// A Wide Scan NM away from the live entity range: a hollow gold ring at the scan's spot, dimmer than a live one.
fn draw_scan_mark(gu: &mut GameUi, at: [f32; 2]) {
    let [x, y] = at;
    let (s, b) = (6.2 * 1.45, 1.6);
    let gold = [0.95, 0.78, 0.2, 0.6];
    let dark = [0.05, 0.04, 0.02, 0.6];
    // Dark outline first so the ring reads on a bright map.
    gu.rect(x - s - 0.8, y - s - 0.8, (s + 0.8) * 2.0, b + 1.6, dark);
    gu.rect(x - s - 0.8, y + s - b - 0.8, (s + 0.8) * 2.0, b + 1.6, dark);
    gu.rect(x - s - 0.8, y - s - 0.8, b + 1.6, (s + 0.8) * 2.0, dark);
    gu.rect(x + s - b - 0.8, y - s - 0.8, b + 1.6, (s + 0.8) * 2.0, dark);
    gu.rect(x - s, y - s, s * 2.0, b, gold);
    gu.rect(x - s, y + s - b, s * 2.0, b, gold);
    gu.rect(x - s, y - s, b, s * 2.0, gold);
    gu.rect(x + s - b, y - s, b, s * 2.0, gold);
}

/// NM label ink: yellow for a live NM, a dimmer gold for a Wide Scan position.
fn nm_ink(scan: bool) -> [u8; 4] {
    if scan { [0x24, 0x58, 0x60, 0x60] } else { YELLOW }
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

fn caret_on() -> bool {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_millis() / 500) % 2 == 0)
        .unwrap_or(true)
}

/// The Items tab Sort for container `c`, from the game's state: an event runs, the moogle-only bags away from the
/// storage view at the moogle, a sort of this bag still inside the 0x03A spacing (from its real release) or waiting on
/// it, any 0x03A still held by the net gate, an empty bag.
pub(super) fn pack_gate(w: &super::World, c: u8) -> thor_logic::SortGate {
    let in_event = super::event::active(w);
    let at_moogle = matches!(&w.win, Some(super::items::Win::Items { store: Some(b), .. }) if b.at_moogle);
    // sort_sent is when each 0x03A was queued; the net gate may hold it a while (one a second over all containers).
    let ages: Vec<Option<f32>> = w.sort_sent.iter().map(|t| t.map(|t| t.elapsed().as_secs_f32())).collect();
    // Any sort still waiting (sort_due, any container) or held counts: it takes the gate's next second.
    let pending =
        c < 32 && (w.sort_due.0 != 0 || thor_logic::sort_pending(c, &ages, super::items::SORT_SPACING.as_secs_f32()));
    thor_logic::sort_gate(c, used_of(&w.inv, c), in_event, pending, at_moogle)
}

fn dot_shown(kind: Mark, nm: bool, filters: u8) -> bool {
    // An NM follows the NM filter alone: NM on shows it even with Mob off, NM off hides it.
    if nm {
        return filters & 8 != 0;
    }
    let bit = match kind {
        Mark::Party | Mark::Alliance | Mark::Pc => 1,
        Mark::Npc => 2,
        Mark::Mob | Mark::Ours | Mark::Other | Mark::Aggro | Mark::Dead => 4,
    };
    filters & bit != 0
}

/// Small retail frame on the game screen while the pad is on the companion.
pub fn companion_badge(gu: &mut GameUi) {
    let w = gu.text_width("Companion") + 16.0;
    gu.frame(6.0, 6.0, w.max(24.0), 22.0);
    gu.text("Companion", 14.0, 8.0, 0, WHITE);
}

fn path_len(path: &[[f32; 2]]) -> f32 {
    path.windows(2)
        .map(|w| {
            let dx = w[1][0] - w[0][0];
            let dy = w[1][1] - w[0][1];
            dx.hypot(dy)
        })
        .sum()
}

fn is_chip_button(kind: Kind) -> bool {
    matches!(kind, Kind::ChipEdit | Kind::ChipPinToggle | Kind::ChipDismiss | Kind::ChipUndoPin)
}

fn chip_button_label(kind: Kind, from_pin: bool) -> &'static str {
    match kind {
        Kind::ChipEdit => "Edit",
        Kind::ChipPinToggle if from_pin => "Unpin",
        Kind::ChipPinToggle => "Pin",
        Kind::ChipDismiss => "Cancel",
        Kind::ChipUndoPin => "Undo",
        _ => "",
    }
}

fn in_rect(p: [f32; 2], r: [f32; 4]) -> bool {
    p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3]
}

/// A menu row in content coordinates, shifted by the list's scroll.
fn menu_shown(row: [f32; 4], scroll: f32) -> [f32; 4] {
    [row[0], row[1] - scroll, row[2], row[3]]
}

/// The part of a scrolled row that lies inside the clip. None when the row is off the list.
fn menu_hit(list: [f32; 4], row: [f32; 4]) -> Option<[f32; 4]> {
    let x0 = row[0].max(list[0]);
    let y0 = row[1].max(list[1]);
    let x1 = (row[0] + row[2]).min(list[0] + list[2]);
    let y1 = (row[1] + row[3]).min(list[1] + list[3]);
    (x1 - x0 > 0.5 && y1 - y0 > 0.5).then_some([x0, y0, x1 - x0, y1 - y0])
}

fn wid_bits(id: super::thor_focus::Wid) -> u64 {
    use super::thor_focus::Wid;
    match id {
        Wid::Tab(t) => t as u64,
        Wid::Menu => 1 << 16,
        Wid::Zoom(i) => 2 << 16 | i as u64,
        Wid::Filter(i) => 3 << 16 | i as u64,
        Wid::AutoScan => 32 << 16,
        Wid::Map => 4 << 16,
        Wid::Gear(s) => 5 << 16 | s as u64,
        Wid::Status => 6 << 16,
        Wid::Bag(i) => 7 << 16 | i as u64,
        Wid::Sort => 8 << 16,
        Wid::Pack => 31 << 16,
        Wid::Item(i) => 9 << 16 | i as u64,
        Wid::List => 10 << 16,
        Wid::Party(i) => 11 << 16 | i as u64,
        Wid::Channel(i) => 12 << 16 | i as u64,
        Wid::Key(i) => 13 << 16 | i as u64,
        Wid::Chip(i) => 14 << 16 | i as u64,
        Wid::Search => 15 << 16,
        Wid::Wiki(i) => 16 << 16 | i as u64,
        Wid::Quest(i) => 17 << 16 | i as u64,
        Wid::Web => 18 << 16,
        Wid::Mode(i) => 19 << 16 | i as u64,
        Wid::Pad => 20 << 16,
        Wid::Undo => 21 << 16,
        Wid::Clear => 22 << 16,
        Wid::Cand(i) => 23 << 16 | i as u64,
        Wid::Close => 24 << 16,
        Wid::Page(i) => 25 << 16 | i as u64,
        Wid::Swipe(i) => 26 << 16 | i as u64,
        Wid::ChatTab(i) => 27 << 16 | i as u64,
        Wid::ChatLine(i) => 28 << 16 | i as u64,
        Wid::ChatReply => 29 << 16,
        Wid::ChatJump => 30 << 16,
        Wid::Gm(i) => 36 << 16 | i as u64,
        Wid::Camp(i) => 37 << 16 | i as u64,
        Wid::Spot(i, a) => 38 << 16 | (i as u64) << 8 | a as u64,
        Wid::Pick(i) => 39 << 16 | i as u64,
        Wid::Prompt(i) => 40 << 16 | i as u64,
        Wid::PromptBack => 41 << 16,
    }
}

fn kind_of(id: super::thor_focus::Wid, pins: usize) -> Option<Kind> {
    use super::thor_focus::Wid;
    Some(match id {
        Wid::Tab(t) => Kind::Tab(t),
        Wid::Menu => Kind::Menu,
        Wid::Zoom(i) => Kind::Zoom(if i == 0 { -1 } else { 1 }),
        Wid::Filter(i) => Kind::Filter(i),
        Wid::AutoScan => Kind::AutoScan,
        Wid::Gear(s) => Kind::Gear(s),
        Wid::Sort => Kind::Sort,
        Wid::Pack => Kind::Pack,
        Wid::Channel(c) => Kind::Channel(c),
        Wid::Chip(i) => {
            if (i as usize) < pins {
                Kind::Pin(i)
            } else {
                Kind::Recent(i.saturating_sub(pins as u8))
            }
        }
        Wid::Search => Kind::Search,
        Wid::Wiki(0) => Kind::WikiBack,
        Wid::Wiki(1) => Kind::WikiFwd,
        Wid::Wiki(2) => Kind::WikiHome,
        Wid::Wiki(_) => Kind::WikiGo,
        Wid::Quest(i) => Kind::Quest(i),
        Wid::Status => Kind::Status,
        Wid::List => Kind::List,
        Wid::Party(_) => Kind::List,
        Wid::Pad => Kind::Pad,
        Wid::Mode(m) => Kind::Mode(m),
        Wid::Undo => Kind::Undo,
        Wid::Clear => Kind::Clear,
        Wid::Cand(i) => Kind::Cand(i),
        Wid::Swipe(i) => Kind::Swipe(i),
        Wid::Gm(i) => Kind::Gm(i),
        Wid::Camp(i) => Kind::Camp(i),
        Wid::Spot(i, a) => Kind::Spot(i, a),
        Wid::Pick(i) => Kind::Pick(i),
        Wid::Close => Kind::Close,
        Wid::Page(i) => Kind::Page(if i == 0 { -1 } else { 1 }),
        Wid::ChatTab(t) => Kind::ChatTab(t),
        Wid::ChatLine(i) => Kind::ChatLine(i),
        Wid::ChatReply => Kind::ChatReply,
        Wid::ChatJump => Kind::ChatJump,
        Wid::Prompt(i) => Kind::MenuPick(i),
        Wid::PromptBack => Kind::MenuBack,
        _ => return None,
    })
}

/// A key on the keyboard page. A second finger types these. It does not open an item, a slot, or a tab.
fn keyboard_key(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Char(_)
            | Kind::Space
            | Kind::Back
            | Kind::Enter
            | Kind::Shift
            | Kind::Caps
            | Kind::Sym
            | Kind::Channel(_)
            | Kind::Recent(_)
            | Kind::Pin(_)
    )
}

fn key_kind(id: thor_logic::KeyId, upper: bool) -> Kind {
    match id {
        thor_logic::KeyId::Char(ch) => {
            let ch = if upper && ch.is_ascii_alphabetic() { ch.to_ascii_uppercase() } else { ch };
            Kind::Char(ch)
        }
        thor_logic::KeyId::Shift => Kind::Shift,
        thor_logic::KeyId::Caps => Kind::Caps,
        thor_logic::KeyId::Sym => Kind::Sym,
        thor_logic::KeyId::Space => Kind::Space,
        thor_logic::KeyId::Back => Kind::Back,
        thor_logic::KeyId::Enter => Kind::Enter,
    }
}

fn key_label(id: thor_logic::KeyId, upper: bool, sym: bool) -> String {
    match id {
        thor_logic::KeyId::Char(ch) => {
            let ch = if upper && ch.is_ascii_alphabetic() { ch.to_ascii_uppercase() } else { ch };
            ch.to_string()
        }
        thor_logic::KeyId::Shift => "Shift".into(),
        thor_logic::KeyId::Caps => "Caps".into(),
        thor_logic::KeyId::Sym => if sym { "abc" } else { "#&" }.into(),
        thor_logic::KeyId::Space => "Space".into(),
        thor_logic::KeyId::Back => "Back".into(),
        thor_logic::KeyId::Enter => "Enter".into(),
    }
}

fn preview_body(input: &str) -> &str {
    let s = input.trim_start();
    let (cmd, rest) = s.split_once(' ').unwrap_or((s, ""));
    match cmd.to_ascii_lowercase().as_str() {
        "/s" | "/say" | "/p" | "/party" | "/l" | "/linkshell" | "/l2" | "/linkshell2" | "/sh" | "/shout" => rest,
        "/t" | "/tell" => rest.split_once(' ').map(|(_, m)| m).unwrap_or(""),
        _ => s,
    }
}

/// A thick segment. Corners match `GameUi::rect`: start edge, then the end edge.
fn trail_segment(gu: &mut GameUi, a: [f32; 2], b: [f32; 2], ca: [f32; 4], cb: [f32; 4], wide: f32) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len = dx.hypot(dy);
    if len < 0.4 {
        gu.rect(a[0] - wide / 2.0, a[1] - wide / 2.0, wide, wide, ca);
        return;
    }
    let nx = -dy / len * (wide / 2.0);
    let ny = dx / len * (wide / 2.0);
    let side = |p: [f32; 2], s: f32| [p[0] + s * nx, p[1] + s * ny];
    gu.quad([side(a, 1.0), side(a, -1.0), side(b, 1.0), side(b, -1.0)], [ca, ca, cb, cb]);
}

/// The command, cut with "..." once it is wider than the chip. The full string is returned when it fits.
fn ellipsize(s: &str, max_w: f32, width: impl Fn(&str) -> f32) -> String {
    if width(s) <= max_w {
        return s.to_string();
    }
    const DOTS: &str = "...";
    let mut kept = String::new();
    for ch in s.chars() {
        let next = format!("{kept}{ch}");
        if width(&format!("{next}{DOTS}")) > max_w {
            break;
        }
        kept = next;
    }
    if kept.is_empty() {
        let mut cut = String::new();
        for ch in s.chars() {
            let next = format!("{cut}{ch}");
            if width(&next) > max_w {
                break;
            }
            cut = next;
        }
        return cut;
    }
    format!("{kept}{DOTS}")
}

fn fit_label(gu: &GameUi, s: &str, max_w: f32) -> String {
    if gu.text_width(s) <= max_w {
        return s.to_string();
    }
    let mut out = String::new();
    for ch in s.chars() {
        let next = format!("{out}{ch}");
        if gu.text_width(&next) > max_w {
            break;
        }
        out.push(ch);
    }
    out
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

#[cfg(test)]
mod tests {
    use super::super::thor_page;
    use super::thor_logic;
    use super::{Decide, ImeLine, InkCommit, Kind, Mark, Model, Touch, YELLOW, dot_shown, filter_ink, nm_ink};
    use crate::client::swipe;
    use crate::client::thor_focus::{self, Wid};

    #[test]
    fn wiki_hides_while_the_menu_or_help_is_open() {
        let mut m = Model::new();
        m.tab = 5;
        m.web = [1.0, 2.0, 10.0, 10.0];
        let up = m.take_wiki([100, 100], [100, 100], false);
        assert!(up.show);
        m.tab = 5;
        m.menu_open = true;
        assert!(!m.take_wiki([100, 100], [100, 100], true).show);
        assert!(m.menu_open);
        // A layout with no Menu button does not keep the WebView hidden.
        assert!(m.take_wiki([100, 100], [100, 100], false).show);
        assert!(!m.menu_open);
        m.menu_open = false;
        m.help = Some((1, 0, 0, false));
        assert!(!m.take_wiki([100, 100], [100, 100], false).show);
        m.help = None;
        m.server_menu = true;
        assert!(!m.take_wiki([100, 100], [100, 100], false).show, "a server menu hides the wiki page");
    }

    #[test]
    fn backspace_waits_for_a_tap_or_a_held_repeat() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.search = "abcd".into();
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Back));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let at =
            |m: &mut Model, t: std::time::Duration, ev: &[Touch], cfg: &mut crate::config::Config, span: &mut f32| {
                m.apply_at(None, cfg, ev, box_, box_, span, t0 + t);
            };
        let down = Touch::Down { id: 1, pos: [2.0, 2.0], tool: 1 };
        let ms = |n| std::time::Duration::from_millis(n);
        at(&mut m, ms(0), &[down], &mut cfg, &mut span);
        assert_eq!(m.search, "abcd", "finger-down does not delete");
        at(&mut m, ms(40), &[Touch::Move { id: 1, pos: [2.0, -28.0] }], &mut cfg, &mut span);
        assert_eq!(m.search, "abcd", "a drag off Back does not delete");
        at(&mut m, ms(50), &[Touch::Up { id: 1, pos: [2.0, -28.0] }], &mut cfg, &mut span);
        assert_eq!(m.search, "abcd");
        assert!(m.press.is_none(), "a drag release clears the pressed key");

        at(&mut m, ms(80), &[down], &mut cfg, &mut span);
        at(&mut m, ms(90), &[Touch::Up { id: 1, pos: [2.0, 2.0] }], &mut cfg, &mut span);
        assert_eq!(m.search, "abc", "a tap deletes once");

        at(&mut m, ms(100), &[down], &mut cfg, &mut span);
        at(&mut m, ms(200), &[], &mut cfg, &mut span);
        assert_eq!(m.search, "abc", "a short hold does not delete");
        at(&mut m, ms(500), &[], &mut cfg, &mut span);
        assert_eq!(m.search, "ab", "repeat starts at 380 ms");
        at(&mut m, ms(550), &[], &mut cfg, &mut span);
        assert_eq!(m.search, "ab", "the repeat waits out its gap");

        // The held finger lifts. Two taps in one batch then delete twice.
        let up = Touch::Up { id: 1, pos: [2.0, 2.0] };
        at(&mut m, ms(580), &[up], &mut cfg, &mut span);
        m.search = "abcd".into();
        at(&mut m, ms(600), &[down, up, down, up], &mut cfg, &mut span);
        assert_eq!(m.search, "ab", "two quick taps delete two");

        // The second thumb lands before the first lifts. Each one still deletes.
        m.search = "abcd".into();
        let other = Touch::Down { id: 2, pos: [2.0, 2.0], tool: 1 };
        let other_up = Touch::Up { id: 2, pos: [2.0, 2.0] };
        at(&mut m, ms(700), &[down, other, up, other_up], &mut cfg, &mut span);
        assert_eq!(m.search, "ab", "two overlapping taps delete two");
    }

    #[test]
    fn press_clears_when_the_finger_lifts() {
        let mut m = Model::new();
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('q')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let layout = [100, 100];
        let screen = [100, 100];
        let down = Touch::Down { id: 1, pos: [4.0, 4.0], tool: 1 };
        m.apply(None, &mut cfg, &[down], layout, screen, &mut span);
        assert!(matches!(m.press, Some(Kind::Char('q'))));
        m.apply(None, &mut cfg, &[Touch::Move { id: 1, pos: [4.0, -16.0] }], layout, screen, &mut span);
        assert!(matches!(m.press, Some(Kind::Char('q'))));
        m.apply(None, &mut cfg, &[Touch::Up { id: 1, pos: [4.0, -16.0] }], layout, screen, &mut span);
        assert!(m.press.is_none());
    }

    #[test]
    fn the_newest_stroke_is_kept_when_the_pad_is_full() {
        let mut m = Model::new();
        m.handwriting = true;
        m.ink_state = 5;
        m.inking = true;
        m.live = vec![[9.0, 9.0], [8.0, 8.0]];
        m.strokes = (0..32).map(|i| vec![[i as f32, 0.0], [i as f32, 1.0]]).collect();
        let mut cfg = crate::config::Config::default();
        cfg.thor_handwriting = true;
        let mut span = 1.0;
        m.apply(None, &mut cfg, &[Touch::Up { id: 0, pos: [9.0, 9.0] }], [100, 100], [100, 100], &mut span);
        assert_eq!(m.strokes.len(), 32);
        assert_eq!(m.strokes[0][0][0], 1.0, "the oldest stroke is the one that goes");
        assert_eq!(m.strokes[31][0], [9.0, 9.0]);
        assert!(m.recognize);
        assert!(m.live.is_empty());
    }

    #[test]
    fn keys_do_not_drop_pending_ink_without_a_world() {
        let mut m = Model::new();
        m.handwriting = true;
        m.ink_text = "yo".into();
        m.cands = vec!["yo".into()];
        m.strokes = vec![vec![[0.0, 0.0], [1.0, 0.0]]];
        let mut span = 1.0;
        m.act(Kind::Char('!'), None, &mut span);
        m.act(Kind::Space, None, &mut span);
        m.act(Kind::Back, None, &mut span);
        m.act(Kind::Enter, None, &mut span);
        assert_eq!(m.ink_text, "yo");
        assert_eq!(m.strokes.len(), 1);
        assert_eq!(m.cands, vec!["yo".to_string()]);
        m.tab = 5;
        m.search_on = true;
        m.search = "a".into();
        m.act(Kind::Char('b'), None, &mut span);
        assert_eq!(m.search, "ab");
        assert_eq!(m.ink_text, "yo", "a search key does not eat the pending word");
    }

    #[test]
    fn choosing_a_candidate_keeps_the_word_and_clears_the_pad_without_a_world() {
        let mut m = Model::new();
        m.handwriting = true;
        m.ink_text = "he".into();
        m.cands = vec!["he".into(), "hello".into()];
        m.strokes = vec![vec![[0.0, 0.0], [1.0, 1.0]]];
        m.live = vec![[2.0, 2.0]];
        m.inking = true;
        let mut span = 1.0;
        m.act(Kind::Cand(1), None, &mut span);
        assert_eq!(m.ink_text, "hello");
        assert!(m.strokes.is_empty());
        assert!(m.cands.is_empty());
        assert!(m.live.is_empty());
        assert!(!m.inking);
        assert!(m.ink_drop);
    }

    #[test]
    fn a_chip_does_not_drop_pending_ink_without_a_world() {
        let mut m = Model::new();
        m.handwriting = true;
        m.ink_text = "yo".into();
        m.strokes = vec![vec![[0.0, 0.0], [1.0, 0.0]]];
        m.recent = vec!["/echo hi".into()];
        m.pins = vec!["/echo pin".into()];
        let mut span = 1.0;
        m.act(Kind::Recent(0), None, &mut span);
        m.act(Kind::Pin(0), None, &mut span);
        assert_eq!(m.ink_text, "yo");
        assert_eq!(m.strokes.len(), 1);
    }

    #[test]
    fn take_pending_ink_returns_the_word_and_clears_the_pad() {
        let mut m = Model::new();
        m.ink_text = "yo".into();
        m.cands = vec!["yo".into()];
        m.strokes = vec![vec![[0.0, 0.0], [1.0, 0.0]]];
        assert_eq!(m.take_pending_ink(), "yo");
        assert!(m.ink_text.is_empty());
        assert!(m.strokes.is_empty());
        assert!(m.cands.is_empty());
        assert!(m.ink_drop);
        assert!(m.take_pending_ink().is_empty());
        assert!(m.ink_drop);
    }

    #[test]
    fn a_cleared_pad_ignores_a_late_result() {
        let mut m = Model::new();
        m.ink_text = "yo".into();
        m.strokes = vec![vec![[0.0, 0.0], [1.0, 0.0]]];
        assert_eq!(m.take_pending_ink(), "yo");
        // The cancel is one shot. The hold stays, so the result is still ignored.
        m.ink_drop = false;
        m.note_ink_text(vec!["late".into()]);
        assert!(m.ink_text.is_empty());
        assert!(m.cands.is_empty());
        assert!(m.ink_hold);
        m.inking = true;
        m.live = vec![[1.0, 1.0], [2.0, 2.0]];
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        m.apply(None, &mut cfg, &[Touch::Up { id: 0, pos: [9.0, 9.0] }], [100, 100], [100, 100], &mut span);
        assert!(!m.ink_hold);
        m.note_ink_text(vec!["hi".into(), "ho".into()]);
        assert_eq!(m.ink_text, "hi");
        assert_eq!(m.cands, vec!["hi".to_string(), "ho".to_string()]);
    }

    fn ready(word: &str) -> Model {
        let mut m = Model::new();
        m.handwriting = true;
        m.ink_state = 5;
        m.companion_up = true;
        m.tab = 4;
        m.write = true;
        m.ink_text = word.into();
        m.cands = vec![word.into()];
        m.strokes = vec![vec![[0.0, 0.0], [1.0, 0.0]]];
        m
    }

    #[test]
    fn a_word_that_does_not_fit_stays_on_the_pad() {
        let mut m = ready("hello");
        assert_eq!(m.decide(true), Decide::Insert);
        // fep::insert returns false for the whole word. Nothing is cleared first.
        assert_eq!(m.finish_commit(true, false), InkCommit::Hold);
        assert_eq!(m.ink_text, "hello");
        assert_eq!(m.strokes.len(), 1);
        assert_eq!(m.cands, vec!["hello".to_string()]);
        assert_eq!(m.finish_commit(true, true), InkCommit::Done);
        assert!(m.ink_text.is_empty());
        assert!(m.strokes.is_empty());
        assert!(m.cands.is_empty());
    }

    #[test]
    fn game_enter_does_not_commit_outside_chat_write() {
        let mut m = ready("goblin");
        m.tab = 5;
        m.search_on = true;
        m.search = "gob".into();
        assert_eq!(m.decide(true), Decide::Skip);
        assert_eq!(m.finish_commit(true, true), InkCommit::Skip);
        assert_eq!(m.ink_text, "goblin");
        assert_eq!(m.strokes.len(), 1);

        let mut m = ready("goblin");
        m.tell = Some("player".into());
        assert_eq!(m.finish_commit(true, true), InkCommit::Skip);
        assert_eq!(m.ink_text, "goblin");

        let mut m = ready("goblin");
        assert_eq!(m.finish_commit(false, true), InkCommit::Skip);
        assert_eq!(m.ink_text, "goblin");

        let mut m = ready("goblin");
        m.companion_up = false;
        assert_eq!(m.decide(true), Decide::Skip);
        assert_eq!(m.finish_commit(true, true), InkCommit::Skip);
        assert_eq!(m.ink_text, "goblin", "a closed companion does not drop the word");
    }

    #[test]
    fn a_kept_candidate_is_not_replaced_by_the_next_stroke() {
        let mut m = Model::new();
        m.handwriting = true;
        m.ink_text = "he".into();
        m.cands = vec!["he".into(), "hello".into()];
        m.strokes = vec![vec![[0.0, 0.0], [1.0, 1.0]]];
        let mut span = 1.0;
        m.act(Kind::Cand(1), None, &mut span);
        assert_eq!(m.ink_text, "hello");
        assert!(m.strokes.is_empty());
        assert_eq!(m.live_from, "hello".len());
        // The cancel was already sent. The next stroke's result is the one that counts.
        m.ink_drop = false;
        m.ink_hold = false;
        m.note_ink_text(vec!["a".into()]);
        assert_eq!(m.ink_text, "helloa");
        assert_eq!(m.cands, vec!["a".to_string()]);
    }

    #[test]
    fn enter_waits_while_recognition_is_in_flight() {
        let mut m = ready("");
        m.ink_text.clear();
        m.cands.clear();
        m.ink_wait = true;
        assert_eq!(m.decide(true), Decide::Hold);
        assert_eq!(m.finish_commit(true, true), InkCommit::Hold);
        assert_eq!(m.strokes.len(), 1, "the strokes stay until the result arrives");
        // Game Enter always has a world. With none, this is not a chat line, so the send is not held
        // and the strokes are still not cleared.
        assert!(m.commit_pending(None));
        assert_eq!(m.strokes.len(), 1);

        m.ink_wait = false;
        m.inking = true;
        assert_eq!(m.decide(true), Decide::Hold);
        m.inking = false;
        m.note_ink_text(vec!["hi".into()]);
        assert_eq!(m.ink_text, "hi");
        assert!(!m.ink_wait);
        assert_eq!(m.finish_commit(true, true), InkCommit::Done);
        assert!(m.ink_text.is_empty());

        m.ink_text = "he".into();
        m.live_from = 0;
        m.cands = vec!["he".into()];
        m.ink_wait = true;
        m.ink_hold = false;
        m.ink_drop = false;
        m.note_ink_text(Vec::new());
        assert!(m.ink_text.is_empty(), "a failed recognition drops the live word");
        assert!(m.cands.is_empty());
        assert!(!m.ink_wait);

        m.ink_text = "helloX".into();
        m.live_from = "hello".len();
        m.cands = vec!["X".into()];
        m.ink_wait = true;
        m.note_ink_text(vec![String::new()]);
        assert_eq!(m.ink_text, "hello", "a kept prefix stays when the live recognition fails");
        assert!(m.cands.is_empty());
        assert!(!m.ink_wait);
    }

    #[test]
    fn handwriting_off_skips_ink() {
        let mut m = ready("hi");
        m.ink_wait = true;
        m.note_handwriting(false);
        assert!(!m.handwriting);
        assert!(!m.ink_on());
        assert!(m.ink_text.is_empty());
        assert!(m.strokes.is_empty());
        assert!(!m.ink_wait);
        assert_eq!(m.ink_state, 5, "a ready model stays ready");
        assert!(m.ink_pause, "the Android frame is asked to stop the download");
        m.note_handwriting(true);
        assert_eq!(m.ink_state, 5, "turning handwriting back on does not forget the model");
        assert_eq!(m.download_note(), "");
        m.note_handwriting(false);
        assert_eq!(m.decide(true), Decide::Done);
        assert!(m.commit_pending(None));
        let mut span = 1.0;
        m.ink_text = "hi".into();
        m.ink_wait = true;
        m.act(Kind::Char('!'), None, &mut span);
        assert_eq!(m.ink_text, "hi", "a key does not touch ink while the beta is off");
        assert_eq!(m.decide(true), Decide::Done);
    }

    #[test]
    fn a_stroke_does_not_block_enter_until_recognition_is_sent() {
        let mut m = Model::new();
        m.handwriting = true;
        m.companion_up = true;
        m.ink_state = 3;
        m.inking = true;
        m.live = vec![[0.0, 0.0], [1.0, 1.0]];
        let mut cfg = crate::config::Config::default();
        cfg.thor_handwriting = true;
        let mut span = 1.0;
        m.apply(None, &mut cfg, &[Touch::Up { id: 0, pos: [9.0, 9.0] }], [100, 100], [100, 100], &mut span);
        assert!(!m.ink_wait, "the model is not ready, so nothing was sent");
        assert!(!m.recognize);
        assert_eq!(m.strokes.len(), 1);
        assert_eq!(m.decide(true), Decide::Hold);
        assert_eq!(m.hold_note(), "Model not ready.");

        m.ink_state = 5;
        m.inking = true;
        m.live = vec![[2.0, 2.0], [3.0, 3.0]];
        m.apply(None, &mut cfg, &[Touch::Up { id: 0, pos: [9.0, 9.0] }], [100, 100], [100, 100], &mut span);
        assert!(m.ink_wait);
        assert!(m.recognize);
        assert_eq!(m.decide(true), Decide::Hold);
        assert_eq!(m.hold_note(), "Wait for the word.");
        // No world is not chat-write, so the key is not held. With a world, decide is Hold and the key is not applied.
        assert!(m.prepare_line_key(None));
        assert!(matches!(m.decide(true), Decide::Hold));

        // A model that never arrives must not keep those strokes for a later line.
        m.ink_wait = false;
        m.recognize = false;
        m.ink_state = 3;
        m.note_ink(2);
        assert!(m.strokes.is_empty());
        assert_eq!(m.decide(true), Decide::Done);
    }

    #[test]
    fn an_enter_does_not_take_text_queued_after_it() {
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: Some(egui::Key::Enter),
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        let (before, after) =
            super::split_before_enter(vec![egui::Event::Text("ab".into()), enter, egui::Event::Text("cd".into())]);
        assert!(matches!(before.as_slice(), [egui::Event::Text(t)] if t == "ab"));
        assert_eq!(after.len(), 2);
        assert!(matches!(&after[1], egui::Event::Text(t) if t == "cd"));
        let (all, none) = super::split_before_enter(vec![egui::Event::Text("hi".into())]);
        assert_eq!(all.len(), 1);
        assert!(none.is_empty());
    }

    #[test]
    fn a_short_tap_is_not_a_swipe_and_a_drag_inserts_the_word() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('a')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }, Touch::Up { id: 1, pos: [10.0, 10.0] }],
            [100, 100],
            [100, 100],
            &mut span,
        );
        assert_eq!(m.search, "a");
        assert!(m.swipe_word.is_empty());

        m.search.clear();
        m.swipe_q = [0.0, 0.0];
        m.swipe_p = [9.0, 0.0];
        m.swipe_a = [0.5, 1.0];
        m.swipe_key = 1.0;
        m.swiping = true;
        m.trail = crate::client::swipe::trace("cure");
        assert!(m.finish_swipe(true, true, None));
        assert_eq!(m.search, "cure ");
        m.swiping = true;
        m.trail = crate::client::swipe::trace("haste");
        assert!(m.finish_swipe(true, true, None));
        assert_eq!(m.search, "cure haste ", "a second swipe keeps the space");
        m.search = "hi".into();
        m.swiping = true;
        m.trail = crate::client::swipe::trace("cure");
        assert!(m.finish_swipe(true, true, None));
        assert_eq!(m.search, "hi cure ");
        assert!(!m.swipe_alts.is_empty());
        let alt = m.swipe_alts[0].clone();
        m.act(Kind::Swipe(0), None, &mut span);
        assert!(m.search.starts_with("hi "), "chip replaces the word: {} -> {}", m.search, alt);
        assert!(m.search.contains(&format!("{alt} ")));
        assert!(!m.search.contains("cure "));
    }

    #[test]
    fn a_swipe_trail_follows_the_finger() {
        let mut m = Model::new();
        m.tab = 4;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 40.0, 40.0], Kind::Char('q')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span);
        assert!(m.swiping);
        m.apply(None, &mut cfg, &[Touch::Move { id: 1, pos: [30.0, 10.0] }], box_, box_, &mut span);
        assert_eq!(m.trail.last().copied(), Some([30.0, 10.0]));
    }

    #[test]
    fn waiting_for_a_network_is_not_called_wi_fi() {
        let mut m = Model::new();
        m.ink_state = 3;
        m.ink_wifi = true;
        assert_eq!(m.download_note(), "Waiting for Wi-Fi to download handwriting.");
        m.ink_wifi = false;
        assert_eq!(m.download_note(), "Waiting for a network to download handwriting.");
    }

    #[test]
    fn undo_asks_again_and_accepts_the_result() {
        let mut m = ready("hello");
        m.ink_hold = true;
        m.ink_wait = true;
        m.strokes.push(vec![[2.0, 0.0], [3.0, 0.0]]);
        let mut span = 1.0;
        m.act(Kind::Undo, None, &mut span);
        assert!(!m.ink_hold);
        assert!(m.recognize);
        assert!(m.ink_wait);
        assert_eq!(m.strokes.len(), 1);
        m.note_ink_text(vec!["hell".into()]);
        assert_eq!(m.ink_text, "hell");
        assert!(!m.ink_wait);
        assert_eq!(m.hold_note(), "That word does not fit.");
    }

    #[test]
    fn ink_text_uses_the_chat_lines_filters() {
        assert_eq!(filter_ink("hello", false, false), "hello");
        assert_eq!(filter_ink(" hello", false, true), "hello");
        assert_eq!(filter_ink("hello world", true, false), "helloworld");
        assert_eq!(filter_ink("a\nb", false, false), "ab");
        assert_eq!(filter_ink("  x", true, true), "x");
    }

    #[test]
    fn a_swipe_does_not_jump_ahead_of_a_pending_ink_word() {
        let mut m = ready("hello");
        m.ink_wait = true;
        m.ink_note = "stale";
        assert_eq!(m.decide(true), Decide::Hold);
        assert_eq!(m.hold_note(), "Wait for the word.");
        m.insert_swipe(None, vec!["cure".into(), "cute".into()]);
        // The handwriting word is still being recognised. The swipe is kept, not dropped and not
        // written ahead of it. No chat world in this harness, so the later commit cannot land on a line.
        assert_eq!(m.ink_text, "hello");
        assert_eq!(m.strokes.len(), 1);
        assert_eq!(m.ink_note, "Wait for the word.");
        assert!(m.swipe_word.is_empty(), "the swipe waits until the handwriting word commits");
        assert_eq!(m.swipe_hold, vec![vec!["cure".to_string(), "cute".to_string()]]);
        m.insert_swipe(None, vec!["haste".into()]);
        assert_eq!(
            m.swipe_hold,
            vec![vec!["cure".to_string(), "cute".to_string()], vec!["haste".to_string()]],
            "a second swipe is kept behind the first"
        );
        let shown = m.preview_line(None, false);
        assert!(shown.contains("hello"), "{shown}");
        assert!(!shown.contains("cure"), "{shown}");
        assert_eq!(m.decide(true), Decide::Hold);
        // Skip is not a commit. The decoded words stay parked.
        assert_eq!(m.commit_ink(None, true), InkCommit::Skip);
        assert_eq!(m.swipe_hold.len(), 2);
        assert!(m.swipe_word.is_empty());
        // The word has been taken off the pad. The next commit inserts the swipes after that.
        // The last one is the chip; both were kept until then.
        m.ink_wait = false;
        m.accept_clear();
        assert!(m.ink_text.is_empty());
        assert_eq!(m.commit_ink(None, true), InkCommit::Done);
        assert_eq!(m.swipe_word, "haste ");
        assert!(m.swipe_hold.is_empty());

        // A chip asks before it rewrites. With no chat line the hold does not apply, and there is
        // nothing to swap, so the offer stays. Search and tell are not the chat line: the chip
        // rewrites while the handwriting word is still held.
        let mut m = ready("hello");
        m.ink_wait = true;
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        m.ink_note = "stale";
        m.replace_swipe(None, 0);
        assert!(m.ink_note.is_empty());
        assert_eq!(m.ink_text, "hello");
        assert_eq!(m.swipe_word, "cure ");

        let mut m = ready("hello");
        m.ink_wait = true;
        m.tab = 5;
        m.search_on = true;
        m.search = "cure ".into();
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        m.replace_swipe(None, 0);
        assert_eq!(m.search, "cute ");
        assert_eq!(m.ink_text, "hello");
        assert!(m.ink_wait);

        let mut m = ready("hello");
        m.ink_wait = true;
        m.tell = Some("bob".into());
        m.swipe_word = "bob".into();
        m.swipe_alts = vec!["ann".into()];
        m.replace_swipe(None, 0);
        assert_eq!(m.tell.as_deref(), Some("ann"));
        assert_eq!(m.ink_text, "hello");
        assert!(m.ink_wait);

        // Ready to commit, but there is no line to put it on. The swipe must not throw it away.
        let mut m = ready("hello");
        assert_eq!(m.decide(true), Decide::Insert);
        m.insert_swipe(None, vec!["cure".into()]);
        assert_eq!(m.ink_text, "hello");
        assert_eq!(m.swipe_word, "cure ");
    }

    #[test]
    fn scrolled_anchors_follow_the_keys_on_screen() {
        let layout = thor_logic::screen_layout([800, 480], 2.5);
        let area = [0.0, 0.0, layout.body[2].max(280.0), layout.target * 2.2];
        let placed = thor_logic::keys_layout(&layout, area, true, false, 0);
        assert!(placed.max_scroll > 1.0, "a short search keyboard scrolls");
        let center = |ch: char| {
            placed
                .keys
                .iter()
                .find(|(id, _)| *id == thor_logic::KeyId::Char(ch))
                .map(|(_, r)| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5])
                .unwrap_or([0.0; 2])
        };
        let (q, p, a) = (center('q'), center('p'), center('a'));
        let row = a[1] - q[1];
        assert!(row > 1.0, "q {q:?} a {a:?}");
        let mut m = Model::new();
        m.key_scroll = row;
        m.note_swipe_anchors(&placed);
        assert!((m.swipe_q[1] - (q[1] - row)).abs() < 0.2, "anchor {:?}", m.swipe_q);
        assert!((m.swipe_p[1] - (p[1] - row)).abs() < 0.2, "anchor {:?}", m.swipe_p);
        // The finger is on the Q row as drawn, one row above the unscrolled centres.
        let drawn_q = [q[0], q[1] - row];
        let drawn_p = [p[0], p[1] - row];
        let mapped = swipe::from_layout(&[drawn_q, drawn_p], m.swipe_q, m.swipe_p, m.swipe_a);
        assert_eq!(mapped.len(), 2, "mapped {mapped:?}");
        assert!(mapped[0][1].abs() < 0.2, "Q row stays y 0, got {mapped:?}");
        assert!((mapped[1][0] - 9.0).abs() < 0.2, "P stays 9 keys across, got {mapped:?}");
    }

    #[test]
    fn a_vertical_drag_scrolls_an_overflowing_keyboard() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.keys_overflow = true;
        m.key_max = 80.0;
        m.swipe_key = 20.0;
        m.hits.push(([0.0, 0.0, 40.0, 50.0], Kind::Char('q')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let down = Touch::Down { id: 1, pos: [10.0, 40.0], tool: 1 };
        m.apply(None, &mut cfg, &[down], box_, box_, &mut span);
        // 0.3.1: a keyboard that scrolls does not swipe at all, so a drag never types a word.
        assert!(!m.swiping, "no swipe on a scrolling keyboard");

        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.keys_overflow = true;
        m.key_max = 80.0;
        m.swipe_key = 20.0;
        m.hits.push(([0.0, 0.0, 40.0, 50.0], Kind::Char('q')));
        // Down, slide, and up in one batch. The scroll must not type the key.
        m.apply(
            None,
            &mut cfg,
            &[down, Touch::Move { id: 1, pos: [11.0, 10.0] }, Touch::Up { id: 1, pos: [11.0, 10.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.swiping, "a vertical drag is the scroll");
        assert!(m.trail.is_empty());
        assert!(m.key_scroll > 0.0, "scroll {}", m.key_scroll);
        assert!(m.press.is_none(), "the flick does not leave the key highlighted");
        assert!(m.search.is_empty(), "the scroll is not decoded");
    }

    #[test]
    fn a_second_pointer_cancels_a_swipe() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 40.0, 40.0], Kind::Char('q')));
        m.swipe_q = [0.0, 0.0];
        m.swipe_p = [9.0, 0.0];
        m.swipe_a = [0.5, 1.0];
        m.swipe_key = 1.0;
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span);
        assert!(m.swiping);
        assert_eq!(m.swipe_ptr, 1);
        // The first finger has slid, so the second is not a rollover. Both moving drops the word.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Move { id: 1, pos: [40.0, 10.0] },
                Touch::Down { id: 2, pos: [10.0, 40.0], tool: 1 },
                Touch::Move { id: 2, pos: [40.0, 40.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.swiping);
        assert!(m.trail.is_empty());
        assert!(m.search.is_empty(), "a second finger does not insert the partial word");

        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 40.0, 40.0], Kind::Char('q')));
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span);
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Move { id: 1, pos: [40.0, 10.0] },
                Touch::Down { id: 4, pos: [12.0, 40.0], tool: 1 },
                Touch::Move { id: 4, pos: [40.0, 40.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.swiping);
        assert!(m.search.is_empty(), "a different pointer does not finish the swipe");
    }

    #[test]
    fn swipe_chips_clear_when_the_line_changes() {
        let mut span = 1.0;
        let mut m = Model::new();
        let prime = |m: &mut Model| {
            m.tab = 5;
            m.search_on = true;
            m.swipe = true;
            m.search.clear();
            m.insert_swipe(None, vec!["cure".into(), "cute".into()]);
            assert_eq!(m.search, "cure ");
            assert_eq!(m.swipe_word, "cure ");
            assert_eq!(m.swipe_alts, vec!["cute".to_string()]);
        };
        prime(&mut m);
        m.act(Kind::Char('x'), None, &mut span);
        assert!(m.swipe_alts.is_empty());
        assert!(m.swipe_word.is_empty());
        assert_eq!(m.search, "cure x");
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        m.act(Kind::Swipe(0), None, &mut span);
        assert_eq!(m.search, "cure x", "a chip does not rewrite text that was typed after the swipe");

        prime(&mut m);
        m.act(Kind::Back, None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());
        assert_eq!(m.search, "cure");

        prime(&mut m);
        m.act(Kind::Enter, None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());

        prime(&mut m);
        m.act(Kind::Channel(1), None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());

        prime(&mut m);
        m.act(Kind::Tab(2), None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());
        assert_eq!(m.tab, 2);

        prime(&mut m);
        m.recent = vec!["/wave".into()];
        m.swipe_hold = vec![vec!["later".into()]];
        m.act(Kind::Recent(0), None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty() && m.swipe_hold.is_empty());

        prime(&mut m);
        m.pins = vec!["/wave".into()];
        m.act(Kind::Pin(0), None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());

        prime(&mut m);
        m.act(Kind::Search, None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());
        assert!(m.search_on);

        prime(&mut m);
        m.search = "cure".into();
        m.act(Kind::WikiGo, None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());
        assert!(!m.search_on);

        prime(&mut m);
        m.links = vec!["A Quest".into()];
        m.act(Kind::Quest(0), None, &mut span);
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());

        // A candidate with no chat line does not change the line, so the chips stay.
        // A commit that does insert clears them in `insert_pending` before the handwriting word,
        // and a swipe flushed after that word keeps the chips it just set.
        let mut m = ready("hello");
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        m.act(Kind::Cand(0), None, &mut span);
        assert_eq!(m.swipe_word, "cure ");
        assert_eq!(m.swipe_alts, vec!["cute".to_string()]);
    }

    #[test]
    fn a_tell_name_swipe_has_no_space() {
        let mut m = Model::new();
        m.tell = Some(String::new());
        m.insert_swipe(None, vec!["bob".into()]);
        assert_eq!(m.tell.as_deref(), Some("bob"));
        let long = "a".repeat(20);
        m.tell = Some(String::new());
        m.insert_swipe(None, vec![long.clone()]);
        assert_eq!(m.tell.as_deref(), Some(long.as_str()), "the trailing space must not eat the last character");
        m.tell = Some("hi".into());
        m.insert_swipe(None, vec!["bob".into()]);
        assert_eq!(m.tell.as_deref(), Some("bob"), "a swipe replaces the partial name");
        m.tell = Some("Bo".into());
        m.insert_swipe(None, vec!["bob".into()]);
        assert_eq!(m.tell.as_deref(), Some("bob"), "a prefix is completed by the swipe word");
    }

    #[test]
    fn symbol_page_does_not_focus_swipe_chips() {
        let mut m = Model::new();
        m.tab = 4;
        m.swipe = true;
        m.swipe_alts = vec!["cute".into(), "cure".into(), "core".into()];
        m.sym = true;
        let page = m.focus_in();
        assert_eq!(page.swipes, 0);
        let layout = thor_logic::screen_layout([1240, 1080], 2.0);
        let ws = thor_focus::widgets(&layout, &page);
        assert!(ws.iter().all(|w| !matches!(w.id, Wid::Swipe(_))));
        m.sym = false;
        let page = m.focus_in();
        assert_eq!(page.swipes, 3);
        let ws = thor_focus::widgets(&layout, &page);
        assert!(ws.iter().any(|w| matches!(w.id, Wid::Swipe(_))));
    }

    #[test]
    fn the_auto_scan_button_cycles_and_is_saved_with_the_thor_settings() {
        let mut cfg = crate::config::Config::default();
        assert_eq!(cfg.thor_auto_scan, 0, "a fresh config starts with Auto Wide Scan off");
        let mut m = Model::new();
        m.tab = 0;
        let mut span = 160.0;
        let mut tap = |m: &mut Model, cfg: &mut crate::config::Config| {
            m.hits.clear();
            m.hits.push(([0.0, 0.0, 60.0, 30.0], Kind::AutoScan));
            let down = Touch::Down { id: 0, pos: [10.0, 10.0], tool: 1 };
            m.apply(None, cfg, &[down], [200, 200], [200, 200], &mut span);
            m.apply(None, cfg, &[Touch::Up { id: 0, pos: [10.0, 10.0] }], [200, 200], [200, 200], &mut span);
        };
        let h0 = m.stamp();
        tap(&mut m, &mut cfg);
        assert_eq!((m.auto_scan, cfg.thor_auto_scan), (15, 15));
        assert_ne!(m.stamp(), h0, "the button redraws");
        tap(&mut m, &mut cfg);
        assert_eq!((m.auto_scan, cfg.thor_auto_scan), (20, 20));
        tap(&mut m, &mut cfg);
        assert_eq!((m.auto_scan, cfg.thor_auto_scan), (0, 0));
        tap(&mut m, &mut cfg);
        assert_eq!((m.auto_scan, cfg.thor_auto_scan), (15, 15));
        // An old in-memory 30 is read as 20 s, so the next tap is Off.
        cfg.thor_auto_scan = 30;
        tap(&mut m, &mut cfg);
        assert_eq!((m.auto_scan, cfg.thor_auto_scan), (0, 0));
        // A config changed elsewhere shows on the next pass; an old 30 shows as 20.
        cfg.thor_auto_scan = 20;
        m.apply(None, &mut cfg, &[], [200, 200], [200, 200], &mut span);
        assert_eq!(m.auto_scan, 20);
        cfg.thor_auto_scan = 30;
        m.apply(None, &mut cfg, &[], [200, 200], [200, 200], &mut span);
        assert_eq!(m.auto_scan, 20);

        // Saved and read back; a config without the field (fresh or older) gets Off.
        let dir = std::env::temp_dir().join(format!("vana-thor-autoscan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, b"{}").unwrap();
        assert_eq!(crate::config::Config::load_from(&path).thor_auto_scan, 0);
        cfg.thor_auto_scan = 0;
        cfg.save_to(&path).unwrap();
        assert_eq!(crate::config::Config::load_from(&path).thor_auto_scan, 0);
        // A config saved by 0.3.8 with the old 30 s step loads as 20 s.
        std::fs::write(&path, br#"{"thor_auto_scan":30}"#).unwrap();
        assert_eq!(crate::config::Config::load_from(&path).thor_auto_scan, 20);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn auto_scan_is_off_for_a_fresh_config_and_a_saved_value_is_kept() {
        assert_eq!(crate::config::Config::default().thor_auto_scan, 0);
        assert_eq!(Model::new().auto_scan, 0, "the button shows Off before the config is read");
        assert_eq!(thor_logic::auto_scan_label(0), "Scan Off");
        let dir = std::env::temp_dir().join(format!("vana-thor-public-autoscan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        // An existing player's config keeps the value it holds, including the old default.
        for v in [15u16, 20, 0] {
            std::fs::write(&path, format!(r#"{{"thor_auto_scan":{v}}}"#)).unwrap();
            assert_eq!(crate::config::Config::load_from(&path).thor_auto_scan, v);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn turning_auto_scan_on_shows_the_botting_warning() {
        assert!(thor_logic::AUTO_SCAN_WARNING.contains("botting"));
        let mut cfg = crate::config::Config::default();
        let mut m = Model::new();
        m.tab = 0;
        let mut span = 160.0;
        let mut tap = |m: &mut Model, cfg: &mut crate::config::Config| {
            m.hits.clear();
            m.hits.push(([0.0, 0.0, 60.0, 30.0], Kind::AutoScan));
            let down = Touch::Down { id: 0, pos: [10.0, 10.0], tool: 1 };
            m.apply(None, cfg, &[down], [200, 200], [200, 200], &mut span);
            m.apply(None, cfg, &[Touch::Up { id: 0, pos: [10.0, 10.0] }], [200, 200], [200, 200], &mut span);
        };
        assert!(m.scan_note.is_none());
        let h0 = m.stamp();
        tap(&mut m, &mut cfg);
        assert_eq!(cfg.thor_auto_scan, 15);
        assert!(m.scan_note.is_some(), "Off -> on warns");
        assert_ne!(m.stamp(), h0, "the warning draws");
        tap(&mut m, &mut cfg);
        assert_eq!(cfg.thor_auto_scan, 20);
        assert!(m.scan_note.is_some(), "15 s -> 20 s keeps the warning that is up");
        tap(&mut m, &mut cfg);
        assert_eq!(cfg.thor_auto_scan, 0);
        assert!(m.scan_note.is_none(), "Off clears it");
        // It times out on a later pass.
        tap(&mut m, &mut cfg);
        m.scan_note = Some(std::time::Instant::now());
        m.apply(None, &mut cfg, &[], [200, 200], [200, 200], &mut span);
        assert!(m.scan_note.is_none(), "the warning goes after its time");
    }

    #[test]
    fn the_nm_filter_alone_shows_an_nm() {
        // NM on, Mob off: the NM still shows. NM off hides it even with Mob on.
        assert!(dot_shown(Mark::Mob, true, 8));
        assert!(dot_shown(Mark::Ours, true, 8 | 1));
        assert!(!dot_shown(Mark::Mob, true, 4));
        assert!(!dot_shown(Mark::Mob, false, 8));
        assert!(dot_shown(Mark::Mob, false, 4));
    }

    fn camp_spot(id: &str, kind: &str) -> thor_page::Spot {
        thor_page::Spot {
            op: "list".into(),
            id: id.into(),
            zone: 101,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            r: 40.0,
            lo: 1,
            hi: 5,
            name: id.into(),
            kind: kind.into(),
            on: true,
            dist: 1.0,
            bots: 0,
        }
    }

    #[test]
    fn a_prompt_takes_the_handwritten_word() {
        let mut span = 48.0;
        let mut m = Model::new();
        m.ask = Some(thor_page::Ask::Goto);
        m.ask_text = "Al".into();
        m.handwriting = true;
        m.companion_up = true;
        m.ink_text = "xx".into();
        m.cands = vec!["ice".into()];
        m.act(Kind::Cand(0), None, &mut span);
        assert_eq!(m.ask_text, "Alice");
        assert!(m.ink_text.is_empty(), "the word must not stay queued for the chat line");
        assert!(m.ask == Some(thor_page::Ask::Goto));

        let mut m = Model::new();
        m.ask = Some(thor_page::Ask::Zone);
        m.cands = vec!["zone 230".into()];
        m.act(Kind::Cand(0), None, &mut span);
        assert_eq!(m.ask_text, "230", "an id prompt keeps digits only");
        assert!(m.ink_text.is_empty());

        let mut m = Model::new();
        m.ask = Some(thor_page::Ask::CampName);
        m.cands = vec!["creek bed".into()];
        m.act(Kind::Cand(0), None, &mut span);
        assert_eq!(m.ask_text, "creek bed");

        // Enter on the prompt takes the word that was recognised but not tapped, and leaves nothing for chat.
        let mut m = Model::new();
        m.ask = Some(thor_page::Ask::Goto);
        m.ink_text = "Alice".into();
        m.enter(None);
        assert!(m.ask.is_none());
        assert!(m.ink_text.is_empty());
        assert_eq!(m.picked, "Alice");

        // A word left on the pad belongs to the chat line. The prompt does not take it or throw it away.
        let mut m = Model::new();
        m.handwriting = true;
        m.companion_up = true;
        m.ink_text = "hello".into();
        m.open_ask(None, thor_page::Ask::Goto, "Alice".into());
        assert!(m.ink_text.is_empty(), "the prompt must not keep the word on the pad");
        assert_eq!(m.chat_word, "hello");
        assert_eq!(m.ask_text, "Alice");
        assert_eq!(m.preview_line(None, false), "Goto: Alice");
        m.enter(None);
        assert_eq!(m.picked, "Alice");
        assert_eq!(m.ink_text, "hello", "the word is back on the chat line once the prompt closes");
        assert!(m.chat_word.is_empty());
        assert_eq!(m.preview_line(None, false), "Say: hello");

        // A word written while a prompt is up was for that prompt. A second prompt opened over it
        // hands the word to the first prompt (which closes), not to the chat line.
        let mut m = Model::new();
        m.handwriting = true;
        m.companion_up = true;
        m.open_ask(None, thor_page::Ask::Goto, "Alice".into());
        m.ink_text = "hey".into();
        m.ask_text.clear();
        m.open_ask(None, thor_page::Ask::CampName, String::new());
        assert!(m.chat_word.is_empty(), "the prompt's word does not end up in chat");
        // And it is carried into the new prompt, not lost with the first one.
        assert_eq!(m.ask_text, "hey");
        assert!(m.ink_text.is_empty());

        // A word recognised during the prompt is on the prompt line, then submitted with it.
        let mut m = Model::new();
        m.handwriting = true;
        m.ask = Some(thor_page::Ask::Goto);
        m.ask_text = "Al".into();
        m.ink_text = "ice".into();
        assert_eq!(m.preview_line(None, false), "Goto: Alice");
        m.enter(None);
        assert_eq!(m.picked, "Alice");
        assert!(m.ink_text.is_empty());

        // Enter waits while the stroke is still being recognised, and does not send the prefill alone.
        let mut m = Model::new();
        m.handwriting = true;
        m.ask = Some(thor_page::Ask::Goto);
        m.ask_text = "Alice".into();
        m.ink_wait = true;
        m.enter(None);
        assert_eq!(m.ask, Some(thor_page::Ask::Goto));
        assert_eq!(m.ask_text, "Alice");
    }

    #[test]
    fn a_second_prompt_keeps_the_first_prompts_word() {
        let mut m = Model::new();
        m.handwriting = true;
        m.companion_up = true;
        m.tab = thor_logic::GM_TAB;
        m.open_ask(None, thor_page::Ask::Goto, "Alice".into());
        m.ink_text = "Bob".into();
        // Bring opened over Goto: 'Bob' replaces Bring's prefill.
        m.open_ask(None, thor_page::Ask::Bring, "Alice".into());
        assert_eq!((m.ask, m.ask_text.as_str()), (Some(thor_page::Ask::Bring), "Bob"));
        assert!(m.ink_text.is_empty() && m.chat_word.is_empty());
        m.enter(None);
        assert_eq!(m.pending, Some(thor_page::Pending::Bring("Bob".into())));
        // An id prompt takes only what it can: digits; a word with none leaves its prefill.
        let mut m = Model::new();
        m.handwriting = true;
        m.open_ask(None, thor_page::Ask::Goto, String::new());
        m.ink_text = "17a3".into();
        m.open_ask(None, thor_page::Ask::GotoId, String::new());
        assert_eq!(m.ask_text, "173");
        let mut m = Model::new();
        m.handwriting = true;
        m.open_ask(None, thor_page::Ask::Goto, String::new());
        m.ink_text = "Bob".into();
        m.open_ask(None, thor_page::Ask::Spawn, "5".into());
        assert_eq!(m.ask_text, "5");
        // Nothing written for the first prompt: the new one gets its own prefill.
        let mut m = Model::new();
        m.open_ask(None, thor_page::Ask::Goto, "Alice".into());
        m.open_ask(None, thor_page::Ask::CampName, "creek".into());
        assert_eq!(m.ask_text, "creek");
    }

    #[test]
    fn a_camp_name_asked_on_gm_lands_on_camps_as_a_tab_change() {
        // Asked on GM: Camps opens as a tab change does, at its top and refreshed.
        let mut m = Model::new();
        m.tab = thor_logic::GM_TAB;
        m.scroll = 120.0;
        m.open_ask(None, thor_page::Ask::CampName, String::new());
        m.ask_text = "creek".into();
        m.enter(None);
        assert_eq!(m.tab, thor_logic::CAMPS_TAB);
        assert_eq!(m.camp_name, "creek");
        assert_eq!(m.scroll, 0.0, "not GM's scroll");
        assert!(m.camp.status.is_empty(), "opening Camps does not send the list");
        assert!(m.hits_stale);
        // Asked on Camps: back where it was, as before (no second refresh, the scroll kept).
        let mut m = Model::new();
        m.tab = thor_logic::CAMPS_TAB;
        m.scroll = 40.0;
        m.open_ask(None, thor_page::Ask::CampName, String::new());
        m.ask_text = "ridge".into();
        m.enter(None);
        assert_eq!((m.tab, m.scroll), (thor_logic::CAMPS_TAB, 40.0));
        assert!(m.camp.status.is_empty());
        // A GM prompt returns to GM unchanged.
        let mut m = Model::new();
        m.tab = thor_logic::GM_TAB;
        m.scroll = 30.0;
        m.open_ask(None, thor_page::Ask::Spawn, String::new());
        m.ask_text = "12".into();
        m.enter(None);
        assert_eq!((m.tab, m.scroll), (thor_logic::GM_TAB, 30.0));
    }

    #[cfg(feature = "dev-tools")]
    #[test]
    fn a_spot_tap_in_a_stale_batch_lands() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let sl = thor_logic::screen_layout(screen, density);
        let mut m = Model::new();
        m.note_density(density);
        m.camp.spots = vec![camp_spot("gm-1", "gm"), camp_spot("1842", "built")];
        // Camps opened in this batch; the new spot has no slot yet (never painted).
        m.spot_slots = vec!["gm-1".into()];
        m.tab = thor_logic::CAMPS_TAB;
        m.hits_stale = true;
        let hits = [thor_page::SpotHit { slot: 0, gm: true }, thor_page::SpotHit { slot: 1, gm: false }];
        let ws = thor_focus::widgets_at(&sl, &m.focus_in(), &hits);
        let centre = |r: [f32; 4]| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
        for (slot, sub) in [(0u8, 0u8), (0, 3), (1, 0)] {
            let r = ws.iter().find(|w| w.id == Wid::Spot(slot, sub)).map(|w| w.rect).expect("on screen");
            let k = m.fresh_hit(centre(r), screen, None);
            assert!(matches!(k, Some(Kind::Spot(s, a)) if s == slot && a == sub), "{slot}/{sub}");
        }
        // The slot it named is the one the tap acts on.
        m.press_spot(None, 1, 0);
        assert_eq!(m.camp.status, "Commands send once you are in game.");
    }

    #[test]
    fn the_sort_hint_strip_is_not_the_row_beneath() {
        let mut m = Model::new();
        let list = [0.0, 100.0, 400.0, 300.0];
        m.hits.push((list, Kind::List));
        // The last row runs under the foot strip.
        m.hits.push(([0.0, 370.0, 400.0, 30.0], Kind::Item(0, 5)));
        let r = m.pack_foot_hit(list);
        assert_eq!(r, thor_logic::pack_hint_foot(list));
        let p = [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
        assert!(matches!(m.hit(p), Some(Kind::List)), "a tap on the hint opens no item");
        // Above the strip the row is still the row.
        assert!(matches!(m.hit([200.0, r[1] - 2.0]), Some(Kind::Item(0, 5))));
    }

    #[cfg(feature = "dev-tools")]
    #[test]
    fn a_spot_button_keeps_the_id_it_was_drawn_with() {
        let mut m = Model::new();
        m.camp.spots = vec![camp_spot("gm-9", "gm"), camp_spot("gm-1", "gm")];
        // Drawn when gm-1 was row 0. A reply then put gm-9 first.
        m.spot_slots = vec!["gm-1".into(), "gm-9".into()];
        m.press_spot(None, 0, 3);
        assert_eq!(m.pending, Some(thor_page::Pending::Remove("gm-1".into())));

        let mut m = Model::new();
        m.camp.spots = vec![camp_spot("1842", "built")];
        m.spot_slots = vec!["1842".into()];
        m.press_spot(None, 0, 2);
        assert!(m.pending.is_none());
        assert!(m.camp.status.is_empty(), "radius is not offered on a built spot");
        m.press_spot(None, 0, 0);
        assert_eq!(m.camp.status, "Commands send once you are in game.");

        // Slots left by spots that have gone are reused. A button still on screen keeps its slot.
        let mut m = Model::new();
        m.spot_slots = (0..255).map(|i| format!("old-{i}")).collect();
        m.camp.spots = vec![camp_spot("new-1", "gm")];
        let hits = m.spot_hits();
        assert_eq!(hits.len(), 1);
        assert_eq!(m.spot_slots[hits[0].slot as usize], "new-1");
        m.press_spot(None, hits[0].slot, 3);
        assert_eq!(m.pending, Some(thor_page::Pending::Remove("new-1".into())));

        let mut m = Model::new();
        m.spot_slots = vec!["gone".into()];
        m.hits = vec![([0.0; 4], Kind::Spot(0, 0))];
        m.camp.spots = vec![camp_spot("new-1", "gm")];
        let hits = m.spot_hits();
        assert_eq!(m.spot_slots[0], "gone", "a drawn button still names the spot it was drawn for");
        assert_eq!(m.spot_slots[hits[0].slot as usize], "new-1");
        assert_ne!(hits[0].slot, 0);
    }

    #[test]
    fn spot_slots_are_reclaimed_once_per_pass() {
        let mut m = Model::new();
        m.spot_slots = vec!["gone".into()];
        m.camp.spots = (0..200).map(|i| camp_spot(&format!("id-{i}"), "gm")).collect();
        m.reclaim_n = 0;
        let hits = m.spot_hits();
        assert_eq!(hits.len(), 200);
        assert_eq!(m.reclaim_n, 1, "one reclaim for the whole list, not one per spot");
        assert_eq!(m.spot_slots[hits[0].slot as usize], "id-0");

        // The camps draw reclaims once, then looks each spot up.
        m.reclaim_n = 0;
        m.reclaim_slots();
        for spot in m.camp.spots.clone() {
            assert!(m.slot_for(&spot.id).is_some());
        }
        assert_eq!(m.reclaim_n, 1);
    }

    #[cfg(feature = "dev-tools")]
    #[test]
    fn a_manual_refresh_clears_the_wait_and_only_the_actions_reply_fires_it() {
        let t0 = std::time::Instant::now();
        let sent = |line: &str| thor_page::on_say(line, false, 0, thor_page::Said::Sent);
        // Toggle A, then a manual Refresh goes out: that list is the refresh, nothing else is queued.
        let mut m = Model::new();
        let toggle = "/say !botcamp off gm-1 --json";
        m.after_send(toggle, sent(toggle), t0);
        assert_eq!(m.refresh_wait.as_ref().map(|w| w.op.as_str()), Some("off"));
        let list = format!("/say {}", thor_page::REFRESH);
        m.after_send(&list, sent(&list), t0);
        assert!(m.refresh_wait.is_none(), "the manual list clears the armed wait");
        assert!(m.camp.fresh);
        assert!(!m.fire_refresh(&["list".into()], t0));
        assert!(m.queued.is_empty(), "no second list");

        // An action's wait ignores list replies and fires on its own op.
        let mut m = Model::new();
        m.after_send(toggle, sent(toggle), t0);
        assert!(!m.fire_refresh(&["list".into()], t0), "a reply to an earlier list does not fire it");
        assert!(m.queued.is_empty());
        assert!(m.fire_refresh(&["off".into()], t0));
        assert_eq!(m.queued.len(), 1);
        assert!(m.queued[0].line.contains(thor_page::REFRESH));

        // A line that did not go out arms nothing.
        let mut m = Model::new();
        m.after_send(toggle, thor_page::on_say(toggle, false, 0, thor_page::Said::Handled), t0);
        assert!(m.refresh_wait.is_none(), "a mod took it: no reply is coming");
    }

    #[test]
    fn a_parked_chat_word_is_never_overwritten() {
        // 'hello' is parked by Goto. 'Bob' written for that prompt goes to the prompt when a second
        // GM button opens another one, not over 'hello'.
        let mut m = Model::new();
        m.handwriting = true;
        m.companion_up = true;
        m.ink_text = "hello".into();
        m.open_ask(None, thor_page::Ask::Goto, String::new());
        assert_eq!(m.chat_word, "hello");
        m.ink_text = "Bob".into();
        m.open_ask(None, thor_page::Ask::Bring, String::new());
        assert_eq!(m.chat_word, "hello", "the parked word survives a second prompt");
        assert!(m.ink_text.is_empty());
        m.enter(None);
        assert_eq!(m.ink_text, "hello", "the chat line gets its own word back, not the prompt's");

        // A second word that the line cannot take joins the first instead of replacing it.
        let mut m = Model::new();
        m.chat_word = "hello".into();
        m.ink_text = "there".into();
        m.keep_chat_word(None);
        assert_eq!(m.chat_word, "hello there");
        // A word on the pad when the prompt closes does not keep the parked one away.
        let mut m = Model::new();
        m.chat_word = "hello".into();
        m.ink_text = "again".into();
        m.restore_chat_word();
        assert_eq!(m.ink_text, "hello again");
        assert!(m.chat_word.is_empty());
    }

    #[test]
    fn an_overflowing_keyboard_does_not_arm_a_swipe() {
        let mut m = Model::new();
        m.swipe = true;
        m.press = Some(Kind::Char('e'));
        m.keys_overflow = true;
        m.arm_swipe([10.0, 10.0], std::time::Instant::now());
        assert!(!m.swiping, "a scrolling keyboard keeps the drag for scrolling");
        m.keys_overflow = false;
        m.arm_swipe([10.0, 10.0], std::time::Instant::now());
        assert!(m.swiping, "a keyboard that fits still swipes");
    }

    #[test]
    fn a_new_press_finishes_the_swipe_already_on_the_keys() {
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [200u32, 200];
        let lay = |p: [f32; 2]| [p[0] * 10.0, p[1] * 10.0];
        let prime = |m: &mut Model| {
            m.tab = 5;
            m.search_on = true;
            m.swipe = true;
            // Layout is swipe space times ten, so a slide clears 12px and still decodes.
            m.swipe_q = [0.0, 0.0];
            m.swipe_p = [90.0, 0.0];
            m.swipe_a = [5.0, 10.0];
            m.swipe_key = 10.0;
            let start = lay(crate::client::swipe::trace("cure")[0]);
            m.hits.push(([start[0] - 4.0, start[1] - 4.0, 8.0, 8.0], Kind::Char('c')));
            m.hits.push(([8.0, 8.0, 6.0, 6.0], Kind::Char('a')));
        };
        let draw = |id: i32, then_new: bool, same_id: bool| -> Vec<Touch> {
            let path = crate::client::swipe::trace("cure");
            let mut ev = Vec::new();
            ev.push(Touch::Down { id, pos: lay(path[0]), tool: 1 });
            for p in path.iter().skip(1) {
                ev.push(Touch::Move { id, pos: lay(*p) });
            }
            ev.push(Touch::Up { id, pos: lay(*path.last().unwrap()) });
            if then_new {
                let nid = if same_id { id } else { id + 1 };
                ev.push(Touch::Down { id: nid, pos: [10.0, 10.0], tool: 1 });
            }
            ev
        };

        let mut m = Model::new();
        prime(&mut m);
        m.apply(None, &mut cfg, &draw(1, true, false), box_, box_, &mut span);
        assert!(m.search.contains("cure"), "the trail is decoded before the new press: {}", m.search);
        assert!(m.swiping, "the new press starts its own swipe");
        assert_eq!(m.trail, vec![[10.0, 10.0]]);

        // The lifted finger's last sample shares the batch with the new press.
        let mut m = Model::new();
        prime(&mut m);
        m.apply(None, &mut cfg, &draw(1, true, false), box_, box_, &mut span);
        assert!(m.search.contains("cure"), "the last sample is part of the old word: {}", m.search);
        assert_eq!(m.trail, vec![[10.0, 10.0]], "the old point is not the new swipe");

        // Android reuses pointer id 0. The new finger's sample stays off the word that just closed.
        let mut m = Model::new();
        prime(&mut m);
        let mut ev = draw(0, true, true);
        ev.push(Touch::Move { id: 0, pos: [1.5, 2.0] });
        m.apply(None, &mut cfg, &ev, box_, box_, &mut span);
        assert!(m.search.contains("cure"), "the new finger's point stayed off the old word: {}", m.search);
        assert_eq!(m.trail, vec![[10.0, 10.0], [1.5, 2.0]], "the new finger's point starts the new swipe");
    }

    #[test]
    fn enter_keeps_the_swipe_offer_when_the_send_is_held() {
        let mut m = ready("hello");
        m.ink_wait = true;
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        assert!(!m.finish_enter(None, InkCommit::Hold));
        assert_eq!(m.swipe_word, "cure ");
        assert_eq!(m.swipe_alts, vec!["cute".to_string()]);
        assert_eq!(m.ink_note, "Wait for the word.");
        assert!(m.finish_enter(None, InkCommit::Done));
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty());
    }

    #[test]
    fn handwriting_off_keeps_a_missing_recognizer_and_a_ready_model() {
        let mut m = Model::new();
        m.handwriting = true;
        m.ink_state = 1;
        m.note_handwriting(false);
        assert_eq!(m.ink_state, 1);
        m.note_handwriting(true);
        assert_eq!(m.ink_state, 1);
        assert!(!m.ink_on(), "state 1 stays unavailable, so Write does not come back");

        m.ink_state = 5;
        m.note_handwriting(false);
        assert_eq!(m.ink_state, 5);
        m.note_handwriting(true);
        assert!(m.dispatch_ready());
        assert_eq!(m.download_note(), "");

        m.ink_state = 3;
        m.note_handwriting(false);
        assert_eq!(m.ink_state, 0, "a download that was waiting is forgotten");
        m.handwriting = true;
        m.ink_state = 4;
        m.note_handwriting(false);
        assert_eq!(m.ink_state, 0, "a download that was running is forgotten");
        m.handwriting = true;
        m.ink_state = 2;
        m.note_handwriting(false);
        assert_eq!(m.ink_state, 2, "needs-the-model stays needs-the-model");
    }

    #[test]
    fn turning_handwriting_off_drops_a_parked_swipe() {
        let mut m = ready("hello");
        m.ink_wait = true;
        m.insert_swipe(None, vec!["cure".into(), "cute".into()]);
        assert_eq!(m.swipe_hold.len(), 1);
        m.note_handwriting(false);
        assert!(m.swipe_hold.is_empty());
        assert_eq!(m.commit_ink(None, true), InkCommit::Done);
        assert!(m.swipe_word.is_empty(), "a parked swipe must not land on a later line");

        // The pad can already be empty. The early return still drops the swipe that was waiting.
        let mut m = Model::new();
        m.handwriting = true;
        m.swipe_hold = vec![vec!["haste".into()]];
        assert!(m.take_pending_ink().is_empty());
        assert!(m.swipe_hold.is_empty());
        assert_eq!(m.commit_ink(None, true), InkCommit::Done);
        assert!(m.swipe_word.is_empty(), "the swipe is not flushed after the word was dropped");
    }

    #[test]
    fn a_parked_swipe_is_inserted_ahead_of_a_leftover_enter() {
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: Some(egui::Key::Enter),
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        // What `flush_swipe_hold` sees after it has applied everything already ahead of Enter:
        // the Enter is still queued, and `place_swipe` has appended the word behind it.
        let mut queued = vec![enter.clone()];
        let already = queued.len();
        queued.push(egui::Event::Text("cure ".into()));
        super::insert_ahead_of_enter(&mut queued, already);
        let (before, after) = super::split_before_enter(queued);
        assert!(matches!(before.as_slice(), [egui::Event::Text(t)] if t == "cure "));
        assert!(matches!(after.as_slice(), [egui::Event::Key { key: egui::Key::Enter, pressed: true, .. }]));

        // Nothing was waiting. The appended word stays at the end.
        let mut queued = vec![egui::Event::Text("cure ".into())];
        super::insert_ahead_of_enter(&mut queued, 0);
        assert!(matches!(queued.as_slice(), [egui::Event::Text(t)] if t == "cure "));
    }

    #[test]
    fn a_tap_and_a_new_press_in_one_frame_types_each_key_once() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('a')));
        m.hits.push(([30.0, 0.0, 20.0, 20.0], Kind::Char('b')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(None, &mut cfg, &[Touch::Down { id: 0, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span);
        assert!(matches!(m.press, Some(Kind::Char('a'))));
        // A's lift and B's down arrive together. B is held, and A is not typed twice.
        m.apply(
            None,
            &mut cfg,
            &[Touch::Up { id: 0, pos: [10.0, 10.0] }, Touch::Down { id: 0, pos: [40.0, 10.0], tool: 1 }],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "a");
        assert!(matches!(m.press, Some(Kind::Char('b'))));
        m.apply(None, &mut cfg, &[Touch::Up { id: 0, pos: [40.0, 10.0] }], box_, box_, &mut span);
        assert_eq!(m.search, "ab");
    }

    #[test]
    fn game_enter_with_handwriting_off_drops_the_swipe() {
        let mut m = Model::new();
        assert!(!m.handwriting);
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        m.swipe_hold = vec![vec!["haste".into()]];
        // The game's Enter returns before `commit_pending` when handwriting is off.
        m.drop_swipe_for_game_enter();
        assert!(m.swipe_word.is_empty() && m.swipe_alts.is_empty() && m.swipe_hold.is_empty());
        assert_eq!(m.commit_ink(None, false), InkCommit::Done);
        assert!(m.swipe_word.is_empty(), "the parked swipe is not flushed into the line");

        // Search is not that send. The swipe stays, as `commit_pending` already keeps it.
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        m.swipe_hold = vec![vec!["haste".into()]];
        m.drop_swipe_for_game_enter();
        assert_eq!(m.swipe_word, "cure ");
        assert_eq!(m.swipe_alts, vec!["cute".to_string()]);
        assert_eq!(m.swipe_hold, vec![vec!["haste".to_string()]]);

        let mut m = Model::new();
        m.tell = Some("bob".into());
        m.swipe_word = "cure ".into();
        m.swipe_alts = vec!["cute".into()];
        m.swipe_hold = vec![vec!["haste".into()]];
        m.drop_swipe_for_game_enter();
        assert_eq!(m.swipe_word, "cure ");
        assert_eq!(m.swipe_hold.len(), 1);
    }

    #[test]
    fn one_frame_taps_type_hello_world() {
        use super::super::thor::{TouchEv, gesture_from_batch};
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let keys = ['h', 'e', 'l', 'o', 'w', 'r', 'd', ' '];
        for (i, ch) in keys.iter().enumerate() {
            let kind = if *ch == ' ' { Kind::Space } else { Kind::Char(*ch) };
            m.hits.push(([i as f32 * 24.0, 0.0, 20.0, 20.0], kind));
        }
        let phrase = "hello world";
        for ch in phrase.chars() {
            let i = keys.iter().position(|c| *c == ch).unwrap();
            let x = i as f32 * 24.0 + 10.0;
            let y = 10.0;
            let ev = gesture_from_batch(
                vec![
                    TouchEv { action: 0, id: 0, x, y, tool: 1, at: None },
                    TouchEv { action: 1, id: 0, x, y, tool: 1, at: None },
                ],
                false,
            );
            m.apply(None, &mut cfg, &ev, box_, box_, &mut span);
            assert!(m.press.is_none(), "the highlight stays up after {ch}");
            assert!(!m.swiping, "a tap must not leave a swipe armed after {ch}");
        }
        assert_eq!(m.search, phrase);
        assert!(m.swipe_word.is_empty(), "taps are not a swipe: {}", m.swipe_word);
    }

    #[test]
    fn quick_taps_in_one_batch_type_hello() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let keys = ['h', 'e', 'l', 'o'];
        for (i, ch) in keys.iter().enumerate() {
            m.hits.push(([i as f32 * 24.0, 0.0, 20.0, 20.0], Kind::Char(*ch)));
        }
        let mut batch = Vec::new();
        for ch in "hello".chars() {
            let i = keys.iter().position(|c| *c == ch).unwrap();
            let pos = [i as f32 * 24.0 + 10.0, 10.0];
            // One pointer id, reused, the way Android numbers a series of taps.
            batch.push(Touch::Down { id: 0, pos, tool: 1 });
            batch.push(Touch::Up { id: 0, pos });
        }
        m.apply(None, &mut cfg, &batch, box_, box_, &mut span);
        assert_eq!(m.search, "hello");
        assert!(m.press.is_none());
        assert!(m.swipe_word.is_empty());
    }

    #[test]
    fn two_thumb_rollover_types_hi() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('h')));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('i')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        // H is still down when I lands. H is typed now, and I is typed when it lifts.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Down { id: 2, pos: [50.0, 10.0], tool: 1 },
                Touch::Up { id: 1, pos: [10.0, 10.0] },
                Touch::Up { id: 2, pos: [50.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "hi");
        assert!(m.press.is_none());
        assert!(m.swipe_word.is_empty(), "rollover is taps, not a swipe: {}", m.swipe_word);
    }

    #[test]
    fn a_lift_and_a_full_tap_in_one_batch_types_both_keys() {
        use super::super::thor::{TouchEv, gesture_from_batch};
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('a')));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('b')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let down = gesture_from_batch(vec![TouchEv { action: 0, id: 0, x: 10.0, y: 10.0, tool: 1, at: None }], false);
        m.apply(None, &mut cfg, &down, box_, box_, &mut span);
        assert!(matches!(m.press, Some(Kind::Char('a'))));
        // A's lift and B's whole tap arrive together. B must still be typed, and A must not be lost.
        let g = gesture_from_batch(
            vec![
                TouchEv { action: 1, id: 0, x: 10.0, y: 10.0, tool: 1, at: None },
                TouchEv { action: 0, id: 0, x: 50.0, y: 10.0, tool: 1, at: None },
                TouchEv { action: 1, id: 0, x: 50.0, y: 10.0, tool: 1, at: None },
            ],
            false,
        );
        m.apply(None, &mut cfg, &g, box_, box_, &mut span);
        assert_eq!(m.search, "ab");
        assert!(m.press.is_none());
        assert!(!m.swiping);
        assert!(m.swipe_word.is_empty(), "neither tap is a swipe: {}", m.swipe_word);
    }

    #[test]
    fn a_drag_release_and_a_tap_in_one_batch_still_types_the_key() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('a')));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('b')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [100u32, 100];
        // The drag is long enough to swallow A. B went down and up in the same batch, so B is still typed.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [10.0, 50.0] },
                Touch::Up { id: 1, pos: [10.0, 50.0] },
                Touch::Down { id: 1, pos: [50.0, 10.0], tool: 1 },
                Touch::Up { id: 1, pos: [50.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "b");
        assert!(m.press.is_none(), "a flick does not leave the key highlighted");
        assert!(!m.swiping);
        assert!(m.swipe_word.is_empty(), "the drag did not decode: {}", m.swipe_word);
    }

    #[test]
    fn a_non_moving_lift_beside_a_new_press_still_types() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('a')));
        m.hits.push(([40.0, 0.0, 30.0, 30.0], Kind::Char('b')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [100u32, 100];
        // 6px of jitter is inside the 8 dp slop, so the lift is a tap.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [16.0, 10.0] },
                Touch::Up { id: 1, pos: [16.0, 10.0] },
                Touch::Down { id: 2, pos: [50.0, 10.0], tool: 1 },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "a");
        assert!(matches!(m.press, Some(Kind::Char('b'))));
        assert!(m.swipe_word.is_empty(), "jitter is not a word: {}", m.swipe_word);
    }

    fn ink_ready() -> (Model, crate::config::Config) {
        let mut m = Model::new();
        m.handwriting = true;
        m.write = true;
        m.tab = 4;
        m.ink_state = 5;
        m.pad_rect = [0.0, 0.0, 100.0, 100.0];
        let mut cfg = crate::config::Config::default();
        cfg.thor_handwriting = true;
        (m, cfg)
    }

    #[test]
    fn a_new_down_keeps_the_last_ink_sample_and_closes_the_stroke() {
        let (mut m, mut cfg) = ink_ready();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let stylus = |id, x, y| Touch::Down { id, pos: [x, y], tool: 2 };
        m.apply(None, &mut cfg, &[stylus(1, 5.0, 5.0)], box_, box_, &mut span);
        m.apply(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [40.0, 8.0] }, Touch::Up { id: 1, pos: [40.0, 8.0] }, stylus(2, 10.0, 70.0)],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.strokes.len(), 1, "the stroke closes when the next finger lands");
        assert!(
            m.strokes[0].iter().any(|p| (p[0] - 40.0).abs() < 0.5 && (p[1] - 8.0).abs() < 0.5),
            "the lift is the last sample: {:?}",
            m.strokes[0]
        );
        assert!(m.strokes[0].iter().any(|p| (p[0] - 5.0).abs() < 0.5), "the down is kept: {:?}", m.strokes[0]);
        assert!(m.inking, "the new down starts the next stroke");
        assert_eq!(m.live, vec![[10.0, 70.0]]);
    }

    #[test]
    fn a_new_stroke_that_also_lifts_keeps_its_own_sample() {
        let (mut m, mut cfg) = ink_ready();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [5.0, 5.0], tool: 2 },
                Touch::Move { id: 1, pos: [40.0, 8.0] },
                Touch::Up { id: 1, pos: [40.0, 8.0] },
                Touch::Down { id: 2, pos: [10.0, 70.0], tool: 2 },
                Touch::Up { id: 2, pos: [18.0, 74.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.strokes.len(), 2, "both strokes close: {:?}", m.strokes);
        assert!(
            m.strokes[0].iter().any(|p| (p[0] - 40.0).abs() < 0.5 && (p[1] - 8.0).abs() < 0.5),
            "the first stroke keeps its own lift: {:?}",
            m.strokes[0]
        );
        assert!(
            m.strokes[0].iter().all(|p| (p[0] - 18.0).abs() > 0.5 || (p[1] - 74.0).abs() > 0.5),
            "the new lift stays off the first stroke: {:?}",
            m.strokes[0]
        );
        assert!(
            m.strokes[1].iter().any(|p| (p[0] - 18.0).abs() < 0.5 && (p[1] - 74.0).abs() < 0.5),
            "the second stroke keeps its lift: {:?}",
            m.strokes[1]
        );
        assert!(
            m.strokes[1].iter().any(|p| (p[0] - 10.0).abs() < 0.5 && (p[1] - 70.0).abs() < 0.5),
            "the second stroke keeps its down: {:?}",
            m.strokes[1]
        );
        assert!(!m.inking);
        assert!(m.live.is_empty());
    }

    #[test]
    fn an_up_off_the_last_move_stays_on_the_stroke_that_closed() {
        let (mut m, mut cfg) = ink_ready();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [5.0, 5.0], tool: 2 },
                Touch::Move { id: 1, pos: [40.0, 8.0] },
                Touch::Up { id: 1, pos: [40.0, 30.0] },
                Touch::Down { id: 2, pos: [10.0, 70.0], tool: 2 },
                Touch::Up { id: 2, pos: [18.0, 74.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(
            m.strokes[0].iter().any(|p| (p[0] - 40.0).abs() < 0.5 && (p[1] - 8.0).abs() < 0.5),
            "the move stays on the stroke: {:?}",
            m.strokes[0]
        );
        assert!(
            m.strokes[0].iter().any(|p| (p[0] - 40.0).abs() < 0.5 && (p[1] - 30.0).abs() < 0.5),
            "the closed stroke keeps the up: {:?}",
            m.strokes[0]
        );
        assert!(
            m.strokes[0].iter().all(|p| (p[0] - 18.0).abs() > 0.5 || (p[1] - 74.0).abs() > 0.5),
            "the new lift stays off the first stroke: {:?}",
            m.strokes[0]
        );
        assert!(
            m.strokes[1].iter().any(|p| (p[0] - 18.0).abs() < 0.5 && (p[1] - 74.0).abs() < 0.5),
            "the second stroke keeps its own up: {:?}",
            m.strokes[1]
        );
    }

    #[test]
    fn a_back_tap_deletes_when_the_next_finger_slides() {
        use super::super::thor::{TouchEv, gesture_from_batch};
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.search = "ab".into();
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Back));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('c')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let down = gesture_from_batch(vec![TouchEv { action: 0, id: 0, x: 10.0, y: 10.0, tool: 1, at: None }], false);
        m.apply(None, &mut cfg, &down, box_, box_, &mut span);
        assert!(matches!(m.press, Some(Kind::Back)));
        let g = gesture_from_batch(
            vec![
                TouchEv { action: 1, id: 0, x: 10.0, y: 10.0, tool: 1, at: None },
                TouchEv { action: 0, id: 0, x: 50.0, y: 10.0, tool: 1, at: None },
                TouchEv { action: 2, id: 0, x: 80.0, y: 40.0, tool: 1, at: None },
            ],
            false,
        );
        m.apply(None, &mut cfg, &g, box_, box_, &mut span);
        assert_eq!(m.search, "a");
        assert!(!m.search.contains('c'), "the slide is not a key");
    }

    #[test]
    fn a_lifted_drag_still_scrolls_the_list_and_pans_the_map() {
        let mut m = Model::new();
        m.tab = 3;
        m.list_len = 20;
        m.list_rows = 5.0;
        m.row_h = 20.0;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::List));
        m.hits.push(([80.0, 0.0, 20.0, 20.0], Kind::Char('a')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        // The list finger slides, then another finger lands. The rows already moved stay moved.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [10.0, -30.0] },
                Touch::Down { id: 2, pos: [90.0, 10.0], tool: 1 },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!((m.scroll - 2.0).abs() < 0.01, "the list keeps the movement before the new press: {}", m.scroll);

        let mut m = Model::new();
        m.tab = 0;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Zoom(1)));
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [200.0, 200.0], tool: 1 },
                Touch::Move { id: 1, pos: [230.0, 190.0] },
                Touch::Down { id: 2, pos: [10.0, 10.0], tool: 1 },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!((m.map_pan[0] - -30.0).abs() < 0.01, "the map keeps the pan before the new press: {:?}", m.map_pan);
        assert!((m.map_pan[1] - 10.0).abs() < 0.01, "{:?}", m.map_pan);
    }

    #[test]
    fn a_drag_in_one_batch_leaves_no_press() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('q')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [10.0, 40.0] },
                Touch::Up { id: 1, pos: [10.0, 60.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(m.press.is_none(), "the flick must not leave a highlighted key");
        assert!(m.search.is_empty(), "a flick is not a tap");
        assert!(!m.finger_down());
    }

    #[test]
    fn a_cancel_drops_the_finger_and_the_next_down_is_new() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('a')));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('b')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Cancel,
                Touch::Down { id: 2, pos: [50.0, 10.0], tool: 1 },
                Touch::Up { id: 2, pos: [50.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "b", "the cancelled finger is not a key");
        assert!(m.press.is_none());
        assert!(!m.finger_down());

        // A cancel closes the stroke that was already on the pad.
        let (mut m, mut cfg) = ink_ready();
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 2 }], box_, box_, &mut span);
        m.apply(None, &mut cfg, &[Touch::Cancel], box_, box_, &mut span);
        assert!(!m.inking);
        assert!(m.live.is_empty());
        assert_eq!(m.strokes.len(), 1);
        assert!(!m.finger_down());
    }

    #[test]
    fn a_swipe_start_and_end_in_one_batch_decodes() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.swipe_q = [0.0, 0.0];
        m.swipe_p = [90.0, 0.0];
        m.swipe_a = [5.0, 10.0];
        m.swipe_key = 10.0;
        let path = crate::client::swipe::trace("cure");
        let lay = |p: [f32; 2]| [p[0] * 10.0, p[1] * 10.0];
        let start = lay(path[0]);
        m.hits.push(([start[0] - 4.0, start[1] - 4.0, 8.0, 8.0], Kind::Char('c')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [200u32, 200];
        let mut ev = vec![Touch::Down { id: 1, pos: start, tool: 1 }];
        for p in path.iter().skip(1) {
            ev.push(Touch::Move { id: 1, pos: lay(*p) });
        }
        ev.push(Touch::Up { id: 1, pos: lay(*path.last().unwrap()) });
        m.apply(None, &mut cfg, &ev, box_, box_, &mut span);
        assert!(m.search.contains("cure"), "one batch decodes the word: {}", m.search);
        assert!(m.press.is_none());
        assert!(!m.swiping);
    }

    #[test]
    fn a_palm_does_not_cancel_a_stylus_and_an_eraser_is_a_stylus() {
        let (mut m, mut cfg) = ink_ready();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(None, &mut cfg, &[Touch::Down { id: 7, pos: [10.0, 10.0], tool: 2 }], box_, box_, &mut span);
        assert!(m.inking);
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Move { id: 7, pos: [48.0, 14.0] },
                Touch::Move { id: 3, pos: [12.0, 90.0] },
                Touch::Down { id: 4, pos: [18.0, 96.0], tool: 1 },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(m.inking, "a palm does not take the stroke");
        assert!(m.live.iter().all(|p| p[1] < 40.0), "the palm is not a sample: {:?}", m.live);
        assert!(m.finger_down());

        // The eraser is a stylus. A finger beside it is still a palm.
        let (mut m, mut cfg) = ink_ready();
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 4 }], box_, box_, &mut span);
        assert!(m.inking);
        m.apply(None, &mut cfg, &[Touch::Down { id: 2, pos: [40.0, 80.0], tool: 1 }], box_, box_, &mut span);
        assert!(m.inking, "a finger beside the eraser is a palm");
        assert_eq!(m.live, vec![[10.0, 10.0]]);

        // Unknown (Java's 0) is a palm too. A second stylus is a real contact.
        let (mut m, mut cfg) = ink_ready();
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 2 }], box_, box_, &mut span);
        m.apply(None, &mut cfg, &[Touch::Down { id: 3, pos: [12.0, 90.0], tool: 0 }], box_, box_, &mut span);
        assert!(m.inking);
        assert_eq!(m.live, vec![[10.0, 10.0]]);
        // The eraser lands before the first stylus has slid, so the first dot is committed and the eraser draws.
        m.apply(None, &mut cfg, &[Touch::Down { id: 2, pos: [20.0, 20.0], tool: 4 }], box_, box_, &mut span);
        assert!(m.inking, "the eraser becomes the pen");
        assert_eq!(m.live, vec![[20.0, 20.0]]);
        assert!(!m.strokes.is_empty(), "the first stylus's dot was closed, not dropped");
    }

    #[test]
    fn pinch_uses_two_of_three_fingers() {
        let mut m = Model::new();
        m.tab = 0;
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [400u32, 400];
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [0.0, 0.0], tool: 1 }], box_, box_, &mut span);
        m.apply(None, &mut cfg, &[Touch::Move { id: 1, pos: [40.0, 0.0] }], box_, box_, &mut span);
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [100.0, 0.0], tool: 1 }, Touch::Move { id: 2, pos: [140.0, 0.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(m.pinching(), "two fingers that have both slid pinch");
        assert!((span - 160.0).abs() < 0.01, "the sample that starts the pair does not zoom");
        let started = span;
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 3, pos: [0.0, 200.0], tool: 1 }, Touch::Move { id: 3, pos: [0.0, 260.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!((span - started).abs() < 0.01, "a third finger does not join the pair");
        m.apply(None, &mut cfg, &[Touch::Move { id: 2, pos: [220.0, 0.0] }], box_, box_, &mut span);
        assert!(span < started, "the original pair still zooms: {span}");
        let zoomed = span;
        m.apply(None, &mut cfg, &[Touch::Up { id: 1, pos: [40.0, 0.0] }], box_, box_, &mut span);
        assert!(!m.pinching(), "the pair broke when one finger lifted");
        m.apply(
            None,
            &mut cfg,
            &[Touch::Move { id: 2, pos: [220.0, 0.0] }, Touch::Move { id: 3, pos: [0.0, 260.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(m.pinching(), "the two that remain start a new pair");
        assert!((span - zoomed).abs() < 0.01, "their first sample does not zoom");
        m.apply(None, &mut cfg, &[Touch::Move { id: 2, pos: [300.0, 0.0] }], box_, box_, &mut span);
        assert!(span < zoomed, "the new pair zooms on the next sample: {span}");
        // The finger left over is not a key.
        m.apply(
            None,
            &mut cfg,
            &[Touch::Up { id: 3, pos: [0.0, 260.0] }, Touch::Up { id: 2, pos: [300.0, 0.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.finger_down());
        assert!(m.press.is_none());
    }

    #[test]
    fn a_down_up_flick_does_not_type_the_key() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Char('a')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        // No move event. The up is 40px from the down, so this is a flick, not a tap.
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }, Touch::Up { id: 1, pos: [10.0, 50.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(m.search.is_empty(), "a flick with no move event is not a tap: {}", m.search);
        assert!(m.press.is_none());
        assert!(m.swipe_word.is_empty(), "the flick did not decode: {}", m.swipe_word);

        // 8 px is the 8 dp slop at density 1, so this is still the key.
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }, Touch::Up { id: 1, pos: [18.0, 10.0] }],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "a");
    }

    #[test]
    fn a_still_second_finger_keeps_a_third_out_of_the_pinch() {
        let mut m = Model::new();
        m.tab = 0;
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [400u32, 400];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [0.0, 0.0], tool: 1 },
                Touch::Move { id: 1, pos: [40.0, 0.0] },
                Touch::Down { id: 2, pos: [100.0, 0.0], tool: 1 },
                Touch::Down { id: 3, pos: [0.0, 200.0], tool: 1 },
                Touch::Move { id: 3, pos: [0.0, 280.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(
            !m.pinching(),
            "a drag from before the partner landed is not a pinch, and the third finger is not in it"
        );
        assert!((span - 160.0).abs() < 0.01, "the third finger does not zoom");
        m.apply(None, &mut cfg, &[Touch::Move { id: 2, pos: [160.0, 0.0] }], box_, box_, &mut span);
        assert!(m.pinching(), "the finger that landed second starts the pinch");
        assert!((span - 160.0).abs() < 0.01, "the sample that starts the pinch does not zoom");
        m.apply(None, &mut cfg, &[Touch::Move { id: 2, pos: [240.0, 0.0] }], box_, box_, &mut span);
        assert!(m.pinching(), "the finger that landed second is still the pair");
        assert!(span < 160.0, "that finger zooms; the third did not take its place: {span}");
    }

    #[test]
    fn two_thumb_his_types_while_h_rests() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('h')));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('i')));
        m.hits.push(([80.0, 0.0, 20.0, 20.0], Kind::Char('s')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [200u32, 100];
        // H stays down. I rolls over and lifts. S lands while H is still resting.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Down { id: 2, pos: [50.0, 10.0], tool: 1 },
                Touch::Up { id: 2, pos: [50.0, 10.0] },
                Touch::Down { id: 0, pos: [90.0, 10.0], tool: 1 },
                Touch::Up { id: 0, pos: [90.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "his");
        assert!(m.contacts.contains_key(&1), "H is still down");
        assert!(!m.finger_down());

        // A stylus beside that leftover finger still becomes the pen.
        let (mut pen, mut cfg) = ink_ready();
        pen.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span);
        pen.apply(None, &mut cfg, &[Touch::Down { id: 2, pos: [30.0, 30.0], tool: 1 }], box_, box_, &mut span);
        pen.apply(None, &mut cfg, &[Touch::Up { id: 2, pos: [30.0, 30.0] }], box_, box_, &mut span);
        assert!(pen.contacts.contains_key(&1));
        assert!(pen.primary.is_none());
        pen.apply(None, &mut cfg, &[Touch::Down { id: 3, pos: [12.0, 12.0], tool: 2 }], box_, box_, &mut span);
        assert!(pen.inking, "the stylus is the pen, not a palm dropped beside the leftover finger");
        assert_eq!(pen.primary, Some(3));
    }

    #[test]
    fn abandon_drops_the_partial_stroke_and_the_finger() {
        let mut m = Model::new();
        m.inking = true;
        m.live = vec![[1.0, 1.0], [2.0, 2.0]];
        m.primary = Some(0);
        m.down_at = Some(std::time::Instant::now());
        m.contacts.insert(
            0,
            super::Contact {
                pos: [1.0, 1.0],
                origin: [1.0, 1.0],
                tool: 2,
                moved: false,
                pair_from: [1.0, 1.0],
                pair_moved: false,
                dragged_at_pair: false,
            },
        );
        m.abandon();
        assert!(m.strokes.is_empty(), "a paint failure does not recognise a half stroke");
        assert!(m.live.is_empty());
        assert!(!m.recognize);
        assert!(m.contacts.is_empty());
        assert!(!m.finger_down());
    }

    #[test]
    fn surface_dropped_mid_hold_stops_deleting_and_the_next_tap_works() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.search = "abcd".into();
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Back));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('s')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let ms = |n| std::time::Duration::from_millis(n);
        let mut at = |m: &mut Model, t, ev: &[Touch]| {
            m.apply_at(None, &mut cfg, ev, box_, box_, &mut span, t0 + t);
        };
        at(&mut m, ms(0), &[Touch::Down { id: 0, pos: [10.0, 10.0], tool: 1 }]);
        at(&mut m, ms(500), &[]);
        assert_eq!(m.search, "abc", "the hold has started deleting");
        assert!(m.finger_down());
        // The companion surface is recreated. The UP never arrives.
        m.cancel();
        assert!(!m.finger_down());
        assert!(m.press.is_none());
        assert!(m.contacts.is_empty());
        at(&mut m, ms(600), &[]);
        at(&mut m, ms(900), &[]);
        assert_eq!(m.search, "abc", "deleting stops when the surface drops");
        // Android reuses pointer id 0. That tap is a new press.
        at(
            &mut m,
            ms(1000),
            &[Touch::Down { id: 0, pos: [50.0, 10.0], tool: 1 }, Touch::Up { id: 0, pos: [50.0, 10.0] }],
        );
        assert_eq!(m.search, "abcs");
    }

    #[test]
    fn a_chat_reply_sets_the_android_keyboard_tell_name() {
        use crate::client::thor_chat::Reply;
        let mut span = 1.0;
        let mut m = Model::new();
        m.android_kb = true;
        m.channel = 5;
        m.ime_tell_to = Some("Old".into());
        m.do_reply(None, &mut span, Reply::Tell("New".into()));
        assert_eq!(m.channel, 5);
        assert_eq!(m.ime_tell_to.as_deref(), Some("New"), "lines go to the sender replied to");
        assert!(!m.ime_asks_name());
        assert_eq!(m.ime_line("hi there"), ImeLine::Send { name: None, msg: "hi there".into() });
        // A reply with no name asks for it, as the Tell button does.
        m.do_reply(None, &mut span, Reply::Tell(String::new()));
        assert_eq!(m.ime_tell_to, None);
        assert!(m.ime_asks_name());
    }

    #[test]
    fn android_keyboard_box_only_on_the_keyboard_tab() {
        let screen = [1240u32, 1080];
        let layout = thor_logic::screen_layout(screen, 2.0).size;
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        m.ime_rect = [10.0, 20.0, 300.0, 40.0];
        let cmd = m.take_ime(screen, layout, false, true);
        assert!(cmd.show && cmd.enabled);
        assert!(cmd.rect[2] > 0 && cmd.rect[3] > 0);
        assert_eq!(cmd.hint, "Type here");
        m.tab = 5;
        assert!(!m.take_ime(screen, layout, false, true).show);
        m.tab = 4;
        m.android_kb = false;
        assert!(!m.take_ime(screen, layout, false, true).show);
        m.android_kb = true;
        m.ime_rect = [0.0; 4];
        assert!(!m.take_ime(screen, layout, false, true).show, "a paint that placed no box hides it");
    }

    #[test]
    fn android_keyboard_box_is_disabled_outside_the_world() {
        let screen = [1240u32, 1080];
        let layout = thor_logic::screen_layout(screen, 2.0).size;
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        m.ime_rect = [10.0, 20.0, 300.0, 40.0];
        let cmd = m.take_ime(screen, layout, false, false);
        assert!(cmd.show, "still drawn on title / character select");
        assert!(!cmd.enabled);
        assert_eq!(cmd.hint, "Chat opens in the game world");
    }

    #[test]
    fn android_keyboard_line_off_the_android_page_is_refused() {
        // A touch earlier in the batch opened the wiki search: the line is Java's to keep, not the search's.
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 5;
        m.search_on = true;
        assert!(!m.ime_input(None, "cure", true));
        assert_eq!(m.search, "");
        assert_eq!(m.wiki_url, None);
        assert!(m.search_on);
    }

    #[test]
    fn android_keyboard_line_is_not_swallowed_by_chat_find() {
        let mut span = 1.0;
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        assert!(m.ime_page_up());
        // The same batch's touches moved to Chat and opened Find before the line is applied.
        m.act(Kind::Tab(thor_logic::CHAT_TAB), None, &mut span);
        m.chat.find = true;
        assert!(m.finding());
        assert!(!m.ime_page_up());
        assert!(!m.ime_input(None, "hello there", true), "refused: Java puts the line back in its box");
        assert_eq!(m.chat.query, "", "the line is not the find query");
        // Keys mode and the Write page are not the Android page either.
        m.chat.find = false;
        m.tab = 4;
        m.android_kb = false;
        assert!(!m.ime_input(None, "hi", true));
        assert!(m.chat.query.is_empty());
    }

    #[test]
    fn android_keyboard_reply_to_a_yell_stays_a_yell() {
        use crate::client::thor_chat::{Reply, keyboard_prefix};
        let mut span = 1.0;
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        m.do_reply(None, &mut span, Reply::Yell);
        assert_eq!(m.channel, 4);
        // `do_reply` puts this on the chat line; the typed line then gets the channel in front.
        let input = keyboard_prefix(&Reply::Yell);
        let line = m.ime_prefixed(&input).unwrap_or(input) + "hi";
        assert_eq!(line, "/yell hi");
        // A plain Shout line still gets /shout, and a shout reply is not doubled.
        assert_eq!(m.ime_prefixed("").as_deref(), Some("/shout "));
        assert_eq!(m.ime_prefixed("/shout ").as_deref(), Some("/shout "));
        // Tell follows the name the line brought, over one left on the chat line.
        m.channel = 5;
        m.ime_tell_to = Some("Ann".into());
        assert_eq!(m.ime_prefixed("/tell Bob ").as_deref(), Some("/tell Ann "));
        m.channel = 1;
        assert_eq!(m.ime_prefixed("/party ").as_deref(), Some("/party "));
    }

    #[test]
    fn android_page_stale_taps_reach_only_its_own_controls() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let sl = thor_logic::screen_layout(screen, density);
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 4;
        m.pins = vec!["/pcmd leave".into()];
        m.recent = vec!["/sit".into()];
        // What the keys page would show: keys and chips are under the Android page.
        let keys_page = thor_focus::widgets(&sl, &m.focus_in());
        assert!(keys_page.iter().any(|w| matches!(w.id, Wid::Chip(_))));
        m.android_kb = true;
        m.hits_stale = true;
        let page = m.focus_in();
        let ws = thor_focus::widgets(&sl, &page);
        assert!(!ws.iter().any(|w| matches!(w.id, Wid::Key(_) | Wid::Chip(_) | Wid::Swipe(_))), "{ws:?}");
        let placed = thor_logic::ime_page(&sl, sl.body);
        let chans: Vec<_> = ws.iter().filter(|w| matches!(w.id, Wid::Channel(_))).map(|w| w.rect).collect();
        assert_eq!(chans, placed.channels, "the pad steps over the Android page's channel buttons");
        // Layout coordinates, as `begin_primary` resolves a down.
        let centre = |r: [f32; 4]| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
        // No hidden key or chip answers a stale tap.
        for w in keys_page.iter().filter(|w| matches!(w.id, Wid::Key(_) | Wid::Chip(_))) {
            let k = m.fresh_hit(centre(w.rect), screen, None);
            assert!(
                matches!(k, None | Some(Kind::Channel(_)) | Some(Kind::Tab(_)) | Some(Kind::Menu)),
                "{:?} reached a hidden control",
                w.id
            );
        }
        // The channel buttons, and the box is a no-op.
        assert!(matches!(m.fresh_hit(centre(placed.channels[1]), screen, None), Some(Kind::Channel(1))));
        assert!(matches!(m.fresh_hit(centre(placed.field), screen, None), None));
    }

    #[test]
    fn a_second_finger_rolls_over_a_chip_inside_the_dense_slop() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.hits.push(([200.0, 200.0, 40.0, 40.0], Kind::Char('e')));
        // 8 dp at density 3 is 24 px. 18 px is past the old fixed 12 px and still the chip's tap.
        m.note_density(3.0);
        m.apply_at(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [28.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(100),
        );
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [210.0, 210.0], tool: 1 }, Touch::Up { id: 2, pos: [210.0, 210.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(150),
        );
        assert_eq!(m.search, "e", "the second finger's key is typed, not dropped");
        assert!(m.chip_action.is_none(), "the chip is not held under the rollover");
        assert_eq!(m.chip_did, 0, "nor sent");
    }

    #[test]
    fn android_keyboard_line_without_a_world_is_refused_and_changes_nothing() {
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        assert!(!m.ime_input(None, "hello there", true), "no chat line: Java keeps the text");
        let mut span = 1.0;
        m.act(Kind::Channel(5), None, &mut span);
        assert!(!m.ime_input(None, "Bob hi there", true));
        assert_eq!(m.tell.as_deref(), Some(""), "a refused line does not become a tell name");
        assert_eq!(m.ime_tell_to, None);
    }

    #[test]
    fn android_keyboard_tell_asks_for_a_name_and_tell_resets_it() {
        let screen = [1240u32, 1080];
        let layout = thor_logic::screen_layout(screen, 2.0).size;
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        m.ime_rect = [10.0, 20.0, 300.0, 40.0];
        let mut span = 1.0;
        m.act(Kind::Channel(5), None, &mut span);
        assert!(m.ime_asks_name());
        assert_eq!(m.take_ime(screen, layout, false, true).hint, "Tell: name first (or name and message)");
        assert!(m.ime_preview(None).starts_with("Tell: who to?"));
        // A name set earlier: lines are messages for it.
        m.tell = None;
        m.ime_tell_to = Some("Bob".into());
        assert!(!m.ime_asks_name());
        assert!(m.ime_preview(None).starts_with("Tell Bob: "));
        // Tapping Tell again asks for a new name.
        m.act(Kind::Channel(5), None, &mut span);
        assert!(m.ime_asks_name());
        assert_eq!(m.ime_tell_to, None);
        // Another channel keeps the name for later, and does not ask.
        m.ime_tell_to = Some("Bob".into());
        m.act(Kind::Channel(1), None, &mut span);
        assert!(!m.ime_asks_name());
        assert!(m.ime_preview(None).starts_with("Party: "));
    }

    #[test]
    fn android_keyboard_command_while_tell_asks_for_a_name_is_a_command() {
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        let mut span = 1.0;
        m.act(Kind::Channel(5), None, &mut span);
        assert_eq!(m.ime_line("/wave"), ImeLine::Send { name: None, msg: "/wave".into() });
        assert_eq!(m.ime_line("  /sit"), ImeLine::Send { name: None, msg: "  /sit".into() });
        // Half a name typed on the companion's keys: still a command.
        m.tell = Some("Bo".into());
        assert_eq!(m.ime_line("/wave"), ImeLine::Send { name: None, msg: "/wave".into() });
        // Taken: the buffer is cleared, so the command's text goes to the chat line, not into the name.
        m.ime_take_line(None);
        assert_eq!(m.tell, None);
        m.push_text(None, "/wave");
        assert_eq!(m.tell, None);
        assert!(m.ime_asks_name(), "the name is still asked for after the command");
        assert_eq!(m.ime_tell_to, None);
    }

    #[test]
    fn android_keyboard_tell_lines_sort_before_any_change() {
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        let mut span = 1.0;
        m.act(Kind::Channel(5), None, &mut span);
        assert_eq!(m.ime_line("Bob hi there"), ImeLine::Send { name: Some("Bob".into()), msg: "hi there".into() });
        assert_eq!(m.ime_line("Ann"), ImeLine::Send { name: Some("Ann".into()), msg: String::new() });
        assert_eq!(m.ime_line("hello, there"), ImeLine::BadName);
        assert_eq!(m.ime_line("   "), ImeLine::Blank);
        // Sorting changes nothing; only a taken line commits the name.
        assert_eq!(m.tell.as_deref(), Some(""));
        assert_eq!(m.ime_tell_to, None);
        m.ime_take_line(Some("Bob".into()));
        assert_eq!((m.tell.as_deref(), m.ime_tell_to.as_deref()), (None, Some("Bob")));
        assert!(!m.ime_asks_name());
        assert_eq!(m.ime_line("Ann hi"), ImeLine::Send { name: None, msg: "Ann hi".into() });
    }

    #[test]
    fn android_keyboard_other_channel_before_the_world_drops_the_tell_buffer() {
        let mut m = Model::new();
        m.android_kb = true;
        m.tab = 4;
        let mut span = 1.0;
        m.act(Kind::Channel(5), None, &mut span);
        assert_eq!(m.tell.as_deref(), Some(""));
        // No World yet (title / character select): the tap still leaves Tell.
        m.act(Kind::Channel(1), None, &mut span);
        assert_eq!(m.tell, None, "later lines must not vanish into the name");
        assert!(!m.ime_asks_name());
        // A buffer left from elsewhere: a refused line (no World) changes nothing; the next line in the world
        // drops it (see `ime_input`).
        m.tell = Some("Bo".into());
        assert!(!m.ime_asks_name());
        assert!(!m.ime_input(None, "hello", true), "no World: refused");
        assert_eq!(m.tell.as_deref(), Some("Bo"), "a refused line changes nothing");
        m.tell = None;
        assert_eq!(m.ime_line("hello"), ImeLine::Send { name: None, msg: "hello".into() });
    }

    #[test]
    fn android_keyboard_tell_split_never_cuts_the_message() {
        let long = "this is a long message that is much longer than twenty characters";
        let (n, msg) = thor_logic::ime_tell_split(None, &format!("Bob {long}")).unwrap();
        assert_eq!(n, "Bob");
        assert_eq!(msg, long);
        let (n, msg) = thor_logic::ime_tell_split(None, "  Bob  ").unwrap();
        assert_eq!((n.as_str(), msg.as_str()), ("Bob", ""), "a line of just a name sets the name");
        let (n, msg) = thor_logic::ime_tell_split(Some("Ann"), long).unwrap();
        assert_eq!((n.as_str(), msg.as_str()), ("Ann", long), "a typed name keeps the whole line as the message");
        assert!(thor_logic::ime_tell_split(None, "   ").is_none());
        assert!(thor_logic::tell_name_ok("Bob"));
        assert!(!thor_logic::tell_name_ok("hello,"));
        assert!(!thor_logic::tell_name_ok(&"a".repeat(16)), "a long first word is refused, not cut");
        assert!(!thor_logic::tell_name_ok(""));
    }

    #[test]
    fn android_keyboard_channel_prefixes() {
        assert_eq!(thor_logic::ime_line_prefix(0, None), None);
        assert_eq!(thor_logic::ime_line_prefix(1, None).as_deref(), Some("/party "));
        assert_eq!(thor_logic::ime_line_prefix(2, None).as_deref(), Some("/linkshell "));
        assert_eq!(thor_logic::ime_line_prefix(3, None).as_deref(), Some("/linkshell2 "));
        assert_eq!(thor_logic::ime_line_prefix(4, None).as_deref(), Some("/shout "));
        assert_eq!(thor_logic::ime_line_prefix(5, Some("Bob")).as_deref(), Some("/tell Bob "));
        assert_eq!(thor_logic::ime_line_prefix(5, None), None);
    }

    #[test]
    fn android_keyboard_page_has_channel_buttons_above_the_box() {
        for (screen, density) in [([1240u32, 1080u32], 2.0f32), ([1080, 1240], 2.0), ([620, 540], 1.0)] {
            let layout = thor_logic::screen_layout(screen, density);
            let area = layout.body;
            let p = thor_logic::ime_page(&layout, area);
            assert_eq!(p.channels.len(), 6, "{screen:?}");
            let inside = |r: [f32; 4]| {
                r[0] >= area[0] - 0.5
                    && r[1] >= area[1] - 0.5
                    && r[0] + r[2] <= area[0] + area[2] + 0.5
                    && r[1] + r[3] <= area[1] + area[3] + 0.5
            };
            for r in &p.channels {
                assert!(inside(*r), "{screen:?} {r:?}");
                assert!(r[1] >= p.preview[1] + p.preview[3], "channels below the preview");
                assert!(r[1] + r[3] <= p.field[1], "channels above the box");
            }
            assert!(p.field[3] >= layout.target, "{screen:?}: the box is at least one target tall");
            assert!(inside(p.field), "{screen:?}");
        }
    }

    #[test]
    fn android_keyboard_box_keeps_its_height_when_the_keyboard_squeezes_the_page() {
        let layout = thor_logic::screen_layout([1240, 1080], 2.0);
        let t = layout.target;
        let g = layout.gap.max(0.5);
        let b = layout.body;
        // Owner's Thor: Gboard up, room for about the channel row and the box only.
        for h in [t * 2.6, t * 3.0, t * 3.4, t * 4.0] {
            let area = [b[0], b[1], b[2], h];
            let p = thor_logic::ime_page(&layout, area);
            assert!((p.field[3] - t * 1.2).abs() < 0.01, "h {h}: the box keeps 1.2 targets, got {}", p.field[3]);
            assert!(p.field[1] + p.field[3] <= area[1] + h + 0.5, "h {h}: the box fits");
            assert!(p.preview[3] == 0.0 || p.preview[3] >= t * 0.5, "h {h}: no sliver preview");
            for r in &p.channels {
                assert!(r[1] + r[3] <= p.field[1] + 0.01 && r[1] >= area[1] - 0.01, "h {h}");
            }
        }
        let tight = thor_logic::ime_page(&layout, [b[0], b[1], b[2], t * 1.2 + t + g * 2.0 + 1.0]);
        assert_eq!(tight.preview[3], 0.0, "the preview gives way first");
    }

    #[test]
    fn one_batch_shift_h_e_types_he() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let sl = thor_logic::screen_layout(screen, density);
        let wiki = thor_logic::wiki_layout(&sl, 0, true, false);
        let area = wiki.keys.expect("search keyboard");
        let letters = thor_logic::keys_layout(&sl, area, true, false, 0);
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 5;
        m.search_on = true;
        m.swipe = false;
        for (id, r) in &letters.keys {
            m.hits.push((*r, super::key_kind(*id, false)));
        }
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = false;
        let mut span = 1.0;
        let at = |r: [f32; 4]| {
            let c = [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
            [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32]
        };
        let rect = |ch: char| {
            letters
                .keys
                .iter()
                .find(|(id, _)| *id == thor_logic::KeyId::Char(ch))
                .map(|(_, r)| *r)
                .unwrap_or_else(|| panic!("no {ch}"))
        };
        let shift = letters.keys.iter().find(|(id, _)| *id == thor_logic::KeyId::Shift).map(|(_, r)| *r).unwrap();
        let mut batch = Vec::new();
        for (i, r) in [shift, rect('h'), rect('e')].into_iter().enumerate() {
            let p = at(r);
            batch.push(Touch::Down { id: i as i32, pos: p, tool: 1 });
            batch.push(Touch::Up { id: i as i32, pos: p });
        }
        m.apply(None, &mut cfg, &batch, sl.size, screen, &mut span);
        assert_eq!(m.search, "He");
        assert!(!m.shift, "shift is spent on H");

        // Painted with shift already on, the hits are still uppercase. The second letter follows the shift now.
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.shift = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('H')));
        m.hits.push(([40.0, 0.0, 20.0, 20.0], Kind::Char('E')));
        let box_ = [100u32, 100];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 0, pos: [10.0, 10.0], tool: 1 },
                Touch::Up { id: 0, pos: [10.0, 10.0] },
                Touch::Down { id: 0, pos: [50.0, 10.0], tool: 1 },
                Touch::Up { id: 0, pos: [50.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "He");
    }

    #[test]
    fn one_batch_sym_then_a_symbol_and_a_tab_then_its_control() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let sl = thor_logic::screen_layout(screen, density);
        let wiki = thor_logic::wiki_layout(&sl, 0, true, false);
        let area = wiki.keys.expect("search keyboard");
        let letters = thor_logic::keys_layout(&sl, area, true, false, 0);
        let symbols = thor_logic::keys_layout(&sl, area, true, true, 0);
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 5;
        m.search_on = true;
        m.swipe = false;
        for (id, r) in &letters.keys {
            m.hits.push((*r, super::key_kind(*id, false)));
        }
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = false;
        let mut span = 1.0;
        let at = |r: [f32; 4]| {
            let c = [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
            [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32]
        };
        let sym = letters.keys.iter().find(|(id, _)| *id == thor_logic::KeyId::Sym).map(|(_, r)| *r).unwrap();
        // A symbol whose center sits on a different letter-grid index. The old search keyboard
        // built symbol hits with the letter layer, then read the symbol at that letter's index.
        let page = thor_focus::FocusIn { tab: 5, search: true, sym: true, ..Default::default() };
        let ws = thor_focus::widgets(&sl, &page);
        let (symbol, srect, wrong) = ws
            .iter()
            .find_map(|w| {
                let Wid::Key(i) = w.id else { return None };
                let (id, _) = symbols.keys.get(i as usize)?;
                let thor_logic::KeyId::Char(ch) = *id else { return None };
                let c = [w.rect[0] + w.rect[2] * 0.5, w.rect[1] + w.rect[3] * 0.5];
                let letter_i = letters.keys.iter().position(|(_, r)| super::in_rect(c, *r))?;
                if letter_i == i as usize {
                    return None;
                }
                let thor_logic::KeyId::Char(other) = symbols.keys[letter_i].0 else { return None };
                (other != ch).then_some((ch, w.rect, other))
            })
            .expect("a symbol that is not the letter key under the same point");
        let sym_at = at(sym);
        let symbol_at = at(srect);
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 0, pos: sym_at, tool: 1 },
                Touch::Up { id: 0, pos: sym_at },
                Touch::Down { id: 0, pos: symbol_at, tool: 1 },
                Touch::Up { id: 0, pos: symbol_at },
            ],
            sl.size,
            screen,
            &mut span,
        );
        assert_eq!(m.search, symbol.to_string(), "the symbol under the finger, not {wrong}");

        // Gear's first slot, tapped in the same batch as the Gear tab. A zoom painted on the map must not run.
        assert!(!sl.menu, "this panel has a tab bar");
        let frame = thor_logic::bars(&sl);
        let gear_tab = frame.tabs.iter().find(|(id, _)| *id == 1).map(|(_, r)| *r).unwrap();
        let gear = thor_logic::gear_layout(&sl);
        let (slot, slot_r) = gear.visible(0.0).into_iter().next().expect("a gear slot");
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 0;
        for (id, r) in &frame.tabs {
            m.hits.push((*r, Kind::Tab(*id)));
        }
        m.hits.push((slot_r, Kind::Zoom(1)));
        let mut span = 160.0;
        let tab_at = at(gear_tab);
        let slot_at = at(slot_r);
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 0, pos: tab_at, tool: 1 },
                Touch::Up { id: 0, pos: tab_at },
                Touch::Down { id: 0, pos: slot_at, tool: 1 },
                Touch::Up { id: 0, pos: slot_at },
            ],
            sl.size,
            screen,
            &mut span,
        );
        assert_eq!(m.tab, 1);
        assert_eq!(m.gear, Some(slot as u8));
        assert!((span - 160.0).abs() < 0.01, "the map's zoom hit is not the gear slot: {span}");
    }

    #[test]
    fn a_second_finger_does_not_activate_the_first_controls() {
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [200u32, 200];
        let second = |m: &mut Model, cfg: &mut crate::config::Config, span: &mut f32| {
            m.apply(
                None,
                cfg,
                &[
                    Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                    Touch::Down { id: 2, pos: [80.0, 80.0], tool: 1 },
                    Touch::Up { id: 2, pos: [80.0, 80.0] },
                    Touch::Up { id: 1, pos: [10.0, 10.0] },
                ],
                box_,
                box_,
                span,
            );
        };

        let mut m = Model::new();
        m.tab = 3;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Item(0, 4)));
        second(&mut m, &mut cfg, &mut span);
        assert!(m.help.is_none(), "an item does not open under a second finger");

        let mut m = Model::new();
        m.tab = 1;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Gear(5)));
        second(&mut m, &mut cfg, &mut span);
        assert!(m.gear.is_none(), "a gear slot does not open under a second finger");

        let mut m = Model::new();
        m.tab = 0;
        m.filters = 0x0f;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Filter(0)));
        second(&mut m, &mut cfg, &mut span);
        assert_eq!(m.filters, 0x0f, "a map filter does not toggle under a second finger");

        let mut m = Model::new();
        m.tab = 0;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Zoom(1)));
        second(&mut m, &mut cfg, &mut span);
        assert!((span - 160.0).abs() < 0.01, "zoom does not run under a second finger: {span}");

        let mut m = Model::new();
        m.tab = 0;
        m.hits.push(([0.0, 0.0, 30.0, 30.0], Kind::Tab(3)));
        second(&mut m, &mut cfg, &mut span);
        assert_eq!(m.tab, 0, "the tab bar does not switch under a second finger");
    }

    #[test]
    fn a_slow_pinch_adds_up_small_steps() {
        let mut m = Model::new();
        m.tab = 0;
        let mut span = 256.0;
        let a = [0.0, 0.0];
        m.zoom_pair(a, [400.0, 0.0], &mut span);
        // 1% per sample, under the 2% step: the steps must add up, not be dropped.
        let mut x = 400.0;
        for _ in 0..10 {
            x *= 1.01;
            m.zoom_pair(a, [x, 0.0], &mut span);
        }
        assert!(span < 256.0, "a slow spread zooms in, span {span}");
    }

    #[test]
    fn one_anchored_finger_pinch_zooms_the_map() {
        let mut m = Model::new();
        m.tab = 0;
        m.filters = 0x0f;
        m.hits.push(([80.0, 80.0, 40.0, 40.0], Kind::Filter(3)));
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [800u32, 400];
        // The thumb rests on a filter. The index finger spreads. The thumb never moves.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [100.0, 100.0], tool: 1 },
                Touch::Down { id: 2, pos: [300.0, 100.0], tool: 1 },
                Touch::Move { id: 2, pos: [450.0, 100.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.filters, 0x0f, "the resting thumb is not a tap");
        assert!(m.pinching(), "one finger has slid, so the pair is a pinch");
        assert!((span - 160.0).abs() < 0.01, "the sample that starts the pinch does not zoom");
        assert!(m.map_pan[0].abs() < 0.5 && m.map_pan[1].abs() < 0.5, "the spread does not pan: {:?}", m.map_pan);
        m.apply(None, &mut cfg, &[Touch::Move { id: 2, pos: [600.0, 100.0] }], box_, box_, &mut span);
        assert!(span < 160.0, "the anchored pinch zooms: {span}");
        assert!(
            m.map_pan[0].abs() < 0.5 && m.map_pan[1].abs() < 0.5,
            "later samples still do not pan: {:?}",
            m.map_pan
        );
    }

    #[test]
    fn a_pan_keeps_going_when_a_second_finger_rests() {
        let mut m = Model::new();
        m.tab = 0;
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [400u32, 400];
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [40.0, 40.0], tool: 1 }, Touch::Move { id: 1, pos: [40.0, 100.0] }],
            box_,
            box_,
            &mut span,
        );
        let panned = m.map_pan[1];
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [200.0, 40.0], tool: 1 }, Touch::Move { id: 1, pos: [40.0, 160.0] }],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.pinching(), "a resting second finger does not turn the pan into a pinch");
        assert!((m.map_pan[1] - panned).abs() > 20.0, "the pan continues: {:?}", m.map_pan);
        assert!((span - 160.0).abs() < 0.01, "the map does not zoom: {span}");
    }

    #[test]
    fn a_menu_drag_beside_a_resting_finger_scrolls() {
        let mut m = Model::new();
        m.tab = 0;
        m.menu_open = true;
        m.menu_max = 200.0;
        m.hits.push(([0.0, 80.0, 120.0, 80.0], Kind::Tab(1)));
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [400u32, 400];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [20.0, 20.0], tool: 1 },
                Touch::Down { id: 2, pos: [40.0, 100.0], tool: 1 },
                Touch::Move { id: 2, pos: [40.0, 20.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.pinching(), "the menu is not a map pinch");
        assert!(m.menu_scroll > 20.0, "the menu row still scrolls: {}", m.menu_scroll);
        assert!((span - 160.0).abs() < 0.01, "the map under the menu does not zoom: {span}");
    }

    #[test]
    fn a_stale_item_drag_still_scrolls() {
        let screen = [1240u32, 1080];
        let density = 1.0;
        let sl = thor_logic::screen_layout(screen, density);
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 3;
        m.list_len = 20;
        m.list_rows = 4.0;
        m.row_h = sl.target;
        m.hits_stale = true;
        let page = m.focus_in();
        let row = thor_focus::widgets(&sl, &page)
            .into_iter()
            .find(|w| matches!(w.id, Wid::Item(0)))
            .map(|w| w.rect)
            .expect("an item row");
        let c = [row[0] + row[2] * 0.5, row[1] + 4.0];
        let at = [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32];
        let up = [at[0], (at[1] - sl.target * screen[1] as f32 / sl.size[1] as f32).max(0.0)];
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: at, tool: 1 }, Touch::Move { id: 1, pos: up }],
            sl.size,
            screen,
            &mut span,
        );
        assert!(m.scroll > 0.5, "the item row still scrolls after the page changed: {}", m.scroll);
    }

    #[test]
    fn a_resting_finger_does_not_cancel_the_other_drag() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.hits.push(([0.0, 0.0, 40.0, 40.0], Kind::Char('h')));
        m.hits.push(([100.0, 0.0, 40.0, 40.0], Kind::Char('e')));
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Down { id: 2, pos: [110.0, 10.0], tool: 1 },
                Touch::Move { id: 2, pos: [110.0, 50.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "h", "the resting finger's key was the rollover");
        assert!(matches!(m.press, Some(Kind::Char('e'))), "the slide is still that key");
        assert!(!m.pinching(), "a keyboard slide beside a resting finger is not a pinch");

        let mut m = Model::new();
        m.tab = 3;
        m.list_len = 20;
        m.list_rows = 4.0;
        m.row_h = 16.0;
        m.hits.push(([0.0, 0.0, 200.0, 200.0], Kind::List));
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [20.0, 20.0], tool: 1 },
                Touch::Down { id: 2, pos: [80.0, 40.0], tool: 1 },
                Touch::Move { id: 2, pos: [80.0, -40.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(!m.pinching(), "a list drag beside a resting finger is not a pinch");
        assert!(m.scroll > 1.0, "the drag still scrolls: {}", m.scroll);
    }

    #[test]
    fn an_up_only_spread_does_not_pan_the_map() {
        let mut m = Model::new();
        m.tab = 0;
        m.filters = 0x0f;
        m.hits.push(([80.0, 80.0, 40.0, 40.0], Kind::Filter(3)));
        let mut cfg = crate::config::Config::default();
        let mut span = 160.0;
        let box_ = [800u32, 400];
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [100.0, 100.0], tool: 1 },
                Touch::Down { id: 2, pos: [300.0, 100.0], tool: 1 },
                Touch::Up { id: 2, pos: [450.0, 100.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.filters, 0x0f, "the resting thumb is not a tap");
        assert!((span - 160.0).abs() < 0.01, "the lift that starts the pinch does not zoom: {span}");
        assert!(m.map_pan[0].abs() < 0.5 && m.map_pan[1].abs() < 0.5, "the spread does not pan: {:?}", m.map_pan);
    }

    #[test]
    fn a_stale_bag_tap_uses_the_bag_under_the_finger() {
        let screen = [1240u32, 1080];
        let density = 2.0;
        let sl = thor_logic::screen_layout(screen, density);
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 3;
        m.bag_n = 2;
        m.bag_ids = vec![0, 8];
        m.bag = 0;
        m.hits_stale = true;
        let page = m.focus_in();
        let ws = thor_focus::widgets(&sl, &page);
        let bag = ws.iter().find(|w| matches!(w.id, Wid::Bag(1))).expect("a second bag");
        m.hits.push((bag.rect, Kind::Char('x')));
        let c = [bag.rect[0] + bag.rect[2] * 0.5, bag.rect[1] + bag.rect[3] * 0.5];
        let at = [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32];
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 0, pos: at, tool: 1 }, Touch::Up { id: 0, pos: at }],
            sl.size,
            screen,
            &mut span,
        );
        assert_eq!(m.bag, 8, "the bag button, not the letter painted on it");
    }

    #[test]
    fn opening_the_menu_then_a_tab_uses_the_menu() {
        let screen = [160u32, 800];
        let density = 1.0;
        let sl = thor_logic::screen_layout(screen, density);
        assert!(sl.menu, "this panel is the menu, not a tab bar");
        let frame = thor_logic::bars(&sl);
        let button = frame.menu_button.expect("menu button");
        let open = thor_focus::FocusIn { tab: 4, menu_open: true, ..Default::default() };
        let gear = thor_focus::widgets(&sl, &open)
            .into_iter()
            .find(|w| matches!(w.id, Wid::Tab(1)))
            .map(|w| w.rect)
            .expect("gear row");
        let mut m = Model::new();
        m.note_density(density);
        m.tab = 4;
        m.search_on = true;
        m.search = String::new();
        m.hits.push((button, Kind::Menu));
        m.hits.push((gear, Kind::Char('z')));
        let at = |r: [f32; 4]| {
            let c = [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
            [c[0] * screen[0] as f32 / sl.size[0] as f32, c[1] * screen[1] as f32 / sl.size[1] as f32]
        };
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let button_at = at(button);
        let gear_at = at(gear);
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 0, pos: button_at, tool: 1 },
                Touch::Up { id: 0, pos: button_at },
                Touch::Down { id: 0, pos: gear_at, tool: 1 },
                Touch::Up { id: 0, pos: gear_at },
            ],
            sl.size,
            screen,
            &mut span,
        );
        assert!(m.menu_open || m.tab == 1, "the menu opened");
        assert_eq!(m.tab, 1, "the menu row is the gear tab, not the letter under it");
        assert!(m.search.is_empty(), "the painted letter was not typed: {}", m.search);
    }

    #[test]
    fn a_rolling_tap_at_density_3_types_its_key() {
        let mut m = Model::new();
        m.note_density(3.0);
        m.tab = 5;
        m.search_on = true;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 80.0, 80.0], Kind::Char('a')));
        let mut cfg = crate::config::Config::default();
        cfg.thor_swipe = true;
        let mut span = 1.0;
        let box_ = [200u32, 200];
        // 20 px is inside 8 dp at density 3 (24 px), on the move and on an up with no move.
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [30.0, 10.0] },
                Touch::Up { id: 1, pos: [30.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "a", "a 20 px roll on the move still types");
        m.search.clear();
        m.apply(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }, Touch::Up { id: 1, pos: [30.0, 10.0] }],
            box_,
            box_,
            &mut span,
        );
        assert_eq!(m.search, "a", "a 20 px roll on the up still types");
        m.search.clear();
        m.apply(
            None,
            &mut cfg,
            &[
                Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 },
                Touch::Move { id: 1, pos: [36.0, 10.0] },
                Touch::Up { id: 1, pos: [36.0, 10.0] },
            ],
            box_,
            box_,
            &mut span,
        );
        assert!(m.search.is_empty(), "past 8 dp the roll is a drag, not a key");
    }

    #[test]
    fn a_stylus_curve_keeps_all_its_samples() {
        use super::super::thor::{TouchEv, gesture_from_batch, note_touch};
        let curve = [
            [12.0, 18.0],
            [20.0, 30.0],
            [28.0, 44.0],
            [40.0, 52.0],
            [55.0, 60.0],
            [70.0, 72.0],
            [84.0, 80.0],
            [96.0, 90.0],
            [110.0, 96.0],
            [124.0, 110.0],
        ];
        let mut q = Vec::new();
        note_touch(&mut q, TouchEv { action: 0, id: 2, x: 10.0, y: 10.0, tool: 2, at: None });
        for p in curve {
            note_touch(&mut q, TouchEv { action: 2, id: 2, x: p[0], y: p[1], tool: 2, at: None });
        }
        note_touch(&mut q, TouchEv { action: 1, id: 2, x: 130.0, y: 120.0, tool: 2, at: None });
        let moves: Vec<_> = q.iter().filter(|e| e.action == 2).collect();
        assert_eq!(moves.len(), curve.len(), "the queue keeps every stylus sample");
        for (ev, p) in moves.iter().zip(curve) {
            assert_eq!([ev.x, ev.y], p);
        }
        // A finger's swipe is the same path. Ten moves stay ten moves.
        let mut finger = Vec::new();
        for p in curve {
            note_touch(&mut finger, TouchEv { action: 2, id: 1, x: p[0], y: p[1], tool: 1, at: None });
        }
        assert_eq!(finger.len(), curve.len());

        let (mut m, mut cfg) = ink_ready();
        m.pad_rect = [0.0, 0.0, 400.0, 400.0];
        let mut span = 1.0;
        let ev = gesture_from_batch(q, false);
        m.apply(None, &mut cfg, &ev, [400, 400], [400, 400], &mut span);
        assert_eq!(m.strokes.len(), 1);
        for p in curve {
            assert!(
                m.strokes[0].iter().any(|s| (s[0] - p[0]).abs() < 0.5 && (s[1] - p[1]).abs() < 0.5),
                "sample {p:?} is on the stroke: {:?}",
                m.strokes[0]
            );
        }
        assert!(
            m.strokes[0].iter().any(|s| (s[0] - 130.0).abs() < 0.5 && (s[1] - 120.0).abs() < 0.5),
            "the up is on the stroke: {:?}",
            m.strokes[0]
        );
    }

    fn chat_log(n: usize) -> (crate::client::combat::ChatLog, usize) {
        let mut log = crate::client::combat::ChatLog::default();
        for i in 0..n {
            log.push_mode(format!("line {i} sits on its own row"), [0x80; 4], false, 1, false, None);
        }
        (log, n.saturating_sub(1))
    }

    #[test]
    fn a_downward_drag_scrolls_the_log_toward_older_rows() {
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let (log, _) = chat_log(12);
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        m.chat.sync(&log, (0, false), 400.0, 3, &mut measure);
        assert!(m.chat.follow.follow);
        m.press = Some(Kind::ChatLine(0));
        m.scroll_by([0.0, 48.0], [200, 200], [200, 200]);
        assert!(!m.chat.follow.follow, "finger down should leave the bottom");
        assert!(m.chat.follow.back >= 2, "back {}", m.chat.follow.back);
    }

    #[test]
    fn a_released_stick_pages_again_on_the_next_flick() {
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let (log, _) = chat_log(20);
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        m.chat.sync(&log, (0, false), 400.0, 3, &mut measure);
        let layout = thor_logic::screen_layout([1280, 800], 2.0);
        let mut span = 48.0;
        let up = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let before = m.chat.cursor;
        m.apply_pad(&[], up, false, 0.016, None, &layout, &mut span);
        assert_ne!(m.chat.cursor, before);
        assert_eq!(m.chat.page_ms, 1);
        m.apply_pad(&[], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.chat.page_ms, 0, "a neutral stick has to clear the page timer");
        let mid = m.chat.cursor;
        m.apply_pad(&[], up, false, 0.016, None, &layout, &mut span);
        assert_ne!(m.chat.cursor, mid, "the next flick should page at once");
    }

    #[test]
    fn focus_follows_the_chat_cursor() {
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let layout = thor_logic::screen_layout([1920, 1080], 2.0);
        let chrome = crate::client::thor_chat::chat_layout(&layout, layout.body, false, false);
        let vis = crate::client::thor_chat::visible_rows(chrome.log[3]);
        let (mut log, _) = chat_log(vis + 10);
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        m.chat.sync(&log, (0, false), chrome.log[2], vis, &mut measure);
        for i in 0..8 {
            log.push_mode(format!("newer {i}"), [0x80; 4], false, 1, false, None);
        }
        m.chat.sync(&log, (0, false), chrome.log[2], vis, &mut measure);
        let cursor = m.chat.cursor.expect("a row");
        m.focus = Some(Wid::ChatLine(0));
        let ws = thor_focus::widgets(&layout, &m.focus_in());
        assert!(ws.iter().any(|w| w.id == Wid::ChatLine(cursor as u16)));
        assert!(!ws.iter().any(|w| w.id == Wid::ChatLine(0)));
        m.chat_move(thor_focus::Dir::Right, &ws);
        assert_eq!(m.focus, Some(Wid::ChatLine(cursor as u16)));
    }

    fn shoulder(tab: u8, button: u8) -> u8 {
        let mut m = Model::new();
        m.tab = tab;
        let layout = thor_logic::screen_layout([1280, 800], 2.0);
        let mut span = 48.0;
        m.apply_pad(&[button], [0.0; 6], false, 0.016, None, &layout, &mut span);
        m.tab
    }

    #[test]
    fn shoulders_follow_the_bars_and_can_leave_chat() {
        assert_eq!(shoulder(4, 11), thor_logic::CHAT_TAB, "Keyboard R1 is Chat");
        assert_eq!(shoulder(6, 11), 0, "the GM tab is off, so that page is not in the row");
        assert_eq!(thor_logic::step_frame(thor_logic::CHAT_TAB, 1, false), 5);
        assert_eq!(thor_logic::step_frame(thor_logic::CHAT_TAB, -1, false), 4);
        #[cfg(feature = "dev-tools")]
        {
            assert_eq!(shoulder(thor_logic::CAMPS_TAB, 11), 0, "Camps R1 wraps to Map");
            assert_eq!(shoulder(0, 8), thor_logic::CAMPS_TAB, "Map L1 is Camps");
            assert_eq!(thor_logic::step_frame(6, 1, true), thor_logic::CAMPS_TAB, "GM R1 is Camps when the tab is on");
        }
        #[cfg(not(feature = "dev-tools"))]
        {
            assert_eq!(shoulder(0, 8), 5, "Map L1 is Wiki");
            assert_eq!(thor_logic::step_frame(6, 1, true), 0, "GM is the last tab");
        }
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let mut span = 48.0;
        m.shift_tab(1, None, &mut span);
        assert_eq!(m.tab, 5, "leaving Chat goes to Wiki");
        m.tab = thor_logic::CHAT_TAB;
        m.shift_tab(-1, None, &mut span);
        assert_eq!(m.tab, 4, "leaving Chat goes to Keyboard");
        let layout = thor_logic::screen_layout([1280, 800], 2.0);
        m.tab = thor_logic::CHAT_TAB;
        m.chat.set_tab(0);
        m.apply_pad(&[11], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.tab, thor_logic::CHAT_TAB, "R1 on Chat changes channel");
        assert_eq!(m.chat.tab, 1);
    }

    #[test]
    fn shoulders_leave_chat_from_the_end_channels() {
        let layout = thor_logic::screen_layout([1280, 800], 2.0);
        let mut span = 48.0;
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        m.chat.set_tab(0);
        m.apply_pad(&[8], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.tab, 4, "L1 on the first channel leaves Chat for Keyboard");

        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        m.chat.set_tab(crate::client::thor_chat::BATTLE);
        m.apply_pad(&[11], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.tab, 5, "R1 on the last channel leaves Chat for Wiki");

        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        m.chat.set_tab(crate::client::thor_chat::SAY);
        m.apply_pad(&[11], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.tab, thor_logic::CHAT_TAB);
        assert_eq!(m.chat.tab, crate::client::thor_chat::SHOUT);
        m.apply_pad(&[], [0.0; 6], false, 0.016, None, &layout, &mut span);
        m.apply_pad(&[8], [0.0; 6], false, 0.016, None, &layout, &mut span);
        assert_eq!(m.tab, thor_logic::CHAT_TAB);
        assert_eq!(m.chat.tab, crate::client::thor_chat::SAY);
    }

    #[test]
    fn picking_a_reply_at_the_bottom_does_not_count_lines_still_on_screen() {
        use crate::client::thor_chat::Reply;
        let mut log = crate::client::combat::ChatLog::default();
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        log.push_mode("A : after".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        m.chat.sync(&log, (0, false), 400.0, 6, &mut measure);
        let tell = (0..m.chat.len())
            .find(|i| matches!(m.chat.row(*i).and_then(|r| r.reply.clone()), Some(Reply::Tell(_))))
            .unwrap();
        let mut span = 48.0;
        m.chat_pick(tell as u16, None, &mut span);
        assert!(m.chat.offer);
        assert!(m.chat.follow.follow, "a tap at the bottom keeps following");
        assert_eq!(m.chat.follow.back, 0);
        log.push_mode("(A) go".into(), [0x80; 4], false, 13, false, Some(("A".into(), 0)));
        m.chat.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(m.chat.follow.fresh, 0, "the new party line is still on screen");
        assert!(m.chat.follow.follow);
        assert_eq!(m.chat.selected().and_then(|r| r.reply.clone()), Some(Reply::Tell("Raven".into())));
        assert!(!m.pad_back(), "Back closes the offer");
        assert!(!m.chat.offer);
        assert!(m.chat.follow.follow, "Back left the log stuck off the bottom");
        log.push_mode("A : later".into(), [0x80; 4], false, 9, false, Some(("A".into(), 0)));
        m.chat.sync(&log, (0, false), 400.0, 6, &mut measure);
        assert_eq!(m.chat.follow.fresh, 0);
        assert!(m.chat.follow.follow);

        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        m.chat.sync(&log, (0, false), 400.0, 6, &mut measure);
        let tell = (0..m.chat.len())
            .find(|i| matches!(m.chat.row(*i).and_then(|r| r.reply.clone()), Some(Reply::Tell(_))))
            .unwrap();
        m.chat_pick(tell as u16, None, &mut span);
        m.do_reply(None, &mut span, Reply::Tell("Raven".into()));
        assert!(!m.chat.offer);
        assert!(m.chat.follow.follow, "Reply left the log stuck off the bottom");
    }

    #[test]
    fn moving_from_reply_onto_another_line_drops_the_offer() {
        use crate::client::thor_chat::Reply;
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let mut log = crate::client::combat::ChatLog::default();
        log.push_mode("Raven>> hi".into(), [0x80; 4], false, 12, false, Some(("Raven".into(), 0)));
        log.push_mode("(A) go".into(), [0x80; 4], false, 13, false, Some(("A".into(), 0)));
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        m.chat.sync(&log, (0, false), 400.0, 6, &mut measure);
        let tell = (0..m.chat.len())
            .find(|i| matches!(m.chat.row(*i).and_then(|r| r.reply.clone()), Some(Reply::Tell(_))))
            .unwrap();
        let mut span = 48.0;
        m.chat_pick(tell as u16, None, &mut span);
        assert!(m.chat.offer);
        m.focus = Some(Wid::ChatReply);
        let layout = thor_logic::screen_layout([1920, 1080], 2.0);
        let ws = thor_focus::widgets(&layout, &m.focus_in());
        assert!(ws.iter().any(|w| w.id == Wid::ChatReply));
        m.chat_move(thor_focus::Dir::Up, &ws);
        assert!(
            matches!(m.focus, Some(Wid::ChatLine(_))),
            "Up from Reply should land on a log line, focus {:?}",
            m.focus
        );
        assert!(!m.chat.offer, "the reply followed the line the d-pad landed on");
        assert_ne!(m.chat.cursor, Some(tell));
        assert!(m.chat.follow.follow, "the bottom line is the newest, so the log still follows");
    }

    #[test]
    fn moving_onto_an_older_line_stops_following() {
        let mut m = Model::new();
        m.tab = thor_logic::CHAT_TAB;
        let layout = thor_logic::screen_layout([1920, 1080], 2.0);
        let chrome = crate::client::thor_chat::chat_layout(&layout, layout.body, false, false);
        let vis = crate::client::thor_chat::visible_rows(chrome.log[3]);
        assert!(vis >= 4, "vis {vis}");
        let mut log = crate::client::combat::ChatLog::default();
        for i in 0..(vis + 8) {
            log.push_mode(format!("line {i}"), [0x80; 4], false, 1, false, None);
        }
        let mut measure = |s: &str| s.chars().count() as f32 * 8.0;
        m.chat.sync(&log, (0, false), chrome.log[2], vis, &mut measure);
        assert!(m.chat.follow.follow);
        let newest = m.chat.cursor.expect("a row");
        m.focus = Some(Wid::Search);
        let ws = thor_focus::widgets(&layout, &m.focus_in());
        m.chat_move(thor_focus::Dir::Down, &ws);
        let landed = m.chat.cursor.expect("a line");
        assert!(matches!(m.focus, Some(Wid::ChatLine(_))), "focus {:?}", m.focus);
        assert!(landed < newest, "down from Find landed on {landed}, newest {newest}");
        assert!(!m.chat.follow.follow);
        let (first, _) = m.chat.window();
        log.push_mode("later".into(), [0x80; 4], false, 1, false, None);
        m.chat.sync(&log, (0, false), chrome.log[2], vis, &mut measure);
        assert_eq!(m.chat.cursor, Some(landed), "the next line put the cursor back on the tail");
        assert_eq!(m.chat.window().0, first, "the reading place chased the new line");
    }

    #[test]
    fn focus_hash_keeps_a_chat_line_apart_from_reply() {
        assert_ne!(super::wid_bits(Wid::ChatLine(256)), super::wid_bits(Wid::ChatReply));
        assert_eq!(super::wid_bits(Wid::ChatLine(256)) >> 16, 28);
        assert_ne!(super::wid_bits(Wid::ChatLine(512)), super::wid_bits(Wid::ChatJump));
        let mut m = Model::new();
        m.focus = Some(Wid::ChatLine(256));
        let line = m.stamp();
        m.focus = Some(Wid::ChatReply);
        assert_ne!(line, m.stamp());
    }

    #[test]
    fn reply_does_not_keep_text_left_after_typing() {
        assert_eq!(Model::tell_line("Raven", false, "left behind"), "/tell Raven ");
        assert_eq!(Model::tell_line("Raven", false, "/say hello"), "/tell Raven ");
        assert_eq!(Model::tell_line("Raven", true, "/say hello"), "/tell Raven hello");
        assert_eq!(Model::tell_line("Raven", true, ""), "/tell Raven ");
    }

    #[test]
    fn a_chip_tap_sends_and_a_hold_edits() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        let up = Touch::Up { id: 1, pos: [10.0, 10.0] };
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/sea all".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(None, &mut cfg, &[up], box_, box_, &mut span, t0 + std::time::Duration::from_millis(40));
        assert_eq!(m.chip_did, 1, "a short lift sends");
        assert!(!m.chip_edited);
        assert!(m.chip_action.is_none());

        // The hold itself does not fill the line. At 500 ms a still finger opens the row.
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/sea all".into()];
        m.swipe_word = "omw ".into();
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        // A resting finger jitters a couple of pixels. That is still a hold.
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(400));
        assert_eq!(m.chip_did, 0, "400 ms changes nothing");
        assert!(m.chip_action.is_none());
        assert_eq!(m.swipe_word, "omw ");
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.is_some(), "a still 500 ms hold opens the row");
        assert_eq!(m.chip_did, 0, "opening the row does not edit or pin");
        assert_eq!(m.recent, vec!["/sea all".to_string()]);
        assert_eq!(m.swipe_word, "omw ");
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(520),
        );
        assert_eq!(m.chip_did, 0, "the lift does not send");
        assert!(m.chip_action.is_some(), "the row stays for a tap");

        // A second finger is not a lift. The chip must not send.
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/logout".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [90.0, 10.0], tool: 1 }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(40),
        );
        assert_eq!(m.chip_did, 0, "a second finger does not send the chip");

        // A chip that is not a complete command is left in the line even on a tap.
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/echo hi".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(None, &mut cfg, &[up], box_, box_, &mut span, t0 + std::time::Duration::from_millis(40));
        assert_eq!(m.chip_did, 2);
    }

    #[test]
    fn a_slow_hold_on_a_pin_opens_the_row_and_does_not_unpin() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sea all".into(), "/logout".into()];
        m.swipe_word = "zone ".into();
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [11.0, 12.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(250),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(750));
        assert_eq!(m.pins, vec!["/sea all".to_string(), "/logout".to_string()]);
        assert_eq!(m.chip_did, 0);
        assert_eq!(m.swipe_word, "zone ");
        assert!(m.chip_action.as_ref().is_some_and(|a| a.from_pin && a.cmd == "/sea all"));
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [10.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(800),
        );
        assert_eq!(m.pins.len(), 2, "lifting a slow hold does not remove the pin");
        assert!(!cfg.thor_pins_ready);
    }

    #[test]
    fn unpin_is_one_tap_and_undo_puts_a_default_back() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/logout".into(), "/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [10.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(540),
        );
        let unpin = m.chip_buttons.iter().find(|(_, k)| *k == Kind::ChipPinToggle).unwrap().0;
        let at = [unpin[0] + unpin[2] * 0.5, unpin[1] + unpin[3] * 0.5];
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: at, tool: 1 }, Touch::Up { id: 2, pos: at }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(600),
        );
        assert_eq!(m.pins, vec!["/sit".to_string()], "unpin asks for no second confirm");
        assert!(cfg.thor_pins_ready);
        assert!(m.chip_undo.is_some());
        let undo = m.chip_buttons.iter().find(|(_, k)| *k == Kind::ChipUndoPin).unwrap().0;
        let at = [undo[0] + undo[2] * 0.5, undo[1] + undo[3] * 0.5];
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 3, pos: at, tool: 1 }, Touch::Up { id: 3, pos: at }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(700),
        );
        assert_eq!(m.pins, vec!["/logout".to_string(), "/sit".to_string()]);
        assert!(m.chip_undo.is_none());

        // The offer lasts 5 s, then the default stays gone.
        m.pins = vec!["/logout".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        let t1 = t0 + std::time::Duration::from_secs(2);
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t1);
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t1 + std::time::Duration::from_millis(500));
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [10.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t1 + std::time::Duration::from_millis(540),
        );
        let unpin = m.chip_buttons.iter().find(|(_, k)| *k == Kind::ChipPinToggle).unwrap().0;
        let at = [unpin[0] + unpin[2] * 0.5, unpin[1] + unpin[3] * 0.5];
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 4, pos: at, tool: 1 }, Touch::Up { id: 4, pos: at }],
            box_,
            box_,
            &mut span,
            t1 + std::time::Duration::from_millis(600),
        );
        assert!(m.pins.is_empty());
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t1 + std::time::Duration::from_millis(600 + 4999));
        assert!(m.chip_undo.is_some(), "undo is still there just before 5 s");
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t1 + std::time::Duration::from_millis(600 + 5000));
        assert!(m.chip_undo.is_none() && m.chip_action.is_none());
        assert!(m.pins.is_empty());
        assert!(cfg.thor_pins_ready);
    }

    #[test]
    fn edit_from_the_row_fills_the_line_and_keeps_the_pin() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sea all".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        let edit = m.chip_buttons.iter().find(|(_, k)| *k == Kind::ChipEdit).unwrap().0;
        let at = [edit[0] + edit[2] * 0.5, edit[1] + edit[3] * 0.5];
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: at, tool: 1 }, Touch::Up { id: 2, pos: at }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(600),
        );
        assert_eq!(m.chip_did, 2);
        assert_eq!(m.pins, vec!["/sea all".to_string()]);
        assert!(m.chip_action.is_none());
    }

    #[test]
    fn a_creep_on_an_overflowing_keyboard_does_not_fill_the_line() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.keys_overflow = true;
        m.key_max = 80.0;
        m.recent = vec!["/logout".into()];
        m.swipe_word = "keep ".into();
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        // Under the slide slop, so the old hold still treated this as a still finger.
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [14.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(300),
        );
        assert_eq!(m.chip_did, 0);
        assert!(m.chip_action.is_none());
        assert_eq!(m.swipe_word, "keep ");
        assert!(m.key_scroll.abs() < 0.01);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [14.0, -20.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(360),
        );
        assert!(m.key_scroll > 0.0, "the drag scrolls");
        assert_eq!(m.chip_did, 0);
        assert!(m.chip_action.is_none());
        assert_eq!(m.swipe_word, "keep ");
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(700));
        assert!(m.chip_action.is_none(), "a finger that moved never opens the row");
    }

    #[test]
    fn a_swallowed_chip_enter_does_not_drop_a_later_word() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        let up = Touch::Up { id: 1, pos: [10.0, 10.0] };
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/check".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        m.hits.push(([90.0, 10.0, 20.0, 20.0], Kind::Char('a')));
        m.apply_at(None, &mut cfg, &[down, up], box_, box_, &mut span, t0);
        assert!(m.bare_chip_send("/check"), "the enter queued with the tap still matches");

        m.apply_at(None, &mut cfg, &[down, up], box_, box_, &mut span, t0 + std::time::Duration::from_millis(30));
        m.note_swkbd_drained();
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(50));
        assert!(!m.bare_chip_send("/check"), "a game frame that drained the queue retires a swallowed enter");

        m.apply_at(
            None,
            &mut cfg,
            &[down, up, Touch::Down { id: 2, pos: [95.0, 15.0], tool: 1 }, Touch::Up { id: 2, pos: [95.0, 15.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(80),
        );
        assert!(!m.bare_chip_send("/check"), "typing retires the chip enter in the same frame");
    }

    #[test]
    fn a_swipe_trail_keeps_the_last_600ms() {
        let mut m = Model::new();
        let t0 = std::time::Instant::now();
        let ms = |n| std::time::Duration::from_millis(n);
        m.trail = vec![[0.0, 0.0], [6.0, 0.0], [12.0, 0.0]];
        m.trail_at = vec![t0, t0 + ms(200), t0 + ms(500)];
        m.retain_trail(t0 + ms(600));
        assert_eq!(m.trail.len(), 3, "a point 600 ms old is still on the line");
        m.retain_trail(t0 + ms(601));
        assert_eq!(m.trail, vec![[6.0, 0.0], [12.0, 0.0]]);
        m.retain_trail(t0 + ms(200 + 601));
        assert_eq!(m.trail, vec![[12.0, 0.0]]);
        m.retain_trail(t0 + ms(500 + 600));
        assert_eq!(m.trail, vec![[12.0, 0.0]], "a point exactly 600 ms old stays");
        m.retain_trail(t0 + ms(500 + 601));
        assert_eq!(m.trail, vec![[12.0, 0.0]], "the point under a resting finger is not aged off");
    }

    #[test]
    fn a_paused_finger_keeps_the_dot_when_the_trail_was_emptied() {
        let mut m = Model::new();
        let t0 = std::time::Instant::now();
        m.swipe_path = vec![[1.0, 2.0], [5.0, 2.0]];
        // The drawn line has already faded. The finger has not moved past the last sample.
        m.push_trail_point([5.0, 2.0], t0);
        assert_eq!(m.trail, vec![[5.0, 2.0]], "a still finger puts the dot back");
        m.retain_trail(t0 + std::time::Duration::from_millis(700));
        assert_eq!(m.trail.len(), 1, "pausing does not erase the dot");
    }

    #[test]
    fn a_faded_trail_still_decodes_the_whole_swipe() {
        let mut m = Model::new();
        m.tab = 5;
        m.search_on = true;
        m.swiping = true;
        m.swipe_q = [0.0, 0.0];
        m.swipe_p = [9.0, 0.0];
        m.swipe_a = [0.5, 1.0];
        m.swipe_key = 1.0;
        let path = crate::client::swipe::trace("cure");
        m.swipe_path = path.clone();
        m.trail = vec![*path.last().unwrap()];
        m.trail_at = vec![std::time::Instant::now()];
        assert!(m.finish_swipe(true, true, None));
        assert_eq!(m.search, "cure ");
        assert!(m.trail.is_empty() && m.swipe_path.is_empty());
    }

    #[test]
    fn a_swipe_highlights_the_key_under_the_finger_and_clears_on_lift() {
        let mut m = Model::new();
        m.tab = 4;
        m.swipe = true;
        m.hits.push(([0.0, 0.0, 20.0, 20.0], Kind::Char('q')));
        m.hits.push(([30.0, 0.0, 20.0, 20.0], Kind::Char('w')));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        m.apply(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span);
        assert!(m.under == Some(Kind::Char('q')));
        assert!(m.swiping);
        m.apply(None, &mut cfg, &[Touch::Move { id: 1, pos: [35.0, 10.0] }], box_, box_, &mut span);
        assert!(m.under == Some(Kind::Char('w')));
        assert!(m.trail.len() >= 2);
        m.apply(None, &mut cfg, &[Touch::Up { id: 1, pos: [35.0, 10.0] }], box_, box_, &mut span);
        assert!(m.under.is_none());
        assert!(m.trail.is_empty(), "the line is cleared when the finger lifts");
        assert!(!m.swiping);
    }

    #[test]
    fn a_resting_finger_jitters_and_the_hold_still_opens_the_row() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.set_density(1.0);
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        // 2 px, then 3 px: normal touchscreen noise, inside 8 dp at density 1.
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [12.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(180),
        );
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [10.0, 13.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(360),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"), "jitter under 8 dp still opens the row");
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [11.0, 12.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(700),
        );
        assert_eq!(m.chip_did, 0, "the lift after the row is open does not send");

        // Past the slop at density 1: no row and no send. 10 px is still under the 12 px drag.
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [20.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.is_none(), "10 px at density 1 is past the hold slop");
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [20.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(700),
        );
        assert_eq!(m.chip_did, 0, "a drifted hold does not send on the way up");

        // The same 10 px is inside 8 dp once the panel is denser (8 * 2.5 = 20).
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.set_density(2.5);
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [13.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(120),
        );
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [20.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(240),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"), "10 px is inside 8 dp at density 2.5");

        // 16 px is past the 12 px key drag and inside 8 dp at density 2.5 (20 px). It is still a hold.
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.set_density(2.5);
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [26.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(
            m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"),
            "16 px is inside 8 dp at density 2.5, so the 12 px drag does not cancel the hold"
        );

        // The same travel, lifted before 500 ms, is a tap.
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.set_density(2.5);
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [26.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(40),
        );
        assert_eq!(m.bare_line.as_deref(), Some("/sit"), "a short lift inside 8 dp still sends");
        assert_eq!(m.chip_did, 1);

        // Past 8 dp (22 px) the hold does not open and the lift does not send.
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        m.set_density(2.5);
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [32.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.is_none(), "22 px is past 8 dp at density 2.5");
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [32.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(700),
        );
        assert_eq!(m.chip_did, 0, "a hold past the slop does not send on the way up");
    }

    #[test]
    fn a_second_finger_lift_does_not_block_the_chip_hold() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        // Finger 1 rests on empty space. Finger 2 takes the chip and becomes the primary.
        m.apply_at(None, &mut cfg, &[Touch::Down { id: 1, pos: [200.0, 200.0], tool: 1 }], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [10.0, 10.0], tool: 1 }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(40),
        );
        // Finger 1 lifts well past the slop. That is not the chip's finger.
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [213.0, 200.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(80),
        );
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 2, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(540));
        assert!(
            m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"),
            "the other finger's lift does not cancel the hold"
        );
    }

    #[test]
    fn a_second_finger_inside_the_dp_slop_rolls_over_the_chip() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [400u32, 400];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = vec!["/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Pin(0)));
        // 8 dp at density 2.5 is 20 px. 16 px is past the old fixed 12 px and still inside the chip's tap.
        m.set_density(2.5);
        m.apply_at(None, &mut cfg, &[Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 }], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [26.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [200.0, 200.0], tool: 1 }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(300),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        // The rollover rule follows the same 8 dp slop: the second finger is the next press (its key is not
        // dropped), and the chip under it is neither held nor sent.
        assert!(m.chip_action.is_none(), "a second finger inside 8 dp rolls the chip over");
        assert_eq!(m.chip_did, 0);
        assert_eq!(m.primary, Some(2));
    }

    #[test]
    fn a_press_keeps_the_command_it_landed_on() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/logout".into(), "/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(1)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        // A command noted before the lift inserts at the front and shifts every later recent.
        m.recent.insert(0, "/wave".into());
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [11.0, 12.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(40),
        );
        assert_eq!(m.bare_line.as_deref(), Some("/sit"), "the lift sends the command the finger landed on");
        assert_eq!(m.chip_did, 1);

        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/logout".into(), "/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(1)));
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.recent.insert(0, "/wave".into());
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [12.0, 10.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"), "the row is for the command under the finger");
    }

    #[test]
    fn a_press_uses_the_command_painted_before_the_recent_list_shifts() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        // The chip was painted as Recent(1) = "/sit". Absorb inserts at the front before the finger lands,
        // so a fresh lookup of that index is "/logout".
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/logout".into(), "/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(1)));
        m.chip_paint.push((Kind::Recent(1), "/sit".into()));
        m.recent.insert(0, "/wave".into());
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(40),
        );
        assert_eq!(m.bare_line.as_deref(), Some("/sit"), "the tap sends the command that was painted");
        assert_eq!(m.chip_did, 1);

        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/logout".into(), "/sit".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(1)));
        m.chip_paint.push((Kind::Recent(1), "/sit".into()));
        m.recent.insert(0, "/wave".into());
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        assert!(m.chip_action.as_ref().is_some_and(|a| a.cmd == "/sit"), "the row is for the command that was painted");
    }

    #[test]
    fn a_full_pin_row_refuses_another_pin() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let mut m = Model::new();
        m.tab = 4;
        m.pins = (0..16).map(|i| format!("/p{i}")).collect();
        let kept = m.pins.clone();
        m.recent = vec!["/wave".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        m.apply_at(None, &mut cfg, &[down], box_, box_, &mut span, t0);
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Move { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(200),
        );
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(500));
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Up { id: 1, pos: [12.0, 11.0] }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(540),
        );
        let pin = m.chip_buttons.iter().find(|(_, k)| *k == Kind::ChipPinToggle).unwrap().0;
        let at = [pin[0] + pin[2] * 0.5, pin[1] + pin[3] * 0.5];
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: at, tool: 1 }, Touch::Up { id: 2, pos: at }],
            box_,
            box_,
            &mut span,
            t0 + std::time::Duration::from_millis(600),
        );
        assert_eq!(m.pins, kept, "a full row does not drop the oldest pin");
        assert_eq!(m.recent, vec!["/wave".to_string()], "the recent stays when the pin is refused");
        assert!(m.chip_undo.is_none());
        assert_eq!(m.chip_status, super::PIN_FULL);
        assert!(!cfg.thor_pins_ready, "a refused pin is not saved");
    }

    #[test]
    fn a_chip_enter_waits_for_the_game_frame_to_drain() {
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let box_ = [100u32, 100];
        let t0 = std::time::Instant::now();
        let down = Touch::Down { id: 1, pos: [10.0, 10.0], tool: 1 };
        let up = Touch::Up { id: 1, pos: [12.0, 11.0] };
        let mut m = Model::new();
        m.tab = 4;
        m.recent = vec!["/heal".into()];
        m.hits.push(([0.0, 0.0, 80.0, 40.0], Kind::Recent(0)));
        m.apply_at(None, &mut cfg, &[down, up], box_, box_, &mut span, t0);
        assert_eq!(m.bare_line.as_deref(), Some("/heal"));
        // The companion runs again with no game frame (main surface down, or the opening movie).
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(30));
        assert_eq!(m.bare_line.as_deref(), Some("/heal"), "a companion pass does not drop the token");
        assert!(m.bare_chip_send("/heal"), "the enter still matches when the game frame finally runs");

        m.apply_at(None, &mut cfg, &[down, up], box_, box_, &mut span, t0 + std::time::Duration::from_millis(60));
        // Several companion passes, still no game frame: the token waits.
        for ms in [70, 80] {
            m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(ms));
        }
        assert_eq!(m.bare_line.as_deref(), Some("/heal"), "companion passes alone never retire it");
        m.note_swkbd_drained();
        assert_eq!(m.bare_line.as_deref(), Some("/heal"), "the drain itself leaves it for that frame's Enter");
        m.apply_at(None, &mut cfg, &[], box_, box_, &mut span, t0 + std::time::Duration::from_millis(90));
        assert!(m.bare_line.is_none(), "the companion pass after a drain retires an Enter that was swallowed");
    }

    #[test]
    fn a_chip_label_is_the_command_cut_with_dots() {
        let width = |s: &str| s.chars().count() as f32;
        assert_eq!(super::ellipsize("/sea all", 20.0, width), "/sea all");
        assert_eq!(super::ellipsize("/pcmd breakup", 8.0, width), "/pcmd...");
        assert_eq!(super::ellipsize("/sea all", 2.0, width), "/s");
    }

    /// An items page with `len` rows, four on screen, and a drag of `px` per 16 ms sample, then a lift.
    fn flung(len: usize, px: f32) -> (Model, std::time::Instant, thor_logic::ScreenLayout) {
        let screen = [1240u32, 1080];
        let sl = thor_logic::screen_layout(screen, 1.0);
        let mut m = Model::new();
        m.note_density(1.0);
        m.tab = 3;
        m.list_len = len;
        m.list_rows = 4.0;
        m.row_h = sl.target;
        m.hits.push(([0.0, 0.0, sl.size[0] as f32, sl.size[1] as f32], Kind::List));
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let t0 = std::time::Instant::now();
        let ms = |n: u64| t0 + std::time::Duration::from_millis(n);
        let k = screen[1] as f32 / sl.size[1] as f32;
        let mut y = 700.0;
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 1, pos: [300.0, y], tool: 1 }],
            sl.size,
            screen,
            &mut span,
            ms(0),
        );
        for i in 1..=6u64 {
            y -= px * k;
            let ev = [Touch::Move { id: 1, pos: [300.0, y] }];
            m.apply_at(None, &mut cfg, &ev, sl.size, screen, &mut span, ms(i * 16));
        }
        m.apply_at(None, &mut cfg, &[Touch::Up { id: 1, pos: [300.0, y] }], sl.size, screen, &mut span, ms(6 * 16));
        (m, ms(6 * 16), sl)
    }

    #[test]
    fn an_item_drag_flings_in_pixels_and_a_touch_stops_it() {
        let (mut m, t, sl) = flung(200, 30.0);
        assert!(m.flinging(), "a fast lift flings");
        let lifted = m.scroll;
        assert!(lifted.fract() != 0.0, "the list scrolls in pixels, not rows: {lifted}");
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let one = std::time::Duration::from_millis(16);
        m.apply_at(None, &mut cfg, &[], sl.size, [1240, 1080], &mut span, t + one);
        let after = m.scroll;
        assert!(after > lifted, "momentum keeps the drag's direction: {lifted} -> {after}");
        // A finger down stops it where it is.
        m.apply_at(
            None,
            &mut cfg,
            &[Touch::Down { id: 2, pos: [300.0, 500.0], tool: 1 }],
            sl.size,
            [1240, 1080],
            &mut span,
            t + one * 2,
        );
        assert!(!m.flinging());
        let held = m.scroll;
        m.apply_at(None, &mut cfg, &[], sl.size, [1240, 1080], &mut span, t + one * 3);
        assert_eq!(m.scroll, held);
    }

    #[test]
    fn an_item_fling_stops_at_the_end() {
        let (mut m, t, sl) = flung(9, 30.0);
        let mut cfg = crate::config::Config::default();
        let mut span = 1.0;
        let one = std::time::Duration::from_millis(16);
        let max = m.list_len as f32 - m.list_rows;
        let mut frames = 0;
        while m.flinging() && frames < 400 {
            frames += 1;
            m.apply_at(None, &mut cfg, &[], sl.size, [1240, 1080], &mut span, t + one * frames);
        }
        assert!(!m.flinging(), "the end stops the fling");
        assert!(frames < 60, "a hard stop, not a long coast past the end: {frames} frames");
        assert!((m.scroll - max).abs() < 1e-4, "stopped on the last row: {} vs {max}", m.scroll);
    }

    #[test]
    fn nm_label_ink_is_dimmer_for_scan_dots() {
        assert_eq!(nm_ink(false), YELLOW);
        let dim = nm_ink(true);
        assert!(dim.iter().zip(YELLOW.iter()).all(|(a, b)| a <= b) && dim != YELLOW);
    }
}
