//! Tone Mapping (Enhanced Graphics, config `tone_mapping`; not retail). Retail draws the world into an 8-bit target,
//! so every blend clips at white: additive spells and glows that stack burn to flat white or yellow-white. With the row
//! on, the world draws into an `Rgba16Float` target ([`HDR_FORMAT`]) holding the same gamma-space values (blended as
//! D3D8 did, the only change being that nothing clips at 1), and the scaling pass (render/scale.rs) brings the range
//! back to the screen's with one of these curves before the colour grading and the gamma ramp.
//!
//! - Neutral (1): every pixel whose brightest channel is below [`KNEE`] is left exactly as it is; above it a shoulder
//!   rolls the brightest channel off towards white, reached at [`WHITE`], and the other two channels are scaled with
//!   it, so a pixel keeps its hue (orange fire stays orange instead of clipping to yellow-white).
//! - Filmic (2): the same kind of shoulder per channel on linear values, from a lower knee ([`FILMIC_KNEE`], linear)
//!   to a farther white ([`FILMIC_WHITE`]): everything darker than the knee (the night, the mid tones) is left as it
//!   is, highlights roll off sooner and more softly and, the channels taken apart, wash towards white as film does.
//!   (The ACES curve was tried first: its toe made a night scene 44% darker.)
//!
//! With the row off the world draws into the 8-bit target and none of this runs.

/// The world's colour target while Tone Mapping is on.
pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Neutral's knee and white, in the scene's gamma-space units (1.0 = retail's white).
pub const KNEE: f32 = 0.85;
pub const WHITE: f32 = 2.5;

/// The largest scene value the curves and the upscaler's input take (gamma space): past both whites, finite.
pub const MAX: f32 = 64.0;

/// Filmic's knee and white, in linear units (gamma 2.2 undone; 1.0 = retail's white).
pub const FILMIC_KNEE: f32 = 0.5;
pub const FILMIC_WHITE: f32 = 8.0;

/// The curves in WGSL: `tonemap(c, op, tm)` (tm: Tone::params) on a gamma-space colour (op 0 returns it as it is; the caller clamps).
pub fn wgsl() -> String {
    format!(
        "const TM_KNEE: f32 = {KNEE:?};\nconst TM_FILMIC_KNEE: f32 = {FILMIC_KNEE:?};\nconst TM_MAX: f32 = {MAX:?};\n{WGSL}"
    )
}

const WGSL: &str = r#"
// Extended Reinhard on the part of x above the knee k, scaled so its slope at the knee is 1 and `white` reaches 1.
fn tm_shoulder(x: f32, k: f32, white: f32) -> f32 {
    if (x <= k) { return x; }
    let span = 1.0 - k;
    let w = (white - k) / span;
    let u = min((x - k) / span, w);
    return k + span * u * (1.0 + u / (w * w)) / (1.0 + u);
}
fn tm_neutral(c: vec3<f32>, white: f32) -> vec3<f32> {
    let m = max(c.r, max(c.g, c.b));
    if (m <= TM_KNEE) { return c; }
    return c * (tm_shoulder(m, TM_KNEE, white) / m);
}
fn tm_filmic(c: vec3<f32>, white: f32) -> vec3<f32> {
    let l = pow(c, vec3<f32>(2.2));
    let f = vec3<f32>(
        tm_shoulder(l.r, TM_FILMIC_KNEE, white),
        tm_shoulder(l.g, TM_FILMIC_KNEE, white),
        tm_shoulder(l.b, TM_FILMIC_KNEE, white),
    );
    return pow(f, vec3<f32>(1.0 / 2.2));
}
// tm (Tone::params): x the exposure as a gamma-space factor, y Neutral's white (gamma), z Filmic's (linear).
fn tonemap(c0: vec3<f32>, op: f32, tm: vec4<f32>) -> vec3<f32> {
    // Finite and not below black: a half that overflowed (stacked DESTCOLOR layers) would make NaN of the scaling.
    let c = clamp(c0, vec3<f32>(0.0), vec3<f32>(TM_MAX)) * tm.x;
    if (op > 1.5) { return tm_filmic(c, tm.z); }
    if (op > 0.5) { return tm_neutral(c, tm.y); }
    return c0;
}
"#;

/// The row and its Exposure and White Point (config `tone_mapping`, `tone_exposure`, `tone_white`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub curve: u32,
    /// Percent of the scene's light (100 as drawn).
    pub exposure: u32,
    /// The scene level that becomes white, in percent of retail's white (Neutral's [`WHITE`] at 250).
    pub white: u32,
}

impl Tone {
    pub const DEFAULT_EXPOSURE: u32 = 100;
    pub const DEFAULT_WHITE: u32 = 250;

    /// The scaling pass's tm: the exposure as a factor on gamma-space values (light x e is gamma x e^(1 / 2.2)),
    /// Neutral's white in gamma units and Filmic's in linear ones, both [`WHITE`] / [`FILMIC_WHITE`] at the default
    /// (Filmic's scaled as the light: x (white / 250)^2.2). The defaults are exactly (1, 2.5, 8).
    pub fn params(&self) -> [f32; 4] {
        let e = self.exposure.clamp(50, 200) as f32 / 100.0;
        let w = self.white.clamp(150, 400) as f32 / Self::DEFAULT_WHITE as f32;
        [e.powf(1.0 / 2.2), WHITE * w, FILMIC_WHITE * w.powf(2.2), 0.0]
    }
}

/// The curve alone, at the default Exposure and White Point.
impl From<u32> for Tone {
    fn from(curve: u32) -> Self {
        Self { curve, exposure: Self::DEFAULT_EXPOSURE, white: Self::DEFAULT_WHITE }
    }
}

/// The scaling pass's operator for the config value (0 off, 1 Neutral, 2 Filmic; anything else off).
pub fn op(tone_mapping: u32) -> f32 {
    match tone_mapping {
        1 | 2 => tone_mapping as f32,
        _ => 0.0,
    }
}

/// The world's colour target format: [`HDR_FORMAT`] with Tone Mapping on, else the window's plain format.
pub fn world_format(tone_mapping: u32, surface: wgpu::TextureFormat) -> wgpu::TextureFormat {
    if op(tone_mapping) > 0.0 { HDR_FORMAT } else { surface.remove_srgb_suffix() }
}

/// The WGSL's tm_shoulder on the CPU (the tests' reference; the WGSL above is what draws).
#[cfg(test)]
fn shoulder(x: f32, k: f32, white: f32) -> f32 {
    if x <= k {
        return x;
    }
    let span = 1.0 - k;
    let w = (white - k) / span;
    let u = ((x - k) / span).min(w);
    k + span * u * (1.0 + u / (w * w)) / (1.0 + u)
}

/// Neutral on the CPU.
#[cfg(test)]
pub(super) fn neutral(c: [f32; 3]) -> [f32; 3] {
    neutral_at(c, Tone::from(1))
}

/// Neutral on the CPU at a Tone's exposure and white.
#[cfg(test)]
pub(super) fn neutral_at(c: [f32; 3], t: Tone) -> [f32; 3] {
    let p = t.params();
    let c = c.map(|x| x.max(0.0) * p[0]);
    let m = c[0].max(c[1]).max(c[2]);
    if m <= KNEE {
        return c;
    }
    c.map(|x| x * shoulder(m, KNEE, p[1]) / m)
}

/// Filmic on the CPU.
#[cfg(test)]
fn filmic(c: [f32; 3]) -> [f32; 3] {
    c.map(|x| shoulder(x.max(0.0).powf(2.2), FILMIC_KNEE, FILMIC_WHITE).powf(1.0 / 2.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_keeps_colours_below_the_knee() {
        for c in [[0.0, 0.0, 0.0], [0.5, 0.25, 0.1], [KNEE, 0.3, 0.6], [0.18, 0.18, 0.18]] {
            assert_eq!(neutral(c), c);
        }
    }

    #[test]
    fn neutral_shoulder() {
        // Continuous at the knee, rising, under 1 until white, 1 from white on.
        let at = |m: f32| neutral([m, m, m])[0];
        assert!((at(KNEE + 1e-4) - (KNEE + 1e-4)).abs() < 1e-5);
        let mut last = at(KNEE);
        for k in 1..=200 {
            let m = KNEE + k as f32 * (WHITE - KNEE) / 200.0;
            let v = at(m);
            assert!(v > last && v <= 1.0 + 1e-6, "{m}: {v} after {last}");
            last = v;
        }
        assert!((at(WHITE) - 1.0).abs() < 1e-5);
        assert!((at(10.0) - 1.0).abs() < 1e-5);
        // Retail's white keeps most of its level.
        assert!(at(1.0) > 0.92 && at(1.0) < 0.94, "{}", at(1.0));
    }

    #[test]
    fn neutral_keeps_hue() {
        // Orange fire twice over: the ratios between the channels stay.
        let o = neutral([2.0, 1.2, 0.4]);
        assert!((o[1] / o[0] - 0.6).abs() < 1e-5 && (o[2] / o[0] - 0.2).abs() < 1e-5, "{o:?}");
        assert!(o[0] <= 1.0);
    }

    #[test]
    fn filmic_keeps_the_darks() {
        // Below the knee (linear 0.5, gamma about 0.73) every channel is left as it is: the night is retail's.
        for c in [[0.0, 0.0, 0.0], [0.1, 0.05, 0.2], [0.18f32.powf(1.0 / 2.2); 3], [0.7, 0.6, 0.72]] {
            let f = filmic(c);
            assert!(f.iter().zip(c).all(|(a, b)| (a - b).abs() < 1e-5), "{c:?}: {f:?}");
        }
        // Rising, under 1, white at FILMIC_WHITE; retail's white keeps most of its level.
        let mut last = 0.0;
        for k in 1..=200 {
            let v = filmic([k as f32 * 0.02; 3])[0];
            assert!(v >= last && v <= 1.0 + 1e-6, "{k}: {v}");
            last = v;
        }
        assert!((filmic([FILMIC_WHITE.powf(1.0 / 2.2); 3])[0] - 1.0).abs() < 1e-4);
        assert!(filmic([1.0; 3])[0] > 0.86 && filmic([1.0; 3])[0] < 0.9, "{:?}", filmic([1.0; 3]));
        // Twice-over orange washes towards white (the channels apart), unlike Neutral.
        let o = filmic([2.0, 1.2, 0.4]);
        assert!(o[1] / o[0] > 0.6, "{o:?}");
    }

    #[test]
    fn default_exposure_and_white_are_the_curves_own() {
        // Exactly: the defaults draw as the row alone did.
        assert_eq!(Tone::from(1).params(), [1.0, WHITE, FILMIC_WHITE, 0.0]);
        // Exposure is light: 2x light is 2^(1 / 2.2) on the gamma-space scene.
        let p = Tone { curve: 1, exposure: 200, white: 400 }.params();
        assert!((p[0] - 2f32.powf(1.0 / 2.2)).abs() < 1e-6);
        assert!((p[1] - 4.0).abs() < 1e-6 && (p[2] - FILMIC_WHITE * 1.6f32.powf(2.2)).abs() < 1e-3);
        // Out of range is clamped; the lowest white is still past both knees.
        let p = Tone { curve: 2, exposure: 5, white: 10 }.params();
        assert!((p[0] - 0.5f32.powf(1.0 / 2.2)).abs() < 1e-6 && p[1] > KNEE && p[2] > FILMIC_KNEE);
    }

    #[test]
    fn world_format_follows_the_row() {
        use wgpu::TextureFormat as F;
        assert_eq!(world_format(0, F::Bgra8UnormSrgb), F::Bgra8Unorm);
        assert_eq!(world_format(1, F::Bgra8UnormSrgb), HDR_FORMAT);
        assert_eq!(world_format(2, F::Rgba8Unorm), HDR_FORMAT);
        assert_eq!(world_format(7, F::Rgba8Unorm), F::Rgba8Unorm);
    }
}
