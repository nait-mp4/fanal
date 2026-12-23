//! La lumière qui chante. Une impulsion parcourt chaque rayon, une case par temps ; elle fait sonner
//! les carillons qu'elle traverse. La couleur du rayon donne le timbre, sa longueur donne la boucle,
//! et tous les rayons battent ensemble.
use crate::blocks::*;
use crate::game::Game;
use crate::mobs::{ECHASSIER, MOUTELLE};
use crate::models;
use crate::render::EV;
use crate::survie::Sfx;
use glam::{DVec3, IVec3, Vec3};
use rustc_hash::FxHashMap;

/// Cases parcourues par seconde.
pub const CADENCE: f64 = 6.0;
pub const NOTES: u8 = 15;
/// Gamme majeure, en demi-tons depuis le ré.
pub const GAMME: [i32; 15] = [0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17, 19, 21, 23, 24];
const NOMS: [&str; 7] = ["ré", "mi", "fa dièse", "sol", "la", "si", "do dièse"];

#[derive(Default)]
pub struct Chant {
    /// lentille -> longueur de la boucle, pour les rayons qui portent un carillon
    pub boucles: FxHashMap<[i32; 3], usize>,
    pub temps: f64,
    pas: i64,
    /// secondes depuis lesquelles la musique du jeu doit encore se taire
    pub vif: f32,
}
pub fn nom(n: u8) -> String {
    format!("{} {}", NOMS[(n % 7) as usize], ["grave", "médium", "aigu"][(n / 7).min(2) as usize])
}
/// Boucle d'un rayon : sa longueur, arrondie à quatre temps.
pub fn boucle(n: usize) -> usize {
    n.div_ceil(4).max(1) * 4
}

impl Game {
    /// Repère les rayons qui portent des carillons.
    pub fn chant_liste(&mut self) {
        self.chant.boucles.clear();
        for (k, v) in &self.optique.rais {
            if v.iter().any(|q| !q.m && id(self.world.get(q.p.x, q.p.y, q.p.z)) == CARILLON) {
                self.chant.boucles.insert(*k, boucle(v.len()));
            }
        }
    }
    pub fn chant_step(&mut self, dt: f32) {
        self.chant.vif = (self.chant.vif - dt).max(0.0);
        if self.chant.boucles.is_empty() { return; }
        self.chant.temps += dt as f64 * CADENCE;
        let pas = self.chant.temps.floor() as i64;
        if pas == self.chant.pas { return; }
        self.chant.pas = pas;
        let mut touches = vec![];
        for (k, n) in &self.chant.boucles {
            let Some(q) = self.optique.rais.get(k).and_then(|v| v.get(pas.rem_euclid(*n as i64) as usize)) else { continue };
            let s = self.world.get(q.p.x, q.p.y, q.p.z);
            if id(s) == CARILLON && !touches.contains(&(q.p, meta(s), q.c)) { touches.push((q.p, meta(s), q.c)); }
        }
        for (p, n, c) in touches {
            self.sonner(p, n, c);
            self.flag(crate::carnet::CHANT);
        }
    }
    /// Fait sonner un carillon : son, étincelles, et les bêtes sautent en mesure.
    pub fn sonner(&mut self, p: IVec3, n: u8, c: u8) {
        let o = p.as_dvec3() + DVec3::splat(0.5);
        self.sound(Sfx::Note(n.min(NOTES - 1), c & 3), Some(o), 1.0);
        self.chant.vif = 4.0;
        let col = [[1.0, 0.82, 0.45], [1.0, 0.35, 0.2], [0.5, 1.0, 0.4], [0.4, 0.75, 1.0]][(c & 3) as usize];
        for _ in 0..5 {
            let r = Vec3::new(self.rng.f() - 0.5, self.rng.f(), self.rng.f() - 0.5);
            self.spark(o + r.as_dvec3() * 0.3, r * Vec3::new(1.4, 1.2, 1.4) + Vec3::Y * 0.5, col, 0.045, 0.9, -0.3, true);
        }
        for m in &mut self.mobs {
            if matches!(m.k, MOUTELLE | ECHASSIER) && m.dead == 0.0 && m.ground && (m.p - o).length() < 14.0 && self.rng.f() < 0.6 {
                m.vel.y = if m.k == MOUTELLE { 4.2 } else { 3.2 };
                m.yaw += (self.rng.f() - 0.5) * 1.6;
            }
        }
    }
    /// Règle la note du carillon visé.
    pub fn accorder(&mut self, p: IVec3, d: i8) {
        let s = self.world.get(p.x, p.y, p.z);
        self.note = (meta(s) as i8 + d).rem_euclid(NOTES as i8) as u8;
        self.put(p, state(CARILLON, self.note));
        self.say(format!("Carillon : {}.", nom(self.note)));
        self.sonner(p, self.note, 0);
    }
    /// L'impulsion : une perle de lumière qui court sur le rayon.
    pub fn chant_geo(&self, cam: DVec3, out: &mut Vec<EV>) {
        for (k, n) in &self.chant.boucles {
            let Some(v) = self.optique.rais.get(k) else { continue };
            let t = self.chant.temps.rem_euclid(*n as f64);
            let i = t as usize;
            if i >= v.len() { continue; }
            // au début de son temps, la perle est au centre de la case
            let a = v[i].p.as_dvec3();
            let b = v.get(i + 1).map_or(a + v[i].d.as_dvec3() * 0.5, |q| q.p.as_dvec3());
            let c = (a.lerp(b, t.fract()) + DVec3::splat(0.5) - cam).as_vec3();
            if c.length() > 90.0 { continue; }
            let col = [[255u8, 226, 160], [255, 120, 80], [170, 255, 140], [150, 210, 255]][(v[i].c & 3) as usize];
            for (r, al) in [(0.075f32, 255u8), (0.13, 90)] {
                models::cuboid(c - Vec3::splat(r), c + Vec3::splat(r), [col[0], col[1], col[2], al], models::LUM, out);
            }
        }
    }
}
