// Cloud shadows' cover (ours, render/clouds.rs Sky::shadow), shared by the zone shader (zone.wgsl cloud_lit) and the
// clouds' flash test: the sky clouds' cover at noise point `uv`, where a ground point's ray to the sun meets their
// layer, as clouds_lib.wgsl cloud_toward finds it (the same field, level and edge), read at CLOUD_LOD so a shadow is
// soft and slow. `shape`: the field's level, its edge's width, the overcast deck and the slow change of shape. The
// includer declares `cloud_noise` (the clouds' noise) and `cloud_samp` (repeating). 0 clear to 1 a cloud's full shade.

// The noise's mip level read near the eye (16 texels a tile: a cloud's edge falls over a hundred world units or so, so
// it sweeps past softly as the camera turns; clouds.rs SHADOW_MIP calibrates the cover at it).
const CLOUD_LOD: f32 = 4.0;
// The mip level at ground point `p` seen from `eye`, `k` noise units per world unit, a pixel `pixel` radians across:
// CLOUD_LOD near, coarser as a pixel's footprint on the ground grows with distance and a grazing view (two texels to
// a footprint), so the far ground never shimmers. Walls (a level view) take the most grazing footprint: the view's
// slope is held at least 0.01 (about half a degree), past which the footprint is past the coarsest mip anyway.
fn cloud_lod(p: vec3<f32>, eye: vec3<f32>, k: f32, pixel: f32) -> f32 {
    let v = p - eye;
    let d = length(v);
    let foot = d * pixel / max(abs(v.y) / max(d, 1e-3), 0.01) * k * 256.0 * 2.0;
    return clamp(log2(max(foot, 1e-6)), CLOUD_LOD, 8.0);
}
// What an overcast deck leaves of a cloud's shade everywhere: under a full deck the ground is evenly dimmed by about
// this share of a cloud's shadow, the clouds' shapes showing only faintly in it. (The sky takes the deck's max with
// the clouds, so thick clouds in a deck shade a little less here than in clear skies: the deck's light is diffuse.)
const CLOUD_OVERCAST: f32 = 0.55;

// How far past CLOUD_LOD (mip levels) the field gives way to its mean (`mean`, clouds.rs shadow_mean): the far
// ground takes the clouds' average shade evenly, never a blurred patch that lightens or darkens as the view moves.
const CLOUD_FAR: f32 = 2.5;

fn cloud_cover(uv: vec2<f32>, shape: vec4<f32>, lod: f32, mean: f32) -> f32 {
    let m = shape.w;
    let n = textureSampleLevel(cloud_noise, cloud_samp, uv, lod).r * 0.6
        + textureSampleLevel(cloud_noise, cloud_samp, uv * 3.1 + vec2<f32>(0.37, m), lod).g * 0.22
        + textureSampleLevel(cloud_noise, cloud_samp, uv * 0.5 + vec2<f32>(m * 0.5, 0.71), lod).b * 0.18;
    let thr = shape.x;
    let w = shape.y;
    var dens = smoothstep(thr - w * 0.25, thr + w, n);
    let erode = (1.0 - textureSampleLevel(cloud_noise, cloud_samp, uv * 1.3 + vec2<f32>(m * 0.7, 0.19), lod).a) * 0.45;
    dens = clamp((dens - erode) / (1.0 - erode), 0.0, 1.0);
    return mix(mix(dens, CLOUD_OVERCAST, shape.z), mean, smoothstep(CLOUD_LOD, CLOUD_LOD + CLOUD_FAR, lod));
}
