//! Mini Map settings share the Tools drawer and its save boundary, never controller bindings.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MiniSettings {
    pub enabled: bool,
    pub round: bool,
    pub size: u8,
    pub opacity: u8,
    pub zoom: u8,
    pub x: f32,
    pub y: f32,
    pub npcs: bool,
    pub mobs: bool,
    pub players: bool,
    pub party: bool,
    pub pins: bool,
}

impl Default for MiniSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            round: true,
            size: 138,
            opacity: 90,
            zoom: 100,
            x: 0.73,
            y: 0.21,
            npcs: true,
            mobs: true,
            players: true,
            party: true,
            pins: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Marker {
    Npc,
    Mob,
    Player,
    Party,
    Pin,
    Destination,
}

/// Map offsets are north-up pixels on the original 512-pixel map, relative to the player.
pub struct MiniFrame {
    pub texture: egui::TextureId,
    pub uv: Pos2,
    pub facing: f32,
    pub dots: Vec<(Vec2, Marker)>,
    pub route: Vec<Vec2>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum MiniAction {
    Edit,
    Power,
    Shape(bool),
    Filter(Marker),
    Save,
    Cancel,
}

impl MiniSettings {
    pub(super) fn normalize(&mut self) {
        self.size = self.size.clamp(84, 220);
        self.opacity = self.opacity.clamp(20, 100);
        self.zoom = self.zoom.clamp(50, 200);
        self.x = self.x.clamp(0., 1.);
        self.y = self.y.clamp(0., 1.);
    }
    pub fn shown(&self, m: Marker) -> bool {
        match m {
            Marker::Npc => self.npcs,
            Marker::Mob => self.mobs,
            Marker::Player => self.players,
            Marker::Party => self.party,
            Marker::Pin => self.pins,
            Marker::Destination => true,
        }
    }
    pub(super) fn bounds(self, screen: Vec2) -> Rect {
        let r = self.size as f32 / 2. + 6.;
        let centre = pos2(self.x * screen.x, self.y * screen.y).clamp(pos2(r, r), (screen - Vec2::splat(r)).to_pos2());
        Rect::from_center_size(centre, Vec2::splat(self.size as f32))
    }
}

impl Overlay {
    pub fn wants_mini_map(&self) -> bool {
        self.world
            && self.keyboard.is_none()
            && !self.about
            && self.draft.is_none()
            && (self.mini_draft.is_some() || self.settings.mini_map.enabled)
    }
    pub fn set_mini_frame(&mut self, frame: Option<MiniFrame>) {
        self.mini_frame = frame;
    }
    pub(super) fn mini_bars(&self, bars: &mut Vec<Bar>) {
        use MiniAction::*;
        let origin = self.panel().center();
        let mut add = |x, y: f32, w, action, label| {
            bars.push(Bar { area: Rect::from_center_size(origin + vec2(x, y - 200.), vec2(w, 34.)), action, label })
        };
        add(-44., 87., 119., Action::Mini(Shape(true)), "Round");
        add(96., 87., 138., Action::Mini(Shape(false)), "Square");
        add(9., 126., 190., Action::Slide(Slider::Size), "Size");
        add(9., 164., 190., Action::Slide(Slider::Opacity), "Opacity");
        add(9., 202., 190., Action::Slide(Slider::Zoom), "Zoom");
        for (i, (marker, name)) in [
            (Marker::Npc, "NPCs"),
            (Marker::Mob, "Mobs"),
            (Marker::Player, "Players"),
            (Marker::Party, "Party"),
            (Marker::Pin, "Pins"),
        ]
        .into_iter()
        .enumerate()
        {
            add(-136. + i as f32 * 68., 283., 64., Action::Mini(Filter(marker)), name);
        }
        add(-85., 351., 161., Action::Mini(Cancel), "Cancel");
        add(85., 351., 161., Action::Mini(Save), "Save");
    }

    pub(super) fn mini_action(&mut self, action: MiniAction) {
        use MiniAction::*;
        if action == Edit {
            self.panel_top = None;
            self.editor_collapsed = false;
            self.mini_draft = Some(self.settings.mini_map);
        } else if let Some(d) = &mut self.mini_draft {
            match action {
                Shape(round) => d.round = round,
                Filter(marker) => {
                    let field = match marker {
                        Marker::Npc => &mut d.npcs,
                        Marker::Mob => &mut d.mobs,
                        Marker::Player => &mut d.players,
                        Marker::Party => &mut d.party,
                        Marker::Pin => &mut d.pins,
                        Marker::Destination => return,
                    };
                    *field = !*field;
                }
                Save => {
                    self.settings.mini_map = *d;
                    self.dirty = true;
                    self.mini_draft = None;
                }
                Cancel => self.mini_draft = None,
                Edit | Power => {}
            }
        } else if action == Power {
            self.settings.mini_map.enabled = !self.settings.mini_map.enabled;
            self.dirty = true;
        }
    }
    pub(super) fn move_map(&mut self, centre: Pos2) {
        if let Some(d) = &mut self.mini_draft {
            let r = d.size as f32 / 2. + 6.;
            let p = centre.clamp(pos2(r, r), (self.screen - Vec2::splat(r)).to_pos2());
            d.x = p.x / self.screen.x;
            d.y = p.y / self.screen.y;
        }
    }
}
