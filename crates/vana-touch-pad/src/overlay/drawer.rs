use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct ToolsDraft {
    pub(super) opacity: u8,
    pub(super) all_maps: bool,
}

impl From<&Settings> for ToolsDraft {
    fn from(settings: &Settings) -> Self {
        Self { opacity: settings.tools_opacity, all_maps: settings.all_maps }
    }
}

/// The host owns mod configuration and loading. The drawer only reports explicit choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolRequest {
    NavigatorEnabled(bool),
    OpenNavigator,
}

impl Overlay {
    pub fn drawer_open(&self) -> bool {
        self.expanded || self.tools_draft.is_some()
    }

    pub fn navigator(&mut self, enabled: Option<bool>, ready: bool) {
        self.navigator = enabled;
        self.map_ready = ready;
    }

    pub fn take_tool_request(&mut self) -> Option<ToolRequest> {
        self.tool_request.take()
    }

    // Unit vector pointing into the display. The grips point in the opposite direction.
    pub(super) fn inward(&self) -> Vec2 {
        if self.settings.tools_x.is_some() {
            vec2(0., if self.settings.tools_y < 0.5 { 1. } else { -1. })
        } else {
            vec2(if self.settings.tools_right { -1. } else { 1. }, 0.)
        }
    }

    pub(super) fn tool_anchor(&self) -> Pos2 {
        let side = self.inward();
        if let Some(x) = self.settings.tools_x {
            pos2(
                (x * self.screen.x).clamp(36., self.screen.x - 36.),
                if side.y > 0. { 24. } else { self.screen.y - 24. },
            )
        } else {
            pos2(
                if side.x > 0. { 24. } else { self.screen.x - 24. },
                (self.settings.tools_y * self.screen.y).clamp(44., self.screen.y - 44.),
            )
        }
    }

    pub(super) fn dock(&mut self, point: Pos2, anchor: Pos2) {
        let dx = point.x.min(self.screen.x - point.x);
        let dy = point.y.min(self.screen.y - point.y);
        if dx <= dy {
            self.settings.tools_right = point.x >= self.screen.x / 2.;
            self.settings.tools_x = None;
            self.settings.tools_y = (anchor.y / self.screen.y).clamp(0., 1.);
        } else {
            self.settings.tools_x = Some((anchor.x / self.screen.x).clamp(0., 1.));
            self.settings.tools_y = if point.y < self.screen.y / 2. { 0. } else { 1. };
        }
    }

    pub(super) fn dragged_tool_anchor(&self) -> Option<Pos2> {
        self.contacts.values().find_map(|touch| match touch {
            Touch::Tools { at, .. } => *at,
            _ => None,
        })
    }

    pub(super) fn tools_panel(&self) -> Rect {
        let x = if self.tool_anchor().x < self.screen.x * 0.5 { 0.75 } else { 0.25 };
        Rect::from_center_size(pos2(self.screen.x * x, self.screen.y * 0.5), vec2(376., 224.))
    }

    pub(super) fn tools_bars(&self, bars: &mut Vec<Bar>) {
        let centre = self.tools_panel().center();
        for (x, y, w, action, label) in [
            (63., -49., 62., Action::AllMaps(false), "Off"),
            (135., -49., 62., Action::AllMaps(true), "On"),
            (9., 3., 190., Action::Slide(Slider::Opacity), "Opacity"),
            (-87., 71., 158., Action::Cancel, "Cancel"),
            (87., 71., 158., Action::Save, "Save"),
        ] {
            bars.push(Bar { area: Rect::from_center_size(centre + vec2(x, y), vec2(w, 38.)), action, label });
        }
    }

    pub(super) fn drawer_bars(&self, bars: &mut Vec<Bar>) {
        use Action::*;
        // Keep the whole touch target even when only half the grid is painted.
        let anchor = self.dragged_tool_anchor().unwrap_or_else(|| self.tool_anchor());
        let side = self.inward();
        let (depth, offset) = if self.drawer_open() { (48., 0.) } else { (40., 4.) };
        let size = if side.x == 0. { vec2(54., depth) } else { vec2(depth, 54.) };
        bars.push(Bar { area: Rect::from_center_size(anchor - side * offset, size), action: Drawer, label: "" });
        if !self.drawer_open() {
            return;
        }
        let size = vec2(332., 166.);
        let mut origin = if side.x == 0. {
            pos2(anchor.x - 112., if side.y > 0. { 54. } else { self.screen.y - 54. - size.y })
        } else {
            pos2(if side.x > 0. { 54. } else { self.screen.x - 54. - size.x }, anchor.y - 116.)
        }
        .clamp(pos2(6., 6.), (self.screen - size - Vec2::splat(6.)).to_pos2());
        // A top or bottom dock can straddle the middle. Keep the preview clear of the editor.
        if self.tools_draft.is_some() && side.x == 0. {
            let mid = self.screen.x * 0.5;
            origin.x = if anchor.x < mid { origin.x.min(mid - size.x) } else { origin.x.max(mid) };
        }
        let panel = Rect::from_min_size(origin, size);
        let button = |x, y, action, label| Bar {
            area: Rect::from_center_size(origin + vec2(x, y), vec2(94., 37.)),
            action,
            label,
        };
        bars.push(Bar {
            area: Rect::from_center_size(origin + vec2(228., 21.), vec2(39., 34.)),
            action: DrawerSettings,
            label: "Drawer settings",
        });
        bars.push(Bar {
            area: Rect::from_center_size(origin + vec2(288., 21.), vec2(70., 32.)),
            action: About,
            label: "About",
        });
        if self.world {
            bars.push(button(274., 95., Mini(MiniAction::Edit), "Edit"));
            bars.push(button(
                274.,
                137.,
                Mini(MiniAction::Power),
                if self.settings.mini_map.enabled { "Disable" } else { "Enable" },
            ));
        }
        if self.settings.enabled {
            bars.push(button(58., 95., Edit, "Edit"));
            bars.push(button(58., 137., Power, "Disable"));
        } else {
            bars.push(button(58., 116., Power, "Enable"));
        }
        if self.world
            && let Some(on) = self.navigator
        {
            if on && self.map_ready {
                bars.push(button(166., 95., OpenMap, "Open"));
            }
            bars.push(button(166., if on { 137. } else { 116. }, MapPower(!on), if on { "Disable" } else { "Enable" }));
        }
        // Buttons get first refusal. Empty space in the card must never press a stick underneath.
        bars.push(Bar { area: panel, action: DrawerPanel, label: "LoTekkie’s Tools" });
    }
}
