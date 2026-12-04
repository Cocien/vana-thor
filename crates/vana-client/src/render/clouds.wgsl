// Sky clouds (ours, not retail; render/clouds.rs): one cloud layer on a curved shell over the camera, over retail's
// sky dome and under everything else. Drawn in the zone pass after the opaque and cut-out scenery, at the far plane
// with a less-equal test, so only the pixels where the dome shows run it.

struct CloudU {
    inv_view_proj: mat4x4<f32>,
    // xyz: the eye; w: 1 when the target holds gamma bytes (no sRGB encode).
    eye: vec4<f32>,
    sky_colors: array<vec4<f32>, 8>,
    sky_stops: array<vec4<f32>, 2>,
    // x: cover, y: edge softness, z: shape scale, w: overcast deck.
    shape: vec4<f32>,
    // x: darkness, y: storm cores, z: cover (none at 0), w: how much shows (setting, outdoors).
    tone: vec4<f32>,
    // xy: the wind's offset (texture units, wrapped), z: the slow change of shape, w: 1 on Strong (self-shading).
    wind: vec4<f32>,
    // xyz: toward the sun or moon (world, y down), w: 1 for the moon.
    sun: vec4<f32>,
    // rgb: the sun's or moon's colour (gamma).
    light: vec4<f32>,
    // The high wisps (Strong): xy their offset (texture units, wrapped), z how many (0: none), w the way their wind
    // blows (radians in x, z), which their streaks run along.
    high: vec4<f32>,
};

@group(0) @binding(0) var<uniform> c: CloudU;
@group(0) @binding(1) var noise: texture_2d<f32>;
@group(0) @binding(2) var nsamp: sampler;

struct CloudOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_clouds(@builtin(vertex_index) i: u32) -> CloudOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    var out: CloudOut;
    // At the far plane: the less-equal test passes only where nothing was drawn.
    out.clip = vec4<f32>(p, 1.0, 1.0);
    out.ndc = p;
    return out;
}

fn stop_at(k: u32) -> f32 {
    return c.sky_stops[k / 4u][k % 4u];
}

// Retail's dome colour toward `ray` (zone.wgsl sky_at, from this pass's copy of the rings).
fn dome(ray: vec3<f32>) -> vec3<f32> {
    let e = asin(clamp(-ray.y, -1.0, 1.0)) / 1.5707963;
    var col = c.sky_colors[0].rgb;
    for (var k = 0u; k < 7u; k = k + 1u) {
        let a = stop_at(k);
        let b = stop_at(k + 1u);
        if (e >= a && b > a) {
            col = mix(c.sky_colors[k].rgb, c.sky_colors[k + 1u].rgb, clamp((e - a) / (b - a), 0.0, 1.0));
        }
    }
    return col;
}

// The shell's radius in layer heights: the clouds flatten toward the horizon as on a planet.
const SHELL_R: f32 = 12.0;

// The cloud's density field at texture point `uv` (0..1, before cover).
fn field(uv: vec2<f32>) -> f32 {
    let base = textureSample(noise, nsamp, uv).r;
    let detail = textureSample(noise, nsamp, uv * 3.1 + vec2<f32>(0.37, c.wind.z)).g;
    let morph = textureSample(noise, nsamp, uv * 0.5 + vec2<f32>(c.wind.z * 0.5, 0.71)).b;
    return base * 0.6 + detail * 0.22 + morph * 0.18;
}

// The high wisps' layer, in layer heights above the eye (the clouds are at 1).
const HIGH_H: f32 = 4.0;

// The high wisps toward `ray` (up: its height over the horizon, clamped): thin streaks along their wind, in patches.
fn wisps(ray: vec3<f32>, upc: f32) -> f32 {
    let h = HIGH_H;
    let t = sqrt(SHELL_R * SHELL_R * upc * upc + 2.0 * SHELL_R * h + h * h) - SHELL_R * upc;
    let p = ray.xz * t / h;
    let a = c.high.w;
    // Along the wind (x) stretched, across it (y) tight.
    let q = vec2<f32>(p.x * cos(a) + p.y * sin(a), -p.x * sin(a) + p.y * cos(a));
    let s = c.shape.z * 0.4;
    // Parallel streaks seen along their own way converge on the horizon like beams: looking along the wind, low
    // down, they give way to patches (as long as wide).
    let d = dot(ray.xz, vec2<f32>(cos(a), sin(a)));
    let along2 = d * d / max(dot(ray.xz, ray.xz), 1e-8);
    let round = along2 * (1.0 - smoothstep(0.55, 0.95, upc));
    let long = textureSample(noise, nsamp, vec2<f32>(q.x * s * 0.6, q.y * s * 1.5) + c.high.xy).g;
    let wide = textureSample(noise, nsamp, q * s + c.high.xy).g;
    let streak = mix(long, wide, round);
    let patches = textureSample(noise, nsamp, p * c.shape.z * 0.8 + c.high.yx * 0.5).r;
    return smoothstep(0.42, 0.85, streak) * smoothstep(0.35, 0.7, patches);
}

@fragment
fn fs_clouds(in: CloudOut) -> @location(0) vec4<f32> {
    return clouds_at(in.ndc);
}

// The scene as it was before retail's sky elements (the stars, the moon) were drawn over it (clouds.rs Clouds::snap).
@group(1) @binding(0) var before: texture_2d<f32>;

// The sky veil (clouds.rs Clouds::veil): over the scene with the sky elements, the scene without them by the clouds'
// alpha, so what they added shows only where the clouds let it through. Where they drew nothing the two are the same.
@fragment
fn fs_veil(in: CloudOut) -> @location(0) vec4<f32> {
    let a = clouds_at(in.ndc).a;
    return vec4<f32>(textureLoad(before, vec2<i32>(in.clip.xy), 0).rgb, a);
}

// The clouds' colour (gamma or linear as the target wants) and alpha at `ndc`.
fn clouds_at(ndc: vec2<f32>) -> vec4<f32> {
    let far = c.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    let ray = normalize(far.xyz / far.w - c.eye.xyz);
    let up = -ray.y;
    // The texture is sampled with its own derivatives everywhere (no early return before the samples), so the
    // mip chain keeps the far clouds from shimmering; below the horizon the alpha is 0.
    let upc = max(up, 0.02);
    // Distance to the shell at height 1 above the eye on a sphere of radius SHELL_R.
    let t = sqrt(SHELL_R * SHELL_R * upc * upc + 2.0 * SHELL_R + 1.0) - SHELL_R * upc;
    let p = ray.xz * t;
    let uv = p * c.shape.z * 0.4 + c.wind.xy;
    let n = field(uv);
    // shape.x is the field's level that leaves `cover` of the sky above it, shape.y the edge's width (both from the
    // noise's own spread, clouds.rs threshold).
    let thr = c.shape.x;
    let w = c.shape.y;
    var dens = smoothstep(thr - w * 0.25, thr + w, n);
    // Fine detail eats into the thin parts (A: 32 cells across), so the edges break up instead of blurring.
    let fine = textureSample(noise, nsamp, uv * 1.3 + vec2<f32>(c.wind.z * 0.7, 0.19)).a;
    let erode = (1.0 - fine) * 0.45;
    dens = clamp((dens - erode) / (1.0 - erode), 0.0, 1.0);
    dens = max(dens, c.shape.w * (0.78 + 0.22 * n));
    // How thick the cloud is above its edge: thick parts are dark beneath, thin ones let the light through.
    let thick = smoothstep(thr, thr + w * 2.5, n);
    // Storm towers: the thickest parts, darker the deeper they go.
    let core = smoothstep(thr + w, thr + w * 3.0, n) * c.tone.y;

    // Light: on Strong the side toward the sun (where the field falls away toward it) is lit and the far side shaded.
    let to_sun = c.sun.xyz;
    let flat = to_sun.xz / max(length(to_sun.xz), 1e-3) * 0.03;
    // Subtle skips the second look (uniform branch).
    var n2 = n;
    if (c.wind.w > 0.5) {
        n2 = field(uv + flat);
    }
    let body = mix(1.0, 0.35, thick);
    let sunlit = clamp(0.5 + (n - n2) / max(w, 0.02) * 0.6, 0.0, 1.0);
    let lit = mix(body, body * (0.65 + 0.55 * sunlit), c.wind.w);

    let zen = dome(vec3<f32>(0.0, -1.0, 0.0));
    let hor = dome(normalize(vec3<f32>(ray.x, -0.02, ray.z)));
    let dark = c.tone.x;
    let lum = vec3<f32>(0.299, 0.587, 0.114);
    var lit_col = min(c.light.rgb * 0.55 + hor * 0.45, vec3<f32>(1.0));
    // No brighter than the sky can light them (at night the moon's colour is bright but the sky is not), and grey in
    // dark weather (no yellow sun tint on storm clouds).
    let cap = dot(hor, lum) * 1.5 + 0.04;
    lit_col = lit_col * min(1.0, cap / max(dot(lit_col, lum), 1e-3));
    lit_col = mix(lit_col, vec3<f32>(dot(lit_col, lum)), dark * 0.8) * (1.0 - 0.5 * dark);
    let shade_col = (zen * 0.5 + hor * 0.25) * (1.0 - 0.6 * dark) * (1.0 - 0.45 * core);
    // The silver lining: thin edges toward the sun.
    let edge = (1.0 - dens) * pow(max(dot(ray, to_sun), 0.0), 10.0) * 0.5 * (1.0 - dark);
    // The towers' tops keep less of the light too (lit only at their rims).
    var col = mix(shade_col, lit_col * (1.0 - 0.2 * core), clamp(lit, 0.0, 1.0)) + lit_col * edge;
    // Toward the horizon the clouds go into the dome's own haze.
    let behind = dome(ray);
    let haze = pow(1.0 - upc, 6.0) * 0.75;
    col = mix(col, behind, haze);
    let horizon = smoothstep(0.02, 0.16, up) * c.tone.w;
    var alpha = dens * horizon * smoothstep(0.0, 0.05, c.tone.z + c.shape.w);
    // The high wisps behind them (Strong; a uniform branch): thin, catching the sun's or moon's colour, under the
    // clouds where both show.
    if (c.high.z > 0.0) {
        // Low down their parallel streaks converge on the horizon like beams (toward a low sun): they fade out there.
        let wa = wisps(ray, upc) * c.high.z * 0.45 * horizon * smoothstep(0.18, 0.5, up);
        let wcol = mix(min(lit_col * 1.25 + vec3<f32>(0.05), vec3<f32>(1.0)), behind, haze);
        let a = alpha + wa * (1.0 - alpha);
        col = (col * alpha + wcol * wa * (1.0 - alpha)) / max(a, 1e-4);
        alpha = a;
    }
    let out = clamp(col, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(select(pow(out, vec3<f32>(2.2)), out, c.eye.w > 0.5), alpha);
}
