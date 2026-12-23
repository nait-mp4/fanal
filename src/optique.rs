//! La lumière canalisée. Une lentille concentre ce qu'elle reçoit dans son dos et projette un rayon ;
//! le rayon est fait de vraies cases lumineuses : il compose la pierre de veille, chasse l'encre,
//! et se coupe dès qu'un corps ou un bloc le traverse.
use crate::blocks::{self, *};
use crate::env;
use crate::game::Game;
use crate::mobs::LAMPYRE;
use crate::models;
use crate::player::Aabb;
use crate::render::EV;
use crate::survie::Sfx;
use glam::{DVec3, IVec3, Vec3};
use rustc_hash::FxHashMap;

pub const PORTEE: i32 = 24;
/// Lumière exigée dans le dos : une source voisine suffit, le reflet de son propre rayon non.
pub const SEUIL: u8 = 11;
/// Faces dans l'ordre des textures : +X -X +Y -Y +Z -Z.
pub const SENS: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];

/// Une case traversée par un rayon.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cas {
    pub p: IVec3,
    /// sens de sortie
    pub d: IVec3,
    /// couleur : clair, rouge, vert, azur
    pub c: u8,
    /// miroir : le rayon y tourne
    pub m: bool,
}
#[derive(Default)]
pub struct Optique {
    /// lentille -> cases qu'elle éclaire, de proche en proche
    pub rais: FxHashMap<[i32; 3], Vec<Cas>>,
    t: f32,
}
pub fn sens(s: State) -> IVec3 {
    SENS[(meta(s) >> 4 & 7).min(5) as usize]
}
/// Sens d'une direction de regard.
pub fn vers(d: Vec3) -> u8 {
    let a = d.abs();
    let (i, v) = if a.y > a.x && a.y > a.z { (2, d.y) } else if a.x > a.z { (0, d.x) } else { (4, d.z) };
    i + (v < 0.0) as u8
}
/// Perpendiculaire à la plaque d'un miroir (non normée).
pub fn normale(o: u8) -> IVec3 {
    [IVec3::new(1, 0, 1), IVec3::new(1, 0, -1), IVec3::new(0, 1, 1), IVec3::new(0, 1, -1), IVec3::new(1, 1, 0), IVec3::new(-1, 1, 0)][(o as usize).min(5)]
}
/// Orientation d'un miroir posé en regardant vers `d` ; `haut` renvoie vers le ciel.
pub fn pose(d: Vec3, haut: bool) -> u8 {
    if haut || d.y.abs() > 0.8 {
        if d.x.abs() > d.z.abs() { if d.x < 0.0 { 4 } else { 5 } } else if d.z < 0.0 { 2 } else { 3 }
    } else if d.x * d.z > 0.0 { 0 } else { 1 }
}
fn vitre(i: u8) -> bool { (VITRAIL_R..=VITRAIL_A).contains(&i) }
fn passe(s: State) -> bool {
    s == 0 || id(s) == RAYON || (!blocks::def(s).solid && !matches!(blocks::def(s).kind, Kind::Water | Kind::Phase | Kind::Door)) || id(s) == VERRE || vitre(id(s)) || id(s) == CARILLON
}

impl Game {
    /// Tient à jour la liste des appareils quand un bloc change.
    pub fn optique_put(&mut self, p: IVec3, s: State) {
        let k = [p.x, p.y, p.z];
        if matches!(id(s), LENTILLE | VEILLEUSE) {
            if !self.meta.optiques.contains(&k) { self.meta.optiques.push(k); }
        } else if !self.meta.optiques.is_empty() {
            self.meta.optiques.retain(|q| *q != k);
        }
    }
    fn coupe(&self, q: IVec3) -> bool {
        let o = q.as_dvec3();
        let e = Aabb { a: o + DVec3::splat(0.32), b: o + DVec3::splat(0.68) };
        e.hits(&self.pl.aabb()) || self.mobs.iter().any(|m| m.k != LAMPYRE && e.hits(&m.aabb()))
    }
    /// Suit la lumière depuis une lentille : miroirs, vitraux, obstacles.
    fn trace(&self, p: IVec3, d: IVec3, corps: bool) -> Vec<Cas> {
        let (mut q, mut d, mut c, mut reste, mut coudes) = (p, d, 0u8, PORTEE, 0);
        let mut v = vec![];
        while reste > 0 {
            q += d;
            if !self.world.loaded(q.x, q.z) || q == p { break; }
            let s = self.world.get(q.x, q.y, q.z);
            let i = id(s);
            // le rouge traverse les bêtes en les brûlant, l'azur les porte
            if corps && c != 3 && self.coupe(q) && !(c == 1 && !self.pl.aabb().hits(&Aabb { a: q.as_dvec3(), b: q.as_dvec3() + DVec3::ONE })) { break; }
            if i == MIROIR {
                let n = normale(meta(s) >> 4 & 7);
                let k = d.dot(n);
                coudes += 1;
                if k == 0 || coudes > 16 { break; }
                d -= n * k;
                reste = PORTEE;
                v.push(Cas { p: q, d, c, m: true });
                continue;
            }
            if !passe(s) { break; }
            if vitre(i) { c = 1 + i - VITRAIL_R; }
            v.push(Cas { p: q, d, c, m: false });
            reste -= 1;
        }
        v
    }
    /// Lumière reçue dans le dos d'une lentille.
    fn recue(&self, b: IVec3) -> u8 {
        let g = self.glow();
        // le fanal porté, tenu juste derrière, suffit à l'allumer
        if g.r > 0.0 && (g.pos - (b.as_dvec3() + DVec3::splat(0.5))).length() < 2.2 { return 15; }
        let jour = (env::sky(self.time).amb.y / 0.62).clamp(0.0, 1.0);
        let ciel = (self.world.sky_light(b.x, b.y, b.z) as f32 * jour) as u8;
        self.world.block_light(b.x, b.y, b.z).max(if ciel >= 14 { ciel } else { 0 })
    }
    pub fn optique_step(&mut self, dt: f32) {
        self.optique.t -= dt;
        if self.optique.t > 0.0 || (self.meta.optiques.is_empty() && self.optique.rais.is_empty()) { return; }
        self.optique.t = 0.05;
        let nuit = !(0.27..0.73).contains(&env::tod(self.time));
        let mut rais = std::mem::take(&mut self.optique.rais);
        for k in self.meta.optiques.clone() {
            let p = IVec3::from(k);
            if !self.world.loaded(p.x, p.z) || (p.as_dvec3() - self.pl.pos).length() > 110.0 { continue; }
            let s = self.world.get(p.x, p.y, p.z);
            if id(s) == VEILLEUSE {
                if (meta(s) & 1 == 1) != nuit { self.world.set(p.x, p.y, p.z, state(VEILLEUSE, nuit as u8)); }
                continue;
            }
            if id(s) != LENTILLE { self.meta.optiques.retain(|q| *q != k); continue; }
            let d = sens(s);
            let ray = rais.entry(k).or_insert_with(|| {
                // au chargement, le rayon enregistré dans le monde est repris tel quel
                if meta(s) & 8 == 0 { return vec![]; }
                self.trace(p, d, false).into_iter().filter(|q| q.m || matches!(id(self.world.get(q.p.x, q.p.y, q.p.z)), RAYON | VERRE | CARILLON | VITRAIL_R..=VITRAIL_A)).collect()
            });
            let on = self.recue(p - d) >= SEUIL;
            if on != (meta(s) & 8 != 0) {
                self.world.set(p.x, p.y, p.z, state(LENTILLE, meta(s) & !8 | (on as u8) << 3));
                self.sfx.push((Sfx::Phase, Some(p.as_dvec3() + DVec3::splat(0.5)), 0.5));
            }
            // cases que le rayon devrait tenir maintenant
            let want = if on { self.trace(p, d, true) } else { vec![] };
            // il s'allonge et se retire vite, mais pas d'un seul coup
            let vieux: Vec<Cas> = ray.iter().copied().filter(|q| !want.contains(q)).collect();
            for q in vieux.into_iter().rev().take(6) {
                ray.retain(|c| *c != q);
                self.optique.t = 0.02;
                if id(self.world.get(q.p.x, q.p.y, q.p.z)) == RAYON { self.world.set(q.p.x, q.p.y, q.p.z, 0); }
            }
            let neuf: Vec<Cas> = want.iter().filter(|q| !ray.contains(q)).take(4).copied().collect();
            if !neuf.is_empty() {
                ray.extend(neuf);
                ray.sort_by_key(|q| want.iter().position(|w| w == q).unwrap_or(usize::MAX));
            }
        }
        // une lentille retirée éteint son rayon
        let list = &self.meta.optiques;
        let world = &mut self.world;
        rais.retain(|k, v| {
            if list.contains(k) { return true; }
            for q in v.iter() { if id(world.get(q.p.x, q.p.y, q.p.z)) == RAYON { world.set(q.p.x, q.p.y, q.p.z, 0); } }
            false
        });
        // chaque case vide d'un rayon est lumineuse ; au croisement, la couleur l'emporte
        let mut teinte: FxHashMap<IVec3, u8> = Default::default();
        for q in rais.values().flatten().filter(|q| !q.m) { let t = teinte.entry(q.p).or_default(); *t = (*t).max(q.c); }
        for (q, c) in teinte {
            let s = world.get(q.x, q.y, q.z);
            if s != state(RAYON, c) && (s == 0 || id(s) == RAYON) { world.set(q.x, q.y, q.z, state(RAYON, c)); }
        }
        self.optique.rais = rais;
        self.chant_liste();
        self.teintes();
    }
    /// Ce que font les rayons teints : brûler, faire pousser.
    fn teintes(&mut self) {
        let mut chaud: Vec<IVec3> = vec![];
        let mut vert: Vec<IVec3> = vec![];
        for q in self.optique.rais.values().flatten() {
            if q.c == 1 { chaud.push(q.p); }
            if q.c == 2 { vert.push(q.p); }
        }
        if !chaud.is_empty() {
            let mut ms = std::mem::take(&mut self.mobs);
            for m in ms.iter_mut().filter(|m| m.dead == 0.0 && !m.tame) {
                let b = m.aabb();
                if !chaud.iter().any(|q| b.hits(&Aabb { a: q.as_dvec3() + DVec3::splat(0.25), b: q.as_dvec3() + DVec3::splat(0.75) })) { continue; }
                m.hp -= 0.45;
                m.hurt = m.hurt.max(0.5);
                let v = Vec3::new(self.rng.f() - 0.5, 1.0 + self.rng.f(), self.rng.f() - 0.5) * 1.6;
                let h = 0.3 + self.rng.f() as f64 * 0.8;
                self.spark(m.p + DVec3::Y * h, v, [1.0, 0.45, 0.2], 0.05, 0.5, 2.0, true);
                if m.hp <= 0.0 { self.slay(m, true); }
            }
            ms.append(&mut self.mobs);
            self.mobs = ms;
        }
        // une étape de pousse par seconde environ, quelle que soit la longueur du rayon
        if !vert.is_empty() && self.rng.f() < 0.06 {
            let n = vert.len() as i32;
            let k = self.rng.int(0, n - 1);
            'pousse: for i in 0..n * 3 {
                let (q, y) = (vert[((k + i / 3) % n) as usize], i % 3);
                let p = q - IVec3::Y * y;
                let s = self.world.get(p.x, p.y, p.z);
                let ok = match id(s) {
                    BLE if meta(s) < 3 => { self.world.set(p.x, p.y, p.z, s + 0x100); true }
                    BUISSON if meta(s) & 1 == 0 => { self.world.set(p.x, p.y, p.z, BUISSON as u16 | 0x100); true }
                    i @ POUSSE_AUBIER..=POUSSE_SAULE => self.grow(p, i - POUSSE_AUBIER),
                    _ => false,
                };
                if ok {
                    for _ in 0..8 {
                        let r = Vec3::new(self.rng.f() - 0.5, self.rng.f(), self.rng.f() - 0.5);
                        self.spark(p.as_dvec3() + DVec3::splat(0.5) + r.as_dvec3() * 0.6, r * 1.2, [0.55, 1.0, 0.4], 0.04, 0.8, 0.5, true);
                    }
                    break 'pousse;
                }
            }
        }
    }
    /// Rayon d'azur où se tient le joueur : sens du transport et place visée.
    pub fn portance(&self) -> Option<(Vec3, DVec3)> {
        if self.optique.rais.is_empty() || self.pl.fly || self.bord.is_some() { return None; }
        let f = self.pl.pos;
        for y in [0.12, 0.9, 1.5] {
            let k = (f + DVec3::Y * y).floor().as_ivec3();
            let Some(q) = self.optique.rais.values().flatten().find(|q| q.c == 3 && q.p == k) else { continue };
            return Some((q.d.as_vec3(), q.p.as_dvec3() + DVec3::new(0.5, 0.05, 0.5)));
        }
        None
    }
    /// Trait de lumière et poussières en suspension.
    pub fn optique_geo(&self, cam: DVec3, out: &mut Vec<EV>) {
        for (k, v) in &self.optique.rais {
            let mut a = IVec3::from(*k);
            let c = (a.as_dvec3() + DVec3::splat(0.5) - cam).as_vec3();
            if v.is_empty() || c.length() > 170.0 { continue; }
            // un tronçon par ligne droite et par couleur
            let mut i = 0;
            let mut debut = 0.5;
            while i < v.len() {
                let d = v[i].p - a;
                let mut j = i;
                while j + 1 < v.len() && !v[j].m && v[j + 1].c == v[i].c { j += 1; }
                let (b, n) = (v[j], (v[j].p - a).abs().max_element());
                let u = d.as_vec3() / d.abs().max_element().max(1) as f32;
                let o = (a.as_dvec3() + DVec3::splat(0.5) - cam).as_vec3();
                let fin = if b.m { 0.0 } else { 0.5 };
                self.troncon(o + u * debut, o + u * (n as f32 + fin), u, n, v[i].c, [a.x, a.y, a.z], out);
                a = b.p;
                debut = fin;
                i = j + 1;
            }
        }
    }
    fn troncon(&self, a: Vec3, b: Vec3, d: Vec3, n: i32, c: u8, k: [i32; 3], out: &mut Vec<EV>) {
        let (fort, coeur) = [([255u8, 214, 140], [255u8, 250, 232]), ([255, 70, 40], [255, 190, 150]), ([110, 255, 90], [225, 255, 190]), ([70, 160, 255], [200, 240, 255])][(c & 3) as usize];
        let e = Vec3::ONE - d.abs();
        for (w, col, al) in [(0.017, fort, 200), (0.009, coeur, 255)] {
            let w = if c > 0 { w * 1.5 } else { w };
            let r = e * w * (1.0 + 0.12 * (self.clock * 7.0 + k[0] as f32).sin());
            models::cuboid(a.min(b) - r, a.max(b) + r, [col[0], col[1], col[2], al], models::LUM, out);
        }
        let u = if d.y.abs() > 0.5 { Vec3::X } else { Vec3::Y };
        let w = d.cross(u);
        // l'azur file, les autres flottent
        let (vite, long) = if c == 3 { (9.0 / n.max(1) as f32, 0.12) } else { (0.010 * 24.0 / n.max(1) as f32, 0.0) };
        for i in 0..n * 5 {
            let h = |s: u32| crate::noise::unit(crate::noise::hash3(s, i, k[0] ^ k[2] << 8, k[1]));
            let t = (h(1) + self.clock * vite * (0.5 + h(2))).fract();
            let ang = h(3) * 6.283 + self.clock * 0.25 * (h(4) - 0.5);
            let q = a + (b - a) * t + (u * ang.cos() + w * ang.sin()) * (0.06 + 0.26 * h(5));
            let tw = 0.25 + 0.75 * (self.clock * (1.0 + 2.0 * h(6)) + h(7) * 6.0).sin().abs();
            let r = Vec3::splat(if c == 3 { 0.004 + 0.004 * h(8) } else { 0.005 + 0.008 * h(8) }) + d.abs() * long * h(9);
            models::cuboid(q - r, q + r, [(fort[0] as f32 * tw) as u8, (fort[1] as f32 * tw) as u8, (fort[2] as f32 * tw) as u8, (150.0 * tw) as u8], models::LUM, out);
        }
    }
}
