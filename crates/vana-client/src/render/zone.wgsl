struct Uniforms {
    view_proj: mat4x4<f32>,
    // xyz: direction towards the light, w: ambient level
    light: vec4<f32>,
    fog_color: vec4<f32>,
    // x: fog start, y: fog end
    fog: vec4<f32>,
    eye: vec4<f32>,
    inv_view_proj: mat4x4<f32>,
    // Zone lighting (dat/weather.rs); sun.w = 1 when enabled, xyz = direction the light travels.
    sun: vec4<f32>,
    sun_color: vec4<f32>,
    ambient: vec4<f32>,
    actor_sun: vec4<f32>,
    actor_color: vec4<f32>,
    actor_ambient: vec4<f32>,
    sky_info: vec4<f32>,
    clear: vec4<f32>,
    sky_colors: array<vec4<f32>, 8>,
    sky_stops: array<vec4<f32>, 2>,
    // x: the area slot of 'ev10' while a sub-area is shown (0 none); y: now (door parts); z, w: the draw distance D
    // (0 none) and the Clipping factor K (render/cull.rs).
    area_info: vec4<f32>,
    // The voyage matrix (identity off a ship's voyage).
    voyage: mat4x4<f32>,
    // Config 0017 off: the sun and the moon (direction the light travels, colour) as two lights (FUN_10181b50);
    // a colour's w is what of it is left (1, or the ground's share: worldshadow::two_lights).
    two: array<vec4<f32>, 4>,
    // x: 1 with bump mapping on (one eased light, vertex range fog), 0 off (two lights, table fog); y: 1 with
    // Settings' Light Shading Smooth (point lights per pixel, ours), 0 Retail (per vertex); z: 1 with Material Maps, w
    // their strength.
    modes: vec4<f32>,
    // Windowed mode's light boost (render light_boost, FUN_1000be50): rgb factors, w = 1 on.
    boost: vec4<f32>,
    // x: the textures' LOD bias while upscaling (render lod_bias), else 0. y, z: Model Detail (render/cull.rs
    // Detail): the LOD distances' scale squared (1 retail), and 1 to draw every placement at its high mesh.
    lod: vec4<f32>,
    // The view matrix: the gear shine's camera space.
    view: mat4x4<f32>,
    // x: 1 with PS2 Accuracy (ours) on.
    ps2: vec4<f32>,
};

// FUN_1000bf30 -> FUN_1000be50 on every SetLight while windowed: a diffuse colour all of whose parts are below 0.8 is
// multiplied by the channel factors and capped at 1.
fn boost(c: vec3<f32>) -> vec3<f32> {
    if (u.boost.w > 0.5 && all(c < vec3<f32>(0.8))) {
        return min(c * u.boost.rgb, vec3<f32>(1.0));
    }
    return c;
}

// D3DRS_AMBIENT for the fixed-function draws (FUN_10188e00, scenery / furniture mode 0, actors mode 1): the env's
// ambient (bytes / 255) through the windowed boost, capped at 1, as bytes trunc(a x 128); D3D then takes them / 255,
// so the ambient term is about half the env's (with AMBIENTMATERIALSOURCE COLOR1 for scenery, set at device init).
fn ambient_rs(a: vec3<f32>) -> vec3<f32> {
    return floor(min(boost(a), vec3<f32>(1.0)) * 128.0);
}

// An area environment's lighting (sun.w = 1 when it has one); fog.xy = start, end.
struct Area {
    sun: vec4<f32>,
    sun_color: vec4<f32>,
    ambient: vec4<f32>,
    fog_color: vec4<f32>,
    fog: vec4<f32>,
    actor_sun: vec4<f32>,
    actor_color: vec4<f32>,
    actor_ambient: vec4<f32>,
    two: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
// Point lights (two vec4s each: position, range; colour rgb / 128 (0 when unlit), intensity I), from the effects
// (MODLOG "Point lights on scenery"; D3D8 POINT, Att2 = 1 / I, or 1 when I <= 0).
@group(0) @binding(1) var<storage, read> plights: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> areas: array<Area>;

// A door part (scheduler ops 0x0d / 0x0c): rotation and translation from, to, (start tick, ticks); u.area_info.y is now.
struct Part {
    rot_from: vec4<f32>,
    rot_to: vec4<f32>,
    rot_time: vec4<f32>,
    pos_from: vec4<f32>,
    pos_to: vec4<f32>,
    pos_time: vec4<f32>,
};
@group(0) @binding(3) var<storage, read> parts: array<Part>;

// Lamp shadows (ours, render/lampshadow.rs; with Shadows above Retail): the slot + 1 of each light of the table (a byte
// each, 0 = none); per slot its matrix and info (x normal offset per unit from the light, y strength, z how far it has
// faded in); misc.x 1 with any slot in use (0 leaves every term as retail's), y the taps' spread in uv. One map layer a
// slot.
struct LampShadowU {
    slots: array<vec4<u32>, 16>,
    vp: array<mat4x4<f32>, 12>,
    info: array<vec4<f32>, 12>,
    misc: vec4<f32>,
};
@group(0) @binding(5) var<uniform> lamp_sh: LampShadowU;
@group(0) @binding(15) var lamp_maps: texture_depth_2d_array;
// Config 0011: the animated meshes' vertex deltas (vertex flags >> 8, minus 1); the instance's sway is area.y.
@group(0) @binding(4) var<storage, read> deltas: array<vec4<f32>>;
// '#' placements' stage 0: the scenery sampler with CLAMP addressing.
@group(0) @binding(10) var samp_clamp: sampler;

// Dynamic shadows (ours, render/worldshadow.rs; Enhanced Graphics' Shadows, Retail by default): the scenery's depth
// from the zone's sun in one or two cached cascades, and the characters' depth from the same sun drawn every frame.
// Only the sun's direct term is darkened (lit_zone, fs_bump, lit_actor through sun_lit), so the painted vertex shade
// is not doubled. Indoors (a fixed light) only the characters' map, from the room's light, taking a flat part of the
// surface's light (room_lit). info.x and chars.x 0 (Retail, night) leave every term as retail's.
struct WorldShadowU {
    vp0: mat4x4<f32>,
    vp1: mat4x4<f32>,
    // x: strength (0 = off); y: cascades (1 or 2); z, w: each cascade's normal offset in world units.
    info: vec4<f32>,
    // x: one map texel in uv; yzw: the direction the map's light travels.
    misc: vec4<f32>,
    // The characters' map: its matrix; x its strength (0 = off), y its normal offset in world units, z 1 when a room's
    // fixed light casts it (indoors: room_lit, not sun_lit), w its taps' spread in uv.
    cvp: mat4x4<f32>,
    chars: vec4<f32>,
    // Each cascade's second keyframe (vp0 / vp1 are the first's), drawn from the sun a small turn on; x, y the sun's
    // progress from each cascade's first keyframe toward its second (0 = the first alone), z, w the first's layer.
    vp0b: mat4x4<f32>,
    vp1b: mat4x4<f32>,
    keys: vec4<f32>,
    // Our own character's near map: its matrix; x 1 = on, y its normal offset in world units, w its taps' spread in uv.
    nvp: mat4x4<f32>,
    near: vec4<f32>,
    // Lamp fill (Night Shadows Moonlit at night, lamp_fill): x 1 on, y the part of the shaded light (worldshadow::FILL)
    // the lamps' light must reach for the shadow to be gone.
    fill: vec4<f32>,
    // Cloud shadows (render/clouds.rs Sky::shadow): x the share of the sun's light a cloud takes (0 = off), y noise
    // units per world unit, zw the noise's offset; then the field's level, its edge's width, the overcast deck and the
    // slow change of shape.
    cloud: vec4<f32>,
    cloud_shape: vec4<f32>,
    // x: a pixel's angle (radians), for the far ground's blur (cloud_shadow.wgsl cloud_lod); y: the field's mean shade
    // the far ground takes (cloud_cover's mean).
    cloud_view: vec4<f32>,
};
@group(0) @binding(6) var<uniform> wsh: WorldShadowU;
@group(0) @binding(7) var wsh_map0: texture_depth_2d_array;
@group(0) @binding(8) var wsh_map1: texture_depth_2d_array;
@group(0) @binding(9) var wsh_cmp: sampler_comparison;
@group(0) @binding(11) var wsh_chars: texture_depth_2d;
@group(0) @binding(14) var wsh_near_char: texture_depth_2d;
@group(0) @binding(16) var cloud_noise: texture_2d<f32>;
@group(0) @binding(17) var cloud_samp: sampler;

// Cloud shadows (ours, render/clouds.rs; Enhanced Graphics' Cloud Shadows): the sun's direct light the sky clouds
// leave world point `p` (cloud_shadow.wgsl cloud_cover): 1 clear (or off), down to 1 - cloud.x. The noise's offset
// holds the wind and the camera's walk (clouds::Sky::pan_step), so the shadows stay on the ground as the camera moves
// or turns and drift with the clouds seen above.
fn cloud_lit(p: vec3<f32>) -> f32 {
    if (wsh.cloud.x <= 0.0) {
        return 1.0;
    }
    let lod = cloud_lod(p, u.eye.xyz, wsh.cloud.y, wsh.cloud_view.x);
    return 1.0 - wsh.cloud.x * cloud_cover(p.xz * wsh.cloud.y + wsh.cloud.zw, wsh.cloud_shape, lod, wsh.cloud_view.y);
}

// Indirect Light (ours, render/probes.rs): the grid's texel (0, 0) outer corner (x, z) and 1 / its side; on, the
// ratio's K, its floor (the ratio 0..1 maps onto it..1) and the strength (lower at night); what a probe over open ground holds. A texel: the share of the sky seen, twice the mean seen direction.
struct ProbeU {
    grid: vec4<f32>,
    info: vec4<f32>,
    open: vec4<f32>,
};
@group(0) @binding(12) var<uniform> probe_u: ProbeU;
@group(0) @binding(13) var probe_map: texture_2d<f32>;

// The share of an actor's ambient left at `p` facing `n`: the sky its probes see around n against what open ground
// sees (1 in the open, and past the grid, whose outer ring is the open's).
fn probe_ambient(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let t = textureSampleLevel(probe_map, samp_clamp, (p.xz - probe_u.grid.xy) * probe_u.grid.z, 0.0);
    let seen = t.x + dot(t.yzw * 2.0 - 1.0, n);
    let open = probe_u.open.x + dot(probe_u.open.yzw * 2.0 - 1.0, n);
    let k = probe_u.info.y;
    let r = clamp((seen + k) / (open + k), 0.0, 1.0);
    return mix(1.0, mix(probe_u.info.z, 1.0, r), probe_u.info.w);
}

// Four bilinear comparisons around the point (a 3 x 3 texel footprint) in one keyframe's layer: 1 lit, 0 shadowed.
fn wsh_pcf0(lp: vec3<f32>, layer: i32) -> f32 {
    let uv = vec2<f32>(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
    let t = 0.75 * wsh.misc.x;
    return 0.25 * (textureSampleCompareLevel(wsh_map0, wsh_cmp, uv + vec2<f32>(-t, -t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map0, wsh_cmp, uv + vec2<f32>(t, -t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map0, wsh_cmp, uv + vec2<f32>(-t, t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map0, wsh_cmp, uv + vec2<f32>(t, t), layer, lp.z));
}

fn wsh_pcf1(lp: vec3<f32>, layer: i32) -> f32 {
    let uv = vec2<f32>(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
    let t = 0.75 * wsh.misc.x;
    return 0.25 * (textureSampleCompareLevel(wsh_map1, wsh_cmp, uv + vec2<f32>(-t, -t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map1, wsh_cmp, uv + vec2<f32>(t, -t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map1, wsh_cmp, uv + vec2<f32>(-t, t), layer, lp.z)
        + textureSampleCompareLevel(wsh_map1, wsh_cmp, uv + vec2<f32>(t, t), layer, lp.z));
}

// A cascade's lookup of point `q` through its two keyframes, mixed by the sun's progress between them, so a shadow
// creeps with the sun: x the lit share (`out` where the point lies outside the map), y its reach (max |x|, |y| in the
// map).
fn wsh_key0(q: vec3<f32>, out: f32) -> vec2<f32> {
    let layer = i32(wsh.keys.z);
    let a = wsh.vp0 * vec4<f32>(q, 1.0);
    var r = vec2<f32>(out, max(abs(a.x), abs(a.y)));
    if (r.y < 1.0 && a.z > 0.0 && a.z < 1.0) {
        r.x = wsh_pcf0(a.xyz, layer);
    }
    if (wsh.keys.x > 0.0) {
        let b = wsh.vp0b * vec4<f32>(q, 1.0);
        var rb = vec2<f32>(out, max(abs(b.x), abs(b.y)));
        if (rb.y < 1.0 && b.z > 0.0 && b.z < 1.0) {
            rb.x = wsh_pcf0(b.xyz, 1 - layer);
        }
        r = mix(r, rb, wsh.keys.x);
    }
    return r;
}

fn wsh_key1(q: vec3<f32>, out: f32) -> vec2<f32> {
    let layer = i32(wsh.keys.w);
    let a = wsh.vp1 * vec4<f32>(q, 1.0);
    var r = vec2<f32>(out, max(abs(a.x), abs(a.y)));
    if (r.y < 1.0 && a.z > 0.0 && a.z < 1.0) {
        r.x = wsh_pcf1(a.xyz, layer);
    }
    if (wsh.keys.y > 0.0) {
        let b = wsh.vp1b * vec4<f32>(q, 1.0);
        var rb = vec2<f32>(out, max(abs(b.x), abs(b.y)));
        if (rb.y < 1.0 && b.z > 0.0 && b.z < 1.0) {
            rb.x = wsh_pcf1(b.xyz, 1 - layer);
        }
        r = mix(r, rb, wsh.keys.y);
    }
    return r;
}

// One near keyframe's lookup of `q`, handing over to the far cascade's `far` over its own outer edge (each keyframe
// by its own bounds, so the hand-over moves smoothly as the second keyframe takes over).
fn wsh_near(vp: mat4x4<f32>, layer: i32, q: vec3<f32>, far: f32) -> f32 {
    let a = vp * vec4<f32>(q, 1.0);
    let k = smoothstep(0.85, 0.98, max(abs(a.x), abs(a.y)));
    var near = far;
    if (k < 1.0 && a.z > 0.0 && a.z < 1.0) {
        near = wsh_pcf0(a.xyz, layer);
    }
    return mix(near, far, k);
}

// How much of the sun's direct light reaches world point `p` with normal `n`: 1 lit (or off), down to 1 - strength.
// The near cascade hands over to the far one over its outer edge; the last one fades out over its own.
fn world_lit(p: vec3<f32>, n: vec3<f32>) -> f32 {
    if (wsh.info.x <= 0.0) {
        return 1.0;
    }
    let q0 = p + n * wsh.info.z;
    var s = 1.0;
    var fade = 1.0;
    if (wsh.info.y < 1.5) {
        let r0 = wsh_key0(q0, 1.0);
        s = r0.x;
        fade = 1.0 - smoothstep(0.8, 0.98, r0.y);
    } else {
        let r1 = wsh_key1(p + n * wsh.info.w, 1.0);
        let layer = i32(wsh.keys.z);
        s = wsh_near(wsh.vp0, layer, q0, r1.x);
        if (wsh.keys.x > 0.0) {
            s = mix(s, wsh_near(wsh.vp0b, 1 - layer, q0, r1.x), wsh.keys.x);
        }
        fade = 1.0 - smoothstep(0.8, 0.98, r1.y);
    }
    return 1.0 - wsh.info.x * (1.0 - s) * fade;
}

// Indoors, point `p` moved across by its height over floor y `s.z` along (s.x, 0, s.y): a character cast along its own
// room light into the map drawn along ours (worldshadow::room_shear).
fn room_sheared(p: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    return p + vec3<f32>(s.x, 0.0, s.y) * (s.z - p.y);
}

// How much of the sun's direct light the characters leave world point `p` with normal `n` (a geometric normal):
// 1 lit (or off), down to 1 - strength. Surfaces turning away from the sun are left alone (their direct term is gone
// already, and a character's few-sided mesh would shade its own smooth-lit side in facets), and the map fades out
// toward its edge, where the client hands its actors back to retail's shadows (worldshadow::covers), our own too. The normal offset
// grows toward grazing light (twice the base edge-on, where an arm turning from the sun took acne), and nine
// bilinear taps three quarters of a texel apart (chars.w) soften the edge over about two texels without the stepped
// outlines wider-spread taps leave. Our own character lies in its near map (wsh.near) instead, looked up the same way;
// the darker of the two counts.
fn chars_lit(p: vec3<f32>, n: vec3<f32>) -> f32 {
    return chars_lit_sheared(p, n, false, vec3<f32>(0.0));
}

// chars_lit for a character's own surface cast sheared into the map (`sheared`, its room shear `sh`, room_sheared):
// lit from its own light, and its points looked up where its own shape went, so it shades itself as it casts. The
// near map (ours alone, never sheared) takes the point as it is.
fn chars_lit_sheared(p: vec3<f32>, n: vec3<f32>, sheared: bool, sh: vec3<f32>) -> f32 {
    if (wsh.chars.x <= 0.0) {
        return 1.0;
    }
    var dir = normalize(wsh.misc.yzw);
    if (sheared) {
        dir = normalize(dir / dir.y + vec3<f32>(sh.x, 0.0, sh.y));
    }
    let nl = dot(n, -dir);
    let facing = smoothstep(0.0, 0.25, nl);
    if (facing <= 0.0) {
        return 1.0;
    }
    var at = p + n * wsh.chars.y * (2.0 - clamp(nl, 0.0, 1.0));
    if (sheared) {
        at = room_sheared(at, sh);
    }
    let l = wsh.cvp * vec4<f32>(at, 1.0);
    let m = max(abs(l.x), abs(l.y));
    if (m >= 1.0 || l.z <= 0.0 || l.z >= 1.0) {
        return 1.0;
    }
    let uv = vec2<f32>(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
    // The taps' spread: the sun's penumbra behind the casters found around the point (a disc half a degree across, so
    // a cut-out's texel steps and one-texel strands soften the farther the shade falls from them, as the sun's own
    // shadows do, instead of printing each step sharp and breaking each strand into dashes), and no less than a third
    // of the screen pixel's footprint on the map (a far receiver, one seen edge-on), so thin casters shade it by how
    // much of it they cover instead of dotting it with whichever texels the taps hit. How far the casters stand off:
    // four looks a few texels around, each compared at the point and 1, 3 and 6 units toward the light (the share still
    // shaded there is the share of casters farther off; GLES can only compare a depth map, not read it). Where none of
    // the looks finds a caster, nine taps take the footprint alone.
    let to_eye = u.eye.xyz - p;
    let dist = length(to_eye);
    let seen = sqrt(max(abs(dot(n, to_eye / max(dist, 1e-4))), 0.1));
    let foot = wsh.fill.z * dist / seen / 3.0;
    var look = array<vec2<f32>, 4>();
    var o = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        look[k] = uv + (vec2<f32>(f32(k & 1), f32(k >> 1u)) - 0.5) * 6.0 * wsh.chars.w / 0.75;
        o.x += 0.25 * (1.0 - textureSampleCompareLevel(wsh_chars, wsh_cmp, look[k], l.z));
    }
    var s = 0.0;
    if (o.x > 0.01) {
        let zs = length(vec3<f32>(wsh.cvp[0].z, wsh.cvp[1].z, wsh.cvp[2].z));
        let far = vec3<f32>(1.0, 3.0, 6.0) * zs;
        for (var k = 0; k < 4; k++) {
            for (var j = 0; j < 3; j++) {
                o[j + 1] += 0.25 * (1.0 - textureSampleCompareLevel(wsh_chars, wsh_cmp, look[k], l.z - far[j]));
            }
        }
        let pen = wsh.fill.w * dot(o, vec4<f32>(0.5, 1.5, 2.5, 4.5)) / o.x;
        let t = clamp(max(foot, pen * 0.5), wsh.chars.w, wsh.chars.w * 6.0) * (2.0 / 3.0);
        for (var y = 0; y < 4; y++) {
            for (var x = 0; x < 4; x++) {
                s += textureSampleCompareLevel(wsh_chars, wsh_cmp, uv + (vec2<f32>(f32(x), f32(y)) - 1.5) * t, l.z);
            }
        }
        s = s / 16.0;
    } else {
        // No caster found around: the point is lit but for a strand between the looks, its taps as before.
        let t = clamp(foot, wsh.chars.w, wsh.chars.w * 8.0);
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                s += textureSampleCompareLevel(wsh_chars, wsh_cmp, uv + vec2<f32>(f32(x), f32(y)) * t, l.z);
            }
        }
        s = s / 9.0;
    }
    if (wsh.near.x > 0.0) {
        let q = wsh.nvp * vec4<f32>(p + n * wsh.near.y * (2.0 - clamp(nl, 0.0, 1.0)), 1.0);
        if (max(abs(q.x), abs(q.y)) < 1.0 && q.z > 0.0 && q.z < 1.0) {
            let nuv = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
            var ns = 0.0;
            for (var y = -1; y <= 1; y++) {
                for (var x = -1; x <= 1; x++) {
                    ns += textureSampleCompareLevel(wsh_near_char, wsh_cmp, nuv + vec2<f32>(f32(x), f32(y)) * wsh.near.w, q.z);
                }
            }
            s = min(s, ns / 9.0);
        }
    }
    let fade = 1.0 - smoothstep(0.8, 0.98, m);
    return 1.0 - wsh.chars.x * (1.0 - s) * fade * facing;
}

// The sun's direct light left at `p`: the darker of the scenery's shadows and the characters'. Both are cast by the
// zone's light, so a surface in area `slot` with a light of its own (a shop's fixed light in a town) keeps all of its
// own; an area without one is lit by the zone's and shaded as the zone is. The client hands the characters standing
// in an area of their own light back to retail's shadows (ZoneRenderer::area_lit).
fn sun_lit(slot: u32, p: vec3<f32>, n: vec3<f32>) -> f32 {
    if (slot != 0u && areas[slot].sun.w > 0.5) {
        return 1.0;
    }
    return min(world_lit(p, n), chars_lit(p, n)) * cloud_lit(p);
}

// Night Shadows Moonlit (ours, wsh.fill): the lamps fill the moon's shadows. `w` the shaded term's share left
// (sun_lit), `light` that term unshaded and `lamp` the lamps' light on the same surface, both as they reach the colour:
// the shadow fades out as the lamplight grows, gone where it reaches wsh.fill.y of the term. Off, `w` as it is.
fn lamp_fill(w: f32, light: vec3<f32>, lamp: vec3<f32>) -> f32 {
    if (wsh.fill.x <= 0.0 || w >= 1.0) {
        return w;
    }
    let luma = vec3<f32>(0.299, 0.587, 0.114);
    let d = dot(light, luma) * wsh.fill.y;
    if (d <= 1e-4) {
        return w;
    }
    return mix(w, 1.0, smoothstep(0.0, 1.0, dot(lamp, luma) / d));
}

// lamp_fill on a light's term `term` (as `light` is, before what both take after): what the shadow lets through
// (w), and what the fill brings back in the lamps' colour `hue` (a light's colour, not a surface's), no brighter than
// the term's own light: so a lamp's pool in a shadow is lit as by the lamp, not by the moon. Off, term x w.
fn lamp_fill_rgb(term: vec3<f32>, w: f32, light: vec3<f32>, lamp: vec3<f32>, hue: vec3<f32>) -> vec3<f32> {
    let wf = lamp_fill(w, light, lamp);
    let m = max(max(hue.r, hue.g), hue.b);
    if (wf <= w || m <= 1e-4) {
        return term * wf;
    }
    return term * w + (wf - w) * dot(term, vec3<f32>(0.299, 0.587, 0.114)) * hue / m;
}

// Whether the sun's direct term takes the Dynamic shadows this frame (sun_lit): outdoors, with either map on.
fn sun_shadowed() -> bool {
    return (wsh.info.x > 0.0 || wsh.chars.x > 0.0) && wsh.chars.z < 0.5;
}

// Indoors (a fixed light, chars.z 1): the room's light gives no direct term to take, so the characters' shadows take a
// flat part (chars.x, worldshadow::INDOOR_STRENGTH) of the surface's whole light: the part of the colour left at `p`
// in area `slot`, 1 outdoors or off. An area with a light of its own keeps all of it,
// as sun_lit's.
fn room_lit(slot: u32, p: vec3<f32>, n: vec3<f32>) -> f32 {
    return room_lit_sheared(slot, p, n, false, vec3<f32>(0.0));
}

// room_lit for a character's own surface, cast sheared into the map (chars_lit_sheared).
fn room_lit_sheared(slot: u32, p: vec3<f32>, n: vec3<f32>, sheared: bool, sh: vec3<f32>) -> f32 {
    if (wsh.chars.z < 0.5 || (slot != 0u && areas[slot].sun.w > 0.5)) {
        return 1.0;
    }
    return chars_lit_sheared(p, n, sheared, sh);
}

// The shadow slot + 1 of light `s` (table slot + 1), 0 without one.
fn lamp_slot(s: u32) -> u32 {
    if (lamp_sh.misc.x < 0.5 || s == 0u) {
        return 0u;
    }
    let k = s - 1u;
    return (lamp_sh.slots[k / 16u][(k / 4u) % 4u] >> (8u * (k % 4u))) & 0xffu;
}

// How much of the light at `lamp` the characters in its slot `j` (+1) leave point `p`: 1 lit, down to 1 - strength. The
// scenery is in no slot's map, so it needs no offset; an actor's own surface (`actor`, geometric normal `n`) is moved off
// and left alone as it turns away from the light, as chars_lit's.
fn lamp_left(j: u32, lamp: vec3<f32>, p: vec3<f32>, n: vec3<f32>, actor: bool) -> f32 {
    let info = lamp_sh.info[j - 1u];
    var q = p;
    var facing = 1.0;
    if (actor) {
        let l = lamp - p;
        let d = max(length(l), 1e-3);
        let nl = dot(n, l) / d;
        facing = smoothstep(0.0, 0.25, nl);
        if (facing <= 0.0) {
            return 1.0;
        }
        q = p + n * max(info.x * d, 0.02) * (2.0 - clamp(nl, 0.0, 1.0));
    }
    let c = lamp_sh.vp[j - 1u] * vec4<f32>(q, 1.0);
    if (c.w <= 0.0) {
        return 1.0;
    }
    let l = c.xyz / c.w;
    let m = max(abs(l.x), abs(l.y));
    if (m >= 1.0 || l.z <= 0.0 || l.z >= 1.0) {
        return 1.0;
    }
    let uv = vec2<f32>(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
    let t = lamp_sh.misc.y;
    var s = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            s += textureSampleCompareLevel(lamp_maps, wsh_cmp, uv + vec2<f32>(f32(x), f32(y)) * t, i32(j) - 1, l.z);
        }
    }
    let edge = 1.0 - smoothstep(0.9, 1.0, m);
    return 1.0 - info.y * (1.0 - s / 9.0) * edge * facing;
}

// What of a light stays in the per-vertex terms (Light Shading Retail): all of one without a shadow slot, none of one
// faded in (point_lights has it per pixel).
fn lamp_kept(s: u32) -> f32 {
    let j = lamp_slot(s);
    if (j == 0u) {
        return 1.0;
    }
    return 1.0 - lamp_sh.info[j - 1u].z;
}

fn part_k(time: vec4<f32>, now: f32) -> f32 {
    return select(clamp((now - time.x) / time.y, 0.0, 1.0), 1.0, time.y <= 0.0);
}

// FUN_100acef0: the part's world matrix = base * T(t) * Rx(a.x) * Ry(a.y) * Rz(a.z) (column vectors).
fn part_matrix(slot: u32) -> mat4x4<f32> {
    return part_matrix_at(slot, u.area_info.y);
}

fn part_matrix_at(slot: u32, now: f32) -> mat4x4<f32> {
    let p = parts[slot];
    let a = mix(p.rot_from.xyz, p.rot_to.xyz, part_k(p.rot_time, now));
    let t = mix(p.pos_from.xyz, p.pos_to.xyz, part_k(p.pos_time, now));
    let cx = cos(a.x); let sx = sin(a.x);
    let cy = cos(a.y); let sy = sin(a.y);
    let cz = cos(a.z); let sz = sin(a.z);
    let rx = mat4x4<f32>(vec4<f32>(1.0, 0.0, 0.0, 0.0), vec4<f32>(0.0, cx, sx, 0.0), vec4<f32>(0.0, -sx, cx, 0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
    let ry = mat4x4<f32>(vec4<f32>(cy, 0.0, -sy, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0), vec4<f32>(sy, 0.0, cy, 0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
    let rz = mat4x4<f32>(vec4<f32>(cz, sz, 0.0, 0.0), vec4<f32>(-sz, cz, 0.0, 0.0), vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
    let tr = mat4x4<f32>(vec4<f32>(1.0, 0.0, 0.0, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0), vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(t, 1.0));
    return tr * rx * ry * rz;
}
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;
// Material maps (ours, material.rs): the normal map's x, y (DirectX: y along +v) and roughness, metal. Textures
// without maps get a flat normal and roughness 1.
@group(1) @binding(2) var mat_normal: texture_2d<f32>;
@group(1) @binding(3) var mat_rm: texture_2d<f32>;
// Binding 0's texture again, sampled only through samp_clamp ('#' placements, tex0): GLSL gives each texture a
// single sampler.
@group(1) @binding(4) var tex_clamp: texture_2d<f32>;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    // The placement's four lights (table slot + 1, 0 = none).
    @location(8) lights: vec4<u32>,
    // Bit 0: the model's 'ev10' flag (MMB +0x10 bit 28); bit 1: a bumped corner; bit 2: a '#' placement (UV clamped);
    // bits 8..: the delta (sway or tangent) index + 1.
    @location(9) flags: u32,
    // x: the placement's area slot (0 = the zone's); y: the sway step (render/sway.rs); z: 1 with NORMALIZENORMALS.
    @location(10) area: vec4<u32>,
    // Level of detail: drawn while x < d^2 <= y from the eye to the placement's origin; y 0 = always.
    @location(11) band: vec4<f32>,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) world: vec3<f32>,
    @location(3) normal: vec3<f32>,
    @location(4) depth: f32,
    // Target flash (FUN_100c94a0): ambient lerp toward 220 / 255, fog colour scale.
    @location(5) flash: vec2<f32>,
    // Actors: the floor lamp, per vertex. Scenery: its point lights per vertex (Light Shading Retail; vc x the sum,
    // clamped for fixed function), 0 with Smooth (per pixel from `lights`).
    @location(6) point: vec3<f32>,
    // The placement's four light slots (+1, 0 = none) for the per-pixel point lights; actors: the picked lamp's in x.
    @location(7) @interpolate(flat) lights: vec4<u32>,
    // The area slot it is lit by (0 = the zone's); bit 15: the 'ev10' path, which keeps the zone's fog range; bit 14:
    // stage 0 clamps its UV (a '#' placement).
    @location(8) @interpolate(flat) area: u32,
    // Actors: the model colour's RGB (actor +0x660, 0x80 = 1.0), the material colour of the ambient and diffuse terms.
    @location(9) @interpolate(flat) tint: vec3<f32>,
    // Config 0017's bumped corners: 0.5 (T.L, B.L, N.L) + 0.5 (the vertex shader's oD1).
    @location(10) tsl: vec3<f32>,
    // The eye distance, for the vertex (range) fog of bump-mapping mode.
    @location(11) range: f32,
    // Scenery: the transformed normal's length, which scales every N.L (NORMALIZENORMALS off); 1 for actors.
    @location(12) nscale: f32,
    // Skinned actors' gear shine (shine_texgen): the sphere map's uv, or the highlight cube's direction.
    @location(13) shine: vec3<f32>,
};

struct Surface {
    n: vec3<f32>,
    rough: f32,
    metal: f32,
    // The ambient's change from the map's tilt toward the sky (1 on a flat map): FFXI's ambient has no direction,
    // so without it bumps would only show in direct light.
    sky: f32,
    // For the diffuse terms: n with the part along the geometric normal that the tilt took put back, so the bumps
    // shade both ways around the flat value (a bumpier map is not darker on average).
    nl: vec3<f32>,
};

// The normal from the material's map in a frame from the screen derivatives (no vertex tangents). Call it before
// any branch on varyings: it takes derivatives.
fn surface(in: VertexOut) -> Surface {
    let g = normalize(in.normal);
    var s = Surface(g, 1.0, 0.0, 1.0, g);
    if (u.modes.z < 0.5) {
        return s;
    }
    let dp1 = dpdx(in.world);
    let dp2 = dpdy(in.world);
    let du1 = dpdx(in.uv);
    let du2 = dpdy(in.uv);
    // Less the map's average tilt (its last mip, 4 x 4): ground tiles are placed at different turns, and a tilt
    // turned with them lit each tile apart, a checkerboard.
    let mean = textureSampleLevel(mat_normal, samp, in.uv, 16.0).rg * 2.0 - 1.0;
    // The upscaler's LOD bias as the base texture takes it (u.lod.x), so the bumps keep the colour's detail.
    let m = textureSampleBias(mat_normal, samp, in.uv, u.lod.x).rg * 2.0 - 1.0 - mean;
    let rm = textureSampleBias(mat_rm, samp, in.uv, u.lod.x).rg;
    // PBRify rates nearly every texture 0.3..0.6 rough: stretched so that grass, earth and stone read matte. Metal
    // keeps the map's.
    s.rough = mix(mix(0.6, 1.0, saturate((rm.x - 0.3) / 0.3)), rm.x, rm.y);
    s.metal = rm.y;
    let n = s.n;
    let p2 = cross(dp2, n);
    let p1 = cross(n, dp1);
    // Drawn through a mirror (u.lod.w, Water's High), the screen's axes turn round against the world's.
    let hand = select(1.0, -1.0, u.lod.w > 0.5);
    let t = (p2 * du1.x + p1 * du2.x) * hand;
    let b = (p2 * du1.y + p1 * du2.y) * hand;
    let len = max(dot(t, t), dot(b, b));
    if (len > 1e-20) {
        let k = inverseSqrt(len);
        let z = sqrt(max(1.0 - dot(m, m), 0.0));
        let tilt = m * u.modes.w;
        s.n = normalize(t * k * tilt.x + b * k * tilt.y + n * z);
        s.nl = s.n + n * (1.0 - dot(s.n, n));
        // Y points down.
        s.sky = 1.0 + 0.4 * u.modes.w * (n.y - s.nl.y);
    }
    return s;
}

// GGX specular for a light toward `l`, x N.L. Fades out at roughness 1, the value of textures without maps.
fn specular(s: Surface, v: vec3<f32>, l: vec3<f32>, f0: vec3<f32>) -> vec3<f32> {
    let nl = dot(s.n, l);
    if (nl <= 0.0) {
        return vec3<f32>(0.0);
    }
    let h = normalize(l + v);
    let nh = max(dot(s.n, h), 0.0);
    let nv = max(dot(s.n, v), 1e-3);
    let a = max(s.rough * s.rough, 0.02);
    let a2 = a * a;
    let d = a2 / (3.14159265 * pow(nh * nh * (a2 - 1.0) + 1.0, 2.0));
    let k = a * 0.5;
    let vis = 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    // Rough surfaces lose the grazing sheen (Fresnel toward max(1 - roughness, F0), not 1).
    let f90 = max(vec3<f32>(1.0 - s.rough), f0);
    let f = f0 + (f90 - f0) * pow(1.0 - max(dot(l, h), 0.0), 5.0);
    return d * vis * f * nl * (1.0 - smoothstep(0.85, 1.0, s.rough));
}

// An actor's lamp light and the light it is (table slot + 1, 0 none).
struct ActorLamp {
    light: vec3<f32>,
    slot: u32,
};

// FUN_100c94a0: of the floor's lights, the strongest w = 1 / max(d^2 Att2, 1e-4) at the actor's position within
// its range (an unlit one competes too), as a directional light from the lamp: C x w x max(N.L, 0).
fn actor_lamp(packed: u32, pos: vec3<f32>, n: vec3<f32>) -> ActorLamp {
    var best = 0.0;
    var slot = 0u;
    var col = vec3<f32>(0.0);
    var dir = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k = k + 1u) {
        let s = (packed >> (8u * k)) & 0xffu;
        if (s == 0u) { continue; }
        let a = plights[2u * (s - 1u)];
        let c = plights[2u * (s - 1u) + 1u];
        let l = a.xyz - pos;
        let d2 = dot(l, l);
        if (sqrt(d2) > a.w) { continue; }
        let att2 = select(1.0, 1.0 / c.w, c.w > 0.0);
        let wt = 1.0 / max(d2 * att2, 1e-4);
        if (wt > best) {
            best = wt;
            slot = s;
            col = boost(c.rgb) * wt;
            dir = l * inverseSqrt(max(d2, 1e-12));
        }
    }
    return ActorLamp(col * max(dot(n, dir), 0.0), slot);
}

// Settings' Light Shading Smooth (ours, u.modes.y = 1): the D3D8 term per pixel with the distance floored at 1 and a
// smooth window over the range instead of the hard cut (not retail; retail's per-vertex lights draw triangles of
// light on coarse walls). A light with a shadow slot comes less its shadow, and at Retail per pixel too as its slot
// fades in (lamp_kept).
fn point_lights(lights: vec4<u32>, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let smooth_all = u.modes.y >= 0.5;
    if (!smooth_all && lamp_sh.misc.x < 0.5) {
        return sum;
    }
    for (var k = 0u; k < 4u; k = k + 1u) {
        let s = lights[k];
        if (s == 0u) { continue; }
        let j = lamp_slot(s);
        if (!smooth_all && j == 0u) { continue; }
        let a = plights[2u * (s - 1u)];
        let c = plights[2u * (s - 1u) + 1u];
        let l = a.xyz - p;
        let d2 = dot(l, l);
        let r2 = a.w * a.w;
        if (d2 >= r2) { continue; }
        let q = d2 / r2;
        let win = (1.0 - q * q) * (1.0 - q * q);
        var term = boost(c.rgb) * c.w * max(dot(n, l * inverseSqrt(max(d2, 1e-6))), 0.0) * win / max(d2, 1.0);
        if (j != 0u) {
            let fade = lamp_sh.info[j - 1u].z;
            let left = lamp_left(j, a.xyz, p, n, false);
            term = term * select(fade * left, mix(1.0, left, fade), smooth_all);
        }
        sum = sum + term;
    }
    return sum;
}

// Retail's fixed function (FUN_1017c9c0, D3D8 POINT lights from the table, FUN_10178530: Att0 = Att1 = 0, Att2 =
// 1 / I, Diffuse rgb / 128 or 0 when I <= 0), per vertex: C x I x max(N.L, 0) / d^2 with N the world normal as it
// comes (NORMALIZENORMALS off: `nt`, not unit), none past the range.
fn ff_points(lights: vec4<u32>, p: vec3<f32>, nt: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k = k + 1u) {
        let s = lights[k];
        if (s == 0u) { continue; }
        let a = plights[2u * (s - 1u)];
        let c = plights[2u * (s - 1u) + 1u];
        let l = a.xyz - p;
        let d2 = max(dot(l, l), 1e-12);
        if (d2 > a.w * a.w) { continue; }
        sum = sum + lamp_kept(s) * (boost(c.rgb) * c.w * max(dot(nt, l) * inverseSqrt(d2), 0.0) / d2);
    }
    return sum;
}

// Config 0017's type-3 meshes (the vertex shaders at 0x10376ff8.. for 0..4 lights, built by FUN_10178250): in object
// space, c11..c14 = the light position x placement +0x80 (the placement's inverse, T(-p) Rz Ry Rx S^-1, even on a
// voyage) against the vertex v0 and its raw normal v3: sum_k c15..c17[k] x max(N.(P - V), 0) / d^3 x (d^2 <= c18[k]
// = Range^2), c15..c17 the boosted Diffuse x I per lane (zeroed per draw). So a placement scaled by s sees I s^2 / d^2
// and the range R s. `inv`'s columns are the rows of the inverse of the placement's 3 x 3 part, `t` its translation.
// The inverse's row for axis `a` of a placement S Rx Ry Rz T (`b`, `c` the next two axes in turn).
fn inv_axis(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    let s2 = dot(a, a);
    if (s2 > 0.0) {
        return a / s2;
    }
    let n = cross(b, c);
    return n * inverseSqrt(max(dot(n, n), 1e-30));
}

fn bump_points(lights: vec4<u32>, v: vec3<f32>, n: vec3<f32>, inv: mat3x3<f32>, t: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k = k + 1u) {
        let s = lights[k];
        if (s == 0u) { continue; }
        let a = plights[2u * (s - 1u)];
        let c = plights[2u * (s - 1u) + 1u];
        let r = (a.xyz - t) * inv - v;
        let d2 = max(dot(r, r), 1e-12);
        if (d2 > a.w * a.w) { continue; }
        sum = sum + lamp_kept(s) * (boost(c.rgb) * c.w * max(dot(r, n) * inverseSqrt(d2) / d2, 0.0));
    }
    return sum;
}

// FUN_1017c9c0's LOD pick as an instance's band (render/cull.rs Detail::shows): drawn at any distance when the band
// is all zero, else while lo < d2 <= hi with both scaled by Model Detail. `high`: every placement at its high mesh,
// whose band starts below zero.
fn lod_shows(band: vec4<f32>, d2: f32, high: bool) -> bool {
    if (band.x == 0.0 && band.y == 0.0) {
        return true;
    }
    if (high) {
        return band.x < 0.0;
    }
    // The low mesh's band has no end.
    if (band.y >= 3.0e38) {
        return d2 > band.x * u.lod.y;
    }
    return d2 > band.x * u.lod.y && d2 <= band.y * u.lod.y;
}

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    return scenery(v, u.lod.z != 0.0);
}

// The scenery's vertex (vs_main), shared with the world shadows' depth pass (vs_world_sun). `high`: lod_shows'.
fn scenery(v: VertexIn, high: bool) -> VertexOut {
    var model = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let part = u32(v.band.z);
    if (part != 0u) {
        model = model * part_matrix(part);
    }
    // FUN_1017c9c0 for scene slot type 3 while a voyage runs: the instance through V.
    let voyaged = v.band.w != 0.0;
    if (voyaged) {
        model = u.voyage * model;
    }
    // FUN_10175ac0 binds position buffer trunc((N - 1) s) = pos + k delta (render/sway.rs writes k).
    var pos = v.pos;
    let di = v.flags >> 8u;
    let bumped = (v.flags & 2u) != 0u;
    if (di != 0u && !bumped) {
        pos = pos + bitcast<f32>(v.area.y) * deltas[di - 1u].xyz;
    }
    let world = model * vec4<f32>(pos, 1.0);
    var out: VertexOut;
    out.clip = u.view_proj * world;
    out.color = v.color;
    out.uv = v.uv;
    out.world = world.xyz;
    // D3D8 lights with the normal through the inverse transpose of the world matrix (its cofactors / det), and with
    // NORMALIZENORMALS off (FUN_1017c9c0 sets it from placement +0xe) uses it as it comes: a placement scaled by s
    // sees N.L / s, and the vertex normal's length counts too.
    let ma = model[0].xyz;
    let mb = model[1].xyz;
    let mc = model[2].xyz;
    let det = dot(ma, cross(mb, mc));
    let nt = (cross(mb, mc) * v.normal.x + cross(mc, ma) * v.normal.y + cross(ma, mb) * v.normal.z) / det;
    let nl = length(nt);
    out.normal = select(vec3<f32>(0.0, 1.0, 0.0), nt / nl, nl > 1e-12);
    out.nscale = select(nl, 1.0, v.area.z != 0u);
    out.range = distance(world.xyz, u.eye.xyz);
    // The bumped vertex shader's oD1 (a colour, so clamped): the sun vector in object space (c4 = -(sun direction x
    // the inverse world)) against the object-space T, B = N x T and N, unnormalised. On a voyage FUN_1017c9c0 takes
    // the transpose of world x V (D3DXMatrixTranspose) as the inverse: no 1 / s^2.
    if (bumped && di != 0u) {
        let t = deltas[di - 1u].xyz;
        let n = v.normal;
        let b = cross(n, t);
        var sun = u.sun.xyz;
        let slot = v.area.x;
        if (slot != 0u && areas[slot].sun.w > 0.5) {
            sun = areas[slot].sun.xyz;
        }
        let ws = -sun;
        var l = vec3<f32>(dot(cross(mb, mc), ws), dot(cross(mc, ma), ws), dot(cross(ma, mb), ws)) / det;
        if (voyaged) {
            l = vec3<f32>(dot(ma, ws), dot(mb, ws), dot(mc, ws));
        }
        out.tsl = clamp(0.5 * vec3<f32>(dot(t, l), dot(b, l), dot(n, l)) + 0.5, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    // Retail's point lights per vertex (Light Shading Retail): fixed function in world space, the bumped path in the
    // placement's object space (oT3's lamp part, x vc, interpolated unclamped; t3 clamps it per pixel). Fixed
    // function clamps the vertex colour, so its part is clamped here.
    if (u.modes.y < 0.5 && any(v.lights != vec4<u32>(0u))) {
        if (bumped && di != 0u) {
            // Placement +0x80 (FUN_10179430): T(-p) Rz(-z) Ry(-y) Rx(-x) S(1 / s), so row k is the placement's axis
            // k over s_k^2; a zero scale takes 1 (the unit axis, from the other two).
            let ba = v.m0.xyz;
            let bb = v.m1.xyz;
            let bc = v.m2.xyz;
            let inv = mat3x3<f32>(inv_axis(ba, bb, bc), inv_axis(bb, bc, ba), inv_axis(bc, ba, bb));
            out.point = v.color.rgb * bump_points(v.lights, v.pos, v.normal, inv, v.m3.xyz);
        } else {
            out.point = clamp(v.color.rgb * ff_points(v.lights, world.xyz, out.normal * out.nscale), vec3<f32>(0.0), vec3<f32>(1.0));
        }
    }
    out.depth = out.clip.w;
    out.flash = vec2<f32>(0.0, 1.0);
    out.tint = vec3<f32>(1.0);
    out.lights = v.lights;
    let ev10 = u32(u.area_info.x);
    out.area = select(v.area.x, ev10 | 0x8000u, (v.flags & 1u) != 0u && ev10 != 0u);
    out.area = out.area | select(0u, 0x4000u, (v.flags & 4u) != 0u);
    // FUN_1017c9c0's LOD pick: an instance outside its band collapses to nothing.
    let origin = select(v.m3.xyz, (u.voyage * v.m3).xyz, voyaged);
    let d = u.eye.xyz - origin;
    let d2 = dot(d, d);
    if (!lod_shows(v.band, d2, high)) {
        out.clip = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }
    return out;
}

// Skinned actors (ZoneRenderer::pose_actor): model matrix, (alpha, flash ambient, flash fog, lamp lights), (area slot
// + 0x10000 scenery-lit + 0x20000 blur effect, model colour r, g, b), the room shear (room_sheared), then (quat,
// translation) per bone.
@group(2) @binding(0) var<storage, read> pose: array<vec4<f32>>;

struct SkinIn {
    @location(0) p0: vec3<f32>,
    @location(1) n0: vec3<f32>,
    @location(2) p1: vec3<f32>,
    @location(3) n1: vec3<f32>,
    @location(4) bones: vec2<u32>,
    @location(5) w: vec2<f32>,
    @location(6) uv: vec2<f32>,
    @location(7) mat: vec2<f32>,
    @location(8) cloth: u32,
};

fn qrot(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

// As character::skin: p = sum(r * (s * pos) + t * w), n = normalize_or_zero(sum(r * normal)); pos and normal come
// pre-weighted; s is the bone's accumulated scale (FUN_100339b0 pass 2).
// The gear shine's texture coordinates, per vertex as fixed function makes them (FUN_1002dc10 stage 1): the sphere map
// (TCI CAMERASPACENORMAL, TTFF COUNT3, D3DTS_TEXTURE1 = DAT_104582b8: identity with _33 0, _43 -1) reads (n.x, n.y) of
// the camera-space normal; the highlight (CAMERASPACEREFLECTIONVECTOR, DAT_10458348 = diag(1, -1, -1)) the reflection
// of the eye ray about it (LOCALVIEWER on), flipped in y and z.
fn shine_texgen(shine: u32, world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let kind = shine & 3u;
    if (kind == 0u) {
        return vec3<f32>(0.0);
    }
    let nc = normalize((u.view * vec4<f32>(n, 0.0)).xyz);
    let ps2 = u.ps2.x > 0.5;
    if (kind == 2u) {
        // PS2 Accuracy: the PS2's mapping, the whole image across the hemisphere (u = 0.5 + 0.5 n.x, v = 0.5 - 0.5
        // n.y).
        if (ps2) {
            return vec3<f32>(0.5 + 0.5 * nc.x, 0.5 - 0.5 * nc.y, -1.0);
        }
        return vec3<f32>(nc.x, nc.y, -1.0);
    }
    let pc = (u.view * vec4<f32>(world, 1.0)).xyz;
    let e = -normalize(pc);
    let r = 2.0 * dot(nc, e) * nc - e;
    // PS2 Accuracy: the reflection unflipped (gear_shine maps it onto the spot).
    if (ps2) {
        return r;
    }
    return vec3<f32>(r.x, -r.y, -r.z);
}

@vertex
fn vs_skinned(v: SkinIn) -> VertexOut {
    return skin(v);
}

fn skin(v: SkinIn) -> VertexOut {
    let a = 7u + 3u * v.bones.x;
    let b = 7u + 3u * v.bones.y;
    var p = qrot(pose[a], pose[a + 2u].xyz * v.p0) + pose[a + 1u].xyz * v.w.x + qrot(pose[b], pose[b + 2u].xyz * v.p1) + pose[b + 1u].xyz * v.w.y;
    var n = qrot(pose[a], v.n0) + qrot(pose[b], v.n1);
    // A cloth particle (client/cloth.rs): the simulation's normal, and its position when free (w 1 = set).
    let c = v.cloth & 0x7fffffffu;
    if (c != 0u) {
        let cp = pose[c];
        let cn = pose[c + 1u];
        if ((v.cloth & 0x80000000u) != 0u && cp.w == 1.0) {
            p = cp.xyz;
        }
        if (cn.w == 1.0) {
            n = cn.xyz;
        }
    }
    let len = length(n);
    let nn = select(vec3<f32>(0.0), n / len, len > 1e-12);
    let model = mat4x4<f32>(pose[0], pose[1], pose[2], pose[3]);
    let world = model * vec4<f32>(p, 1.0);
    var out: VertexOut;
    out.clip = u.view_proj * world;
    // As the CPU path's Unorm8 colour: red the material light factor (0x80 = 1.0), green its cloth flag; alpha
    // 0x80 = opaque.
    let code = u32(v.mat.y + 0.5);
    out.color = vec4<f32>(round(v.mat.x * 128.0) / 255.0, f32(code & 1u), 128.0 / 255.0, round(pose[4].x * 128.0) / 255.0);
    out.uv = v.uv;
    out.world = world.xyz;
    out.normal = normalize((model * vec4<f32>(nn, 0.0)).xyz);
    out.depth = out.clip.w;
    out.flash = pose[4].yz;
    let lamp = actor_lamp(bitcast<u32>(pose[4].w), model[3].xyz, out.normal);
    out.point = lamp.light;
    // lights.y: the material's shine (render::shine_code); z, w the room shear (k.x, k.z as halves, floor y) with
    // area bit 0x40000 while there is one (lit_actor).
    out.lights = vec4<u32>(lamp.slot, code >> 1u, pack2x16float(pose[6].xy), bitcast<u32>(pose[6].z));
    out.shine = shine_texgen(code >> 1u, world.xyz, out.normal);
    out.area = u32(pose[5].x) | select(0u, 0x40000u, any(pose[6].xy != vec2<f32>(0.0)));
    out.tint = pose[5].yzw;
    out.nscale = 1.0;
    return out;
}

// PS2 Accuracy's disintegrate (render/disint.rs): each triangle's state, 8 vec4s ((taken, born, drift, 0), the world
// corners, the world normals, the tumble rates; render/disint.wgsl takes them), and the clock in seconds.
@group(2) @binding(3) var<storage, read> dis_tris: array<vec4<f32>>;
@group(2) @binding(4) var<uniform> dis_clock: vec4<f32>;

// x, then y, then z of a turn about each axis, applied z first (portfix's piece).
fn dis_turn(a: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    var q = vec3<f32>(v.x * c.z - v.y * s.z, v.x * s.z + v.y * c.z, v.z);
    q = vec3<f32>(q.x * c.y + q.z * s.y, q.y, q.z * c.y - q.x * s.y);
    return vec3<f32>(q.x, q.y * c.x - q.z * s.x, q.y * s.x + q.z * c.x);
}

// A taken triangle as the PS2 throws it (mt00's `disg` element): 40 ticks, rising 0.012 a tick plus its drift
// (y is down), shrinking from (0.8, 0.8, 1) to 0.02 about its corners summed x 0.333, tumbling at its rates. Others
// collapse.
@vertex
fn vs_dis_piece(v: SkinIn, @builtin(vertex_index) vi: u32) -> VertexOut {
    var out = skin(v);
    let b = (vi / 3u) * 8u;
    let head = dis_tris[b];
    let t = (dis_clock.x - head.y) * 60.0;
    if (head.x == 0.0 || t >= 40.0 || t < 0.0) {
        out.clip = vec4<f32>(0.0);
        return out;
    }
    let cen = (dis_tris[b + 1u].xyz + dis_tris[b + 2u].xyz + dis_tris[b + 3u].xyz) * 0.333;
    let k = 1.0 - (1.0 - 0.02) * t / 40.0;
    let spin = dis_tris[b + 7u].xyz * t;
    let c = vi % 3u;
    let q = dis_turn(spin, (dis_tris[b + 1u + c].xyz - cen) * vec3<f32>(0.8 * k, 0.8 * k, k));
    let world = cen + q - vec3<f32>(0.0, (0.012 + head.z) * t, 0.0);
    out.world = world;
    out.clip = u.view_proj * vec4<f32>(world, 1.0);
    out.depth = out.clip.w;
    out.normal = dis_turn(spin, dis_tris[b + 4u + c].xyz);
    out.shine = shine_texgen(out.lights.y, world, out.normal);
    return out;
}

// The upscaler's actor motion (render/upscale): this frame's skinned position against last frame's, from the pose
// region the actor had then (group 3 at its old offset; its current one when it was not posed), both through the
// matrices without the jitter.
struct MotionU {
    vp: mat4x4<f32>,
    prev_vp: mat4x4<f32>,
    // Render size, last frame's part clock (area_info.y).
    size: vec4<f32>,
    prev_voyage: mat4x4<f32>,
};
@group(3) @binding(20) var<storage, read> prev_pose: array<vec4<f32>>;
@group(3) @binding(21) var<uniform> motion_u: MotionU;

fn skin_prev(v: SkinIn) -> vec3<f32> {
    let a = 7u + 3u * v.bones.x;
    let b = 7u + 3u * v.bones.y;
    var p = qrot(prev_pose[a], prev_pose[a + 2u].xyz * v.p0) + prev_pose[a + 1u].xyz * v.w.x
        + qrot(prev_pose[b], prev_pose[b + 2u].xyz * v.p1) + prev_pose[b + 1u].xyz * v.w.y;
    let c = v.cloth & 0x7fffffffu;
    if (c != 0u && (v.cloth & 0x80000000u) != 0u && prev_pose[c].w == 1.0) {
        p = prev_pose[c].xyz;
    }
    let model = mat4x4<f32>(prev_pose[0], prev_pose[1], prev_pose[2], prev_pose[3]);
    return (model * vec4<f32>(p, 1.0)).xyz;
}

struct MotionOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) cur: vec4<f32>,
    @location(1) prev: vec4<f32>,
    // The actors' texture coordinates, for fs_actor_motion's alpha test.
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_skinned_motion(v: SkinIn) -> MotionOut {
    let s = skin(v);
    var out: MotionOut;
    out.clip = s.clip;
    out.cur = motion_u.vp * vec4<f32>(s.world, 1.0);
    out.prev = motion_u.prev_vp * vec4<f32>(skin_prev(v), 1.0);
    out.uv = s.uv;
    return out;
}

// Moving scenery: door and lift parts at this and last frame's clock, a voyage's world through this and last frame's
// matrix. Every other instance is left out (pushed past the far plane).
@vertex
fn vs_scenery_motion(v: VertexIn) -> MotionOut {
    let part = u32(v.band.z);
    let voyaged = v.band.w != 0.0;
    var out: MotionOut;
    if (part == 0u && !voyaged) {
        out.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
        return out;
    }
    var model = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    var prev = model;
    if (part != 0u) {
        model = model * part_matrix(part);
        prev = prev * part_matrix_at(part, motion_u.size.z);
    }
    if (voyaged) {
        model = u.voyage * model;
        prev = motion_u.prev_voyage * prev;
    }
    let world = model * vec4<f32>(v.pos, 1.0);
    out.clip = u.view_proj * world;
    out.cur = motion_u.vp * world;
    out.prev = motion_u.prev_vp * (prev * vec4<f32>(v.pos, 1.0));
    return out;
}

// Previous minus current position in render pixels (y down); alpha 1 marks the pixel as the actor's.
fn motion_px(i: MotionOut) -> vec4<f32> {
    let d = i.prev.xy / i.prev.w - i.cur.xy / i.cur.w;
    return vec4<f32>(d.x * 0.5 * motion_u.size.x, -d.y * 0.5 * motion_u.size.y, 0.0, 1.0);
}

@fragment
fn fs_motion(i: MotionOut) -> @location(0) vec4<f32> {
    return motion_px(i);
}

// An actor's motion where its colour pass kept the pixel: actor_colour's alpha test (same texture, bias and
// threshold), so what shows through a cut-out keeps the camera's motion.
@fragment
fn fs_actor_motion(i: MotionOut) -> @location(0) vec4<f32> {
    if (textureSampleBias(tex, samp, i.uv, u.lod.x).a < 0.3) {
        discard;
    }
    return motion_px(i);
}

// The shadow silhouette (render/shadow.rs, FUN_100329e0): the actor drawn flat white from its light, through the
// caster's matrix at group 3 (a dynamic offset into the casters' outputs).
@group(3) @binding(0) var<storage, read> sil_vp: mat4x4<f32>;

@vertex
fn vs_skinned_silhouette(v: SkinIn) -> VertexOut {
    var out = skin(v);
    out.clip = sil_vp * vec4<f32>(out.world, 1.0);
    return out;
}

// Dynamic shadows (render/worldshadow.rs): a character into the characters' map, as the silhouette through the map's
// matrix at group 3, cut out by actor_colour's alpha test (hair cards, fringes and lace cast their cut shape);
// the lamps' maps as well. Indoors one whose own room light is not the map's goes in sheared along it (room_sheared),
// so its shadow on its floor falls from the lamp as seen from where it stands; zero everywhere else.
@vertex
fn vs_char_shadow(v: SkinIn) -> VertexOut {
    var out = skin(v);
    var at = out.world;
    if (any(pose[6].xy != vec2<f32>(0.0))) {
        at = room_sheared(at, pose[6].xyz);
    }
    out.clip = sil_vp * vec4<f32>(at, 1.0);
    return out;
}

// The near map's square erased from the characters' map (worldshadow::near_square, through a scissor): the far plane.
@vertex
fn vs_char_erase(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 1.0, 1.0);
}

@fragment
fn fs_char_cut(in: VertexOut) {
    if (textureSampleBias(tex, samp, in.uv, u.lod.x).a < 0.3) {
        discard;
    }
}

// World sun shadows (render/worldshadow.rs): the scenery's depth through the cascade's matrix at group 3, its LOD
// band as the scene's (a collapsed instance stays collapsed); cut-outs keep their alpha test. With Model Detail
// above Retail every placement casts from its high mesh (Detail::casters), so a cached map holds no stale mesh.
@vertex
fn vs_world_sun(v: VertexIn) -> VertexOut {
    var out = scenery(v, u.lod.z != 0.0 || u.lod.y != 1.0);
    if (any(out.clip != vec4<f32>(0.0))) {
        out.clip = sil_vp * vec4<f32>(out.world, 1.0);
    }
    return out;
}

@fragment
fn fs_world_cut(in: VertexOut) {
    let a = textureSample(tex, samp, in.uv).a * in.color.a * 2.0;
    if (a <= 96.0 / 255.0) {
        discard;
    }
}

// TFACTOR 0x80FFFFFF selected for colour and alpha (textures ignored, so cutouts fill solid).
@fragment
fn fs_silhouette() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0);
}

// The actor shine overlay (scheduler ops 0x40..0x47): U / V scroll, TFACTOR (RGBA 0..1).
struct ShineU {
    uv: vec4<f32>,
    tf: vec4<f32>,
};
@group(3) @binding(0) var<uniform> shine: ShineU;

// The skinned vertices as words (SkinVertex, 21 a vertex: n0 at 3, n1 at 9, bones at 12), for the wrap.
@group(3) @binding(1) var<storage, read> shine_verts: array<u32>;

fn shine_coords(i: u32) -> vec2<f32> {
    let o = 21u * i;
    let w = &shine_verts;
    let n0 = vec3<f32>(bitcast<f32>((*w)[o + 3u]), bitcast<f32>((*w)[o + 4u]), bitcast<f32>((*w)[o + 5u]));
    let n1 = vec3<f32>(bitcast<f32>((*w)[o + 9u]), bitcast<f32>((*w)[o + 10u]), bitcast<f32>((*w)[o + 11u]));
    let a = 7u + 3u * (*w)[o + 12u];
    let b = 7u + 3u * (*w)[o + 13u];
    let n = qrot(pose[a], n0) + qrot(pose[b], n1);
    let len = length(n);
    let nn = select(vec3<f32>(0.0), n / len, len > 1e-12);
    let model = mat4x4<f32>(pose[0], pose[1], pose[2], pose[3]);
    let wn = normalize((model * vec4<f32>(nn, 0.0)).xyz);
    return vec2<f32>(0.5 * wn.x + 0.5 + shine.uv.x, 0.5 * wn.y + 0.5 + shine.uv.y);
}

// FUN_1002b6e0's second pass: texture coordinates from the camera-space normal through the inverse view rotation
// (the world normal), x 0.5 + 0.5, plus the scroll. With 0040 Off (uv.z = 1, D3DRS_WRAP0 = 7) each coordinate runs the
// short way round the 0 / 1 seam across a triangle: taken relative to the triangle's first corner.
@vertex
fn vs_skinned_shine(v: SkinIn, @builtin(vertex_index) vi: u32) -> VertexOut {
    var out = skin(v);
    out.uv = vec2<f32>(0.5 * out.normal.x + 0.5 + shine.uv.x, 0.5 * out.normal.y + 0.5 + shine.uv.y);
    if (shine.uv.z > 0.5) {
        let first = shine_coords(vi - vi % 3u);
        let d = out.uv - first;
        out.uv = first + d - round(d);
    }
    return out;
}

// Stages MODULATE2X(TEXTURE, DIFFUSE white), MODULATE2X(CURRENT, TFACTOR), added SRCALPHA / ONE. Texture alpha comes
// doubled from the upload. Fog fades it out *(inf: the base pass's fog state)*.
@fragment
fn fs_actor_shine(in: VertexOut) -> @location(0) vec4<f32> {
    let t = textureSampleBias(tex, samp, in.uv, u.lod.x);
    let rgb = clamp(clamp(2.0 * t.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 2.0 * shine.tf.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let a = clamp(clamp(t.a, 0.0, 1.0) * 2.0 * shine.tf.a, 0.0, 1.0);
    let dist = distance(in.world, u.eye.xyz);
    let fog = clamp((dist - u.fog.x) / (u.fog.y - u.fog.x), 0.0, 1.0);
    // D3D8 fogs the pass's colour toward the fog colour before the add (the base pass's fog state stays on).
    let o = mix(rgb, u.fog_color.rgb, fog);
    return vec4<f32>(select(o, pow(o, vec3<f32>(1.0 / 2.2)), u.fog.z > 0.5), a);
}

// The actor refraction pass (scheduler ops 0x48 / 0x49): a = (L, r, k, 0), p = (P00, P11, 0, 0).
struct RefrU {
    a: vec4<f32>,
    p: vec4<f32>,
};
@group(3) @binding(0) var<uniform> refr: RefrU;

// D3DTS_TEXTURE0 = PROJ x T(0.5, -0.5 scale, 0.5 offset) + (L P11, L P22) on _41 / _42, CAMERASPACEPOSITION, COUNT4 |
// PROJECTED: the pixel's screen uv shifted by (L P11, L P22) / w (right and down).
@vertex
fn vs_skinned_refract(v: SkinIn) -> VertexOut {
    var out = skin(v);
    let c = out.clip;
    out.uv = vec2<f32>(0.5 * c.x + 0.5 * c.w + refr.a.x * refr.p.x, -0.5 * c.y + 0.5 * c.w + refr.a.x * refr.p.y);
    out.depth = c.w;
    return out;
}

// Stage 0 colour = the copy, alpha MODULATE2X(copy, TFACTOR r); stage 1 colour MODULATE2X(CURRENT, 0x80), alpha
// MODULATE4X(CURRENT, r); times the draw alpha k (retail composites a translucent actor at k); fogged as the base pass.
@fragment
fn fs_actor_refract(in: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSampleBias(tex, samp, in.uv / in.depth, u.lod.x);
    let enc = u.fog.z > 0.5;
    let lin = select(c.rgb, pow(c.rgb, vec3<f32>(2.2)), enc);
    let rgb = min(lin * 2.0 * (128.0 / 255.0), vec3<f32>(1.0));
    let a0 = min(2.0 * c.a * refr.a.y, 1.0);
    let a = min(4.0 * a0 * refr.a.y, 1.0) * refr.a.z;
    let dist = distance(in.world, u.eye.xyz);
    let fog = clamp((dist - u.fog.x) / (u.fog.y - u.fog.x), 0.0, 1.0);
    let o = mix(rgb, u.fog_color.rgb, fog);
    return vec4<f32>(select(o, pow(o, vec3<f32>(1.0 / 2.2)), enc), a);
}

// FFXI vertex colours are half intensity (0x80 = 1.0).
fn shade(in: VertexOut, color: vec4<f32>) -> vec4<f32> {
    let dist = distance(in.world, u.eye.xyz);
    let fog = clamp((dist - u.fog.x) / (u.fog.y - u.fog.x), 0.0, 1.0);
    let rgb = mix(color.rgb, u.fog_color.rgb, fog);
    // fog.z = 1 when the target is not sRGB and gamma has to be applied here.
    return vec4<f32>(select(rgb, pow(rgb, vec3<f32>(1.0 / 2.2)), u.fog.z > 0.5), 1.0);
}

// FUN_1017c9c0: a '#' placement (+0xd6 = 2) samples stage 0 with ADDRESSU / ADDRESSV CLAMP (samp_clamp), the rest
// WRAP. The derivatives are taken first, in uniform control flow, and the clamped sample uses them.
fn tex0(in: VertexOut) -> vec4<f32> {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let t = textureSampleBias(tex, samp, in.uv, u.lod.x);
    if ((in.area & 0x4000u) != 0u) {
        // The LOD bias as a scale of the derivatives (a gradient sample takes no bias).
        let k = exp2(u.lod.x);
        return textureSampleGrad(tex_clamp, samp_clamp, in.uv, dx * k, dy * k);
    }
    return t;
}

// Most scenery is opaque; its texture alpha carries something other than coverage.
@fragment
fn fs_opaque(in: VertexOut) -> @location(0) vec4<f32> {
    if (u.sun.w > 0.5) {
        return lit_zone(in, tex0(in));
    }
    return shade(in, tex0(in) * in.color * 2.0);
}

// The gear shine's images (group 3 of the skinned actor passes): the actor's `evev` image (the sphere map) and the
// `cubemap spec` cube (the highlight; every face black, alpha 0x80, but -Z), LINEAR, CLAMP, MIPFILTER NONE.
@group(3) @binding(24) var shine_env: texture_2d<f32>;
@group(3) @binding(25) var shine_cube: texture_cube<f32>;
@group(3) @binding(26) var shine_samp: sampler;

// FUN_1002dc10's shine stage for a material that has one: stage 0 alpha MODULATE2X(TEXTURE, TFACTOR) with TFACTOR's
// alpha ftol(strength / 2) (our texture alpha comes doubled, so t.a x TF), stage 1 MODULATEALPHA_ADDCOLOR(CURRENT,
// TEXTURE) and alpha ADD(CURRENT, TEXTURE): rgb + a0 x the shine texel (in the shaders' gamma space), a0 + its alpha
// (the images' alpha doubled too). Stage 1 also leaves out the plain path's MODULATE2X x TFACTOR, whose rgb is 0x80.
// Returns (what to add, the alpha the test sees); none: (0, the texel's alpha).
fn gear_shine(in: VertexOut, t: vec4<f32>) -> vec4<f32> {
    let code = in.lights.y;
    let kind = code & 3u;
    if (kind == 0u) {
        return vec4<f32>(0.0, 0.0, 0.0, t.a);
    }
    var s: vec4<f32>;
    if (kind == 2u) {
        s = textureSampleLevel(shine_env, shine_samp, in.shine.xy, 0.0);
    } else if (u.ps2.x > 0.5) {
        s = textureSampleLevel(shine_cube, shine_samp, ps2_spot(in.shine), 0.0);
    } else {
        s = textureSampleLevel(shine_cube, shine_samp, in.shine, 0.0);
    }
    let a0 = clamp(t.a * f32(code >> 2u) / 255.0, 0.0, 1.0);
    let a = clamp(a0 + 0.5 * s.a, 0.0, 1.0);
    if (u.ps2.x > 0.5) {
        // PS2 Accuracy: the PC reads the PS2's alpha (0x80 = 1.0) as 0xff = 1.0, half the shine. The sphere map at
        // twice the strength; the highlight white light at TFACTOR half light 0's diffuse, x 4 (as portfix measured).
        if (kind == 2u) {
            return vec4<f32>(min(2.0 * a0 * to_gamma(s.rgb), vec3<f32>(1.0)), a);
        }
        return vec4<f32>(a0 * min(2.0 * to_gamma(s.rgb) * actor_light(in), vec3<f32>(1.0)), a);
    }
    return vec4<f32>(a0 * to_gamma(s.rgb), a);
}

// PS2 Accuracy's highlight: the spot image spread over the whole sphere of directions about -z, as portfix rebuilt the
// cube from it. A reflection at angle th from -z reads the image at radius 0.6 sin(th / 2), 0.5 its edge (the image
// reaches 112 degrees out, the PC's face 45); past the image's square, the black of the cube's other faces. The
// reflection is unflipped, so the spot sits on reflections that run away from the camera. Returns the cube direction of that texel of face -Z (D3D: u = (1 - x / |z|) / 2, v = (1 - y /
// |z|) / 2).
fn ps2_spot(r: vec3<f32>) -> vec3<f32> {
    let d = r / max(length(r), 1e-6);
    let th = acos(clamp(-d.z, -1.0, 1.0));
    let rad = 0.6 * sin(0.5 * th);
    let side = vec2<f32>(-d.x, -d.y);
    let len = length(side);
    let uv = vec2<f32>(0.5) + select(vec2<f32>(0.0), side / len, len > 1e-6) * rad;
    if (any(abs(uv - 0.5) > vec2<f32>(0.5))) {
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    return vec3<f32>(1.0 - 2.0 * uv.x, 1.0 - 2.0 * uv.y, -1.0);
}

// Light 0 of an actor (lit_actor's): the zone's or its area's actor light, or the scenery's for one lit as the scenery.
fn actor_light(in: VertexOut) -> vec3<f32> {
    let bg = (in.area & 0x10000u) != 0u;
    let slot = in.area & 0xffffu;
    var color = select(u.actor_color.rgb, u.sun_color.rgb, bg);
    if (slot != 0u && areas[slot].sun.w > 0.5) {
        color = select(areas[slot].actor_color.rgb, areas[slot].sun_color.rgb, bg);
    }
    return boost(color);
}

// Characters carry no baked lighting: shade by the normal. Placeholder until the D3D8 light setup is known.
@fragment
fn fs_actor(in: VertexOut) -> @location(0) vec4<f32> {
    return actor_colour(in, vec4<f32>(0.0, 0.0, 0.0, -1.0));
}

// The skinned actors: with the gear shine.
@fragment
fn fs_skin(in: VertexOut) -> @location(0) vec4<f32> {
    return actor_colour(in, gear_shine(in, textureSampleBias(tex, samp, in.uv, u.lod.x)));
}

// `sh`: gear_shine's (add, test alpha), or test alpha -1 for none.
fn actor_colour(in: VertexOut, sh: vec4<f32>) -> vec4<f32> {
    let texel = textureSampleBias(tex, samp, in.uv, u.lod.x);
    if (select(sh.a, texel.a, sh.a < 0.0) < 0.3) {
        discard;
    }
    // Vertex alpha carries the model colour alpha (0x80 = 1.0).
    let alpha = clamp(in.color.a * 2.0, 0.0, 1.0);
    if (u.sun.w > 0.5) {
        return vec4<f32>(lit_actor(in, texel, sh.rgb).rgb, alpha);
    }
    let diffuse = max(dot(normalize(in.normal), normalize(-u.light.xyz)), 0.0);
    // This placeholder (no zone lighting yet) works in linear and unclamped: the shine goes in as a plain add there.
    let lit = texel.rgb * (u.light.w + (1.0 - u.light.w) * diffuse) * in.tint + from_gamma(sh.rgb);
    return vec4<f32>(shade(in, vec4<f32>(lit, 1.0)).rgb, alpha);
}

// A faded actor's offscreen pass (FUN_1002b6e0 with FUN_1001d240 on): drawn opaque, alpha test only (ALPHAREF 0x45,
// TFACTOR alpha fixed 0x80), into a target cleared to 0; render_faded then blends it as one quad.
@fragment
fn fs_actor_solid(in: VertexOut) -> @location(0) vec4<f32> {
    let c = actor_colour(in, gear_shine(in, textureSampleBias(tex, samp, in.uv, u.lod.x)));
    return vec4<f32>(c.rgb, 1.0);
}

struct FadedOut {
    @builtin(position) clip: vec4<f32>,
};

@vertex
fn vs_faded(@builtin(vertex_index) i: u32) -> FadedOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    var out: FadedOut;
    out.clip = vec4<f32>(p, 0.0, 1.0);
    return out;
}

// Zeroes the offscreen target where a faded actor is about to be drawn (under its scissor rect).
@fragment
fn fs_faded_clear(in: FadedOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

// FUN_1001d3b0: the offscreen target over the viewport, point sampled, colour MODULATE2X(TEX, 0x80 grey) = the
// texel, alpha MODULATE2X(fade alpha, TEX alpha); SRCALPHA / INVSRCALPHA, z off. refr.a.z = the fade alpha (1 = 0x80).
@fragment
fn fs_faded(in: FadedOut) -> @location(0) vec4<f32> {
    let c = textureLoad(tex, vec2<i32>(in.clip.xy), 0);
    return vec4<f32>(c.rgb, clamp(c.a * refr.a.z, 0.0, 1.0));
}

// Placements named '_': D3DRS_ALPHAFUNC GREATER, ALPHAREF 0x60 on alpha = tex.a x vertex.a x 4 (MODULATE4X; ours with
// the texture alpha already doubled).
@fragment
fn fs_alpha_test(in: VertexOut) -> @location(0) vec4<f32> {
    let color = tex0(in) * in.color * 2.0;
    if (color.a <= 96.0 / 255.0) {
        discard;
    }
    if (u.sun.w > 0.5) {
        return lit_zone(in, tex0(in));
    }
    return shade(in, color);
}

// MMB models with bit 31: blended by that alpha (SRCALPHA / INVSRCALPHA), alpha-tested only on '_' placements.
fn blended(in: VertexOut) -> vec4<f32> {
    let t = tex0(in);
    let a = clamp(t.a * in.color.a * 2.0, 0.0, 1.0);
    if (u.sun.w > 0.5) {
        return vec4<f32>(lit_zone(in, t).rgb, a);
    }
    return vec4<f32>(shade(in, t * in.color * 2.0).rgb, a);
}

@fragment
fn fs_blend(in: VertexOut) -> @location(0) vec4<f32> {
    return blended(in);
}

@fragment
fn fs_blend_test(in: VertexOut) -> @location(0) vec4<f32> {
    let c = blended(in);
    if (c.a <= 96.0 / 255.0) {
        discard;
    }
    return c;
}

// ---- D3D8 fixed-function zone lighting (dat/weather.rs; FUN_10174610, FUN_10008d60 defaults) ----
// Retail: COLORVERTEX on, DIFFUSE/AMBIENT material source = vertex colour, stage 0 COLOROP MODULATE2X,
// ALPHAOP MODULATE4X, table fog LINEAR on view depth. Maths in gamma space as on D3D8.

fn to_gamma(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

fn from_gamma(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn d3d_out(in: VertexOut, rgb: vec3<f32>) -> vec4<f32> {
    return d3d_out_fog(in, rgb, u.fog_color.rgb);
}

fn d3d_out_fog(in: VertexOut, rgb: vec3<f32>, fog_color: vec3<f32>) -> vec4<f32> {
    let f = clamp((u.fog.y - in.depth) / (u.fog.y - u.fog.x), 0.0, 1.0);
    let c = mix(fog_color, rgb, f);
    return vec4<f32>(select(pow(c, vec3<f32>(2.2)), c, u.fog.z > 0.5), 1.0);
}

// lit = clamp(vc * (ambient bytes / 255 + sun * max(N.-L, 0))); out = tex * lit * 2. The light, ambient and fog are the zone's,
// or the area's (FUN_10183da0: FUN_10188ca0 lights, FUN_10188e00 ambient, FUN_10189120 fog).
fn lit_zone(in: VertexOut, t: vec4<f32>) -> vec4<f32> {
    let s = surface(in);
    var sun = u.sun.xyz;
    var sun_color = u.sun_color.rgb;
    var ambient = u.ambient.rgb;
    var fog_color = u.fog_color.rgb;
    var fog = u.fog.xy;
    let slot = in.area & 0x3fffu;
    if (slot != 0u && areas[slot].sun.w > 0.5) {
        let a = areas[slot];
        sun = a.sun.xyz;
        sun_color = a.sun_color.rgb;
        ambient = a.ambient.rgb;
        fog_color = a.fog_color.rgb;
        fog = select(a.fog.xy, u.fog.xy, (in.area & 0x8000u) != 0u);
    }
    let n = s.nl;
    let v = normalize(u.eye.xyz - in.world);
    let albedo = to_gamma(t.rgb);
    let f0 = mix(vec3<f32>(0.04), albedo, s.metal);
    // Config 0017 (FUN_10174610): on, the one eased light and vertex fog over the eye range; off, the sun and the
    // moon as two lights (the zone's, or the area's) and table fog over the view depth.
    var direct = boost(sun_color) * max(dot(n, -sun), 0.0);
    var spec = boost(sun_color) * specular(s, v, -sun, f0);
    var d = in.range;
    // Dynamic shadows (ours): the zone's light only (an area's own light has no map; sun_lit).
    let shadowed = sun_shadowed();
    // The baked vertex light shaded by the map against the key light (ours: retail's 0017 bump scales only the
    // directional diffuse, but FFXI's light is mostly baked, so the maps would hardly show).
    var key = -sun;
    if (u.modes.x < 0.5) {
        key = -u.two[0].xyz;
    }
    let geo = normalize(in.normal);
    let relief = clamp(1.0 + 0.5 * u.modes.w * (dot(n, key) - dot(geo, key)), 0.3, 2.0);
    // The lamps' light as it reaches the colour, for the lamp fill (lamp_fill; the direct terms take vc the same).
    let points = point_lights(in.lights, in.world, n);
    let vc = in.color.rgb * relief * in.nscale;
    let lamp_in = vc * points + in.point;
    // Their colour: the per-vertex part has the surface's colour in it, taken back out (not below 0.05 of it).
    let lamp_hue = points + in.point / max(vc, vec3<f32>(0.05));
    if (u.modes.x < 0.5) {
        var two = u.two;
        if (slot != 0u && areas[slot].sun.w > 0.5) {
            two = areas[slot].two;
        }
        var lit_sun = boost(two[1].rgb) * two[1].w * max(dot(n, -two[0].xyz), 0.0);
        var lit_moon = boost(two[3].rgb) * two[3].w * max(dot(n, -two[2].xyz), 0.0);
        var spec_sun = boost(two[1].rgb) * two[1].w * specular(s, v, -two[0].xyz, f0);
        var spec_moon = boost(two[3].rgb) * two[3].w * specular(s, v, -two[2].xyz, f0);
        // The map is cast by one of the two (the zone's light, sun by day, moon by night): only that one's term
        // is shaded, the one whose direction lies nearer the map's (its Material Maps highlight too).
        if (shadowed) {
            let w = sun_lit(slot, in.world, normalize(in.normal));
            let to_map = wsh.misc.yzw;
            if (dot(normalize(two[0].xyz), to_map) >= dot(normalize(two[2].xyz), to_map)) {
                spec_sun = spec_sun * lamp_fill(w, vc * lit_sun, lamp_in);
                lit_sun = lamp_fill_rgb(lit_sun, w, vc * lit_sun, lamp_in, lamp_hue);
            } else {
                spec_moon = spec_moon * lamp_fill(w, vc * lit_moon, lamp_in);
                lit_moon = lamp_fill_rgb(lit_moon, w, vc * lit_moon, lamp_in, lamp_hue);
            }
        }
        direct = lit_sun + lit_moon;
        spec = spec_sun + spec_moon;
        d = in.depth;
    } else if (shadowed && any(direct > vec3<f32>(0.0))) {
        let w = sun_lit(slot, in.world, normalize(in.normal));
        spec = spec * lamp_fill(w, vc * direct, lamp_in);
        direct = lamp_fill_rgb(direct, w, vc * direct, lamp_in, lamp_hue);
    }
    // Every N.L takes the normal's length (NORMALIZENORMALS off).
    let lit = clamp(in.color.rgb * relief * (ambient_rs(ambient) / 255.0 * s.sky + in.nscale * (direct + points)) + in.point, vec3<f32>(0.0), vec3<f32>(1.0));
    // Material Maps: metal takes half the diffuse (no reflections to stand in), specular under the baked vertex light.
    let shadow = clamp(in.color.rgb * 2.0, vec3<f32>(0.0), vec3<f32>(1.0)) * in.nscale;
    // Indoors the characters' shadows take a flat part of it all (room_lit).
    let room = room_lit(slot, in.world, normalize(in.normal));
    let rgb = clamp(albedo * lit * 2.0 * (1.0 - 0.5 * s.metal) + spec * shadow, vec3<f32>(0.0), vec3<f32>(1.0)) * room;
    let f = clamp((fog.y - d) / (fog.y - fog.x), 0.0, 1.0);
    let c = mix(fog_color, rgb, f);
    return vec4<f32>(select(pow(c, vec3<f32>(2.2)), c, u.fog.z > 0.5), 1.0);
}

// Config 0017's type-3 meshes (FUN_10175ac0 case 3, ps.1.1 at 0x1036b264): the normal map against the interpolated
// light, r1 = sat(t1_bx2 . v1_bx2); r1 = r1 x t2 + t3 with t2 = sat(diffuse x vc) and t3 = sat((ambient + point lights)
// x vc); rgb = 2 r1 t0. Fog by the view depth (the vertex shader's oFog). The ambient constant is FUN_10188fa0's:
// the env's ambient through the windowed boost (capped at 1) x 0.5, not rounded to bytes.
@group(2) @binding(0) var bump_tex: texture_2d<f32>;
@group(2) @binding(1) var bump_samp: sampler;

@fragment
fn fs_bump(in: VertexOut) -> @location(0) vec4<f32> {
    // Material Maps: our maps where the texture has them (the flat pair is 1 x 1), retail's Bp bump where it has none.
    if (u.modes.z > 0.5 && textureDimensions(mat_normal).x > 1u) {
        return lit_zone(in, tex0(in));
    }
    let t0 = tex0(in);
    let t1 = textureSampleBias(bump_tex, bump_samp, in.uv, u.lod.x).rgb;
    var sun_color = u.sun_color.rgb;
    var ambient = u.ambient.rgb;
    var fog_color = u.fog_color.rgb;
    var fog = u.fog.xy;
    let slot = in.area & 0x3fffu;
    if (slot != 0u && areas[slot].sun.w > 0.5) {
        let a = areas[slot];
        sun_color = a.sun_color.rgb;
        ambient = a.ambient.rgb;
        fog_color = a.fog_color.rgb;
        fog = select(a.fog.xy, u.fog.xy, (in.area & 0x8000u) != 0u);
    }
    let n = normalize(in.normal);
    // Dynamic shadows (ours) take the sun's term, as lit_zone's; indoors a flat part of it all (room_lit).
    var r1 = clamp(dot(t1 * 2.0 - 1.0, in.tsl * 2.0 - 1.0), 0.0, 1.0);
    let t2 = clamp(boost(sun_color) * in.color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let points = point_lights(in.lights, in.world, n);
    // Night Shadows Moonlit: what the fill brings back, in the lamps' colour on the surface's (lamp_fill_rgb).
    var filled = vec3<f32>(0.0);
    if (r1 > 0.0 && sun_shadowed()) {
        let w = sun_lit(slot, in.world, n);
        let hue = points + in.point / max(in.color.rgb, vec3<f32>(0.05));
        let sun_term = r1 * min(boost(sun_color), vec3<f32>(1.0));
        filled = (lamp_fill_rgb(sun_term, w, r1 * t2, points * in.color.rgb + in.point, hue) - sun_term * w) * in.color.rgb;
        r1 = r1 * w;
    }
    let t3 = clamp((min(boost(ambient), vec3<f32>(1.0)) * 0.5 + points) * in.color.rgb + in.point, vec3<f32>(0.0), vec3<f32>(1.0));
    // The fill joins t3, so with none the sum is as it was to the bit (r1 x t2 + t3 may be fused).
    let rgb = clamp(2.0 * (r1 * t2 + (t3 + filled)) * to_gamma(t0.rgb), vec3<f32>(0.0), vec3<f32>(1.0)) * room_lit(slot, in.world, n);
    let f = clamp((fog.y - in.depth) / (fog.y - fog.x), 0.0, 1.0);
    let c = mix(fog_color, rgb, f);
    return vec4<f32>(select(pow(c, vec3<f32>(2.2)), c, u.fog.z > 0.5), 1.0);
}

// The share of an actor's ambient a full sun shadow takes away (ours; sun_lit's strength scales it).
const ACTOR_SHADE_AMBIENT: f32 = 0.5;

// Actors: no vertex colour; material diffuse 0.5, ambient 0x80 / 128 = 1 (DAT_10346380, FUN_1002a8c0). Lit by the
// zone, or by the area they stand in (the actor update FUN_1018b9a0 and draw FUN_1018b9e0 / FUN_1018ba20 with vtable
// +0x188's area).
// `shine`: gear_shine's add, before the fog.
fn lit_actor(in: VertexOut, t: vec4<f32>, shine: vec3<f32>) -> vec4<f32> {
    let s = surface(in);
    // Area 0x10000: model +0xa8 set (event op 0x59 7 / 8), the scenery's lights (FUN_1018b9a0 mode 0).
    let bg = (in.area & 0x10000u) != 0u;
    let slot = in.area & 0xffffu;
    var sun = select(u.actor_sun.xyz, u.sun.xyz, bg);
    var color = select(u.actor_color.rgb, u.sun_color.rgb, bg);
    var ambient = select(u.actor_ambient.rgb, u.ambient.rgb, bg);
    var fog_color = u.fog_color.rgb;
    var fog = u.fog.xy;
    if (slot != 0u && areas[slot].sun.w > 0.5) {
        let a = areas[slot];
        sun = select(a.actor_sun.xyz, a.sun.xyz, bg);
        color = select(a.actor_color.rgb, a.sun_color.rgb, bg);
        ambient = select(a.actor_ambient.rgb, a.ambient.rgb, bg);
        fog_color = a.fog_color.rgb;
        fog = a.fog.xy;
    }
    color = boost(color);
    var ndl = max(dot(s.nl, -sun), 0.0);
    let albedo = to_gamma(t.rgb);
    var spec = color * specular(s, normalize(u.eye.xyz - in.world), -sun, mix(vec3<f32>(0.04), albedo, s.metal));
    // Dynamic shadows (ours): an actor in the shade of the zone's scenery or of a character (itself included) loses
    // its sun term (and its Material Maps highlight) as the ground does. The scenery's shade also takes part of its
    // ambient (ACTOR_SHADE_AMBIENT): the scenery has the shade of trees and walls baked into its vertex colours, an
    // actor has nothing of the kind, and under the actors' full ambient pale hair or gear in the shade stood out as if
    // lit. A character's shadow takes none of it: a collar under the chin would go dark below a face that, turned
    // edge-on to a high sun, had no sun term to lose. Indoors the characters' shadows take a flat part of it all
    // (room_lit), as the scenery's.
    // Lamp shadows (ours): the actor's lamp less what the characters in its slot (itself included) take.
    var lamp = in.point;
    let lamp_j = lamp_slot(in.lights.x);
    if (lamp_j != 0u && any(lamp > vec3<f32>(0.0))) {
        let at = plights[2u * (in.lights.x - 1u)].xyz;
        lamp = lamp * mix(1.0, lamp_left(lamp_j, at, in.world, normalize(in.normal), true), lamp_sh.info[lamp_j - 1u].z);
    }
    // Night Shadows Moonlit: the lamp the actor stands in fills both (lamp_fill), against the moon's whole colour,
    // not its term at this normal: the ambient share (shade) has no N.L, and one by N.L would jump at the lit edge.
    // What the fill brings back of the direct term comes in the lamp's colour (lamp_fill_rgb).
    var shade = 1.0;
    var filled = vec3<f32>(0.0);
    if (sun_shadowed() && !(slot != 0u && areas[slot].sun.w > 0.5)) {
        let gn = normalize(in.normal);
        let wl = world_lit(in.world, gn);
        let w = min(wl, chars_lit(in.world, gn)) * cloud_lit(in.world);
        shade = lamp_fill(wl, color, lamp);
        let shaded = lamp_fill(w, color, lamp);
        filled = lamp_fill_rgb(color * ndl, w, color, lamp, lamp) - color * ndl * w;
        ndl = ndl * w;
        spec = spec * shaded;
    }
    // D3DRS_AMBIENT (ambient_rs); the target flash mixes those bytes toward 220 and scales the fog colour
    // (FUN_100c94a0).
    // The blur effect (area bit 0x20000, FUN_100cb4e0): D3DRS_AMBIENT 0x707070 in place of the env's.
    let rs = select(ambient_rs(ambient), vec3<f32>(112.0), (in.area & 0x20000u) != 0u);
    let amb = floor(mix(rs, vec3<f32>(220.0), in.flash.x)) / 255.0;
    // The material's light factor f (red, 0x80 = 1.0): body meshes scale the ambient bytes (clamped) and the lights by it
    // (FUN_1002cdf0), cloth ones the lights and add emissive max(f - 1.5, 0) (FUN_100216a0).
    let mf = in.color.r * 255.0 / 128.0;
    let cloth = in.color.g > 0.5;
    let ga = select(min(floor(amb * 255.0 * mf) / 255.0, vec3<f32>(1.0)), amb, cloth);
    let em = select(0.0, max(mf - 1.5, 0.0), cloth);
    var occ = 1.0 - ACTOR_SHADE_AMBIENT * (1.0 - shade);
    // Indirect Light (ours): the sky the walls and roofs around hide takes its part of the ambient, outdoors (an area
    // with its own light is a room), not for those lit as the scenery. The scenery's shade above stands for the same
    // hidden sky, so the darker of the two counts, not both (together they left a silhouette under an arch).
    if (probe_u.info.x > 0.5 && !bg && !(slot != 0u && areas[slot].sun.w > 0.5)) {
        occ = min(occ, probe_ambient(in.world, s.nl));
    }
    let lit = clamp((ga * s.sky * occ + 0.5 * mf * (color * ndl + (lamp + filled))) * in.tint + em, vec3<f32>(0.0), vec3<f32>(1.0));
    // Material Maps: metal mirrors the sky (the room's ambient without one), blurred by roughness and dimmed with the
    // light the actor stands in.
    let v = normalize(u.eye.xyz - in.world);
    var env = mix(sky_at(reflect(-v, s.n)), sky_at(vec3<f32>(0.0, -0.7071, 0.7071)), s.rough);
    if (u.sky_info.x < 0.5) {
        env = amb;
    }
    let f90 = max(1.0 - s.rough, s.metal * 0.5);
    let fe = mix(albedo, vec3<f32>(f90), pow(1.0 - max(dot(s.n, v), 0.0), 5.0));
    let mirror = env * fe * s.metal * min(dot(lit, vec3<f32>(0.667)), 1.0) * in.tint;
    // Indoors a character's own shading from the room's map at half its strength (worldshadow::INDOOR_STRENGTH is
    // retail's silhouette on the floor; retail's never darkened the character itself).
    // One cast sheared along its own room light (area bit 0x40000) looks itself up where its shape went.
    let sheared = (in.area & 0x40000u) != 0u;
    let sh = vec3<f32>(unpack2x16float(in.lights.z), bitcast<f32>(in.lights.w));
    let room = mix(1.0, room_lit_sheared(slot, in.world, normalize(in.normal), sheared, sh), 0.5);
    let base = clamp(albedo * lit * 2.0 * (1.0 - 0.75 * s.metal) + spec * in.tint + mirror, vec3<f32>(0.0), vec3<f32>(1.0)) * room;
    let rgb = min(base + shine, vec3<f32>(1.0));
    let f = clamp((fog.y - in.depth) / (fog.y - fog.x), 0.0, 1.0);
    let c = mix(fog_color * in.flash.y, rgb, f);
    return vec4<f32>(select(pow(c, vec3<f32>(2.2)), c, u.fog.z > 0.5), 1.0);
}

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    var out: SkyOut;
    out.clip = vec4<f32>(p, 0.0, 1.0);
    out.ndc = p;
    return out;
}

fn sky_stop(k: u32) -> f32 {
    return u.sky_stops[k / 4u][k % 4u];
}

// Sky dome (FUN_1003cd20 / FUN_1003c800): 8 rings, elevation = stop * 90 degrees, linear between rings.
@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    let far = u.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let c = sky_at(normalize(far.xyz / far.w - u.eye.xyz));
    return vec4<f32>(select(pow(c, vec3<f32>(2.2)), c, u.fog.z > 0.5), 1.0);
}

// The sky dome's colour toward `ray` (gamma; Y down); the clear colour with no dome.
fn sky_at(ray: vec3<f32>) -> vec3<f32> {
    let e = asin(clamp(-ray.y, -1.0, 1.0)) / 1.5707963;
    var c = u.clear.rgb;
    if (u.sky_info.x > 0.5) {
        c = u.sky_colors[0].rgb;
        for (var k = 0u; k < 7u; k = k + 1u) {
            let a = sky_stop(k);
            let b = sky_stop(k + 1u);
            if (e >= a && b > a) {
                c = mix(u.sky_colors[k].rgb, u.sky_colors[k + 1u].rgb, clamp((e - a) / (b - a), 0.0, 1.0));
            }
        }
    }
    return c;
}

// Frustum culling (render/cull.rs, ours): cs_cull_vis marks each instance, cs_cull_compact copies each run's visible
// instances in order and writes its draws' indirect arguments.
struct CullRun {
    inst_start: u32,
    inst_end: u32,
    out_start: u32,
    args_start: u32,
    args_count: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
}
struct CullArg {
    index_count: u32,
    first_index: u32,
    base_vertex: u32,
    pad: u32,
}
// Word 0: where the argument bases (CullArg, 4 words each) start, word 1: where the runs' argument slots start; the
// runs (CullRun, 8 words each) from word 4 (render/cull.rs CullData::tables).
@group(3) @binding(0) var<storage, read> cull_tables: array<u32>;
// Per instance: its mesh's box centre, then half extents (model space).
@group(3) @binding(1) var<storage, read> cull_bounds: array<vec4<f32>>;
// Instances as the vertex buffer holds them, 28 words each (render::Instance).
@group(3) @binding(2) var<storage, read> cull_src: array<u32>;
@group(3) @binding(3) var<storage, read_write> cull_dst: array<u32>;
// DrawIndexedIndirect arguments, 5 words each.
@group(3) @binding(4) var<storage, read_write> cull_args: array<u32>;
@group(3) @binding(5) var<storage, read_write> cull_vis: array<u32>;
// Word 0: a camera list is in force (FUN_1017b510); then a bit per instance that may draw.
@group(3) @binding(6) var<storage, read> cull_mask: array<u32>;

fn cull_run(r: u32) -> CullRun {
    let b = 4u + r * 8u;
    return CullRun(cull_tables[b], cull_tables[b + 1u], cull_tables[b + 2u], cull_tables[b + 3u], cull_tables[b + 4u], 0u, 0u, 0u);
}

fn cull_arg_base(slot: u32) -> CullArg {
    let b = cull_tables[0] + slot * 4u;
    return CullArg(cull_tables[b], cull_tables[b + 1u], cull_tables[b + 2u], 0u);
}

const INST_WORDS: u32 = 28u;

fn cull_col(i: u32, k: u32) -> vec4<f32> {
    let b = i * INST_WORDS + k * 4u;
    return vec4<f32>(bitcast<f32>(cull_src[b]), bitcast<f32>(cull_src[b + 1u]), bitcast<f32>(cull_src[b + 2u]), bitcast<f32>(cull_src[b + 3u]));
}

// FUN_1017b510: only the camera list's placements while one is in force; FUN_1017c9c0: the draw distance to the
// origin (D, or the placement's times K; a door group's within both), the LOD band as vs_main tests it, then the
// mesh's box (through the model as vs_main places it) against the six planes of the view frustum (clip x, y in
// -w..w, z in 0..w) and retail's far plane at view depth D.
fn cull_visible(i: u32) -> bool {
    let m3 = cull_col(i, 3u);
    var model = mat4x4<f32>(cull_col(i, 0u), cull_col(i, 1u), cull_col(i, 2u), m3);
    let band = cull_col(i, 6u);
    let voyaged = band.w != 0.0;
    let origin = select(m3.xyz, (u.voyage * m3).xyz, voyaged);
    let d = u.eye.xyz - origin;
    let d2 = dot(d, d);
    // The camera list (render/cull.rs set_mask): listed, or unlisted and marked to draw beyond the reach.
    if (cull_mask[0] != 0u) {
        let w = i / 32u;
        let bit = 1u << (i % 32u);
        if ((cull_mask[3u + w] & bit) == 0u) {
            let beyond = (cull_mask[3u + cull_mask[2] + w] & bit) != 0u;
            if (!beyond || d2 <= bitcast<f32>(cull_mask[1])) {
                return false;
            }
        }
    }
    let c = cull_bounds[2u * i];
    let h = cull_bounds[2u * i + 1u];
    let far = u.area_info.z;
    // Its distance always holds; D 0 (Settings' Unlimited) lifts only the zone's.
    let own = u.area_info.w * c.w;
    let zone_d = select(3.4e38, far * far, far > 0.0);
    let limit = select(zone_d, select(own, min(own, zone_d), h.w > 1.5), h.w > 0.5);
    if (d2 > limit) {
        return false;
    }
    if (!lod_shows(band, d2, u.lod.z != 0.0)) {
        return false;
    }
    let part = u32(band.z);
    if (part != 0u) {
        model = model * part_matrix(part);
    }
    if (voyaged) {
        model = u.voyage * model;
    }
    let centre = (model * vec4<f32>(c.xyz, 1.0)).xyz;
    let ax = model[0].xyz * h.x;
    let ay = model[1].xyz * h.y;
    let az = model[2].xyz * h.z;
    let rows = transpose(u.view_proj);
    // Clip w is the view depth: the seventh plane keeps w <= D (none when D is 0).
    let depth = select(vec4<f32>(0.0, 0.0, 0.0, 1.0), vec4<f32>(0.0, 0.0, 0.0, far) - rows[3], far > 0.0);
    let planes = array<vec4<f32>, 7>(rows[3] + rows[0], rows[3] - rows[0], rows[3] + rows[1], rows[3] - rows[1], rows[2], rows[3] - rows[2], depth);
    for (var k = 0u; k < 7u; k++) {
        let p = planes[k];
        let reach = abs(dot(p.xyz, ax)) + abs(dot(p.xyz, ay)) + abs(dot(p.xyz, az));
        if (dot(p.xyz, centre) + p.w < -reach) {
            return false;
        }
    }
    return true;
}

@compute @workgroup_size(64)
fn cs_cull_vis(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < arrayLength(&cull_vis)) {
        cull_vis[id.x] = select(0u, 1u, cull_visible(id.x));
    }
}

var<workgroup> cull_scan: array<u32, 64>;
var<workgroup> cull_base: u32;

// One workgroup a run: 64 instances at a time, an inclusive scan of their flags places each visible one after the
// ones before it.
@compute @workgroup_size(64)
fn cs_cull_compact(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let run = cull_run(wg.x);
    if (lid == 0u) {
        cull_base = 0u;
    }
    workgroupBarrier();
    for (var start = run.inst_start; start < run.inst_end; start += 64u) {
        let i = start + lid;
        let v = select(0u, cull_vis[min(i, run.inst_end - 1u)], i < run.inst_end);
        cull_scan[lid] = v;
        workgroupBarrier();
        for (var off = 1u; off < 64u; off <<= 1u) {
            var t = 0u;
            if (lid >= off) {
                t = cull_scan[lid - off];
            }
            workgroupBarrier();
            cull_scan[lid] += t;
            workgroupBarrier();
        }
        let base = workgroupUniformLoad(&cull_base);
        if (v != 0u) {
            let s = i * INST_WORDS;
            let o = (run.out_start + base + cull_scan[lid] - 1u) * INST_WORDS;
            for (var k = 0u; k < INST_WORDS; k++) {
                cull_dst[o + k] = cull_src[s + k];
            }
        }
        workgroupBarrier();
        if (lid == 63u) {
            cull_base = base + cull_scan[63];
        }
        workgroupBarrier();
    }
    let n = workgroupUniformLoad(&cull_base);
    for (var a = lid; a < run.args_count; a += 64u) {
        let slot = cull_tables[cull_tables[1] + run.args_start + a];
        let b = cull_arg_base(slot);
        let o = slot * 5u;
        cull_args[o] = b.index_count;
        cull_args[o + 1u] = n;
        cull_args[o + 2u] = b.first_index;
        cull_args[o + 3u] = b.base_vertex;
        cull_args[o + 4u] = run.out_start;
    }
}

// ---- Grass (ours, render/grass.rs; Enhanced Graphics' Grass, Off by default) ----
// Blades standing on the ground, lit as the ground under them is (its normal, its baked light, the zone's lights,
// shadows and fog): lit_zone with a colour in place of a texture's.

struct GrassU {
    // x: density, y: range, z: height, w: sway (0 still).
    info: vec4<f32>,
    // x: the blades' width (1 as made); y: the light they keep (less on wet ground); z: the plants' height (1 as made).
    more: vec4<f32>,
    // The plants' width and height by layer (render/grass.rs sizes).
    sizes: array<vec4<f32>, 29>,
};
@group(2) @binding(0) var<uniform> grass_u: GrassU;

// The share of the places grown at distance d (render/grass.rs keep).
fn grass_keep(d: f32) -> f32 {
    let r = grass_u.info.y;
    return grass_u.info.x * (1.0 - 0.75 * smoothstep(0.3 * r, 0.9 * r, d));
}

fn grass_hash(p: vec2<f32>) -> vec4<f32> {
    var q = fract(vec4<f32>(p.xyxy) * vec4<f32>(0.1031, 0.1030, 0.0973, 0.1099));
    q = q + dot(q, q.wzxy + 33.33);
    return fract((q.xxyz + q.yzzw) * q.zywx);
}

struct GrassIn {
    @builtin(vertex_index) vi: u32,
    @location(0) pos: vec3<f32>,
    @location(1) shape: vec4<f32>,
    @location(2) ground: vec4<f32>,
    // rgb: the ground's baked light; a: its area slot / 255.
    @location(3) light: vec4<f32>,
    @location(4) lights: vec4<u32>,
};

// The wind at a tuft (`pos`, its hash `h`) at clock `now` (60 ticks a second), about -1.2..1.2: one wave rolling over
// the field, swelling and easing in slow gusts (0.7..1.0), and a light flutter of the tuft's own. Where the wave's
// speed passes zero, its pull back (at least 0.7 x 1.7^2 = 2.0) beats the flutter's (at most 0.15 x 3.1^2 = 1.4), so a
// blade turns back only at the ends of its swing, never twitching back and forth along it. A stronger flutter or a
// deeper gust breaks that.
fn grass_wind(pos: vec3<f32>, h: f32, now: f32) -> f32 {
    let t = now / 60.0;
    let gust = 0.85 + 0.15 * sin(t * 0.37 + pos.x * 0.05 - pos.z * 0.04);
    let wave = sin(t * 1.7 + pos.x * 0.31 + pos.z * 0.17);
    let flutter = sin(t * 3.1 + pos.z * 0.83 + h * 0.6);
    return gust * wave + 0.15 * flutter;
}

// A blade's corner in the world, at clock `now` (60 ticks a second); w: how far the tuft has grown (0 none).
fn grass_corner(v: GrassIn, now: f32) -> vec4<f32> {
    let blade = v.vi / 5u;
    let corner = v.vi % 5u;
    let h = grass_hash(v.pos.xz * 7.3 + vec2<f32>(f32(blade) * 17.1, f32(blade) * 5.7));
    let d = distance(v.pos.xz, u.eye.xz);
    let keep = grass_keep(d);
    let reach = 1.0 - smoothstep(0.8 * grass_u.info.y, grass_u.info.y, d);
    // Eased in over the last of the ranks grown, so a tuft shrinks away instead of popping.
    let grown = clamp((keep - v.shape.w) / 0.06, 0.0, 1.0) * reach;
    let tall = grass_u.info.z * v.shape.z * (0.6 + 0.8 * h.x) * grown;
    // Fewer tufts far off stand wider, so a field stays as full.
    let wide = 0.02 * grass_u.more.x * (0.8 + 0.5 * h.y) * min(sqrt(grass_u.info.x / max(keep, 0.01)), 2.0)
        * (0.4 + 0.6 * grown);
    let a = h.z * 6.2832;
    let side = vec3<f32>(cos(a), 0.0, sin(a));
    let lean_a = h.w * 6.2832;
    let lean = vec3<f32>(cos(lean_a), 0.0, sin(lean_a)) * (0.15 + 0.3 * h.x);
    let sway = vec3<f32>(0.8, 0.0, 0.6) * grass_wind(v.pos, h.y, now) * 0.12 * grass_u.info.w;
    // Up the blade: corners 0 1 at the root, 2 3 half way, 4 the tip.
    let k = grass_up(corner);
    let sign = select(1.0, -1.0, corner % 2u == 1u);
    let half = select(wide * (1.0 - 0.4 * k), 0.0, corner == 4u);
    let spread = vec3<f32>(h.y - 0.5, 0.0, h.w - 0.5) * 0.4;
    var world = v.pos + spread + side * sign * half + (lean + sway) * (tall * k * k);
    world.y = world.y - tall * k + 0.02;
    return vec4<f32>(world, grown);
}

fn grass_up(corner: u32) -> f32 {
    return f32(corner / 2u) * 0.5;
}

@vertex
fn vs_grass(v: GrassIn) -> VertexOut {
    let c = grass_corner(v, u.area_info.y);
    let k = grass_up(v.vi % 5u);
    let hue = grass_hash(v.pos.xz * 7.3 + vec2<f32>(f32(v.vi / 5u) * 17.1, f32(v.vi / 5u) * 5.7)).x;
    var out: VertexOut;
    out.world = c.xyz;
    out.clip = u.view_proj * vec4<f32>(c.xyz, 1.0);
    if (c.w <= 0.0) {
        out.clip = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }
    // The colour of the ground, darker at the root and lighter toward the tip.
    out.color = vec4<f32>(v.light.rgb, 1.0);
    out.tint = v.ground.rgb * mix(0.7, 1.25, k) * mix(vec3<f32>(1.0), vec3<f32>(0.95, 1.06, 0.85), k * hue) * grass_u.more.y;
    let nxz = v.shape.xy * 2.0 - 1.0;
    out.normal = normalize(vec3<f32>(nxz.x, -sqrt(max(1.0 - dot(nxz, nxz), 0.01)), nxz.y));
    out.nscale = 1.0;
    // The ground's lamps as its scenery has them: per vertex in retail's lighting, else per pixel from `lights`.
    out.lights = v.lights;
    if (u.modes.y < 0.5 && any(v.lights != vec4<u32>(0u))) {
        out.point = clamp(v.light.rgb * ff_points(v.lights, c.xyz, out.normal), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    out.area = u32(v.light.a * 255.0 + 0.5);
    out.range = distance(c.xyz, u.eye.xyz);
    out.depth = out.clip.w;
    out.flash = vec2<f32>(0.0, 1.0);
    return out;
}

// The library's plants (grasslib.rs): a tuft is two crossed quads with the plant's picture, cut out by its alpha.
@group(2) @binding(1) var plant_tex: texture_2d_array<f32>;
@group(2) @binding(2) var plant_samp: sampler;

struct PlantCorner {
    world: vec3<f32>,
    // How far the tuft has grown (0 none).
    grown: f32,
    // The picture's place, its layer in u (plant_uv), and how far up the plant it is.
    uv: vec2<f32>,
    up: f32,
};

// A corner of a plant at clock `now`: 0 1 at the root, 2 3 at the top, then the second quad's.
fn plant_corner(v: GrassIn, now: f32) -> PlantCorner {
    let h = grass_hash(v.pos.xz * 5.1);
    let d = distance(v.pos.xz, u.eye.xz);
    let reach = 1.0 - smoothstep(0.8 * grass_u.info.y, grass_u.info.y, d);
    let grown = clamp((grass_keep(d) - v.shape.w) / 0.06, 0.0, 1.0) * reach;
    let layer = u32(v.ground.a * 255.0 + 0.5);
    let scale = (0.75 + 0.5 * h.x) * v.shape.z * grown;
    let tall = grass_u.sizes[layer].y * grass_u.more.z * scale;
    let half = 0.5 * grass_u.sizes[layer].x * grass_u.more.x * scale;
    let corner = v.vi % 4u;
    let k = f32(corner / 2u);
    let sign = select(-1.0, 1.0, corner % 2u == 1u);
    // The second quad a little off square, so no two plants line up.
    let a = h.z * 6.2832 + f32(v.vi / 4u) * (1.2 + 0.7 * h.w);
    let side = vec3<f32>(cos(a), 0.0, sin(a)) * (sign * half);
    let sway = vec3<f32>(0.8, 0.0, 0.6) * (grass_wind(v.pos, h.y, now) * 0.08 * grass_u.info.w * tall * k);
    var world = v.pos + side + sway;
    // Its foot lies along the ground's slope (y points down).
    let nxz = v.shape.xy * 2.0 - 1.0;
    let ny = sqrt(max(1.0 - dot(nxz, nxz), 0.25));
    world.y = world.y + dot(nxz, side.xz) / ny - tall * k + 0.02;
    var out: PlantCorner;
    out.world = world;
    out.grown = grown;
    let across = select(0.0, 1.0, (sign > 0.0) == (h.w > 0.5));
    out.uv = vec2<f32>(2.0 * f32(layer) + across, 1.0 - k);
    out.up = k;
    return out;
}

// The picture's texel from a plant's uv (u: twice the layer, then 0..1 across).
fn plant_texel(uv: vec2<f32>) -> vec4<f32> {
    let layer = floor(uv.x * 0.5 + 0.25);
    return textureSampleBias(plant_tex, plant_samp, vec2<f32>(uv.x - 2.0 * layer, uv.y), i32(layer), u.lod.x);
}

@vertex
fn vs_plant(v: GrassIn) -> VertexOut {
    let c = plant_corner(v, u.area_info.y);
    var out: VertexOut;
    out.world = c.world;
    out.clip = u.view_proj * vec4<f32>(c.world, 1.0);
    if (c.grown <= 0.0) {
        out.clip = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }
    out.uv = c.uv;
    // Darker at the root, among the others, and on dark ground (a plant of a bright zone would glow in a dark one).
    let ground = clamp(0.35 + 1.6 * dot(v.ground.rgb, vec3<f32>(0.299, 0.587, 0.114)), 0.45, 1.15);
    let light = v.light.rgb * (mix(0.65, 1.0, c.up) * ground * grass_u.more.y);
    out.color = vec4<f32>(light, 1.0);
    let nxz = v.shape.xy * 2.0 - 1.0;
    out.normal = normalize(vec3<f32>(nxz.x, -sqrt(max(1.0 - dot(nxz, nxz), 0.01)), nxz.y));
    out.nscale = 1.0;
    out.lights = v.lights;
    if (u.modes.y < 0.5 && any(v.lights != vec4<u32>(0u))) {
        out.point = clamp(light * ff_points(v.lights, c.world, out.normal), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    out.area = u32(v.light.a * 255.0 + 0.5);
    out.range = distance(c.world, u.eye.xyz);
    out.depth = out.clip.w;
    out.flash = vec2<f32>(0.0, 1.0);
    return out;
}

@fragment
fn fs_plant(in: VertexOut) -> @location(0) vec4<f32> {
    let t = plant_texel(in.uv);
    if (t.a <= 96.0 / 255.0) {
        discard;
    }
    if (u.sun.w > 0.5) {
        return lit_zone(in, vec4<f32>(t.rgb, 1.0));
    }
    return shade(in, vec4<f32>(t.rgb, 1.0) * in.color * 2.0);
}

@vertex
fn vs_plant_motion(v: GrassIn) -> MotionOut {
    let c = plant_corner(v, u.area_info.y);
    let p = plant_corner(v, motion_u.size.z);
    var out: MotionOut;
    out.clip = u.view_proj * vec4<f32>(c.world, 1.0);
    if (c.grown <= 0.0) {
        out.clip = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }
    out.cur = motion_u.vp * vec4<f32>(c.world, 1.0);
    out.prev = motion_u.prev_vp * vec4<f32>(p.world, 1.0);
    out.uv = c.uv;
    return out;
}

@fragment
fn fs_plant_motion(i: MotionOut) -> @location(0) vec4<f32> {
    if (plant_texel(i.uv).a <= 96.0 / 255.0) {
        discard;
    }
    return motion_px(i);
}

// The upscaler's motion of the sway: the blade now and at last frame's clock.
@vertex
fn vs_grass_motion(v: GrassIn) -> MotionOut {
    let c = grass_corner(v, u.area_info.y);
    let p = grass_corner(v, motion_u.size.z);
    var out: MotionOut;
    out.clip = u.view_proj * vec4<f32>(c.xyz, 1.0);
    if (c.w <= 0.0) {
        out.clip = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }
    out.cur = motion_u.vp * vec4<f32>(c.xyz, 1.0);
    out.prev = motion_u.prev_vp * vec4<f32>(p.xyz, 1.0);
    return out;
}

@fragment
fn fs_grass(in: VertexOut) -> @location(0) vec4<f32> {
    // The texture's linear colour, as lit_zone and the placeholder shading take it.
    let t = vec4<f32>(pow(max(in.tint, vec3<f32>(0.0)), vec3<f32>(2.2)), 1.0);
    if (u.sun.w > 0.5) {
        return lit_zone(in, t);
    }
    return shade(in, t * in.color * 2.0);
}
