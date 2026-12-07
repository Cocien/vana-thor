// Water reflections (render/reflect.rs, ours). World y grows downward: "up" is -y. The sky clouds' shapes and colour
// (clouds_lib.wgsl) come first: reflect.rs puts them there.

struct Params {
    view_proj: mat4x4<f32>,
    // The projection alone and the inverse view, for effect meshes (they come in view space).
    proj: mat4x4<f32>,
    view_inv: mat4x4<f32>,
    eye: vec4<f32>,
    forward: vec4<f32>,
    // x: sky gradient on; y: the target holds gamma bytes; z: seconds; w: the frame copy is readable.
    info: vec4<f32>,
    clear: vec4<f32>,
    fog_color: vec4<f32>,
    // x, y: fog start, end; z, w: near and far planes.
    fog: vec4<f32>,
    sky_colors: array<vec4<f32>, 8>,
    sky_stops: array<vec4<f32>, 2>,
    // The height each mirrored-characters layer belongs to (1e9 for an empty one).
    mirror_heights: vec4<f32>,
    // The zone's water levels (reflect.rs Level): height, 1 when exact; counts.x of them. counts.y: 1 to show the
    // water found in flat colours instead (FFXI_REFLECT_DEBUG).
    levels: array<vec4<f32>, 16>,
    counts: vec4<f32>,
    // Enhanced Graphics' Water: x 1 for the surface's own look, y 1 for the reflections, z how much rain is falling,
    // w the rain's clock (seconds).
    water: vec4<f32>,
    // The way to the sun or moon (unit, y down); w how strongly it glints (0: none).
    sun: vec4<f32>,
    // The sun's or moon's colour, and the ambient light's (gamma).
    sun_color: vec4<f32>,
    ambient: vec4<f32>,
    // The camera's motion lately (render/reflect.rs Reflections::motion): x how fast it moves (units a second), y how
    // fast it turns (radians a second). Ripples that would sweep past a pixel too often fade out (`calm`).
    motion: vec4<f32>,
    // Where the water meets the land (render/shore.rs): world x/z to the field texture (origin, 1 / size; z 0: none).
    shore: vec4<f32>,
    // The sea out to the horizon: x its height, y 1 when the zone has one.
    horizon: vec4<f32>,
    // Water's High: x 1 when layer 0 holds the whole scene mirrored in its plane (sky, scenery and characters), not
    // the characters alone.
    scene: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Params;
@group(0) @binding(1) var depth: texture_2d<f32>;
@group(0) @binding(2) var scene: texture_2d<f32>;
// The mirrored characters (render/reflect.rs, ZoneRenderer::mirror_actors) at half size, transparent elsewhere: drawn
// through the camera mirrored in the plane under their feet, so on a reflecting surface they sit where their
// reflection belongs, front and all (the screen-space march only has the side the camera sees).
// One layer per plane: a surface reads only the layer of its own height.
@group(0) @binding(3) var layer: texture_2d_array<f32>;
@group(0) @binding(4) var layer_samp: sampler;
// Effect meshes only: the effects' per-element output (render/effects.rs `outs`, OUT_WORDS each): element-to-view
// matrix (0..16), TFACTOR colour (16..20), UV offset (20, 21), visible (23).
@group(0) @binding(5) var<storage, read> douts: array<f32>;
// Where the water meets the land (render/shore.rs): r the distance to the shore over SHORE_REACH, g the bed's depth
// under the water over SHORE_DEPTH.
@group(0) @binding(6) var shore_tex: texture_2d<f32>;
// The scene's depth with no effect in it yet (the frame copy's moment); `depth` itself for the scenery's pass.
@group(0) @binding(7) var before: texture_2d<f32>;
// The sky clouds (render/clouds.rs Clouds::prepare_water): their uniform (zeroed when none show: tone.w 0), noise and
// its sampler (repeat, mip-mapped).
@group(0) @binding(8) var<uniform> cl: CloudU;
@group(0) @binding(9) var cloud_noise: texture_2d<f32>;
@group(0) @binding(10) var cloud_samp: sampler;
@group(1) @binding(0) var fx_tex: texture_2d<f32>;
@group(1) @binding(1) var fx_samp: sampler;

const OUT_WORDS: u32 = 48u;
// The effects' projection bias (render/effects.rs PROJ_BIAS): near and far + 0.0003.
const PROJ_BIAS: f32 = 0.0003;
// Rounding between a sheet's depth as the effects wrote it and as this pass works it out: two steps of Depth32Float
// near 1.
const OWN_EPS: f32 = 1.2e-7;
// An effect mesh that writes depth (op flag 0x1000): its water fades nothing at the shore (the depth is its own).
override FX_OPAQUE: bool = false;

// A surface takes the layer whose height is nearest its own, within this much (world units): a drawn sea may lie up to
// reflect.rs LEVEL_TOL off the collision height the characters are mirrored in.
const PLANE_MATCH: f32 = 0.75;
// Water levels (reflect.rs LEVEL_TOL, BED_ABOVE).
const LEVEL_TOL: f32 = 0.75;
const BED_ABOVE: f32 = 3.0;
// A face is flat when its normal is within about 18 degrees of straight up or down (reflect.rs FLAT).
const FLAT: f32 = 0.95;

// The mirrored layer of a surface at height `y`: the one whose height is nearest, within PLANE_MATCH; -1 for none.
fn layer_of(y: f32) -> i32 {
    let d = abs(u.mirror_heights - vec4<f32>(y));
    var k = 0;
    for (var j = 1; j < 4; j++) {
        if (d[j] < d[k]) {
            k = j;
        }
    }
    return select(-1, k, d[k] <= PLANE_MATCH);
}

// Whether a surface at height `y` takes the whole scene mirrored (Water's High).
fn scene_mirrored(y: f32) -> bool {
    return u.scene.x > 0.5 && layer_of(y) == 0;
}

// The mirrored layer at a screen point (`size` the scene's) on a surface at height `y`, the water's ripples bending it
// a little: the characters (transparent elsewhere), or the whole scene on the plane Water's High mirrors it in;
// nothing when no layer belongs to that height.
fn mirrored(px: vec2<f32>, size: vec2<f32>, bend: vec2<f32>, y: f32) -> vec4<f32> {
    let k = layer_of(y);
    if (k < 0) {
        return vec4<f32>(0.0);
    }
    return textureSampleLevel(layer, layer_samp, px / size + bend, k, 0.0);
}

// The march: at most this many screen steps (no loop runs longer on a busy screen), then a few halvings on a hit.
const STEPS: i32 = 32;
const REFINE: i32 = 5;
// The march gives up after this many candidates turn out to be the ray passing behind something thin (`march`).
const MISSES: i32 = 4;
// What a reflected ray from water meets lies at least this far over the surface it leaves (world units, `march`):
// the water's own surface is not flat to a hair (scenery water meshes rise and fall a little, Mhaura's by a tenth or
// two).
const SELF: f32 = 0.3;
// How far a reflected ray is followed, in world units.
const RAY: f32 = 80.0;
// Fresnel for water (F0 = 0.02), capped so the water's own colour always shows through. No floor under it: looking
// straight down at water shows the water, whatever its colour.
const F0: f32 = 0.02;
const MAX_WEIGHT: f32 = 0.7;
// How far the reflection takes on the water's own hue (0: none, 1: the reflection times the hue at full brightness).
const TINT: f32 = 0.6;
// Water whose own alpha is at least this reflects fully (effect sheets are often drawn at TFACTOR alpha 0x80 or less).
const COVER: f32 = 0.15;
// An effect sheet's still colour (`water`'s `still`): its texture at this mip, 8 x 8 texels.
const STILL_LOD: f32 = 3.0;
// An effect sheet's alpha over its whole texture (`water`'s `mean_a`): its texture's last mip, one texel. The mips keep
// a cut-out texture's coverage (mipgen.rs), so for one that is its coverage-kept alpha rather than the plain mean.
// FFXI_TEX_OLD's textures have no mips: the middle texels.
const MEAN_LOD: f32 = 16.0;
// A mirrored character shows at least this strongly over the water (times its alpha), so it reads from above too.
const CHARACTER: f32 = 0.3;
// See-through water: the reflection fades in over this much water depth under the surface (world units).
const SHORE: f32 = 1.0;
// A hit is the ray passing behind the scene by less than this (plus 1% of the distance): thin things such as
// characters are about this deep, and a deeper allowance smears them down the water where the ray passes far behind.
const THICK: f32 = 0.6;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    // 0 for see-through water, -1 for opaque water (reflect.rs SEE_THROUGH, OPAQUE).
    @location(1) @interpolate(flat) kind: f32,
    // The water's own colour and alpha (gamma).
    @location(2) water: vec4<f32>,
    // Effect meshes: the texture's coordinates, and 1 where the vertex lies on a water level.
    @location(3) uv: vec2<f32>,
    @location(4) on_level: f32,
};

@vertex
fn vs(@location(0) p: vec4<f32>, @location(1) c: vec4<f32>) -> VOut {
    var o: VOut;
    o.pos = u.view_proj * vec4<f32>(p.xyz, 1.0);
    o.world = p.xyz;
    o.kind = p.w;
    o.water = c;
    o.uv = vec2<f32>(0.0);
    // Scenery: placed on a level at load (2 tells it from an effect mesh's 1).
    o.on_level = 2.0;
    return o;
}

// Whether a surface at height `y` can be one of the zone's water levels (reflect.rs Level::holds).
fn on_level(y: f32) -> bool {
    for (var k = 0u; k < u32(u.counts.x); k = k + 1u) {
        let l = u.levels[k];
        if (l.y > 0.5) {
            if (abs(y - l.x) <= LEVEL_TOL) {
                return true;
            }
        } else if (y >= l.x - BED_ABOVE && y <= l.x + LEVEL_TOL) {
            return true;
        }
    }
    return false;
}

// An effect mesh drawn as the effects draw it (effects.wgsl vs_mesh: the element's model-view, TFACTOR and UV offset;
// instance = element).
@vertex
fn vs_fx(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @builtin(instance_index) e: u32,
) -> VOut {
    var o: VOut;
    let b = e * OUT_WORDS;
    if (douts[b + 23u] < 0.5) {
        o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }
    let mv = mat4x4<f32>(
        vec4<f32>(douts[b], douts[b + 1u], douts[b + 2u], douts[b + 3u]),
        vec4<f32>(douts[b + 4u], douts[b + 5u], douts[b + 6u], douts[b + 7u]),
        vec4<f32>(douts[b + 8u], douts[b + 9u], douts[b + 10u], douts[b + 11u]),
        vec4<f32>(douts[b + 12u], douts[b + 13u], douts[b + 14u], douts[b + 15u]));
    let vp = mv * vec4<f32>(pos, 1.0);
    o.pos = u.proj * vp;
    o.world = (u.view_inv * vp).xyz;
    o.kind = 0.0;
    let tf = vec4<f32>(douts[b + 16u], douts[b + 17u], douts[b + 18u], douts[b + 19u]);
    o.water = color * tf;
    o.uv = uv + vec2<f32>(douts[b + 20u], douts[b + 21u]);
    o.on_level = select(0.0, 1.0, on_level(o.world.y));
    return o;
}

fn linear(d: f32) -> f32 {
    return u.fog.z * u.fog.w / (u.fog.w - d * (u.fog.w - u.fog.z));
}

fn to_target(c: vec3<f32>) -> vec3<f32> {
    return select(pow(c, vec3<f32>(2.2)), c, u.info.y > 0.5);
}

fn sky_stop(k: u32) -> f32 {
    return u.sky_stops[k / 4u][k % 4u];
}

// As zone.wgsl's fs_sky (FUN_1003cd20): 8 rings by elevation, linear between them; gamma-space colours.
fn sky(dir: vec3<f32>) -> vec3<f32> {
    let e = asin(clamp(-dir.y, -1.0, 1.0)) / 1.5707963;
    var c = u.clear.rgb;
    if (u.info.x > 0.5) {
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

// The mip level the clouds' base shapes are read at (sky_clouds).
var<private> cloud_lod: f32;

// The clouds' noise for clouds_lib.wgsl: at a mip level of our own (the reflected rays bend with the ripples, so the
// hardware's derivatives would be noise), `f` times as fine as the base shapes.
fn tap(uv: vec2<f32>, f: f32) -> vec4<f32> {
    return textureSampleLevel(cloud_noise, cloud_samp, uv, cloud_lod + log2(f));
}

// The ripples tilt the surface at most this much (radians: ripple_normal's four slopes of 0.012), and the reflected ray
// twice as much: the clouds in the water are read no finer than that bend, so as the ripples sway the reflection
// drifts over soft shapes and never steps across an edge.
const RIPPLE_TILT: f32 = 0.048;
// The rain's rings tilt it up to about this much more at a ring's crest (their slope, about 19, times RAIN_TILT).
const RING_TILT: f32 = 0.08;

// The sky toward `dir` with the sky clouds over it (render/clouds.rs), in the target's colour, their detail no finer
// than `spread` radians across; retail's dome alone when none show. Composited as the clouds' pass does over the dome.
fn sky_clouds(dir: vec3<f32>, spread: f32) -> vec3<f32> {
    let dome_c = to_target(sky(dir));
    if (cl.tone.w <= 0.0) {
        return dome_c;
    }
    // The texture's footprint over `spread`: up the sky and across it, where the ray meets the shell.
    let upc = max(-dir.y, 0.02);
    let flat = length(dir.xz);
    let side = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(-dir.z, 0.0, dir.x) / max(flat, 1e-6), flat > 1e-4);
    let d_up = normalize(dir - vec3<f32>(0.0, spread, 0.0));
    let d_side = normalize(dir + side * spread);
    let uv = shell_uv(dir, upc);
    let du = length(shell_uv(d_up, max(-d_up.y, 0.02)) - uv);
    let ds = length(shell_uv(d_side, max(-d_side.y, 0.02)) - uv);
    cloud_lod = log2(max(max(du, ds) * f32(textureDimensions(cloud_noise).x), 1e-6));
    let k = cloud_toward(dir);
    return mix(dome_c, to_target(k.rgb), k.a);
}

// How much of a ripple (wavenumber `k`, angular speed `om`) may show at a pixel `foot` wide on the water, where the
// camera's motion slides the water past the pixel at `sweep` units a second (`sweep_at`).
// Photosensitivity: nothing on the water may flash. A ripple fades out before its wavelength shrinks to a few pixels
// (it would alias into sparkle) and before its crests would sweep past the pixel more than about once a second, counting
// its own speed, the camera moving over the water and the camera turning (render/reflect.rs `glint_is_slow_and_soft`).
fn calm(k: f32, om: f32, foot: f32, sweep: f32) -> f32 {
    let fine = 1.0 - smoothstep(RIPPLE_FINE.x, RIPPLE_FINE.y, foot * k / 6.2831853);
    let hz = (om + k * sweep) / 6.2831853;
    return fine * (1.0 - smoothstep(RIPPLE_HZ.x, RIPPLE_HZ.y, hz));
}

// How fast the water slides past a pixel `dist` away seen at `v_y` (the view's downward part): the camera's speed and its
// turning, both stretched along the view as it grazes the water (a pitch or a rise slides the point under a pixel by
// 1 / v_y as much).
fn sweep_at(dist: f32, v_y: f32) -> f32 {
    return (u.motion.x + u.motion.y * dist) / max(v_y, 0.05);
}

// A ripple fades out as its wavelength shrinks from 1 / RIPPLE_FINE.x to 1 / RIPPLE_FINE.y pixels, and as its crests
// pass a pixel from RIPPLE_HZ.x to RIPPLE_HZ.y times a second.
const RIPPLE_FINE: vec2<f32> = vec2<f32>(0.03, 0.08);
const RIPPLE_HZ: vec2<f32> = vec2<f32>(0.7, 1.4);

// Ripples: a few slow travelling waves' slopes, their sum tilting the normal (each `calm`), faded out with distance.
fn ripple_normal(p: vec3<f32>, dist: f32, foot: f32, sweep: f32) -> vec3<f32> {
    let t = u.info.z;
    var g = vec2<f32>(0.0);
    // RIPPLE_WAVES (render/reflect.rs tests read this table): direction x / z, wavenumber, angular speed (radians a
    // second).
    let waves = array<vec4<f32>, 4>(
        vec4<f32>(0.80, 0.60, 1.70, 0.90),
        vec4<f32>(-0.55, 0.83, 2.60, 1.20),
        vec4<f32>(0.20, -0.98, 4.10, 1.50),
        vec4<f32>(-0.93, -0.37, 6.30, 1.80),
    );
    // END RIPPLE_WAVES
    for (var i = 0; i < 4; i = i + 1) {
        let w = waves[i];
        let ph = dot(w.xy, p.xz) * w.z + t * w.w;
        g = g + w.xy * (cos(ph) * 0.012 * calm(w.z, w.w, foot, sweep));
    }
    let k = clamp(1.0 - dist / 60.0, 0.0, 1.0);
    return normalize(vec3<f32>(g.x * k, -1.0, g.y * k));
}

// Interleaved gradient noise (Jimenez 2014) in 0.25..1: a fixed per-pixel start for the march's steps.
fn jitter(px: vec2<f32>) -> f32 {
    return 0.25 + 0.75 * fract(52.9829189 * fract(dot(floor(px), vec2<f32>(0.06711056, 0.00583715))));
}

fn project(q: vec3<f32>) -> vec4<f32> {
    return u.view_proj * vec4<f32>(q, 1.0);
}

fn to_uv(c: vec4<f32>) -> vec2<f32> {
    return vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
}

// render/shore.rs REACH and DEPTH: what the shore field holds at most.
const SHORE_REACH: f32 = 12.0;
const SHORE_DEPTH: f32 = 4.0;
// How far the drawn sea may lie off the collision's water height (East Sarutabaruta's lies 2.7 under it).
const SEA_TOL: f32 = 3.0;
// How far from the shore the zone's sea takes no shore fade from what is drawn under it (world units).
const SHORE_CLEAR: vec2<f32> = vec2<f32>(2.0, 6.0);

// The distance from a surface point to the shore and the bed's depth under it (world units), from the collision
// (render/shore.rs); far and deep off the field or in a zone without one.
fn shore_at(p: vec3<f32>) -> vec2<f32> {
    let uv = (p.xz - u.shore.xy) * u.shore.zw;
    if (u.shore.z <= 0.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
        return vec2<f32>(SHORE_REACH, SHORE_DEPTH);
    }
    return textureSampleLevel(shore_tex, layer_samp, uv, 0.0).rg * vec2<f32>(SHORE_REACH, SHORE_DEPTH);
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(depth));
    let d = textureLoad(depth, vec2<i32>(i.pos.xy), 0).x;
    return water(i, i.water, i.water, i.water.a, d, size, i.kind == 0.0, 1e-6);
}

// An effect water mesh: its texture times its colour is the water's own; only where it is flat and on a level.
@fragment
fn fs_fx(i: VOut) -> @location(0) vec4<f32> {
    // Sampled and differentiated before anything is discarded (uniform control flow).
    let t = textureSample(fx_tex, fx_samp, i.uv);
    let n = cross(dpdx(i.world), dpdy(i.world));
    // The effects' projection bias (near and far + PROJ_BIAS): an opaque mesh wrote its depth that much nearer than
    // it lies, PROJ_BIAS / w of depth, which is PROJ_BIAS * (1 - z) / near. `own` takes it off, so a sheet's own depth
    // never fades it. It has no slope part.
    let slope = max(abs(dpdx(i.pos.z)), abs(dpdy(i.pos.z)));
    let own = PROJ_BIAS * (1.0 - i.pos.z) / u.fog.z + OWN_EPS;
    let size = vec2<f32>(textureDimensions(depth));
    let d = textureLoad(depth, vec2<i32>(i.pos.xy), 0).x;
    // A sheet lying just under another that an effect drew with its depth (a sea drawn as a few sheets: Port Bastok's
    // col1 0.03 under 1sea) is one surface with it and keeps its reflection, fading out over SHEET_STACK of height
    // between them (Selbina's sea1 0.1 under sea2 and Mhaura's scol under sea2 are hidden, as retail's depth test
    // hides them). The gap is measured as a height, the same at every distance: a margin counted in slopes of depth grows
    // with the distance, which hid col1's reflection near the eye and showed it past a hard line; and the fade, not a
    // cut, keeps a gap near the limit from flipping pixel by pixel.
    // Where nothing an effect drew stands in front, the test keeps one slope past the sheet's own bias (`own`, which
    // has no slope part), and an opaque sheet's look fades out over that margin (a post's or a rock's foot just in
    // front of it). A margin of more slopes would paint the reflection up the foot of a post the sea stops at.
    var tol = own + slope;
    var keep = select(1.0, 1.0 - smoothstep(0.25, 1.0, (i.pos.z - d - own) / max(slope, 1e-9)), FX_OPAQUE);
    if (d < textureLoad(before, vec2<i32>(i.pos.xy), 0).x) {
        let v = normalize(i.world - u.eye.xyz);
        let w_own = linear(i.pos.z);
        let dz_dw = u.fog.z * u.fog.w / ((u.fog.w - u.fog.z) * w_own * w_own);
        let per_height = max(dot(v, u.forward.xyz), 1e-3) / max(v.y, 0.02) * dz_dw;
        tol = own + SHEET_STACK.y * per_height;
        keep = 1.0 - smoothstep(SHEET_STACK.x, SHEET_STACK.y, (i.pos.z - d - own) / per_height);
    }
    if (i.on_level < 0.999 || abs(n.y) < FLAT * length(n)) {
        discard;
    }
    // The sheet's colour over 8 x 8 texels (`still`), through this pass's own sampler: its fine detail neither scrolls
    // through it nor, with Mip Mapping off (fx_samp clamped to the top level), aliases into sparkle far off.
    let still = i.water * textureSampleLevel(fx_tex, layer_samp, fract(i.uv), STILL_LOD);
    // Its alpha over the whole texture, read at a fixed point: no scroll moves it (a stream's sheets scroll their alpha
    // fast).
    let mean_a = i.water.a * textureSampleLevel(fx_tex, layer_samp, vec2<f32>(0.5), MEAN_LOD).a;
    // Premultiplied: the fade scales the whole look.
    return water(i, i.water * t, still, mean_a, d, size, !FX_OPAQUE, tol) * keep;
}

// Enhanced Graphics' Water (the surface's own look; tuned from xi-on-anything's published water defaults).
// The sun's or moon's highlight on the ripples: its strength, and at most this much light added to a pixel.
//
// Nothing on the water may flash (photosensitive epilepsy: no more than 3 flashes a second, and better none): the
// highlight is a soft sheen that drifts, not sparkle. Its ripples move slowly (at most 0.3 crests past a point a
// second), its peak is broad and capped, and each ripple fades out before it would alias or sweep past a pixel more than
// about once a second as the camera moves or turns (`calm`); moving, the sun path is a still, smooth sheen.
// The cap alone still swings a bright pixel's light past a flash's 10%: the rate is what keeps it safe, and
// render/reflect.rs `glint_is_slow_and_soft` measures it.
const HIGHLIGHT: f32 = 0.6;
const GLINT_MAX: f32 = 0.2;
// The glints' ripples tilt the surface this much each (a sun path needs some tilt to spread along the water).
const GLINT_SLOPE: f32 = 0.025;
// Refraction: the bed seen through clear water shifts by the ripples' slope times this (screen fraction), at most a
// unit of water deep, less with distance.
const REFRACT: f32 = 0.05;
// Clarity: the water's own colour, darkened, covers the bed over this much water (world units along the ray), up to
// DEEP_MAX of it.
const CLARITY: f32 = 3.0;
const DEEP_MAX: f32 = 0.65;
const DEEP_SHADE: f32 = 0.45;
// Foam along the waterline (render/shore.rs's distance to it): how much, how far out it hugs the line (world units), and
// how bright (times the light on it). On a sea, waves wash in from WASH_REACH out every WASH_PERIOD seconds or so.
// Over a deep bed (a quay, a cliff) it thins to FOAM_DEEP of itself; the shallows, out to SHALLOW deep, take it all.
const FOAM: f32 = 0.6;
const FOAM_EDGE: f32 = 0.9;
// It fades out as a pixel on the water grows past this (world units).
const FOAM_FOOT: vec2<f32> = vec2<f32>(0.3, 0.9);
// Its two layers of noise: lumps a world unit.
const FOAM_LUMPS: vec2<f32> = vec2<f32>(1.7, 4.3);
const FOAM_LIGHT: f32 = 0.75;
const FOAM_DEEP: f32 = 0.75;
const SHALLOW: f32 = 2.5;
const WASH_REACH: f32 = 5.0;
const WASH_PERIOD: f32 = 7.0;
const WASH_WIDTH: f32 = 0.6;
// An effect sheet this little under another that an effect drew with its depth (world units, straight down) shows its
// reflection fully up to x and not at all past y (`fs_fx`): Port Bastok's 1sea and col1 lie 0.03 apart, Selbina's sea2
// and sea1 0.1.
const SHEET_STACK: vec2<f32> = vec2<f32>(0.04, 0.08);
// A depth under the surface less than this is the surface's own (a water face that writes depth on the same plane).
const OWN_DEPTH: f32 = 0.01;
// The sea out to the horizon: where the fog hides the far sea, it takes the sky at the horizon this strongly (so it
// meets the sky instead of ending in a band of fog), tinted this much toward its own hue; the sky at most this far up.
const HORIZON: f32 = 0.85;
const HORIZON_TINT: f32 = 0.2;
const HORIZON_UP: f32 = 0.05;
// Thick fog (mist and rain: its end in world units) keeps its own colour: there is no horizon to meet.
const HORIZON_FOG: vec2<f32> = vec2<f32>(120.0, 250.0);
// Rain rings show within this distance (they would only shimmer farther out), this strongly.
const RAIN_NEAR: f32 = 30.0;
const RAIN_TILT: f32 = 0.004;
// Rings fade out as a pixel's width on the water grows from RING_FOOT.x to RING_FOOT.y (a ring is 0.045 wide).
const RING_FOOT: vec2<f32> = vec2<f32>(0.015, 0.04);
const RAIN_LIGHT: f32 = 0.15;

// A hash of a grid cell, and its low bits as 0..1 (as render/rain.rs).
fn whash(c: vec2<i32>) -> u32 {
    var h = bitcast<u32>(c.x) * 0x8da6b343u ^ bitcast<u32>(c.y) * 0xd8163841u;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return h ^ (h >> 15u);
}

fn wunit(h: u32) -> f32 {
    return f32(h & 0xffffu) / 65535.0;
}

// Smooth value noise 0..1 over the surface (x, z).
fn wnoise(g: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(g));
    let f = fract(g);
    let s = f * f * (3.0 - 2.0 * f);
    let a = wunit(whash(c));
    let b = wunit(whash(c + vec2<i32>(1, 0)));
    let d = wunit(whash(c + vec2<i32>(0, 1)));
    let e = wunit(whash(c + vec2<i32>(1, 1)));
    return mix(mix(a, b, s.x), mix(d, e, s.x), s.y);
}

// The rain's rings at surface point g (x, z), 0..1: each cell has one drop landing at a time, at a place and moment
// of its own, whose ring widens and fades (as render/rain.rs ripples, the same drops).
const RAIN_CELL: f32 = 0.9;
fn rings(g: vec2<f32>, t: f32) -> f32 {
    let c = vec2<i32>(floor(g / RAIN_CELL));
    var sum = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let k = c + vec2<i32>(i, j);
            let h = whash(k);
            let period = 0.8 + 0.6 * wunit(h >> 16u);
            let n = t / period + wunit(h);
            let age = fract(n);
            let h2 = whash(k * 7 + vec2<i32>(i32(floor(n)) & 1023, 31));
            let at = (vec2<f32>(k) + 0.15 + 0.7 * vec2<f32>(wunit(h2), wunit(h2 >> 16u))) * RAIN_CELL;
            let r = distance(g, at);
            let x = (r - age * 0.55) / 0.045;
            sum += exp(-x * x) * (1.0 - age) * (1.0 - age);
        }
    }
    return min(sum, 1.0);
}

// The glints' surface: a few slow ripples (direction x / z, wavenumber, angular speed in radians a second; the speed
// over 2 pi is how many crests pass a point a second, at most 0.3 here). `foot`: a pixel's size on the water (world
// units across it along the view), each ripple fading out before it would alias.
fn glint_normal(p: vec3<f32>, foot: f32, sweep: f32) -> vec3<f32> {
    let t = u.info.z;
    var g = vec2<f32>(0.0);
    // GLINT_WAVES (render/reflect.rs tests read this table)
    let waves = array<vec4<f32>, 4>(
        vec4<f32>(0.80, 0.60, 1.70, 0.90),
        vec4<f32>(-0.55, 0.83, 2.60, 1.20),
        vec4<f32>(0.20, -0.98, 4.10, 1.50),
        vec4<f32>(-0.93, -0.37, 6.30, 1.80),
    );
    // END GLINT_WAVES
    for (var i = 0; i < 4; i = i + 1) {
        let w = waves[i];
        let ph = dot(w.xy, p.xz) * w.z + t * w.w;
        g = g + w.xy * (cos(ph) * GLINT_SLOPE * calm(w.z, w.w, foot, sweep));
    }
    return normalize(vec3<f32>(g.x, -1.0, g.y));
}

// The sun's or moon's highlight on the surface (target colour, added): a broad sheen, wider far off, capped.
fn glint(n: vec3<f32>, v: vec3<f32>, dist: f32) -> vec3<f32> {
    if (u.sun.w <= 0.0) {
        return vec3<f32>(0.0);
    }
    let h = normalize(u.sun.xyz - v);
    let shine = mix(220.0, 60.0, clamp(dist / 150.0, 0.0, 1.0));
    let s = min(HIGHLIGHT * u.sun.w * pow(max(dot(n, h), 0.0), shine), GLINT_MAX);
    return to_target(min(u.sun_color.rgb, vec3<f32>(1.0))) * s;
}

// How much of the foam's lumps (`k` a world unit) may show at a pixel `foot` wide on the water, where the camera's motion
// slides the water past it at `sweep` units a second: none before they shrink to a few pixels (they would sparkle far
// off) or sweep past it more than about once a second (photosensitivity, as the ripples' `calm`).
fn lump_shows(k: f32, foot: f32, sweep: f32) -> f32 {
    let far = 1.0 - smoothstep(0.2, 0.45, foot * k);
    return far * (1.0 - smoothstep(RIPPLE_HZ.x, RIPPLE_HZ.y, sweep * k));
}

// The look of a water pixel, premultiplied by its weight: `own` the water's colour and alpha, `still` its colour
// without its texture's fine detail (scenery water: the same), `mean_a` its alpha over its whole texture, `d` the
// scene's depth there, `see_through` for water that draws no depth (the scene's depth is the bed under it), `tol` the
// depth test's allowance. In layers, each over the one before: the bed bent by the ripples (Water, scenery water whose
// bed the frame copy holds), the depth's own colour (Water, see-through water), the reflection (Reflections), the far
// sea's horizon (Water, the zone's sea), the foam (Water, along the collision's waterline), then the highlight and the
// rain's rings added (Water).
fn water(i: VOut, own: vec4<f32>, still: vec4<f32>, mean_a: f32, d: f32, size: vec2<f32>, clear: bool, tol: f32) -> vec4<f32> {
    var see_through = clear;
    // A face lying on another water face that wrote depth (`OWN_DEPTH`): the light that face adds is not added twice.
    var twin = false;
    // The depth test, against the scene with a small margin (the water draws no depth here, and opaque water's own
    // depth is in it already, placed by the GPU from the same data, or biased nearer for an effect mesh).
    let w_scene = linear(d);
    if (i.pos.z > d + tol && linear(i.pos.z) > w_scene + 0.05 + 0.003 * w_scene) {
        discard;
    }
    let to_p = i.world - u.eye.xyz;
    let dist = length(to_p);
    let v = to_p / dist;
    // Seen from under the surface: nothing.
    if (v.y <= 0.0) {
        discard;
    }
    // A blended sheet on another that wrote its depth (East Sarutabaruta's umi2 over umi1): no bed under it, and as much
    // of the look as it covers, so the lower sheet's shows through and the upper one's outline does not.
    var stacked = false;
    let surface = u.water.x > 0.5;
    let sd = shore_at(i.world);
    // The zone's open sea, drawn as effect sheets (scenery water ends at REACH, where a horizon would show the edge).
    let sea = u.horizon.y > 0.5 && i.on_level < 1.5 && abs(i.world.y - u.horizon.x) <= SEA_TOL;
    // An effect sheet other than the sea's (a stream, a pond): what Water adds on it follows its mean alpha, not its
    // texture's, which a stream's sheets (Jugner's) scroll past fast enough to flash.
    let stream = i.on_level < 1.5 && !sea;
    var shore = 1.0;
    // How deep the water is under this point (straight down), and the ray's length through it; unknown (-1) for
    // water that draws its own depth.
    var deep = -1.0;
    var through = -1.0;
    if (see_through) {
        // How far below the surface the scene behind it lies (y grows downward): the water's depth along this ray.
        let along = w_scene / max(dot(v, u.forward.xyz), 1e-3);
        let under = u.eye.xyz + v * along;
        deep = under.y - i.world.y;
        through = max(along - dist, 0.0);
        // What lies on the surface and was not there before the effects drew is that sheet (its biased depth lies in
        // front).
        stacked = i.on_level < 1.5 && deep < OWN_DEPTH && d < textureLoad(before, vec2<i32>(i.pos.xy), 0).x;
        shore = select(smoothstep(0.0, SHORE, deep), 1.0, stacked);
        // The zone's sea with Water: the seabed's tiles end in a lip near the surface, whose fade drew a line across it.
        // Away from the collision's shore there is none (a sea drawn off its collision's height keeps the fade: the
        // shore it meets is elsewhere).
        if (surface && sea && abs(i.world.y - u.horizon.x) <= LEVEL_TOL) {
            shore = max(shore, smoothstep(SHORE_CLEAR.x, SHORE_CLEAR.y, sd.x));
        }
        if (shore <= 0.0) {
            discard;
        }
        if (deep < OWN_DEPTH) {
            // The depth there is the surface's own (a water face on the same plane wrote it), not a bed: no bed or
            // shallows; the shore fade stays (but for a stacked sheet), as with Reflections alone.
            see_through = false;
            twin = !stacked;
            deep = -1.0;
            through = -1.0;
        }
    }
    // A pixel's width on the water, stretched along the view as it grazes the surface.
    let foot = dist * 2.0 / (u.proj[1][1] * size.y) / max(v.y, 0.05);
    let sweep = sweep_at(dist, v.y);
    var n = ripple_normal(i.world, dist, foot, sweep);
    // Water's surface: the glints' ripples (`gn`), and the rain's rings tilting the reflection a little and brightening
    // it (`ring`; not the highlight, whose narrow peak a ring would switch on and off). The rings fade out before they
    // shrink under a few pixels (they would sparkle).
    var gn = n;
    var ring = 0.0;
    let rain = u.water.z * clamp(1.0 - dist / RAIN_NEAR, 0.0, 1.0) * (1.0 - smoothstep(RING_FOOT.x, RING_FOOT.y, foot));
    if (surface) {
        if (u.sun.w > 0.0 || (see_through && i.on_level > 1.5)) {
            gn = glint_normal(i.world, foot, sweep);
        }
        if (rain > 0.0) {
            let g = i.world.xz;
            let t = u.water.w;
            let e = 0.03;
            ring = rings(g, t);
            let gx = (rings(g + vec2<f32>(e, 0.0), t) - ring) / e;
            let gz = (rings(g + vec2<f32>(0.0, e), t) - ring) / e;
            let tilt = vec3<f32>(gx, 0.0, gz) * (RAIN_TILT * rain);
            n = normalize(n + tilt);
        }
    }

    // Premultiplied colour and weight, built in layers.
    var rgb = vec3<f32>(0.0);
    var a = 0.0;
    // A stacked sheet's share: what most textured meshes are blended at (effects.wgsl fs; not 0x44 over 126, nor the
    // additive classes, which cover nothing).
    let alpha = select(smoothstep(0.0, COVER, own.a), clamp(own.a * 4.0, 0.0, 1.0), stacked);
    // How strongly Water's own additions (foam, highlight, rings) show: on a stream's sheet, from its mean alpha (as
    // `alpha` is made: a stacked sheet's weaker, so it does not add them again over the sheet under it).
    let added = select(alpha, select(smoothstep(0.0, COVER, mean_a), clamp(mean_a * 4.0, 0.0, 1.0), stacked), stream);
    let fog = clamp((u.fog.y - dist) / max(u.fog.y - u.fog.x, 1e-3), 0.0, 1.0);
    // The bed and the depth's colour: scenery water only. The frame copy was taken with it drawn (an effect sheet draws
    // after it), and its bed is the ground under it; an open sea sheet's often ends short of the sheet, which
    // would draw the seabed's edge across the sea.
    if (surface && see_through && i.on_level > 1.5) {
        // The bed bent by the ripples. A shifted look-up that lands on something in front of the water keeps the
        // straight one.
        if (u.info.w > 0.5) {
            let k = REFRACT * clamp(deep, 0.0, 1.0) / (1.0 + dist / 20.0);
            var px = clamp(i.pos.xy + gn.xz * k * size.y, vec2<f32>(0.0), size - 1.0);
            if (linear(textureLoad(depth, vec2<i32>(px), 0).x) <= linear(i.pos.z)) {
                px = i.pos.xy;
            }
            let bed = alpha * fog * shore;
            rgb = textureLoad(scene, vec2<i32>(px), 0).rgb * bed;
            a = bed;
        }
        // The depth's own colour: the water's, darker, over the bed with the ray's length through the water.
        let deep_w = DEEP_MAX * (1.0 - exp(-through / CLARITY)) * alpha * fog;
        let deep_c = to_target(own.rgb) * DEEP_SHADE;
        rgb = rgb * (1.0 - deep_w) + deep_c * deep_w;
        a = a + deep_w * (1.0 - a);
    }

    // Water's High: the scene mirrored in this surface's plane, with or without Reflections.
    let scene_here = scene_mirrored(i.world.y);
    let whole = scene_here;
    if (u.water.y > 0.5 || whole) {
        var r = reflect(v, n);
        r.y = min(r.y, -0.02);
        r = normalize(r);

        // The mirrored layer, bent by the ripples: the whole scene, or a mirrored character.
        let ch = mirrored(i.pos.xy, size, n.xz * 0.04, i.world.y);
        // Faded in and out (reflect.rs scene_fade): over the screen-space reflection with Reflections, else over none.
        // Tapered toward the edge of its plane's match, so water sloping off the plane (a stream between two levels)
        // or a sheet bobbing across it changes smoothly, not at a hard line.
        let off = abs(i.world.y - u.mirror_heights.x);
        let fade = select(0.0, u.scene.y * (1.0 - smoothstep(0.5 * PLANE_MATCH, PLANE_MATCH, off)), whole);
        // The sky, with the sky clouds no finer than a pixel or the ripples' bend here (they fade with distance);
        // where the mirrored scene covers it wholly, the dome alone (it doesn't show).
        var colour = to_target(sky(r));
        if (fade < 1.0) {
            let spread = 2.0 / (u.proj[1][1] * size.y) + 2.0 * RIPPLE_TILT * clamp(1.0 - dist / 60.0, 0.0, 1.0)
                + 2.0 * RING_TILT * rain;
            colour = sky_clouds(r, spread);
        }
        if (u.water.y > 0.5 && u.info.w > 0.5 && fade < 1.0) {
            let b = march(i.world, r, size, jitter(i.pos.xy));
            if (b > 0.0) {
                let uv = to_uv(project(i.world + r * b));
                let texel = vec2<i32>(clamp(uv * size, vec2<f32>(0.0), size - 1.0));
                let hit_rgb = textureLoad(scene, texel, 0).rgb;
                // Faded toward the sky near the screen's edges and the ray's end.
                let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
                let from_scene = smoothstep(0.0, 0.08, edge) * (1.0 - smoothstep(0.7, 1.0, b / RAY));
                // The copy holds target values; the sky is gamma-space: brought to the target above.
                colour = mix(colour, hit_rgb, from_scene);
            }
        }
        colour = mix(colour, ch.rgb, fade);
        // The water's hue at full brightness (its colour is gamma bytes, as the target's when the shaders encode it).
        // The mirrored scene takes it from the still colour: brighter than the sky, it would show a scrolling hue.
        let tint = select(own.rgb, still.rgb, whole);
        let hue = to_target(tint / max(max(tint.r, tint.g), max(tint.b, 1e-3)));
        colour = colour * mix(vec3<f32>(1.0), hue, TINT);
        let cos_i = clamp(dot(n, -v), 0.0, 1.0);
        let fresnel = F0 + (1.0 - F0) * pow(1.0 - cos_i, 5.0);
        // The water's alpha says how much of the bed shows through it, not how much it reflects: it only fades the
        // reflection out where the water itself fades out (a sheet's edges, holes in its texture).
        // The mirrored scene is brighter than the sky it replaces, so a sheet's scrolling texture alpha (Buburimu's
        // join swings 0.09..0.13) would make it pulse: it takes the cover from `still` instead.
        // A stream's sheet scrolls even that fast (Jugner's): it takes its mean alpha, stacked or not.
        let steady_a = select(still.a, mean_a, stream);
        let steady = select(smoothstep(0.0, COVER, steady_a), clamp(mean_a * 4.0, 0.0, 1.0), stacked);
        let cover = select(alpha, steady, whole && (!stacked || stream));
        let w = min(fresnel, MAX_WEIGHT) * cover * fog * select(1.0, fade, u.water.y < 0.5);
        // A mirrored character over it, at least CHARACTER strong (in the whole scene it is as strong as the rest; on
        // a sheet left out of it, the scene's layer is not a character's).
        let c_a = select(ch.a, 0.0, scene_here);
        let wc = mix(w, max(w, CHARACTER * alpha * fog), c_a) * shore;
        rgb = rgb * (1.0 - wc) + mix(colour, ch.rgb, c_a) * wc;
        a = a + wc * (1.0 - a);
    }

    if (surface) {
        // The sea out to the horizon: where the fog covers it, the sky just over the horizon mirrored in it.
        if (sea && fog < 1.0) {
            // From the sheet's still colour: far off its texture's detail is under a pixel, and would sparkle.
            let still_a = select(smoothstep(0.0, COVER, still.a), clamp(still.a * 4.0, 0.0, 1.0), stacked);
            let hz = HORIZON * (1.0 - fog) * still_a * smoothstep(HORIZON_FOG.x, HORIZON_FOG.y, u.fog.y);
            let hue = to_target(still.rgb / max(max(still.r, still.g), max(still.b, 1e-3)));
            let far = to_target(sky(normalize(vec3<f32>(v.x, -min(abs(v.y), HORIZON_UP), v.z)))) * mix(vec3<f32>(1.0), hue, HORIZON_TINT);
            rgb = rgb * (1.0 - hz) + far * hz;
            a = a + hz * (1.0 - a);
        }
        // Foam along the waterline: two drifting layers of noise, lace rather than a sheet, thickest at the line and
        // thinner over a deep bed; on a sea, waves washing in too.
        let near = clamp(1.0 - dist / 120.0, 0.0, 1.0);
        let reach = select(FOAM_EDGE * 1.5, WASH_REACH, sea);
        if (sd.x < reach && near > 0.0) {
            let t = u.info.z;
            let p = i.world.xz;
            var band = 1.0 - smoothstep(0.0, FOAM_EDGE, sd.x);
            if (sea) {
                // Each stretch of coast at its own moment: a line coming in, strongest as it reaches the shore.
                let front = fract(t / WASH_PERIOD + wnoise(p * 0.04) * 3.0);
                let at = (1.0 - front) * WASH_REACH;
                let x = (sd.x - at) / WASH_WIDTH;
                band = max(band, exp(-x * x) * smoothstep(0.0, 0.35, front) * 0.8);
            }
            // Thin lines fade out before they shrink under a pixel.
            band = band * band * (1.0 - smoothstep(FOAM_FOOT.x, FOAM_FOOT.y, foot));
            let coarse = wnoise(p * FOAM_LUMPS.x + vec2<f32>(t * 0.21, t * 0.13));
            let fine = wnoise(p * FOAM_LUMPS.y - vec2<f32>(t * 0.17, t * 0.29));
            let lumps = mix(0.5, coarse, lump_shows(FOAM_LUMPS.x, foot, sweep)) * 0.6
                + mix(0.5, fine, lump_shows(FOAM_LUMPS.y, foot, sweep)) * 0.4;
            let shallow = mix(FOAM_DEEP, 1.0, 1.0 - smoothstep(0.3, SHALLOW, sd.y));
            let f = FOAM * smoothstep(0.45, 0.75, lumps * 0.7 + band * 0.5) * band * shallow * added * fog * near;
            let lit = min(u.ambient.rgb + u.sun_color.rgb * max(-u.sun.y, 0.0), vec3<f32>(1.0));
            rgb = rgb * (1.0 - f) + to_target(lit * FOAM_LIGHT) * f;
            a = a + f * (1.0 - a);
        }
        // The highlight and the rings' light, added.
        let lit = added * fog * shore;
        rgb = rgb + glint(gn, v, dist) * lit;
        // The rings show on shallows too (the drops land there).
        let lamp = min(u.ambient.rgb + u.sun_color.rgb * max(-u.sun.y, 0.0), vec3<f32>(1.0));
        rgb = rgb + to_target(lamp) * (RAIN_LIGHT * ring * rain * added * fog * select(1.0, 0.0, twin));
    }
    // FFXI_REFLECT_DEBUG: the water found, scenery magenta and effect meshes cyan, at half strength.
    if (u.counts.y > 0.5) {
        return vec4<f32>(select(vec3<f32>(0.0, 1.0, 1.0), vec3<f32>(1.0, 0.0, 1.0), i.on_level > 1.5) * 0.5, 0.5);
    }
    return vec4<f32>(rgb, a);
}

// The height of the scene point on the same line from the eye as the ray's point `b` along it (at depth `w`), the
// scene there being `s` deep.
fn scene_height(p: vec3<f32>, r: vec3<f32>, b: f32, w: f32, s: f32) -> f32 {
    return u.eye.y + (p.y + r.y * b - u.eye.y) * s / w;
}

// The first scene point the reflected ray from `p` along `r` meets on screen within RAY, at least SELF over `p`, as its
// distance along the ray, or a negative distance on a miss.
//
// The march steps evenly across the screen, not along the ray: the ray's ends are projected, cut at the near plane,
// and walked in at most STEPS equal screen steps (every pixel or more), with depth interpolated as 1/w, as the
// rasteriser does. Steps fixed in world units land on different pixels as the camera moves, which made reflections
// warp and bubble. Each pixel starts its steps at its own fraction `j` of a step (a fixed screen pattern),
// so neighbouring rays sample between each other's steps and thin things show as fine grain, not bands.
// A step is a candidate when the ray is behind the scene there by less than its depth change since the step before
// (plus a margin): it was in front of that scene at the step before. REFINE halvings between the two steps then find
// where it passes behind, and the candidate is
// a hit when the ray lies at most THICK (plus 1% of the distance, plus the last halving's depth change) behind the
// scene there. Judged at the refined point, not at the step: a long step lands far behind a wall it really meets
// (most steps on a far wall are several units deep), and judged there only the pixels whose start happened to land
// within THICK of the wall hit, which drew the wall's reflection as rows of dots and the sky between. A ray that
// passed behind a thin thing (a character, a post) refines to the thing's edge, where the scene jumps nearer: still a
// miss, and the march goes on, at most MISSES such times.
// It reads the depth from before the effects drew (`before`): a sheet that wrote its own is no scene to mirror, and
// the frame copy there holds the bed from before the sheet.
fn march(p: vec3<f32>, r: vec3<f32>, size: vec2<f32>, j: f32) -> f32 {
    let near = u.fog.z * 2.0;
    let c0 = project(p);
    var len = RAY;
    var c1 = project(p + r * len);
    if (c1.w < near) {
        // Shorten the ray to end just past the near plane (w is linear along it).
        len = len * (c0.w - near) / max(c0.w - c1.w, 1e-6);
        c1 = project(p + r * len);
    }
    let s0 = to_uv(c0) * size;
    let s1 = to_uv(c1) * size;
    let n = clamp(ceil(length(s1 - s0)), 1.0, f32(STEPS));
    let iw0 = 1.0 / c0.w;
    let iw1 = 1.0 / c1.w;
    var prev = 0.0;
    var misses = 0;
    for (var k = 0; k < STEPS; k = k + 1) {
        let f = (f32(k) + j) / n;
        if (f > 1.0) {
            break;
        }
        let px = mix(s0, s1, f);
        if (any(px < vec2<f32>(0.0)) || any(px >= size)) {
            break;
        }
        let w = 1.0 / mix(iw0, iw1, f);
        let w_prev = 1.0 / mix(iw0, iw1, prev);
        let s = linear(textureLoad(before, vec2<i32>(px), 0).x);
        let d = w - s;
        let front = d > 0.0 && d < abs(w - w_prev) + 0.1 + 0.01 * w;
        // The scene point there must lie SELF over the surface the ray leaves. Near its start the ray runs just over
        // the water, and the water's own surface a little higher ahead (scenery water writes its depth) met it there:
        // the water's own colour as dots where a pixel's first step falls nearest its start. Not counted, and the
        // step before stays the last in front: a wall's foot the ray does meet is met again at the next step, higher.
        if (front && scene_height(p, r, len * f * iw1 / mix(iw0, iw1, f), w, s) >= p.y - SELF) {
            continue;
        }
        if (front) {
            var lo = prev;
            var hi = f;
            // The scene's depth where `hi` is.
            var s_hi = s;
            for (var m = 0; m < REFINE; m = m + 1) {
                let mid = 0.5 * (lo + hi);
                let wm = 1.0 / mix(iw0, iw1, mid);
                let pm = clamp(mix(s0, s1, mid), vec2<f32>(0.0), size - 1.0);
                let sm = linear(textureLoad(before, vec2<i32>(pm), 0).x);
                if (wm > sm) {
                    hi = mid;
                    s_hi = sm;
                } else {
                    lo = mid;
                }
            }
            let w_hi = 1.0 / mix(iw0, iw1, hi);
            let w_lo = 1.0 / mix(iw0, iw1, lo);
            // The halvings are not held to SELF: from a step up a wall they come back down to its foot, which the
            // ray does meet (held, every waterline would show a line of sky).
            let b_hi = len * hi * iw1 / mix(iw0, iw1, hi);
            if (w_hi - s_hi < THICK + 0.01 * w_hi + abs(w_hi - w_lo)) {
                // The screen fraction back to the distance along the ray (perspective-correct).
                return b_hi;
            }
            misses = misses + 1;
            if (misses >= MISSES) {
                break;
            }
        }
        prev = f;
    }
    return -1.0;
}
