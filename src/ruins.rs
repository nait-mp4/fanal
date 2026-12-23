//! Vestiges des Veilleurs : phares éteints, caveaux scellés d'ombre, autels des îles.
use crate::blocks::*;
use crate::gen::{Gen, Painter, CS, SEA};
use crate::items::{self as it, Stack};
use crate::noise::{n3, hash3, Rng};
use std::collections::HashMap;
use std::sync::Mutex;

/// Maille des phares, en blocs.
const P: i32 = 420;
const V: i32 = 112;
pub const HAUT: i32 = 26;
type Site = Option<[i32; 3]>;
static CACHE: Mutex<Option<HashMap<(u32, u8, i32, i32), Site>>> = Mutex::new(None);

fn cached(k: (u32, u8, i32, i32), f: impl FnOnce() -> Site) -> Site {
    if let Some(v) = CACHE.lock().unwrap().get_or_insert_with(HashMap::new).get(&k) {
        return *v;
    }
    let v = f();
    CACHE.lock().unwrap().get_or_insert_with(HashMap::new).insert(k, v);
    v
}
/// Altitude du sol si l'endroit convient à une construction de rayon `r`.
fn site(g: &Gen, x: i32, z: i32, r: i32, slope: f32, lo: f32, hi: f32) -> Option<f32> {
    let c = g.surf(x, z);
    if c.isle.is_some() || c.h < lo || c.h > hi {
        return None;
    }
    let (mut a, mut b) = (c.h, c.h);
    for i in 0..8 {
        let t = i as f32 * 0.785;
        let s = g.surf(x + (t.cos() * r as f32) as i32, z + (t.sin() * r as f32) as i32);
        a = a.min(s.h);
        b = b.max(s.h);
    }
    (b - a <= slope && a > SEA as f32 + 1.0).then_some(c.h)
}
/// Premier phare : à portée de marche du départ, pour que l'histoire commence tout de suite.
pub fn first(g: &Gen) -> [i32; 3] {
    cached((g.seed, 0, 0, 0), || {
        let (sx, sz) = g.spawn();
        let mut best = (f32::MIN, [sx + 90, SEA + 6, sz]);
        for ring in 0..5 {
            for i in 0..20 {
                let a = i as f32 * 0.314 + ring as f32 * 0.1;
                let r = 74.0 + ring as f32 * 13.0;
                let (x, z) = (sx + (a.cos() * r) as i32, sz + (a.sin() * r) as i32);
                if let Some(h) = site(g, x, z, 7, 7.0, SEA as f32 + 4.0, 150.0) {
                    let v = h * 0.12 - ring as f32 * 0.6;
                    if v > best.0 { best = (v, [x, h.round() as i32, z]); }
                }
            }
        }
        Some(best.1)
    }).unwrap()
}
fn phare_of(g: &Gen, cx: i32, cz: i32) -> Site {
    cached((g.seed, 1, cx, cz), || {
        let f = first(g);
        let mut best: Option<(f32, [i32; 3])> = None;
        for i in 0..14 {
            let h = hash3(g.seed ^ 0xFA4, cx, i, cz);
            let (x, z) = (cx * P + 105 + (h & 0xFFFF) as i32 % (P - 210), cz * P + 105 + (h >> 16) as i32 % (P - 210));
            if (x - f[0]).pow(2) + (z - f[2]).pow(2) < 230 * 230 {
                continue;
            }
            if let Some(v) = site(g, x, z, 7, 8.0, SEA as f32 + 3.0, 165.0) {
                if best.map_or(true, |b| v > b.0) { best = Some((v, [x, v.round() as i32, z])); }
            }
        }
        best.map(|b| b.1)
    })
}
/// Phares dont la base est à moins de `r` blocs.
pub fn phares(g: &Gen, x: i32, z: i32, r: i32) -> Vec<[i32; 3]> {
    let mut v = vec![first(g)];
    for cz in (z - r).div_euclid(P)..=(z + r).div_euclid(P) {
        for cx in (x - r).div_euclid(P)..=(x + r).div_euclid(P) {
            v.extend(phare_of(g, cx, cz));
        }
    }
    v.retain(|p| (p[0] - x).abs() <= r && (p[2] - z).abs() <= r);
    v
}
/// Position du foyer d'un phare.
pub fn foyer(p: [i32; 3]) -> [i32; 3] {
    [p[0], p[1] + HAUT + 1, p[2]]
}
pub fn nom(p: [i32; 3]) -> String {
    let h = hash3(0x0F0A, p[0], p[1], p[2]);
    let a = ["Or", "Bel", "Sar", "Mor", "Ys", "Val", "Ker", "Lan", "Tré", "Aub", "Cen", "Fol"][(h % 12) as usize];
    let b = ["va", "li", "mé", "do", "ra", "ne", "gui", "so"][(h >> 5) as usize % 8];
    let c = ["ne", "lec", "ran", "dre", "mont", "lie", "ques", "gard", "zel"][(h >> 9) as usize % 9];
    format!("{a}{b}{c}")
}
fn caveau_of(g: &Gen, cx: i32, cz: i32) -> Site {
    cached((g.seed, 2, cx, cz), || {
        let h = hash3(g.seed ^ 0xCA7, cx, 5, cz);
        if h % 100 > 62 { return None; }
        let f = first(g);
        for i in 0..4 {
            let h = hash3(g.seed ^ 0xCA8, cx, i, cz);
            let (x, z) = (cx * V + 14 + (h & 0xFFFF) as i32 % (V - 28), cz * V + 14 + (h >> 16) as i32 % (V - 28));
            if (x - f[0]).abs() < 22 && (z - f[2]).abs() < 22 { continue; }
            if let Some(v) = site(g, x, z, 5, 3.0, SEA as f32 + 4.0, 150.0) { return Some([x, v.round() as i32, z]); }
        }
        None
    })
}
fn autel_of(g: &Gen, cx: i32, cz: i32) -> Site {
    cached((g.seed, 3, cx, cz), || {
        let mut best: Option<(f32, [i32; 3])> = None;
        for i in 0..36 {
            let (x, z) = (cx * 96 + (i % 6) * 16 + 8, cz * 96 + (i / 6) * 16 + 8);
            if let Some((lo, hi)) = g.surf(x, z).isle {
                let t = hi - lo;
                if t > 9.0 && best.map_or(true, |b| t > b.0) { best = Some((t, [x, hi.round() as i32, z])); }
            }
        }
        best.map(|b| b.1)
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lieu {
    Caveau,
    Autel,
    Hameau,
    Epave,
    Temple,
}
const HM: i32 = 330;
const EP: i32 = 400;
fn hameau_of(g: &Gen, cx: i32, cz: i32) -> Site {
    cached((g.seed, 4, cx, cz), || {
        if hash3(g.seed ^ 0x4A3, cx, 5, cz) % 100 > 74 { return None; }
        let f = first(g);
        for i in 0..10 {
            let h = hash3(g.seed ^ 0x4A4, cx, i, cz);
            let (x, z) = (cx * HM + 30 + (h & 0xFFFF) as i32 % (HM - 60), cz * HM + 30 + (h >> 16) as i32 % (HM - 60));
            if (x - f[0]).abs() < 44 && (z - f[2]).abs() < 44 { continue; }
            let b = g.surf(x, z).biome;
            if matches!(b, crate::gen::Biome::Pics | crate::gen::Biome::Ocean) { continue; }
            if let Some(v) = site(g, x, z, 14, 7.0, SEA as f32 + 2.0, 140.0) { return Some([x, v.round() as i32, z]); }
        }
        None
    })
}
/// La première épave gît à quelques minutes de marche : on peut voler dès le premier soir.
fn epave_first(g: &Gen) -> Site {
    cached((g.seed, 5, 0, 0), || {
        let (sx, sz) = g.spawn();
        let f = first(g);
        for ring in 0..9 {
            for i in 0..18 {
                let a = i as f32 * 0.349 + ring as f32 * 0.13;
                let r = 105.0 + ring as f32 * 18.0;
                let (x, z) = (sx + (a.cos() * r) as i32, sz + (a.sin() * r) as i32);
                if (x - f[0]).abs() < 34 && (z - f[2]).abs() < 34 { continue; }
                if let Some(h) = site(g, x, z, 9, 2.6, SEA as f32 + 1.0, 130.0) { return Some([x, h.round() as i32, z]); }
            }
        }
        None
    })
}
fn epave_of(g: &Gen, cx: i32, cz: i32) -> Site {
    cached((g.seed, 6, cx, cz), || {
        if hash3(g.seed ^ 0xE9A, cx, 5, cz) % 100 > 55 { return None; }
        let (sx, sz) = g.spawn();
        for i in 0..12 {
            let h = hash3(g.seed ^ 0xE9B, cx, i, cz);
            let (x, z) = (cx * EP + 20 + (h & 0xFFFF) as i32 % (EP - 40), cz * EP + 20 + (h >> 16) as i32 % (EP - 40));
            if (x - sx).abs() < 280 && (z - sz).abs() < 280 { continue; }
            if let Some(v) = site(g, x, z, 9, 3.0, SEA as f32 + 1.0, 130.0) { return Some([x, v.round() as i32, z]); }
        }
        None
    })
}
pub fn epaves(g: &Gen, x: i32, z: i32, r: i32) -> Vec<[i32; 3]> {
    let (cx, cz) = (x.div_euclid(EP), z.div_euclid(EP));
    epave_first(g).into_iter().chain((-r..=r).flat_map(|j| (-r..=r).map(move |i| (i, j))).filter_map(|(i, j)| epave_of(g, cx + i, cz + j))).collect()
}
/// Lieux remarquables proches, pour le carnet.
pub fn lieux(g: &Gen, x: i32, z: i32) -> Vec<([i32; 3], Lieu)> {
    let mut v = vec![];
    let mut cells = |m: i32, k: Lieu, f: &dyn Fn(i32, i32) -> Site| {
        for cz in (z - 40).div_euclid(m)..=(z + 40).div_euclid(m) {
            for cx in (x - 40).div_euclid(m)..=(x + 40).div_euclid(m) {
                if let Some(c) = f(cx, cz) { if (c[0] - x).abs() < 40 && (c[2] - z).abs() < 40 { v.push((c, k)); } }
            }
        }
    };
    cells(V, Lieu::Caveau, &|a, b| caveau_of(g, a, b));
    cells(96, Lieu::Autel, &|a, b| autel_of(g, a, b));
    cells(HM, Lieu::Hameau, &|a, b| hameau_of(g, a, b));
    cells(TP, Lieu::Temple, &|a, b| temple_of(g, a, b));
    cells(EP, Lieu::Epave, &|a, b| epave_of(g, a, b));
    if let Some(c) = epave_first(g) { if (c[0] - x).abs() < 40 && (c[2] - z).abs() < 40 { v.push((c, Lieu::Epave)); } }
    v
}
/// Terrain gardé sans arbres : autour des nefs échouées et des maisons.
pub fn bare(g: &Gen, x: i32, z: i32) -> bool {
    let near = |c: Site, r: i32| c.map_or(false, |c| (c[0] - x).pow(2) + (c[2] - z).pow(2) < r * r);
    near(epave_first(g), 15) || near(epave_of(g, x.div_euclid(EP), z.div_euclid(EP)), 15) || near(hameau_of(g, x.div_euclid(HM), z.div_euclid(HM)), 21)
}
fn epave(g: &Gen, p: &mut Painter, c: [i32; 3]) {
    let [x0, y0, z0] = c;
    let salt = hash3(g.seed ^ 0xE9C, x0, y0, z0);
    let hy = y0 + 3;
    let mut l = crate::nef::esquisse();
    for _ in 0..salt & 3 { l = l.into_iter().map(|(c, s)| (crate::nef::spin(c), crate::nef::turn_state(s))).collect(); }
    // dégage la végétation autour de la coque
    for (q, _) in &l {
        for d in 0..3 { let y = hy + q.y + d; if y > y0 { p.set(x0 + q.x, y, z0 + q.z, AIR); } }
    }
    let mut keep: rustc_hash::FxHashMap<glam::IVec3, State> = Default::default();
    for (q, s) in l {
        let h = hash3(salt, q.x, q.y, q.z) % 100;
        let near = q.x.abs() <= 1 && q.z.abs() <= 1;
        let s = match id(s) {
            COEUR => state(COEUR, 2),
            COFFRE => state(COFFRE, meta(s) & 0x30 | 2),
            LANTERNE => { if h < 60 { continue; } state(LANTERNE, 1) }
            LAINE | LAINE_ROUGE => { if h < 42 { continue; } s }
            PL_SAULE => s,
            _ if near => s,
            _ => { if h < 17 { continue; } s }
        };
        keep.insert(q, s);
    }
    // ce qui ne tient plus au cœur est tombé depuis longtemps
    let mut st = vec![glam::IVec3::ZERO];
    while let Some(q) = st.pop() {
        if let Some(s) = keep.remove(&q) {
            p.set_state(x0 + q.x, hy + q.y, z0 + q.z, s);
            st.extend(crate::game::DIRS.iter().map(|d| q + *d));
        }
    }
}
fn maison(p: &mut Painter, c: [i32; 3], face: i32, salt: u32, neuve: bool) {
    let [x0, y0, z0] = c;
    let (hw, hd) = (2 + (salt & 1) as i32, 2);
    let wood = PL_AUBIER + (salt >> 3 & 3) as u8;
    let log = TRONC_AUBIER + (salt >> 3 & 3) as u8;
    let roof = if salt >> 6 & 1 == 0 { CHAUME } else { TUILE_CUIVRE };
    // u le long du faîte, v vers la porte
    let rot = |u: i32, v: i32| match face { 0 => (u, -v), 1 => (v, u), 2 => (-u, v), _ => (-v, -u) };
    // orientation d'une pente dont le haut regarde -v ou +v
    let up = |plus: bool| { let d = if plus { face } else { face + 2 }; (d & 3) as u8 };
    let worn = |u: i32, y: i32, v: i32, k: u32| !neuve && hash3(salt, u, y, v) % 100 < k;
    for v in -hd - 1..=hd + 1 {
        for u in -hw - 1..=hw + 1 {
            let (dx, dz) = rot(u, v);
            let (x, z) = (x0 + dx, z0 + dz);
            for y in y0 + 1..y0 + 9 { p.set(x, y, z, AIR); }
            let inside = u.abs() <= hw && v.abs() <= hd;
            if inside {
                for y in y0 - 4..y0 { p.set(x, y, z, MOELLON); }
                p.set(x, y0, z, if worn(u, 0, v, 12) { TERRE } else { wood });
                let wall = u.abs() == hw || v.abs() == hd;
                if wall {
                    for k in 1..=3 {
                        let post = u.abs() == hw && v.abs() == hd;
                        let door = v == hd && u == 0 && k < 3;
                        let win = k == 2 && (v == -hd && u == 0 || u.abs() == hw && v == 0);
                        if door || !post && worn(u, k, v, 9 * k as u32) { continue; }
                        p.set(x, y0 + k, z, if post { log } else if win { VERRE } else if k == 1 { MOELLON } else { wood });
                    }
                }
                // pignons
                if u.abs() == hw { for k in 0..hd - v.abs() + 1 { if !worn(u, 9 + k, v, 14) { p.set(x, y0 + 4 + k, z, wood); } } }
            }
            // toit à deux pans
            let k = hd + 1 - v.abs();
            if !worn(u, 20, v, 16) {
                let y = y0 + 3 + k;
                if v == 0 { p.set_state(x, y + 1, z, state(roof, 1)); if u.abs() <= hw { p.set(x, y, z, roof); } }
                else { p.set_state(x, y, z, state(roof, 3 | up(v < 0) << 3)); }
            }
        }
    }
    let mut put = |u: i32, v: i32, s: State| { let (dx, dz) = rot(u, v); p.set_state(x0 + dx, y0 + 1, z0 + dz, s); };
    let look = [2u8, 1, 0, 3][face as usize & 3];
    put(-hw + 1, -hd + 1, state(COFFRE, look << 4 | 7));
    match salt >> 8 & 3 { 0 => put(hw - 1, -hd + 1, ETABLI as u16), 1 => put(hw - 1, -hd + 1, state(FOURNEAU, look << 4)), 2 => put(hw - 1, -hd + 1, state(COUCHE, look << 4)), _ => put(hw - 1, 0, CHAMPI_PETIT as u16) }
    if neuve {
        // la maison achevée reçoit sa porte et sa lanterne
        put(-hw + 1, hd - 1, LANTERNE as u16);
        put(0, hd, state(PORTE, look << 4));
        let (dx, dz) = rot(0, hd);
        p.set_state(x0 + dx, y0 + 2, z0 + dz, state(PORTE, look << 4 | 1));
    }
}
/// Maisons d'un hameau : sol, façade, tirage.
fn maisons(g: &Gen, c: [i32; 3]) -> Vec<([i32; 3], i32, u32)> {
    let [x0, y0, z0] = c;
    let salt = hash3(g.seed ^ 0x4A5, x0, y0, z0);
    let n = 4 + (salt >> 1 & 1) as i32 + (salt >> 2 & 1) as i32;
    (0..n).filter_map(|i| {
        let h = hash3(salt, i, 0, 0);
        let a = i as f32 / n as f32 * std::f32::consts::TAU + (h & 63) as f32 * 0.006;
        let r = 12.5 + (h >> 6 & 3) as f32;
        let (x, z) = (x0 + (a.cos() * r) as i32, z0 + (a.sin() * r) as i32);
        let y = site(g, x, z, 3, 3.6, SEA as f32 + 1.0, 150.0)?;
        let (dx, dz) = (x0 - x, z0 - z);
        let face = if dx.abs() > dz.abs() { if dx > 0 { 1 } else { 3 } } else if dz > 0 { 2 } else { 0 };
        Some(([x, y.round() as i32, z], face, h))
    }).collect()
}
/// Ce qui manque aux maisons d'un hameau, dans l'ordre du chantier : case, ruine, neuf.
pub fn chantier(g: &Gen, c: [i32; 3]) -> Vec<(glam::IVec3, State, State)> {
    let mut l = vec![];
    for (o, face, h) in maisons(g, c) {
        let (ox, oz) = (o[0] - CS / 2, o[2] - CS / 2);
        let mut b = [vec![0u16; (CS * CS * crate::gen::H) as usize], vec![0u16; (CS * CS * crate::gen::H) as usize]];
        for (k, b) in b.iter_mut().enumerate() { maison(&mut Painter { b, ox, oz }, o, face, h, k == 1); }
        let [a, b] = b;
        let mut m: Vec<_> = (0..a.len()).filter(|i| a[*i] != b[*i]).map(|i| {
            let k = i as i32;
            (glam::IVec3::new(ox + k % CS, k / (CS * CS), oz + k / CS % CS), a[i], b[i])
        }).collect();
        m.sort_by_key(|q| (matches!(id(q.2), PORTE | LANTERNE), q.0.y, q.0.x, q.0.z));
        l.extend(m);
    }
    l
}
fn hameau(g: &Gen, p: &mut Painter, c: [i32; 3]) {
    let [x0, y0, z0] = c;
    let salt = hash3(g.seed ^ 0x4A5, x0, y0, z0);
    let alive = salt & 1 == 0;
    let n = 4 + (salt >> 1 & 1) as i32 + (salt >> 2 & 1) as i32;
    for i in 0..n {
        let h = hash3(salt, i, 0, 0);
        let a = i as f32 / n as f32 * std::f32::consts::TAU + (h & 63) as f32 * 0.006;
        let r = 12.5 + (h >> 6 & 3) as f32;
        let (x, z) = (x0 + (a.cos() * r) as i32, z0 + (a.sin() * r) as i32);
        // sentier jusqu'à la place
        for k in 2..r as i32 - 2 {
            let (px, pz) = (x0 + (a.cos() * k as f32).round() as i32, z0 + (a.sin() * k as f32).round() as i32);
            let y = g.surf(px, pz).h.round() as i32;
            for y in y - 1..=y + 1 { if matches!(id(p.get(px, y, pz)), HERBE | TERRE | SABLE) && id(p.get(px, y + 1, pz)) != TERRE && hash3(salt, px, 3, pz) % 100 < 78 { p.set(px, y, pz, GRAVIER); if !def(p.get(px, y + 1, pz)).solid { p.set(px, y + 1, pz, AIR); } } }
        }
    }
    for (o, face, h) in maisons(g, c) { maison(p, o, face, h, false); }
    // puits de la place
    for dz in -2..=2i32 {
        for dx in -2..=2i32 {
            let sq = dx.abs().max(dz.abs());
            let (x, z) = (x0 + dx, z0 + dz);
            for y in y0 + 1..y0 + 7 { p.set(x, y, z, AIR); }
            for y in y0 - 4..=y0 { p.set(x, y, z, if sq == 0 && y > y0 - 4 { EAU } else { MOELLON }); }
            if sq == 1 { p.set_state(x, y0 + 1, z, state(MOELLON, if dx.abs() == dz.abs() { 0 } else { 1 })); }
            if dx.abs() == 1 && dz.abs() == 1 { for k in 2..4 { p.set_state(x, y0 + k, z, state(PL_SAULE, 4)); } }
            if sq <= 1 { p.set_state(x, y0 + 4, z, state(TUILE_CUIVRE, if sq == 0 { 0 } else { 1 })); }
        }
    }
    // lampadaires éteints : les rallumer ramène la vie (voir hameaux.rs)
    for (i, (dx, dz)) in [(6, 5), (-6, -5), (5, -7)].into_iter().enumerate() {
        let (x, z) = (x0 + dx, z0 + dz);
        let y = g.surf(x, z).h.round() as i32;
        if def(p.get(x, y + 1, z)).solid { continue; }
        for k in 1..=3 { p.set_state(x, y + k, z, state(PL_SAULE, 4)); }
        p.set_state(x, y + 4, z, state(LANTERNE, if alive && i == 0 { 0 } else { 1 }));
    }
    // jardin retourné à lui-même
    let a = 0.5 / n as f32 * std::f32::consts::TAU;
    let (fx, fz) = (x0 + (a.cos() * 15.0) as i32, z0 + (a.sin() * 15.0) as i32);
    if let Some(y) = site(g, fx, fz, 3, 2.0, SEA as f32 + 1.0, 140.0) {
        let y = y.round() as i32;
        for dz in -2..=2i32 {
            for dx in -2..=2i32 {
                let (x, z) = (fx + dx, fz + dz);
                for k in 1..4 { p.set(x, y + k, z, AIR); }
                p.set(x, y - 1, z, TERRE);
                if dx == 0 { p.set(x, y, z, EAU); } else { p.set(x, y, z, LABOUR); if hash3(salt, x, 1, z) % 100 < 72 { p.set_state(x, y + 1, z, state(BLE, 1 + (hash3(salt, x, 2, z) % 3) as u8)); } }
            }
        }
    }
}

/// Pierre ancienne, parfois rongée.
fn old(r: u32, x: i32, y: i32, z: i32) -> u8 {
    match hash3(r, x, y, z) % 100 { 0..=4 => ARDOISE, 5..=8 => MOELLON, 9..=12 => GRAVEE, _ => BRIQUE_ANC }
}
pub fn place(g: &Gen, cx: i32, cz: i32, b: &mut [u16]) {
    let (ox, oz) = (cx * CS, cz * CS);
    let (mx, mz) = (ox + CS / 2, oz + CS / 2);
    let mut p = Painter { b, ox, oz };
    for c in phares(g, mx, mz, 40) {
        phare(g, &mut p, c, c == first(g));
    }
    for z in (mz - 32).div_euclid(V)..=(mz + 32).div_euclid(V) {
        for x in (mx - 32).div_euclid(V)..=(mx + 32).div_euclid(V) {
            if let Some(c) = caveau_of(g, x, z) {
                if (c[0] - mx).abs() < 34 && (c[2] - mz).abs() < 34 { caveau(g, &mut p, c); }
            }
        }
    }
    for z in (mz - 46).div_euclid(HM)..=(mz + 46).div_euclid(HM) {
        for x in (mx - 46).div_euclid(HM)..=(mx + 46).div_euclid(HM) {
            if let Some(c) = hameau_of(g, x, z) {
                if (c[0] - mx).abs() < 46 && (c[2] - mz).abs() < 46 { hameau(g, &mut p, c); }
            }
        }
    }
    let mut ep: Vec<[i32; 3]> = epave_first(g).into_iter().collect();
    for z in (mz - 30).div_euclid(EP)..=(mz + 30).div_euclid(EP) {
        for x in (mx - 30).div_euclid(EP)..=(mx + 30).div_euclid(EP) { ep.extend(epave_of(g, x, z)); }
    }
    for c in ep { if (c[0] - mx).abs() < 28 && (c[2] - mz).abs() < 28 { epave(g, &mut p, c); } }
    for z in (mz - 32).div_euclid(TP)..=(mz + 32).div_euclid(TP) {
        for x in (mx - 32).div_euclid(TP)..=(mx + 32).div_euclid(TP) {
            if let Some(c) = temple_of(g, x, z) { if (c[0] - mx).abs() < 30 && (c[2] - mz).abs() < 30 { temple(g, &mut p, c); } }
        }
    }
    for z in (mz - 30).div_euclid(RC)..=(mz + 30).div_euclid(RC) {
        for x in (mx - 30).div_euclid(RC)..=(mx + 30).div_euclid(RC) { recif(g, &mut p, x, z); }
    }
    for z in (mz - 28).div_euclid(96)..=(mz + 28).div_euclid(96) {
        for x in (mx - 28).div_euclid(96)..=(mx + 28).div_euclid(96) {
            if let Some(c) = autel_of(g, x, z) { autel(&mut p, c); }
        }
    }
}
/// Vise le départ depuis un phare : 0:-Z 1:+X 2:+Z 3:-X.
fn toward(g: &Gen, c: [i32; 3], first: bool) -> i32 {
    if !first { return (hash3(9, c[0], c[1], c[2]) & 3) as i32; }
    let (sx, sz) = g.spawn();
    let (dx, dz) = (sx - c[0], sz - c[2]);
    if dx.abs() > dz.abs() { if dx > 0 { 1 } else { 3 } } else if dz > 0 { 2 } else { 0 }
}
fn phare(g: &Gen, p: &mut Painter, c: [i32; 3], is_first: bool) {
    let [x0, y0, z0] = c;
    let salt = hash3(g.seed, x0, y0, z0);
    let door = toward(g, c, is_first);
    // repère tourné : v = vers la porte, u = de côté
    let rot = |dx: i32, dz: i32| match door { 0 => (dx, -dz), 1 => (dz, dx), 2 => (-dx, dz), _ => (-dz, -dx) };
    for dz in -9..=9i32 {
        for dx in -9..=9i32 {
            let (x, z) = (x0 + dx, z0 + dz);
            let d = ((dx * dx + dz * dz) as f32).sqrt();
            let (u, v) = rot(dx, dz);
            // assise
            if d < 8.6 {
                for y in (y0 - 12).max(2)..=y0 {
                    let s = id(p.get(x, y, z));
                    if y == y0 && d < 7.6 || matches!(s, AIR | EAU) || !def(s as u16).solid || (TRONC_AUBIER..=FEUILLES_SAULE).contains(&s) {
                        if d < 8.6 - (y0 - y) as f32 * 0.1 || y == y0 { p.set(x, y, z, if y == y0 && d < 7.6 { old(salt, x, y, z) } else { ROCHE }); }
                    }
                }
                for y in y0 + 1..=y0 + HAUT + 12 {
                    if d < 7.6 { p.set(x, y, z, AIR); }
                }
            }
            // allée devant la porte
            if u.abs() <= 1 && (6..=9).contains(&v) {
                for y in y0 + 1..=y0 + 4 { p.set(x, y, z, AIR); }
                p.set(x, y0, z, MOELLON);
            }
            let ang = ((dz as f32).atan2(dx as f32) / std::f32::consts::TAU).rem_euclid(1.0);
            for k in 1..=HAUT {
                let y = y0 + k;
                let r = 5.5 + if k <= 2 { 0.9 } else { 0.0 } - (k as f32 * 0.02);
                // fût
                if d <= r && d > r - 1.35 - if k <= 2 { 0.9 } else { 0.0 } {
                    let gate = v > 0 && u.abs() <= 1 && k <= 3 + (u == 0) as i32;
                    let slit = k > 6 && k < HAUT - 2 && k % 6 < 2 && ((ang * 4.0 + k as f32 / 24.0).fract() - 0.5).abs() < 0.07;
                    if gate { continue; }
                    let m = if k % 9 == 0 { TUILE_CUIVRE } else { old(salt, x, y, z) };
                    if slit { p.set(x, y, z, VITRAIL_R + (k / 6 % 3) as u8); } else { p.set(x, y, z, m); }
                } else if d < 1.6 {
                    p.set(x, y, z, if k % 9 == 0 { TUILE_CUIVRE } else if k % 4 == 2 { GRAVEE } else { BRIQUE_ANC });
                } else if d < r {
                    // escalier en vis : deux tours, un demi-bloc par secteur
                    let h = ang * 13.0;
                    for turn in 0..3 {
                        let top = (h + turn as f32 * 13.0) * 1.0 + 0.5;
                        if top > HAUT as f32 + 0.4 { continue; }
                        let half = (top * 2.0).round() as i32; // hauteur en demi-blocs au-dessus de y0
                        let (cell, low) = ((half + 1) / 2, half % 2 == 1);
                        if cell != k { continue; }
                        // les marches manquantes sont de pierre de veille : elles n'existent qu'éclairées
                        let gone = (5..=8).contains(&k) || (15..=19).contains(&k);
                        if gone { p.set(x, y, z, VOILE); } else { p.set_state(x, y, z, state(BRIQUE_ANC, low as u8)); }
                    }
                }
            }
            // galerie
            let y = y0 + HAUT;
            if d <= 7.4 {
                let hole = d > 1.6 && d < 4.2 && ang * 13.0 > 6.2;
                if !hole { p.set(x, y, z, if d > 6.3 { TUILE_CUIVRE } else { BRIQUE_ANC }); }
                if d > 5.4 && d < 6.4 { p.set_state(x, y - 1, z, state(BRIQUE_ANC, shape_meta(1, 0, true))); }
                if d > 6.4 {
                    let post = (dx + dz) & 1 == 0;
                    p.set_state(x, y + 1, z, if post { state(BRIQUE_ANC, 4) } else { state(TUILE_CUIVRE, shape_meta(1, 0, false)) });
                }
                // lanternon
                if dx.abs() == 4 && dz.abs() == 4 { for k in 1..=5 { p.set_state(x, y + k, z, state(TUILE_CUIVRE, 4)); } }
                let dome = [6.6f32, 5.6, 4.2, 2.6, 0.9, 0.5, 0.5];
                for (k, r) in dome.iter().enumerate() {
                    if d <= *r && (k == 0 || d > r - 1.5 || k > 3) { p.set_state(x, y + 6 + k as i32, z, state(TUILE_CUIVRE, if k == 0 && d > 5.6 { 1 } else if k > 4 { 4 } else { 0 })); }
                }
            }
        }
    }
    let f = foyer(c);
    p.set(f[0], f[1], f[2], FOYER);
    // coffres, regard vers le centre
    let (cx, cz) = match door { 0 => (0, 3), 1 => (-3, 0), 2 => (0, -3), _ => (3, 0) };
    let r = [2u8, 1, 0, 3][door as usize];
    for y in y0 + 1..y0 + 4 { if id(p.get(x0 + cx, y, z0 + cz)) != VOILE { p.set(x0 + cx, y, z0 + cz, AIR); } }
    p.set_state(x0 + cx, y0 + 1, z0 + cz, state(COFFRE, r << 4 | if is_first { 1 } else { 2 }));
    p.set_state(x0 - 2, y0 + HAUT + 1, z0, state(COFFRE, 1 << 4 | 3));
}
fn caveau(g: &Gen, p: &mut Painter, c: [i32; 3]) {
    let [x0, y0, z0] = c;
    let salt = hash3(g.seed ^ 3, x0, y0, z0);
    let deep = 9;
    for dz in -6..=6i32 {
        for dx in -6..=6i32 {
            let (x, z) = (x0 + dx, z0 + dz);
            let d = ((dx * dx + dz * dz) as f32).sqrt();
            let sq = dx.abs().max(dz.abs());
            // cercle de pierres levées
            if d < 5.6 { for y in y0 + 1..y0 + 7 { p.set(x, y, z, AIR); } }
            if d < 5.4 {
                for y in y0 - 2..=y0 { p.set(x, y, z, if d < 4.4 && y == y0 { old(salt, x, y, z) } else if y == y0 { HERBE } else { TERRE }); }
            }
            let a = ((dz as f32).atan2(dx as f32) / std::f32::consts::TAU * 6.0 + 6.0).fract();
            if d > 4.3 && d < 5.4 && a < 0.17 {
                let h = 2 + (hash3(salt, (((dz as f32).atan2(dx as f32) + 3.2) * 0.955) as i32, 0, 0) % 4) as i32;
                for k in 1..=h { p.set(x, y0 + k, z, if k == h && h > 3 { TUILE_CUIVRE } else { old(salt, x, k, z) }); }
            }
            // chambre
            if sq <= 5 {
                for y in y0 - deep - 1..=y0 - deep + 5 {
                    let shell = sq == 5 || y == y0 - deep - 1 || y == y0 - deep + 5;
                    p.set(x, y, z, if shell { old(salt, x, y, z) } else { AIR });
                }
                if dx.abs() == 3 && dz.abs() == 3 { for k in 0..5 { p.set_state(x, y0 - deep + k, z, state(BRIQUE_ANC, 4)); } }
            }
            // bassin sous le puits : la chute y est douce
            if sq <= 1 {
                p.set(x, y0 - deep - 1, z, EAU);
                p.set(x, y0 - deep - 2, z, BRIQUE_ANC);
            }
            // puits
            if sq <= 2 {
                for y in y0 - deep + 5..y0 {
                    p.set(x, y, z, if sq == 2 { old(salt, x, y, z) } else { AIR });
                }
            }
            if sq <= 1 { p.set(x, y0, z, OMBRE); }
        }
    }
    // échelle plaquée au nord du puits, prolongée par un pilier dans la chambre
    for y in y0 - deep - 1..y0 {
        p.set(x0, y, z0 - 2, BRIQUE_ANC);
        if y >= y0 - deep { p.set_state(x0, y, z0 - 1, state(ECHELLE, 0 << 4)); }
    }
    for (dx, dz) in [(-4, -4), (4, -4), (-4, 4), (4, 4)] { p.set(x0 + dx, y0 - deep, z0 + dz, CRISTAL); }
    p.set_state(x0, y0 - deep, z0 + 4, state(COFFRE, 0 << 4 | 4));
    // alcôve voilée : un second coffre derrière une cloison d'ombre
    if salt % 3 == 0 {
        for k in 0..3 { for u in -1..=1 { p.set(x0 + 5, y0 - deep + k, z0 + u, OMBRE); for v in 6..=7 { p.set(x0 + v, y0 - deep + k, z0 + u, AIR); } p.set(x0 + 8, y0 - deep + k, z0 + u, BRIQUE_ANC); } for v in 6..=7 { p.set(x0 + v, y0 - deep + k, z0 - 2, BRIQUE_ANC); p.set(x0 + v, y0 - deep + k, z0 + 2, BRIQUE_ANC); } }
        for u in -2..=2 { for v in 5..=8 { p.set(x0 + v, y0 - deep + 3, z0 + u, BRIQUE_ANC); p.set(x0 + v, y0 - deep - 1, z0 + u, BRIQUE_ANC); } }
        p.set_state(x0 + 7, y0 - deep, z0, state(COFFRE, 3 << 4 | 5));
    }
}
fn autel(p: &mut Painter, c: [i32; 3]) {
    let [x0, y0, z0] = c;
    for dz in -3..=3i32 {
        for dx in -3..=3i32 {
            let (x, z) = (x0 + dx, z0 + dz);
            let sq = dx.abs().max(dz.abs());
            for y in y0 + 1..y0 + 8 { p.set(x, y, z, AIR); }
            for y in y0 - 3..=y0 { p.set(x, y, z, BRIQUE_ANC); }
            if sq == 3 && dx.abs() != dz.abs() { p.set_state(x, y0, z, state(BRIQUE_ANC, 1)); }
            if dx.abs() == 2 && dz.abs() == 2 { for k in 1..=4 { p.set_state(x, y0 + k, z, state(BRIQUE_ANC, 4)); } p.set(x, y0 + 5, z, TUILE_CUIVRE); }
            if sq <= 2 && (dx.abs() == 2 || dz.abs() == 2) { p.set_state(x, y0 + 5, z, state(TUILE_CUIVRE, 0)); }
            if sq <= 1 { p.set_state(x, y0 + 6, z, state(TUILE_CUIVRE, 1)); }
        }
    }
    p.set_state(x0, y0 + 1, z0, state(COFFRE, 0 << 4 | 6));
}

const TP: i32 = 260;
const RC: i32 = 40;
/// Fond marin assez profond et plat pour porter un temple.
fn temple_of(g: &Gen, cx: i32, cz: i32) -> Site {
    cached((g.seed, 7, cx, cz), || {
        if hash3(g.seed ^ 0x7E3, cx, 5, cz) % 100 > 84 { return None; }
        for i in 0..14 {
            let h = hash3(g.seed ^ 0x7E4, cx, i, cz);
            let (x, z) = (cx * TP + 16 + (h & 0xFFFF) as i32 % (TP - 32), cz * TP + 16 + (h >> 16) as i32 % (TP - 32));
            let c = g.surf(x, z);
            if c.biome != crate::gen::Biome::Ocean || c.h > SEA as f32 - 11.0 || c.h < SEA as f32 - 30.0 { continue; }
            let l: Vec<f32> = (0..8).map(|i| { let t = i as f32 * 0.785; g.surf(x + (t.cos() * 8.0) as i32, z + (t.sin() * 8.0) as i32).h }).collect();
            let (a, b) = l.iter().fold((c.h, c.h), |q, v| (q.0.min(*v), q.1.max(*v)));
            if b - a < 6.0 { return Some([x, c.h.round() as i32, z]); }
        }
        None
    })
}
pub fn temples(g: &Gen, x: i32, z: i32, r: i32) -> Vec<[i32; 3]> {
    let (cx, cz) = (x.div_euclid(TP), z.div_euclid(TP));
    (-r..=r).flat_map(|j| (-r..=r).map(move |i| (i, j))).filter_map(|(i, j)| temple_of(g, cx + i, cz + j)).collect()
}
/// Rotonde engloutie : colonnes brisées, évents, coffre sur son autel.
fn temple(g: &Gen, p: &mut Painter, c: [i32; 3]) {
    let [x0, y0, z0] = c;
    let salt = hash3(g.seed ^ 0x7E5, x0, y0, z0);
    for dz in -9..=9i32 {
        for dx in -9..=9i32 {
            let (x, z) = (x0 + dx, z0 + dz);
            let d = ((dx * dx + dz * dz) as f32).sqrt();
            if d > 9.3 { continue; }
            for y in y0 + 1..=(y0 + 11).min(SEA) { p.set(x, y, z, EAU); }
            for y in y0 - 7..=y0 { p.set(x, y, z, if d > 7.8 && y == y0 && hash3(salt, x, y, z) % 3 == 0 { SABLE } else { old(salt, x, y, z) }); }
            if d < 3.4 { p.set(x, y0 + 1, z, if d > 2.4 { GRAVEE } else { BRIQUE_ANC }); }
            // anneau supérieur, en partie tombé
            if (d - 7.0).abs() < 0.8 && y0 + 8 < SEA - 1 && n3(salt, x as f32 / 5.0, 0.0, z as f32 / 5.0) > -0.12 { p.set(x, y0 + 7, z, old(salt, x, 7, z)); }
        }
    }
    for i in 0..10 {
        let a = i as f32 * 0.6283;
        let (x, z) = (x0 + (a.cos() * 7.0).round() as i32, z0 + (a.sin() * 7.0).round() as i32);
        let h = if hash3(salt, i, 1, 0) % 100 < 62 { 6 } else { 1 + (hash3(salt, i, 2, 0) % 4) as i32 };
        for k in 1..=h { p.set(x, y0 + k, z, if k == 1 || k == 6 { GRAVEE } else { BRIQUE_ANC }); }
        if h < 6 && hash3(salt, i, 3, 0) % 2 == 0 { p.set(x, y0 + h + 1, z, CORAIL_ROSE + (hash3(salt, i, 4, 0) % 3) as u8); }
    }
    for (dx, dz) in [(3, 0), (-3, 0)] { p.set(x0 + dx, y0 + 1, z0 + dz, EVENT); }
    for (dx, dz) in [(2, 2), (-2, 2), (2, -2), (-2, -2)] { p.set(x0 + dx, y0 + 1, z0 + dz, BLOC_LUMINITE); }
    p.set(x0, y0 + 2, z0, GRAVEE);
    p.set_state(x0, y0 + 3, z0, state(COFFRE, 8));
}
/// Récif : coupoles, tables et branches de corail sur les hauts-fonds.
fn recif(g: &Gen, p: &mut Painter, cx: i32, cz: i32) {
    let s0 = hash3(g.seed ^ 0xC0A, cx, 3, cz);
    if n3(g.seed ^ 0xC0B, cx as f32 / 3.1, 0.5, cz as f32 / 3.1) < -0.02 { return; }
    let teinte = (s0 >> 8) % 3;
    for i in 0..13 {
        let h = hash3(s0, i, 1, 7);
        let (x, z) = (cx * RC + (h & 0xFF) as i32 % RC, cz * RC + (h >> 8 & 0xFF) as i32 % RC);
        if (x - p.ox - 16).abs() > 22 || (z - p.oz - 16).abs() > 22 { continue; }
        let y = g.surf(x, z).h.round() as i32;
        let prof = SEA - y;
        if !(4..=22).contains(&prof) { continue; }
        let m = CORAIL_ROSE + ((teinte + (h >> 16) % 5 / 3 + (h >> 20) % 7 / 6) % 3) as u8;
        let mut eau = |x: i32, y: i32, z: i32, m: u8| if y < SEA - 1 && matches!(id(p.get(x, y, z)), EAU | ALGUE | CORAIL) { p.set(x, y, z, m) };
        match h >> 24 & 3 {
            0 => {
                let r = 1.6 + (h >> 26 & 7) as f32 * 0.22;
                for dy in 0..=2 { for dz in -3..=3i32 { for dx in -3..=3i32 {
                    if ((dx * dx + dz * dz) as f32 + (dy as f32 * 1.25).powi(2)).sqrt() < r { eau(x + dx, y + 1 + dy, z + dz, m); }
                } } }
            }
            1 | 2 => {
                let t = (2 + (h >> 26 & 3) as i32).min(prof - 3);
                for k in 1..=t { eau(x, y + k, z, m); }
                for dz in -3..=3i32 { for dx in -3..=3i32 {
                    let d = ((dx * dx + dz * dz) as f32).sqrt();
                    if d < 2.1 + (h >> 28 & 1) as f32 { eau(x + dx, y + t + 1, z + dz, m); }
                    if d < 2.0 && hash3(h, dx, 9, dz) % 5 == 0 { eau(x + dx, y + t + 2, z + dz, CORAIL); }
                } }
            }
            _ => for j in 0..5u32 {
                let (mut bx, mut bz) = (x, z);
                for k in 1..=(3 + (hash3(h, j as i32, 0, 0) % 4) as i32).min(prof - 2) {
                    eau(bx, y + k, bz, m);
                    let q = hash3(h, j as i32, k, 1);
                    if q % 5 < 3 { if q >> 8 & 1 == 0 { bx += if q >> 9 & 1 == 0 { 1 } else { -1 } } else { bz += if q >> 9 & 1 == 0 { 1 } else { -1 } } eau(bx, y + k, bz, m); }
                }
            },
        }
    }
}

/// Contenu d'un coffre ancien ; `kind` vient des bits bas de son état.
pub fn loot(seed: u32, p: [i32; 3], kind: u8) -> Vec<Stack> {
    let mut r = Rng::new(hash3(seed ^ 0x100F, p[0], p[1], p[2]) as u64 + 1);
    let mut l: Vec<Stack> = vec![];
    let mut add = |i: u16, n: i32| if n > 0 { l.push(Stack::new(i, n as u16)); };
    match kind {
        1 => {
            add(it::FANAL, 1);
            add(TORCHE as u16, 6);
            add(it::PAIN, 3);
            add(it::tool_id(1, 3), 1);
        }
        2 => {
            add(TORCHE as u16, r.int(4, 10));
            add(it::PAIN, r.int(1, 4));
            add(it::L_CUIVRE, r.int(2, 6));
            add([it::MANTEAU_F, it::MANTEAU_C, it::tool_id(2, 3), it::tool_id(2, 0), it::SOUPE][r.int(0, 4) as usize], 1);
            add(VOILE as u16, r.int(4, 12));
        }
        3 => {
            add(it::ECLAT, 5 + r.int(0, 3));
            add(it::ENCRE, r.int(0, 3));
            add(LANTERNE as u16, r.int(1, 3));
        }
        4 => {
            add(it::ECLAT, r.int(2, 5));
            add(it::L_FER, r.int(1, 5));
            add(it::L_CUIVRE, r.int(2, 7));
            add(VOILE as u16, r.int(0, 12));
            add(OMBRE as u16, r.int(0, 8));
            add(it::GRAINES, r.int(0, 5));
            if r.f() < 0.35 { add(COEUR as u16, 1); }
        }
        5 => {
            add(COEUR as u16, 1);
            add(it::ECLAT, r.int(3, 7));
            add([it::MANTEAU_R, it::tool_id(3, 3), it::tool_id(3, 0), it::GRAND_FANAL][r.int(0, 3) as usize], 1);
        }
        8 => {
            add(it::ECLAT, r.int(4, 9));
            add(LENTILLE as u16, r.int(1, 4));
            add(EVENT as u16, r.int(1, 3));
            add([it::tool_id(4, 2), it::tool_id(3, 1), it::MANTEAU_R, it::GRAND_FANAL, COEUR as u16][r.int(0, 4) as usize], 1);
            add(it::LUEUR, r.int(1, 5));
        }
        7 => {
            add(it::PAIN, r.int(0, 3));
            add(it::GRAINES, r.int(2, 6));
            add(it::HOUILLE, r.int(0, 6));
            add([TORCHE as u16, it::FIBRE, it::BATON][r.int(0, 2) as usize], r.int(2, 8));
            add([it::L_CUIVRE, it::BAIES, POUSSE_CUIVRE as u16, LAINE as u16][r.int(0, 3) as usize], r.int(1, 4));
            if r.f() < 0.25 { add([it::ECLAT, it::tool_id(3, 0), it::MANTEAU_F, it::SOUPE][r.int(0, 3) as usize], 1); }
        }
        _ => {
            add(COEUR as u16, 1);
            add(it::ECLAT, r.int(6, 12));
            add([it::GRAND_FANAL, it::tool_id(4, 0), it::tool_id(4, 3)][r.int(0, 2) as usize], 1);
            add(it::LUEUR, r.int(1, 4));
        }
    }
    let mut out = vec![Stack::default(); 27];
    for s in l {
        for _ in 0..30 {
            let i = r.int(0, 26) as usize;
            if out[i].empty() { out[i] = s; break; }
        }
    }
    out
}
/// Caveaux et autels autour d'un point (outil de vérification).
pub fn liste(g: &Gen, x: i32, z: i32) -> Vec<String> {
    let mut v = vec![];
    if let Some(c) = epave_first(g) { v.push(format!("épave {c:?}")); }
    for dz in -2..=2 {
        for dx in -2..=2 {
            if let Some(c) = hameau_of(g, x.div_euclid(HM) + dx, z.div_euclid(HM) + dz) { v.push(format!("hameau {c:?} {}", nom(c))); }
            if let Some(c) = epave_of(g, x.div_euclid(EP) + dx, z.div_euclid(EP) + dz) { v.push(format!("épave {c:?}")); }
        }
    }
    for dz in -3..=3 {
        for dx in -3..=3 {
            if let Some(c) = caveau_of(g, x.div_euclid(V) + dx, z.div_euclid(V) + dz) { v.push(format!("caveau {c:?}")); }
            if let Some(c) = autel_of(g, x.div_euclid(96) + dx, z.div_euclid(96) + dz) { v.push(format!("autel {c:?}")); }
        }
    }
    v
}
