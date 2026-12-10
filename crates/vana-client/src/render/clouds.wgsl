// Sky clouds (ours, not retail; render/clouds.rs): one cloud layer on a curved shell over the camera, over retail's
// sky dome and under everything else. Drawn in the zone pass after the opaque and cut-out scenery, at the far plane
// with a less-equal test, so only the pixels where the dome shows run it. The clouds' own shapes and colour are
// clouds_lib.wgsl's (clouds.rs puts it first).

@group(0) @binding(0) var<uniform> cl: CloudU;
@group(0) @binding(1) var noise: texture_2d<f32>;
@group(0) @binding(2) var nsamp: sampler;

// The noise with the hardware's own derivatives (clouds_lib.wgsl tap).
fn tap(uv: vec2<f32>, f: f32) -> vec4<f32> {
    return textureSample(noise, nsamp, uv);
}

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
    let far = cl.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    let k = cloud_toward(normalize(far.xyz / far.w - cl.eye.xyz));
    return vec4<f32>(select(pow(k.rgb, vec3<f32>(2.2)), k.rgb, cl.eye.w > 0.5), k.a);
}

// The mirrored scene's sky (Water's High, clouds.rs Clouds::draw_water): retail's dome with the clouds over it, opaque,
// in place of the dome drawn under it. That one finds each pixel's ray through the mirror's oblique projection, whose
// tilted far plane puts it behind the eye for part of the view (the horizon's colour there); this pass's uniform has
// the mirrored camera without it.
@fragment
fn fs_clouds_sky(in: CloudOut) -> @location(0) vec4<f32> {
    let far = cl.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let ray = normalize(far.xyz / far.w - cl.eye.xyz);
    let k = cloud_toward(ray);
    let col = mix(dome(ray), k.rgb, k.a);
    return vec4<f32>(select(pow(col, vec3<f32>(2.2)), col, cl.eye.w > 0.5), 1.0);
}
