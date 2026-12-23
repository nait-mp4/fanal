//! Vestiges des Veilleurs : phares éteints, caveaux scellés d'ombre, autels des îles.
use crate::blocks::*;
use crate::gen::{Gen, Painter, CS, SEA};
use crate::items::{self as it, Stack};
use crate::noise::{hash3, Rng};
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
                    if slit { p.set(x, y, z, VERRE); } else { p.set(x, y, z, m); }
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
    for dz in -3..=3 {
        for dx in -3..=3 {
            if let Some(c) = caveau_of(g, x.div_euclid(V) + dx, z.div_euclid(V) + dz) { v.push(format!("caveau {c:?}")); }
            if let Some(c) = autel_of(g, x.div_euclid(96) + dx, z.div_euclid(96) + dz) { v.push(format!("autel {c:?}")); }
        }
    }
    v
}
