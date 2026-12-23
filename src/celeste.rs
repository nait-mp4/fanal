//! Lanternes célestes : de papier et de feu, elles montent, veillent la nuit, puis s'éteignent.
//! Leur place ne dépend que de l'heure du monde : rien à simuler, rien à perdre au rechargement.
use crate::blocks;
use crate::env;
use crate::game::Game;
use crate::mobs::VEILLEUR;
use crate::models::{self, FLAT, LUM};
use crate::render::EV;
use crate::ruins;
use crate::survie::Sfx;
use glam::{DVec3, Vec3, Vec4};

/// Secondes de veille.
pub const VIE: f64 = 600.0;
pub const PORTEE: f32 = 9.0;
/// Hauteur atteinte à ciel ouvert.
const CIEL: f64 = 46.0;
const MAX: usize = 64;

/// Départ, heure du lâcher, hauteur de montée.
pub type Celeste = ([f64; 3], f64, f32);

fn age(l: &Celeste, time: f64) -> f64 {
    time - l.1
}
/// Force de la flamme, 0..1.
fn flamme(l: &Celeste, time: f64) -> f32 {
    let e = age(l, time);
    ((e / 0.8).min((VIE - e) / 25.0)).clamp(0.0, 1.0) as f32
}
pub fn place(l: &Celeste, time: f64) -> DVec3 {
    let (e, h) = (age(l, time).max(0.0), l.2 as f64);
    let k = (l.1 * 7.31 + l.0[0] * 1.7 + l.0[2]).sin() * 9.0;
    // elle démarre doucement, monte, puis plane
    let y = h * (1.0 - (-(e * e / (e + 2.0)) * 1.7 / h.max(1.0)).exp());
    let libre = if h >= CIEL - 1.0 { 1.0 } else { 0.0 };
    let d = libre * 16.0 * ((e - 15.0) / 400.0).clamp(0.0, 1.0);
    let chute = ((e - VIE + 25.0) / 25.0).clamp(0.0, 1.0) * 6.0 * libre;
    DVec3::from(l.0) + DVec3::new(k.cos() * d + (e * 0.23 + k).sin() * 0.6 * libre, y - chute + (e * 0.8 + k).sin() * 0.10 * libre, k.sin() * d + (e * 0.19 + k).cos() * 0.6 * libre)
}

impl Game {
    /// Lâche une lanterne : elle s'arrête sous le premier plafond.
    pub fn lacher(&mut self, p: DVec3) {
        let q = p.floor().as_ivec3();
        let mut h = CIEL;
        for k in 0..=(CIEL as i32 + 1) {
            let s = self.world.get(q.x, q.y + k, q.z);
            if k > 0 && blocks::def(s).solid { h = (q.y + k) as f64 - p.y - 0.95; break; }
        }
        self.meta.celestes.retain(|l| age(l, self.time) < VIE);
        if self.meta.celestes.len() >= MAX { self.meta.celestes.remove(0); }
        self.meta.celestes.push((p.to_array(), self.time, h.clamp(0.0, CIEL) as f32));
        self.sound(Sfx::Lamp, Some(p), 0.6);
    }
    pub fn celeste_use(&mut self) {
        let p = self.pl.eye(1.0) + self.pl.dir().as_dvec3() * 0.9;
        let q = p.floor().as_ivec3();
        let p = if blocks::def(self.world.get(q.x, q.y, q.z)).solid { self.pl.eye(1.0) } else { p };
        self.lacher(p - DVec3::Y * 0.3);
        self.spend();
        self.swing = 0.0;
    }
    /// Le soir, un hameau rebâti lâche ses lanternes.
    pub fn fete(&mut self, c: [i32; 3]) {
        if !(0.79..0.86).contains(&env::tod(self.time)) { return; }
        let o = DVec3::new(c[0] as f64, c[1] as f64, c[2] as f64);
        let ici = |l: &&Celeste| (DVec3::from(l.0) - o).length() < 30.0;
        let t = self.meta.celestes.iter().filter(ici).map(|l| self.time - l.1).fold(f64::MAX, f64::min);
        if t < 2.4 { return; }
        if t > 200.0 { self.say(format!("Le soir tombe sur {} : les lanternes montent.", ruins::nom(c))); }
        let l: Vec<DVec3> = self.mobs.iter().filter(|m| m.k == VEILLEUR && m.home == c && m.dead == 0.0).map(|m| m.p).collect();
        if l.is_empty() { return; }
        let p = l[self.rng.int(0, l.len() as i32 - 1) as usize];
        self.lacher(p + DVec3::Y * 1.95);
    }
    fn celestes(&self) -> impl Iterator<Item = (DVec3, f32)> + '_ {
        self.meta.celestes.iter().map(|l| (place(l, self.time), flamme(l, self.time))).filter(|l| l.1 > 0.0)
    }
    /// Lumière reçue, telle que l'encre la craint.
    pub fn celeste_light(&self, p: DVec3) -> f32 {
        self.celestes().map(|l| 14.0 * l.1 * (1.0 - (l.0 - p).length() as f32 / PORTEE).max(0.0)).fold(0.0, f32::max)
    }
    pub fn celeste_lamps(&self, cam: DVec3) -> Vec<Vec4> {
        let mut l: Vec<Vec4> = self.celestes().map(|l| (l.0 - cam).as_vec3().extend(PORTEE * l.1)).filter(|v| v.truncate().length() < 60.0).collect();
        l.sort_by(|a, b| a.truncate().length().total_cmp(&b.truncate().length()));
        l.truncate(4);
        l
    }
    pub fn celeste_geo(&self, cam: DVec3, out: &mut Vec<EV>) {
        for (p, k) in self.celestes() {
            let o = (p - cam).as_vec3();
            let d = o.length();
            if d > 700.0 { continue; }
            // au loin elle garde la taille d'un astre
            let s = (d / 75.0).max(1.0);
            let v = k * (0.90 + 0.10 * (self.clock * 7.0 + p.x as f32).sin());
            let col = |c: [f32; 3], f: f32, a: f32| [(c[0] * v * f) as u8, (c[1] * v * f) as u8, (c[2] * v * f) as u8, (a * k) as u8];
            let mut bloc = |r: f32, a: f32, b: f32, c: [u8; 4], t: u32| models::cuboid(o + Vec3::new(-r, a, -r) * s, o + Vec3::new(r, b, r) * s, c, t, out);
            bloc(0.20, -0.34, -0.12, col([255.0, 214.0, 120.0], 0.95, 230.0), LUM);
            bloc(0.27, -0.12, 0.18, col([255.0, 170.0, 74.0], 0.88, 130.0), LUM);
            bloc(0.22, 0.18, 0.32, col([240.0, 128.0, 54.0], 0.75, 60.0), LUM);
            if d < 90.0 {
                bloc(0.215, -0.40, -0.34, [92, 62, 40, 255], FLAT);
                bloc(0.285, 0.02, 0.05, [120, 78, 46, 255], FLAT);
                bloc(0.12, 0.32, 0.36, [92, 62, 40, 255], FLAT);
            }
        }
    }
}
