//! Lamp shadows (ours, not retail; with Enhanced Graphics' Shadows above Retail): the characters' shadows from the
//! point lights (the zone's data lights, and with Lighting Enhanced the lamps, client/lamps.rs). One set of depth maps
//! serves every light: a budget of slots by level (`slots`), each a perspective map from one light of the characters
//! near it, at most CASTERS of them. The scenery and actor shaders (zone.wgsl `point_lights`, `lit_actor`) look a
//! light's slot up and take the shadow off that light's own term only, so a floor lit by two lamps keeps the other's
//! light and a character shades itself and others. A light with a slot is worked out per pixel on the scenery even at
//! Lighting Retail (a vertex's light has no shadow edge to show).
//!
//! The lights are ranked each frame by what their casters' shadows show on screen. A light holding a slot is kept until
//! another is clearly stronger, and a slot fades in and out, so nothing pops. A caster only counts for the (at most
//! four) lights its floor takes, so the ranking is linear in the characters. A slot whose view and casters' poses are
//! as last drawn is not drawn again.

use super::Gpu;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};

/// The most slots (Shadows High): a u16 mask on each actor names the slots it casts in.
pub const MAX_SLOTS: usize = 12;
/// The most characters drawn into one slot.
pub const CASTERS: usize = 8;
/// Each slot's map size in texels.
pub const SIZE: u32 = 512;
/// The most a shadow takes off its light's term (as the sun's).
const STRENGTH: f32 = super::worldshadow::STRENGTH;
/// How far past its range a light's map reaches (a caster lit at its edge).
const PAST: f32 = 2.0;
const NEAR: f32 = 0.25;
/// The widest half-angle a map covers (a light's casters outside it cast nothing from it), and the narrowest.
const MAX_HALF: f32 = 60.0 * std::f32::consts::PI / 180.0;
const MIN_HALF: f32 = 5.0 * std::f32::consts::PI / 180.0;
/// A new view is a little wider than its casters need, so they can move before it turns; it is kept until it no longer
/// holds them or is this much wider than needed.
const SLACK: f32 = 1.15;
const LOOSE: f32 = 1.5;
/// A held light or caster counts this much more than a new one.
const HOLD: f32 = 1.5;
/// Seconds a slot takes to fade in or out.
const FADE: f32 = 0.4;
/// The least light (retail's term at the caster, 1 = full) worth a shadow.
const LEAST: f32 = 0.02;
/// The light a character must take from a shadowed lamp to go without retail's shadow, and to stay without it.
const COVER: f32 = 0.15;
const UNCOVER: f32 = 0.1;
/// Casters considered for a slot before its cap and cone (the strongest lit).
const CONSIDERED: usize = 16;
/// Normal offset in map texels, for an actor's own surface.
const OFFSET_TEXELS: f32 = 1.5;

/// The slots at a level (config `shadows`: 0 Retail, 1 Low, 2 Medium, 3 High).
pub fn slots(level: u32) -> usize {
    match level {
        0 => 0,
        1 => 4,
        2 => 8,
        _ => MAX_SLOTS,
    }
}

/// A point light a shadow may fall from: its table slot, place, range, power (intensity x its colour's brightness;
/// 0 = unlit) and intensity (retail's weight for the silhouette's light, worldshadow::toward_light).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub slot: u32,
    pub pos: Vec3,
    pub range: f32,
    pub power: f32,
    pub intensity: f32,
}

impl Light {
    /// Its light `d` away (zone.wgsl point_lights' term, N.L aside), at most 1.
    fn at(&self, d: f32) -> f32 {
        if d >= self.range || self.power <= 0.0 {
            return 0.0;
        }
        let q = (d / self.range).powi(2);
        (self.power * (1.0 - q * q).powi(2) / (d * d).max(1.0)).min(1.0)
    }
}

/// A character that casts this frame: a sphere around it, the lights its floor takes (table slot + 1, 0 = none) and what
/// it was posed from (ActorGpu::pose_key).
#[derive(Clone, Copy, Debug)]
pub struct Caster {
    pub id: u32,
    pub centre: Vec3,
    pub radius: f32,
    pub lights: [u8; 4],
    pub pose: u64,
}

impl Caster {
    /// From its box's corners (with room for what sticks out of it: a weapon, a tail).
    pub fn new(id: u32, corners: &[Vec3; 8], lights: [u8; 4], pose: u64) -> Self {
        let centre = corners.iter().copied().sum::<Vec3>() / 8.0;
        let radius = corners.iter().map(|c| c.distance(centre)).fold(0.0, f32::max) * 1.2;
        Self { id, centre, radius, lights, pose }
    }

    /// The caster as seen from a light at `at`: its direction and the angle it takes; one around the light itself gives
    /// no direction, so it is looked straight down at (y is down).
    fn cone(&self, at: Vec3) -> (Vec3, f32) {
        let to = self.centre - at;
        let d = to.length();
        if d <= self.radius {
            return (Vec3::Y, MAX_HALF / SLACK);
        }
        (to / d, (self.radius / d).asin())
    }
}

/// A slot's view from its light: where it looks, the half-angle it covers and its matrix.
#[derive(Clone, Copy, Debug)]
struct View {
    at: Vec3,
    dir: Vec3,
    half: f32,
    far: f32,
    vp: Mat4,
}

impl View {
    fn new(at: Vec3, dir: Vec3, half: f32, range: f32) -> Self {
        let half = half.clamp(MIN_HALF, MAX_HALF);
        let up = if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let far = reach(range);
        let vp = glam::camera::rh::proj::directx::perspective(2.0 * half, 1.0, NEAR, far)
            * glam::camera::rh::view::look_at_mat4(at, at + dir, up);
        Self { at, dir, half, far, vp }
    }

    /// Whether a light's cones all lie inside it.
    fn holds(&self, at: Vec3, range: f32, cones: &[(Vec3, f32)]) -> bool {
        self.at == at && self.far == reach(range) && around(self.dir, cones) <= self.half
    }
}

/// A view's depth for a light's range, in steps (a flickering light's range moves).
fn reach(range: f32) -> f32 {
    (range.max(1.0) / 8.0).ceil() * 8.0 + PAST
}

/// The half-angle about `dir` that takes `cones` in.
fn around(dir: Vec3, cones: &[(Vec3, f32)]) -> f32 {
    cones.iter().map(|(u, a)| dir.dot(*u).clamp(-1.0, 1.0).acos() + a).fold(0.0, f32::max)
}

/// A slot's light, how far it has faded in, its view, its casters, and what its map was last drawn from.
struct Held {
    light: Light,
    wanted: bool,
    fade: f32,
    view: View,
    casters: Vec<u32>,
    key: u64,
    /// The map is to be drawn (render draws it and clears this).
    stale: AtomicBool,
}

/// The slots and what they hold from frame to frame.
#[derive(Default)]
pub struct Atlas {
    held: Vec<Option<Held>>,
    /// Each caster's slots this frame (bit per slot).
    masks: HashMap<u32, u16>,
    /// Characters whose shadow is a lamp's: retail's is not drawn.
    covered: HashSet<u32>,
}

impl Atlas {
    pub fn new(slots: usize) -> Self {
        Self { held: (0..slots.min(MAX_SLOTS)).map(|_| None).collect(), ..Default::default() }
    }

    /// The slots' lights and casters for this frame: `lights` ranked by what `casters` cast from them as seen from `eye`
    /// through `view_proj`, `dt` seconds on.
    pub fn update(&mut self, lights: &[Light], casters: &[Caster], eye: Vec3, view_proj: Mat4, dt: f32) {
        let mut by_slot = [None; super::LIGHTS];
        for (k, l) in lights.iter().enumerate().filter(|(_, l)| l.power > 0.0) {
            if let Some(s) = by_slot.get_mut(l.slot as usize) {
                *s = Some(k);
            }
        }
        // Each light's casters (index, the light it takes there, what that shows on screen).
        let mut cast: HashMap<usize, Vec<(usize, f32, f32)>> = HashMap::new();
        for (c, caster) in casters.iter().enumerate() {
            for (n, &s) in caster.lights.iter().enumerate() {
                if s == 0 || caster.lights[..n].contains(&s) {
                    continue;
                }
                let Some(k) = by_slot[s as usize - 1] else { continue };
                let e = lights[k].at(caster.centre.distance(lights[k].pos));
                if e >= LEAST {
                    let shows = e / caster.centre.distance_squared(eye).max(16.0);
                    cast.entry(k).or_default().push((c, e, shows));
                }
            }
        }
        let holds = |slot: u32| self.held.iter().flatten().any(|h| h.wanted && h.light.slot == slot);
        let mut ranked: Vec<(f32, usize)> = cast
            .iter()
            .filter(|(k, _)| in_view(view_proj, lights[**k].pos, lights[**k].range))
            .map(|(&k, list)| {
                let shows: f32 = list.iter().map(|c| c.2).sum();
                (shows * if holds(lights[k].slot) { HOLD } else { 1.0 }, k)
            })
            .collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(lights[a.1].slot.cmp(&lights[b.1].slot)));
        ranked.truncate(self.held.len());

        // The lights no longer wanted fade out where they are, and their slots come free.
        let step = dt.max(0.0) / FADE;
        for slot in &mut self.held {
            let Some(h) = slot else { continue };
            h.wanted = ranked.iter().any(|(_, k)| lights[*k].slot == h.light.slot);
            h.fade = (h.fade + if h.wanted { step } else { -step }).clamp(0.0, 1.0);
            if !h.wanted && h.fade <= 0.0 {
                *slot = None;
            }
        }
        for &(_, k) in &ranked {
            let l = lights[k];
            match self.held.iter_mut().flatten().find(|h| h.light.slot == l.slot) {
                Some(h) => h.light = l,
                None => {
                    let Some(free) = self.held.iter_mut().find(|s| s.is_none()) else { continue };
                    *free = Some(Held {
                        light: l,
                        wanted: true,
                        fade: step.min(1.0),
                        view: View::new(l.pos, Vec3::Y, MAX_HALF, l.range),
                        casters: Vec::new(),
                        key: 0,
                        stale: AtomicBool::new(true),
                    });
                }
            }
        }

        let index: HashMap<u32, usize> = casters.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
        self.masks.clear();
        let mut covered = HashSet::new();
        for (slot, h) in self.held.iter_mut().enumerate() {
            let Some(h) = h else { continue };
            let l = h.light;
            // Strongest lit first; a fading light keeps those it has.
            let mut list: Vec<(usize, f32)> = match by_slot[l.slot as usize].filter(|_| h.wanted) {
                Some(k) => cast.get(&k).map(|v| v.iter().map(|c| (c.0, c.1)).collect()).unwrap_or_default(),
                None => h.casters.iter().filter_map(|id| Some((*index.get(id)?, 1.0))).collect(),
            };
            let rank = |c: &(usize, f32)| c.1 * if h.casters.contains(&casters[c.0].id) { HOLD } else { 1.0 };
            if list.len() > CONSIDERED {
                list.select_nth_unstable_by(CONSIDERED, |a, b| rank(b).total_cmp(&rank(a)));
                list.truncate(CONSIDERED);
            }
            list.sort_by(|a, b| rank(b).total_cmp(&rank(a)).then(casters[a.0].id.cmp(&casters[b.0].id)));
            let (chosen, dir, half) = frame(l.pos, &list, casters);
            let cones: Vec<(Vec3, f32)> = chosen.iter().map(|c| casters[c.0].cone(l.pos)).collect();
            if !h.view.holds(l.pos, l.range, &cones) || h.view.half > LOOSE * half.max(MIN_HALF) {
                h.view = View::new(l.pos, dir, half * SLACK, l.range);
            }
            h.casters.clear();
            for &(c, e) in &chosen {
                let id = casters[c].id;
                h.casters.push(id);
                *self.masks.entry(id).or_default() |= 1 << slot;
                let least = if self.covered.contains(&id) { UNCOVER } else { COVER };
                if h.wanted && h.fade >= 0.5 && e >= least {
                    covered.insert(id);
                }
            }
            let mut key = std::hash::DefaultHasher::new();
            bytemuck::cast_slice::<f32, u32>(&h.view.vp.to_cols_array()).hash(&mut key);
            let mut posed: Vec<(u32, u64)> = chosen.iter().map(|c| (casters[c.0].id, casters[c.0].pose)).collect();
            posed.sort_unstable();
            posed.hash(&mut key);
            let key = key.finish();
            if key != h.key {
                h.key = key;
                h.stale.store(true, Ordering::Relaxed);
            }
        }
        self.covered = covered;
    }

    /// The slots in use.
    pub fn used(&self) -> usize {
        self.held.iter().flatten().count()
    }

    /// The slots a character casts in this frame (bit per slot).
    pub fn mask(&self, id: u32) -> u16 {
        self.masks.get(&id).copied().unwrap_or(0)
    }

    /// Whether a character's shadow is a lamp's this frame: it takes none of retail's.
    pub fn covers(&self, id: u32) -> bool {
        self.covered.contains(&id)
    }

    /// The slots whose map is to be drawn this frame (each once).
    fn take_stale(&self) -> Vec<usize> {
        let stale = |h: &Held| h.stale.swap(false, Ordering::Relaxed);
        self.held.iter().enumerate().filter(|(_, h)| h.as_ref().is_some_and(stale)).map(|(k, _)| k).collect()
    }

    /// The shaders' uniform.
    fn uniform(&self) -> LampShadowU {
        let mut u = LampShadowU::zeroed();
        for (k, h) in self.held.iter().enumerate() {
            let Some(h) = h else { continue };
            let s = h.light.slot as usize;
            u.slots[s / 16][s / 4 % 4] |= (k as u32 + 1) << (8 * (s % 4));
            u.vp[k] = h.view.vp.to_cols_array_2d();
            // A texel's size a unit from the light.
            let texel = 2.0 * h.view.half.tan() / SIZE as f32;
            u.info[k] = [OFFSET_TEXELS * texel, STRENGTH, h.fade, 0.0];
            u.misc[0] = 1.0;
        }
        u.misc[1] = 0.75 / SIZE as f32;
        u
    }
}

/// Which of `list` (strongest first) a light at `at` casts: one after another while all fit MAX_HALF, at most CASTERS;
/// with the direction and half-angle that take them in.
fn frame(at: Vec3, list: &[(usize, f32)], casters: &[Caster]) -> (Vec<(usize, f32)>, Vec3, f32) {
    let (mut chosen, mut cones) = (Vec::new(), Vec::new());
    let (mut dir, mut half) = (Vec3::Y, MIN_HALF);
    for &(c, e) in list {
        if chosen.len() == CASTERS {
            break;
        }
        cones.push(casters[c].cone(at));
        let d = cones.iter().map(|c| c.0).sum::<Vec3>().normalize_or(Vec3::Y);
        let a = around(d, &cones);
        // The first always casts: wider than the map only when the lamp hangs by its head.
        if a > MAX_HALF && !chosen.is_empty() {
            cones.pop();
            continue;
        }
        (dir, half) = (d, a);
        chosen.push((c, e));
    }
    (chosen, dir, half)
}

/// Whether a sphere may show through `m` (a depth 0..1 view-projection).
fn in_view(m: Mat4, centre: Vec3, radius: f32) -> bool {
    let (x, y, z, w) = (m.row(0), m.row(1), m.row(2), m.row(3));
    let out = |p: Vec4| p.dot(centre.extend(1.0)) < -radius * p.truncate().length();
    ![w + x, w - x, w + y, w - y, z, w - z].into_iter().any(out)
}

/// The zone shader's view (group 0 binding 5): the slot + 1 of each light of the table (a byte each, 0 = none); per slot
/// its matrix and info = (normal offset per unit from the light, strength, how far it has faded in, 0); misc = (1 with
/// any slot in use, the taps' spread in uv, 0, 0).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct LampShadowU {
    slots: [[u32; 4]; super::LIGHTS / 16],
    vp: [[[f32; 4]; 4]; MAX_SLOTS],
    info: [[f32; 4]; MAX_SLOTS],
    misc: [f32; 4],
}

/// The uniform with no slot in use (zeroed), bound while there are no lamp shadows and where they are not drawn
/// (portraits, mirrors, the depth passes).
pub fn uniform(device: &wgpu::Device) -> wgpu::Buffer {
    // Zeroed, as wgpu makes it.
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("lamp shadows"),
        size: std::mem::size_of::<LampShadowU>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// The maps (one array layer a slot), their matrices for the depth passes (group 3 of the silhouette layout, 256 bytes
/// apart), the zone shader's uniform, and what the slots hold. Made with Shadows above Retail.
pub struct LampShadows {
    pub atlas: Atlas,
    layers: Vec<wgpu::TextureView>,
    pub array: wgpu::TextureView,
    pub uniform: wgpu::Buffer,
    matrices: wgpu::Buffer,
    matrix_group: wgpu::BindGroup,
}

impl LampShadows {
    pub fn new(gpu: &Gpu, sil_layout: &wgpu::BindGroupLayout, level: u32) -> Self {
        let device = &gpu.device;
        let n = slots(level).max(1) as u32;
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lamp shadow maps"),
            size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: n },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let layers = (0..n)
            .map(|l| {
                tex.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: l,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let array = tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let matrices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lamp shadow matrices"),
            size: 256 * n as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let matrix_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lamp shadow matrices"),
            layout: sil_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &matrices,
                    offset: 0,
                    size: wgpu::BufferSize::new(64),
                }),
            }],
        });
        Self { atlas: Atlas::new(slots(level)), layers, array, uniform: uniform(device), matrices, matrix_group }
    }

    pub fn slots(&self) -> usize {
        self.atlas.held.len()
    }

    /// Writes the uniform for this frame, and starts each depth pass `draw` fills: `draw(pass, slot)`, its groups 0 and
    /// the pipeline the caller's, group 3 the slot's matrix.
    pub fn draw(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        mut draw: impl FnMut(&mut wgpu::RenderPass<'_>, usize),
    ) {
        super::Put::put(&gpu.queue, &self.uniform, 0, bytemuck::bytes_of(&self.atlas.uniform()));
        for k in self.atlas.take_stale() {
            let Some(h) = &self.atlas.held[k] else { continue };
            let m = h.view.vp.to_cols_array();
            super::Put::put(&gpu.queue, &self.matrices, 256 * k as u64, bytemuck::cast_slice(&m));
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lamp shadow depth"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.layers[k],
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(3, &self.matrix_group, &[256 * k as u32]);
            draw(&mut pass, k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Vec3 = Vec3::new(0.0, -3.0, 12.0);

    /// A view of everything near the origin.
    fn vp() -> Mat4 {
        glam::camera::rh::proj::directx::perspective(1.5, 1.6, 0.1, 500.0)
            * glam::camera::rh::view::look_at_mat4(EYE, Vec3::ZERO, Vec3::NEG_Y)
    }

    fn light(slot: u32, x: f32, power: f32) -> Light {
        Light { slot, pos: Vec3::new(x, -4.0, 0.0), range: 12.0, power, intensity: power }
    }

    fn caster(id: u32, x: f32, z: f32, lights: [u8; 4]) -> Caster {
        Caster { id, centre: Vec3::new(x, -0.9, z), radius: 1.2, lights, pose: id as u64 }
    }

    fn slots_of(a: &Atlas) -> Vec<u32> {
        let mut s: Vec<u32> = a.held.iter().flatten().filter(|h| h.wanted).map(|h| h.light.slot).collect();
        s.sort_unstable();
        s
    }

    fn inside(m: Mat4, p: Vec3) -> bool {
        let c = m * p.extend(1.0);
        let q = c.truncate() / c.w;
        c.w > 0.0 && q.x.abs() < 1.0 && q.y.abs() < 1.0 && (0.0..1.0).contains(&q.z)
    }

    /// Sixty lights with a hundred characters around each, one crowd: the draws stay within the slots times the cap.
    #[test]
    fn crowd_draws_are_capped() {
        let lights: Vec<Light> = (0..60).map(|k| light(k, k as f32 * 0.2 - 6.0, 20.0)).collect();
        let casters: Vec<Caster> = (0..100u32)
            .map(|k| {
                let l = [0, 15, 30, 45].map(|o| ((k + o) % 60 + 1) as u8);
                caster(k, (k % 10) as f32 - 5.0, (k / 10) as f32 - 5.0, l)
            })
            .collect();
        for level in 1..=3 {
            let mut a = Atlas::new(slots(level));
            a.update(&lights, &casters, EYE, vp(), 1.0);
            assert_eq!(a.held.iter().flatten().count(), slots(level));
            let draws: u32 = casters.iter().map(|c| a.mask(c.id).count_ones()).sum();
            assert!(draws as usize <= slots(level) * CASTERS, "level {level}: {draws}");
            assert!(a.held.iter().flatten().all(|h| !h.casters.is_empty() && h.casters.len() <= CASTERS));
        }
        assert_eq!(slots(0), 0);
        let mut off = Atlas::new(0);
        off.update(&lights, &casters, EYE, vp(), 1.0);
        assert!(off.uniform().misc[0] == 0.0 && casters.iter().all(|c| off.mask(c.id) == 0));
    }

    /// Only lit lights a caster's floor takes, in reach and in view, hold slots.
    #[test]
    fn lights_need_a_lit_caster_in_view() {
        let lights = [
            light(0, 2.0, 20.0),
            light(1, -2.0, 0.0),
            light(2, 60.0, 20.0),
            light(3, 1.0, 20.0),
            Light { pos: EYE + Vec3::Z * 60.0, ..light(4, 0.0, 20.0) },
        ];
        let mut behind = caster(9, 0.0, 0.0, [5, 0, 0, 0]);
        behind.centre = EYE + Vec3::new(0.0, 3.0, 60.0);
        let mut a = Atlas::new(4);
        a.update(&lights, &[caster(8, 0.0, 0.0, [1, 2, 3, 1]), behind], EYE, vp(), 1.0);
        assert_eq!(slots_of(&a), [0]);
        assert_eq!((a.mask(8), a.mask(9)), (1, 0));
    }

    /// A held light keeps its slot against one a little stronger, not against one much stronger; the slot fades out
    /// before the new light takes it.
    #[test]
    fn slots_hold_and_fade() {
        let c = [caster(1, 0.0, 0.0, [1, 2, 0, 0])];
        let mut a = Atlas::new(1);
        a.update(&[light(0, 3.0, 5.0), light(1, -3.0, 4.0)], &c, EYE, vp(), FADE / 2.0);
        assert_eq!(slots_of(&a), [0]);
        assert!((a.held[0].as_ref().unwrap().fade - 0.5).abs() < 1e-3);
        a.update(&[light(0, 3.0, 5.0), light(1, -3.0, 6.0)], &c, EYE, vp(), FADE);
        assert_eq!(slots_of(&a), [0]);
        let much = [light(0, 3.0, 3.0), light(1, -3.0, 9.0)];
        a.update(&much, &c, EYE, vp(), FADE * 0.5);
        let h = a.held[0].as_ref().unwrap();
        assert!(h.light.slot == 0 && !h.wanted && (h.fade - 0.5).abs() < 1e-3 && a.mask(1) == 1);
        a.update(&much, &c, EYE, vp(), FADE * 0.6);
        assert_eq!(slots_of(&a), [1]);
    }

    /// The map takes in every caster it names; one on the other side of a low lamp is left out, not both.
    #[test]
    fn view_holds_its_casters() {
        let l = [Light { pos: Vec3::new(0.0, -2.5, 0.0), ..light(0, 0.0, 20.0) }];
        let c =
            [caster(1, 3.0, 0.5, [1, 0, 0, 0]), caster(2, 4.0, -1.0, [1, 0, 0, 0]), caster(3, -5.0, 0.0, [1, 0, 0, 0])];
        let mut a = Atlas::new(4);
        a.update(&l, &c, EYE, vp(), 1.0);
        let h = a.held[0].as_ref().unwrap();
        assert_eq!(h.casters, [1, 2]);
        assert!(h.view.half <= MAX_HALF);
        assert!(c[..2].iter().all(|c| inside(h.view.vp, c.centre)));
        assert_eq!(c.map(|c| a.mask(c.id)), [1, 1, 0]);
        // Right over a character's head: it looks down at it.
        let mut a = Atlas::new(4);
        a.update(&l, &[caster(1, 0.0, 0.0, [1, 0, 0, 0])], EYE, vp(), 1.0);
        assert!(inside(a.held[0].as_ref().unwrap().view.vp, Vec3::new(0.0, -0.9, 0.0)));
    }

    /// A map is drawn again when a caster's pose changes, a caster comes or goes, or the view has to turn; not else.
    #[test]
    fn still_maps_are_kept() {
        let l = [light(0, 2.0, 20.0)];
        let mut c = vec![caster(1, 0.0, 0.0, [1, 0, 0, 0])];
        let mut a = Atlas::new(4);
        let run = |a: &mut Atlas, c: &[Caster]| {
            a.update(&l, c, EYE, vp(), 0.016);
            a.take_stale()
        };
        assert_eq!(run(&mut a, &c), [0]);
        assert_eq!(run(&mut a, &c), [0usize; 0]);
        c[0].pose = 7;
        assert_eq!(run(&mut a, &c), [0]);
        c.push(caster(2, 1.0, 0.0, [1, 0, 0, 0]));
        assert_eq!(run(&mut a, &c), [0]);
        assert_eq!(run(&mut a, &c), [0usize; 0]);
        // A little step keeps the view (the pose changes with it in play).
        let vp0 = a.held[0].as_ref().unwrap().view.vp;
        c[0].centre.x += 0.02;
        run(&mut a, &c);
        assert_eq!(a.held[0].as_ref().unwrap().view.vp, vp0);
    }

    /// Retail's shadow goes only once the lamp's has faded in and the character is well lit by it.
    #[test]
    fn covered_once_faded_in_and_lit() {
        let l = [light(0, 2.0, 20.0)];
        let c = [caster(1, 0.0, 0.0, [1, 0, 0, 0]), caster(2, 13.2, 0.0, [1, 0, 0, 0])];
        let mut a = Atlas::new(4);
        a.update(&l, &c, EYE, vp(), FADE * 0.4);
        assert!(!a.covers(1));
        a.update(&l, &c, EYE, vp(), FADE);
        assert!(a.covers(1) && !a.covers(2));
        a.update(&l, &[], EYE, vp(), 0.01);
        assert!(!a.covers(1));
    }

    /// The uniform names a light's slot by a byte per light.
    #[test]
    fn uniform_names_the_slots() {
        let l = [light(37, 2.0, 20.0), light(255 - 1, -2.0, 20.0)];
        let mut a = Atlas::new(4);
        a.update(&l, &[caster(1, 0.0, 0.0, [38, 255, 0, 0])], EYE, vp(), 1.0);
        let u = a.uniform();
        let of = |s: usize| u.slots[s / 16][s / 4 % 4] >> (8 * (s % 4)) & 0xff;
        let k = of(37) as usize;
        assert!(k != 0 && a.held[k - 1].as_ref().unwrap().light.slot == 37 && of(254) != 0 && of(36) == 0);
        assert!(u.misc[0] == 1.0 && u.info[k - 1][2] == 1.0);
    }

    /// The zone shader parses and validates (no GPU needed).
    #[test]
    fn zone_shader_is_valid() {
        let m = wgpu::naga::front::wgsl::parse_str(include_str!("zone.wgsl")).expect("parse");
        wgpu::naga::valid::Validator::new(Default::default(), wgpu::naga::valid::Capabilities::all())
            .validate(&m)
            .expect("valid");
    }
}
