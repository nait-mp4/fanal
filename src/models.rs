//! Géométrie d'objets : cubes texturés, conversion des maillages, icônes tracées en logiciel.
use crate::blocks::*;
use crate::mesh::{self, face_corners, MeshOut, DV};
use crate::render::EV;
use crate::textures;
use glam::{Mat3, Vec3};

pub const FLAT: u32 = 1000;
pub const LUM: u32 = 1001;

fn normal(i: usize) -> [f32; 3] {
    const S: f32 = 0.7071;
    [[1., 0., 0.], [-1., 0., 0.], [0., 1., 0.], [0., -1., 0.], [0., 0., 1.], [0., 0., -1.], [0., 1., 0.], [0., 1., 0.],
     [0., S, S], [-S, S, 0.], [0., S, -S], [S, S, 0.], [0., -S, S], [-S, -S, 0.], [0., -S, -S], [S, -S, 0.]][i & 15]
}
pub fn n8(n: [f32; 3]) -> [i8; 4] {
    [(n[0] * 127.0) as i8, (n[1] * 127.0) as i8, (n[2] * 127.0) as i8, 0]
}
fn tri(q: [EV; 4], out: &mut Vec<EV>) {
    out.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
}
/// Décode un maillage de section en sommets simples, décalés de `off`.
pub fn to_ev(m: &MeshOut, off: Vec3) -> Vec<EV> {
    let mut out = vec![];
    for q in m.quads.iter().chain(&m.cut).chain(&m.phase) {
        let x = q[0];
        let face = (x >> 15 & 7) as usize;
        let (w, h) = (((x >> 18 & 31) + 1) as f32, ((x >> 23 & 31) + 1) as f32);
        let o = Vec3::new((x & 31) as f32, (x >> 5 & 31) as f32, (x >> 10 & 31) as f32) + off;
        let size = match face / 2 {
            0 => Vec3::new(1.0, h, w),
            1 => Vec3::new(w, 1.0, h),
            _ => Vec3::new(w, h, 1.0),
        };
        let ao = |c: [u8; 3]| {
            // coin -> indice d'occlusion (boucle 00,10,11,01 sur les axes du plan)
            let (a, b) = match face / 2 { 0 => (c[2], c[1]), 1 => (c[0], c[2]), _ => (c[0], c[1]) };
            let k = match (a, b) { (0, 0) => 0, (1, 0) => 1, (1, 1) => 2, _ => 3 };
            0.52 + 0.16 * (q[1] >> (10 + k * 2) & 3) as f32
        };
        let v = face_corners(face).map(|c| {
            let p = o + Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) * size;
            let l = p - o;
            let uv = match face {
                0 => [-l.z, -l.y],
                1 => [l.z, -l.y],
                2 => [l.x, l.z],
                3 => [l.x, -l.z],
                4 => [l.x, -l.y],
                _ => [-l.x, -l.y],
            };
            let k = (ao(c) * 255.0) as u8;
            EV { p: p.into(), n: n8(normal(face)), uv, col: [k, k, k, 0], tex: q[1] & 1023 }
        });
        tri(v, &mut out);
    }
    let mut dv = |l: &[DV]| {
        for q in l.chunks_exact(4) {
            let v = [q[0], q[1], q[2], q[3]].map(|d| {
                let p = Vec3::new(d.p[0] as f32, d.p[1] as f32, d.p[2] as f32) / 512.0 - 4.0 + off;
                EV { p: p.into(), n: n8(normal(d.n as usize & 15)), uv: [d.uv[0] as f32 / 32.0, d.uv[1] as f32 / 32.0], col: [d.ao, d.ao, d.ao, 0], tex: d.tex as u32 }
            });
            tri(v, &mut out);
        }
    };
    dv(&m.detail);
    dv(&m.water);
    out
}
/// Modèle d'un bloc seul, centré sur l'origine.
pub fn block(s: State) -> Vec<EV> {
    let m = mesh::build_small(&|x, y, z| (if (x, y, z) == (1, 1, 1) { s } else { 0 }, 0xFFFF));
    to_ev(&m, Vec3::splat(-1.5))
}
/// Boîte unie colorée.
pub fn cuboid(a: Vec3, b: Vec3, col: [u8; 4], tex: u32, out: &mut Vec<EV>) {
    for f in 0..6 {
        let v = face_corners(f).map(|c| {
            let p = [if c[0] == 1 { b.x } else { a.x }, if c[1] == 1 { b.y } else { a.y }, if c[2] == 1 { b.z } else { a.z }];
            EV { p, n: n8(normal(f)), uv: [0.0; 2], col, tex }
        });
        tri(v, out);
    }
}
/// Plaque texturée épaisse (plantes, lingots...) : la texture 32x32 extrudée.
pub fn extrude(px: &dyn Fn(i32, i32) -> Option<[u8; 3]>, n: i32, lum: bool) -> Vec<EV> {
    let mut out = vec![];
    let s = 1.0 / n as f32;
    let t = s * 0.5;
    for y in 0..n {
        for x in 0..n {
            let Some(c) = px(x, y) else { continue };
            let a = Vec3::new(x as f32 * s - 0.5, 0.5 - (y + 1) as f32 * s, -t);
            let b = a + Vec3::new(s, s, 2.0 * t);
            for f in 0..6 {
                let nb = [(1, 0), (-1, 0), (0, -1), (0, 1), (9, 9), (9, 9)][f];
                if nb != (9, 9) && (0..n).contains(&(x + nb.0)) && (0..n).contains(&(y + nb.1)) && px(x + nb.0, y + nb.1).is_some() {
                    continue;
                }
                let v = face_corners(f).map(|k| {
                    let p = [if k[0] == 1 { b.x } else { a.x }, if k[1] == 1 { b.y } else { a.y }, if k[2] == 1 { b.z } else { a.z }];
                    EV { p, n: n8(normal(f)), uv: [0.0; 2], col: [c[0], c[1], c[2], if lum { 120 } else { 0 }], tex: FLAT }
                });
                tri(v, &mut out);
            }
        }
    }
    out
}

/// Trace un modèle en icône `n`x`n` RGBA (sur-échantillonnage 3x, z-buffer).
pub fn icon(v: &[EV], n: usize, rot: Mat3, scale: f32, off: Vec3) -> Vec<u8> {
    const SS: usize = 3;
    let w = n * SS;
    let mut col = vec![[0.0f32; 4]; w * w];
    let mut z = vec![f32::MIN; w * w];
    let sun = Vec3::new(0.35, 0.8, 0.55).normalize();
    for t in v.chunks_exact(3) {
        let p: Vec<Vec3> = t.iter().map(|e| (rot * (Vec3::from(e.p) + off)) * scale).collect();
        let s: Vec<(f32, f32)> = p.iter().map(|p| ((p.x + 0.5) * w as f32, (0.5 - p.y) * w as f32)).collect();
        let area = (s[1].0 - s[0].0) * (s[2].1 - s[0].1) - (s[2].0 - s[0].0) * (s[1].1 - s[0].1);
        if area.abs() < 1e-6 {
            continue;
        }
        let nn = rot * Vec3::new(t[0].n[0] as f32, t[0].n[1] as f32, t[0].n[2] as f32) / 127.0;
        let lum = 0.55 + 0.45 * nn.dot(sun).max(0.0) + 0.12 * nn.y;
        let x0 = s.iter().fold(f32::MAX, |a, b| a.min(b.0)).floor().max(0.0) as usize;
        let x1 = (s.iter().fold(0.0f32, |a, b| a.max(b.0)).ceil().max(0.0) as usize).min(w);
        let y0 = s.iter().fold(f32::MAX, |a, b| a.min(b.1)).floor().max(0.0) as usize;
        let y1 = (s.iter().fold(0.0f32, |a, b| a.max(b.1)).ceil().max(0.0) as usize).min(w);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let e = |a: (f32, f32), b: (f32, f32)| ((b.0 - a.0) * (py - a.1) - (px - a.0) * (b.1 - a.1)) / area;
                let (k2, k0, k1) = (e(s[0], s[1]), e(s[1], s[2]), e(s[2], s[0]));
                if k0 < 0.0 || k1 < 0.0 || k2 < 0.0 {
                    continue;
                }
                let d = p[0].z * k0 + p[1].z * k1 + p[2].z * k2;
                let i = y * w + x;
                if d <= z[i] {
                    continue;
                }
                let tex = t[0].tex;
                let vc: [f32; 3] = std::array::from_fn(|j| (t[0].col[j] as f32 * k0 + t[1].col[j] as f32 * k1 + t[2].col[j] as f32 * k2) / 255.0);
                let mut c = if tex < FLAT {
                    let u = t[0].uv[0] * k0 + t[1].uv[0] * k1 + t[2].uv[0] * k2;
                    let vv = t[0].uv[1] * k0 + t[1].uv[1] * k1 + t[2].uv[1] * k2;
                    let mut q = textures::texel(tex as u16, (u * 32.0).floor() as i32, (vv * 32.0).floor() as i32);
                    if tex == tx::HERBE_H as u32 || tex == tx::HERBE_C as u32 || tex == tx::HERBES as u32 || tex == tx::FOUGERE as u32 {
                        if q[3] > 0.5 {
                            q = [q[0] * 0.62, q[1] * 0.74, q[2] * 0.38, 1.0];
                        } else if tex < tx::HERBES as u32 {
                            q[3] = 1.0;
                        }
                    }
                    if q[3] < 0.1 {
                        continue;
                    }
                    [q[0] * vc[0], q[1] * vc[1], q[2] * vc[2], if q[3] < 0.9 { 0.55 } else { 1.0 }]
                } else {
                    [vc[0], vc[1], vc[2], 1.0]
                };
                let l = if tex == LUM { 1.1 } else { lum };
                for k in c.iter_mut().take(3) {
                    *k = (*k * l).min(1.0);
                }
                z[i] = d;
                col[i] = c;
            }
        }
    }
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let mut a = [0.0f32; 4];
            for j in 0..SS {
                for i in 0..SS {
                    let c = col[(y * SS + j) * w + x * SS + i];
                    for k in 0..3 {
                        a[k] += c[k] * c[3];
                    }
                    a[3] += c[3];
                }
            }
            let o = (y * n + x) * 4;
            for k in 0..3 {
                out[o + k] = if a[3] > 0.0 { (a[k] / a[3] * 255.0) as u8 } else { 0 };
            }
            out[o + 3] = (a[3] / (SS * SS) as f32 * 255.0) as u8;
        }
    }
    out
}
pub fn iso() -> Mat3 {
    Mat3::from_rotation_x(0.52) * Mat3::from_rotation_y(-0.785)
}
