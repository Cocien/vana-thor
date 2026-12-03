// PS2 Accuracy's disintegrate (render/disint.rs): a disintegrating actor's triangles with a corner inside one of this
// frame's spheres are taken. Each taken triangle keeps its world corners and normals for its piece (vs_dis_piece in
// zone.wgsl) and its corners in the actor's own vertex copy collapse onto one point, so every pass drops it.

struct DisU {
    // World centre and radius.
    spheres: array<vec4<f32>, 64>,
    // Spheres, triangles, the job's slot in `hits`.
    info: vec4<u32>,
    // The clock (seconds), this 30 Hz frame's rise drift.
    clock: vec4<f32>,
    // This 30 Hz frame's tumble rates (radians a tick).
    spin: vec4<f32>,
};

@group(0) @binding(0) var<storage, read> pose: array<vec4<f32>>;
// The actor's own SkinVertex copy (render::SkinVertex, 21 words a corner).
@group(0) @binding(1) var<storage, read_write> verts: array<u32>;
// 8 vec4s a triangle: (taken, born, drift, 0), the world corners, the world normals, the tumble rates.
@group(0) @binding(2) var<storage, read_write> tris: array<vec4<f32>>;
@group(0) @binding(3) var<uniform> du: DisU;
// Triangles each job took this frame (info.z its slot) and the centres of its first four, read back for the smoke.
struct Hits {
    n: atomic<u32>,
    at: array<vec4<f32>, 4>,
};
@group(0) @binding(4) var<storage, read_write> hits: array<Hits>;

const STRIDE: u32 = 21u;

fn qrot(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

fn v3(at: u32) -> vec3<f32> {
    return vec3<f32>(bitcast<f32>(verts[at]), bitcast<f32>(verts[at + 1u]), bitcast<f32>(verts[at + 2u]));
}

struct Corner {
    p: vec3<f32>,
    n: vec3<f32>,
};

// As zone.wgsl skin(): the corner's world position and normal.
fn corner(i: u32) -> Corner {
    let o = i * STRIDE;
    let a = 7u + 3u * verts[o + 12u];
    let b = 7u + 3u * verts[o + 13u];
    let w = vec2<f32>(bitcast<f32>(verts[o + 14u]), bitcast<f32>(verts[o + 15u]));
    var p = qrot(pose[a], pose[a + 2u].xyz * v3(o)) + pose[a + 1u].xyz * w.x
        + qrot(pose[b], pose[b + 2u].xyz * v3(o + 6u)) + pose[b + 1u].xyz * w.y;
    var n = qrot(pose[a], v3(o + 3u)) + qrot(pose[b], v3(o + 9u));
    let cloth = verts[o + 20u];
    let c = cloth & 0x7fffffffu;
    if (c != 0u) {
        if ((cloth & 0x80000000u) != 0u && pose[c].w == 1.0) {
            p = pose[c].xyz;
        }
        if (pose[c + 1u].w == 1.0) {
            n = pose[c + 1u].xyz;
        }
    }
    let model = mat4x4<f32>(pose[0], pose[1], pose[2], pose[3]);
    var out: Corner;
    out.p = (model * vec4<f32>(p, 1.0)).xyz;
    let wn = (model * vec4<f32>(n, 0.0)).xyz;
    let len = length(wn);
    out.n = select(vec3<f32>(0.0), wn / len, len > 1e-12);
    return out;
}

fn inside(p: vec3<f32>) -> bool {
    for (var s = 0u; s < du.info.x; s = s + 1u) {
        let d = p - du.spheres[s].xyz;
        if (dot(d, d) < du.spheres[s].w * du.spheres[s].w) {
            return true;
        }
    }
    return false;
}

@compute @workgroup_size(64)
fn cs_dis_take(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = id.x;
    if (t >= du.info.y) {
        return;
    }
    let b = t * 8u;
    if (tris[b].x != 0.0) {
        return;
    }
    let c0 = corner(3u * t);
    let c1 = corner(3u * t + 1u);
    let c2 = corner(3u * t + 2u);
    if (!(inside(c0.p) || inside(c1.p) || inside(c2.p))) {
        return;
    }
    let k = atomicAdd(&hits[du.info.z].n, 1u);
    if (k < 4u) {
        hits[du.info.z].at[k] = vec4<f32>((c0.p + c1.p + c2.p) / 3.0, 1.0);
    }
    tris[b] = vec4<f32>(1.0, du.clock.x, du.clock.y, 0.0);
    tris[b + 1u] = vec4<f32>(c0.p, 1.0);
    tris[b + 2u] = vec4<f32>(c1.p, 1.0);
    tris[b + 3u] = vec4<f32>(c2.p, 1.0);
    tris[b + 4u] = vec4<f32>(c0.n, 0.0);
    tris[b + 5u] = vec4<f32>(c1.n, 0.0);
    tris[b + 6u] = vec4<f32>(c2.n, 0.0);
    tris[b + 7u] = du.spin;
    // Positions, normals and weights to zero, cloth off: the three corners land on the model origin.
    for (var k = 0u; k < 3u; k = k + 1u) {
        let o = (3u * t + k) * STRIDE;
        for (var j = 0u; j < 12u; j = j + 1u) {
            verts[o + j] = 0u;
        }
        verts[o + 14u] = 0u;
        verts[o + 15u] = 0u;
        verts[o + 20u] = 0u;
    }
}
