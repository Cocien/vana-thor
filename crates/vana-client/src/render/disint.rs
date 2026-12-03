//! PS2 Accuracy's disintegrate. Some effects break a model apart: the Shadow Lord's change of form (ROM 16/98),
//! Eald'Narche's, Kam'lanaut's and Selh'teus's. Their elements sweep over the body, each marking a sphere with
//! update op 0x65 (fx `dis_spheres`). The PC's interpreter sends that op to its no-op case, so the body stays whole;
//! on the PS2 each body triangle with a corner inside a sphere flies off as a tumbling piece (portfix's reading).
//!
//! An actor that gets spheres draws from its own copy of the model's corners. Each frame, after the GPU posing,
//! disint.wgsl takes the triangles inside that frame's spheres: their world corners go to the triangle state and
//! their corners in the copy collapse, so every pass (shadows and silhouettes too) drops them. vs_dis_piece then
//! draws the pieces from the model's own corners (texture coordinates, materials) and that state: depth tested, no
//! depth write, no blending. From its first sphere the body draws one depth step nearer (not under a shine overlay,
//! whose pass must meet its depth), so a second form in the same pose shows only through its holes, as on the PS2.
//! With no sphere for 3 seconds it gets its body back.
//!
//! Ours, not the PS2's: pieces are lit by the actor's lights each frame with their turned normals (the PS2 keeps
//! the colours lit when they broke off); the mesh splits into the PC model's triangles; the 3 second hold is
//! portfix's. The take also counts the triangles each actor lost and keeps the centres of four, read back for the
//! smoke (fx `dis_bursts`).

use super::{Gpu, Put, SkinMesh};
use std::time::Instant;

/// Spheres a disintegrating actor takes in one frame (the rest are left out).
const MAX_SPHERES: usize = 64;
/// Disintegrating actors taking triangles in one frame (the rest wait until one stops).
const MAX_JOBS: usize = 8;
/// The compute uniform's stride (dynamic offset): the spheres, then three vec4s.
const U_STRIDE: u64 = 1280;
const U_SIZE: u64 = (MAX_SPHERES as u64 + 3) * 16;
/// The clock wraps here, so an f32 keeps it to the half millisecond.
const CLOCK_WRAP: f64 = 4096.0;
/// disint.wgsl's Hits: a count, then four centres.
const HIT_BYTES: u64 = 80;
/// A triangle's state: 8 vec4s.
const TRI_BYTES: u64 = 128;
/// A piece's life (mt00's 40 ticks).
const PIECE_SECS: f32 = 40.0 / 60.0;
/// Seconds without a sphere before the body comes back.
const HOLD_SECS: f32 = 3.0;
/// mt00's tumble rates (op 0x0c, radians a tick) and rise drift (op 0x03), each scaled by a random -1..1 per 30 Hz
/// frame and shared by that frame's pieces.
const SPIN: [f32; 3] = [0.0314, 0.0332, 0.0332];
const DRIFT: f32 = 0.003;

/// A disintegrating actor's GPU side.
#[derive(Clone)]
pub struct State {
    /// Its own copy of the model's corners (drawn from while it lasts) and the model's.
    own: wgpu::Buffer,
    pub shared: wgpu::Buffer,
    pub tris: wgpu::Buffer,
    ntri: u32,
    /// The clock at its last sphere.
    last: f32,
}

impl State {
    /// Pieces may still be in the air.
    pub fn pieces(&self, now: f32) -> bool {
        since(now, self.last) < PIECE_SECS + 0.1
    }
}

/// Seconds from `then` to `now` across the clock's wrap.
fn since(now: f32, then: f32) -> f32 {
    (now - then).rem_euclid(CLOCK_WRAP as f32)
}

/// Triangles an actor lost in one frame and the centres of up to four of them (world).
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub id: u32,
    pub n: u32,
    pub at: Vec<[f32; 3]>,
}

struct Job {
    id: u32,
    own: wgpu::Buffer,
    tris: wgpu::Buffer,
    ntri: u32,
    offset: u32,
    data: Vec<f32>,
}

struct Pipes {
    take_layout: wgpu::BindGroupLayout,
    take: wgpu::ComputePipeline,
    uniform: wgpu::Buffer,
    pub piece_layout: wgpu::BindGroupLayout,
    pub piece: wgpu::RenderPipeline,
    pub near: wgpu::RenderPipeline,
    pub clock: wgpu::Buffer,
    /// Triangles each job took this frame and the centres of the first four (HIT_BYTES each), for the smoke (fx
    /// `dis_hits`).
    hits: wgpu::Buffer,
}

/// A copy of the hit counts on its way back: the actors in job order; free (0), copied (1) or mapping (2).
struct Back {
    buf: wgpu::Buffer,
    ids: Vec<u32>,
    state: u8,
    /// The map's outcome: 0 waiting, 1 mapped, 2 failed (the copy is dropped).
    ready: std::sync::Arc<std::sync::atomic::AtomicU8>,
}

/// What a pipeline needs from the zone renderer.
pub struct Zone<'a> {
    pub shader: &'a wgpu::ShaderModule,
    pub globals: &'a wgpu::BindGroupLayout,
    pub texture: &'a wgpu::BindGroupLayout,
    pub pose: &'a wgpu::BindGroupLayout,
    pub gear: &'a wgpu::BindGroupLayout,
    pub color: wgpu::TextureFormat,
    pub skin_buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
}

pub struct Disint {
    start: Instant,
    rng: u32,
    frame30: u64,
    spin: [f32; 4],
    jobs: Vec<Job>,
    pipes: Option<Pipes>,
    backs: Vec<Back>,
}

impl Default for Disint {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            rng: 0x9e37_79b9,
            frame30: u64::MAX,
            spin: [0.0; 4],
            jobs: Vec::new(),
            pipes: None,
            backs: Vec::new(),
        }
    }
}

fn storage(binding: u32, vis: wgpu::ShaderStages, read_only: bool, dynamic: Option<u64>) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: dynamic.is_some(),
            min_binding_size: dynamic.and_then(wgpu::BufferSize::new),
        },
        count: None,
    }
}

fn uniform(binding: u32, vis: wgpu::ShaderStages, dynamic: Option<u64>) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic.is_some(),
            min_binding_size: dynamic.and_then(wgpu::BufferSize::new),
        },
        count: None,
    }
}

fn whole(b: &wgpu::Buffer) -> wgpu::BindingResource<'_> {
    b.as_entire_binding()
}

fn sized(b: &wgpu::Buffer, size: u64) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: b, offset: 0, size: wgpu::BufferSize::new(size) })
}

impl Pipes {
    fn new(device: &wgpu::Device, z: &Zone, pose_binding: u64) -> Self {
        use wgpu::ShaderStages as S;
        let take_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("disintegrate take"),
            entries: &[
                storage(0, S::COMPUTE, true, Some(pose_binding)),
                storage(1, S::COMPUTE, false, None),
                storage(2, S::COMPUTE, false, None),
                uniform(3, S::COMPUTE, Some(U_SIZE)),
                storage(4, S::COMPUTE, false, None),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("disintegrate"),
            source: wgpu::ShaderSource::Wgsl(include_str!("disint.wgsl").into()),
        });
        let take = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("disintegrate take"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("disintegrate take"),
                bind_group_layouts: &[Some(&take_layout)],
                immediate_size: 0,
            })),
            module: &module,
            entry_point: Some("cs_dis_take"),
            compilation_options: Default::default(),
            cache: None,
        });
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("disintegrate take"),
            size: U_STRIDE * MAX_JOBS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let piece_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("disintegrate pieces"),
            entries: &[
                storage(0, S::VERTEX, true, Some(pose_binding)),
                storage(3, S::VERTEX, true, None),
                uniform(4, S::VERTEX, None),
            ],
        });
        let render = |label: &str, entry: &str, group2: &wgpu::BindGroupLayout, write: bool, bias: i32| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(label),
                    bind_group_layouts: &[Some(z.globals), Some(z.texture), Some(group2), Some(z.gear)],
                    immediate_size: 0,
                })),
                vertex: wgpu::VertexState {
                    module: z.shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    buffers: z.skin_buffers,
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: super::DEPTH_FORMAT,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState { constant: bias, slope_scale: 0.0, clamp: 0.0 },
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: z.shader,
                    entry_point: Some("fs_skin"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: z.color,
                        blend: write.then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // The PS2's piece pass: no depth write, no blending. The body: skin_pipeline one depth step nearer.
        let piece = render("disintegrate pieces", "vs_dis_piece", &piece_layout, false, 0);
        let near = render("disintegrating actor", "vs_skinned", z.pose, true, -1);
        let clock = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("disintegrate clock"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hits = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("disintegrate hits"),
            size: HIT_BYTES * MAX_JOBS as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { take_layout, take, uniform: uniform_buf, piece_layout, piece, near, clock, hits }
    }
}

impl Disint {
    /// The pieces' clock: seconds since start-up, wrapped (a piece born before the wrap vanishes at it).
    pub fn now(&self) -> f32 {
        (self.start.elapsed().as_secs_f64() % CLOCK_WRAP) as f32
    }

    fn rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.rng >> 8) as f32 / 16_777_216.0
    }

    /// The pipelines, made the first time an actor disintegrates.
    fn pipes(&mut self, gpu: &Gpu, z: &Zone, pose_binding: u64) -> &Pipes {
        self.pipes.get_or_insert_with(|| Pipes::new(&gpu.device, z, pose_binding))
    }

    /// The pass pipelines once made: the pieces, the nearer body, the pieces' group 2 layout and clock.
    pub fn draw_pipes(
        &self,
    ) -> Option<(&wgpu::RenderPipeline, &wgpu::RenderPipeline, &wgpu::BindGroupLayout, &wgpu::Buffer)> {
        self.pipes.as_ref().map(|p| (&p.piece, &p.near, &p.piece_layout, &p.clock))
    }

    /// An actor posed this frame (`id`; `vertices` its corners, `mesh` its model's) with this frame's spheres: its
    /// state made, kept or let go (the model's corners back in `vertices`), and its take queued.
    #[allow(clippy::too_many_arguments)]
    pub fn actor(
        &mut self,
        gpu: &Gpu,
        id: u32,
        z: &Zone,
        pose_binding: u64,
        state: &mut Option<State>,
        vertices: &mut wgpu::Buffer,
        offset: u32,
        mesh: impl FnOnce() -> std::sync::Arc<SkinMesh>,
        spheres: &[[f32; 4]],
    ) {
        let now = self.now();
        if state.is_none() {
            if spheres.is_empty() {
                return;
            }
            self.pipes(gpu, z, pose_binding);
            let mesh = mesh();
            let own = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("disintegrating actor"),
                size: (std::mem::size_of_val(mesh.verts.as_slice()) as u64).max(4),
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            gpu.queue.put(&own, 0, bytemuck::cast_slice(&mesh.verts));
            let ntri = (mesh.verts.len() / 3) as u32;
            // Zeroed: no triangle taken.
            let tris = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("disintegrate triangles"),
                size: (ntri as u64 * TRI_BYTES).max(TRI_BYTES),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            *state = Some(State { own: own.clone(), shared: vertices.clone(), tris, ntri, last: now });
            *vertices = own;
        }
        let Some(st) = state.as_mut() else { return };
        if spheres.is_empty() {
            if since(now, st.last) > HOLD_SECS {
                *vertices = st.shared.clone();
                *state = None;
            }
            return;
        }
        st.last = now;
        if self.jobs.len() >= MAX_JOBS || st.ntri == 0 {
            return;
        }
        let frame = (now * 30.0) as u64;
        if frame != self.frame30 {
            self.frame30 = frame;
            for k in 0..3 {
                self.spin[k] = SPIN[k] * (self.rand() * 2.0 - 1.0);
            }
            self.spin[3] = DRIFT * (self.rand() * 2.0 - 1.0);
        }
        let n = spheres.len().min(MAX_SPHERES);
        let mut data = vec![0.0f32; (U_SIZE / 4) as usize];
        data[..4 * n].copy_from_slice(spheres[..n].as_flattened());
        let at = 4 * MAX_SPHERES;
        data[at] = f32::from_bits(n as u32);
        data[at + 1] = f32::from_bits(st.ntri);
        data[at + 2] = f32::from_bits(self.jobs.len() as u32);
        data[at + 4] = now;
        data[at + 5] = self.spin[3];
        data[at + 8..at + 11].copy_from_slice(&self.spin[..3]);
        self.jobs.push(Job { id, own: st.own.clone(), tris: st.tris.clone(), ntri: st.ntri, offset, data });
    }

    /// This frame's takes, after the GPU posing filled `poses`.
    pub fn dispatch(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, poses: &wgpu::Buffer, pose_binding: u64) {
        if self.jobs.is_empty() {
            return;
        }
        let Some(p) = self.pipes.as_ref() else {
            self.jobs.clear();
            return;
        };
        encoder.clear_buffer(&p.hits, 0, None);
        let ids: Vec<u32> = self.jobs.iter().map(|j| j.id).collect();
        let mut pass = encoder
            .begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("disintegrate"), timestamp_writes: None });
        pass.set_pipeline(&p.take);
        for (i, j) in self.jobs.drain(..).enumerate() {
            let off = i as u64 * U_STRIDE;
            gpu.queue.put(&p.uniform, off, bytemuck::cast_slice(&j.data));
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("disintegrate take"),
                layout: &p.take_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: sized(poses, pose_binding) },
                    wgpu::BindGroupEntry { binding: 1, resource: whole(&j.own) },
                    wgpu::BindGroupEntry { binding: 2, resource: whole(&j.tris) },
                    wgpu::BindGroupEntry { binding: 3, resource: sized(&p.uniform, U_SIZE) },
                    wgpu::BindGroupEntry { binding: 4, resource: whole(&p.hits) },
                ],
            });
            pass.set_bind_group(0, &group, &[j.offset, off as u32]);
            pass.dispatch_workgroups(j.ntri.div_ceil(64), 1, 1);
        }
        drop(pass);
        // The counts back for the smoke: a free copy, or none this frame (three on the way at most).
        let free = match self.backs.iter().position(|b| b.state == 0) {
            Some(i) => i,
            None if self.backs.len() < 3 => {
                self.backs.push(Back {
                    buf: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("disintegrate hits back"),
                        size: HIT_BYTES * MAX_JOBS as u64,
                        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }),
                    ids: Vec::new(),
                    state: 0,
                    ready: Default::default(),
                });
                self.backs.len() - 1
            }
            None => return,
        };
        let b = &mut self.backs[free];
        encoder.copy_buffer_to_buffer(&p.hits, 0, &b.buf, 0, HIT_BYTES * MAX_JOBS as u64);
        (b.ids, b.state) = (ids, 1);
    }

    /// Triangles each actor lost, as (actor, count, the centres of up to four), from the copies the GPU has finished;
    /// the copies made in the last frame start their way back.
    pub fn take_hits(&mut self) -> Vec<Hit> {
        use std::sync::atomic::Ordering;
        let mut out = Vec::new();
        for b in &mut self.backs {
            match b.state {
                1 => {
                    b.state = 2;
                    b.ready.store(0, Ordering::Release);
                    let ready = b.ready.clone();
                    b.buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                        ready.store(if r.is_ok() { 1 } else { 2 }, Ordering::Release)
                    });
                }
                2 if b.ready.load(Ordering::Acquire) == 2 => b.state = 0,
                2 if b.ready.load(Ordering::Acquire) == 1 => {
                    {
                        let data = b.buf.slice(..).get_mapped_range().expect("a mapped hits copy");
                        let words: &[f32] = bytemuck::cast_slice(&data);
                        for (id, h) in b.ids.iter().zip(words.chunks(HIT_BYTES as usize / 4)) {
                            let n = h[0].to_bits();
                            let at =
                                (0..n.min(4) as usize).map(|k| [h[4 + 4 * k], h[5 + 4 * k], h[6 + 4 * k]]).collect();
                            if n > 0 {
                                out.push(Hit { id: *id, n, at });
                            }
                        }
                    }
                    b.buf.unmap();
                    b.state = 0;
                }
                _ => {}
            }
        }
        out
    }

    /// The pieces' group 2: the poses, the actor's triangles, the clock.
    pub fn piece_group(
        &self,
        gpu: &Gpu,
        layout: &wgpu::BindGroupLayout,
        poses: &wgpu::Buffer,
        pose_binding: u64,
        st: &State,
        clock: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("disintegrate pieces"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: sized(poses, pose_binding) },
                wgpu::BindGroupEntry { binding: 3, resource: whole(&st.tris) },
                wgpu::BindGroupEntry { binding: 4, resource: whole(clock) },
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{POSE_BINDING, POSE_HEAD, SkinVertex};

    #[test]
    fn uniform_fits_its_stride() {
        assert!(U_SIZE <= U_STRIDE && U_STRIDE.is_multiple_of(256));
        // disint.wgsl's DisU: 64 spheres, info, clock, spin.
        assert_eq!(U_SIZE, 64 * 16 + 48);
    }

    fn read(gpu: &Gpu, b: &wgpu::Buffer) -> Vec<f32> {
        let out = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: b.size(),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(b, 0, &out, 0, b.size());
        gpu.queue.submit([enc.finish()]);
        out.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        bytemuck::cast_slice(&out.slice(..).get_mapped_range().unwrap()).to_vec()
    }

    /// Two triangles on an actor at x = 10; a sphere round the first takes it alone: its world corners kept, its
    /// corners in the copy collapsed, the second untouched.
    #[test]
    fn a_sphere_takes_the_triangles_inside_it() {
        let Ok(gpu) = Gpu::headless() else { return };
        let p = gpu.pipes.zone(wgpu::TextureFormat::Rgba8Unorm);
        let skin_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SkinVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x3, 4 => Uint32x2, 5 => Float32x2, 6 => Float32x2, 7 => Float32x2, 8 => Uint32],
        })];
        let z = Zone {
            shader: &p.shader,
            globals: &p.globals_layout,
            texture: &p.texture_layout,
            pose: &p.pose_layout,
            gear: &p.gear_shine_layout,
            color: wgpu::TextureFormat::Rgba8Unorm,
            skin_buffers: &skin_buffers,
        };
        let corner = |x: f32, y: f32| SkinVertex {
            p0: [x, y, 0.0],
            n0: [0.0, 0.0, 1.0],
            bones: [0, 1],
            w: [1.0, 0.0],
            ..bytemuck::Zeroable::zeroed()
        };
        let verts = vec![
            corner(0.0, 0.0),
            corner(0.2, 0.0),
            corner(0.0, 0.2),
            corner(3.0, 0.0),
            corner(3.2, 0.0),
            corner(3.0, 0.2),
        ];
        let mesh = std::sync::Arc::new(SkinMesh { verts, groups: Vec::new(), bones: 1, cloth: 0, sim: None });
        let mut pose = vec![[0.0f32; 4]; (POSE_BINDING / 16) as usize];
        pose[..4].copy_from_slice(&glam::Mat4::from_translation(glam::Vec3::new(10.0, 0.0, 0.0)).to_cols_array_2d());
        for b in 0..2 {
            pose[POSE_HEAD + 3 * b] = [0.0, 0.0, 0.0, 1.0];
            pose[POSE_HEAD + 2 + 3 * b] = [1.0, 1.0, 1.0, 0.0];
        }
        let poses = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: POSE_BINDING,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.put(&poses, 0, bytemuck::cast_slice(&pose));
        let mut vertices = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 4,
            usage: wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        });
        let shared = vertices.clone();
        let mut d = Disint::default();
        let mut state = None;
        d.actor(&gpu, 7, &z, POSE_BINDING, &mut state, &mut vertices, 0, || mesh.clone(), &[[10.05, 0.05, 0.0, 0.5]]);
        let st = state.as_ref().expect("a state");
        assert!(vertices != shared, "the actor draws from its own copy");
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        d.dispatch(&gpu, &mut enc, &poses, POSE_BINDING);
        gpu.queue.submit([enc.finish()]);
        let tris = read(&gpu, &st.tris);
        assert_eq!(tris[0], 1.0, "the first is taken");
        assert_eq!(tris[32], 0.0, "the second is not");
        assert_eq!(&tris[4..7], &[10.0, 0.0, 0.0]);
        assert_eq!(&tris[8..11], &[10.2, 0.0, 0.0]);
        assert_eq!(&tris[16..19], &[0.0, 0.0, 1.0]);
        let own = read(&gpu, &st.own);
        let words = std::mem::size_of::<SkinVertex>() / 4;
        assert!(own[..3 * words].chunks(words).all(|c| c[..12].iter().all(|&v| v == 0.0) && c[14] == 0.0));
        assert_eq!(&own[3 * words..3 * words + 3], &[3.0, 0.0, 0.0]);
        assert_eq!(own[3 * words + 14], 1.0);
        // The count comes back for the smoke: the copy starts its way back, then is read.
        assert!(d.take_hits().is_empty());
        gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        let h = d.take_hits();
        assert!(h.len() == 1 && h[0].id == 7 && h[0].n == 1 && h[0].at.len() == 1);
        let want = [30.2 / 3.0, 0.2 / 3.0, 0.0];
        assert!(h[0].at[0].iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-5), "{:?}", h[0].at);
        // Pieces in the air for 40 ticks after the last sphere, across the clock's wrap too (by the clock, not the
        // wall: a software GPU takes seconds over this test).
        let last = st.last;
        assert!(st.pieces(last + 0.5) && !st.pieces(last + 1.0));
        let wrapped = State { last: CLOCK_WRAP as f32 - 0.25, ..st.clone() };
        assert!(wrapped.pieces(0.25) && !wrapped.pieces(1.0));
    }
}
