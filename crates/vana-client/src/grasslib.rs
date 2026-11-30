//! The grass's plant library (ours, not retail): what Enhanced Graphics' Grass can grow. The first is the blades
//! render/grass.rs draws itself; the rest are plants standing in the game's own zones, each named here by its zone, its
//! texture and where on it the picture is. No picture is shipped: a plant is read from the player's game files (their
//! DAT packs over them) the first time it has a share, off the main thread (`read`).

use crate::dat::zone::Texture;
use crate::dat::{DatIndex, chunks, zone};
use anyhow::{Context, Result};

/// A plant: its config key, its row's name and help, its zone and texture, its pictures on it (left, top, right,
/// bottom in 64ths, so a texture of any size) and how large it stands, width and height in world units.
pub struct Plant {
    pub key: &'static str,
    pub name: &'static str,
    pub help: &'static str,
    zone: u32,
    texture: &'static str,
    pictures: &'static [[u8; 4]],
    pub size: [f32; 2],
}

macro_rules! plant {
    ($key:literal, $name:literal, $from:literal, $zone:literal, $tex:literal, $pics:expr, $w:literal x $h:literal) => {
        Plant {
            key: $key,
            name: $name,
            help: concat!(
                "How much of the Grass setting's grass is this plant, next to the others: ",
                $from,
                ", read from your own game files. 0 grows none (not retail)."
            ),
            zone: $zone,
            texture: concat!("model   ", $tex),
            pictures: &$pics,
            size: [$w, $h],
        }
    };
}

/// Everything that can grow: the blades (index 0) and the plants.
pub const COUNT: usize = 21;

/// Sizes are the game's own, the tallest lowered to what reads as ground cover.
#[rustfmt::skip]
pub const PLANTS: [Plant; COUNT] = [
    Plant {
        key: "blades",
        name: "Blades",
        help: "How much of the Grass setting's grass is the plain blades, in the colour of the ground, next to the \
               plants. With every share at 0 the blades grow alone (not retail).",
        zone: 0,
        texture: "",
        pictures: &[],
        size: [0.0; 2],
    },
    plant!("latheine", "La Theine Grass", "the grass of La Theine Plateau", 102, "rat_w08c", [[1, 3, 64, 64]], 0.75 x 0.7),
    plant!("sarutabaruta", "Sarutabaruta Grass", "the tall yellow-green grass of East Sarutabaruta", 116, "sal_w04c",
        [[0, 32, 32, 64]], 1.0 x 0.9),
    plant!("sarutabaruta_s", "Sarutabaruta [S] Grass", "the deep green grass of West Sarutabaruta [S]", 95, "sal_w04c",
        [[0, 32, 32, 64]], 1.0 x 0.8),
    plant!("windurst", "Windurst Grass", "the light green grass of Windurst Waters", 238, "win_ku02", [[1, 1, 64, 64]],
        0.9 x 0.8),
    plant!("beadeaux", "Beadeaux Grass", "the low grass of Beadeaux", 147, "be_w02c", [[16, 49, 40, 64]], 1.2 x 0.45),
    plant!("riverne", "Riverne Grass", "the grass of Riverne - Site #B01", 29, "tu_w06c", [[1, 1, 64, 32], [1, 33, 64, 64]],
        1.4 x 0.65),
    plant!("ronfaure_s", "Ronfaure [S] Oats", "the seeding grass of East Ronfaure [S]", 81, "ron_w05c", [[1, 1, 64, 64]],
        1.0 x 0.75),
    plant!("ghoyu", "Ghoyu's Straw", "the low golden grass of Ghoyu's Reverie", 129, "eli_w02", [[24, 49, 64, 64]],
        1.3 x 0.4),
    plant!("batallia_s", "Batallia [S] Barley", "the ears of Batallia Downs [S]", 84, "nor_w_a", [[16, 1, 48, 63]],
        0.9 x 1.1),
    plant!("altepa", "Altepa Reeds", "the reeds of Western Altepa Desert's oases", 125, "ri_w10c",
        [[1, 1, 64, 32], [1, 33, 64, 64]], 1.2 x 0.8),
    plant!("yhoator", "Yhoator Reeds", "the reeds of Yhoator Jungle", 124, "ug_w01c", [[1, 1, 64, 64]], 1.4 x 1.1),
    plant!("aydeewa", "Aydeewa Reeds", "the blue-tipped reeds of Aydeewa Subterrane", 68, "ug_w01c", [[1, 1, 64, 64]],
        1.2 x 0.9),
    plant!("promyvion", "Promyvion Grass", "the pale grass of Promyvion - Mea", 20, "mea_ob_4",
        [[1, 0, 64, 32], [1, 32, 32, 64]], 0.9 x 0.9),
    plant!("yuhtunga", "Yuhtunga Leaves", "the broad leaves of Yuhtunga Jungle", 123, "yu_w08c",
        [[1, 1, 32, 32], [33, 1, 64, 32], [1, 33, 32, 64], [33, 33, 64, 64]], 0.8 x 0.75),
    plant!("giddeus", "Giddeus Fronds", "the low fronds of Giddeus", 145, "gid_w02c",
        [[0, 33, 16, 48], [0, 50, 16, 64]], 0.7 x 0.45),
    plant!("giddeus_spear", "Giddeus Spears", "the spear leaves of Giddeus", 145, "gid_w01c", [[0, 32, 32, 64]],
        0.9 x 0.8),
    plant!("boyahda", "Boyahda Sprouts", "the sprouts of the Boyahda Tree", 153, "bo_w07c",
        [[1, 1, 64, 32], [1, 33, 64, 64]], 1.2 x 0.6),
    plant!("caedarva", "Caedarva Weeds", "the dark weeds of Caedarva Mire", 79, "go_kw06", [[1, 33, 46, 64]], 1.2 x 0.6),
    plant!("teriggan", "Teriggan Brush", "the stiff brush of Cape Teriggan", 113, "te_w04c",
        [[1, 1, 32, 32], [1, 33, 32, 64]], 1.0 x 0.7),
    plant!("ronfaure", "Ronfaure Shoots", "the leafy shoots of West Ronfaure", 100, "ron_k01c", [[17, 33, 63, 63]],
        0.9 x 0.6),
];

/// How much of the grass each of PLANTS is, next to the others (0..100).
pub type Shares = [u8; COUNT];

/// The blades alone.
pub const DEFAULT: Shares = {
    let mut s = [0; COUNT];
    s[0] = 100;
    s
};

/// Config `grass_plants` (key to share; a plant it leaves out keeps the default's).
pub fn shares(config: &std::collections::BTreeMap<String, u32>) -> Shares {
    std::array::from_fn(|i| config.get(PLANTS[i].key).map_or(DEFAULT[i], |&v| v.min(100) as u8))
}

/// The pictures of every plant, one a layer of the renderer's texture, in PLANTS' order.
pub const LAYERS: usize = first_layer(COUNT);

/// The layer of plant `i`'s first picture.
pub const fn first_layer(i: usize) -> usize {
    let (mut n, mut k) = (0, 0);
    while k < i {
        n += PLANTS[k].pictures.len();
        k += 1;
    }
    n
}

impl Plant {
    pub fn pictures(&self) -> usize {
        self.pictures.len()
    }

    /// The share of its places it stands on: a wide plant fills more ground than a place.
    pub fn thin(&self) -> f32 {
        (0.27 / (self.size[0] * self.size[0]).max(0.01)).min(1.0)
    }
}

/// A picture's side in texels, and its mip levels (256 down to 8).
pub const SIDE: u32 = 256;
pub const MIPS: u32 = 6;
/// The alpha a texel shows from (retail's ALPHAREF 0x60 on cut-out scenery).
const SHOWS: f32 = 96.0 / 255.0;

/// A picture as the GPU takes it: RGBA8 a mip level, SIDE x SIDE the first.
pub type Picture = Vec<Vec<u8>>;

/// Plant `i`'s pictures from the game files.
pub fn read(index: &DatIndex, i: usize) -> Result<Vec<Picture>> {
    let p = PLANTS.get(i).context("no such plant")?;
    let file = index.read(zone::file_id(p.zone))?;
    let mut found = None;
    // The zone's last texture of the name, as its scenery takes it; the others are not decoded.
    for c in chunks(&file)?.into_iter().filter(|c| c.kind == 0x20 && zone::img_name(c.data) == p.texture) {
        // One that can't be read is left out, as the scenery leaves it out.
        found = zone::parse_img(c.data).ok().or(found);
    }
    let t = found.with_context(|| format!("{}: no texture {} in zone {}", p.name, p.texture, p.zone))?;
    p.pictures.iter().map(|r| picture(&t, *r)).collect()
}

/// One texel, premultiplied.
type Texel = [f32; 4];

/// `rect` (64ths) of a texture as a picture: scaled to SIDE, its mips keeping as much of it showing as the first has.
fn picture(t: &Texture, rect: [u8; 4]) -> Result<Picture> {
    let (w, h) = (t.width as usize, t.height as usize);
    let px = t.pixels();
    anyhow::ensure!(w > 0 && h > 0 && px.len() >= w * h * 4, "{}: no pixels", t.name);
    // Half a 64th inside: the neighbouring pictures' edges stay out.
    let edge = |k: usize, side: usize| (rect[k] as f32 + if k < 2 { 0.5 } else { -0.5 }) / 64.0 * side as f32;
    let (x0, y0, x1, y1) = (edge(0, w), edge(1, h), edge(2, w), edge(3, h));
    anyhow::ensure!(x1 > x0 && y1 > y0, "{}: empty picture", t.name);
    let texel = |x: i32, y: i32| -> Texel {
        let (x, y) = (x.clamp(0, w as i32 - 1) as usize, y.clamp(0, h as i32 - 1) as usize);
        let p = &px[(y * w + x) * 4..][..4];
        let a = p[3] as f32 / 255.0;
        [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, a]
    };
    let sample = |x: f32, y: f32| -> Texel {
        let (x, y) = (x - 0.5, y - 0.5);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let (ix, iy) = (x.floor() as i32, y.floor() as i32);
        let corners = [texel(ix, iy), texel(ix + 1, iy), texel(ix, iy + 1), texel(ix + 1, iy + 1)];
        let weights = [(1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy];
        std::array::from_fn(|k| (0..4).map(|c| corners[c][k] * weights[c]).sum())
    };
    let side = SIDE as usize;
    let (sx, sy) = ((x1 - x0) / SIDE as f32, (y1 - y0) / SIDE as f32);
    // Samples along a texel of ours: one for each of the texture's it covers.
    let (nx, ny) = ((sx.ceil() as usize).clamp(1, 16), (sy.ceil() as usize).clamp(1, 16));
    let mut level: Vec<Texel> = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let mut sum = [0.0; 4];
            for j in 0..ny {
                for i in 0..nx {
                    let at = |p: usize, k: usize, n: usize| p as f32 + (k as f32 + 0.5) / n as f32;
                    let s = sample(x0 + at(x, i, nx) * sx, y0 + at(y, j, ny) * sy);
                    sum = std::array::from_fn(|k| sum[k] + s[k]);
                }
            }
            level.push(sum.map(|v| v / (nx * ny) as f32));
        }
    }
    let total = level.iter().fold([0.0f32; 4], |a, t| std::array::from_fn(|k| a[k] + t[k]));
    anyhow::ensure!(total[3] > 0.0, "{}: the picture is empty", t.name);
    let mean: [f32; 3] = std::array::from_fn(|k| total[k] / total[3]);
    let shown = level.iter().filter(|t| t[3] > SHOWS).count() as f32 / level.len() as f32;
    let mut out = Vec::new();
    let mut side = side;
    for k in 0..MIPS {
        if k > 0 {
            level = halved(&level, side);
            side /= 2;
        }
        let scale = if k == 0 { 1.0 } else { alpha_scale(&level, shown) };
        out.push(level.iter().flat_map(|t| bytes(*t, scale, mean)).collect());
    }
    Ok(out)
}

/// A level at half its side.
fn halved(level: &[Texel], side: usize) -> Vec<Texel> {
    let half = side / 2;
    let quad = |x: usize, y: usize| {
        let at = |dx: usize, dy: usize| level[(2 * y + dy) * side + 2 * x + dx];
        let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
        std::array::from_fn(|k| four.iter().map(|t| t[k]).sum::<f32>() / 4.0)
    };
    (0..half * half).map(|i| quad(i % half, i / half)).collect()
}

/// What a level's alpha is scaled by so about `shown` of it shows, as of the full picture (a thin blade's would fade
/// out, a thick one's grow).
fn alpha_scale(level: &[Texel], shown: f32) -> f32 {
    let mut alphas: Vec<f32> = level.iter().map(|t| t[3]).collect();
    alphas.sort_by(|a, b| b.total_cmp(a));
    let k = ((shown * alphas.len() as f32).round() as usize).clamp(1, alphas.len()) - 1;
    // Texels alike show or hide together: whichever comes nearer.
    let v = alphas[k].max(0.02);
    let (over, with) =
        (alphas.partition_point(|&a| a > v * 1.03), alphas.partition_point(|&a| a >= v * 0.97).max(k + 1));
    let near = |n: usize| n.abs_diff(k + 1);
    let keep = over == 0 || near(with) <= near(over);
    (SHOWS * if keep { 1.04 } else { 0.98 } / v).clamp(0.25, 8.0)
}

/// A texel as RGBA8; a clear one takes the picture's mean colour, so nothing dark filters into an edge.
fn bytes(t: Texel, scale: f32, mean: [f32; 3]) -> [u8; 4] {
    let colour = if t[3] > 1e-3 { [t[0] / t[3], t[1] / t[3], t[2] / t[3]] } else { mean };
    let [r, g, b] = colour.map(|v| (v + 0.5) as u8);
    [r, g, b, ((t[3] * scale).min(1.0) * 255.0 + 0.5) as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library() {
        let keys: std::collections::HashSet<_> = PLANTS.iter().map(|p| p.key).collect();
        let names: std::collections::HashSet<_> = PLANTS.iter().map(|p| p.name).collect();
        assert_eq!((keys.len(), names.len()), (COUNT, COUNT));
        assert_eq!((PLANTS[0].pictures(), first_layer(1)), (0, 0));
        assert_eq!(LAYERS, PLANTS.iter().map(|p| p.pictures.len()).sum::<usize>());
        for p in &PLANTS[1..] {
            assert!(!p.pictures.is_empty() && p.thin() > 0.0 && p.thin() <= 1.0, "{}", p.key);
            assert!(p.pictures.iter().all(|r| r[0] < r[2] && r[1] < r[3] && r[2] <= 64 && r[3] <= 64), "{}", p.key);
            assert!(!p.name.is_empty() && p.help.ends_with("(not retail)."), "{}", p.key);
        }
    }

    #[test]
    fn shares_from_config() {
        let map = |l: &[(&str, u32)]| shares(&l.iter().map(|(k, v)| (k.to_string(), *v)).collect());
        assert_eq!(map(&[]), DEFAULT);
        let s = map(&[("blades", 0), ("riverne", 400), ("gone", 9)]);
        assert_eq!((s[0], s[6], s.iter().filter(|&&v| v != 0).count()), (0, 100, 1));
    }

    /// A picture is its part of the texture alone, and its mips keep showing as much of it.
    #[test]
    fn pictures() {
        // The left half: a thin green stem every 8 texels; the right half solid red.
        let rgba: Vec<u8> = (0..64 * 64)
            .flat_map(|i| match i % 64 {
                x if x >= 32 => [255, 0, 0, 255],
                x if x % 8 == 3 || x % 8 == 4 => [20, 200, 10, 255],
                _ => [0, 0, 0, 0],
            })
            .collect();
        let t = Texture::new("t".into(), 0, 64, 64, rgba);
        let p = picture(&t, [0, 0, 32, 64]).unwrap();
        assert_eq!(p.len(), MIPS as usize);
        let shown = |l: &[u8]| {
            let n = l.as_chunks::<4>().0.iter().filter(|p| p[3] > 96).count();
            n as f32 / (l.len() / 4) as f32
        };
        let first = shown(&p[0]);
        assert!((0.15..0.4).contains(&first), "{first}");
        for (k, l) in p.iter().enumerate() {
            assert_eq!(l.len(), ((SIDE >> k) * (SIDE >> k) * 4) as usize);
            assert!((0.7 * first..=1.35 * first).contains(&shown(l)), "level {k}: {} of {first}", shown(l));
            // Green through and through, the clear texels too.
            assert!(l.as_chunks::<4>().0.iter().all(|p| p[1] > 150 && p[0] < 40), "level {k}");
        }
        // Nothing there, or no such part.
        let clear = Texture::new("t".into(), 0, 8, 8, vec![0; 256]);
        assert!(picture(&clear, [0, 0, 64, 64]).is_err());
        assert!(picture(&t, [8, 8, 8, 8]).is_err());
        assert!(picture(&Texture::new("t".into(), 0, 8, 8, vec![]), [0, 0, 64, 64]).is_err());
    }

    /// Every plant reads from the installed game (skipped without it).
    #[test]
    fn real_plants() {
        let cfg = crate::config::Config::load();
        let Ok(index) = DatIndex::open(&cfg.ffxi_dir()) else { return };
        for (i, p) in PLANTS.iter().enumerate().skip(1) {
            let art = read(&index, i).unwrap_or_else(|e| panic!("{}: {e:#}", p.key));
            assert_eq!(art.len(), p.pictures.len());
            for a in &art {
                let shows = a[0].as_chunks::<4>().0.iter().filter(|p| p[3] > 96).count() as f32;
                let part = shows / (SIDE * SIDE) as f32;
                assert!((0.04..0.9).contains(&part), "{}: {part}", p.key);
            }
        }
        assert!(read(&index, COUNT).is_err());
    }
}
