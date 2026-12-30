use super::{Control, Fingers, Sample};
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

mod drawer;
mod mini;
use mini::MiniAction;
pub use mini::{Marker, MiniFrame, MiniSettings};
mod paint;
pub use drawer::ToolRequest;
pub use paint::tools_panel;

// Layout units at an 800 x 400 baseline. Stored centres are fractions of the current surface.
const DEFAULTS: [(f32, f32); 12] = [
    (90., 208.),
    (710., 208.),
    (210., 310.),
    (590., 310.),
    (90., 51.),
    (90., 103.),
    (710., 51.),
    (710., 103.),
    (290., 344.),
    (510., 344.),
    (351., 295.),
    (449., 295.),
];
const KEYBOARD: usize = DEFAULTS.len();
const GROUPS: [&str; 13] =
    ["D-pad", "Face", "Move", "Camera", "L2", "L1", "R2", "R1", "L3", "R3", "Select", "Start", "Keyboard"];
const BUTTONS: [u8; 8] = [9, 8, 12, 11, 10, 13, 15, 14];
const LABELS: [&str; 16] = [
    "Circle", "Square", "Triangle", "Cross", "Right", "Left", "Up", "Down", "L1", "L2", "L3", "R1", "R2", "R3",
    "Start", "Select",
];
const ACTIONS: [&str; 16] = [
    "Cancel",
    "Main menu",
    "Active window",
    "Confirm",
    "Right",
    "Left",
    "Up",
    "Down",
    "Autorun",
    "Ctrl macros",
    "Rest / lock",
    "Keyboard",
    "Alt macros",
    "View",
    "Log out",
    "Hide UI",
];
const DIRS: [Vec2; 4] = [Vec2::RIGHT, Vec2::LEFT, Vec2::UP, Vec2::DOWN];
const HEADER_HEIGHT: f32 = 50.;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Place {
    x: f32,
    y: f32,
    size: u8,
}

// Keep old group sizes and the global opacity. Relative adjustments survive changes to All controls.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Adjustment {
    scale: f32,
    opacity: i16,
}
impl Default for Adjustment {
    fn default() -> Self {
        Self { scale: 1., opacity: 0 }
    }
}

fn control_key(group: usize, button: Option<u8>) -> usize {
    match group {
        0 => button.unwrap_or(6) as usize,
        1 => button.unwrap_or(3) as usize,
        2 | 3 => 14 + group,
        KEYBOARD => 18,
        _ => BUTTONS[group - 4] as usize,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub hold: bool,
    pub classic: bool,
    pub mini_map: MiniSettings,
    pub opacity: u8,
    size: u8,
    adjust: [Adjustment; 19],
    // Indexed by the physical control, independently of its assigned action.
    disabled: [bool; 19],
    floating: [bool; 2],
    pub bindings: [u8; 16],
    places: [Place; 12],
    // Keep the original fixed-length array readable in saved layouts.
    keyboard: Place,
    pub tools_opacity: u8,
    pub all_maps: bool,
    tools_right: bool,
    tools_y: f32,
    // None keeps the original left/right dock. Top and bottom store the horizontal fraction.
    tools_x: Option<f32>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            hold: false,
            classic: false,
            mini_map: MiniSettings::default(),
            opacity: 75,
            size: 100,
            adjust: [Adjustment::default(); 19],
            disabled: [false; 19],
            floating: [false; 2],
            bindings: std::array::from_fn(|i| i as u8),
            tools_opacity: 100,
            all_maps: false,
            tools_right: false,
            tools_y: 0.82,
            tools_x: None,
            places: DEFAULTS.map(|(x, y)| Place { x: x / 800., y: y / 400., size: 100 }),
            keyboard: Place { x: 0.5, y: 295. / 400., size: 100 },
        }
    }
}

impl Settings {
    fn base_size(&self, i: usize) -> f32 {
        (self.place(i).size as f32 * self.size as f32 / 100.).clamp(60., 160.)
    }
    fn size_for(&self, i: usize, b: Option<u8>) -> u8 {
        (self.base_size(i) * self.adjust[control_key(i, b)].scale).round().clamp(60., 160.) as u8
    }
    fn opacity_for(&self, i: usize, b: Option<u8>) -> u8 {
        (self.opacity as i32 + self.adjust[control_key(i, b)].opacity as i32).clamp(20, 100) as u8
    }
    fn place(&self, i: usize) -> &Place {
        if i == KEYBOARD { &self.keyboard } else { &self.places[i] }
    }

    fn place_mut(&mut self, i: usize) -> &mut Place {
        if i == KEYBOARD { &mut self.keyboard } else { &mut self.places[i] }
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Down,
    Move,
    Up,
    Cancel,
}

/// The result after native buttons and the client's UI have had first refusal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldTouch {
    Pointer,
    Captured,
    Tap,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Request {
    Keyboard,
    Speak,
    Clear,
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Layout,
    Buttons,
    Macros,
    Reset,
}
#[derive(Clone, Copy, PartialEq)]
enum Slider {
    Size,
    Opacity,
    Zoom,
}
impl Slider {
    fn range(self, mini: bool) -> (f32, f32) {
        match self {
            Self::Zoom => (50., 200.),
            Self::Size if mini => (84., 220.),
            Self::Size => (60., 160.),
            Self::Opacity => (20., 100.),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Keyboard,
    Speak,
    Clear,
    Drawer,
    DrawerPanel,
    DrawerSettings,
    AllMaps(bool),
    Mini(MiniAction),
    About,
    MapPower(bool),
    OpenMap,
    Restore,
    Power,
    Edit,
    Tab(Page),
    All(bool),
    Disable(bool),
    Floating(bool),
    MovePanel,
    TogglePanel,
    Slide(Slider),
    Mode(bool),
    Classic(bool),
    AskReset,
    Save,
    Cancel,
    Reset,
    Bind(u8),
}

#[derive(Clone, Copy)]
struct Bar {
    area: Rect,
    action: Action,
    label: &'static str,
}

#[derive(Clone, Copy)]
enum Touch {
    Bar(Action),
    Panel(Vec2),
    MoveMap(Vec2),
    Slide(Slider),
    Keyboard,
    Tools { action: Action, start: Pos2, at: Option<Pos2> },
    Play(usize, Option<u8>),
    Floating { group: usize, origin: Pos2, dragged: bool, start: std::time::Instant },
    Drag { group: usize, offset: Vec2, start: Pos2, moved: bool },
    Blocked,
}

pub struct Overlay {
    settings: Settings,
    draft: Option<Settings>,
    mini_draft: Option<MiniSettings>,
    mini_frame: Option<MiniFrame>,
    about: bool,
    tools_draft: Option<drawer::ToolsDraft>,
    selected: usize,
    button: Option<u8>,
    page: Page,
    all: bool,
    panel_top: Option<Pos2>,
    editor_collapsed: bool,
    unit: f32,
    screen: Vec2,
    world: bool,
    lobby_field: bool,
    lobby_keyboard: bool,
    expanded: bool,
    navigator: Option<bool>,
    map_ready: bool,
    tool_request: Option<ToolRequest>,
    contacts: BTreeMap<u64, Touch>,
    fingers: Fingers,
    dirty: bool,
    pub save_failed: bool,
    keyboard: Option<[f32; 4]>,
    chat: bool,
    request: Option<Request>,
}

impl Default for Overlay {
    fn default() -> Self {
        Self::new(Settings::default())
    }
}

impl Overlay {
    pub fn new(mut settings: Settings) -> Self {
        settings.mini_map.normalize();
        settings.size = settings.size.clamp(60, 160);
        settings.tools_opacity = settings.tools_opacity.clamp(20, 100);
        settings.opacity = settings.opacity.clamp(20, 100);
        for (i, b) in settings.bindings.iter_mut().enumerate() {
            if *b >= 16 {
                *b = i as u8;
            }
        }
        for p in settings.places.iter_mut().chain([&mut settings.keyboard]) {
            p.x = p.x.clamp(0., 1.);
            p.y = p.y.clamp(0., 1.);
            p.size = p.size.clamp(60, 160);
        }
        Self {
            settings,
            draft: None,
            mini_draft: None,
            mini_frame: None,
            about: false,
            tools_draft: None,
            selected: 0,
            button: None,
            page: Page::Layout,
            all: true,
            panel_top: None,
            editor_collapsed: false,
            unit: 1.,
            screen: Vec2::ZERO,
            world: false,
            lobby_field: false,
            lobby_keyboard: false,
            expanded: false,
            navigator: None,
            map_ready: false,
            tool_request: None,
            contacts: BTreeMap::new(),
            fingers: Fingers::default(),
            dirty: false,
            save_failed: false,
            keyboard: None,
            chat: false,
            request: None,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }
    fn layout(&self) -> &Settings {
        self.draft.as_ref().unwrap_or(&self.settings)
    }
    /// Moving between lobby fields with the controller must not cover the buttons with Android's IME.
    /// Tapping the text field or keyboard icon still lets the platform edit the focused field.
    pub fn lobby_ime(&mut self, focused: bool, tapped: bool) -> bool {
        self.lobby_field = focused && !self.world && self.draft.is_none();
        self.lobby_keyboard = self.lobby_field && (tapped || self.lobby_keyboard || !self.settings.enabled);
        self.lobby_keyboard
    }

    pub fn request(&mut self) -> Option<Request> {
        self.request.take()
    }

    /// Attach the toolbar to the Classic or Modern keyboard. Only chat has a draft we can clear.
    pub fn keyboard(&mut self, bounds: Option<[f32; 4]>, chat: bool) {
        let chat = chat && self.world && bounds.is_some();
        if bounds.is_some() != self.keyboard.is_some() || self.chat != chat {
            self.release();
            self.draft = None;
            self.tools_draft = None;
            self.expanded = false;
            self.button = None;
        }
        self.keyboard = bounds;
        self.chat = chat;
    }

    fn visible(&self) -> bool {
        self.mini_draft.is_none()
            && self.tools_draft.is_none()
            && !self.about
            && self.keyboard.is_none()
            && (self.draft.is_some() || self.settings.enabled)
    }

    pub fn viewport(&mut self, pixels: [u32; 2], world: bool) {
        let [w, h] = pixels.map(|x| x as f32);
        let unit = (w / 800.).min(h / 400.).max(0.01);
        let screen = vec2(w, h) / unit;
        if self.screen != screen || self.unit != unit || self.world != world {
            if self.world != world {
                self.dismiss();
            } else {
                self.release();
            }
            (self.screen, self.unit, self.world) = (screen, unit, world);
        }
    }

    /// Drop transient controls when leaving the world or disabling the entire drawer.
    pub fn dismiss(&mut self) {
        self.release();
        self.mini_draft = None;
        self.mini_frame = None;
        self.about = false;
        self.tools_draft = None;
        self.tool_request = None;
        self.navigator = None;
        self.map_ready = false;
        self.lobby_field = false;
        self.lobby_keyboard = false;
        self.expanded = false;
        self.draft = None;
        self.button = None;
        self.keyboard = None;
        self.chat = false;
        self.request = None;
    }

    pub fn release(&mut self) {
        self.fingers = Fingers::default();
        self.contacts.clear();
    }

    pub fn has_floating(&self) -> bool {
        self.settings.enabled && self.settings.floating.contains(&true)
    }

    /// Exclusive screens stop motion immediately. Swallow the release so it cannot click through.
    pub fn cancel_floating(&mut self) {
        for (&id, touch) in &mut self.contacts {
            if matches!(touch, Touch::Floating { .. }) {
                self.fingers.end(id, true);
                *touch = Touch::Blocked;
            }
        }
    }

    fn floating_origin(&self, i: usize) -> Option<Pos2> {
        self.contacts.values().find_map(|touch| match *touch {
            Touch::Floating { group, origin, .. } if group == i => Some(origin),
            _ => None,
        })
    }

    /// Run after touch filters. Only an unclaimed press on open ground can become a stick.
    /// A short tap still goes to the client for targeting. Drags keep their original side.
    pub fn field_touch(&mut self, id: u64, phase: Phase, xy: [f32; 2], open: bool) -> FieldTouch {
        use FieldTouch::*;
        let point = pos2(xy[0] / self.unit, xy[1] / self.unit);
        if phase == Phase::Down {
            let group = if point.x < self.screen.x * 0.5 { 2 } else { 3 };
            if !open
                || !self.world
                || self.screen.x < 799.
                || !self.visible()
                || self.expanded
                || !self.floats(group)
                || !self.shown(group, None)
                || (self.wants_mini_map() && self.settings.mini_map.bounds(self.screen).contains(point))
            {
                return Pointer;
            }
            // A menu can leave room for both thumbs on only one side. Never
            // take a menu press or substitute a fixed or disabled stick.
            let group = if self.floating_origin(group).is_some() {
                let other = if group == 2 { 3 } else { 2 };
                if !self.floats(other) || !self.shown(other, None) || self.floating_origin(other).is_some() {
                    self.contacts.insert(id, Touch::Blocked);
                    return Captured;
                }
                other
            } else {
                group
            };
            self.contacts
                .insert(id, Touch::Floating { group, origin: point, dragged: false, start: std::time::Instant::now() });
            self.fingers.start(id, Control::Neutral);
            return Captured;
        }
        let Some(&Touch::Floating { group, origin, dragged, start }) = self.contacts.get(&id) else {
            return Pointer;
        };
        let moved = dragged || point.distance(origin) >= 5.;
        if phase == Phase::Move {
            if moved {
                self.contacts.insert(id, Touch::Floating { group, origin, dragged: true, start });
                self.fingers.update(id, self.control(group, None, point));
            }
        } else {
            self.contacts.remove(&id);
            self.fingers.end(id, true);
            if phase == Phase::Up && open && !moved && start.elapsed().as_secs_f32() < 25. / 60. {
                return Tap;
            }
        }
        Captured
    }

    fn groups(&self) -> std::ops::Range<usize> {
        0..if self.world || self.draft.is_some() { GROUPS.len() } else { 2 }
    }

    fn shown(&self, group: usize, button: Option<u8>) -> bool {
        self.draft.is_some() || !self.settings.disabled[control_key(group, button)]
    }

    fn floats(&self, group: usize) -> bool {
        self.draft.is_none() && matches!(group, 2 | 3) && self.settings.floating[group - 2]
    }

    fn dpad_direction(&self, v: Vec2) -> Option<u8> {
        direction(v).filter(|&b| self.shown(0, Some(b)))
    }

    fn scale(&self, i: usize) -> f32 {
        if i < 2 { self.layout().base_size(i) / 100. } else { self.button_scale(i, None) }
    }
    fn button_scale(&self, i: usize, b: Option<u8>) -> f32 {
        self.layout().size_for(i, b) as f32 / 100.
    }

    fn centre(&self, i: usize) -> Pos2 {
        if self.floats(i)
            && let Some(at) = self.floating_origin(i)
        {
            return at;
        }
        let p = self.layout().place(i);
        let margin = match i {
            0 | 1 => {
                let pad = (0..4).map(|j| self.button_scale(i, Some(j + if i == 0 { 4 } else { 0 }))).fold(0., f32::max);
                Vec2::splat(68f32.max(42. + 23. * pad / self.scale(i)))
            }
            2 | 3 => vec2(56., 56.),
            KEYBOARD => Vec2::splat(17.),
            _ => vec2(39., 21.),
        } * self.scale(i)
            + Vec2::splat(5.);
        let at = vec2(p.x * self.screen.x, p.y * self.screen.y);
        at.clamp(margin, self.screen - margin).to_pos2()
    }

    fn hit(&self, point: Pos2) -> Option<(usize, Option<u8>)> {
        for i in self.groups().rev() {
            if self.floats(i) || (i >= 2 && !self.shown(i, None)) {
                continue;
            }
            let v = (point - self.centre(i)) / self.scale(i);
            match i {
                0 => {
                    let b = direction(v);
                    if !b.map_or_else(|| (4..8).any(|n| self.shown(0, Some(n))), |n| self.shown(0, Some(n))) {
                        continue;
                    }
                    let reach = (40. + 29. * self.button_scale(0, b) / self.scale(0)).max(52.);
                    if v.length() <= reach {
                        return Some((0, b));
                    }
                }
                1 => {
                    for (b, d) in DIRS.into_iter().enumerate() {
                        if self.shown(i, Some(b as u8))
                            && (v - d * 42.).length() * self.scale(i) <= 25. * self.button_scale(i, Some(b as u8))
                        {
                            return Some((1, Some(b as u8)));
                        }
                    }
                    if self.draft.is_some() && v.length() <= 65. {
                        return Some((1, None));
                    }
                }
                2 | 3 if v.length() <= 57. => return Some((i, None)),
                KEYBOARD => {
                    if v.x.abs() <= 16. && v.y.abs() <= 17. {
                        return Some((i, None));
                    }
                }
                4.. if v.x.abs() <= 39. && v.y.abs() <= 22. => return Some((i, Some(BUTTONS[i - 4]))),
                _ => {}
            }
        }
        None
    }

    fn control(&self, i: usize, b: Option<u8>, point: Pos2) -> Control {
        let delta = (point - self.centre(i)) / self.scale(i);
        if i == 2 || i == 3 {
            return Control::Stick { right: i == 3, x: delta.x / 32., y: -delta.y / 32. };
        }
        let button = if i == 0 { self.dpad_direction(delta) } else { b };
        button.map_or(Control::Neutral, |n| Control::Button {
            index: self.settings.bindings[n as usize],
            hold: self.settings.hold,
        })
    }

    fn panel(&self) -> Rect {
        let (height, home) = if let Some(d) = self.mini_draft {
            // Keep the editor opposite the map until the player positions it by hand.
            let x = if d.x < 0.5 { self.screen.x - 196. } else { 196. };
            (372., pos2(x, (self.screen.y - 372.) * 0.5))
        } else {
            (276., pos2(self.screen.x * 0.5, 4.))
        };
        let size = vec2(364., if self.editor_collapsed { HEADER_HEIGHT } else { height });
        let at = self.panel_top.unwrap_or(home) - vec2(size.x * 0.5, 0.);
        Rect::from_min_size(at.clamp(Pos2::ZERO, (self.screen - size).to_pos2()), size)
    }

    fn editor_header(&self, bars: &mut Vec<Bar>) {
        use Action::*;
        let origin = self.panel().center_top() + vec2(0., HEADER_HEIGHT * 0.5 + 1.);
        let mut add = |left, right, action, label| {
            let area = Rect::from_min_max(origin + vec2(left, -18.), origin + vec2(right, 18.));
            bars.push(Bar { area, action, label });
        };
        let title = if self.mini_draft.is_some() { "Mini Map" } else { "Gamepad" };
        let show_reset = self.mini_draft.is_none() && !self.editor_collapsed;
        add(-167., if show_reset { 48. } else { 134. }, MovePanel, title);
        if show_reset {
            add(51., 135., AskReset, "Reset");
        }
        add(137., 173., TogglePanel, if self.editor_collapsed { "Expand" } else { "Collapse" });
    }

    fn editor_bars(&self, bars: &mut Vec<Bar>) {
        use Action::*;
        let origin = self.panel().center_top() + vec2(0., HEADER_HEIGHT);
        let mut add = |x: f32, y: f32, w: f32, h: f32, action, label| {
            bars.push(Bar { area: Rect::from_center_size(origin + vec2(x, y), vec2(w, h)), action, label });
        };
        if self.page == Page::Reset {
            add(-85., 121., 162., 40., Tab(Page::Layout), "Keep edits");
            add(85., 121., 162., 40., Reset, "Restore defaults");
            return;
        }
        for (i, (page, title)) in
            [(Page::Layout, "Layout"), (Page::Buttons, "Buttons"), (Page::Macros, "Macros")].into_iter().enumerate()
        {
            add((i as f32 - 1.) * 112., 20., 111., 32., Tab(page), title);
        }
        let disabled = self.layout().disabled[control_key(self.selected, self.button)];
        let toggle = Disable(!disabled);
        let label = if disabled { "Enable" } else { "Disable" };
        match self.page {
            Page::Layout => {
                let name = self.button.map_or(GROUPS[self.selected], |b| LABELS[b as usize]);
                if self.all {
                    add(-85., 57., 164., 34., All(true), "All controls");
                    add(85., 57., 164., 34., All(false), name);
                } else {
                    add(-110., 57., 114., 34., All(true), "All controls");
                    add(12., 57., 118., 34., All(false), name);
                    add(122., 57., 90., 34., toggle, label);
                }
                add(9., 97., 190., 36., Slide(Slider::Size), "Size");
                add(9., 135., 190., 30., Slide(Slider::Opacity), "Opacity");
                if !self.all && matches!(self.selected, 2 | 3) {
                    add(12., 165., 98., 28., Floating(false), "Fixed");
                    add(116., 165., 102., 28., Floating(true), "Floating");
                }
            }
            Page::Buttons => {
                if self.button.is_some() {
                    add(-129., 55., 76., 30., toggle, label);
                    add(136., 55., 68., 32., Restore, "Default");
                    let order = [3, 0, 1, 2, 6, 7, 5, 4, 8, 11, 9, 12, 10, 13, 15, 14];
                    for (i, b) in order.into_iter().enumerate() {
                        add(
                            -126. + (i % 4) as f32 * 84.,
                            86. + (i / 4) as f32 * 28.,
                            81.,
                            26.,
                            Bind(b),
                            ACTIONS[b as usize],
                        );
                    }
                }
            }
            Page::Macros => {
                add(-85., 88., 164., 82., Mode(false), "Toggle");
                add(85., 88., 164., 82., Mode(true), "Hold");
            }
            Page::Reset => unreachable!(),
        }
        add(-128., 204., 78., 34., Classic(true), "Classic");
        add(-46., 204., 78., 34., Classic(false), "Modern");
        add(43., 204., 78., 34., Cancel, "Cancel");
        add(128., 204., 78., 34., Save, "Save");
    }

    fn slider_value(&self, kind: Slider) -> u8 {
        if let Some(d) = self.tools_draft {
            return d.opacity;
        }
        if let Some(d) = self.mini_draft {
            return match kind {
                Slider::Size => d.size,
                Slider::Opacity => d.opacity,
                Slider::Zoom => d.zoom,
            };
        }
        let d = self.layout();
        match (self.all, kind) {
            (_, Slider::Zoom) => unreachable!(),
            (true, Slider::Size) => d.size,
            (true, Slider::Opacity) => d.opacity,
            (false, Slider::Size) => d.size_for(self.selected, self.button),
            (false, Slider::Opacity) => d.opacity_for(self.selected, self.button),
        }
    }
    fn slide(&mut self, kind: Slider, x: f32) {
        let mini = self.mini_draft.is_some();
        let (min, max) = kind.range(mini);
        let panel = if self.tools_draft.is_some() { self.tools_panel() } else { self.panel() };
        let f = ((x - panel.center().x + 86.) / 190.).clamp(0., 1.);
        let value = (min + f * (max - min)).round() as u8;
        if let Some(d) = &mut self.tools_draft {
            d.opacity = value;
        } else if let Some(d) = &mut self.mini_draft {
            match kind {
                Slider::Size => d.size = value,
                Slider::Opacity => d.opacity = value,
                Slider::Zoom => d.zoom = value,
            }
        } else if let Some(d) = self.draft.as_mut() {
            let i = self.selected;
            let key = control_key(i, self.button);
            match (self.all, kind) {
                (_, Slider::Zoom) => unreachable!(),
                (true, Slider::Size) => d.size = value,
                (true, Slider::Opacity) => d.opacity = value,
                (false, Slider::Size) => d.adjust[key].scale = value as f32 / d.base_size(i),
                (false, Slider::Opacity) => d.adjust[key].opacity = value as i16 - d.opacity as i16,
            }
        }
    }

    fn bars(&self) -> Vec<Bar> {
        use Action::*;
        let mut bars = Vec::new();
        if let Some(bounds) = self.keyboard {
            let [x, y, w, h] = bounds.map(|v| v / self.unit);
            let right = (x + w).clamp(if self.chat { 188. } else { 134. }, self.screen.x - 4.);
            let cy = if y >= 44. {
                y - 23.
            } else if y + h + 44. <= self.screen.y {
                y + h + 23.
            } else {
                23.
            };
            if self.chat {
                bars.push(Bar {
                    area: Rect::from_center_size(pos2(right - 155., cy), vec2(52., 36.)),
                    action: Clear,
                    label: "Clear",
                });
            }
            bars.push(Bar {
                area: Rect::from_center_size(pos2(right - 84., cy), vec2(78., 36.)),
                action: Speak,
                label: "Speak",
            });
            bars.push(Bar {
                area: Rect::from_center_size(pos2(right - 20., cy), vec2(39., 36.)),
                action: Keyboard,
                label: "Close",
            });
            return bars;
        }
        if self.draft.is_some() || self.mini_draft.is_some() {
            self.editor_header(&mut bars);
            if !self.editor_collapsed {
                if self.mini_draft.is_some() {
                    self.mini_bars(&mut bars);
                } else {
                    self.editor_bars(&mut bars);
                }
            }
        } else if self.tools_draft.is_some() {
            self.tools_bars(&mut bars);
        } else if self.about {
            bars.push(Bar {
                area: Rect::from_center_size((self.screen * 0.5 + vec2(0., 99.)).to_pos2(), vec2(164., 36.)),
                action: About,
                label: "Close",
            });
        } else {
            self.drawer_bars(&mut bars);
        }
        bars
    }

    fn action(&mut self, action: Action) {
        use Action::*;
        if action == Drawer {
            self.expanded = !self.expanded;
            self.cancel_floating();
            return;
        }
        if matches!(action, Power | Edit | MapPower(_) | OpenMap | Mini(_) | About | DrawerSettings) {
            self.expanded = false;
        }

        self.fingers = Fingers::default();
        for target in self.contacts.values_mut() {
            *target = Touch::Blocked;
        }
        match action {
            TogglePanel => {
                // Anchor the visible header even after dragging against a screen edge.
                self.panel_top = Some(self.panel().center_top());
                self.editor_collapsed = !self.editor_collapsed;
                if self.page == Page::Reset {
                    self.page = Page::Layout;
                }
            }
            DrawerSettings => self.tools_draft = Some(drawer::ToolsDraft::from(&self.settings)),
            AllMaps(on) => {
                if let Some(d) = &mut self.tools_draft {
                    d.all_maps = on;
                }
            }
            About => self.about = !self.about,
            Mini(a) => self.mini_action(a),
            MapPower(on) => self.tool_request = Some(ToolRequest::NavigatorEnabled(on)),
            OpenMap => self.tool_request = Some(ToolRequest::OpenNavigator),
            Clear => {
                if self.world && self.chat {
                    self.request = Some(Request::Clear);
                }
            }
            Keyboard | Speak => {
                if self.world {
                    self.request = Some(if action == Keyboard { Request::Keyboard } else { Request::Speak });
                } else if action == Keyboard && self.lobby_field {
                    self.lobby_keyboard = true;
                }
            }
            Power => {
                self.settings.enabled = !self.settings.enabled;
                self.dirty = true;
            }
            Edit => {
                self.draft = Some(self.settings.clone());
                self.selected = 1;
                self.button = Some(3);
                self.page = Page::Layout;
                self.panel_top = None;
                self.editor_collapsed = false;
                self.all = true;
            }
            Cancel => {
                self.draft = None;
                self.tools_draft = None;
            }
            Save => {
                if let Some(d) = self.tools_draft.take() {
                    self.dirty |= drawer::ToolsDraft::from(&self.settings) != d;
                    self.settings.tools_opacity = d.opacity;
                    self.settings.all_maps = d.all_maps;
                } else if let Some(draft) = self.draft.take() {
                    self.settings = draft;
                    self.dirty = true;
                }
            }
            other => {
                if let Some(d) = &mut self.draft {
                    match other {
                        Tab(page) => {
                            self.page = page;
                            if page == Page::Buttons {
                                self.all = false;
                            }
                        }
                        AskReset => self.page = Page::Reset,
                        All(all) => self.all = all,
                        Disable(disabled) => d.disabled[control_key(self.selected, self.button)] = disabled,
                        Floating(on) => d.floating[self.selected - 2] = on,
                        Classic(on) => d.classic = on,
                        Mode(hold) => d.hold = hold,
                        Bind(value) => {
                            if let Some(b) = self.button {
                                d.bindings[b as usize] = value;
                            }
                        }
                        Restore => {
                            if let Some(b) = self.button {
                                d.bindings[b as usize] = b;
                            }
                        }
                        Reset => {
                            self.page = Page::Layout;
                            self.all = true;
                            *d = Settings {
                                enabled: d.enabled,
                                mini_map: d.mini_map,
                                tools_opacity: d.tools_opacity,
                                all_maps: d.all_maps,
                                tools_right: d.tools_right,
                                tools_y: d.tools_y,
                                tools_x: d.tools_x,
                                ..Settings::default()
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Capture a finger at its start. Moving over a control never claims a game's existing drag.
    pub fn touch(&mut self, id: u64, phase: Phase, xy: [f32; 2]) -> bool {
        if self.screen.x < 799. {
            return false;
        }
        let point = pos2(xy[0] / self.unit, xy[1] / self.unit);
        let bar = || self.bars().iter().find(|b| b.area.contains(point)).map(|b| b.action);
        if phase == Phase::Down {
            let target =
                if (self.draft.is_some() || self.mini_draft.is_some() || self.tools_draft.is_some() || self.about)
                    && !self.contacts.is_empty()
                {
                    Touch::Blocked
                } else if let Some(action) = bar() {
                    if matches!(
                        action,
                        Action::Drawer
                            | Action::DrawerPanel
                            | Action::Power
                            | Action::Edit
                            | Action::MapPower(_)
                            | Action::OpenMap
                    ) {
                        if self.contacts.values().any(|t| matches!(t, Touch::Tools { .. })) {
                            Touch::Blocked
                        } else {
                            Touch::Tools { action, start: point, at: None }
                        }
                    } else {
                        match action {
                            Action::MovePanel => Touch::Panel(point - self.panel().center_top()),
                            Action::Slide(kind) => {
                                self.slide(kind, point.x);
                                Touch::Slide(kind)
                            }
                            _ => Touch::Bar(action),
                        }
                    }
                } else if let Some(d) = self.mini_draft {
                    let area = d.bounds(self.screen);
                    if area.contains(point) && !self.panel().contains(point) {
                        Touch::MoveMap(point - area.center())
                    } else {
                        Touch::Blocked
                    }
                } else if self.about
                    || self.tools_draft.is_some()
                    || (self.draft.is_some() && (self.panel().contains(point) || self.page == Page::Reset))
                {
                    Touch::Blocked
                } else if self.visible()
                    && let Some((i, b)) = self.hit(point)
                {
                    if self.draft.is_some() {
                        self.selected = i;
                        self.button = match i {
                            0 => Some(b.unwrap_or(6)),
                            1 => Some(b.unwrap_or(3)),
                            _ => b,
                        };
                        self.all = false;
                        if self.page != Page::Buttons || self.button.is_none() {
                            self.page = Page::Layout;
                        }

                        Touch::Drag { group: i, offset: point - self.centre(i), start: point, moved: false }
                    } else if i == KEYBOARD {
                        Touch::Keyboard
                    } else if matches!(i, 0 | 2 | 3)
                        && self.contacts.values().any(|v| matches!(v, Touch::Play(n, _) if *n == i))
                    {
                        Touch::Blocked
                    } else {
                        self.fingers.start(id, self.control(i, b, point));
                        Touch::Play(i, b)
                    }
                } else if self.draft.is_some() {
                    Touch::Blocked
                } else {
                    return false;
                };
            self.lobby_keyboard = false;
            self.contacts.insert(id, target);
            return true;
        }
        let Some(&target) = self.contacts.get(&id) else {
            return false;
        };
        if matches!(target, Touch::Floating { .. }) {
            // The same UI filters that saw the initial touch must see the rest of its lifetime.
            return false;
        }
        if let Touch::Tools { action, start, at } = target {
            let clicked = phase == Phase::Up && bar() == Some(action);
            // A drag moves only the tool tab. Do not activate the button the drag began on.
            let moved = at.is_some() || point.distance(start) >= 5.;
            let anchor = self.tool_anchor() + (point - start);
            if phase == Phase::Move {
                self.contacts.insert(id, Touch::Tools { action, start, at: moved.then_some(anchor) });
            } else {
                self.contacts.remove(&id);
                if phase == Phase::Up && moved {
                    self.dock(point, anchor);
                    self.expanded = false;
                    self.dirty = true;
                } else if clicked && action != Action::DrawerPanel {
                    self.action(action);
                }
            }
            return true;
        }
        if phase == Phase::Move {
            match target {
                Touch::MoveMap(offset) => self.move_map(point - offset),
                Touch::Panel(offset) => self.panel_top = Some(point - offset),
                Touch::Slide(kind) => self.slide(kind, point.x),
                Touch::Play(i, b) => {
                    self.fingers.update(id, self.control(i, b, point));
                    if i == 0 {
                        self.contacts
                            .insert(id, Touch::Play(i, self.dpad_direction((point - self.centre(i)) / self.scale(i))));
                    }
                }
                Touch::Drag { group: i, offset, start, moved } => {
                    if !moved && point.distance(start) < 4. {
                        return true;
                    }
                    self.contacts.insert(id, Touch::Drag { group: i, offset, start, moved: true });
                    if let Some(d) = &mut self.draft {
                        let at = point - offset;
                        let place = d.place_mut(i);
                        place.x = (at.x / self.screen.x).clamp(0., 1.);
                        place.y = (at.y / self.screen.y).clamp(0., 1.);
                    }
                }
                _ => {}
            }
        } else {
            let click = matches!(target, Touch::Bar(a) if phase == Phase::Up && Some(a) == bar());
            if let Touch::MoveMap(offset) = target
                && phase == Phase::Up
            {
                self.move_map(point - offset);
            }
            if let Touch::Slide(kind) = target
                && phase == Phase::Up
            {
                self.slide(kind, point.x);
            }
            self.contacts.remove(&id);
            self.fingers.end(id, phase == Phase::Cancel);
            if click && let Touch::Bar(a) = target {
                self.action(a);
            } else if matches!(target, Touch::Keyboard)
                && phase == Phase::Up
                && matches!(self.hit(point), Some((KEYBOARD, _)))
            {
                self.action(Action::Keyboard);
            }
        }
        true
    }

    pub fn poll(&mut self) -> Sample {
        let mut sample = Sample::default();
        self.fingers.poll(&mut sample);
        if !self.visible() || self.draft.is_some() {
            return Sample::default();
        }
        if !self.world {
            // Lobby menus read direction keys, not movement axes.
            let [x, y] = sample.sticks[0];
            if let Some(n) = direction(vec2(x, -y) * 24.) {
                sample.buttons |= 1 << self.settings.bindings[n as usize];
            }
            sample.sticks = [[0.; 2]; 2];
        }
        sample
    }
}

fn direction(v: Vec2) -> Option<u8> {
    if v.length() < 9. {
        None
    } else if v.x.abs() > v.y.abs() {
        Some(if v.x > 0. { 4 } else { 5 })
    } else {
        Some(if v.y < 0. { 6 } else { 7 })
    }
}
