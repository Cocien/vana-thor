//! The same north-up player marker for Navigator and the Mini Map.
use egui::{Color32, Mesh, Pos2, Vec2};

pub(crate) const REACH: f32 = 6.5;

/// Radius is the blue centre, in screen units. Heading is clockwise from east.
/// Keep the dot, rim and accuracy circle independent of the map zoom.
pub fn player_marker(centre: Pos2, radius: f32, heading: Option<f32>) -> Mesh {
    let mut mesh = Mesh::default();
    let circle: [_; 32] = std::array::from_fn(|i| Vec2::angled(i as f32 * std::f32::consts::TAU / 32.));
    let disc = |mesh: &mut Mesh, r: f32, colour: Color32| {
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(centre, colour);
        for v in circle {
            mesh.colored_vertex(centre + v * (r - 0.5), colour);
            mesh.colored_vertex(centre + v * (r + 0.5), Color32::TRANSPARENT);
        }
        for i in 0..32 {
            let a = base + 1 + 2 * i;
            let b = base + 1 + 2 * ((i + 1) % 32);
            mesh.add_triangle(base, a, b);
            mesh.add_triangle(a, a + 1, b);
            mesh.add_triangle(b, a + 1, b + 1);
        }
    };
    disc(&mut mesh, radius * (23. / 9.), Color32::from_rgba_unmultiplied(48, 152, 255, 78));
    if let Some(angle) = heading.filter(|a| a.is_finite()) {
        // Feather both sides and the far arc. The foot disappears under the white rim.
        let base = mesh.vertices.len() as u32;
        let stops = [(1., 164.), (2.5, 132.), (4.5, 60.), (REACH, 0.)];
        let stride = stops.len() as u32;
        for i in 0..=16 {
            let t = (i as f32 - 8.) / 8.;
            let direction = Vec2::angled(angle + t * 36_f32.to_radians());
            let weight = 1. - t.powi(4);
            for (j, (distance, alpha)) in stops.into_iter().enumerate() {
                let colour = Color32::from_rgba_unmultiplied(20, 92, 255, (weight * alpha) as u8);
                mesh.colored_vertex(centre + direction * (distance * radius), colour);
                if i > 0 && j > 0 {
                    let k = base + i * stride + j as u32;
                    mesh.add_triangle(k - stride - 1, k - stride, k);
                    mesh.add_triangle(k - stride - 1, k, k - 1);
                }
            }
        }
    }
    disc(&mut mesh, radius * (12. / 9.), Color32::from_rgb(233, 242, 255));
    disc(&mut mesh, radius, Color32::from_rgb(55, 146, 255));
    mesh
}
