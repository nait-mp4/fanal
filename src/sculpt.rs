//! Créatures sculptées au démarrage : chaque membre est une forme mathématique échantillonnée en voxels de 1/16 de bloc.
use crate::mesh::face_corners;
use crate::models::{n8, FLAT, LUM};
use crate::noise::{hash3, n3, unit};
use crate::render::EV;
use glam::{vec3, IVec3, Vec3};

/// Teinte d'un voxel : couleur, émission, lumineux pur.
#[derive(Clone, Copy, PartialEq)]
pub struct Px(pub u32, pub u8, pub bool);
type Part = Vec<EV>;
type F<'a> = &'a dyn Fn(Vec3, f32) -> Option<Px>;

fn px(c: u32) -> Option<Px> {
    Some(Px(c, 0, false))
}
fn lum(c: u32, e: u8) -> Option<Px> {
    Some(Px(c, e, true))
}
fn mixc(a: u32, b: u32, k: f32) -> u32 {
    let k = k.clamp(0.0, 1.0);
    [16, 8, 0].iter().fold(0, |o, s| {
        let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32);
        o | ((x + (y - x) * k) as u32) << s
    })
}
fn ell(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    (((p - c) / r).length() - 1.0) * r.min_element()
}
/// Bâton effilé de a à b.
fn cap(p: Vec3, a: Vec3, b: Vec3, r0: f32, r1: f32) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    (p - a - ab * t).length() - (r0 + (r1 - r0) * t)
}
fn at(p: Vec3, x: i32, y: i32, z: i32) -> bool {
    p.floor().as_ivec3() == IVec3::new(x, y, z)
}
/// `f(p, h)` : p = centre du voxel, h = hasard propre au voxel.
fn sculpt(lo: [i32; 3], hi: [i32; 3], scale: f32, seed: u32, f: F) -> Part {
    let n = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    let idx = |x: i32, y: i32, z: i32| ((y * n[2] + z) * n[0] + x) as usize;
    let mut g = vec![None; (n[0] * n[1] * n[2]) as usize];
    for y in 0..n[1] {
        for z in 0..n[2] {
            for x in 0..n[0] {
                let p = vec3((x + lo[0]) as f32 + 0.5, (y + lo[1]) as f32 + 0.5, (z + lo[2]) as f32 + 0.5);
                g[idx(x, y, z)] = f(p, unit(hash3(seed, x + lo[0], y + lo[1], z + lo[2])));
            }
        }
    }
    let get = |q: IVec3| -> Option<Px> {
        if q.x < 0 || q.y < 0 || q.z < 0 || q.x >= n[0] || q.y >= n[1] || q.z >= n[2] { None } else { g[idx(q.x, q.y, q.z)] }
    };
    let dirs = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];
    let mut out = vec![];
    for y in 0..n[1] {
        for z in 0..n[2] {
            for x in 0..n[0] {
                let q = IVec3::new(x, y, z);
                let Some(c) = get(q) else { continue };
                let v = 0.90 + 0.17 * unit(hash3(seed ^ 77, x, y, z));
                for (fi, d) in dirs.iter().enumerate() {
                    if get(q + *d).is_some() {
                        continue;
                    }
                    let ax = fi / 2;
                    let (u, w) = ((ax + 1) % 3, (ax + 2) % 3);
                    let quad = face_corners(fi).map(|k| {
                        let mut s1 = IVec3::ZERO;
                        let mut s2 = IVec3::ZERO;
                        s1[u] = if k[u] == 1 { 1 } else { -1 };
                        s2[w] = if k[w] == 1 { 1 } else { -1 };
                        let o = q + *d;
                        let (a, b, e) = (get(o + s1).is_some(), get(o + s2).is_some(), get(o + s1 + s2).is_some());
                        let ao = if a && b { 3 } else { a as u8 + b as u8 + e as u8 };
                        let k2 = v * (1.0 - 0.15 * ao as f32) * if c.2 { 1.0 / v } else { 1.0 };
                        let ch = |s: u32| ((c.0 >> s & 255) as f32 * k2).min(255.0) as u8;
                        let p = vec3((x + lo[0] + k[0] as i32) as f32, (y + lo[1] + k[1] as i32) as f32, (z + lo[2] + k[2] as i32) as f32) * scale / 16.0;
                        let nn = [d.x as f32, d.y as f32, d.z as f32];
                        EV { p: p.into(), n: n8(nn), uv: [0.0; 2], col: [ch(16), ch(8), ch(0), c.1], tex: if c.2 { LUM } else { FLAT } }
                    });
                    out.extend([quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]]);
                }
            }
        }
    }
    out
}

/// Tous les modèles, dans l'ordre de `mobs::Kind` (les variantes suivent leur espèce).
pub fn all() -> Vec<Vec<Part>> {
    vec![moutelle(0x7f9c48, 0xb4c86c, 0xf2c4dc), echassier(), lampyre(), argentine(), raie(), rodeur(), souffleur(), carapier(), moutelle(0xb8622e, 0xe0984c, 0xffe9a8), moutelle(0x7a6bb0, 0xb7a6de, 0xeaf6ff), phare(), gardien(0x2b3a66, 0x3f5488, 0xc4472f, 0xe0653c), leviathan(),
        gardien(0xa8854a, 0xd6b878, 0x9c3a34, 0xc85a44), gardien(0x5a2f28, 0x8a4c38, 0x2c2f3c, 0x454a5c), gardien(0x1f5a58, 0x38867c, 0xe0a840, 0xf4cc78), gardien(0x4a3464, 0x70528e, 0xd8cfb8, 0xf4ecd8), meduse(), barque(), gobe()]
}

pub const PHARE: usize = 10;
pub const GARDIEN: usize = 11;
pub const LEVIATHAN: usize = 12;
/// Quatre métiers, même coupe que le joueur.
pub const HABITANT: usize = 13;
pub const MEDUSE: usize = 17;
pub const BARQUE: usize = 18;
pub const GOBE: usize = 19;
/// Le joueur vu du dehors : veilleur encapuchonné. Parties : buste, tête, bras, jambe, fanal.
fn gardien(ca: u32, cb: u32, sa: u32, sb: u32) -> Vec<Part> {
    let coat = |h: f32| mixc(ca, cb, h);
    let body = sculpt([-6, 9, -5], [6, 24, 6], 1.0, 211, &|p, h| {
        let k = (24.0 - p.y) / 15.0;
        let (rx, rz) = (3.7 + 1.7 * k, 2.3 + 1.5 * k);
        let d = (p.x / rx).powi(2) + ((p.z - 0.3) / rz).powi(2);
        if d > 1.0 { return None; }
        if p.y > 14.0 && p.y < 15.6 { return if p.x.abs() < 1.2 && p.z < 0.0 { px(0xe8b04c) } else { px(0x5f3a22) }; }
        if p.y < 10.4 { return px(mixc(0xb98a3e, 0xd9ab58, h)); }
        if p.z < -0.6 && p.x.abs() < 0.8 { return px(0xb98a3e); }
        px(coat(h))
    });
    let head = sculpt([-5, 0, -5], [5, 11, 6], 1.0, 212, &|p, h| {
        let hood = ell(p, vec3(0.0, 4.2, 0.3), vec3(4.4, 4.9, 4.5)).min(cap(p, vec3(0.0, 7.0, 1.0), vec3(0.0, 8.6, 4.4), 2.2, 0.7));
        if hood > 0.0 { return None; }
        if p.z < -2.0 && p.x.abs() < 3.0 && p.y > 1.4 && p.y < 7.2 {
            if p.z < -3.2 { return None; }
            if at(p, -2, 4, -3) || at(p, 1, 4, -3) { return lum(0xffc25a, 220); }
            return px(mixc(0x7a4c33, 0x8f5d40, h));
        }
        if p.y < 1.6 { return px(mixc(sa, sb, h)); }
        px(coat(h * 0.7 + 0.3))
    });
    let arm = sculpt([-2, -10, -2], [2, 1, 2], 1.0, 213, &|p, h| if p.y < -8.0 { px(0x8f5d40) } else if p.y < -6.8 { px(0xb98a3e) } else { px(coat(h)) });
    let leg = sculpt([-2, -10, -2], [2, 0, 2], 1.0, 214, &|p, h| if p.y < -6.0 { px(mixc(0x4a2f20, 0x5f3e2a, h)) } else { px(mixc(0x6a5a4a, 0x7a6a58, h)) });
    let lamp = sculpt([-2, -8, -2], [2, 0, 2], 1.0, 215, &|p, _| {
        if p.y > -2.0 { return (p.x.abs() < 1.0 && p.z.abs() < 1.0).then(|| Px(0xb98a3e, 0, false)); }
        if p.y > -3.0 || p.y < -7.0 || p.x.abs() > 1.0 && p.z.abs() > 1.0 { px(0xc99a48) } else { lum(0xffd27a, 255) }
    });
    // l'avant-bras droit vu de l'intérieur, au demi-voxel : poing à l'origine, manche vers l'arrière
    let fore = sculpt([-6, -6, -6], [6, 6, 30], 0.5, 216, &|p, h| {
        let skin = |k: f32| px(mixc(0x8f5d40, 0xb27a56, k * 0.7 + h * 0.3));
        if p.z < 3.0 {
            // pouce rabattu sur l'index
            if cap(p, vec3(-3.4, 1.6, 2.0), vec3(-2.2, 3.4, -3.2), 1.35, 1.0) < 0.0 { return skin(0.9); }
            let r = ((p.x.abs() - 2.4).max(0.0).powi(2) + (p.y.abs() - 2.0).max(0.0).powi(2) + ((p.z + 1.0).abs() - 3.0).max(0.0).powi(2)).sqrt();
            if r > 1.25 { return None; }
            // sillons entre les doigts
            if p.z < -2.6 && (p.x + 6.0).rem_euclid(2.0) < 0.9 && h > 0.15 { return skin(0.0); }
            return skin(0.55 + 0.1 * p.y);
        }
        let q = vec3(p.x, p.y, 0.0).length();
        if p.z < 6.0 { return if q < 4.3 { px(if p.z < 5.0 { mixc(0xd9ab58, 0xf0c878, h) } else { 0x9a6f2c }) } else { None }; }
        let k = (p.z - 6.0) / 24.0;
        if q > 4.0 + 1.6 * k + 0.35 * (p.z * 0.9 + p.x * 0.5).sin() { return None; }
        px(coat(h * 0.6 + 0.2 + 0.25 * (p.z * 0.9 + p.x * 0.5).sin()))
    });
    vec![body, head, arm, leg, lamp, fore]
}
/// Léviathan, à trois seizièmes le voxel. Parties : crâne, mâchoire, anneau, anneau-lanterne, anneau brisé, nageoire, queue, dard.
fn leviathan() -> Vec<Part> {
    const S: f32 = 3.0;
    let bone = |p: Vec3, h: f32| px(mixc(0xe2d8c0, 0x9c8f7c, h * 0.6 + n3(67, p.x * 0.3, p.y * 0.3, p.z * 0.2) * 0.5 + 0.2));
    let skull = sculpt([-14, -5, -20], [14, 20, 12], S, 301, &|p, h| {
        let q = vec3(p.x.abs(), p.y, p.z);
        // orbites creuses, prunelles d'ambre
        let eye = (q - vec3(4.9, 3.2, -6.0)).length();
        if eye < 1.7 { return lum(0xffa640, 235); }
        // bois de corail mort
        for (a, b, r0, r1) in [(vec3(3.5, 6.0, 1.0), vec3(8.0, 13.0, 6.0), 1.5, 1.1), (vec3(8.0, 13.0, 6.0), vec3(9.5, 19.0, 4.0), 1.1, 0.6), (vec3(8.0, 13.0, 6.0), vec3(13.0, 16.0, 9.5), 1.0, 0.6), (vec3(5.8, 9.6, 3.6), vec3(11.0, 9.5, 8.0), 1.0, 0.6)] {
            if cap(q, a, b, r0, r1) < 0.0 { return px(mixc(0xb8a884, 0xf0e4c4, (p.y - 6.0) / 13.0 + h * 0.2)); }
        }
        // crocs
        for k in 0..4 {
            let z = -17.0 + 3.6 * k as f32;
            let x = 2.4 + 0.75 * k as f32;
            if cap(q, vec3(x, 0.5, z), vec3(x + 0.2, -4.6 + 0.6 * k as f32, z + 0.8), 1.0, 0.5) < 0.0 { return px(mixc(0xf6eeda, 0xcfc3ac, h)); }
        }
        let snout = ell(p, vec3(0.0, 1.8, -9.0), vec3(5.6, 3.9, 10.4));
        let crown = ell(p, vec3(0.0, 2.6, 1.0), vec3(8.0, 6.6, 9.5));
        let neck = ell(p, vec3(0.0, 0.5, 6.0), vec3(7.2, 6.0, 7.0));
        if p.y < -0.6 && p.z < 2.0 { return None; }
        if snout.min(crown) < 0.0 && p.z < 4.0 + (p.x * 0.9).sin() * 1.6 && p.y > -0.6 {
            if eye < 2.9 { return px(INK); }
            if q.x > 0.7 && q.x < 2.0 && p.z < -16.0 && p.y > 2.0 { return px(INK); }
            // larmes d'encre
            if q.x > 4.2 && q.x < 6.4 && p.y < 2.4 && p.z < -4.6 && p.z > -7.6 && h > 0.2 { return px(INK); }
            return bone(p, h);
        }
        if neck.min(crown) < 0.0 { ink(p, h) } else { None }
    });
    // pivot à l'arrière
    let jaw = sculpt([-8, -5, -22], [8, 4, 3], S, 302, &|p, h| {
        let q = vec3(p.x.abs(), p.y, p.z);
        for k in 0..4 {
            let z = -19.5 + 3.9 * k as f32;
            let x = 2.0 + 0.85 * k as f32;
            if cap(q, vec3(x, -0.6, z), vec3(x, 2.9 - 0.3 * k as f32, z), 0.9, 0.5) < 0.0 { return px(mixc(0xf6eeda, 0xcfc3ac, h)); }
        }
        let w = 3.0 + (p.z + 21.0) * 0.21;
        if p.y > 0.2 || p.y < -3.4 || q.x > w || p.z < -21.0 { return None; }
        if p.y < -2.0 && q.x > w - 1.6 { return None; }
        if q.x < w - 1.8 && p.y > -0.9 { return Some(Px(mixc(0x7a2f8f, 0xb04ad0, h), 60, false)); }
        bone(p, h)
    });
    let ring = |seed: u32, core: u8| sculpt([-10, -10, -7], [10, 16, 7], S, seed, &move |p, h| {
        let r = (p.x * p.x + p.y * p.y).sqrt();
        let a = p.x.atan2(p.y);
        // épine dorsale en voile déchirée
        let fin = p.x.abs() < 0.9 && p.y > 4.0 && p.y < 9.0 + 5.0 * (1.0 - (p.z / 7.0).powi(2)) + (p.z * 1.9).sin() * 1.2;
        if core == 0 {
            let rr = 6.0 + 0.9 * (1.0 - (p.z / 7.0).powi(2)) + if (p.z as i32).rem_euclid(5) == 0 { 0.7 } else { 0.0 };
            if r < rr {
                if p.y < -3.6 { return px(mixc(0x57408a, 0x8a72c0, h * 0.6 + ((p.z as i32).rem_euclid(3) == 0) as u8 as f32 * 0.4)); }
                return ink(p, h);
            }
        } else {
            // cage de côtes autour de la lumière avalée
            let bars = ((a * 3.0).cos().abs() > 0.80 || p.z.abs() > 5.4) && r > 6.2 && r < 8.2;
            if bars { return if p.z.abs() > 5.4 { ink(p, h) } else { bone(p, h) }; }
            if p.z.abs() > 5.0 && r < 6.6 { return ink(p, h); }
            let c = p.length();
            if core == 1 && c < 5.4 { return lum(mixc(0xffc04a, 0xfff2b8, (5.4 - c) * 0.35 + h * 0.3), 255); }
            if core == 2 && c < 2.4 { return px(mixc(0x3a2d42, 0x5a4a52, h)); }
        }
        if fin { return Some(Px(mixc(0x6a4ae0, 0x3a2d8a, (p.y - 5.0) * 0.12 + h * 0.3), 46, false)); }
        None
    });
    let (body, lamp, dead) = (ring(303, 0), ring(304, 1), ring(305, 2));
    let fin = sculpt([0, -1, -6], [17, 1, 9], S, 306, &|p, h| {
        let e = 1.0 - p.x / 17.0;
        let z0 = -5.0 + p.x * 0.35;
        let rib = (p.z - z0 - p.x * 0.32).abs() < 0.8 || (p.z - z0).abs() < 0.9 || (p.z - z0 - p.x * 0.12 - 5.0).abs() < 0.7 && p.x < 13.0;
        (p.y < 0.0 && p.z > z0 && p.z < z0 + 9.0 * e.sqrt() + 1.5 + (p.x * 1.3).sin()).then(|| if rib { Px(mixc(0xcfc3ac, 0x9c8f7c, h), 0, false) } else { Px(mixc(0x6a4ae0, 0x2f2368, p.x * 0.05 + h * 0.2), 56, false) })
    });
    let tail = sculpt([-10, -4, -6], [10, 6, 26], S, 307, &|p, h| {
        if cap(p, vec3(0.0, 0.0, -5.0), vec3(0.0, 0.0, 14.0), 5.6, 1.6) < 0.0 { return ink(p, h); }
        let k = p.z - 8.0;
        (p.y.abs() < 1.0 && k > 0.0 && p.x.abs() < k * 0.62 && p.x.abs() > (k - 11.0) * 1.5).then(|| Px(mixc(0x6a4ae0, 0x3a2d8a, k * 0.05 + h * 0.3), 60, false))
    });
    let dart = sculpt([-1, -1, -6], [1, 1, 6], 0.9, 308, &|p, _| if p.z < -2.0 { lum(0xfff0b0, 255) } else { px(0xb58752) });
    vec![skull, jaw, body, lamp, dead, fin, tail, dart]
}
/// Silhouette lointaine d'un phare, un voxel par bloc.
fn phare() -> Vec<Part> {
    let v = sculpt([-8, -10, -8], [8, 40, 8], 16.0, 91, &|p, h| {
        let d = (p.x * p.x + p.z * p.z).sqrt();
        let y = p.y.floor() as i32;
        let r = if y < 1 { 8.0 } else if y < 26 { 5.6 } else if y == 26 { 7.4 } else if y < 32 { if p.x.abs() > 3.0 && p.x.abs() < 4.5 && p.z.abs() > 3.0 && p.z.abs() < 4.5 || d < 1.0 && y == 27 { 9.0 } else { 0.0 } } else { [6.6, 5.6, 4.2, 2.6, 0.9, 0.5, 0.5, 0.0][(y - 32) as usize & 7] };
        (d <= r).then(|| Px(if y >= 32 || y == 26 || y > 0 && y % 9 == 0 { mixc(0x3f8f7c, 0x6fb79c, h) } else { mixc(0x5a5a70, 0x77778e, h) }, 0, false))
    });
    vec![v]
}

/// Ruminant couvert de mousse et de fleurs. Parties : corps, tête, oreilles, pattes ×1, queue.
fn moutelle(dark: u32, light: u32, flower: u32) -> Vec<Part> {
    let body = sculpt([-10, 3, -12], [10, 20, 13], 1.0, 11, &|p, h| {
        let lump = (n3(5, p.x * 0.33, p.y * 0.33, p.z * 0.33)) * 1.7;
        let d = ell(p, vec3(0.0, 10.5, 0.0), vec3(7.4, 6.3, 9.8)) - lump;
        if d > 0.0 {
            return None;
        }
        if p.y < 6.0 {
            return px(mixc(0xc9b48a, 0xa08b62, h));
        }
        if p.y > 13.0 && h > 0.965 && d > -1.2 {
            return Some(Px(flower, 60, false));
        }
        if p.y > 13.5 && h < 0.03 {
            return px(0xffd76a);
        }
        let k = (p.y - 6.0) / 11.0 + (h - 0.5) * 0.35 + lump * 0.12;
        px(mixc(dark, light, k))
    });
    let head = sculpt([-6, -6, -13], [6, 8, 3], 1.0, 12, &|p, h| {
        // yeux
        for s in [-1.0f32, 1.0] {
            if at(vec3(p.x * s, p.y, p.z), 3, 1, -6) || at(vec3(p.x * s, p.y, p.z), 3, 2, -6) || at(vec3(p.x * s, p.y, p.z), 3, 1, -7) || at(vec3(p.x * s, p.y, p.z), 3, 2, -7) {
                return px(if p.y > 2.0 && p.z < -6.0 { 0xffffff } else { 0x1c1626 });
            }
        }
        if at(p, -1, -1, -11) || at(p, 0, -1, -11) || at(p, -1, 0, -11) || at(p, 0, 0, -11) {
            return px(0x6a4048);
        }
        let skull = ell(p, vec3(0.0, 0.8, -4.0), vec3(4.2, 4.2, 4.8));
        let muzzle = ell(p, vec3(0.0, -1.0, -8.0), vec3(2.7, 2.3, 3.0));
        let horn = [-1.0f32, 1.0].iter().map(|s| cap(p, vec3(2.2 * s, 4.0, -4.0), vec3(3.6 * s, 7.4, -3.0), 0.9, 0.5)).fold(9.0, f32::min);
        let wool = ell(p, vec3(0.0, 3.0, -2.2), vec3(4.4, 3.2, 3.8)) - n3(8, p.x * 0.5, p.y * 0.5, p.z * 0.5) * 1.0;
        if horn < 0.0 {
            return px(mixc(0xc98f3a, 0xffe0a0, (p.y - 4.0) / 3.0));
        }
        if wool < 0.0 {
            return if h > 0.95 { px(flower) } else { px(mixc(dark, light, 0.45 + h * 0.5)) };
        }
        if muzzle < 0.0 {
            return px(mixc(0xf0dcb4, 0xd8bd8c, h));
        }
        (skull < 0.0).then(|| Px(mixc(0xe2c897, 0xc9aa74, h), 0, false))
    });
    let ear = sculpt([-2, -9, -3], [3, 2, 3], 1.0, 13, &|p, h| (ell(p, vec3(0.4, -3.6, 0.0), vec3(1.4, 4.6, 2.4)) < 0.0).then(|| Px(mixc(0xc9aa74, 0xa98650, h + (-p.y - 3.0) * 0.1), 0, false)));
    let leg = sculpt([-2, -6, -2], [2, 1, 2], 1.0, 14, &|p, h| (cap(p, vec3(0.0, 0.0, 0.0), vec3(0.0, -6.0, 0.0), 1.9, 1.7) < 0.0).then(|| Px(if p.y < -4.0 { 0x4a3a34 } else { mixc(0xa98650, 0x8b6c42, h) }, 0, false)));
    let tail = sculpt([-3, -3, -1], [3, 3, 5], 1.0, 15, &|p, h| (ell(p, vec3(0.0, 0.0, 2.0), vec3(2.2, 2.2, 2.6)) < 0.0).then(|| Px(mixc(dark, light, 0.5 + h * 0.5), 0, false)));
    vec![body, head, ear, leg, tail]
}

/// Grand marcheur des rivages. Parties : corps, cou bas, cou haut + tête, aile, cuisse, patte.
fn echassier() -> Vec<Part> {
    let (top, mid, low) = (0x2f7f86, 0x6fc0b4, 0xf4ead2);
    let feath = |p: Vec3, h: f32| {
        let row = ((p.z * 0.5 + p.y * 0.35).floor() as i32 & 1) as f32;
        mixc(mixc(low, mid, (p.y + 2.0) * 0.28 + row * 0.22), top, (p.y - 1.0) * 0.3 + (h - 0.5) * 0.3)
    };
    let body = sculpt([-7, -7, -10], [7, 8, 16], 1.0, 21, &|p, h| {
        let b = ell(p, vec3(0.0, 0.0, 0.0), vec3(4.8, 4.8, 8.6));
        let t = cap(p, vec3(0.0, 1.0, 6.0), vec3(0.0, 2.4 + (p.x.abs() * 0.5), 15.0), 3.2, 1.3).max(p.y.abs() - 3.6);
        (b.min(t) < 0.0).then(|| Px(if p.z > 12.0 { 0xe88a4a } else { feath(p, h) }, 0, false))
    });
    let neck = sculpt([-3, -2, -4], [3, 12, 4], 1.0, 22, &|p, h| (cap(p, vec3(0.0, -1.0, 0.0), vec3(0.0, 10.5, 0.0), 2.5, 1.5) < 0.0).then(|| Px(mixc(feath(p - Vec3::Y * 2.0, h), low, p.y * 0.09), 0, false)));
    let head = sculpt([-4, -2, -16], [4, 17, 7], 1.0, 23, &|p, h| {
        let n = cap(p, vec3(0.0, -1.0, 0.0), vec3(0.0, 8.5, -0.5), 1.6, 1.4);
        let sk = ell(p, vec3(0.0, 10.0, -1.4), vec3(2.4, 2.5, 3.2));
        let beak = cap(p, vec3(0.0, 9.6, -3.5), vec3(0.0, 8.4, -14.5), 1.35, 0.55);
        let crest = [0.0f32, 1.0, 2.0].iter().map(|i| cap(p, vec3(0.0, 11.5, 0.0), vec3(0.0, 15.5 - i * 1.8, 2.5 + i * 1.5), 0.8, 0.5)).fold(9.0, f32::min);
        if (at(vec3(p.x.abs(), p.y, p.z), 2, 10, -3)) || at(vec3(p.x.abs(), p.y, p.z), 1, 10, -3) && p.x.abs() > 1.0 && sk < 0.6 {
            return px(0x1c1626);
        }
        if beak < 0.0 {
            return px(mixc(0xe8a33a, 0x7a3a2a, (-p.z - 9.0) / 5.0));
        }
        if crest < 0.0 {
            return px(mixc(0xe88a4a, 0xffd08a, h));
        }
        (n.min(sk) < 0.0).then(|| Px(if p.y > 10.8 { mixc(top, mid, h * 0.4) } else { mixc(low, 0xe0d2b4, h) }, 0, false))
    });
    // aile repliée le long du flanc, charnière en haut
    let wing = sculpt([-2, -9, -5], [2, 2, 15], 1.0, 24, &|p, h| (ell(p, vec3(0.0, -3.2, 3.5), vec3(1.4, 4.6, 9.5)) < 0.0).then(|| Px(if p.z > 8.0 { mixc(0x1e4f5c, 0x2f7f86, h) } else { feath(p + Vec3::Y * 3.5, h) }, 0, false)));
    let thigh = sculpt([-2, -13, -2], [2, 2, 2], 1.0, 25, &|p, h| (cap(p, vec3(0.0, 0.5, 0.0), vec3(0.0, -12.5, 0.0), 2.0, 0.75) < 0.0).then(|| Px(if p.y > -4.0 { mixc(low, 0xd8c8a8, h) } else { mixc(0xd88a48, 0xc07238, h) }, 0, false)));
    let shank = sculpt([-3, -14, -5], [3, 1, 3], 1.0, 26, &|p, h| {
        let l = cap(p, Vec3::ZERO, vec3(0.0, -13.0, 0.0), 0.95, 0.8);
        let toes = [-1.0f32, 0.0, 1.0].iter().map(|s| cap(p, vec3(0.0, -13.4, 0.0), vec3(2.2 * s, -13.4, -4.0), 0.7, 0.5)).fold(9.0, f32::min);
        (l.min(toes) < 0.0).then(|| Px(mixc(0xd88a48, 0xb86a34, h), 0, false))
    });
    vec![body, neck, head, wing, thigh, shank]
}

/// Luciole ronde. Parties : corps, aile.
fn lampyre() -> Vec<Part> {
    let body = sculpt([-3, -3, -4], [3, 3, 5], 0.8, 31, &|p, h| {
        if ell(p, vec3(0.0, -0.2, 2.0), vec3(2.0, 2.0, 2.6)) < 0.0 {
            return lum(mixc(0xffe27a, 0xc8ff8a, h), 210);
        }
        (ell(p, vec3(0.0, 0.0, -1.4), vec3(1.6, 1.6, 2.3)) < 0.0).then(|| Px(mixc(0x3a2f4e, 0x5a4a6e, h), 0, false))
    });
    let wing = sculpt([0, 0, -2], [6, 1, 3], 0.8, 32, &|p, _| (ell(p, vec3(2.8, 0.5, 0.5), vec3(3.0, 1.0, 2.0)) < 0.0).then(|| Px(0xbfe8ea, 30, false)));
    vec![body, wing]
}

/// Poisson plat et brillant. Parties : corps, queue.
fn argentine() -> Vec<Part> {
    let body = sculpt([-2, -5, -7], [2, 6, 6], 0.8, 41, &|p, h| {
        if at(vec3(p.x.abs(), p.y, p.z), 1, 0, -5) {
            return px(0x1c1626);
        }
        let fin = p.x.abs() < 0.6 && p.y > 0.0 && p.y < 4.6 - (p.z - 0.5).abs() * 0.7;
        if ell(p, Vec3::ZERO, vec3(1.7, 3.1, 6.3)) < 0.0 {
            return Some(Px(if p.y > 1.2 { mixc(0x4f7fa8, 0x3a5f8c, h) } else { mixc(0xe8f0f4, 0xf4c8c4, h * (0.6 - p.y * 0.2)) }, 14, false));
        }
        fin.then(|| Px(0xf0906a, 10, false))
    });
    let tail = sculpt([-1, -4, 0], [1, 5, 6], 0.8, 42, &|p, _| (p.x.abs() < 0.6 && p.y.abs() < 0.8 + p.z * 0.62 && p.y.abs() > p.z * 0.6 - 2.2).then(|| Px(0xf0906a, 10, false)));
    vec![body, tail]
}

/// Raie céleste, vingt blocs d'envergure. Parties : corps, aile proche, médiane, bout, queue.
fn raie() -> Vec<Part> {
    const S: f32 = 5.0;
    let skin = |p: Vec3, h: f32, x: f32| {
        // constellations lumineuses sur le dos
        if p.y > 0.0 && h > 0.955 {
            return lum(0x9fe8ff, 90);
        }
        let rib = ((x * 0.45 + (p.z * 0.33).abs()) as i32) % 5 == 0;
        if p.y > 0.0 { px(mixc(0x2a3f7a, if rib { 0x4f86b8 } else { 0x1f2c5c }, 0.4 + h * 0.5)) } else { px(mixc(0xe6ecf4, 0xb8c6e0, h * 0.7 + rib as u8 as f32 * 0.3)) }
    };
    let body = sculpt([-8, -4, -17], [8, 5, 16], S, 51, &|p, h| {
        for s in [-1.0f32, 1.0] {
            let q = vec3(p.x * s, p.y, p.z);
            if at(q, 5, 0, -11) || at(q, 5, 1, -11) || at(q, 5, 0, -12) {
                return lum(0xfff0b8, 160);
            }
            // cornes céphaliques
            if cap(p, vec3(3.6 * s, 0.0, -11.0), vec3(4.6 * s, -1.0, -16.0), 1.3, 0.7) < 0.0 {
                return skin(p, h, 1.0);
            }
        }
        if ell(p, vec3(0.0, 0.0, 0.0), vec3(7.2, 3.2, 14.5)) < 0.0 { skin(p, h, 0.0) } else { None }
    });
    let seg = |x0: f32, len: i32, z0: f32, z1: f32, back0: f32, back1: f32, th0: f32, th1: f32, seed: u32| {
        sculpt([0, -3, -14], [len, 3, 15], S, seed, &move |p, h| {
            let k = p.x / len as f32;
            let (a, b) = (z0 + (z1 - z0) * k, back0 + (back1 - back0) * k);
            let th = th0 + (th1 - th0) * k;
            let m = (a + b) * 0.5;
            let half = (b - a) * 0.5;
            let e = 1.0 - ((p.z - m) / half).powi(2);
            if e > 0.0 && p.y.abs() < (th * e.sqrt()).max(0.6) { skin(p, h, x0 + p.x) } else { None }
        })
    };
    let w1 = seg(5.0, 11, -11.0, -6.0, 9.0, 7.0, 2.6, 1.7, 52);
    let w2 = seg(16.0, 11, -6.0, 0.0, 7.0, 7.5, 1.7, 1.1, 53);
    let w3 = seg(27.0, 11, 0.0, 9.0, 7.5, 11.0, 1.0, 0.6, 54);
    let tail = sculpt([-2, -2, 0], [2, 2, 16], S, 55, &|p, h| (cap(p, Vec3::ZERO, vec3(0.0, 0.0, 16.0), 1.6, 0.9) < 0.0).then(|| if h > 0.9 { Px(0x9fe8ff, 90, true) } else { Px(0x2a3f7a, 0, false) }));
    vec![body, w1, w2, w3, tail]
}

const INK: u32 = 0x130e24;
fn ink(p: Vec3, h: f32) -> Option<Px> {
    // coulures plus claires, éclats violets
    let v = n3(66, p.x * 0.5, p.y * 0.16, p.z * 0.5) * 0.5 + 0.5;
    if h > 0.985 { return Some(Px(0x8f6bff, 80, false)); }
    px(mixc(INK, 0x3a2d62, v * 0.8 + (h - 0.5) * 0.25))
}
/// Rôdeur d'encre. Parties : torse, tête, bras, avant-bras, cuisse, jambe.
fn rodeur() -> Vec<Part> {
    let torso = sculpt([-8, -9, -5], [8, 17, 6], 1.0, 61, &|p, h| {
        let chest = ell(p, vec3(0.0, 10.0, 0.0), vec3(5.6, 6.0, 3.4));
        let waist = cap(p, vec3(0.0, 0.0, 0.0), vec3(0.0, 9.0, 0.0), 2.4, 3.0);
        // pans déchirés
        let rag = p.y < 3.0 && p.y > -8.0 + 7.0 * unit(hash3(3, p.x.floor() as i32, 0, (p.z * 0.5).floor() as i32)) && (p.x.abs() / 5.0).powi(2) + (p.z / 3.4).powi(2) < 1.0 && (p.x.abs() / 3.8).powi(2) + (p.z / 2.2).powi(2) > 0.55;
        let spine = p.z > 2.0 && p.y > 4.0 && ((p.y as i32) % 4 == 0) && cap(p, vec3(0.0, 4.0, 2.5), vec3(0.0, 15.0, 3.0), 1.3, 1.6) < 0.0;
        if spine { return px(0x6a5a9a); }
        if chest.min(waist) < 0.0 || rag { ink(p, h) } else { None }
    });
    let head = sculpt([-5, -3, -7], [5, 12, 5], 1.0, 62, &|p, h| {
        let mask = ell(p, vec3(0.0, 4.0, -2.4), vec3(3.4, 5.6, 2.6)) < 0.0 && p.z < -2.2;
        let hood = ell(p, vec3(0.0, 4.5, 0.0), vec3(4.4, 6.2, 4.0)) < 0.0;
        if mask {
            let q = vec3(p.x.abs(), p.y, p.z);
            if q.x > 0.9 && q.x < 2.1 && q.y > 3.0 && q.y < 7.0 {
                return lum(0xffa640, 130);
            }
            // larmes noires sous les yeux
            if q.x > 0.9 && q.x < 2.1 && q.y > 0.5 && q.y <= 3.0 && h > 0.25 {
                return px(INK);
            }
            return px(mixc(0xcfc3ac, 0x9c8f7c, h * 0.8 + (4.0 - p.y) * 0.06));
        }
        if hood { ink(p, h) } else { None }
    });
    let arm = sculpt([-2, -12, -2], [2, 2, 2], 1.0, 63, &|p, h| if cap(p, Vec3::ZERO, vec3(0.0, -11.5, 0.0), 1.9, 1.2) < 0.0 { ink(p, h) } else { None });
    let fore = sculpt([-3, -18, -3], [3, 1, 3], 1.0, 64, &|p, h| {
        let l = cap(p, Vec3::ZERO, vec3(0.0, -11.5, 0.0), 1.3, 1.6);
        let claw = [-1.0f32, 0.0, 1.0].iter().map(|s| cap(p, vec3(1.3 * s, -11.0, 0.0), vec3(1.9 * s, -17.0, -1.2), 0.8, 0.4)).fold(9.0, f32::min);
        if claw < 0.0 && p.y < -13.0 { return px(mixc(0xc8b8ea, 0x7a68b0, h)); }
        if l.min(claw) < 0.0 { ink(p, h) } else { None }
    });
    let thigh = sculpt([-2, -10, -2], [2, 2, 2], 1.0, 65, &|p, h| if cap(p, Vec3::ZERO, vec3(0.0, -9.5, 0.0), 2.0, 1.2) < 0.0 { ink(p, h) } else { None });
    let shin = sculpt([-2, -11, -4], [2, 1, 3], 1.0, 66, &|p, h| if cap(p, Vec3::ZERO, vec3(0.0, -10.0, 0.0), 1.3, 1.0).min(cap(p, vec3(0.0, -10.2, 0.5), vec3(0.0, -10.4, -3.0), 1.2, 0.8)) < 0.0 { ink(p, h) } else { None });
    vec![torso, head, arm, fore, thigh, shin]
}

/// Souffleur : outre flottante. Parties : outre, trompe, collerette, filament.
fn souffleur() -> Vec<Part> {
    let body = sculpt([-10, -9, -9], [10, 10, 11], 1.0, 71, &|p, h| {
        let d = ell(p, vec3(0.0, 0.0, 1.0), vec3(8.2, 7.6, 8.4));
        if d > 0.0 {
            return None;
        }
        let q = vec3(p.x.abs(), p.y, p.z);
        if (q - vec3(4.6, 2.2, -4.8)).length() < 1.35 {
            return lum(0xffe6a0, 220);
        }
        let a = p.x.atan2(p.z - 1.0);
        let rib = ((a * 6.0 + 60.0).sin()) > 0.35;
        if p.y < -3.5 {
            return Some(Px(mixc(0x55e0d0, 0x3a90c0, h), 90, false));
        }
        px(if rib { mixc(0x6a4aa0, 0x8a66c8, h) } else { mixc(0x33265c, 0x45337a, h + p.y * 0.05) })
    });
    let trunk = sculpt([-5, -5, -10], [5, 5, 2], 1.0, 72, &|p, h| {
        let r = 2.0 + (-p.z - 3.0).max(0.0) * 0.38;
        let d = vec3(p.x, p.y, 0.0).length();
        if p.z > 1.0 || p.z < -9.0 || d > r { return None; }
        if d < r - 1.2 && p.z < -3.0 { return if p.z > -4.2 { px(0x120c22) } else { None }; }
        px(if (p.z as i32) % 3 == 0 { 0xb09ae0 } else { mixc(0x5a4590, 0x7a5fb4, h) })
    });
    let frill = sculpt([-12, -1, -11], [12, 1, 13], 1.0, 73, &|p, h| {
        let v = vec3(p.x, 0.0, p.z - 1.0);
        let a = v.x.atan2(v.z);
        let r = 9.4 + (a * 9.0).sin() * 1.6;
        let l = v.length();
        (p.y > 0.0 && l < r && l > 6.5).then(|| Px(mixc(0x55e0d0, 0xa58bff, (l - 7.0) * 0.3 + h * 0.2), 50, false))
    });
    let fil = sculpt([-2, -10, -2], [2, 1, 2], 1.0, 74, &|p, h| (cap(p, Vec3::ZERO, vec3(0.0, -10.0, 0.0), 1.3, 0.6) < 0.0).then(|| if p.y < -8.0 { Px(0x7af0e0, 160, true) } else { Px(mixc(0x45337a, 0x6a4aa0, h), 0, false) }));
    vec![body, trunk, frill, fil]
}

/// Carapier : bélier cuirassé des grottes. Parties : carapace, tête, patte, ventre.
fn carapier() -> Vec<Part> {
    let shell = sculpt([-12, 2, -13], [12, 18, 15], 1.0, 81, &|p, h| {
        let d = ell(p, vec3(0.0, 5.0, 1.0), vec3(10.4, 8.6, 12.6));
        // cristaux plantés
        for (i, c) in [vec3(0.0, 13.0, 0.0), vec3(5.0, 11.5, 4.0), vec3(-5.5, 11.0, 2.0), vec3(3.0, 12.0, -5.0), vec3(-3.0, 12.0, 8.0)].iter().enumerate() {
            let tip = *c + vec3(c.x * 0.35, 4.0 - i as f32 * 0.3, 1.5);
            if cap(p, *c - Vec3::Y * 2.0, tip, 1.8, 0.5) < 0.0 && d > -0.8 {
                return Some(Px(mixc(0x4fd8e0, 0xc8fff4, (p.y - 11.0) * 0.18 + h * 0.2), 120, false));
            }
        }
        if d > 0.0 || p.y < 4.0 {
            return None;
        }
        let seam = p.x.abs() < 0.9 || ((p.z + 40.0) as i32) % 7 == 0;
        let edge = p.y < 5.6;
        px(if edge { mixc(0xc98f3a, 0x8a5a26, h) } else if seam { 0x2a2438 } else { mixc(0x4a4560, 0x7a7090, (p.y - 5.0) * 0.09 + h * 0.3) })
    });
    let head = sculpt([-6, -5, -14], [6, 11, 3], 1.0, 82, &|p, h| {
        let sk = ell(p, vec3(0.0, 0.0, -2.0), vec3(5.0, 4.2, 4.6));
        let horn = cap(p, vec3(0.0, 1.5, -4.5), vec3(0.0, 3.5, -10.5), 2.0, 1.5).min(cap(p, vec3(0.0, 3.5, -10.5), vec3(0.0, 9.5, -12.0), 1.5, 0.6));
        let mand = [-1.0f32, 1.0].iter().map(|s| cap(p, vec3(2.6 * s, -2.0, -5.0), vec3(1.0 * s, -3.0, -9.5), 1.1, 0.6)).fold(9.0, f32::min);
        let q = vec3(p.x.abs(), p.y, p.z);
        if (q - vec3(4.0, 1.4, -4.4)).length() < 1.1 { return lum(0xff7a3a, 200); }
        if horn < 0.0 { return px(mixc(0x8a5a26, 0xffe0a0, (p.y - 2.0) / 7.0)); }
        if mand < 0.0 { return px(mixc(0xc98f3a, 0x8a5a26, h)); }
        (sk < 0.0).then(|| Px(mixc(0x3a344e, 0x57506e, h), 0, false))
    });
    let leg = sculpt([-1, -6, -2], [9, 4, 2], 1.0, 83, &|p, h| (cap(p, Vec3::ZERO, vec3(5.0, 2.0, 0.0), 1.3, 1.1).min(cap(p, vec3(5.0, 2.0, 0.0), vec3(7.6, -5.4, 0.0), 1.1, 0.6)) < 0.0).then(|| Px(mixc(0x3a344e, 0x6a5a50, h), 0, false)));
    let belly = sculpt([-9, 1, -10], [9, 5, 12], 1.0, 84, &|p, h| (ell(p, vec3(0.0, 4.0, 1.0), vec3(8.4, 2.8, 10.4)) < 0.0).then(|| Px(mixc(0xe09a7a, 0xc0705a, h + ((p.z as i32) % 3 == 0) as u8 as f32 * 0.4), 0, false)));
    vec![shell, head, leg, belly]
}

/// Gobe-lueur : crapaud trapu. Parties : corps, ventre éteint, ventre allumé, tête, mâchoire, patte arrière, patte avant, langue.
fn gobe() -> Vec<Part> {
    let peau = |p: Vec3, h: f32| {
        // verrues orangées semées sur le dos
        let v = n3(77, p.x * 0.42, p.y * 0.42, p.z * 0.42);
        if v > 0.34 && p.y > 3.0 { mixc(0xe08a3c, 0xffb860, h) } else { mixc(0x2a5a58, 0x4f8f7c, h * 0.5 + (p.y - 2.0) * 0.07) }
    };
    let corps = sculpt([-9, 0, -8], [9, 13, 11], 1.0, 331, &|p, h| (ell(p, vec3(0.0, 5.6, 1.6), vec3(7.2, 5.6, 7.6)) < 0.0).then(|| Px(peau(p, h), 0, false)));
    let ventre = |on: bool| sculpt([-7, -6, -8], [7, 6, 6], 1.0, 332, &move |p, h| {
        if ell(p, vec3(0.0, 0.0, -1.0), vec3(5.9, 4.9, 6.0)) > 0.0 { return None; }
        let cote = (p.x.abs() * 0.9 + p.y * 0.25 + 40.0) % 3.4 < 0.7;
        if on { if cote { Some(Px(mixc(0x9a4a18, 0xc06a24, h), 60, false)) } else { lum(mixc(0xe88020, 0xffc860, 0.75 - p.y.abs() * 0.14 + h * 0.25), 95) } }
        else { px(if cote { mixc(0x8a7a5c, 0xa08e6a, h) } else { mixc(0xb9c0a4, 0xd8dcc0, h) }) }
    });
    let tete = sculpt([-8, 0, -9], [8, 9, 3], 1.0, 333, &|p, h| {
        let q = vec3(p.x.abs(), p.y, p.z);
        let oeil = (q - vec3(4.2, 4.6, -3.0)).length();
        if oeil < 2.4 {
            if q.z < -4.3 && (q.x - 4.5).abs() < 0.8 { return px(0x120c1c); }
            return if q.y > 6.0 { Some(Px(peau(p, h), 0, false)) } else { lum(0xf0b840, 40) };
        }
        (ell(p, vec3(0.0, 0.0, -2.0), vec3(6.6, 4.6, 6.2)) < 0.0).then(|| Px(if p.y < 1.0 { mixc(0xc8d0a8, 0x9fb08a, h) } else { peau(p + Vec3::Y * 5.0, h) }, 0, false))
    });
    let machoire = sculpt([-7, -4, -9], [7, 0, 3], 1.0, 334, &|p, h| (ell(p, vec3(0.0, 0.0, -2.0), vec3(6.2, 3.0, 5.9)) < 0.0).then(|| Px(if p.y > -1.0 { mixc(0xd0607a, 0xf08a94, h) } else { mixc(0xc8d0a8, 0xe4e8c8, h) }, 0, false)));
    let arriere = sculpt([-2, -6, -5], [6, 4, 6], 1.0, 335, &|p, h| {
        let d = ell(p, vec3(1.4, 0.0, 0.0), vec3(2.6, 3.4, 4.4)).min(cap(p, vec3(2.2, -1.0, 3.0), vec3(2.6, -4.4, -1.0), 1.4, 1.1)).min(cap(p, vec3(2.6, -4.6, 0.0), vec3(3.2, -4.8, -4.4), 1.0, 0.9));
        (d < 0.0).then(|| Px(if p.y < -3.6 { mixc(0xe08a3c, 0xffb860, h) } else { peau(p + Vec3::Y * 4.0, h) }, 0, false))
    });
    let avant = sculpt([-2, -6, -4], [4, 2, 3], 1.0, 336, &|p, h| (cap(p, Vec3::ZERO, vec3(1.0, -4.2, -0.5), 1.6, 1.1).min(cap(p, vec3(1.0, -4.8, 0.0), vec3(1.4, -4.8, -2.6), 0.9, 0.9)) < 0.0).then(|| Px(if p.y < -3.6 { mixc(0xe08a3c, 0xffb860, h) } else { peau(p + Vec3::Y * 4.0, h) }, 0, false)));
    let langue = sculpt([-1, -1, -8], [1, 1, 0], 1.0, 337, &|p, h| Some(Px(if p.z < -6.0 { 0xffb0b8 } else { mixc(0xd0607a, 0xf08a94, h) }, 40, false)));
    vec![corps, ventre(false), ventre(true), tete, machoire, arriere, avant, langue]
}

/// Barque vers −Z. Parties : coque, lampe de proue, rame (axe +X, tolet à l'origine).
fn barque() -> Vec<Part> {
    let hull = sculpt([-13, 0, -25], [13, 24, 25], 1.0, 311, &|p, h| {
        let t = (p.z.abs() / 23.0).min(1.0);
        let (bas, haut) = (0.6 + 7.0 * t.powi(4), 9.0 + 5.0 * t.powi(3));
        let wood = |k: f32| mixc(mixc(0x6b4630, 0x8d6444, h), 0xb58752, k);
        // étrave recourbée qui porte la lampe
        let col = cap(p, vec3(0.0, 11.0, -22.0), vec3(0.0, 20.0, -24.0), 1.3, 1.0).min(cap(p, vec3(0.0, 20.0, -24.0), vec3(0.0, 21.5, -20.5), 1.0, 0.8));
        if col < 0.0 { return px(if p.y > 18.5 { 0xc99a48 } else { wood(0.2) }); }
        if p.z.abs() > 23.0 || p.y < bas || p.y > haut { return None; }
        let w = 10.8 * (1.0 - t.powf(2.8)).max(0.0).powf(0.62) + 0.6;
        let k = ((p.y - bas) / (haut - bas)).clamp(0.0, 1.0);
        let hw = w * (0.62 + 0.38 * k.sqrt());
        if p.x.abs() > hw { return None; }
        let dedans = p.x.abs() < hw - 1.7 && p.y > bas + 2.0;
        if dedans {
            // bancs
            let banc = (p.z - 6.0).abs() < 2.1 || (p.z + 9.0).abs() < 1.6;
            return if banc && p.y > 5.0 && p.y < 6.6 { px(mixc(0xa57a4c, 0xc49a66, h)) } else { None };
        }
        if p.y > haut - 1.5 { return px(mixc(0x2f7f78, 0x4aa79a, h)); }
        if (p.x.abs() - 9.0).abs() < 1.6 && (p.z - 1.0).abs() < 1.1 && p.y > haut - 2.4 { return px(0xc99a48); }
        px(if (p.y as i32) % 3 == 0 { 0x573723 } else { wood(if p.y < bas + 2.0 { 0.25 } else { 0.0 }) })
    });
    let lamp = sculpt([-3, -8, -3], [3, 1, 3], 1.0, 312, &|p, _| {
        let r = p.x.abs().max(p.z.abs());
        if p.y > -2.0 { return (r < 1.0).then_some(Px(0xb98a3e, 0, false)); }
        if p.y > -3.0 { return if r < 2.6 { px(0xc99a48) } else { None }; }
        if p.y < -7.0 { return if r < 2.2 { px(0xc99a48) } else { None }; }
        if r > 2.2 { return None; }
        if p.x.abs() > 1.2 && p.z.abs() > 1.2 { px(0xb98a3e) } else { lum(0xffcf74, 255) }
    });
    let rame = sculpt([-8, -2, -3], [24, 2, 3], 1.0, 313, &|p, h| {
        if p.x < 15.0 { return (p.y.abs() < 1.0 && p.z.abs() < 1.0).then(|| Px(mixc(0xa57a4c, 0xc49a66, h), 0, false)); }
        (p.y.abs() < 1.0 && p.z.abs() < 1.0 + (p.x - 14.0).min(2.0) - (p.x - 22.0).max(0.0)).then(|| Px(if p.x > 21.0 { 0x3f978c } else { mixc(0xa57a4c, 0xc49a66, h) }, 0, false))
    });
    vec![hull, lamp, rame]
}
/// Méduse veilleuse. Parties : ombrelle, cœur, filament.
fn meduse() -> Vec<Part> {
    let bell = sculpt([-9, -3, -9], [9, 9, 9], 1.0, 321, &|p, h| {
        let d = ell(p, vec3(0.0, -1.0, 0.0), vec3(8.0, 8.6, 8.0));
        if d > 0.0 || d < -1.5 { return None; }
        let a = p.x.atan2(p.z);
        if p.y < -1.4 && (a * 6.0).sin() < -0.1 { return None; }
        if p.y < 0.0 { return lum(mixc(0xff9fd0, 0xffd0e8, h), 170); }
        if (a * 4.0).cos() > 0.82 && p.y < 7.0 { return lum(0xa8f4ff, 200); }
        Some(Px(mixc(0x5b6fd8, 0x9fb4ff, h * 0.5 + p.y * 0.05), 120, true))
    });
    let coeur = sculpt([-4, -4, -4], [4, 4, 4], 1.0, 322, &|p, h| if ell(p, Vec3::ZERO, vec3(3.4, 3.0, 3.4)) < 0.0 { lum(mixc(0xffc6e4, 0xfff0d8, h), 255) } else { None });
    let fil = sculpt([-1, -15, -1], [1, 0, 1], 1.0, 323, &|p, h| if p.y < -9.0 && (p.x > 0.0) == (p.z > 0.0) { None } else { lum(mixc(0xff9fd0, 0x7f8cff, -p.y / 15.0 + h * 0.1), (170.0 + p.y * 7.0) as u8) });
    vec![bell, coeur, fil]
}
