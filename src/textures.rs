//! Toutes les textures du jeu, peintes par le code au démarrage (32x32, albédo + relief + émission).
use crate::blocks::tx;
use crate::noise::{hash2, unit};

pub const N: i32 = 32;
type C = [f32; 3];

#[derive(Clone, Copy)]
struct Px {
    c: C,
    a: f32,
    h: f32,
    e: f32,
    s: f32,
}
fn px(c: C, h: f32) -> Px {
    Px { c, a: 1.0, h, e: 0.0, s: 0.05 }
}
const NONE: Px = Px { c: [0.0; 3], a: 0.0, h: 0.5, e: 0.0, s: 0.0 };

fn rgb(h: u32) -> C {
    [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0]
}
fn mix(a: C, b: C, t: f32) -> C {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn mul(a: C, k: f32) -> C {
    [a[0] * k, a[1] * k, a[2] * k]
}
/// Palette à paliers nets, avec un léger tramage : donne le rendu « gouache ».
fn ramp(p: &[u32], t: f32, x: i32, y: i32) -> C {
    let d = (unit(hash2(77, x, y)) - 0.5) * 0.5;
    let i = (t.clamp(0.0, 0.999) * p.len() as f32 + d).floor().clamp(0.0, p.len() as f32 - 1.0);
    rgb(p[i as usize])
}
/// Bruit de valeur périodique (p cellules par tuile).
fn vn(seed: u32, x: f32, y: f32, px: i32, py: i32) -> f32 {
    let (fx, fy) = (x / N as f32 * px as f32, y / N as f32 * py as f32);
    let (ix, iy) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - ix, fy - iy);
    let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let g = |a: i32, b: i32| unit(hash2(seed, (ix as i32 + a).rem_euclid(px), (iy as i32 + b).rem_euclid(py)));
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(l(g(0, 0), g(1, 0), tx), l(g(0, 1), g(1, 1), tx), ty)
}
fn fb(seed: u32, x: i32, y: i32, p: i32) -> f32 {
    let (x, y) = (x as f32, y as f32);
    (vn(seed, x, y, p, p) + 0.5 * vn(seed + 1, x, y, p * 2, p * 2) + 0.25 * vn(seed + 2, x, y, p * 4, p * 4)) / 1.75
}
/// Voronoï périodique : (distance 1, distance 2, identifiant).
fn vor(seed: u32, x: i32, y: i32, p: i32) -> (f32, f32, u32) {
    let (fx, fy) = ((x as f32 + 0.5) / N as f32 * p as f32, (y as f32 + 0.5) / N as f32 * p as f32);
    let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
    let (mut a, mut b, mut id) = (9.0f32, 9.0f32, 0);
    for j in -1..=1 {
        for i in -1..=1 {
            let h = hash2(seed, (ix + i).rem_euclid(p), (iy + j).rem_euclid(p));
            let cx = (ix + i) as f32 + 0.15 + 0.7 * unit(h);
            let cy = (iy + j) as f32 + 0.15 + 0.7 * unit(h.wrapping_mul(0x9E3779B1));
            let d = ((cx - fx).powi(2) + (cy - fy).powi(2)).sqrt();
            if d < a {
                b = a;
                a = d;
                id = h;
            } else if d < b {
                b = d;
            }
        }
    }
    (a, b, id)
}
fn r(seed: u32, x: i32, y: i32) -> f32 {
    unit(hash2(seed, x, y))
}

fn stone(p: &[u32], seed: u32, x: i32, y: i32, cells: i32) -> Px {
    let (a, b, id) = vor(seed, x, y, cells);
    let crack = (b - a).min(0.25) / 0.25;
    let t = 0.25 + 0.45 * fb(seed + 9, x, y, 4) + 0.3 * unit(id);
    let mut c = ramp(p, t * (0.55 + 0.45 * crack), x, y);
    c = mul(c, 0.94 + 0.12 * r(seed, x, y));
    px(c, 0.3 + 0.5 * crack + 0.25 * t)
}
fn ore(x: i32, y: i32, seed: u32, p: &[u32], e: f32, s: f32) -> Px {
    let base = stone(ROCHE, 11, x, y, 4);
    let (a, _, id) = vor(seed, x, y, 4);
    let size = 0.2 + 0.2 * unit(id >> 3);
    if unit(id) > 0.3 && a < size {
        let t = 1.0 - a / size;
        let facet = r(seed + 5, x / 2, y / 2) * 0.35;
        let mut q = px(ramp(p, t * 0.8 + facet, x, y), 0.8 + t * 0.4);
        q.e = e * (0.5 + 0.5 * t);
        q.s = s;
        q
    } else if unit(id) > 0.3 && a < size + 0.09 {
        px(mul(base.c, 0.6), 0.35)
    } else {
        base
    }
}
const ROCHE: &[u32] = &[0x4d5563, 0x5d6675, 0x6e7885, 0x818a94, 0x959ca3];

fn brick(x: i32, y: i32, w: i32, h: i32, off: i32) -> (bool, i32, i32, i32, i32) {
    let row = y.div_euclid(h);
    let xs = (x + if row % 2 == 1 { off } else { 0 }).rem_euclid(N);
    let (lx, ly) = (xs % w, y.rem_euclid(h));
    (lx == 0 || ly == h - 1, xs / w, row, lx, ly)
}
fn masonry(x: i32, y: i32, w: i32, h: i32, off: i32, p: &[u32], mortar: u32, seed: u32) -> Px {
    let (joint, bx, by, lx, ly) = brick(x, y, w, h, off);
    if joint {
        return px(mul(rgb(mortar), 0.9 + 0.2 * r(seed, x, y)), 0.1);
    }
    let edge = if ly == 0 || lx == 1 { 0.16 } else if ly == h - 2 || lx == w - 1 { -0.16 } else { 0.0 };
    let t = 0.2 + 0.4 * r(seed + 3, bx, by) + 0.35 * fb(seed, x, y, 6) + edge;
    px(ramp(p, t, x, y), 0.75 + 0.2 * fb(seed + 1, x, y, 8))
}
fn planks(x: i32, y: i32, p: &[u32], seed: u32) -> Px {
    let b = y / 8;
    let ly = y % 8;
    let joint = (r(seed + 1, b, 0) * 32.0) as i32;
    let lx = (x - joint).rem_euclid(N);
    let gx = x as f32 + r(seed, b, 5) * 32.0;
    let g = vn(seed + b as u32 * 7, gx, y as f32 * 1.0, 3, 16);
    let fine = vn(seed + 31 + b as u32, gx, y as f32, 6, 32);
    if ly == 7 || lx == 0 {
        return px(mul(rgb(p[0]), 0.62), 0.1);
    }
    if (lx == 2 || lx == 30) && (ly == 2 || ly == 4) {
        return px(mul(rgb(p[0]), 0.7), 0.3);
    }
    let t = 0.15 + 0.35 * r(seed + 2, b, 1) + 0.35 * g + 0.25 * fine + if ly == 0 { 0.15 } else { 0.0 };
    px(ramp(p, t, x, y), 0.65 + 0.3 * fine)
}
fn bark(x: i32, y: i32, p: &[u32], seed: u32, bands: bool) -> Px {
    let wob = (vn(seed, x as f32, y as f32, 4, 3) - 0.5) * 5.0;
    let g = vn(seed + 1, x as f32 + wob, y as f32, 9, 2);
    let f = vn(seed + 2, x as f32 + wob, y as f32, 16, 5);
    let mut t = 0.65 * g + 0.4 * f;
    if bands {
        // écorce claire marquée de traits horizontaux
        let k = r(seed + 4, x / 7, y / 2);
        if k > 0.86 {
            t = 0.05;
        } else {
            t = 0.5 + 0.5 * t;
        }
    }
    px(ramp(p, t, x, y), t)
}
fn rings(x: i32, y: i32, p: &[u32], barkp: &[u32], seed: u32) -> Px {
    let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
    let sq = dx.abs().max(dy.abs());
    if sq > 13.0 {
        return px(ramp(barkp, 0.3 + 0.5 * r(seed, x, y), x, y), 0.6);
    }
    let d = (dx * dx + dy * dy).sqrt() * 0.6 + sq * 0.4 + 1.6 * vn(seed, x as f32, y as f32, 4, 4);
    let ring = ((d * 1.15).sin() * 0.5 + 0.5).powf(1.5);
    px(ramp(p, 0.3 + 0.6 * ring, x, y), 0.4 + 0.3 * ring)
}
fn leaves(x: i32, y: i32, p: &[u32], seed: u32, needles: bool) -> Px {
    let (a, b, id) = vor(seed, x, y, if needles { 8 } else { 6 });
    let k = b - a;
    if k < 0.10 && unit(id) > 0.35 {
        return Px { c: rgb(p[0]), ..NONE };
    }
    let t = 0.15 + 0.45 * unit(id) + 0.45 * (1.0 - a);
    let mut q = px(ramp(p, t, x, y), 1.0 - a);
    q.s = 0.18;
    q
}
/// Touffe de feuilles : disque irrégulier composé de petites feuilles, pour les plans croisés.
fn tuft(x: i32, y: i32, p: &[u32], seed: u32, pointy: bool) -> Px {
    let (dx, dy) = ((x as f32 - 15.5) / 16.0, (y as f32 - 15.5) / 16.0);
    let d = (dx * dx + dy * dy).sqrt();
    let mut best: Option<(f32, C)> = None;
    for i in 0..64 {
        let h = |k: u32| unit(hash2(seed + k, i, 3));
        let ang = h(1) * 6.283;
        let rad = h(2).sqrt() * 0.84;
        let (cx, cy) = (ang.cos() * rad, ang.sin() * rad);
        let dir = ang + (h(3) - 0.5) * 1.6;
        let (ux, uy) = (dir.cos(), dir.sin());
        let (rx, ry) = (dx - cx, dy - cy);
        let (l, w) = (rx * ux + ry * uy, -rx * uy + ry * ux);
        let (ll, lw) = if pointy { (0.3, 0.05) } else { (0.17, 0.095) };
        let q = (l / ll).powi(2) + (w / lw).powi(2);
        if q < 1.0 {
            let z = h(4) + rad * 0.3;
            if best.map_or(true, |b| z > b.0) {
                let t = 0.25 + 0.5 * h(5) - dy * 0.28 + if w.abs() < 0.018 { 0.12 } else { 0.0 };
                best = Some((z, ramp(p, t, x, y)));
            }
        }
    }
    match best {
        Some((_, c)) if d < 1.0 => Px { s: 0.2, ..px(c, 0.6) },
        _ => Px { c: rgb(p[p.len() / 2]), ..NONE },
    }
}
/// Brins : chaque brin est une courbe partant du bas.
fn blades(x: i32, y: i32, n: i32, seed: u32, p: &[u32], hmin: f32, hmax: f32, w0: f32, lean: f32) -> Px {
    let up = (31 - y) as f32;
    let mut out = Px { c: rgb(p[p.len() / 2]), ..NONE };
    for i in 0..n {
        let h = |k: u32| unit(hash2(seed + k, i, 11));
        let len = hmin + (hmax - hmin) * h(1);
        if up > len {
            continue;
        }
        let t = up / len;
        let x0 = 3.0 + (i as f32 + h(2)) * 26.0 / n as f32;
        let cx = x0 + (h(3) - 0.5) * lean * t * t;
        let w = w0 * (1.0 - t * 0.85);
        if (x as f32 - cx).abs() <= w {
            out = px(ramp(p, 0.1 + 0.75 * t + 0.2 * h(4), x, y), 0.5);
        }
    }
    out
}
fn disc(x: i32, y: i32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    ((x as f32 + 0.5 - cx) / rx).powi(2) + ((y as f32 + 0.5 - cy) / ry).powi(2)
}
fn stem(x: i32, y: i32, cx: f32, top: i32, bend: f32) -> bool {
    let t = (31 - y) as f32 / 31.0;
    y >= top && (x as f32 + 0.5 - (cx + bend * t * t)).abs() < 1.1
}

const LEAF: [&[u32]; 4] = [
    &[0x2f5a2c, 0x3f7434, 0x5a8f3c, 0x7fac49, 0xa9c65c],
    &[0x7a2f1c, 0x9c4320, 0xbf5f27, 0xdb8233, 0xf0aa4c],
    &[0x12393f, 0x1b4f55, 0x27686a, 0x3a837d, 0x5a9f92],
    &[0x9a5f86, 0xb97aa0, 0xd59ab9, 0xeabdd0, 0xf9dfe6],
];
const BARK: [&[u32]; 4] = [
    &[0x4a3324, 0x5e4330, 0x74563d, 0x8a6a4b, 0x9f7e5a],
    &[0x3a2220, 0x4e2d28, 0x643a30, 0x7a4a3a, 0x8f5b46],
    &[0x232b38, 0x2f3947, 0x3d4857, 0x4d5967, 0x5f6b78],
    &[0x5a5450, 0xbdb4a8, 0xcfc7ba, 0xdfd8cc, 0xeee9de],
];
const PLK: [&[u32]; 4] = [
    &[0xa3753f, 0xb7884c, 0xc99b5b, 0xd8ae6d, 0xe4c083],
    &[0x7c3a26, 0x91482d, 0xa65737, 0xb96844, 0xca7c55],
    &[0x3d5663, 0x486575, 0x557585, 0x648695, 0x7797a4],
    &[0xb9a899, 0xc9baab, 0xd8cabc, 0xe5d9cc, 0xf1e8dd],
];

fn paint(t: u16, x: i32, y: i32) -> Px {
    let nz = r(900 + t as u32, x, y);
    match t {
        tx::ROCHE => stone(ROCHE, 11, x, y, 4),
        tx::ARDOISE => {
            let l = vn(41, x as f32, y as f32 + 3.0 * vn(42, x as f32, y as f32, 3, 3), 2, 11);
            let f = fb(43, x, y, 5);
            px(ramp(&[0x23283a, 0x2c3246, 0x373e53, 0x434b61, 0x525a6f], 0.6 * l + 0.4 * f, x, y), l)
        }
        tx::CRAIE => {
            let l = vn(51, x as f32, y as f32, 2, 6);
            px(ramp(&[0xc6bfb4, 0xd6d0c4, 0xe4dfd4, 0xf0ece3], 0.5 * l + 0.5 * fb(52, x, y, 4), x, y), 0.4 + 0.4 * l)
        }
        tx::TERRE => {
            let (a, _, id) = vor(21, x, y, 7);
            let f = fb(22, x, y, 4);
            if unit(id) > 0.8 && a < 0.3 {
                return px(ramp(&[0x8a7a6c, 0xa09080], 1.0 - a * 2.0, x, y), 0.9);
            }
            px(ramp(&[0x4e3b2e, 0x5f4a3a, 0x715a47, 0x846c56], 0.75 * f + 0.25 * nz, x, y), f)
        }
        tx::HERBE_H => {
            // niveaux de gris : la teinte vient du biome
            let g = 0.5 * fb(31, x, y, 5) + 0.3 * vn(33, x as f32, y as f32, 16, 10) + 0.2 * nz;
            let mut q = px(ramp(&[0x8f8f8f, 0xa8a8a8, 0xbebebe, 0xd2d2d2, 0xe9e9e9], g, x, y), g);
            q.a = 1.0;
            q
        }
        tx::HERBE_C => {
            let edge = 5.0 + 6.0 * vn(35, x as f32, 0.0, 11, 1) + 3.0 * r(36, x, 0);
            if (y as f32) < edge {
                let k = 1.0 - y as f32 / edge;
                let mut q = px(ramp(&[0x8a8a8a, 0xa4a4a4, 0xbcbcbc, 0xd6d6d6], 0.2 + 0.6 * k + 0.25 * nz, x, y), 0.9);
                q.a = 1.0;
                q
            } else {
                let mut q = paint(tx::TERRE, x, y);
                if (y as f32) < edge + 2.0 {
                    q.c = mul(q.c, 0.7);
                }
                q.a = 0.0; // masque de teinte
                q
            }
        }
        tx::SABLE => {
            let w = ((y as f32 * 0.78 + 3.0 * vn(61, x as f32, y as f32, 3, 3)).sin() * 0.5 + 0.5) * 0.35;
            px(ramp(&[0xcfae82, 0xdabd91, 0xe3caa1, 0xecd9b6], 0.45 * fb(62, x, y, 5) + w + 0.25 * nz, x, y), w + 0.3 * nz)
        }
        tx::GRES_C => {
            let l = vn(65, x as f32, y as f32 + 2.0 * vn(66, x as f32, y as f32, 2, 2), 1, 8);
            px(ramp(&[0xb98d62, 0xc99d6d, 0xd9b07d, 0xe7c391], 0.7 * l + 0.3 * fb(67, x, y, 6), x, y), l)
        }
        tx::GRES_H => px(ramp(&[0xcda275, 0xd9b07d, 0xe3bd8b, 0xecca9b], fb(68, x, y, 5), x, y), fb(68, x, y, 5)),
        tx::GRAVIER => {
            let (a, b, id) = vor(71, x, y, 6);
            let k = ((b - a) * 3.0).min(1.0);
            px(mul(ramp(&[0x67625f, 0x7d7672, 0x958c85, 0xaca299], unit(id), x, y), 0.55 + 0.45 * k), k)
        }
        tx::NEIGE => {
            let f = fb(75, x, y, 4);
            Px { s: 0.35, ..px(ramp(&[0xb9c9de, 0xc8d6e8, 0xd5e0ee, 0xe2eaf4], 0.2 + 0.8 * f, x, y), f) }
        }
        tx::GLACE => {
            let (a, b, _) = vor(78, x, y, 3);
            let k = if b - a < 0.06 { 1.0 } else { 0.35 * fb(79, x, y, 3) };
            Px { a: 0.62 + 0.3 * k, s: 0.9, ..px(ramp(&[0x7fc0dc, 0x9bd3e8, 0xb9e4f1, 0xe4f8fc], k, x, y), 0.5) }
        }
        tx::ARGILE => px(ramp(&[0x9a6a5c, 0xab7a69, 0xbb8b78, 0xc99c88], 0.7 * fb(81, x, y, 3) + 0.2 * nz, x, y), fb(81, x, y, 3)),
        14..=17 => bark(x, y, BARK[(t - 14) as usize], 100 + t as u32 * 9, t == 17),
        18..=21 => rings(x, y, PLK[(t - 18) as usize], BARK[(t - 18) as usize], 200 + t as u32 * 5),
        22..=25 => leaves(x, y, LEAF[(t - 22) as usize], 300 + t as u32 * 7, t == 24),
        26..=29 => tuft(x, y, LEAF[(t - 26) as usize], 400 + t as u32 * 13, t == 28),
        30..=33 => planks(x, y, PLK[(t - 30) as usize], 500 + t as u32 * 17),
        tx::CHAMPI_PIED => {
            let g = vn(601, x as f32, y as f32, 10, 2);
            px(ramp(&[0xbcae9e, 0xcfc3b2, 0xe0d6c6, 0xf0e9dc], 0.7 * g + 0.3 * nz, x, y), g)
        }
        tx::CHAMPI_CHAPEAU => {
            let (a, _, id) = vor(605, x, y, 4);
            let sz = 0.18 + 0.2 * unit(id);
            if a < sz {
                let k = 1.0 - a / sz;
                Px { e: 0.5 + 0.5 * k, ..px(ramp(&[0x4fd6c1, 0x86efd8, 0xc8fff0], k, x, y), 0.9) }
            } else {
                Px { e: 0.05, ..px(ramp(&[0x143e55, 0x1b5068, 0x24647a, 0x2f7a8b], fb(606, x, y, 4), x, y), 0.4) }
            }
        }
        tx::HOUILLE => ore(x, y, 611, &[0x14141c, 0x20202b, 0x32323f, 0x4b4b5a], 0.0, 0.4),
        tx::CUIVRE => ore(x, y, 617, &[0x9a4a27, 0xc4652f, 0xe48b48, 0x4fae9a, 0xffbf85], 0.0, 0.6),
        tx::FER => ore(x, y, 623, &[0x8d7466, 0xb3978a, 0xd6c0b4, 0xf1e4dc], 0.0, 0.6),
        tx::LUMINITE => {
            let mut q = ore(x, y, 631, &[0xe79a2c, 0xffc24d, 0xffe08a, 0xfff6cf], 1.0, 0.8);
            if q.e == 0.0 {
                q.c = mul(q.c, 0.7);
            }
            q
        }
        tx::MOELLON => {
            let (a, b, id) = vor(641, x, y, 4);
            let k = ((b - a) * 4.0).min(1.0);
            let t = 0.25 + 0.5 * unit(id) + 0.25 * fb(642, x, y, 6);
            px(if k < 0.45 { rgb(0x434a57) } else { ramp(ROCHE, t, x, y) }, k)
        }
        tx::BRIQUE_ROCHE => masonry(x, y, 16, 8, 8, ROCHE, 0x434a57, 651),
        tx::BRIQUE => masonry(x, y, 16, 8, 8, &[0x8e4334, 0xa1503c, 0xb55f46, 0xc67355], 0xcab9a4, 661),
        tx::BRIQUE_ANC => {
            // pierre bleu nuit, joints fins
             masonry(x, y, 16, 8, 8, &[0x394060, 0x474f73, 0x565f86, 0x6a749c], 0x262b45, 673)
        }
        tx::GRAVEE => {
            let mut q = masonry(x, y, 32, 16, 16, &[0x2f3550, 0x3a4262, 0x475075, 0x586289], 0x1c2036, 671);
            let (lx, ly) = ((x + if y / 16 == 1 { 16 } else { 0 }) % 32, y % 16);
            // glyphe des Veilleurs : un œil-lanterne incrusté
            let d = disc(lx, ly, 16.5, 7.5, 8.0, 3.6);
            if (0.72..1.15).contains(&d) || disc(lx, ly, 16.5, 7.5, 1.8, 1.8) < 1.0 {
                q.c = rgb(0xe0b566);
                q.e = 0.35;
                q.h = 0.5;
                q.s = 0.7;
            }
            q
        }
        tx::VERRE => {
            let b = x == 0 || y == 0 || x == 31 || y == 31;
            let g = ((x + y) % 32 < 3 && (6..26).contains(&x)) || ((x + y) % 32 == 6 && (8..22).contains(&x));
            if b {
                Px { a: 1.0, s: 0.9, ..px(rgb(0xcfe6e2), 0.9) }
            } else if g {
                Px { a: 0.4, s: 0.9, ..px(rgb(0xf2fffd), 0.5) }
            } else {
                Px { a: 0.12, s: 0.95, ..px(rgb(0xbfe4e0), 0.5) }
            }
        }
        tx::CHAUME => {
            let g = vn(681, x as f32 + (y / 8) as f32 * 5.0, y as f32, 24, 3);
            let band = y % 8 == 7;
            px(mul(ramp(&[0xa17a35, 0xbf9444, 0xd6ad58, 0xe9c874], 0.75 * g + 0.3 * nz, x, y), if band { 0.7 } else { 1.0 }), if band { 0.1 } else { g })
        }
        tx::LAINE | tx::LAINE_R | tx::LAINE_B => {
            let p: &[u32] = match t {
                tx::LAINE => &[0xd2c5b2, 0xe0d5c4, 0xece3d5, 0xf7f1e6],
                tx::LAINE_R => &[0x8c2f35, 0xa13a3e, 0xb64a4a, 0xc95e59],
                _ => &[0x2f4f7c, 0x3b6090, 0x4b74a4, 0x618ab7],
            };
            let k = if (x / 4 + y / 4) % 2 == 0 { (x % 4) as f32 } else { (y % 4) as f32 };
            px(ramp(p, 0.2 + 0.15 * k + 0.35 * fb(691, x, y, 6), x, y), 0.3 + 0.2 * k)
        }
        tx::TUILE => {
            let row = y / 8;
            let lx = (x + (row % 2) * 4) % 8;
            let ly = y % 8;
            let d = ((lx as f32 - 3.5).powi(2) + (ly as f32 - 1.0).powi(2)).sqrt();
            let id = r(701, ((x + (row % 2) * 4) / 8) % 4, row);
            let patina = fb(702, x, y, 3);
            let p: &[u32] = if patina + id * 0.3 > 0.68 { &[0x3a7f74, 0x4b9a8b, 0x67b5a3] } else { &[0x5f7a5e, 0x74906c, 0x9a9468, 0xb98a58] };
            let k = if d > 6.0 { 0.0 } else { 0.35 + 0.5 * id + (5.0 - ly as f32) * 0.03 };
            Px { s: 0.45, ..px(ramp(p, k, x, y), 1.0 - ly as f32 / 9.0) }
        }
        tx::BLOC_LUM => {
            let (a, b, id) = vor(711, x, y, 4);
            let k = b - a;
            Px { e: 0.75 + 0.25 * unit(id), s: 0.8, ..px(if k < 0.08 { rgb(0xfffbe6) } else { ramp(&[0xffb84a, 0xffcb68, 0xffdf93], unit(id) * 0.8 + 0.3 * (1.0 - a), x, y) }, 0.5 + unit(id) * 0.4) }
        }
        tx::ETABLI_H => {
            let mut q = planks(x, y, PLK[0], 721);
            if x < 2 || y < 2 || x > 29 || y > 29 {
                q = px(rgb(0x6b4a2e), 0.9);
            } else if (x - 8).abs() + (y - 9).abs() < 5 && (x + y) % 2 == 0 {
                q.c = mul(q.c, 0.7);
            } else if (16..27).contains(&x) && (20..22).contains(&y) {
                q = Px { s: 0.7, ..px(rgb(0xc7cdd4), 1.0) };
            } else if (12..16).contains(&x) && (19..23).contains(&y) {
                q = px(rgb(0x8f3f2b), 1.0);
            }
            q
        }
        tx::ETABLI_C => {
            let mut q = planks(x, y, PLK[0], 725);
            if y < 5 {
                q = px(rgb(if y == 4 { 0x4c3320 } else { 0x7d5838 }), 0.9);
            } else if x < 4 || x > 27 {
                q = px(rgb(if x == 3 || x == 28 { 0x4c3320 } else { 0x7d5838 }), 0.9);
            } else if (9..12).contains(&x) && (8..22).contains(&y) {
                q = px(rgb(0xb5763d), 1.0);
            } else if (6..15).contains(&x) && (8..12).contains(&y) {
                q = Px { s: 0.7, ..px(rgb(0xaab2bb), 1.0) };
            } else if (20..23).contains(&x) && (8..24).contains(&y) {
                q = Px { s: 0.7, ..px(rgb(if y < 18 { 0xc3c9cf } else { 0x8f3f2b }), 1.0) };
            }
            q
        }
        tx::FOUR_C | tx::FOUR_F | tx::FOUR_ON => {
            let mut q = masonry(x, y, 16, 8, 8, &[0x4c5260, 0x5b6270, 0x6b7380, 0x7d8590], 0x31353f, 731);
            if t != tx::FOUR_C {
                let arch = disc(x, y, 16.0, 20.0, 9.0, 10.0) < 1.0 && y < 27;
                let rim = disc(x, y, 16.0, 20.0, 11.0, 12.0) < 1.0 && y < 28;
                if arch {
                    if t == tx::FOUR_ON {
                        let f = (y - 9) as f32 / 18.0 + 0.4 * vn(735, x as f32, y as f32, 8, 4);
                        q = Px { e: 1.0, ..px(ramp(&[0x3a120c, 0xa3300f, 0xf0761c, 0xffc245, 0xfff0a8], f, x, y), 0.1) };
                    } else {
                        q = px(ramp(&[0x15161c, 0x1f2028, 0x2c2a2e], (y - 9) as f32 / 18.0, x, y), 0.0);
                    }
                } else if rim {
                    q = px(rgb(if (x + y) % 5 == 0 { 0x868d97 } else { 0x9aa1aa }), 1.0);
                }
            }
            q
        }
        tx::COFFRE_H | tx::COFFRE_C | tx::COFFRE_F => {
            let mut q = planks(x, y, PLK[1], 741);
            let band = x < 3 || x > 28 || (t != tx::COFFRE_H && (y < 3 || y > 28 || (11..13).contains(&y)));
            if band {
                q = Px { s: 0.6, ..px(ramp(&[0xa9793a, 0xc7954c, 0xe0b265], 0.4 + 0.5 * nz, x, y), 1.0) };
            }
            if t == tx::COFFRE_F && (13..19).contains(&x) && (9..17).contains(&y) {
                q = Px { s: 0.8, ..px(if (15..17).contains(&x) && y > 11 { rgb(0x2a1c14) } else { rgb(0xf0cf86) }, 1.2) };
            }
            q
        }
        tx::COUCHE_H => {
            if y < 9 {
                px(ramp(&[0xd8ccb8, 0xe8decd, 0xf6efe2], 0.5 + 0.4 * fb(751, x, y, 4), x, y), 1.0)
            } else {
                let s = (y - 9) % 8;
                let p: &[u32] = if s < 2 { &[0xe0b566, 0xecc57a] } else { &[0x2c5868, 0x346a7a, 0x3f7d8b] };
                px(ramp(p, 0.3 + 0.5 * fb(752, x, y, 6), x, y), 0.6)
            }
        }
        tx::COUCHE_C => px(ramp(if y < 22 { &[0x234856, 0x2c5868, 0x346a7a] } else { &[0x7d5838, 0x94693f] }, fb(753, x, y, 5), x, y), 0.5),
        tx::TORCHE => {
            if (14..18).contains(&x) && y >= 12 {
                if y < 17 {
                    Px { e: 1.0, ..px(ramp(&[0xff8a2b, 0xffc34d, 0xfff2b8], 1.0 - (y - 12) as f32 / 5.0, x, y), 0.5) }
                } else {
                    px(ramp(PLK[0], if x < 16 { 0.6 } else { 0.2 }, x, y), 0.5)
                }
            } else {
                NONE
            }
        }
        tx::LANT_ON | tx::LANT_OFF => {
            let frame = x < 4 || x > 27 || y < 4 || y > 27 || (15..17).contains(&x);
            if frame {
                Px { s: 0.7, ..px(ramp(&[0x6e4a22, 0x966a33, 0xbf8d48], 0.3 + 0.5 * nz, x, y), 1.0) }
            } else if t == tx::LANT_ON {
                let d = disc(x, y, 16.0, 18.0, 13.0, 14.0).min(1.0);
                Px { e: 1.0, ..px(ramp(&[0xffb347, 0xffd37a, 0xfff3c9], 1.0 - d, x, y), 0.2) }
            } else {
                Px { s: 0.8, ..px(ramp(&[0x2f3b45, 0x3d4c57, 0x506370], fb(761, x, y, 3), x, y), 0.2) }
            }
        }
        tx::METAL => Px { s: 0.7, ..px(ramp(&[0x7a5428, 0x9a6d36, 0xb98748, 0xd6a661], 0.5 * fb(763, x, y, 4) + 0.3 * nz, x, y), 0.5) },
        tx::PORTE_B | tx::PORTE_H => {
            let v = x / 8;
            let g = vn(771 + v as u32, x as f32, y as f32, 16, 3);
            let mut q = px(ramp(PLK[1], 0.2 + 0.3 * r(772, v, 0) + 0.4 * g, x, y), 0.6 + 0.2 * g);
            if x % 8 == 7 {
                q = px(rgb(0x4a2116), 0.1);
            }
            if (y % 32 > 4 && y % 32 < 8) || (t == tx::PORTE_B && y > 25 && y < 29) {
                q = Px { s: 0.6, ..px(ramp(&[0xa9793a, 0xc7954c], 0.4 + 0.5 * nz, x, y), 1.0) };
            }
            if t == tx::PORTE_H && disc(x, y, 16.0, 17.0, 7.5, 7.5) < 1.0 {
                q = if disc(x, y, 16.0, 17.0, 5.5, 5.5) < 1.0 && x != 16 && y != 17 {
                    Px { e: 0.25, s: 0.9, ..px(ramp(&[0xe8b45c, 0xf5cf85], fb(773, x, y, 4), x, y), 0.3) }
                } else {
                    px(rgb(0x5a2b1c), 1.0)
                };
            }
            if t == tx::PORTE_B && (24..28).contains(&x) && (2..6).contains(&y) {
                q = Px { s: 0.8, ..px(rgb(0xf0cf86), 1.4) };
            }
            q
        }
        tx::ECHELLE => {
            if (4..8).contains(&x) || (24..28).contains(&x) || ((3..7).contains(&(y % 8)) && (3..29).contains(&x)) {
                px(ramp(PLK[0], 0.2 + 0.6 * vn(781, x as f32, y as f32, 8, 8), x, y), 0.5)
            } else {
                NONE
            }
        }
        tx::VOILE => {
            let (a, b, id) = vor(791, x, y, 3);
            let k = b - a;
            let line = k < 0.07;
            Px { e: if line { 0.9 } else { 0.12 }, s: 0.85, ..px(if line { rgb(0xfff0bf) } else { ramp(&[0xd99a45, 0xe8b15e, 0xf3c97f, 0xfbe0a6], 0.35 * unit(id) + 0.5 * (1.0 - a), x, y) }, 0.6) }
        }
        tx::OMBRE => {
            let (a, b, id) = vor(797, x, y, 3);
            let line = b - a < 0.07;
            Px { e: if line { 0.8 } else { 0.05 }, s: 0.85, ..px(if line { rgb(0xa58bff) } else { ramp(&[0x1a1433, 0x271d4a, 0x362a63, 0x4a3a80], 0.4 * unit(id) + 0.5 * (1.0 - a), x, y) }, 0.6) }
        }
        tx::HERBES => blades(x, y, 22, 801, &[0x5c5c5c, 0x808080, 0xa4a4a4, 0xcccccc, 0xf4f4f4], 9.0, 30.0, 0.85, 17.0),
        tx::FOUGERE => {
            let mut q = Px { c: rgb(0x9a9a9a), ..NONE };
            for i in 0..5 {
                let a = (i as f32 - 2.0) * 0.55;
                for s in 0..24 {
                    let l = s as f32;
                    let (cx, cy) = (16.0 + (a.sin() * l) * 0.75, 31.0 - l * a.cos() + (l * a.abs() * 0.022).powi(2) * 8.0);
                    let w = (1.0 - l / 24.0) * 4.2 * if s % 3 == 0 { 0.3 } else { 1.0 } + 0.6;
                    if (y as f32 - cy).abs() < 0.8 && (x as f32 - cx).abs() < w {
                        q = px(ramp(&[0x757575, 0x999999, 0xc0c0c0, 0xe0e0e0], 0.2 + l / 30.0, x, y), 0.5);
                    }
                }
            }
            q
        }
        tx::FLEUR_A | tx::FLEUR_B | tx::FLEUR_C => {
            let g: &[u32] = &[0x2f6a3a, 0x478a45, 0x68a855];
            let mut q = blades(x, y, 5, 811 + t as u32, g, 5.0, 12.0, 1.4, 9.0);
            let heads: &[(f32, i32, f32)] = match t {
                tx::FLEUR_A => &[(16.0, 9, 0.0), (9.0, 17, -2.0), (23.0, 15, 2.0)],
                tx::FLEUR_B => &[(12.0, 8, -2.0), (21.0, 13, 3.0)],
                _ => &[(8.0, 12, -2.0), (14.0, 6, 0.0), (20.0, 9, 1.0), (25.0, 14, 2.0)],
            };
            for &(cx, top, bend) in heads {
                if stem(x, y, cx, top, bend) {
                    q = px(rgb(0x4d8a45), 0.5);
                }
            }
            for &(cx, top, bend) in heads {
                let hx = cx + bend * ((31 - top) as f32 / 31.0).powi(2);
                match t {
                    tx::FLEUR_A => {
                        let d = disc(x, y, hx, top as f32, 5.2, 5.2);
                        let ang = (y as f32 - top as f32).atan2(x as f32 + 0.5 - hx);
                        if d < 0.55 + 0.45 * (ang * 6.0).cos().abs() {
                            q = px(if d < 0.12 { rgb(0x7a3a1c) } else { ramp(&[0xf08a24, 0xffab36, 0xffcf5e], 1.0 - d, x, y) }, 0.8);
                        }
                    }
                    tx::FLEUR_B => {
                        let dy = y - top;
                        if (0..9).contains(&dy) && (x as f32 + 0.5 - hx).abs() < 1.6 + dy as f32 * 0.42 && !(dy == 8 && (x % 3 == 0)) {
                            q = Px { e: 0.25, ..px(ramp(&[0x5b6fd6, 0x86a0f2, 0xc0d6ff], dy as f32 / 9.0, x, y), 0.8) };
                        }
                    }
                    _ => {
                        let dy = y - top;
                        if (0..14).contains(&dy) && (x as f32 + 0.5 - hx).abs() < 0.8 + dy as f32 * 0.16 && r(815, x, y) > 0.18 {
                            q = px(ramp(&[0x8a4a9c, 0xaf6cc0, 0xd49be0], r(816, x, y), x, y), 0.8);
                        }
                    }
                }
            }
            q
        }
        tx::BUISSON | tx::BUISSON_B => {
            let d = disc(x, y, 16.0, 19.0, 14.5, 13.0);
            let (a, b, id) = vor(821, x, y, 7);
            if d > 0.82 + 0.3 * unit(id) || (b - a < 0.09 && unit(id) > 0.4) {
                return if (15..17).contains(&x) && y > 26 { px(rgb(0x5e4330), 0.5) } else { Px { c: rgb(0x3d6b35), ..NONE } };
            }
            if t == tx::BUISSON_B {
                let (a2, _, i2) = vor(825, x, y, 5);
                if unit(i2) > 0.45 && a2 < 0.3 {
                    return Px { s: 0.7, ..px(if a2 < 0.12 { rgb(0xff9a86) } else { rgb(0xd1343f) }, 1.0) };
                }
            }
            px(ramp(&[0x24502f, 0x33683a, 0x478147, 0x669c58], 0.2 + 0.4 * unit(id) + 0.5 * (1.0 - a) - y as f32 * 0.008, x, y), 0.6)
        }
        tx::ROSEAU => {
            let mut q = blades(x, y, 7, 831, &[0x4c6a34, 0x67873f, 0x8aa552, 0xb0c26e], 20.0, 32.0, 1.4, 5.0);
            for i in 0..3 {
                let cx = 7.0 + i as f32 * 8.5;
                let top = 2 + (i * 5) % 7;
                if (x as f32 + 0.5 - cx).abs() < 1.9 && (top..top + 9).contains(&y) {
                    q = px(ramp(&[0x5a3520, 0x74472a, 0x8c5a36], r(832, x, y), x, y), 0.9);
                } else if (x as f32 + 0.5 - cx).abs() < 0.8 && y >= top + 9 {
                    q = px(rgb(0x7a8f48), 0.5);
                }
            }
            q
        }
        tx::CHAMPI_P => {
            let mut q = NONE;
            for &(cx, top, w) in &[(11.0f32, 12i32, 6.5f32), (22.0, 18, 5.0), (17.0, 23, 3.5)] {
                if (x as f32 + 0.5 - cx).abs() < 1.5 && y > top + 2 {
                    q = px(ramp(&[0xb9ab9b, 0xe6dccc], (31 - y) as f32 / 20.0, x, y), 0.5);
                }
                let d = disc(x, y, cx, top as f32 + 3.0, w, w * 0.8);
                if d < 1.0 && y <= top + 3 {
                    q = Px { e: 0.8, ..px(ramp(&[0x2a8f9a, 0x4fd6c1, 0x9ff5df], 1.0 - d * 0.7 + 0.3 * (nz - 0.5), x, y), 0.9) };
                }
            }
            q
        }
        tx::POUSSE..=108 => {
            let mut q = NONE;
            let k = (t - tx::POUSSE) as usize;
            let pal: [&[u32]; 4] = [&[0x3f7a2c, 0x5fa03a, 0x8cc850], &[0xa84e1c, 0xd9772a, 0xf5ab4a], &[0x1f6668, 0x2f8c88, 0x5cbcae], &[0xb8708e, 0xe09ab4, 0xffd0dc]];
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if (fx - 16.0 - (fy * 0.3).sin() * 0.8).abs() < 1.3 && y > 12 { q = px(ramp(&[0x4a3222, 0x6d4a30, 0x8d6644], 0.6, x, y), 0.3); }
            for (cx, cy, cr) in [(16.0, 9.0, 5.6), (10.0, 14.0, 4.2), (22.0, 13.0, 4.4), (12.5, 19.0, 2.8), (20.0, 20.0, 2.6)] {
                let d = if k == 2 { (fx - 16.0).abs() / 7.5 + (fy - 3.0) / 20.0 * 0.4 + if fy < 3.0 || fy > 23.0 || (fx - 16.0).abs() > (fy - 2.0) * 0.42 { 9.0 } else { 0.0 } } else { ((fx - cx) / cr).hypot((fy - cy) / (cr * 0.8)) };
                if d < 0.86 + 0.24 * r(907 + t as u32, x, y) { q = px(ramp(pal[k], 1.0 - d * 0.75, x, y), 0.6); }
            }
            q
        }
        tx::ALGUE => {
            // laminaire : tige ondulante et frondes alternées, raccord vertical parfait
            let mut q = NONE;
            let stem = |y: f32| 16.0 + 2.2 * (y * std::f32::consts::TAU / 32.0).sin();
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            for i in -1..5 {
                let y0 = 4.0 + i as f32 * 8.0;
                let side = if i & 1 == 0 { 1.0 } else { -1.0 };
                let l = (fx - stem(y0)) * side;
                if (0.0..13.0).contains(&l) {
                    let cy = y0 - l * 0.75 + l * l * 0.052;
                    let w = 2.3 * (1.0 - (l / 13.0).powi(3)) * (0.45 + l * 0.18).min(1.0);
                    if (fy - cy).abs() < w {
                        q = px(ramp(&[0x2a6a3c, 0x4a8f42, 0x86b34a, 0xc4cf62], 0.25 + l / 20.0 - (fy - cy) * 0.09, x, y), 0.55);
                    }
                }
            }
            if (fx - stem(fy)).abs() < 1.3 { q = px(ramp(&[0x3c5a2c, 0x5f7d38, 0x8a9a48], 0.5 + (stem(fy) - fx) * 0.3, x, y), 0.4); }
            q
        }
        tx::CORAIL => {
            let mut q = NONE;
            for i in 0..7 {
                let a = (i as f32 - 3.0) * 0.32;
                let l = 13.0 + 11.0 * r(841, i, 0);
                let up = 31.0 - y as f32;
                if up < l {
                    let cx = 16.0 + a.tan() * up + (up * 0.5 + i as f32).sin();
                    let w = if up > l - 4.0 { 2.4 } else { 1.4 };
                    if (x as f32 + 0.5 - cx).abs() < w {
                        q = Px { e: if up > l - 4.0 { 0.7 } else { 0.1 }, ..px(ramp(&[0xb3365e, 0xe2596f, 0xff9079, 0xffc7a0], up / l, x, y), 0.6) };
                    }
                }
            }
            q
        }
        tx::SEC => blades(x, y, 9, 851, &[0x7a5a38, 0x94714a, 0xb08c60], 8.0, 24.0, 0.9, 26.0),
        tx::AIG_C => {
            let k = x % 8;
            let g = [0.15, 0.4, 0.65, 0.8, 0.8, 0.6, 0.4, 0.1][k as usize];
            if k == 4 && y % 6 == (x / 8) * 2 % 6 {
                return px(rgb(0xfff3d6), 1.2);
            }
            px(ramp(&[0x2b6b5c, 0x3a8570, 0x509f83, 0x74b998], g + 0.2 * (nz - 0.5), x, y), g)
        }
        tx::AIG_H => {
            let d = disc(x, y, 16.0, 16.0, 16.0, 16.0);
            let a = ((y as f32 - 15.5).atan2(x as f32 - 15.5) * 8.0).sin();
            px(if d < 0.1 { rgb(0xf26d85) } else { ramp(&[0x3a8570, 0x509f83, 0x74b998], 0.5 + 0.4 * a - 0.2 * d, x, y) }, 0.5 + 0.3 * a)
        }
        tx::LIANE => {
            let mut q = NONE;
            let (fx, fy) = (x as f32 + 0.5, y as f32);
            for (cx, len, ph) in [(8.0f32, 32.0f32, 0.0f32), (16.0, 32.0, 2.0), (23.5, 32.0, 4.1)] {
                let c = cx + (fy * std::f32::consts::TAU / 32.0 + ph).sin() * 1.6;
                if (fx - c).abs() < 0.9 && fy < len { q = px(ramp(&[0x1d5a44, 0x2f8a5c, 0x57b87a], 0.5, x, y), 0.4); }
                for (by, s) in [(5.0 + ph * 1.5, 1.0f32), (16.0 + ph, -1.0), (26.0 - ph, 1.0)] {
                    let d = ((fx - c - s * 2.4) / 2.0).hypot((fy - by) / 2.3);
                    if d < 1.0 { q = Px { e: 0.55, ..px(ramp(&[0xe08a3a, 0xffc45a, 0xfff0b8], 1.0 - d, x, y), 0.6) }; }
                    let l = ((fx - c + s * 2.6) / 2.6).hypot((fy - by - 3.0) / 1.2);
                    if l < 1.0 { q = px(ramp(&[0x2f8a5c, 0x57b87a, 0x8fdc9a], 1.0 - l, x, y), 0.5); }
                }
            }
            q
        }
        tx::MOUSSE_H | tx::MOUSSE_C => {
            let f = fb(961, x, y, 5);
            let edge = 9.0 + 5.0 * fb(963, x, 0, 6) + 3.0 * ((x * 7 % 5) as f32 / 5.0);
            if t == tx::MOUSSE_C && y as f32 > edge { return paint(tx::ARDOISE, x, y); }
            let g = px(ramp(&[0x123c42, 0x1c5e60, 0x2c8480, 0x52ac9c], f * 0.8 + nz * 0.35, x, y), f);
            if r(965, x, y) > 0.985 { Px { e: 0.8, ..px(rgb(0xc8ffd0), 0.6) } } else { g }
        }
        tx::MAGMA => {
            let (a, b, id) = vor(971, x, y, 4);
            let k = b - a;
            if k < 0.16 { Px { e: 1.0 - k * 2.0, ..px(ramp(&[0xffe08a, 0xff9a30, 0xe0481a], k * 6.0, x, y), 0.1) } }
            else { Px { e: 0.05, ..px(ramp(&[0x1c1318, 0x33222a, 0x4d343a], unit(id) * 0.5 + nz * 0.4 + k * 0.3, x, y), 0.6 + unit(id) * 0.3) } }
        }
        tx::VITRAIL_R..=tx::VITRAIL_A => {
            // plombs : un cadre, un losange, un cercle ; chaque verre a sa nuance
            let (dx, dy) = ((x as f32 - 15.5).abs(), (y as f32 - 15.5).abs());
            let (d, l) = (dx.hypot(dy), dx + dy);
            let plomb = x == 0 || y == 0 || x == 31 || y == 31 || (d - 6.5).abs() < 0.75 || ((l - 15.5).abs() < 0.8) || (d > 6.5 && l < 15.5 && (dx < 0.6 || dy < 0.6));
            if plomb { return Px { a: 1.0, s: 0.6, ..px(ramp(&[0x23262e, 0x3a3f4a, 0x565d6a], 0.3 + 0.5 * nz, x, y), 0.9) }; }
            let q = (x > 15) as u32 + 2 * (y > 15) as u32;
            let z = if d < 6.5 { 9 } else if l < 15.5 { q } else { 4 + q };
            let pal: [u32; 4] = [[0xb3122a, 0xe02f3a, 0xf5643f, 0xffb45a], [0x1f8a3e, 0x3fb84f, 0x86d65a, 0xe6f08a], [0x1846b0, 0x2f7be0, 0x58b8f2, 0xc6f2ff]][(t - tx::VITRAIL_R) as usize];
            let k = if z == 9 { 0.95 } else if z < 4 { 0.42 + 0.2 * unit(hash2(1301, z as i32, 0)) } else { 0.08 + 0.3 * unit(hash2(1302, z as i32, 1)) };
            Px { a: 0.34, s: 0.95, ..px(ramp(&pal, k + 0.10 * fb(1303, x, y, 5), x, y), 0.45) }
        }
        tx::CARILLON => {
            let dx = (x as f32 - 15.5).abs();
            let bois = px(ramp(&[0x5b3a26, 0x7a5136, 0x966a47, 0xb08560], 0.4 + 0.4 * fb(1320, x, y / 4, 6), x, y), 0.4);
            if y < 3 || y > 28 || dx > 13.0 { return bois; }
            // trois tubes de longueurs inégales
            for (c, bas) in [(7.0f32, 25), (15.5, 20), (24.0, 15)] {
                let d = (x as f32 - c).abs();
                if d < 2.6 && y < bas { return Px { s: 0.9, ..px(ramp(&[0x7a5526, 0xc99a48, 0xffe9ae], 1.0 - d / 3.2 + 0.1 * nz, x, y), 0.8) }; }
            }
            px(ramp(&[0x141a33, 0x1d2647, 0x28345c], fb(1321, x, y, 5), x, y), 0.2)
        }
        tx::EQ_X..=tx::EQ_C => {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let bois = |k: f32| px(ramp(&[0x4a2f1f, 0x6d4830, 0x8a6040, 0xa87c55], k, x, y), 0.5);
            let laiton = |k: f32| Px { s: 0.8, ..px(ramp(&[0x7a5526, 0xb98a3e, 0xe2b862, 0xffe6a8], k, x, y), 0.8) };
            let grain = 0.35 + 0.4 * fb(1310, x, y / 4, 6);
            if dx.abs().max(dy.abs()) > 13.4 { return laiton(0.4 + 0.4 * nz); }
            if t == tx::EQ_C {
                // règle graduée et compas
                if dy > 6.0 && dy < 10.0 { return if x % 4 == 1 && dy < 8.6 { px(rgb(0x3a2a1c), 0.3) } else { laiton(0.65) }; }
                let l = (dy + 11.0) * 0.45;
                if dy > -11.0 && dy < 4.0 && (dx.abs() - l).abs() < 1.1 { return laiton(0.8); }
                return bois(grain);
            }
            // la ligne qui luit est le plan du reflet
            let (sur_z, sur_x) = (t != tx::EQ_Z && dx.abs() < 1.0, t != tx::EQ_X && dy.abs() < 1.0);
            if sur_z || sur_x { return Px { e: 0.75, s: 0.6, ..px(rgb(0x8fd0ff), 0.3) }; }
            let d = dx.hypot(dy);
            if (d - 9.0).abs() < 0.8 { return laiton(0.6); }
            // demi-motif et son reflet
            let (u, v) = (dx.abs(), dy.abs());
            let motif = match t { tx::EQ_X => (u - 5.0).abs() + (dy - 1.0).abs() < 2.6, tx::EQ_Z => (v - 5.0).abs() + (dx - 1.0).abs() < 2.6, _ => (u - 4.5).abs() + (v - 4.5).abs() < 2.2 };
            if motif { laiton(0.85) } else { bois(grain) }
        }
        tx::MIROIR => {
            let b = x.min(y).min(31 - x).min(31 - y);
            if b < 3 { Px { s: 0.8, ..px(ramp(&[0x7a5526, 0xb98a3e, 0xe2b862, 0xffe6a8], if b == 1 { 0.75 } else { 0.35 } + 0.2 * nz, x, y), if b == 1 { 0.9 } else { 0.5 }) } }
            else { let k = ((x + y) % 32) as f32 / 32.0; Px { s: 1.0, ..px(ramp(&[0xa9bcc6, 0xcfdde2, 0xf2fafa], 0.4 + 0.5 * (k * 6.283).sin().abs(), x, y), 0.5) } }
        }
        tx::CORAIL_R..=tx::CORAIL_A => {
            // polypes serrés : un anneau clair, un cœur qui luit
            let (a, b, id) = vor(1201 + t as u32, x, y, 7);
            let k = b - a;
            let pal = [[0x8c2f5c, 0xc9517c, 0xef86a0, 0xffd0cf], [0xa05a1e, 0xd98a34, 0xf4bd5a, 0xfff0b8], [0x1f5f8c, 0x2f93b4, 0x62cbd0, 0xd4fbf0]][(t - tx::CORAIL_R) as usize];
            let c = (1.0 - a * 1.9).clamp(0.0, 1.0);
            Px { e: if a < 0.13 { 0.26 } else { 0.03 }, s: 0.4, ..px(mul(ramp(&pal, 0.22 + 0.42 * c * c + 0.22 * unit(id), x, y), 0.62 + 0.38 * (k * 4.0).min(1.0)), 0.3 + 0.7 * c) }
        }
        tx::EVENT_H | tx::EVENT_C => {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let edge = dx.abs().max(dy.abs());
            let brass = |k: f32| px(ramp(&[0x7a5526, 0xb98a3e, 0xe2b862, 0xffe6a8], k, x, y), 0.8);
            if edge > 13.2 { Px { s: 0.8, ..brass(0.35 + 0.4 * fb(1210, x, y, 5)) } }
            else if t == tx::EVENT_H {
                let d = dx.hypot(dy);
                if d < 9.0 && (d as i32 % 3 != 0) { Px { e: 0.8, s: 0.6, ..px(ramp(&[0x1f8f96, 0x5fe0d6, 0xdcfff6], 1.0 - d / 10.0, x, y), 0.2) } }
                else { Px { s: 0.8, ..brass(0.25 + 0.3 * fb(1211, x, y, 5)) } }
            } else if (y as i32 - 8) % 6 < 2 && dx.abs() < 9.0 { Px { e: 0.35, ..px(ramp(&[0x12444c, 0x2f9aa0], 0.7, x, y), 0.1) } }
            else { px(ramp(&[0x274a52, 0x35626a, 0x4a7f84], fb(1212, x, y, 4), x, y), 0.6) }
        }
        tx::AMETHE => {
            let (a, b, id) = vor(981, x, y, 5);
            let k = b - a;
            Px { e: 0.02 + 0.10 * unit(id) * (1.0 - a), s: 0.9, ..px(ramp(&[0x2a1a52, 0x47307f, 0x6a4db0, 0x9b82dc], if k < 0.05 { 0.85 } else { unit(id) * 0.6 + 0.2 * (1.0 - a) }, x, y), 0.4 + unit(id) * 0.5) }
        }
        tx::STALAC | tx::STALAG => {
            let mut q = NONE;
            let up = if t == tx::STALAC { y as f32 } else { 31.0 - y as f32 };
            for (cx, len, w) in [(15.5f32, 31.0f32, 5.5f32), (6.5, 17.0, 3.2), (25.0, 21.0, 3.6)] {
                let ww = w * (1.0 - up / len).max(0.0).powf(0.8) + 0.4 * ((up * 0.9).sin());
                let d = x as f32 + 0.5 - cx;
                if up < len && d.abs() < ww { q = px(ramp(&[0x3c4152, 0x5a6172, 0x808898, 0xa4acb8], 0.55 - d / ww.max(1.0) * 0.4 + nz * 0.3 - if (up as i32) % 6 == 0 { 0.15 } else { 0.0 }, x, y), 0.5); }
            }
            q
        }
        tx::CRISTAL => {
            let mut q = NONE;
            for &(cx, len, lean, w) in &[(15.0f32, 27.0f32, 0.05f32, 3.6f32), (9.0, 17.0, -0.28, 2.8), (22.0, 20.0, 0.26, 3.0), (26.0, 10.0, 0.45, 2.0)] {
                let up = 31.0 - y as f32;
                if up < len {
                    let c = cx + lean * up;
                    let ww = w * ((len - up) / 6.0).min(1.0);
                    let d = x as f32 + 0.5 - c;
                    if d.abs() < ww {
                        let t = if d < -ww * 0.2 { 0.85 } else if d < ww * 0.4 { 0.5 } else { 0.2 };
                        q = Px { e: 0.55, s: 0.9, ..px(ramp(&[0x5a35a8, 0x8a5fe0, 0xb794ff, 0xe8d9ff], t + up / 90.0, x, y), 0.7) };
                    }
                }
            }
            q
        }
        tx::LABOUR => {
            let k = (y % 8) as f32;
            px(ramp(&[0x38231b, 0x4a2f24, 0x5c3d2f, 0x70503d], if k < 3.0 { 0.1 } else { 0.4 + 0.08 * k } + 0.25 * nz, x, y), if k < 3.0 { 0.1 } else { 0.7 })
        }
        85..=88 => {
            let s = (t - 85) as f32;
            let p: &[u32] = if t == 88 { &[0xa9782c, 0xd09c3c, 0xecbf57, 0xffe08c] } else { &[0x3f7a35, 0x5d9a43, 0x86b957] };
            let top = 8.0 + s * 7.0;
            let mut q = blades(x, y, 8, 861, p, top * 0.7, top, 1.2, 5.0);
            if t == 88 {
                for i in 0..6 {
                    let cx = 4.0 + i as f32 * 4.8;
                    let ty = 3 + (i * 7) % 5;
                    if (x as f32 + 0.5 - cx).abs() < 1.8 && (ty..ty + 9).contains(&y) && (x + y) % 3 != 0 {
                        q = px(ramp(p, 0.5 + 0.5 * nz, x, y), 0.9);
                    }
                }
            }
            q
        }
        tx::LENT_F | tx::LENT_ON | tx::LENT_DOS | tx::LENT_C => {
            // boîtier d'ardoise serti de laiton, verre bombé
            let (ex, ey) = (x.min(31 - x), y.min(31 - y));
            let edge = ex.min(ey);
            let mut q = px(ramp(&[0x232a3d, 0x2f3850, 0x3d4866], 0.5 + 0.35 * vn(811, x as f32, y as f32, 6, 6), x, y), 0.6);
            if edge < 2 { q = Px { s: 0.7, ..px(rgb(if edge == 0 { 0x9a6d36 } else { 0xe0b566 }), 1.4) }; }
            else if edge == 2 { q = px(rgb(0x181d2c), 0.3); }
            else if ex < 6 && ey < 6 && ex > 3 && ey > 3 { q = Px { s: 0.7, ..px(rgb(0xc9984a), 1.2) }; }
            else if t == tx::LENT_C && (14..18).contains(&y) { q = Px { s: 0.7, ..px(rgb(if y == 14 { 0xf0cd84 } else { 0xb98a3e }), 1.0) }; }
            let d = disc(x, y, 16.0, 16.0, 1.0, 1.0).sqrt();
            let r = if t == tx::LENT_DOS { 7.0 } else { 11.5 };
            if t != tx::LENT_C && d < r + 1.6 {
                q = if d > r { Px { s: 0.7, ..px(rgb(if y < 12 { 0xf0cd84 } else { 0xb98a3e }), 1.2) } } else {
                    let g = 1.0 - d / r + if (x - 11).pow(2) + (y - 10).pow(2) < 7 { 0.5 } else { 0.0 };
                    // anneaux de Fresnel
                    let ring = if (d * 0.9) as i32 % 3 == 0 { -0.12 } else { 0.0 };
                    match t {
                        tx::LENT_ON => Px { e: 1.0, s: 0.9, ..px(ramp(&[0xffb84a, 0xffe08c, 0xfffaf0], g + ring + 0.2, x, y), 0.8) },
                        tx::LENT_DOS => Px { s: 0.9, ..px(ramp(&[0x1c3a44, 0x2f6a74, 0x7fc8c4], g + ring, x, y), 0.6) },
                        _ => Px { s: 0.95, ..px(ramp(&[0x24505c, 0x4a96a0, 0xb8ece4], g + ring, x, y), 0.8) },
                    }
                };
            }
            q
        }
        tx::VEIL_ON | tx::VEIL_OFF => {
            let on = t == tx::VEIL_ON;
            let edge = x < 3 || y < 3 || x > 28 || y > 28;
            if edge { px(ramp(&[0x2c3550, 0x46527a, 0x7382ac], 0.5 + 0.4 * vn(821, x as f32, y as f32, 5, 5), x, y), 1.2) }
            else {
                // croissant de lune dans un verre de nuit
                let moon = disc(x, y, 15.5, 16.0, 9.0, 9.0) < 1.0 && disc(x, y, 19.5, 13.5, 8.0, 8.0) > 1.0;
                let star = (x * 7 + y * 13) % 61 == 0;
                if moon || star { Px { e: if on { 1.0 } else { 0.0 }, s: 0.8, ..px(rgb(if on { 0xeafcff } else { 0x9fb2d6 }), 0.8) } }
                else { Px { e: if on { 0.55 } else { 0.0 }, s: 0.8, ..px(ramp(if on { &[0x2f6fb0, 0x58a8dc, 0x8fd8f0] } else { &[0x141b34, 0x1e2848, 0x2c3a62] }, 0.4 + 0.5 * vn(822, x as f32, y as f32, 8, 8), x, y), 0.5) } }
            }
        }
        tx::BRAISE => {
            let (fx, fy) = (x as f32 - 15.5, y as f32 - 15.5);
            let star = 1.0 / (0.12 + (fx * fy).abs() * 0.09 + (fx * fx + fy * fy) * 0.012);
            if star > 2.0 { Px { e: 1.0, ..px(ramp(&[0xff9a3a, 0xffd76a, 0xfff6cc], (star - 2.0) * 0.25, x, y), 0.4) } } else { NONE }
        }
        tx::AUBE => {
            let (fx, fy) = (x as f32 - 15.5, y as f32 - 15.5);
            let d = fx.hypot(fy);
            let a = fy.atan2(fx);
            let edge = x < 2 || y < 2 || x > 29 || y > 29;
            if edge { Px { s: 0.8, ..px(rgb(if (x + y) % 5 == 0 { 0xfff0c0 } else { 0xe0b566 }), 1.2) } }
            else {
                let ray = (a * 8.0).cos() * 0.5 + 0.5;
                let k = 1.0 - d / 21.0 + if d > 7.0 { ray * 0.28 } else { 0.35 };
                Px { e: 0.7 + 0.3 * k.clamp(0.0, 1.0), s: 0.8, ..px(ramp(&[0xe0567a, 0xff8f5a, 0xffc86a, 0xfff6d0], k, x, y), 0.4) }
            }
        }
        tx::COEUR => {
            let d = disc(x, y, 16.0, 16.0, 10.0, 10.0);
            if d < 1.0 {
                let a = (y as f32 - 15.5).atan2(x as f32 - 15.5);
                let sw = ((a * 3.0 + d.sqrt() * 5.0).sin() * 0.5 + 0.5) * (1.0 - d * 0.5);
                Px { e: 0.6 + 0.4 * sw, s: 0.9, ..px(ramp(&[0x1f8fb0, 0x4ac8dc, 0x9ff0f2, 0xf0ffff], sw, x, y), 0.3) }
            } else if d < 1.35 {
                Px { s: 0.8, ..px(rgb(0xf0cf86), 1.2) }
            } else {
                Px { s: 0.6, ..px(ramp(&[0x7a5428, 0x9a6d36, 0xb98748], 0.6 * fb(871, x, y, 4) + 0.3 * nz + if x < 2 || y < 2 || x > 29 || y > 29 { -0.3 } else { 0.1 }, x, y), 0.8) }
            }
        }
        tx::SOCLE => px(ramp(&[0x0c0d14, 0x161824, 0x222536, 0x31354a], fb(881, x, y, 5), x, y), fb(881, x, y, 5)),
        tx::FOYER_H | tx::FOYER_C | tx::FOYER_ON => {
            let frame = x < 4 || y < 4 || x > 27 || y > 27;
            if frame || (t == tx::FOYER_H && disc(x, y, 16.0, 16.0, 9.0, 9.0) > 1.0) {
                let edge = x == 0 || y == 0 || x == 31 || y == 31 || (x == 3 || y == 3 || x == 28 || y == 28);
                Px { s: 0.8, ..px(ramp(&[0x6a4420, 0xa8762f, 0xd9a441, 0xf6d587], 0.5 * fb(951, x, y, 4) + 0.35 + if edge { -0.3 } else { 0.0 }, x, y), 1.0) }
            } else {
                let on = t == tx::FOYER_ON;
                let d = ((x as f32 - 15.5).powi(2) + (y as f32 - 15.5).powi(2)).sqrt();
                let ring = ((d * 0.9).sin() * 0.5 + 0.5) * 0.6 + if (x + y) % 9 == 0 || (x - y).rem_euclid(9) == 0 { 0.35 } else { 0.0 };
                if on { Px { e: 1.0, ..px(ramp(&[0xffb84a, 0xffe08c, 0xfff8dc], 1.0 - d / 16.0 + ring * 0.3, x, y), 0.3) } } else { Px { s: 0.95, ..px(ramp(&[0x1c2438, 0x2f3d58, 0x587090, 0x9fb6cc], ring * 0.8, x, y), 0.4) } }
            }
        }
        tx::FEU => {
            let up = (31 - y) as f32 / 31.0;
            let w = (1.0 - up).powf(0.6) * (0.5 + 0.7 * vn(891, x as f32, y as f32, 6, 5));
            let d = (x as f32 - 15.5).abs() / 15.5;
            if d < w { Px { e: 1.0, ..px(ramp(&[0xff5a1f, 0xff9a33, 0xffd76a, 0xfff6cc], (w - d) * 1.6, x, y), 0.5) } } else { NONE }
        }
        t if (tx::FISSURE..tx::FISSURE + 8).contains(&t) => {
            // stades de destruction : réseau de fissures qui s'étend depuis le centre
            let s = (t - tx::FISSURE + 1) as f32 / 8.0;
            let (a, b, _) = vor(901, x, y, 5);
            let d = disc(x, y, 16.0, 16.0, 16.0, 16.0).sqrt();
            if b - a < 0.05 + 0.09 * s && d < 0.25 + s * 1.2 {
                Px { a: 0.55 + 0.3 * s, ..px([0.05, 0.04, 0.07], 0.0) }
            } else {
                NONE
            }
        }
        _ => px(if (x / 8 + y / 8) % 2 == 0 { [1.0, 0.0, 1.0] } else { [0.0; 3] }, 0.5),
    }
}

pub struct Mips {
    /// par couche puis par niveau
    pub levels: Vec<Vec<Vec<u8>>>,
}
fn cutout(t: u16) -> bool {
    matches!(t, 22..=29 | tx::TORCHE | tx::ECHELLE | tx::HERBES..=tx::SEC | tx::FOUGERE | tx::CRISTAL | 85..=88 | tx::FEU)
}

fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}
fn downsample(src: &[[f32; 4]], n: usize, weight_alpha: bool) -> Vec<[f32; 4]> {
    let m = n / 2;
    let mut out = vec![[0.0; 4]; m * m];
    for y in 0..m {
        for x in 0..m {
            let mut acc = [0.0f32; 4];
            let mut wsum = 0.0;
            for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let p = src[(y * 2 + j) * n + x * 2 + i];
                let w = if weight_alpha { p[3] + 0.001 } else { 1.0 };
                for k in 0..3 {
                    acc[k] += p[k] * w;
                }
                acc[3] += p[3] * 0.25;
                wsum += w;
            }
            for k in 0..3 {
                acc[k] /= wsum;
            }
            out[y * m + x] = acc;
        }
    }
    out
}

/// (albédo+alpha, normale.xy + émission + lustre), toutes couches et tous niveaux de mip.
pub fn build() -> (Mips, Mips) {
    let mut a = Mips { levels: vec![] };
    let mut b = Mips { levels: vec![] };
    for t in 0..tx::COUNT {
        let p: Vec<Px> = (0..N * N).map(|i| paint(t, i % N, i / N)).collect();
        let at = |x: i32, y: i32| p[(y.rem_euclid(N) * N + x.rem_euclid(N)) as usize].h;
        let cut = cutout(t);
        let mut la: Vec<[f32; 4]> = p.iter().map(|q| [q.c[0], q.c[1], q.c[2], q.a]).collect();
        let mut lb: Vec<[f32; 4]> = (0..N * N)
            .map(|i| {
                let (x, y) = (i % N, i / N);
                let k = if cut { 0.0 } else { 0.55 };
                let nx = (at(x - 1, y) - at(x + 1, y)) * k;
                let ny = (at(x, y - 1) - at(x, y + 1)) * k;
                let l = (nx * nx + ny * ny + 1.0).sqrt();
                let q = &p[i as usize];
                [nx / l * 0.5 + 0.5, ny / l * 0.5 + 0.5, q.e, q.s]
            })
            .collect();
        let (mut va, mut vb) = (vec![], vec![]);
        let mut n = N as usize;
        let cov0 = la.iter().filter(|p| p[3] > 0.5).count() as f32 / la.len() as f32;
        loop {
            // conserve la couverture alpha du feuillage dans les mips
            let mut scale = 1.0;
            if cut && n < N as usize {
                for i in 0..12 {
                    let s = 1.0 + i as f32 * 0.18;
                    scale = s;
                    if la.iter().filter(|p| p[3] * s > 0.5).count() as f32 / la.len() as f32 >= cov0 {
                        break;
                    }
                }
            }
            va.push(la.iter().flat_map(|p| [to_u8(p[0]), to_u8(p[1]), to_u8(p[2]), to_u8(p[3] * scale)]).collect());
            vb.push(lb.iter().flat_map(|p| p.map(to_u8)).collect());
            if n == 1 {
                break;
            }
            la = downsample(&la, n, cut);
            lb = downsample(&lb, n, false);
            n /= 2;
        }
        a.levels.push(va);
        b.levels.push(vb);
    }
    (a, b)
}

/// Texel d'une texture en sRGB (icônes et particules), depuis un cache.
pub fn texel(t: u16, x: i32, y: i32) -> [f32; 4] {
    static C: std::sync::OnceLock<Vec<[f32; 4]>> = std::sync::OnceLock::new();
    let c = C.get_or_init(|| {
        (0..tx::COUNT).flat_map(|t| (0..N * N).map(move |i| { let p = paint(t, i % N, i / N); [p.c[0], p.c[1], p.c[2], p.a] })).collect()
    });
    c[(t.min(tx::COUNT - 1) as i32 * N * N + y.rem_euclid(N) * N + x.rem_euclid(N)) as usize]
}
