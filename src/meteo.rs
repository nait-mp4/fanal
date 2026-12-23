//! Météo : averses, neige, orages, sols mouillés, arc-en-ciel. Déduite de la graine et de l'heure, donc jamais à sauvegarder.
use crate::blocks::*;
use crate::env::{self, DAY};
use crate::game::Game;
use crate::gen::{Biome, H};
use crate::mobs::hostile;
use crate::models::{self, LUM};
use crate::noise::{hash3, lerp, smooth, unit};
use crate::render::{Sky, EV};
use crate::survie::Sfx;
use glam::{DVec3, IVec3, Vec3, Vec4};

const N: i32 = 48;
const LONG: f64 = 210.0;

#[derive(Default)]
pub struct Meteo {
    pub rain: f32,
    pub snow: f32,
    pub storm: f32,
    pub wet: f32,
    pub cover: f32,
    pub flash: f32,
    /// impose un temps (captures et tests) : intensité 0..1
    pub force: Option<f32>,
    top: Vec<(i32, i32, i32)>,
    row: usize,
    next: f32,
    bolt: Option<(DVec3, u32, f32)>,
    thunder: Vec<(f32, f32)>,
}
/// Intensité de la perturbation 0..1 à un instant donné.
pub fn trouble(seed: u32, time: f64) -> f32 {
    let t = time / LONG;
    let k = t.floor();
    let v = |i: f64| unit(hash3(seed ^ 0x3E7E0, i as i32, 77, 5));
    let f = smooth(0.0, 1.0, (t - k) as f32);
    let x = lerp(v(k), v(k + 1.0), f);
    // la première journée reste claire
    smooth(0.60, 0.84, x) * smooth(0.80, 0.95, (time / DAY) as f32)
}
impl Meteo {
    /// Voile gris du ciel selon la force du temps.
    pub fn veil(&self) -> f32 {
        self.rain.max(self.snow * 0.8)
    }
    pub fn apply(&self, s: &mut Sky) {
        let k = self.veil();
        if k < 0.001 && self.flash <= 0.0 {
            return;
        }
        let l = s.hor.dot(Vec3::new(0.3, 0.5, 0.2));
        let grey = Vec3::new(0.80, 0.90, 1.04) * l * lerp(0.62, 0.40, self.storm);
        s.zen = s.zen.lerp(grey * 0.62, 0.88 * k);
        s.hor = s.hor.lerp(grey, 0.88 * k);
        s.glow *= 1.0 - 0.92 * k;
        s.light_col *= 1.0 - 0.88 * k;
        let a = s.amb.dot(Vec3::new(0.3, 0.5, 0.2));
        s.amb = s.amb.lerp(Vec3::new(0.86, 0.95, 1.08) * a * lerp(1.0, lerp(0.70, 1.0, s.night), self.storm), k);
        s.fog += 0.0042 * k + 0.004 * self.snow;
        s.clouds += 0.42 * k;
        if self.flash > 0.0 {
            let f = self.flash * self.flash;
            s.amb += Vec3::new(0.75, 0.85, 1.25) * f * 1.3;
            s.hor += Vec3::new(0.55, 0.62, 0.95) * f;
            s.zen += Vec3::new(0.35, 0.40, 0.75) * f;
        }
    }
}

impl Game {
    /// Marée d'encre telle que la vivent les terres : la pluie la lave, chaque phare éveillé l'affaiblit.
    pub fn ink(&self) -> (f32, f32) {
        let (l, d) = env::ink(self.time);
        let down = 5.0 * self.sky.rain + (self.meta.phares.len() as f32 * 0.8).min(9.0);
        (l - down * d, d * (1.0 - 0.35 * self.sky.rain))
    }
    pub fn wx(&self) -> Vec4 {
        let bow = (self.sky.wet * 1.6 - self.sky.veil() * 2.2).clamp(0.0, 1.0);
        Vec4::new(self.sky.rain, self.sky.snow, self.sky.wet, bow)
    }
    pub fn meteo_step(&mut self, dt: f32) {
        let k = self.sky.force.unwrap_or_else(|| trouble(self.meta.seed, self.time));
        let p = self.pl.pos.floor().as_ivec3();
        let s = self.world.gen.surf(p.x, p.z);
        let cold = self.world.gen.snowy(&s, p.x, p.z) || s.t < -0.40 && p.y > 100 || p.y > 190;
        let dry = s.biome == Biome::Dunes;
        let (r, n) = if cold { (0.0, k) } else if dry { (0.0, 0.0) } else { (k, 0.0) };
        let q = if self.sky.force.is_some() { 1.0 } else { (dt * 0.35).min(1.0) };
        let y = &mut self.sky;
        y.rain += (r - y.rain) * q;
        y.snow += (n - y.snow) * q;
        y.storm += (smooth(0.80, 0.98, k) * (1.0 - n) * !dry as u8 as f32 - y.storm) * q;
        let up = y.rain * dt * 0.10 - (1.0 - y.rain) * dt * 0.012;
        y.wet = if y.force.is_some() { y.rain } else { (y.wet + up).clamp(0.0, 1.0) };
        y.cover = if y.force.is_some() { n } else { (y.cover + y.snow * dt * 0.022 - (1.0 - y.snow) * dt * if cold { 0.004 } else { 0.05 }).clamp(0.0, 1.0) };
        y.flash = (y.flash - dt * 3.2).max(0.0);
        if let Some(b) = &mut y.bolt {
            b.2 -= dt;
            if b.2 <= 0.0 { y.bolt = None; }
        }
        for t in &mut y.thunder { t.0 -= dt; }
        let go: Vec<f32> = y.thunder.iter().filter(|t| t.0 <= 0.0).map(|t| t.1).collect();
        y.thunder.retain(|t| t.0 > 0.0);
        for v in go { self.sound(Sfx::Thunder, None, v); }
        if self.sky.storm > 0.3 {
            self.sky.next -= dt * self.sky.storm;
            if self.sky.next < 0.0 {
                self.sky.next = 5.0 + 14.0 * self.rng.f();
                self.strike_bolt();
            }
        }
        if self.sky.veil() > 0.01 { self.scan_tops(p); self.drip(dt); }
    }
    pub fn strike_bolt(&mut self) {
        let a = self.rng.f() * std::f32::consts::TAU;
        let r = 45.0 + 160.0 * self.rng.f() * self.rng.f().max(0.2);
        let (x, z) = (self.pl.pos.x + (a.cos() * r) as f64, self.pl.pos.z + (a.sin() * r) as f64);
        let (ix, iz) = (x.floor() as i32, z.floor() as i32);
        let y = (60..H - 1).rev().find(|y| self.world.get(ix, *y, iz) != 0).unwrap_or(self.world.gen.surf(ix, iz).h as i32);
        self.sky.bolt = Some((DVec3::new(x, y as f64 + 1.0, z), self.rng.int(0, 1 << 30) as u32, 0.30));
        self.sky.flash = 1.0;
        self.sky.thunder.push((r / 90.0, (1.25 - r / 230.0).max(0.35)));
        // la foudre dissipe les bêtes d'encre qu'elle frôle
        let at = DVec3::new(x, y as f64, z);
        for m in self.mobs.iter_mut().filter(|m| hostile(m.k) && (m.p - at).length() < 7.0) { m.hp = 0.0; }
        for _ in 0..30 {
            let v = Vec3::new(self.rng.f() - 0.5, self.rng.f(), self.rng.f() - 0.5) * 9.0;
            self.spark(at + DVec3::Y, v, [0.8, 0.9, 1.0], 0.07, 0.8, 14.0, true);
        }
    }
    /// Premier obstacle sous le ciel, par colonnes, rafraîchi par bandes.
    fn scan_tops(&mut self, c: IVec3) {
        if self.sky.top.is_empty() { self.sky.top = vec![(i32::MIN, 0, 0); (N * N) as usize]; }
        for _ in 0..6 {
            let j = self.sky.row as i32 % N;
            self.sky.row += 1;
            for i in 0..N {
                let (x, z) = (c.x - N / 2 + (i - (c.x - N / 2)).rem_euclid(N), c.z - N / 2 + (j - (c.z - N / 2)).rem_euclid(N));
                let hi = (c.y + 22).min(H - 1);
                let y = if self.world.sky_light(x, hi, z) < 14 { H } else {
                    (c.y - 24..hi).rev().find(|y| { let s = self.world.get(x, *y, z); s != 0 && (def(s).solid || wet(s)) }).unwrap_or(c.y - 24)
                };
                self.sky.top[(j * N + i) as usize] = (x, z, y);
            }
        }
    }
    pub fn top_at(&self, x: i32, z: i32) -> Option<i32> {
        let t = self.sky.top.get((z.rem_euclid(N) * N + x.rem_euclid(N)) as usize)?;
        (t.0 == x && t.1 == z).then_some(t.2)
    }
    fn drip(&mut self, dt: f32) {
        let n = self.sky.rain * dt * 420.0;
        let k = n as i32 + (self.rng.f() < n.fract()) as i32;
        let sk = env::sky(self.time);
        let l = (sk.amb.y * 0.9 + 0.05).sqrt().min(0.9);
        for _ in 0..k {
            let (a, r) = (self.rng.f() * 6.283, 11.0 * self.rng.f().sqrt());
            let (x, z) = (self.pl.pos.x + (a.cos() * r) as f64, self.pl.pos.z + (a.sin() * r) as f64);
            let Some(y) = self.top_at(x.floor() as i32, z.floor() as i32) else { continue };
            if y >= H || (y as f64 - self.pl.pos.y).abs() > 14.0 { continue; }
            let w = wet(self.world.get(x.floor() as i32, y, z.floor() as i32));
            let v = Vec3::new(self.rng.f() - 0.5, 1.3 + self.rng.f(), self.rng.f() - 0.5) * 1.3;
            self.spark(DVec3::new(x, y as f64 + if w { 0.92 } else { 1.03 }, z), v, [l * 0.80, l * 0.88, l], 0.016, 0.22, 12.0, true);
        }
    }
    /// Filets de pluie, flocons et éclairs.
    pub fn meteo_geo(&self, cam: DVec3, out: &mut Vec<EV>) {
        let y = &self.sky;
        let sk = env::sky(self.time);
        let l = ((sk.amb.y * 0.75 + 0.035) * (1.0 + 2.0 * y.flash)).sqrt().min(1.0);
        let t = self.clock as f64;
        let wrap = |v: f64, c: f64, s: f64| c + (v - c + s * 0.5).rem_euclid(s) - s * 0.5;
        let mut quad = |a: Vec3, b: Vec3, w: f32, c: [f32; 3]| {
            let side = (b - a).cross(a + b).normalize_or(Vec3::X) * w;
            let k = c.map(|v| (v.min(1.0) * 255.0) as u8);
            let v = [a - side, a + side, b + side, b - side].map(|p| EV { p: p.into(), n: [0, 127, 0, 0], uv: [0.0; 2], col: [k[0], k[1], k[2], 0], tex: LUM });
            out.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
        };
        if y.rain > 0.02 && !self.pl.eye_water {
            let slant = Vec3::new(0.10 + 0.12 * y.storm, -1.0, 0.05);
            for i in 0..(2800.0 * y.rain) as i32 {
                let h = |k: i32| unit(hash3(91, i, k, 3)) as f64;
                let sp = 19.0 + 5.0 * h(3);
                // deux couronnes : un rideau proche et dense, un autre jusqu'au loin
                let e = if i % 5 < 2 { 15.0 } else { N as f64 - 4.0 };
                let py = wrap(h(1) * 26.0 - t * sp, cam.y + 3.0, 26.0);
                let px = wrap(h(0) * e, cam.x, e);
                let pz = wrap(h(2) * e, cam.z, e);
                let top = self.top_at(px.floor() as i32, pz.floor() as i32).unwrap_or(H);
                if py < top as f64 + 1.0 { continue; }
                let a = Vec3::new((px - cam.x) as f32, (py - cam.y) as f32, (pz - cam.z) as f32);
                let d = a.length();
                if d < 0.7 { continue; }
                let len = 0.55 + 0.35 * h(4) as f32;
                quad(a, a - slant * len, (0.0055f32).max(d * 0.0007), [l * 0.72, l * 0.82, l * 0.94]);
            }
        }
        if y.snow > 0.02 && !self.pl.eye_water {
            for i in 0..(2200.0 * y.snow) as i32 {
                let h = |k: i32| unit(hash3(92, i, k, 3)) as f64;
                let sp = 1.5 + 1.1 * h(3);
                let sw = (t * (0.7 + h(4)) + h(5) * 6.28).sin() * 0.45;
                let py = wrap(h(1) * 26.0 - t * sp, cam.y + 2.0, 26.0);
                let px = wrap(h(0) * 40.0 + t * 0.7 + sw, cam.x, 40.0);
                let pz = wrap(h(2) * 40.0 + t * 0.4, cam.z, 40.0);
                let top = self.top_at(px.floor() as i32, pz.floor() as i32).unwrap_or(H);
                if py < top as f64 + 1.0 { continue; }
                let a = Vec3::new((px - cam.x) as f32, (py - cam.y) as f32, (pz - cam.z) as f32);
                let s = (0.018 + 0.016 * h(6) as f32).max(a.length() * 0.0011);
                quad(a, a + Vec3::Y * s * 2.0, s, [l, l, l]);
            }
        }
        if let Some((p, seed, life)) = y.bolt {
            // ligne brisée du nuage au sol, avec deux rameaux
            let r = |i: i32, k: i32| unit(hash3(seed, i, k, 8)) - 0.5;
            let base = (p - cam).as_vec3();
            let n = 16;
            let pt = |i: i32| base + Vec3::new(r(i, 0) * 9.0, 110.0 * i as f32 / n as f32, r(i, 1) * 9.0) * if i == 0 { 0.0 } else { 1.0 };
            let on = if (life * 24.0) as i32 % 3 == 1 { 0.35 } else { 1.0 };
            let w = (0.16f32).max(base.length() * 0.0016) * on;
            for i in 0..n {
                quad(pt(i), pt(i + 1), w, [1.0, 1.0, 1.0]);
                if i % 5 == 3 {
                    let mut a = pt(i);
                    for k in 0..4 {
                        let b = a + Vec3::new(r(i, 10 + k) * 14.0, -5.0 - 3.0 * k as f32, r(i, 20 + k) * 14.0);
                        quad(a, b, w * 0.5, [0.85, 0.9, 1.0]);
                        a = b;
                    }
                }
            }
        }
        let _ = models::FLAT;
    }
}
