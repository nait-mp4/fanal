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

#[derive(Default)]
pub struct Optique {
    /// lentille -> cases qu'elle éclaire, de proche en proche
    pub rais: FxHashMap<[i32; 3], Vec<IVec3>>,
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
fn passe(s: State) -> bool {
    s == 0 || id(s) == RAYON || (!blocks::def(s).solid && !matches!(blocks::def(s).kind, Kind::Water | Kind::Phase | Kind::Door)) || id(s) == VERRE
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
                (1..=PORTEE).map(|i| p + d * i).take_while(|q| passe(self.world.get(q.x, q.y, q.z))).filter(|q| id(self.world.get(q.x, q.y, q.z)) == RAYON).collect()
            });
            let on = self.recue(p - d) >= SEUIL;
            if on != (meta(s) & 8 != 0) {
                self.world.set(p.x, p.y, p.z, state(LENTILLE, meta(s) & !8 | (on as u8) << 3));
                self.sfx.push((Sfx::Phase, Some(p.as_dvec3() + DVec3::splat(0.5)), 0.5));
            }
            // cases que le rayon devrait tenir maintenant
            let mut want = vec![];
            if on {
                for i in 1..=PORTEE {
                    let q = p + d * i;
                    if !self.world.loaded(q.x, q.z) || !passe(self.world.get(q.x, q.y, q.z)) || self.coupe(q) { break; }
                    want.push(q);
                }
            }
            // il s'allonge et se retire vite, mais pas d'un seul coup
            let vieux: Vec<IVec3> = ray.iter().copied().filter(|q| !want.contains(q)).collect();
            for q in vieux.into_iter().rev().take(6) {
                ray.retain(|c| *c != q);
                self.optique.t = 0.02;
                if id(self.world.get(q.x, q.y, q.z)) == RAYON { self.world.set(q.x, q.y, q.z, 0); }
            }
            for q in want.into_iter().filter(|q| !ray.contains(q)).take(4).collect::<Vec<_>>() { ray.push(q); }
            ray.sort_by_key(|q| (*q - p).abs().max_element());
        }
        // une lentille retirée éteint son rayon
        let list = &self.meta.optiques;
        let world = &mut self.world;
        rais.retain(|k, v| {
            if list.contains(k) { return true; }
            for q in v.iter() { if id(world.get(q.x, q.y, q.z)) == RAYON { world.set(q.x, q.y, q.z, 0); } }
            false
        });
        // chaque case vide d'un rayon est lumineuse, même au croisement de deux rayons
        for q in rais.values().flatten() {
            if world.get(q.x, q.y, q.z) == 0 { world.set(q.x, q.y, q.z, RAYON as u16); }
        }
        self.optique.rais = rais;
    }
    /// Trait de lumière et poussières en suspension.
    pub fn optique_geo(&self, cam: DVec3, out: &mut Vec<EV>) {
        for (k, v) in &self.optique.rais {
            let Some(l) = v.last() else { continue };
            let p = IVec3::from(*k);
            let c = (p.as_dvec3() + DVec3::splat(0.5) - cam).as_vec3();
            if c.length() > 140.0 { continue; }
            let n = (*l - p).abs().max_element();
            let d = ((*l - p) / n.max(1)).as_vec3();
            let (a, b) = (c + d * 0.5, c + d * (n as f32 + 0.48));
            let e = Vec3::ONE - d.abs();
            for (w, col) in [(0.017, [255u8, 214, 140, 200]), (0.009, [255, 250, 232, 255])] {
                let r = e * w * (1.0 + 0.12 * (self.clock * 7.0 + k[0] as f32).sin());
                models::cuboid(a.min(b) - r, a.max(b) + r, col, models::LUM, out);
            }
            let u = if d.y.abs() > 0.5 { Vec3::X } else { Vec3::Y };
            let w = d.cross(u);
            for i in 0..n * 5 {
                let h = |s: u32| crate::noise::unit(crate::noise::hash3(s, i, k[0] ^ k[2] << 8, k[1]));
                let t = (h(1) + self.clock * 0.010 * (0.5 + h(2))).fract();
                let ang = h(3) * 6.283 + self.clock * 0.25 * (h(4) - 0.5);
                let q = a + (b - a) * t + (u * ang.cos() + w * ang.sin()) * (0.06 + 0.26 * h(5));
                let tw = 0.25 + 0.75 * (self.clock * (1.0 + 2.0 * h(6)) + h(7) * 6.0).sin().abs();
                let r = Vec3::splat(0.005 + 0.008 * h(8));
                models::cuboid(q - r, q + r, [(255.0 * tw) as u8, (214.0 * tw) as u8, (140.0 * tw) as u8, (150.0 * tw) as u8], models::LUM, out);
            }
        }
    }
}
