//! actor-shot (ours): a posed character standing in a zone at an hour, drawn offscreen from camera presets around it,
//! one PNG each, with the Enhanced Graphics values from FFXI_EG_* (enhanced::Enhanced::from_env) gated by the
//! adapter as the client gates them. The before / after renders of the Enhanced Graphics work come from here: with
//! no FFXI_EG_* set (or on a gated adapter) a frame is retail's look and must not change from one build to the next.
//! FFXI_BENCH=N also draws each shot N more times (after a warm-up) and prints its time a frame, GPU-bound.
//!
//! The frame follows the client's (client/mod.rs shadow_setup and draw_scene) for what a still scene has: the zone's
//! lighting and its areas at the hour, the camera list and clipping, retail's blob / silhouette shadows (config 0x3a),
//! today's passes behind each Enhanced Graphics row, and lamps given by hand. Not drawn: zone effects (its own lamps) and
//! the post chain (Anti-aliasing, Colour Grading, Neural Rendering, the upscalers).

use crate::client::{ground::Ground, shadows};
use crate::enhanced::{Caps, Enhanced};
use crate::{config, dat, render};
use anyhow::{Context, Result};
use glam::{Mat4, Vec3};
use std::collections::HashMap;
use std::path::Path;

/// One test character: race (1..8) and its look.
struct Case {
    name: &'static str,
    look: dat::character::Look,
}

const fn look(race: u8, face: u16, head: u16, body: u16, rest: u16, main: u16) -> dat::character::Look {
    dat::character::Look { race, face, head, body, hands: rest, legs: rest, feet: rest, main, sub: 0, range: 0 }
}

/// The plan's cases (model ids from LSB's item_equipment MId): a Hume with a brimmed hat (Wool Hat 18, Doublet 21,
/// leather 1), a Galka with a great sword (Claymore 66, bronze 15), a Mithra whose hair is alpha-cut cards (face 3,
/// leather 1); and for the gear shine a Hume in the gold set (Gold Armet / Cuirass 25) with Ridill (259), and a Hume
/// woman whose hands (169, file 10969) carry an `evev` image for a sphere-mapped material.
const CASES: [Case; 5] = [
    Case { name: "hume-hat", look: look(1, 2, 18, 21, 1, 0) },
    Case { name: "galka-sword", look: look(8, 1, 0, 15, 15, 66) },
    Case { name: "mithra-hair", look: look(7, 3, 0, 1, 1, 0) },
    Case { name: "hume-gold", look: look(1, 2, 25, 25, 25, 259) },
    Case {
        name: "hume-sphere",
        look: dat::character::Look {
            race: 2,
            face: 1,
            head: 0,
            body: 0,
            hands: 169,
            legs: 0,
            feet: 0,
            main: 0,
            sub: 0,
            range: 0,
        },
    },
];

/// Where a case stands: the scene (zone number), the feet (snapped to the floor under them), the facing (radians
/// about y), and the hours drawn when none are given.
struct Place {
    name: &'static str,
    zone: u32,
    feet: [f32; 3],
    yaw: f32,
    hours: &'static [f32],
}

const PLACES: [Place; 2] = [
    // Bastok Markets' cobbled square by the crates (Nudara's), open to the sun from morning to late afternoon.
    Place { name: "markets", zone: 235, feet: [-198.0, -6.0, -69.0], yaw: 0.0, hours: &[9.0, 12.0, 16.5] },
    // Bastok's Mog House (the 0x00A room map 0x102, its own scene), lit by the room's fixed light.
    Place { name: "mog", zone: 0x102, feet: [0.0, 0.0, 0.0], yaw: std::f32::consts::PI, hours: &[12.0] },
];

/// The camera presets: the eye's offset from the feet in the character's frame (forward, right, up in units of its
/// height) and the height looked at.
const CAMERAS: [(&str, [f32; 3], f32); 7] = [
    ("front", [1.9, 0.35, 0.65], 0.55),
    ("side", [0.2, 1.9, 0.6], 0.55),
    ("back", [-1.9, -0.35, 0.7], 0.55),
    ("close", [0.75, 0.2, 0.95], 0.88),
    ("high", [2.2, 0.8, 2.4], 0.4),
    // Wide views of the place around the character (props and their shadows): from behind it, at a player's
    // camera distance and farther.
    ("wide", [-4.5, -0.8, 1.6], 0.4),
    ("far", [-8.0, -1.5, 2.6], 0.4),
];

pub struct Args {
    pub cases: Vec<String>,
    pub place: String,
    /// The scene in place of the place's.
    pub zone: Option<u32>,
    pub hours: Vec<f32>,
    pub cameras: Vec<String>,
    pub feet: Option<[f32; 3]>,
    pub yaw: Option<f32>,
    pub weather: String,
    /// Lamps: forward, right and up of the feet.
    pub lamps: Vec<[f32; 3]>,
    /// The other cases stand around the one drawn.
    pub group: bool,
    pub out_dir: std::path::PathBuf,
    pub width: u32,
    pub height: u32,
    /// The zone's effects run this many ticks first, so its data lights light the room and cast lamp shadows as in
    /// the client.
    pub effects: Option<u32>,
    /// A walk from (x, z) to (x, z) in the world, `frames` frames at `fps`, the camera following: one PNG a frame, so
    /// what changes from frame to frame (a shadow fading in or out) can be counted.
    pub walk: Option<[f32; 4]>,
    /// Props: NPC / monster models (0x00E model id) standing still at world (x, z), settled onto the floor, facing
    /// `yaw` degrees, cast and shaded as the client's other actors.
    pub props: Vec<(u16, [f32; 2], f32)>,
    pub frames: u32,
    pub fps: f32,
}

/// Picks named entries of a list ("all" or empty: every one).
fn pick<'a, T>(list: &'a [T], name: impl Fn(&T) -> &str, want: &[String], what: &str) -> Result<Vec<&'a T>> {
    if want.is_empty() || want.iter().any(|w| w == "all") {
        return Ok(list.iter().collect());
    }
    want.iter()
        .map(|w| {
            list.iter().find(|t| name(t) == w).with_context(|| {
                let names: Vec<&str> = list.iter().map(&name).collect();
                format!("no {what} {w} (one of {})", names.join(", "))
            })
        })
        .collect()
}

pub fn run(a: &Args) -> Result<()> {
    let place = pick(&PLACES, |p| p.name, std::slice::from_ref(&a.place), "place")?[0];
    // `model-N`: an NPC or monster model (0x00E model id N) in place of a test character, as the client loads one.
    let (models, named): (Vec<String>, Vec<String>) = a.cases.iter().cloned().partition(|c| c.starts_with("model-"));
    let mut cases: Vec<(String, Option<u16>, Option<&Case>)> = Vec::new();
    for m in &models {
        let id = m["model-".len()..].parse::<u16>().with_context(|| format!("case {m}: want model-<id>"))?;
        cases.push((m.clone(), Some(id), None));
    }
    if models.is_empty() || !named.is_empty() {
        for c in pick(&CASES, |c| c.name, &named, "case")? {
            cases.push((c.name.to_string(), None, Some(c)));
        }
    }
    let cameras = pick(&CAMERAS, |c| c.0, &a.cameras, "camera")?;
    let hours: Vec<f32> = if a.hours.is_empty() { place.hours.to_vec() } else { a.hours.clone() };
    std::fs::create_dir_all(&a.out_dir)?;

    let cfg = config::Config::load();
    let gpu = render::Gpu::headless()?;
    let info = gpu.adapter.get_info();
    let caps = Caps::detect(&info);
    let asked = Enhanced::from_env()?;
    let eg = asked.gated(caps);
    println!("GPU {} ({:?}, {:?}): Enhanced Graphics {}", info.name, info.backend, info.device_type, caps.enhanced);
    let note = if eg != asked {
        " (gated: retail)"
    } else if eg.is_retail() {
        " (retail)"
    } else {
        ""
    };
    println!("Enhanced Graphics values: {eg:?}{note}");
    // Material Maps attach to textures as the scene and models decode: the pack opens first (the device has set
    // whether it can sample them), as Settings opens it in play.
    crate::material::set_enabled(eg.material_maps != 0);
    let index = dat::DatIndex::open(&cfg.ffxi_dir())?;
    let keys = dat::zone::Keys::from_ffximain(&std::fs::read(dat::ffximain(&cfg.ffxi_dir()))?)?;
    let zone = a.zone.unwrap_or(place.zone);
    let file = index.read(dat::zone::file_id(zone))?;
    let mut scene = dat::zone::load_scene(&keys, &file)?;
    // Config 0017 (FUN_10171360 / FUN_101720a0): the bump maps, never in zones 182, 723 and 742.
    let bump = crate::render::bump_lighting(cfg.tool("0017"), zone as u32);
    if bump {
        scene.bumps = dat::bump::parse(&index.read(dat::bump::file_id(zone)).unwrap_or_default());
    }
    let sky = dat::weather::Sky::of_zone_file(&file);
    let weathers = dat::weather::ZoneWeather::parse(&file).ok();
    let ground = scene.collision.as_ref().map(|c| Ground::from_collision(c, &scene.light_keys));

    if eg.lighting != 0 {
        println!("Lighting Enhanced: smooth lights only (no lamps but --lamp's in this tool)");
    }
    if eg.grading != 0 || eg.antialias != 0 || eg.neural {
        println!("Colour Grading / Anti-aliasing / Neural Rendering: not drawn (the client's post chain)");
    }

    // A plain (not sRGB) target: the scene is written and blended in gamma space, as D3D8 did; its bytes are the PNG's.
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let (w, h) = (a.width, a.height);
    let mut r = render::ZoneRenderer::new(&gpu, &scene, format);
    r.bump_mode = bump;
    r.set_sway(0.0, crate::sway_steps(cfg.tool("0011")), dat::zone::SWAY_TAGS.iter().position(|t| *t == a.weather));
    if let Some(t) = shadows::kage_texture(&index) {
        r.set_shadow_texture(&gpu, &t, format);
    }
    // The gear highlight's cube, DAT 0's `cubemap spec`, as the client sets it.
    let mut global = crate::fx::lib::Library::load(0, index.read(0)?)?;
    if let Some(t) = global.img_named("cubemap spec").and_then(|i| global.texture_at(i)) {
        r.set_spec_cube(&gpu, &global.textures[t]);
    }
    // The passes behind each row as the client's shadow_setup sets them:
    // Shadows above Retail are the Dynamic shadows, outdoors and indoors. Config 0x3a (Shadows: 1 off, 2 High) as the
    // account-wide values hold it.
    let setting = cfg.game.for_character(None).get(0x3a);
    r.char_shadows = setting != 1;
    r.prepare_world_shadow(&gpu, eg.shadows);
    r.prepare_lamp_shadows(&gpu, eg.shadows);
    r.prepare_ssao(&gpu, eg.ssao, [w, h]);
    r.prepare_reflections(&gpu, eg.reflections, eg.water);
    if eg.water > 0 {
        r.build_shore();
    }
    r.smooth_lights = eg.lighting != 0;
    r.detail = render::cull::Detail::of(eg.model_detail);
    r.night_shadows = eg.night_shadows;
    r.material_maps = eg.material_maps != 0 && crate::material::available();
    r.ps2_accuracy = eg.ps2_accuracy;
    r.material_strength = eg.material_maps as f32;
    let want = render::scenefx::Want::of(&eg);
    let mut fx = want.any().then(|| render::scenefx::SceneFx::new(format));
    if let Some(fx) = fx.as_mut() {
        fx.prepare(&gpu, want, [w, h]);
        fx.set_rain(render::rain::Wetness::soaked(1.3));
    }

    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("actor-shot"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let depth = render::depth_view(&gpu.device, w, h);

    // The feet: the place's (or --pos), settled onto the floor under them.
    let feet0 = Vec3::from(a.feet.unwrap_or(place.feet));
    let feet = match ground.as_ref() {
        Some(g) => {
            let y = g.settle(feet0.x, feet0.z, feet0.y).or_else(|| g.nearest(feet0.x, feet0.z, feet0.y, 50.0));
            Vec3::new(feet0.x, y.unwrap_or(feet0.y), feet0.z)
        }
        None => feet0,
    };
    let yaw = a.yaw.map_or(place.yaw, f32::to_radians);
    let model = Mat4::from_translation(feet) * Mat4::from_rotation_y(yaw);
    println!("zone {zone}, feet {feet} (asked {feet0}), facing {:.1} deg", yaw.to_degrees());

    // The lamps: a warm light as client/lamps.rs gives one with no data light to copy.
    let (forward, right) = axes(model);
    let first = r.light_keys.len() as u32;
    let lamps: Vec<render::lampshadow::Light> = a
        .lamps
        .iter()
        .zip(first..)
        .map(|(l, slot)| {
            let pos = feet + forward * l[0] + right * l[1] + Vec3::NEG_Y * l[2];
            let (range, rgb, intensity) = (8.0, [1.0f32, 0.75, 0.45], 20.0);
            let light = [pos.x, pos.y, pos.z, range, rgb[0], rgb[1], rgb[2], intensity];
            gpu.queue.write_buffer(&r.lights, slot as u64 * 32, bytemuck::cast_slice(&light));
            let power = intensity * (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]);
            render::lampshadow::Light { slot, pos, range, power, intensity }
        })
        .collect();
    let placed: Vec<(Vec3, u32)> = lamps.iter().map(|l| (l.pos, l.slot)).collect();
    if !placed.is_empty() {
        r.set_lamps(&gpu, &placed);
    }
    // Where each actor stands: the one drawn, then the others on a ring about it.
    let spots: Vec<Vec3> = (0..if a.group { CASES.len() } else { 1 })
        .map(|k| match k {
            0 => feet,
            _ => {
                let t = k as f32 * 2.4;
                let at = feet + (forward * t.cos() + right * t.sin()) * 1.6;
                let y = ground.as_ref().and_then(|g| g.nearest(at.x, at.z, at.y, 2.0));
                Vec3::new(at.x, y.unwrap_or(at.y), at.z)
            }
        })
        .chain(a.props.iter().map(|&(_, [x, z], _)| {
            let y = ground.as_ref().and_then(|g| g.settle(x, z, feet.y).or_else(|| g.nearest(x, z, feet.y, 50.0)));
            Vec3::new(x, y.unwrap_or(feet.y), z)
        }))
        .collect();
    let mut prop_models = Vec::new();
    for &(id, _, _) in &a.props {
        prop_models.push(std::sync::Arc::new(dat::npc::load_model(&index, id).with_context(|| format!("prop {id}"))?));
    }

    let bench = std::env::var("FFXI_BENCH").ok().and_then(|v| v.parse::<u32>().ok()).filter(|n| *n > 0);
    let mut effects = match a.effects {
        Some(_) => Some(ZoneFx::new(&gpu, &index, zone, &file)?),
        None => None,
    };
    for (name, model_id, case) in cases {
        let loaded = match (model_id, case) {
            (Some(id), _) => dat::npc::load_model(&index, id),
            (None, Some(c)) => dat::character::load_character(&index, &c.look),
            (None, None) => unreachable!("a case is a model or a test character"),
        };
        let ch = std::sync::Arc::new(loaded.with_context(|| format!("loading {name}"))?);
        let shiny = |kind: u32| {
            let groups = ch.parts.iter().flat_map(|p| &p.groups);
            groups.filter(|g| render::shine_code(&g.shine, ch.env.is_some()) & 3 == kind).count()
        };
        println!("{}: gear shine groups: {} highlight, {} sphere (env image {:?})", name, shiny(1), shiny(2), ch.env);
        let stand = |r: &render::ZoneRenderer, ch: &dat::character::Character, at: Vec3| {
            let mut actor = r.new_skinned(&gpu, ch);
            if let Some(g) = ground.as_ref() {
                actor.lights = g.lights(at);
                actor.area = g.area(at).unwrap_or(0);
            }
            crate::client::lamps::offer_at(&placed, at, &mut actor.lights);
            actor
        };
        let mut actor = stand(&r, &ch, feet);
        // Ours, as the client's: Dynamic shadows' near map takes it. An NPC model stands as another actor does, in the
        // characters' map.
        actor.near_caster = model_id.is_none();
        let boxed = ch.skeleton.boxes.first().map(|b| crate::client::box_corners(*b));
        let mut others = Vec::new();
        let mut corners = vec![world_box(&ch, model)];
        let first_prop = if a.group { CASES.len() } else { 1 };
        for (c, &at) in CASES.iter().filter(|c| c.name != name).zip(&spots[1..first_prop]) {
            let ch = std::sync::Arc::new(dat::character::load_character(&index, &c.look)?);
            let model = Mat4::from_translation(at) * Mat4::from_rotation_y(yaw);
            corners.push(world_box(&ch, model));
            others.push((stand(&r, &ch, at), ch, model));
        }
        for ((ch, &(_, _, deg)), &at) in prop_models.iter().zip(&a.props).zip(&spots[first_prop..]) {
            let model = Mat4::from_translation(at) * Mat4::from_rotation_y(deg.to_radians());
            corners.push(world_box(ch, model));
            others.push((stand(&r, ch, at), ch.clone(), model));
        }
        let idle: Vec<_> = ch.find_animations("idl").into_iter().map(|a| (a, 0.0)).collect();
        let layers = render::anim::plain_layers(&ch, &idle);
        let bones = dat::character::pose(&ch.skeleton, &idle);
        // y down: the top is negative.
        let tall = (-render::character::skinned_top(&ch, &bones)).max(0.5);
        let stamps = stamps(&hours);
        // Where our character stands in each frame: still at the feet, or along the walk.
        let walk: Vec<(Vec3, Mat4)> = match a.walk {
            None => vec![(feet, model)],
            Some([x0, z0, x1, z1]) => {
                let (from, to) = (Vec3::new(x0, feet.y, z0), Vec3::new(x1, feet.y, z1));
                let d = to - from;
                // Facing along the walk (the model's forward is +x about y).
                let face = (-d.z).atan2(d.x);
                let n = a.frames.max(1);
                (0..n)
                    .map(|k| {
                        let p = from + d * k as f32 / (n - 1).max(1) as f32;
                        let y = ground
                            .as_ref()
                            .and_then(|g| g.settle(p.x, p.z, p.y).or_else(|| g.nearest(p.x, p.z, p.y, 50.0)));
                        let p = Vec3::new(p.x, y.unwrap_or(p.y), p.z);
                        (p, Mat4::from_translation(p) * Mat4::from_rotation_y(face))
                    })
                    .collect()
            }
        };
        let dt = if a.walk.is_some() { 1.0 / a.fps.max(1.0) } else { 1.0 };
        for (&hour, stamp) in hours.iter().zip(&stamps) {
            light_at(&mut r, weathers.as_ref(), &sky, &a.weather, zone, hour)?;
            // The zone's effects: its data lights in the light table, and as lights the lamp shadows fall from.
            let data = match (effects.as_mut(), a.effects) {
                (Some(z), Some(ticks)) => z.run(&gpu, &mut r, hour, ticks, feet),
                _ => Vec::new(),
            };
            let shadow_lights: Vec<_> = data.iter().copied().chain(lamps.iter().copied()).collect();
            if a.effects.is_some() {
                println!("data lights: {data:?}");
            }
            // Indirect Light: baked once (the first hour), its strength at each hour's daylight.
            if eg.indirect_light {
                let g = ground.as_ref();
                let t = std::time::Instant::now();
                let tris = || g.map(|g| g.occluders()).unwrap_or_default();
                r.update_probes(&gpu, g.is_some(), Some(feet), g.map_or(0, |g| g.occluder_key()), tris, true);
                println!("Indirect Light: probes ready in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
            }
            // The clipping first: the camera list's far reach is the zone's retail distance at this hour.
            clip(&mut r, eg.draw_distance, zone);
            let far = (eg.draw_distance != 100).then_some(r.retail_reach).filter(|d| *d > 0.0);
            for (cam, off, look_at) in &cameras {
                // Each camera's walk starts with no lamp shadow held, as on arriving.
                if let Some(ls) = &mut r.lamp_shadow {
                    ls.atlas = render::lampshadow::Atlas::new(ls.slots());
                }
                for (frame, &(spot, model)) in walk.iter().enumerate() {
                    let (forward, right) = axes(model);
                    let at = spot + Vec3::NEG_Y * tall * look_at;
                    let eye = spot + (forward * off[0] + right * off[1] + Vec3::NEG_Y * off[2]) * tall.max(1.2);
                    let camera = render::Camera {
                        jitter: glam::Vec2::ZERO,
                        eye,
                        target: at,
                        up: Vec3::NEG_Y,
                        fov_y: 40f32.to_radians(),
                    };
                    let aspect = w as f32 / h as f32;
                    if a.walk.is_some() {
                        if let Some(g) = ground.as_ref() {
                            actor.lights = g.lights(spot);
                            actor.area = g.area(spot).unwrap_or(0);
                        }
                        crate::client::lamps::offer_at(&placed, spot, &mut actor.lights);
                        corners[0] = world_box(&ch, model);
                    }
                    r.near_focus = boxed
                        .and_then(|cs| render::worldshadow::focus(cs.into_iter().map(|c| model.transform_point3(c))));
                    // FUN_10179390: the camera list under the eye, as the client's draw_scene picks it.
                    let list = ground.as_ref().map_or(0, |g| g.camera_list(eye));
                    r.set_camera_list(&gpu, list, far);
                    r.update_leak(&gpu, &camera, aspect);
                    let mut spots = spots.clone();
                    spots[0] = spot;
                    // Indoors the characters' map falls from the room's lamp (eased along a walk, as the client's).
                    let ticks = (a.walk.is_some() && frame > 0).then_some(dt * 60.0);
                    r.step_room_light(&shadow_lights, actor.lights, spot, ticks);
                    // The others each from where they stand (ids 2.., ours 1, as the lamp shadows' casters).
                    let standing: Vec<_> =
                        (2u32..).zip(&others).zip(&spots[1..]).map(|((id, o), &p)| (id, o.0.lights, p)).collect();
                    r.step_room_casters(&shadow_lights, &standing, ticks);
                    let lamps_fall = r.lamp_shadows_fall();
                    let mut scene = |r: &mut render::ZoneRenderer, dt: f32| {
                        r.begin_poses();
                        r.pose_actor_gpu(&mut actor, &ch, &layers, [0.0; 2], model, None, &[]);
                        for (o, ch, model) in &mut others {
                            let idle: Vec<_> = ch.find_animations("idl").into_iter().map(|a| (a, 0.0)).collect();
                            let layers = render::anim::plain_layers(ch, &idle);
                            r.pose_actor_gpu(o, ch, &layers, [0.0; 2], *model, None, &[]);
                        }
                        for ((id, (o, _, _)), at) in (2u32..).zip(&others).zip(&spots[1..]) {
                            r.set_room_shear(id, o, at.y);
                        }
                        // The lamps' shadows: wholly faded in for a still shot, a frame's fade on a walk.
                        if let Some(ls) = &mut r.lamp_shadow {
                            let mut all: Vec<_> =
                                std::iter::once(&mut actor).chain(others.iter_mut().map(|o| &mut o.0)).collect();
                            let casters: Vec<_> = (1u32..)
                                .zip(&all)
                                .zip(&corners)
                                .filter(|((_, g), _)| setting != 1 && lamps_fall && g.casts_shadow(u64::MAX))
                                .map(|((id, g), c)| render::lampshadow::Caster::new(id, c, g.lights, g.pose_key))
                                .collect();
                            ls.atlas.update(&shadow_lights, &casters, eye, camera.view_proj(aspect), dt);
                            for (id, g) in (1u32..).zip(&mut all) {
                                g.lamp_mask = ls.atlas.mask(id);
                            }
                        }
                        let mut enc = gpu.device.create_command_encoder(&Default::default());
                        r.upload_poses(&gpu, &mut enc);
                        let drawn: Vec<&render::ActorGpu> =
                            std::iter::once(&actor).chain(others.iter().map(|o| &o.0)).collect();
                        r.render(&gpu, &mut enc, &view, &depth, &camera, aspect, &drawn);
                        if let Some(g) = ground.as_ref() {
                            let stood: Vec<_> =
                                drawn.iter().copied().zip(corners.iter().copied()).zip(&spots).collect();
                            retail_shadows(
                                r,
                                &gpu,
                                &mut enc,
                                (&view, &depth),
                                [w, h],
                                g,
                                &stood,
                                &camera,
                                setting,
                                zone,
                            );
                        }
                        r.render_reflections(&gpu, &mut enc, &view, Some(&target), &depth, &camera, aspect, &drawn);
                        if let Some(fx) = &fx {
                            fx.draw(&gpu, &mut enc, &view, &depth, &r.fx_frame(&camera, aspect));
                        }
                        enc
                    };
                    if let Some(n) = bench {
                        let mut run = |k: u32| -> Result<f32> {
                            let t = std::time::Instant::now();
                            for _ in 0..k {
                                // On a walk no time passes: the lamp shadows' fades stay where the frame has them.
                                let enc = scene(&mut r, if a.walk.is_some() { 0.0 } else { 1.0 });
                                gpu.queue.submit([enc.finish()]);
                            }
                            gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None })?;
                            Ok(t.elapsed().as_secs_f32() * 1000.0 / k as f32)
                        };
                        run(20)?;
                        println!("bench: {} {stamp} {cam}: {:.3} ms a frame over {n} at {w}x{h}", name, run(n)?);
                    }
                    let enc = scene(&mut r, dt);
                    let at = a.zone.map_or(place.name.to_string(), |z| format!("zone{z}"));
                    let name = match a.walk {
                        None => format!("{}_{at}_{stamp}_{cam}.png", name),
                        Some(_) => format!("{}_{at}_{stamp}_{cam}_f{frame:04}.png", name),
                    };
                    write_png(&gpu, enc, &target, [w, h], &a.out_dir.join(&name))?;
                    if a.walk.is_some() {
                        let ls = r.lamp_shadow.as_ref();
                        println!(
                            "wrote {name}: at {spot}, lights {:?}, lamp slots {}, ours in {:#b}",
                            actor.lights,
                            ls.map_or(0, |l| l.atlas.used()),
                            ls.map_or(0, |l| l.atlas.mask(1))
                        );
                    } else {
                        println!("wrote {name}");
                    }
                }
            }
        }
    }
    Ok(())
}

/// The zone's effects for --effects: run to write its data lights into the light table, as the client's.
struct ZoneFx {
    fx: crate::fx::Effects,
    gpu_fx: render::effects::EffectsGpu,
}

impl ZoneFx {
    fn new(gpu: &render::Gpu, index: &dat::DatIndex, zone: u32, file: &[u8]) -> Result<Self> {
        let cfg = config::Config::load();
        let keys = dat::zone::Keys::from_ffximain(&std::fs::read(dat::ffximain(&cfg.ffxi_dir()))?)?;
        let mut fx = crate::fx::Effects::new();
        fx.set_keys(std::sync::Arc::new(keys));
        fx.set_global(crate::fx::lib::Library::load(0, index.read(0)?)?);
        fx.load_zone(crate::fx::lib::Library::load(dat::zone::file_id(zone), file.to_vec())?);
        Ok(Self { fx, gpu_fx: render::effects::EffectsGpu::new(gpu, wgpu::TextureFormat::Rgba8Unorm)? })
    }

    /// `ticks` ticks at `hour` seen from `eye`: the data lights as the lamp shadows take them (client/lamps.rs).
    fn run(
        &mut self,
        gpu: &render::Gpu,
        r: &mut render::ZoneRenderer,
        hour: f32,
        ticks: u32,
        eye: Vec3,
    ) -> Vec<render::lampshadow::Light> {
        let l = r.lighting;
        let eg = &mut self.gpu_fx;
        eg.set_lights(&r.lights);
        eg.set_light(l.map(|l| (l.dir, l.diffuse, l.ambient)));
        eg.light_two = l.filter(|_| !r.bump_mode).map(|l| l.two);
        self.fx.reg.light_keys = r.light_keys.clone();
        let view = glam::camera::rh::view::look_at_mat4(eye, eye + Vec3::X, Vec3::NEG_Y);
        let mut view_rot = view;
        view_rot.w_axis = glam::Vec4::W;
        let f = crate::fx::Frame {
            dt: 1.0,
            seconds: 1.0 / 60.0,
            dayfrac: hour / 24.0,
            view,
            view_rot,
            eye,
            draw_distance: 2000.0,
            area_light: l.map_or(Vec3::ONE, |l| l.area),
            focal: 350.0,
            moon_phase: 0,
            weekday: 0,
        };
        for _ in 0..ticks {
            self.fx.tick(&f, &crate::fx::NoActors);
            let mut e = gpu.device.create_command_encoder(&Default::default());
            eg.update(gpu, &mut e, &mut self.fx, &f);
            gpu.queue.submit([e.finish()]);
            eg.after_submit(gpu, &mut self.fx);
            let _ = gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
            eg.after_submit(gpu, &mut self.fx);
        }
        self.fx
            .lamp_scan(false)
            .lights
            .iter()
            .map(|d| render::lampshadow::Light {
                slot: d.slot,
                pos: d.pos,
                range: d.range,
                power: d.power,
                intensity: d.intensity,
            })
            .collect()
    }
}

/// The facing's level forward and right.
fn axes(model: Mat4) -> (Vec3, Vec3) {
    let forward = model.transform_vector3(Vec3::X).normalize();
    (forward, forward.cross(Vec3::NEG_Y).normalize())
}

/// A standing character's box in the world (retail's, skeleton box 0).
fn world_box(ch: &dat::character::Character, model: Mat4) -> [Vec3; 8] {
    let b = ch.skeleton.boxes.first().copied().unwrap_or_default();
    crate::client::box_corners(b).map(|c| model.transform_point3(c))
}

/// Each hour's part of the file names: HHMM, or HHMMSS for every hour when any lies between whole minutes (a
/// time-lapse's frames, so they sort in order); hours that would share one all take `-N`, their place in the list at
/// a fixed width, so they stay apart and in order.
fn stamps(hours: &[f32]) -> Vec<String> {
    let secs: Vec<u32> = hours.iter().map(|h| (h * 3600.0).round() as u32).collect();
    let ss = secs.iter().any(|s| !s.is_multiple_of(60));
    let base: Vec<String> = secs
        .iter()
        .map(|&s| {
            let t = format!("{:02}{:02}", s / 3600, s / 60 % 60);
            if ss { format!("{t}{:02}", s % 60) } else { t }
        })
        .collect();
    let width = (hours.len().max(1) - 1).to_string().len();
    base.iter()
        .enumerate()
        .map(|(k, t)| match base.iter().filter(|u| *u == t).count() {
            1 => t.clone(),
            _ => format!("{t}-{k:0width$}"),
        })
        .collect()
}

/// The zone's lighting at `hour` (and its areas'), with the Dynamic shadows' level, as the client sets them.
fn light_at(
    r: &mut render::ZoneRenderer,
    weathers: Option<&dat::weather::ZoneWeather>,
    sky: &dat::weather::Sky,
    weather: &str,
    zone: u32,
    hour: f32,
) -> Result<()> {
    let m = sky.minute(hour * 60.0);
    // A scene with no weather data takes retail's default env (as the client).
    let fallback;
    let w = match weathers.filter(|w| w.at(weather, m).is_some()) {
        Some(w) => w,
        None => {
            fallback = dat::weather::ZoneWeather::retail_default();
            &fallback
        }
    };
    let env = w.at(weather, m).with_context(|| format!("zone {zone} has no env"))?;
    let l = dat::weather::Lighting::from_env_k(&env, m, sky.tilt, 1.0);
    r.lighting = Some(l);
    r.shadow_level = render::worldshadow::twilight(m);
    r.night = render::worldshadow::night(m);
    r.daylight = render::probes::daylight(m);
    let lights = r
        .area_keys()
        .iter()
        .map(|k| {
            w.areas
                .get(k)
                .and_then(|a| a.at(weather, m))
                .map(|e| dat::weather::Lighting::from_env_k(&e, m, sky.tilt, 1.0))
        })
        .collect();
    r.set_area_lights(lights);
    Ok(())
}

/// The clipping at full Clipping, scaled by Draw Distance (client/mod.rs: 0 lifts the zone's distance).
fn clip(r: &mut render::ZoneRenderer, draw_distance: u32, zone: u32) {
    let (d, k) = dat::weather::clipping(r.lighting.map_or(100.0, |l| l.draw_dist), 1.0, zone as u16);
    let scale = draw_distance as f32 / 100.0;
    r.clip = if scale > 0.0 { [d * scale, k * scale * scale] } else { [0.0, k * 9.0] };
    r.retail_reach = d;
}

/// Retail's ground shadows for the actors (each with its box's corners and where it stands; the first is ours), except
/// those the Dynamic shadows' characters' map or a lamp's covers (client/mod.rs shadow_setup).
#[allow(clippy::too_many_arguments)]
fn retail_shadows(
    r: &mut render::ZoneRenderer,
    gpu: &render::Gpu,
    enc: &mut wgpu::CommandEncoder,
    (view, depth): (&wgpu::TextureView, &wgpu::TextureView),
    size: [u32; 2],
    g: &Ground,
    actors: &[((&render::ActorGpu, [Vec3; 8]), &Vec3)],
    camera: &render::Camera,
    setting: u32,
    zone: u32,
) {
    const ME: u32 = 1;
    let view_m = camera.view();
    let cover = r.shadow_cover(camera.target);
    let dynamic = r.char_shadow_light(camera.target).is_some();
    let (mut seen, mut drawn) = (HashMap::new(), HashMap::new());
    for (id, &((actor, corners), &pos)) in (ME..).zip(actors) {
        let radius = corners.iter().map(|c| c.distance(pos)).fold(0.0, f32::max);
        let cast = actor.casts_shadow(gpu.mips_done()) && !(dynamic && r.area_lit(actor.area));
        if cover.is_some_and(|m| cast && render::worldshadow::covers(m, pos, radius))
            || r.lamp_shadow.as_ref().is_some_and(|l| l.atlas.covers(id))
        {
            continue;
        }
        let depth = corners.iter().map(|c| -view_m.transform_point3(*c).z).fold(f32::MIN, f32::max);
        seen.insert(id, shadows::Seen { pos, corners, depth });
        drawn.insert(id, actor);
    }
    let has = |id: u32| drawn.contains_key(&id);
    let flags = |_: u32| (false, false);
    let ctx = shadows::Ctx {
        ground: g,
        setting,
        me: ME,
        zone: zone as u16,
        has: &has,
        flags: &flags,
        layers: r.shadow_layers(size),
    };
    let modes = shadows::modes(&ctx, &seen, camera.eye);
    let mut slots = shadows::Slots::default();
    let casters = shadows::casters(&mut slots, g, modes, &drawn, &|_| false);
    let sun = r.lighting.map_or([0.0; 4], |l| [l.actor_dir.x, l.actor_dir.y, l.actor_dir.z, 1.0]);
    r.draw_shadows(gpu, enc, view, depth, size, g, &casters, sun, 1.0);
}

fn write_png(
    gpu: &render::Gpu,
    mut enc: wgpu::CommandEncoder,
    target: &wgpu::Texture,
    [w, h]: [u32; 2],
    path: &Path,
) -> Result<()> {
    let row = (w * 4).div_ceil(256) * 256;
    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    gpu.queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None })?;
    let data = buf.slice(..).get_mapped_range().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let px: Vec<u8> = (0..h).flat_map(|y| data[(y * row) as usize..(y * row + w * 4) as usize].to_vec()).collect();
    drop(data);
    render::ui::write_png(path, w, h, &px)
}

#[cfg(test)]
mod tests {
    #[test]
    fn stamps_name_every_hour_apart_and_in_order() {
        assert_eq!(super::stamps(&[9.0, 12.0, 16.5]), ["0900", "1200", "1630"]);
        assert_eq!(super::stamps(&[11.9999, 12.0]), ["1200-0", "1200-1"]);
        // Frames sharing a second keep their order, by full file name too.
        let mut hours = vec![12.0, 12.0001];
        hours.extend((0..10).map(|k| 12.01 + k as f32 * 0.000_01));
        let names: Vec<String> = super::stamps(&hours).iter().map(|t| format!("x_{t}_front.png")).collect();
        assert_eq!(names[0], "x_120000-00_front.png");
        assert!(names.windows(2).all(|w| w[0] < w[1]), "{names:?}");
        let lapse = super::stamps(&[12.0, 12.006944, 12.013889, 12.166667]);
        assert_eq!(lapse, ["120000", "120025", "120050", "121000"]);
        assert!(lapse.windows(2).all(|w| w[0] < w[1]));
    }
}
