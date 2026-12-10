//! `grass-map`: a zone's grass placement (grass.rs) from above, one PNG each, for looking over where it grows. The
//! floors are tinted by the collision's surface type; a tuft brightens its pixel green.

use crate::dat::zone;
use crate::grass::{Colours, Field, SQUARE, colours_of};
use anyhow::{Context, Result};
use std::path::Path;

/// World units a pixel.
const STEP: f32 = 1.0;
/// The floors' tints by surface type: object, path, grass, sand, snow, stone, metal, wood, shallow water, deep water.
const TINTS: [[u8; 3]; 10] = [
    [60, 60, 60],
    [110, 90, 50],
    [45, 60, 40],
    [130, 120, 80],
    [150, 150, 160],
    [85, 85, 95],
    [110, 80, 110],
    [100, 65, 40],
    [40, 80, 110],
    [25, 45, 110],
];

pub fn run(zones: &[u32], density: f32, dry: bool, out_dir: &Path) -> Result<()> {
    let cfg = crate::config::Config::load();
    let index = crate::dat::DatIndex::open(&cfg.ffxi_dir())?;
    let keys = zone::Keys::from_ffximain(&std::fs::read(crate::dat::ffximain(&cfg.ffxi_dir()))?)?;
    std::fs::create_dir_all(out_dir)?;
    let mut failed = Vec::new();
    for &id in zones {
        let scene = match index.read(zone::file_id(id)).and_then(|f| zone::load_scene(&keys, &f)) {
            Ok(s) => s,
            Err(e) => {
                println!("zone {id}: {e:#}");
                failed.push(id);
                continue;
            }
        };
        let start = std::time::Instant::now();
        let field = Field::build(&scene, if dry { Colours::Dry } else { colours_of(id) });
        let built = start.elapsed();
        let (pictures, tris) = field.size();
        let start = std::time::Instant::now();
        let squares: Vec<_> = field.squares().map(|(x, z)| field.square(x, z)).collect();
        let placed = start.elapsed();
        let tufts: usize = squares.iter().map(Vec::len).sum();
        let shown = squares.iter().flatten().filter(|t| t.rank < density).count();
        let most = squares.iter().map(Vec::len).max().unwrap_or(0);
        println!(
            "zone {id}: {pictures} grass textures, {tris} triangles ({built:.1?}); {} squares, {tufts} tufts \
             ({placed:.1?}), {shown} at {density}, fullest square {most}, area with grass about {:.0}",
            squares.iter().filter(|s| !s.is_empty()).count(),
            tufts as f32 * (SQUARE / crate::grass::CELLS as f32).powi(2)
        );
        // A few places to stand, for shots.
        let mut by_size: Vec<&Vec<_>> = squares.iter().filter(|s| !s.is_empty()).collect();
        by_size.sort_by_key(|s| (s.len() / 64, s[0].pos.x as i32, s[0].pos.z as i32));
        for s in [3, 5, 7].iter().filter_map(|k| by_size.get(by_size.len() * k / 8)) {
            println!("  {} tufts about {:.0}", s.len(), s[0].pos);
        }
        let soil = scene.collision.as_ref().map_or(0.0, |c| {
            let on = |i: &usize| c.kinds[*i] == 2 && c.normals[*i].y < -0.77;
            (0..c.tris.len())
                .filter(on)
                .map(|i| (c.tris[i][1] - c.tris[i][0]).cross(c.tris[i][2] - c.tris[i][0]).length() / 2.0)
                .sum::<f32>()
        });
        println!("  collision's grass floors {soil:.0}");
        let points = || squares.iter().flatten().map(|t| t.pos);
        let floors = scene.collision.as_ref();
        let corners = || floors.iter().flat_map(|c| c.tris.iter().flatten().copied());
        let Some(lo) = corners().chain(points()).reduce(|a, b| a.min(b)) else {
            println!("zone {id}: nothing to draw");
            failed.push(id);
            continue;
        };
        let hi = corners().chain(points()).reduce(|a, b| a.max(b)).unwrap_or(lo);
        let (w, h) = (((hi.x - lo.x) / STEP) as usize + 1, ((hi.z - lo.z) / STEP) as usize + 1);
        if w * h > 64 << 20 {
            println!("zone {id}: {w} x {h} is too large to draw");
            failed.push(id);
            continue;
        }
        // North up (z grows north).
        let at = |x: f32, z: f32| -> usize {
            let (px, pz) = (((x - lo.x) / STEP) as usize, ((hi.z - z) / STEP) as usize);
            pz.min(h - 1) * w + px.min(w - 1)
        };
        let mut px = vec![[12u8; 3]; w * h];
        // The highest floor's tint (y points down).
        let mut top = vec![f32::MAX; w * h];
        for (i, t) in floors.iter().flat_map(|c| c.tris.iter().enumerate()) {
            let Some(c) = floors.filter(|c| c.normals[i].y < -0.2) else { continue };
            let tint = TINTS[c.kinds[i].min(9) as usize];
            let (a, b) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            let steps = |lo: f32, hi: f32| ((hi - lo) / STEP) as usize + 1;
            for k in 0..=steps(a.z, b.z) {
                for j in 0..=steps(a.x, b.x) {
                    let (x, z) = (a.x + j as f32 * STEP, a.z + k as f32 * STEP);
                    let Some(k) = crate::grass::inside(t, x, z) else { continue };
                    let (y, p) = (t[0].y * k[0] + t[1].y * k[1] + t[2].y * k[2], at(x, z));
                    if y < top[p] {
                        (top[p], px[p]) = (y, tint);
                    }
                }
            }
        }
        for t in squares.iter().flatten().filter(|t| t.rank < density) {
            let p = &mut px[at(t.pos.x, t.pos.z)];
            p[1] = p[1].saturating_add((20.0 * t.size) as u8 + 5);
        }
        let out = out_dir.join(format!("grass-{id}.png"));
        let file = std::fs::File::create(&out).with_context(|| out.display().to_string())?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()?.write_image_data(px.as_flattened())?;
    }
    anyhow::ensure!(failed.is_empty(), "no map written for zones {failed:?}");
    Ok(())
}
