use vana_touch_pad::{Overlay, Phase::*, Sample};

fn screen() -> Overlay {
    let mut pad = Overlay::default();
    pad.viewport([800, 400], true);
    pad
}

#[test]
fn all_maps_is_opt_in_and_survives_reload_and_a_gamepad_reset() {
    use vana_touch_pad::Settings;
    let old: Settings = serde_json::from_str(r#"{"tools_opacity":65,"hold":true}"#).unwrap();
    let mut pad = Overlay::new(old.clone());
    pad.viewport([800, 400], true);
    assert!(!pad.settings().all_maps);
    for save in [false, true] {
        tap(&mut pad, 20., 328.);
        tap(&mut pad, 282., 233.);
        tap(&mut pad, 733., 150.); // All Maps on
        assert!(!pad.settings().all_maps);
        tap(&mut pad, if save { 687. } else { 513. }, 271.);
        assert_eq!(pad.take_changed(), save);
        assert_eq!(pad.settings().all_maps, save);
    }
    assert_eq!(pad.settings().tools_opacity, 65);
    assert_eq!(pad.settings().mini_map, old.mini_map);
    assert!(pad.settings().hold);
    assert!(pad.take_tool_request().is_none());
    let path = std::env::temp_dir().join(format!("vana-tools-{}.json", std::process::id()));
    pad.settings().save(&path).unwrap();
    let mut pad = Overlay::new(Settings::load(&path));
    std::fs::remove_file(path).unwrap();
    pad.viewport([800, 400], true);
    assert!(pad.settings().all_maps);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 307.);
    tap(&mut pad, 535., 29.);
    tap(&mut pad, 485., 165.);
    tap(&mut pad, 518., 248.);
    assert!(pad.take_changed() && !pad.settings().hold && pad.settings().all_maps);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 282., 233.);
    tap(&mut pad, 663., 150.); // All Maps off
    tap(&mut pad, 687., 271.);
    assert!(pad.take_changed() && !pad.settings().all_maps);
}

#[test]
fn drawer_and_tab_preview_slider_motion_without_fading_the_settings() {
    use egui::{Color32, Context, Shape, TextureId};
    let ctx = Context::default();
    let preview = |pad: &Overlay, amount: f32| {
        let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| pad.paint(ui.ctx(), |_| Color32::WHITE));
        frame.textures_delta.clear();
        let opacity = |name| {
            frame.shapes.iter().find_map(|item| match &item.shape {
                Shape::Text(t) if t.galley.text() == name => Some(t.fallback_color.a()),
                _ => None,
            })
        };
        assert_eq!(opacity("Navigator"), Some((255. * amount).round() as u8));
        assert_eq!(opacity("Save"), Some(255));
        assert!(frame.shapes.iter().any(|item| matches!(&item.shape,
            Shape::Mesh(m) if m.texture_id != TextureId::default() && m.calc_bounds().right() < 48.
                && m.vertices.iter().all(|v| (v.color.a() as f32 - 255. * amount).abs() <= 1.)
        )));
    };
    let mut pad = screen();
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 282., 233.);
    assert!(pad.touch(1, Down, [609., 200.]));
    preview(&pad, 0.6);
    assert!(pad.touch(1, Move, [514., 200.]));
    preview(&pad, 0.2);
    assert!(pad.touch(1, Up, [514., 200.]));
    tap(&mut pad, 112., 307.); // The preview must not open the pad editor.
    preview(&pad, 0.2);
    assert!(!pad.take_changed());
}

#[test]
fn drawer_opacity_is_previewed_separately_and_saved_only_on_apply() {
    let mut pad = screen();
    let original = pad.settings().clone();
    for save in [false, true] {
        tap(&mut pad, 20., 328.);
        tap(&mut pad, 282., 233.);
        tap(&mut pad, 609., 200.);
        assert_eq!(pad.settings(), &original);
        assert!(!pad.take_changed());
        tap(&mut pad, if save { 687. } else { 513. }, 271.);
        assert_eq!(pad.take_changed(), save);
    }
    let json = serde_json::to_value(pad.settings()).unwrap();
    assert_eq!(json["tools_opacity"], 60);
    let restored = Overlay::new(serde_json::from_value(json).unwrap());
    assert_eq!(restored.settings(), pad.settings());
    assert_eq!(restored.settings().opacity, original.opacity);
    assert_eq!(restored.settings().mini_map, original.mini_map);
}

#[test]
fn classic_buttons_preview_save_and_cancel_keep_the_same_inputs() {
    let mut pad = screen();
    let original = pad.settings().clone();
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 112., 307.);
    tap(&mut pad, 272., 248.);
    tap(&mut pad, 518., 248.);
    assert!(pad.take_changed());
    let mut again = Overlay::new(serde_json::from_str(&serde_json::to_string(pad.settings()).unwrap()).unwrap());
    again.viewport([800, 400], true);
    assert_ne!(again.settings(), &original);
    assert_eq!(again.settings().bindings, original.bindings);
    tap(&mut again, 710., 250.);
    assert_eq!(again.poll().buttons, 1 << 3);
    tap(&mut again, 20., 328.);
    tap(&mut again, 112., 307.);
    tap(&mut again, 351., 248.);
    tap(&mut again, 409., 248.);
    assert_eq!(again.settings(), pad.settings());
    tap(&mut again, 20., 328.);
    tap(&mut again, 112., 307.);
    tap(&mut again, 351., 248.);
    tap(&mut again, 518., 248.);
    assert_eq!(again.settings(), &original);
}

#[test]
fn gamepad_header_toggles_without_losing_the_tab_or_intercepting_control_edits() {
    let mut pad = screen();
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 307.);
    tap(&mut pad, 400., 74.); // Buttons
    let ctx = egui::Context::default();
    let shown = |pad: &Overlay, label: &str| {
        let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| pad.paint(ui.ctx(), |_| egui::Color32::WHITE));
        frame.textures_delta.clear();
        frame.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == label))
    };
    assert!(shown(&pad, "Buttons"));
    pad.touch(2, Down, [555., 30.]);
    pad.touch(2, Cancel, [555., 30.]);
    assert!(shown(&pad, "Confirm"));
    tap(&mut pad, 555., 30.);
    assert!(shown(&pad, "Gamepad"));
    assert!(!shown(&pad, "Buttons") && !shown(&pad, "Save"));
    tap(&mut pad, 518., 248.); // Hidden Save must no longer be live.
    assert!(!pad.take_changed());
    tap(&mut pad, 555., 30.);
    assert!(shown(&pad, "Confirm"));
    tap(&mut pad, 555., 30.);
    // Move the stick under the former panel, then grab it there and move it again.
    for (start, end) in [([210., 310.], [400., 180.]), ([400., 180.], [368., 140.])] {
        assert!(pad.touch(1, Down, start));
        pad.touch(1, Move, end);
        pad.touch(1, Up, end);
    }
    assert_eq!(pad.poll().sticks, [[0.; 2]; 2]);
    tap(&mut pad, 555., 30.);
    tap(&mut pad, 518., 258.);
    assert!(pad.take_changed());
    let mut restored = Overlay::new(pad.settings().clone());
    restored.viewport([800, 400], true);
    assert!(restored.touch(1, Down, [400., 140.]));
    assert!(restored.poll().sticks[0][0] > 0.9);
}

#[test]
fn mini_map_can_move_through_the_hidden_sliders_and_reopen_from_the_bottom_edge() {
    let mut pad = screen();
    let before = pad.settings().mini_map;
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 328., 307.);
    tap(&mut pad, 290., 87.); // Square
    tap(&mut pad, 351., 40.); // Collapse
    assert!(pad.wants_mini_map());
    let drag = |pad: &mut Overlay, start, end| {
        assert!(pad.touch(2, Down, start));
        pad.touch(2, Move, end);
        pad.touch(2, Up, end);
    };
    drag(&mut pad, [584., 84.], [196., 164.]);
    drag(&mut pad, [196., 164.], [245., 230.]); // Former opacity slider
    drag(&mut pad, [39., 40.], [39., 395.]); // Grip on the same side, even after crossing the map
    assert_eq!(pad.settings().mini_map, before);
    assert!(!pad.take_changed());
    tap(&mut pad, 351., 376.);
    tap(&mut pad, 281., 365.); // Save stays within the viewport
    let map = pad.settings().mini_map;
    assert!(pad.take_changed());
    assert!(!map.round);
    assert_eq!(map.opacity, before.opacity);
    assert!((map.x * 800. - 245.).abs() < 0.01 && (map.y * 400. - 230.).abs() < 0.01);
    // On reopening, the panel is opposite the saved map. Cancel discards edits made while collapsed.
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 328., 307.);
    tap(&mut pad, 759., 40.);
    drag(&mut pad, [245., 230.], [500., 120.]);
    tap(&mut pad, 759., 40.);
    tap(&mut pad, 519., 351.);
    assert!(!pad.wants_mini_map() && !pad.take_changed());
    assert_eq!(pad.settings().mini_map, map);
}

#[test]
fn mini_map_header_moves_the_editor_independently_of_the_map() {
    use egui::{Color32, Context, Shape};
    let mut pad = screen();
    let mut expected = pad.settings().clone();
    let edit = |pad: &mut Overlay| {
        tap(pad, 20., 328.);
        tap(pad, 328., 307.);
    };
    let ctx = Context::default();
    let grip = |pad: &Overlay, x: f32, y: f32| {
        let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| pad.paint(ui.ctx(), |_| Color32::WHITE));
        frame.textures_delta.clear();
        let dots = frame
            .shapes
            .iter()
            .filter(|s| {
                matches!(&s.shape, Shape::Circle(c)
            if (c.center.x - x).abs() <= 6. && (c.center.y - y).abs() <= 6.)
            })
            .count();
        assert_eq!(dots, 6, "the Mini Map header needs the same six-dot grip as Gamepad");
    };
    edit(&mut pad);
    grip(&pad, 39., 40.);
    tap(&mut pad, 290., 87.); // Square, still a draft.
    assert!(pad.touch(1, Down, [39., 40.]));
    pad.touch(1, Move, [219., 50.]);
    grip(&pad, 219., 50.);
    pad.touch(1, Up, [219., 50.]);
    assert_eq!(pad.settings(), &expected);
    assert!(!pad.take_changed());
    // The panel's empty margin now covers part of the map. Don't drag the map through it.
    assert!(pad.touch(2, Down, [552., 85.]));
    pad.touch(2, Move, [656., 185.]);
    pad.touch(2, Up, [656., 185.]);
    tap(&mut pad, 290., 174.); // Left end of the relocated opacity slider.
    tap(&mut pad, 461., 361.); // Save.
    expected.mini_map.round = false;
    expected.mini_map.opacity = 20;
    assert!(pad.take_changed());
    assert_eq!(pad.settings(), &expected);

    edit(&mut pad);
    grip(&pad, 39., 40.);
    tap(&mut pad, 150., 87.); // Round.
    pad.touch(1, Down, [90., 40.]);
    pad.touch(1, Move, [796., 396.]);
    pad.touch(1, Up, [796., 396.]);
    grip(&pad, 461., 54.); // Clamped to the bottom right.
    tap(&mut pad, 533., 365.); // Cancel.
    assert!(!pad.wants_mini_map() && !pad.take_changed());
    assert_eq!(pad.settings(), &expected);
}

#[test]
fn mini_map_edits_survive_reload_and_do_not_toggle_other_tools() {
    let mut pad = screen();
    pad.navigator(Some(false), false);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 328., 349.);
    assert!(pad.take_changed() && !pad.drawer_open());
    let map = pad.settings().mini_map;
    assert!(800. * map.x + map.size as f32 / 2. + 4. < 672., "leave default shoulder buttons clear");
    assert!(pad.settings().enabled && pad.wants_mini_map());
    assert_eq!(pad.take_tool_request(), None);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 328., 307.);
    tap(&mut pad, 290., 87.); // square
    tap(&mut pad, 292., 126.); // size
    tap(&mut pad, 110., 164.); // opacity
    tap(&mut pad, 292., 202.); // zoom
    tap(&mut pad, 68., 283.); // NPCs
    assert!(pad.touch(1, Down, [584., 84.]));
    pad.touch(1, Move, [530., 225.]);
    pad.touch(1, Up, [530., 225.]);
    tap(&mut pad, 281., 351.);
    assert!(pad.take_changed());
    let m = pad.settings().mini_map;
    assert!(!m.round && !m.npcs && m.players && m.mobs && m.party && m.pins);
    assert!(m.size > 185 && m.opacity < 35 && m.zoom > 150);
    assert!((m.x - 0.6625).abs() < 0.01 && m.y > 0.5);
    let mut next = Overlay::new(serde_json::from_str(&serde_json::to_string(pad.settings()).unwrap()).unwrap());
    next.viewport([800, 400], true);
    assert_eq!(next.settings().mini_map, m);
    tap(&mut next, 20., 328.);
    tap(&mut next, 328., 307.);
    tap(&mut next, 153., 87.);
    tap(&mut next, 95., 351.);
    assert_eq!(next.settings().mini_map, m);
    assert!(!next.take_changed());
    tap(&mut next, 20., 328.);
    tap(&mut next, 328., 349.);
    assert!(!next.wants_mini_map() && next.settings().enabled);
}

#[test]
fn mini_map_power_is_only_in_the_drawer() {
    use egui::{Color32, Context, Shape};
    let mut pad = screen();
    let ctx = Context::default();
    for enabled in [true, false] {
        tap(&mut pad, 20., 328.);
        tap(&mut pad, 328., 349.); // Toggle in the drawer.
        assert!(pad.take_changed());
        assert_eq!(pad.wants_mini_map(), enabled);
        tap(&mut pad, 20., 328.);
        tap(&mut pad, 328., 307.); // Edit
        let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| pad.paint(ui.ctx(), |_| Color32::WHITE));
        frame.textures_delta.clear();
        let has_label =
            |label: &str| frame.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == label));
        assert!(has_label("Mini Map"));
        assert!(!has_label("Enable") && !has_label("Disable"));
        // The former power button is now part of the draggable title.
        assert!(pad.touch(1, Down, [315., 40.]));
        pad.touch(1, Move, [495., 40.]);
        pad.touch(1, Up, [495., 40.]);
        tap(&mut pad, 461., 351.); // Save at the new position.
        assert!(pad.take_changed());
        assert_eq!(pad.settings().mini_map.enabled, enabled);
        assert_eq!(pad.wants_mini_map(), enabled);
    }
}

#[test]
fn old_settings_and_pad_reset_keep_map_independent() {
    let mut old = serde_json::to_value(vana_touch_pad::Settings::default()).unwrap();
    old.as_object_mut().unwrap().remove("mini_map");
    old.as_object_mut().unwrap().remove("classic");
    old["opacity"] = 57.into();
    let mut pad = Overlay::new(serde_json::from_value(old).unwrap());
    pad.viewport([800, 400], true);
    assert!(!pad.wants_mini_map() && !pad.settings().classic);
    assert_eq!(pad.settings().opacity, 57);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 328., 349.); // Enable from the drawer.
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 328., 307.);
    for x in [130., 196., 262., 338.] {
        tap(&mut pad, x, 283.);
    }
    tap(&mut pad, 281., 351.);
    let m = pad.settings().mini_map;
    assert!(m.npcs && m.enabled && !m.mobs && !m.players && !m.party && !m.pins);
    assert!(m.shown(vana_touch_pad::Marker::Destination));
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 112., 307.);
    tap(&mut pad, 535., 29.);
    tap(&mut pad, 485., 165.);
    tap(&mut pad, 518., 248.);
    assert_eq!(pad.settings().mini_map, m);
    assert_eq!(pad.settings().opacity, 75);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 342., 233.);
    assert!(!pad.wants_mini_map());
    tap(&mut pad, 710., 250.);
    assert_eq!(pad.poll().buttons, 0);
    tap(&mut pad, 400., 299.);
    assert!(pad.wants_mini_map());
    pad.viewport([800, 400], false);
    assert!(!pad.wants_mini_map());
    pad.viewport([800, 400], true);
    assert!(pad.wants_mini_map());
}

#[test]
fn mini_map_player_keeps_the_blue_dot_and_fades_along_the_heading() {
    use egui::{Color32, Context, Pos2, Shape, TextureId, Vec2, pos2};
    use vana_touch_pad::{MiniFrame, Settings};
    let ctx = Context::default();
    let center = pos2(400., 200.);
    for (angle, round, size) in [(0., true, 84), (std::f32::consts::FRAC_PI_2, false, 138)] {
        let mut settings = Settings::default();
        let map = &mut settings.mini_map;
        (map.enabled, map.round, map.size, map.x, map.y, map.opacity) = (true, round, size, 0.5, 0.5, 100);
        let mut pad = Overlay::new(settings);
        pad.viewport([800, 400], true);
        pad.set_mini_frame(Some(MiniFrame {
            texture: TextureId::User(12),
            uv: Pos2::ZERO,
            facing: angle,
            dots: vec![],
            route: vec![],
        }));
        let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| pad.paint(ui.ctx(), |_| Color32::WHITE));
        frame.textures_delta.clear();
        let dot = Color32::from_rgb(55, 146, 255);
        let mesh = frame
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Mesh(m) if m.vertices.iter().any(|v| v.pos == center && v.color == dot) => Some(m),
                _ => None,
            })
            .expect("same blue dot as Navigator");
        assert!(mesh.is_valid());
        assert!(mesh.vertices.iter().any(|v| v.color == Color32::from_rgb(233, 242, 255)));
        let ahead = Vec2::angled(angle);
        let mut beam = vec![];
        for v in &mesh.vertices {
            let delta = v.pos - center;
            assert!(delta.length() <= size as f32 / 2., "outside Mini Map");
            if delta.length() > 19. && delta.dot(ahead.rot90()).abs() < 0.01 {
                assert!(delta.dot(ahead) > 0., "behind the player");
                beam.push((delta.length(), v.color.a()));
            }
        }
        beam.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(beam.len() >= 2 && beam[0].1 > 0 && beam.last().unwrap().1 == 0, "fade to transparent");
    }
}

#[test]
fn dismissing_tools_releases_inputs_and_keeps_saved_choices() {
    let mut pad = screen();
    let original = pad.settings().clone();
    assert!(pad.touch(1, Down, [710., 250.]));
    assert_ne!(pad.poll().buttons, 0);
    pad.dismiss();
    assert_eq!(pad.poll().buttons, 0);
    pad.navigator(Some(true), true);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 210., 307.);
    pad.dismiss();
    assert_eq!(pad.take_tool_request(), None);
    tap(&mut pad, 20., 328.);
    assert!(pad.drawer_open());
    pad.dismiss();
    assert!(!pad.drawer_open());
    assert_eq!(pad.settings(), &original);
    assert!(!pad.take_changed());
}

#[test]
fn shared_drawer_keeps_switches_independent_and_opens_only_a_live_map() {
    use vana_touch_pad::ToolRequest::*;
    let mut pad = screen();
    pad.navigator(Some(false), false);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 210., 328.);
    assert_eq!(pad.take_tool_request(), Some(NavigatorEnabled(true)));
    assert!(pad.settings().enabled && !pad.take_changed());
    pad.navigator(Some(true), false);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 210., 307.);
    assert!(pad.drawer_open());
    assert_eq!(pad.take_tool_request(), None);
    let sample = pad.poll();
    assert_eq!(sample.buttons, 0);
    assert_eq!(sample.sticks, [[0.; 2]; 2]);
    tap(&mut pad, 20., 328.);
    pad.navigator(Some(true), true);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 349.);
    assert!(!pad.settings().enabled);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 210., 307.);
    assert_eq!(pad.take_tool_request(), Some(OpenNavigator));
    assert_eq!(pad.take_tool_request(), None);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 210., 349.);
    assert_eq!(pad.take_tool_request(), Some(NavigatorEnabled(false)));
    assert!(!pad.settings().enabled);
    pad.viewport([800, 400], false);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 210., 307.);
    assert_eq!(pad.take_tool_request(), None);
}

#[test]
fn top_and_bottom_docks_survive_reload_and_keep_controls_in_place() {
    let mut pad = screen();
    let mut start = [19., 328.];
    for (to, edit) in [([400., 2.], [343., 149.]), ([400., 398.], [343., 275.])] {
        assert!(pad.touch(1, Down, start));
        pad.touch(1, Move, to);
        pad.touch(1, Up, to);
        assert!(pad.take_changed());
        pad = Overlay::new(serde_json::from_str(&serde_json::to_string(pad.settings()).unwrap()).unwrap());
        pad.viewport([800, 400], true);
        assert!(!pad.touch(7, Down, start));
        tap(&mut pad, 710., 250.);
        assert_eq!(pad.poll().buttons, 1 << 3);
        tap(&mut pad, to[0], to[1]);
        tap(&mut pad, edit[0], edit[1]);
        tap(&mut pad, 710., 250.);
        assert_eq!(pad.poll().buttons, 0);
        tap(&mut pad, 409., 248.);
        start = to;
    }
}

// Inspect the actual egui shapes sent to the GPU, including the dock and both tool icons.
#[test]
fn dock_is_flush_and_distinct_from_the_controller_in_the_neon_header() {
    use egui::{Color32, Context, Shape, TextureId};
    let ctx = Context::default();
    let render = |pad: &Overlay| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 400.))),
            ..Default::default()
        };
        let mut frame = ctx.run_ui(input, |ui| {
            pad.paint(ui.ctx(), |name| match name {
                "accent" => Color32::from_rgb(54, 226, 255),
                "accent2" => Color32::from_rgb(179, 77, 255),
                _ => Color32::WHITE,
            });
        });
        frame.textures_delta.clear();
        frame.shapes
    };
    let mut pad = screen();
    // The viewport cuts the grid between the squares. Dragging or opening restores all four.
    let visible_grid = |pad: &Overlay| {
        let shapes = render(pad);
        let (bounds, clip) = shapes
            .iter()
            .find_map(|item| match &item.shape {
                Shape::Mesh(m) if m.texture_id != TextureId::default() => Some((m.calc_bounds(), item.clip_rect)),
                _ => None,
            })
            .unwrap();
        let visible = bounds.intersect(clip);
        visible.size() / bounds.size()
    };
    let mut from = [6., 328.];
    for to in [[400., 2.], [400., 398.], [798., 200.], [2., 328.]] {
        assert!(pad.touch(14, Down, from));
        pad.touch(14, Move, [400., 200.]);
        assert_eq!(visible_grid(&pad), egui::vec2(1., 1.));
        pad.touch(14, Up, to);
        let expected = if to[0] == 400. { egui::vec2(1., 0.5) } else { egui::vec2(0.5, 1.) };
        assert_eq!(visible_grid(&pad), expected, "two squares at {to:?}");
        // Both ends of the neon gradient must be visible even when the tab is half tucked.
        let cyan = Color32::from_rgb(54, 226, 255);
        let violet = Color32::from_rgb(179, 77, 255);
        assert!(
            render(&pad).iter().any(|item| {
                let Shape::Mesh(m) = &item.shape else { return false };
                let visible = |color| m.vertices.iter().any(|v| v.color == color && item.clip_rect.contains(v.pos));
                let bounds = m.calc_bounds().intersect(item.clip_rect);
                bounds.contains(egui::pos2(to[0], to[1])) && visible(cyan) && visible(violet)
            }),
            "missing neon rim at {to:?}"
        );
        tap(&mut pad, to[0], to[1]);
        assert!(pad.drawer_open());
        assert_eq!(visible_grid(&pad), egui::vec2(1., 1.));
        tap(&mut pad, to[0], to[1]);
        from = to;
    }
    let mut pad = screen();
    let mut dock = None;
    for right in [false, true] {
        let shapes = render(&pad);
        let icon = shapes
            .iter()
            .find_map(|item| match &item.shape {
                Shape::Mesh(m) if m.texture_id != TextureId::default() => Some(m),
                _ => None,
            })
            .expect("use a drawer texture");
        assert_eq!(*dock.get_or_insert(icon.texture_id), icon.texture_id);
        assert!(icon.vertices.iter().all(|p| if right { p.pos.x > 770. } else { p.pos.x < 30. }));
        let edge = if right { 796. } else { 4. };
        assert!(pad.touch(13, Down, [edge, 328.]));
        pad.touch(13, Move, [796., 328.]);
        pad.touch(13, Up, [796., 328.]);
    }
    let open = render(&pad);
    let pictures: std::collections::HashSet<_> = open
        .iter()
        .filter_map(|item| match &item.shape {
            Shape::Mesh(m) if m.texture_id != TextureId::default() => Some(m.texture_id),
            _ => None,
        })
        .collect();
    assert_eq!(pictures.len(), 4, "drawer tab, settings, controller and map must have different icons");
    assert!(open.iter().any(|item| matches!(&item.shape,Shape::Text(t) if t.galley.text()=="Navigator")));
    assert!(open.iter().any(|item| matches!(&item.shape,Shape::Text(t) if t.galley.text()=="Mini Map")));
    // The third tool adds 108 units to the drawer on the right edge.
    tap(&mut pad, 472., 307.);
    let shapes = render(&pad);
    assert!(shapes.iter().any(|item|matches!(&item.shape,Shape::Mesh(m) if m.texture_id!=TextureId::default() && Some(m.texture_id)!=dock && m.calc_bounds().center().y<50.)));
    for color in [Color32::from_rgb(54, 226, 255), Color32::from_rgb(179, 77, 255)] {
        assert!(shapes.iter().any(
            |item| matches!(&item.shape,Shape::Mesh(m) if m.vertices.iter().any(|p|p.color==color && p.pos.y<16.))
        ));
    }
}

#[test]
fn one_tap_clears_only_the_chat_draft_and_keeps_the_keyboard_open() {
    use vana_touch_pad::Request;
    let mut pad = screen();
    pad.keyboard(Some([200., 180., 400., 150.]), false);
    assert!(!pad.touch(1, Down, [447., 157.])); // A search field must not offer Clear.
    pad.keyboard(Some([200., 180., 400., 150.]), true);
    assert!(pad.touch(1, Down, [447., 157.]));
    pad.touch(1, Cancel, [447., 157.]);
    assert_eq!(pad.request(), None);
    tap(&mut pad, 447., 157.);
    assert_eq!(pad.request(), Some(Request::Clear));
    assert_eq!(pad.request(), None);
    assert_eq!(pad.poll().buttons, 0);
    tap(&mut pad, 523., 157.);
    assert_eq!(pad.request(), Some(Request::Speak));
    tap(&mut pad, 580., 157.);
    assert_eq!(pad.request(), Some(Request::Keyboard));
}

#[test]
fn floating_panel_moves_without_moving_controls_or_losing_the_draft() {
    let mut pad = screen();
    tap(&mut pad, 24., 328.);
    tap(&mut pad, 96., 307.);
    tap(&mut pad, 512., 62.);
    tap(&mut pad, 485., 132.); // Hold
    pad.touch(1, Down, [330., 25.]);
    pad.touch(1, Move, [200., 125.]);
    pad.touch(1, Up, [200., 125.]);
    tap(&mut pad, 388., 348.); // Save on the relocated panel.
    let mut expected = vana_touch_pad::Settings::default();
    expected.hold = true;
    assert_eq!(pad.settings(), &expected);
}

#[test]
fn drawer_edit_is_above_disable_and_enable_stays_available() {
    let mut pad = screen();
    tap(&mut pad, 22., 328.);
    tap(&mut pad, 92., 349.);
    assert!(!pad.settings().enabled);
    tap(&mut pad, 22., 328.);
    tap(&mut pad, 92., 328.);
    assert!(pad.settings().enabled);
    tap(&mut pad, 22., 328.);
    tap(&mut pad, 92., 307.);
    assert!(pad.touch(1, Down, [400., 200.])); // Editor owns the surface.
    assert_eq!(pad.poll().buttons, 0);
}

#[test]
fn slider_edits_survive_reopening_and_keep_cross_independent() {
    let mut pad = screen();
    tap(&mut pad, 24., 328.);
    tap(&mut pad, 96., 307.);
    tap(&mut pad, 710., 250.);
    pad.touch(1, Down, [390., 141.]);
    pad.touch(1, Move, [490., 141.]);
    pad.touch(1, Up, [490., 141.]);
    tap(&mut pad, 375., 179.); // Lower Cross opacity.
    tap(&mut pad, 310., 101.); // All controls.
    tap(&mut pad, 410., 179.);
    tap(&mut pad, 519., 247.);
    assert!(pad.take_changed());
    assert_eq!(pad.settings().opacity, 60);
    let json = serde_json::to_string(pad.settings()).unwrap();
    let mut again = Overlay::new(serde_json::from_str(&json).unwrap());
    again.viewport([800, 400], true);
    tap(&mut again, 710., 282.);
    assert_eq!(again.poll().buttons, 1 << 3);
    assert!(!again.touch(3, Down, [710., 134.]));
    let saved = serde_json::to_value(again.settings()).unwrap();
    assert_eq!(saved["adjust"][3]["opacity"], -29);
    assert_eq!(saved["adjust"][2]["opacity"], 0);
}

#[test]
fn default_layout_drives_both_sticks_and_a_short_cross_tap() {
    let mut pad = screen();
    assert!(!pad.touch(5, Down, [400., 200.]));
    assert!(pad.touch(1, Down, [210., 310.]));
    assert!(pad.touch(2, Down, [590., 310.]));
    pad.touch(1, Move, [226., 310.]);
    pad.touch(2, Move, [590., 260.]);
    pad.touch(3, Down, [710., 250.]);
    pad.touch(3, Up, [710., 250.]);
    let s: Sample = pad.poll();
    assert_eq!(s.buttons, 1 << 3);
    assert!((s.sticks[0][0] - 0.5).abs() < 0.001);
    assert_eq!(s.sticks[1], [0., 1.]);
    pad.touch(2, Cancel, [0.; 2]);
    let next = pad.poll();
    assert_eq!(next.buttons, 0);
    assert_eq!(next.sticks, [s.sticks[0], [0., 0.]]);
    pad.release();
    assert_eq!(pad.poll().sticks, [[0.; 2]; 2]);
}

#[test]
fn editor_saves_button_binding_position_scale_opacity_and_trigger_mode() {
    let mut pad = screen();
    let mut tap = |x, y| {
        assert!(pad.touch(9, Down, [x, y]));
        pad.touch(9, Up, [x, y]);
    };
    tap(20., 328.); // Side tab
    tap(96., 307.); // Edit
    tap(710., 250.); // Cross
    tap(400., 62.); // Buttons
    tap(358., 130.); // Choose Cancel
    tap(288., 62.); // Layout
    tap(410., 141.); // Larger
    tap(310., 101.); // All controls
    tap(380., 179.); // Less opaque
    tap(512., 62.); // Macros
    tap(485., 132.); // Hold
    pad.touch(1, Down, [710., 208.]);
    pad.touch(1, Move, [650., 220.]);
    pad.touch(1, Up, [650., 220.]);
    assert_eq!(pad.poll().buttons, 0);
    pad.touch(1, Down, [518., 248.]); // Save
    pad.touch(1, Up, [518., 248.]);
    let saved = pad.settings().clone();
    assert!(saved.hold);
    assert_eq!(saved.bindings[3], 0);
    assert!(saved.opacity < 75);
    let encoded = serde_json::to_string(&saved).unwrap();
    let mut again = Overlay::new(serde_json::from_str(&encoded).unwrap());
    again.viewport([800, 400], true);
    assert!(again.touch(1, Down, [650., 266.]));
    assert_eq!(again.poll().buttons, 1 << saved.bindings[3]);
}

fn tap(pad: &mut Overlay, x: f32, y: f32) {
    assert!(pad.touch(10, Down, [x, y]));
    assert!(pad.touch(10, Up, [x, y]));
}

fn edit_pad(pad: &mut Overlay) {
    tap(pad, 20., 328.);
    tap(pad, 96., 307.);
}

fn float_stick(pad: &mut Overlay, x: f32) {
    edit_pad(pad);
    tap(pad, x, 310.);
    tap(pad, 515., 219.); // Floating
    tap(pad, 528., 258.); // Save
}

#[test]
fn floating_sticks_share_the_field_with_clicks_menus_and_buttons() {
    use vana_touch_pad::FieldTouch::*;
    let mut pad = screen();
    let left = [225., 169.];
    let right = [535., 166.];
    assert_eq!(pad.field_touch(1, Down, left, true), Pointer);
    float_stick(&mut pad, 210.);
    assert_eq!(pad.field_touch(2, Down, right, true), Pointer);
    float_stick(&mut pad, 590.);
    // A menu touch never becomes a stick, even if the finger moves out of the menu.
    assert_eq!(pad.field_touch(3, Down, left, false), Pointer);
    assert_eq!(pad.field_touch(3, Move, right, true), Pointer);
    assert_eq!(pad.field_touch(3, Up, right, true), Pointer);
    assert_eq!(pad.field_touch(1, Down, left, true), Captured);
    assert_eq!(pad.field_touch(1, Up, [227., 168.], true), Tap);
    assert_eq!(pad.field_touch(1, Down, left, true), Captured);
    assert_eq!(pad.field_touch(2, Down, right, true), Captured);
    assert_eq!(pad.poll().sticks, [[0.; 2]; 2]);
    assert!(!pad.touch(1, Move, [241., 169.])); // Continue through the UI input filters.
    assert_eq!(pad.field_touch(1, Move, [241., 169.], true), Captured);
    assert_eq!(pad.field_touch(2, Move, [535., 134.], true), Captured);
    assert!(painted(&pad).iter().any(|s| matches!(s, egui::Shape::Circle(c)
        if c.center == egui::pos2(225.,169.) && c.radius >= 50.)));
    tap(&mut pad, 710., 250.);
    let sample = pad.poll();
    assert_eq!(sample.sticks, [[0.5, 0.], [0., 1.]]);
    assert_eq!(sample.buttons, 1 << 3);
    // Crossing back to the origin cannot turn a drag into a target selection.
    assert_eq!(pad.field_touch(1, Up, left, true), Captured);
    assert_eq!(pad.poll().sticks, [[0., 0.], [0., 1.]]);
    pad.cancel_floating(); // A full-screen map opened with the camera still held.
    assert_eq!(pad.poll().sticks, [[0.; 2]; 2]);
    assert!(pad.touch(2, Up, right)); // Do not click through into the new menu.
    assert_eq!(pad.field_touch(1, Down, left, true), Captured);
    assert_eq!(pad.field_touch(1, Cancel, left, true), Captured);
    assert_eq!(pad.poll().sticks, [[0.; 2]; 2]);
}

#[test]
fn two_thumbs_on_the_free_side_of_a_menu_use_both_floating_sticks() {
    use vana_touch_pad::FieldTouch::*;
    let mut pad = screen();
    float_stick(&mut pad, 210.);
    float_stick(&mut pad, 590.);
    for (x, side) in [(225., 0), (565., 1)] {
        let second = if side == 0 { 385. } else { 415. };
        assert_eq!(pad.field_touch(9, Down, [x, 169.], true), Captured);
        assert_eq!(pad.field_touch(9, Move, [x, 125.], true), Captured);
        assert_eq!(pad.field_touch(7, Down, [second, 169.], false), Pointer);
        assert_eq!(pad.field_touch(7, Up, [second, 169.], false), Pointer);
        assert_eq!(pad.field_touch(7, Down, [second, 169.], true), Captured);
        assert_eq!(pad.field_touch(7, Move, [second + 50., 169.], false), Captured);
        let sample = pad.poll();
        assert_eq!(sample.sticks[side], [0., 1.]);
        assert_eq!(sample.sticks[1 - side], [1., 0.]);
        assert_eq!(pad.field_touch(9, Up, [x, 125.], false), Captured);
        assert_eq!(pad.poll().sticks[1 - side], [1., 0.]);
        assert_eq!(pad.field_touch(7, Cancel, [second, 169.], true), Captured);
        assert_eq!(pad.poll().sticks, [[0.; 2]; 2]);
    }
}

#[test]
fn menu_and_stick_keep_their_own_fingers_when_they_cross() {
    use vana_touch_pad::FieldTouch::*;
    let mut pad = screen();
    float_stick(&mut pad, 210.);
    float_stick(&mut pad, 590.);
    let left = [225., 169.];
    let right = [535., 166.];
    let menu = [345., 169.];

    // The first finger is dragging a menu row. Another finger can use the
    // camera and cross onto the row while the first finger leaves it.
    assert_eq!(pad.field_touch(1, Down, menu, false), Pointer);
    assert_eq!(pad.field_touch(2, Down, right, true), Captured);
    assert_eq!(pad.field_touch(1, Move, left, true), Pointer);
    assert_eq!(pad.field_touch(2, Move, menu, false), Captured);
    let sample = pad.poll();
    assert_eq!(sample.sticks[0], [0.; 2]);
    assert!(sample.sticks[1][0] < -0.9);
    assert_eq!(pad.field_touch(1, Up, left, true), Pointer);
    assert_eq!(pad.poll().sticks, sample.sticks);
    assert_eq!(pad.field_touch(2, Up, menu, false), Captured);
    assert_eq!(pad.poll().sticks, [[0.; 2]; 2]);

    // Reverse the order and reuse the Android finger IDs. Tapping a menu
    // over a held movement stick must not reset it or generate a target tap.
    assert_eq!(pad.field_touch(1, Down, left, true), Captured);
    assert_eq!(pad.field_touch(1, Move, menu, false), Captured);
    assert_eq!(pad.field_touch(2, Down, menu, false), Pointer);
    assert_eq!(pad.field_touch(2, Up, menu, false), Pointer);
    assert!(pad.poll().sticks[0][0] > 0.9);
    assert_eq!(pad.field_touch(1, Cancel, menu, false), Captured);
    assert_eq!(pad.poll().sticks, [[0.; 2]; 2]);
}

#[test]
fn floating_rejects_the_map_drawer_keyboard_login_and_disabled_sticks() {
    use vana_touch_pad::FieldTouch::*;
    let mut settings = vana_touch_pad::Settings::default();
    settings.mini_map.enabled = true;
    let mut pad = Overlay::new(settings);
    pad.viewport([800, 400], true);
    float_stick(&mut pad, 590.);
    let p = [535., 196.];
    assert_eq!(pad.field_touch(1, Down, [584., 84.], true), Pointer);
    tap(&mut pad, 20., 328.);
    assert_eq!(pad.field_touch(1, Down, p, true), Pointer);
    tap(&mut pad, 20., 328.);
    pad.keyboard(Some([0., 200., 600., 150.]), true);
    assert_eq!(pad.field_touch(1, Down, p, true), Pointer);
    pad.keyboard(None, false);
    pad.viewport([800, 400], false);
    assert_eq!(pad.field_touch(1, Down, p, true), Pointer);
    pad.viewport([800, 400], true);
    assert_eq!(pad.field_touch(1, Down, p, true), Captured);
    pad.release();
    edit_pad(&mut pad);
    tap(&mut pad, 590., 310.);
    tap(&mut pad, 523., 111.);
    tap(&mut pad, 528., 258.);
    assert_eq!(pad.field_touch(1, Down, p, true), Pointer);
}

#[test]
fn floating_is_per_stick_and_never_leaves_a_fixed_target_on_a_menu() {
    let mut pad = screen();
    float_stick(&mut pad, 210.);
    let mut pad = Overlay::new(serde_json::from_slice(&serde_json::to_vec(pad.settings()).unwrap()).unwrap());
    for world in [true, false] {
        pad.viewport([800, 400], world);
        assert!(!pad.touch(1, Down, [210., 310.]));
        assert!(
            !painted(&pad).iter().any(|s| matches!(s, egui::Shape::Circle(c) if c.center == egui::pos2(210.,310.)))
        );
        assert!(pad.touch(2, Down, [590., 310.]));
        pad.touch(2, Up, [590., 310.]);
    }
    edit_pad(&mut pad);
    tap(&mut pad, 210., 310.); // Still selectable at the saved position
    tap(&mut pad, 415., 219.); // Fixed
    tap(&mut pad, 528., 258.);
    assert!(pad.touch(1, Down, [210., 310.]));
}

fn painted(pad: &Overlay) -> Vec<egui::Shape> {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 400.))),
        ..Default::default()
    };
    let mut frame = egui::Context::default().run_ui(input, |ui| pad.paint(ui.ctx(), |_| egui::Color32::WHITE));
    frame.textures_delta.clear();
    frame.shapes.into_iter().map(|s| s.shape).collect()
}

#[test]
fn disabling_cross_tints_it_only_in_edit_and_preserves_the_binding_on_reenable() {
    for classic in [false, true] {
        let mut settings = vana_touch_pad::Settings::default();
        settings.classic = classic;
        settings.bindings[3] = 0;
        let mut pad = Overlay::new(settings);
        pad.viewport([800, 400], true);
        edit_pad(&mut pad);
        tap(&mut pad, 710., 250.);
        tap(&mut pad, 523., 111.); // Disable
        let cross = egui::pos2(710., 250.);
        assert!(painted(&pad).iter().any(|s| matches!(s, egui::Shape::Circle(c)
            if c.center == cross && c.stroke.color.r() > 220 && c.stroke.color.g() < 150
                && c.fill.r() > c.fill.g() && (20..130).contains(&c.fill.a()))));
        tap(&mut pad, 528., 258.); // Save
        assert!(pad.settings().enabled);
        let saved = serde_json::to_vec(pad.settings()).unwrap();
        let mut again = Overlay::new(serde_json::from_slice(&saved).unwrap());
        for world in [false, true] {
            again.viewport([800, 400], world);
            assert!(!again.touch(2, Down, [710., 250.]));
            assert!(!painted(&again).iter().any(|s| matches!(s, egui::Shape::Circle(c) if c.center == cross)));
            tap(&mut again, 752., 208.); // Circle, same action
            assert_eq!(again.poll().buttons, 1);
        }
        edit_pad(&mut again);
        tap(&mut again, 710., 250.);
        tap(&mut again, 523., 111.); // Enable
        tap(&mut again, 528., 258.);
        tap(&mut again, 710., 250.);
        assert_eq!(again.poll().buttons, 1);
    }
}

#[test]
fn hidden_directions_ignore_slides_and_other_disabled_controls_pass_through() {
    let mut pad = screen();
    edit_pad(&mut pad);
    let hide = [[90., 170.], [90., 51.], [400., 295.], [210., 310.]];
    for [x, y] in hide {
        tap(&mut pad, x, y);
        tap(&mut pad, 523., 111.);
    }
    tap(&mut pad, 528., 258.);
    for point in hide {
        assert!(!pad.touch(1, Down, point), "{point:?}");
    }
    assert!(pad.touch(1, Down, [130., 208.]));
    assert_eq!(pad.poll().buttons, 1 << 4);
    pad.touch(1, Move, [90., 170.]);
    assert_eq!(pad.poll().buttons, 0);
    pad.touch(1, Move, [90., 250.]);
    assert_eq!(pad.poll().buttons, 1 << 7);
    pad.touch(1, Up, [90., 250.]);
    edit_pad(&mut pad);
    tap(&mut pad, 90., 51.);
    tap(&mut pad, 523., 111.);
    tap(&mut pad, 443., 258.); // Cancel
    assert!(!pad.touch(1, Down, [90., 51.]));
}

#[test]
fn every_control_can_be_hidden_and_the_drawer_can_still_reset_the_pad() {
    let mut old = serde_json::to_value(vana_touch_pad::Settings::default()).unwrap();
    old.as_object_mut().unwrap().remove("disabled");
    old.as_object_mut().unwrap().remove("floating");
    let mut pad = Overlay::new(serde_json::from_value(old).unwrap());
    pad.viewport([800, 400], true);
    assert_eq!(*pad.settings(), Default::default());
    float_stick(&mut pad, 210.);
    edit_pad(&mut pad);
    let controls = [
        [752., 208.],
        [668., 208.],
        [710., 166.],
        [710., 250.],
        [124., 208.],
        [56., 208.],
        [90., 174.],
        [90., 242.],
        [90., 103.],
        [90., 51.],
        [290., 344.],
        [710., 103.],
        [710., 51.],
        [510., 344.],
        [449., 295.],
        [351., 295.],
        [210., 310.],
        [590., 310.],
        [400., 295.],
    ];
    for [x, y] in controls {
        tap(&mut pad, x, y);
        tap(&mut pad, 523., 111.);
    }
    tap(&mut pad, 528., 258.);
    for p in controls {
        assert!(!pad.touch(1, Down, p), "hidden control at {p:?}");
        assert_eq!(pad.field_touch(1, Down, p, true), vana_touch_pad::FieldTouch::Pointer);
    }
    assert!(!pad.touch(1, Down, [90., 208.])); // Empty D-pad centre
    edit_pad(&mut pad);
    tap(&mut pad, 500., 27.);
    tap(&mut pad, 485., 175.);
    tap(&mut pad, 528., 258.);
    assert_eq!(*pad.settings(), Default::default());
    for [x, y] in controls {
        tap(&mut pad, x, y);
    }
}

#[test]
fn lobby_pad_drives_menus_without_blocking_the_form_or_carrying_presses_into_the_world() {
    let mut pad = Overlay::default();
    pad.viewport([800, 400], false);
    assert!(!pad.touch(2, Down, [400., 200.]));
    assert!(!pad.touch(2, Down, [400., 23.]));
    pad.touch(3, Down, [210., 280.]);
    assert_eq!(pad.poll().buttons, 1 << 6);
    pad.touch(3, Up, [210., 280.]);
    tap(&mut pad, 90., 250.);
    assert_eq!(pad.poll().buttons, 1 << 7);
    tap(&mut pad, 752., 208.);
    assert_eq!(pad.poll().buttons, 1);
    assert!(pad.touch(1, Down, [710., 250.]));
    assert_eq!(pad.poll().buttons, 1 << 3);
    pad.viewport([800, 400], true);
    assert_eq!(pad.poll().buttons, 0);
    tap(&mut pad, 710., 250.);
    assert_eq!(pad.poll().buttons, 1 << 3);
}

#[test]
fn cancelling_changes_and_disabling_do_not_leave_stuck_keys() {
    let mut pad = screen();
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 307.);
    tap(&mut pad, 710., 250.);
    tap(&mut pad, 400., 62.);
    tap(&mut pad, 358., 130.);
    tap(&mut pad, 409., 248.);
    assert!(!pad.take_changed());
    assert_eq!(*pad.settings(), Default::default());
    pad.touch(1, Down, [90., 51.]);
    assert_eq!(pad.poll().buttons, 1 << 9);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 349.);
    assert!(pad.take_changed());
    assert!(!pad.settings().enabled);
    assert_eq!(pad.poll().buttons, 0);
    assert!(!pad.touch(2, Down, [710., 250.]));
    assert!(pad.touch(1, Up, [90., 51.]));
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 328.);
    assert!(pad.settings().enabled);
    assert_eq!(pad.poll().buttons, 0);
}

#[test]
fn toolbar_starts_folded_and_does_not_take_a_held_stick() {
    let mut pad = screen();
    assert!(!pad.touch(8, Down, [400., 23.]));
    pad.touch(7, Down, [242., 310.]);
    tap(&mut pad, 20., 328.);
    assert!(pad.poll().sticks[0][0] > 0.99);
    tap(&mut pad, 20., 328.);
    assert!(!pad.touch(8, Down, [400., 23.]));
    assert!(pad.poll().sticks[0][0] > 0.99);
}

#[test]
fn a_cancelled_tab_drag_preserves_the_pad_and_old_layout_files() {
    let old = r#"{"enabled":true,"opacity":55,"hold":true}"#;
    let saved: vana_touch_pad::Settings = serde_json::from_str(old).unwrap();
    let mut pad = Overlay::new(saved.clone());
    pad.viewport([800, 400], true);
    assert!(pad.touch(1, Down, [242., 310.]));
    assert!(pad.touch(2, Down, [19., 328.]));
    pad.touch(2, Move, [780., 80.]);
    pad.touch(2, Cancel, [780., 80.]);
    assert_eq!(pad.settings(), &saved);
    assert!(!pad.take_changed());
    tap(&mut pad, 19., 328.);
    assert!(pad.poll().sticks[0][0] > 0.99);
    assert!(!pad.touch(3, Down, [400., 23.]));
}

#[test]
fn dragging_the_tool_buttons_docks_only_the_tab_and_remembers_the_edge() {
    let mut pad = screen();
    tap(&mut pad, 19., 328.);
    // Grab Edit, move across the screen, and dock it on the right without opening the editor.
    assert!(pad.touch(7, Down, [96., 307.]));
    pad.touch(7, Move, [785., 133.]);
    pad.touch(7, Up, [785., 133.]);
    assert!(pad.take_changed());
    assert!(pad.settings().enabled);
    let saved = serde_json::to_string(pad.settings()).unwrap();
    let mut pad = Overlay::new(serde_json::from_str(&saved).unwrap());
    pad.viewport([800, 400], false);
    assert!(!pad.touch(7, Down, [19., 328.]));
    tap(&mut pad, 710., 250.);
    assert_eq!(pad.poll().buttons, 1 << 3);
    tap(&mut pad, 781., 154.);
    assert!(pad.touch(7, Down, [580., 154.])); // Drag the power button without toggling it.
    pad.touch(7, Move, [5., 104.]);
    pad.touch(7, Up, [5., 104.]);
    assert!(pad.settings().enabled && pad.take_changed());
    tap(&mut pad, 19., 104.);
    tap(&mut pad, 96., 99.);
    tap(&mut pad, 710., 250.);
    assert_eq!(pad.poll().buttons, 0);
    tap(&mut pad, 409., 248.);
    assert!(!pad.take_changed());
}

#[test]
fn picker_offers_every_action_in_one_tap_without_changing_other_buttons() {
    let actions = [3, 0, 1, 2, 6, 7, 5, 4, 8, 11, 9, 12, 10, 13, 15, 14];
    for (i, action) in actions.into_iter().enumerate() {
        let mut pad = screen();
        tap(&mut pad, 20., 328.);
        tap(&mut pad, 96., 307.);
        tap(&mut pad, 668., 208.); // Square
        tap(&mut pad, 400., 62.); // Buttons
        tap(&mut pad, 274. + (i % 4) as f32 * 84., 130. + (i / 4) as f32 * 28.);
        assert_eq!(pad.poll().buttons, 0);
        assert!(!pad.take_changed());
        tap(&mut pad, 518., 248.);
        let mut expected = vana_touch_pad::Settings::default();
        expected.bindings[1] = action;
        assert_eq!(*pad.settings(), expected);
        tap(&mut pad, 668., 208.);
        assert_eq!(pad.poll().buttons, 1 << action);
    }
}

#[test]
fn dragging_a_button_and_dismissing_a_picker_keep_the_binding() {
    let mut pad = screen();
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 307.);
    tap(&mut pad, 710., 250.);
    tap(&mut pad, 400., 62.); // Buttons
    tap(&mut pad, 288., 62.); // Close the picker
    tap(&mut pad, 358., 130.); // Previous Cancel location
    pad.touch(1, Down, [710., 250.]);
    pad.touch(1, Move, [667., 220.]);
    pad.touch(1, Up, [667., 220.]);
    tap(&mut pad, 358., 130.);
    tap(&mut pad, 518., 248.);
    assert_eq!(pad.settings().bindings[3], 3);
    tap(&mut pad, 667., 220.);
    assert_eq!(pad.poll().buttons, 1 << 3);
}

#[test]
fn restore_only_cross_after_a_saved_directional_assignment() {
    let mut saved = vana_touch_pad::Settings::default();
    saved.hold = true;
    saved.bindings[3] = 4;
    let mut pad = Overlay::new(saved.clone());
    pad.viewport([800, 400], true);
    tap(&mut pad, 710., 250.);
    assert_eq!(pad.poll().buttons, 1 << 4);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 307.);
    tap(&mut pad, 710., 250.);
    tap(&mut pad, 400., 62.);
    tap(&mut pad, 536., 99.); // Restore this button only
    tap(&mut pad, 400., 99.); // Reading the label must not cycle the action
    tap(&mut pad, 518., 248.);
    saved.bindings[3] = 3;
    assert_eq!(*pad.settings(), saved);
    tap(&mut pad, 710., 250.);
    assert_eq!(pad.poll().buttons, 1 << 3);
}

#[test]
fn dpad_slide_keeps_trigger_and_physical_camera_active() {
    let mut pad = screen();
    pad.touch(1, Down, [90., 51.]);
    pad.touch(2, Down, [90., 160.]);
    assert_eq!(pad.poll().buttons, 1 << 9 | 1 << 6);
    pad.touch(2, Move, [130., 208.]);
    let mut buttons = vec![9, 11];
    let mut axes = [0., 0., 0.2, 0.7, 0., 0.4];
    pad.poll().mix(&mut buttons, &mut axes);
    assert_eq!(buttons, [4, 9, 11]);
    assert_eq!(axes, [0., 0., 0.2, 0.7, 1., 0.4]);
    pad.touch(2, Move, [90., 208.]);
    assert_eq!(pad.poll().buttons, 1 << 9);
    pad.viewport([2340, 1080], true);
    assert_eq!(pad.poll().buttons, 0);
}

#[test]
fn saved_layout_survives_reopening_and_rejects_bad_bindings() {
    use vana_touch_pad::Settings;
    let path = std::env::temp_dir().join(format!("vana-pad-test-{}.json", std::process::id()));
    let settings = Settings::load(&path);
    settings.save(&path).unwrap();
    let mut changed = settings;
    changed.hold = true;
    changed.bindings[2] = 250;
    changed.save(&path).unwrap();
    let pad = Overlay::new(Settings::load(&path));
    assert!(pad.settings().hold);
    assert_eq!(pad.settings().bindings[2], 2);
    std::fs::write(&path, b"{").unwrap();
    assert_eq!(Settings::load(&path), Settings::default());
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn keyboard_moves_and_resizes_independently_and_reset_centres_it_again() {
    use vana_touch_pad::Request;
    let mut pad = screen();
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 307.);
    assert!(pad.touch(1, Down, [400., 295.]));
    pad.touch(1, Move, [540., 185.]);
    pad.touch(1, Up, [540., 185.]);
    tap(&mut pad, 435., 141.); // Larger
    assert_eq!(pad.request(), None);
    tap(&mut pad, 518., 248.); // Save
    let saved = serde_json::to_string(pad.settings()).unwrap();
    let mut pad = Overlay::new(serde_json::from_str(&saved).unwrap());
    pad.viewport([800, 400], true);
    tap(&mut pad, 558., 185.); // Inside the enlarged key only
    assert_eq!(pad.request(), Some(Request::Keyboard));
    assert_eq!(pad.poll().buttons, 0);
    assert!(!pad.touch(1, Down, [400., 295.]));
    tap(&mut pad, 351., 295.);
    assert_eq!(pad.poll().buttons, 1 << 15);
    tap(&mut pad, 449., 295.);
    assert_eq!(pad.poll().buttons, 1 << 14);

    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 307.);
    tap(&mut pad, 535., 29.); // Reset
    tap(&mut pad, 485., 165.); // Restore defaults
    tap(&mut pad, 518., 248.);
    assert_eq!(*pad.settings(), Default::default());
    tap(&mut pad, 400., 295.);
    assert_eq!(pad.request(), Some(Request::Keyboard));
    assert!(!pad.touch(1, Down, [540., 185.]));
}

#[test]
fn keyboard_stays_put_when_start_moves_and_is_editable_in_the_lobby() {
    let mut old = serde_json::to_value(vana_touch_pad::Settings::default()).unwrap();
    old.as_object_mut().unwrap().remove("keyboard");
    old["opacity"] = 55.into();
    let mut pad = Overlay::new(serde_json::from_value(old).unwrap());
    pad.viewport([800, 400], false);
    assert!(!pad.touch(1, Down, [400., 295.])); // No field focused
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 307.);
    pad.touch(1, Down, [449., 295.]);
    pad.touch(1, Move, [500., 180.]);
    pad.touch(1, Up, [500., 180.]);
    tap(&mut pad, 518., 248.);
    assert_eq!(pad.settings().opacity, 55);
    assert!(!pad.lobby_ime(true, false));
    tap(&mut pad, 400., 295.);
    assert!(pad.lobby_ime(true, false));
    pad.lobby_ime(false, false);
    tap(&mut pad, 20., 328.);
    tap(&mut pad, 96., 307.);
    pad.touch(1, Down, [400., 295.]);
    pad.touch(1, Move, [330., 200.]);
    pad.touch(1, Up, [330., 200.]);
    tap(&mut pad, 518., 248.);
    assert!(!pad.touch(1, Down, [330., 200.]));
    assert!(!pad.lobby_ime(true, false));
    tap(&mut pad, 330., 200.);
    assert!(pad.lobby_ime(true, false));
    assert_eq!(pad.request(), None);
}

#[test]
fn keyboard_and_speech_buttons_are_separate_from_pad_and_never_type_at_login() {
    use vana_touch_pad::Request;
    let mut pad = screen();
    tap(&mut pad, 400., 295.);
    assert_eq!(pad.request(), Some(Request::Keyboard));
    assert_eq!(pad.poll().buttons, 0);
    assert_eq!(pad.request(), None);
    pad.keyboard(Some([200., 180., 400., 150.]), false);
    assert!(!pad.touch(1, Down, [351., 295.])); // The live keyboard owns this area now.
    tap(&mut pad, 523., 157.);
    assert_eq!(pad.request(), Some(Request::Speak));
    tap(&mut pad, 580., 157.);
    assert_eq!(pad.request(), Some(Request::Keyboard));
    pad.keyboard(None, false);
    pad.viewport([800, 400], false);
    assert!(!pad.touch(1, Down, [400., 295.]));
    assert!(!pad.lobby_ime(true, false));
    tap(&mut pad, 400., 295.);
    assert!(pad.lobby_ime(true, false));
    tap(&mut pad, 90., 250.);
    assert!(!pad.lobby_ime(true, false));
    assert!(pad.lobby_ime(true, true));
    assert!(!pad.lobby_ime(false, false));
    assert_eq!(pad.request(), None);
}
