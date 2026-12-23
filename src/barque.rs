//! Barque : coque posée sur l'eau, deux rames, une lampe à la proue.
use crate::blocks::*;
use crate::game::Game;
use crate::input::Input;
use crate::items::{self, Stack};
use crate::player::{raycast, sweep, Aabb, Wish};
use crate::render::EInst;
use crate::survie::Sfx;
use glam::{DVec3, IVec3, Mat4, Vec3, Vec4};
use std::f32::consts::{PI, TAU};

/// Enfoncement de la coque, et siège du rameur.
const ASSISE: f64 = 0.62;
#[derive(Clone)]
pub struct Barque {
    pub p: DVec3,
    pub prev: DVec3,
    pub v: Vec3,
    pub yaw: f32,
    pub prev_yaw: f32,
    spin: f32,
    /// phase et vigueur des rames, gauche et droite
    pub ram: [f32; 2],
    pub amp: [f32; 2],
    houle: f32,
    pub flot: bool,
}
impl Barque {
    pub fn new(p: DVec3, yaw: f32) -> Barque {
        Barque { p, prev: p, v: Vec3::ZERO, yaw, prev_yaw: yaw, spin: 0.0, ram: [0.0; 2], amp: [0.0; 2], houle: 0.0, flot: false }
    }
    pub fn cap(&self) -> Vec3 {
        Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos())
    }
    pub fn siege(&self) -> DVec3 {
        self.p - (self.cap() * 0.30).as_dvec3() - DVec3::Y * ASSISE
    }
    pub fn proue(&self) -> DVec3 {
        self.p + (self.cap() * 1.25).as_dvec3() + DVec3::Y * 1.05
    }
    pub fn corps(&self) -> Aabb {
        Aabb::feet(self.p, 0.62, 0.6)
    }
}
impl Game {
    /// Hauteur de la surface à cet endroit, si le point est au voisinage de l'eau.
    fn surface(&self, p: DVec3) -> Option<f64> {
        let q = p.floor().as_ivec3();
        for y in (q.y - 1..=q.y + 2).rev() {
            let s = self.world.get(q.x, y, q.z);
            if wet(s) { return Some(y as f64 + 0.875); }
        }
        None
    }
    pub fn barques_step(&mut self, w: &Wish, dt: f32) {
        let mut l = std::mem::take(&mut self.barques);
        let g = self.glow();
        for (i, b) in l.iter_mut().enumerate() {
            b.prev = b.p;
            b.prev_yaw = b.yaw;
            if !self.world.loaded(b.p.x.floor() as i32, b.p.z.floor() as i32) { continue; }
            let moi = self.bord == Some(i);
            let (av, cote) = if moi { (w.fwd, w.side) } else { (0.0, 0.0) };
            let top = self.surface(b.p);
            b.flot = top.is_some_and(|t| b.p.y < t + 0.12);
            // chaque rame tire selon l'allure et le virage
            let tire = [av + cote * 0.8, av - cote * 0.8];
            for k in 0..2 {
                b.amp[k] += (tire[k].abs().min(1.0) - b.amp[k]) * dt * 5.0;
                let avant = (b.ram[k] / TAU).floor();
                b.ram[k] += tire[k].clamp(-1.0, 1.0) * dt * if w.sprint { 6.4 } else { 4.8 };
                if (b.ram[k] / TAU).floor() != avant && b.flot && b.amp[k] > 0.3 {
                    let c = b.cap();
                    let s = if k == 0 { -1.0 } else { 1.0 };
                    let at = b.p + Vec3::new(-c.z * s * 1.55, 0.05, c.x * s * 1.55).as_dvec3();
                    self.sound(Sfx::Splash, Some(at), 0.16);
                    for _ in 0..7 {
                        let r = Vec3::new(self.rng.f() - 0.5, 0.6 + self.rng.f(), self.rng.f() - 0.5);
                        self.spark(at, r * 1.7, [0.75, 0.90, 0.95], 0.035, 0.6, 9.0, false);
                    }
                }
            }
            if b.flot {
                let c = b.cap();
                b.v += c * av * dt * if w.sprint && moi { 5.5 } else { 4.0 } * if av < 0.0 { 0.5 } else { 1.0 };
                b.spin += -cote * dt * 3.6;
                // la quille file droit, dérape peu
                let long = c * b.v.dot(c);
                let mut lat = b.v - long;
                lat.y = 0.0;
                b.v -= lat * (dt * 3.2).min(1.0) + long * dt * 0.62;
                b.v.y += ((top.unwrap() - b.p.y) as f32 * 42.0 - b.v.y * 7.0) * dt;
                b.spin -= b.spin * (dt * 2.6).min(1.0);
            } else {
                b.v.y -= 22.0 * dt;
                b.v.x *= 1.0 - (dt * 4.0).min(1.0);
                b.v.z *= 1.0 - (dt * 4.0).min(1.0);
                b.spin *= 1.0 - (dt * 6.0).min(1.0);
            }
            let r = sweep(&self.world, &[], b.corps(), (b.v * dt).as_dvec3(), 0.0, &g);
            b.p += r.d;
            let choc = b.v.length();
            if r.hit[0] { b.v.x *= -0.25; }
            if r.hit[1] { b.v.y = 0.0; }
            if r.hit[2] { b.v.z *= -0.25; }
            if (r.hit[0] || r.hit[2]) && choc > 2.0 { self.sound(Sfx::Land(Snd::Wood), Some(b.p), 0.5); }
            let d = b.spin * dt;
            b.yaw += d;
            b.houle += dt;
            if moi {
                self.pl.yaw = (self.pl.yaw + d).rem_euclid(TAU);
                // sillage
                let v = Vec3::new(b.v.x, 0.0, b.v.z);
                if v.length() > 2.2 && self.rng.f() < dt * v.length() * 5.0 {
                    let s = if self.rng.f() < 0.5 { -0.5 } else { 0.5 };
                    let c = b.cap();
                    let at = b.p + (Vec3::new(-c.z * s, 0.06, c.x * s) + c * (0.9 - 1.8 * self.rng.f())).as_dvec3();
                    let r = self.rng.f();
                    self.spark(at, Vec3::new(-c.z * s, 0.9 * r, c.x * s) * 1.4, [0.80, 0.93, 0.96], 0.03, 0.5, 6.0, false);
                }
            }
        }
        self.barques = l;
        if let Some(i) = self.bord {
            let Some(b) = self.barques.get(i) else { self.bord = None; return };
            let (p, v) = (b.siege(), b.v);
            self.pl.prev = self.pl.pos;
            self.pl.pos = p;
            self.pl.vel = v;
            self.pl.peak = p.y;
            self.pl.fly = false;
            (self.pl.water, self.pl.eye_water, self.pl.ground, self.pl.ladder, self.pl.sprint) = (false, false, false, false, false);
            self.pl.bob_amt *= 0.9;
            self.pl.sneak *= 0.8;
            self.pl.smooth_y *= 0.8;
            self.pl.dip *= 0.8;
            self.pl.tilt *= 0.9;
        }
    }
    /// Barque visée, plus proche que tout bloc.
    fn barque_visee(&self) -> Option<usize> {
        let (o, d) = (self.pl.eye(self.alpha as f64), self.pl.dir().as_dvec3());
        let lim = self.aim.as_ref().map_or(3.8, |h| (h.t as f64).min(3.8));
        self.barques.iter().enumerate().filter(|(i, _)| self.bord != Some(*i)).filter_map(|(i, b)| {
            let b = Aabb::feet(b.p - DVec3::Y * 0.1, 0.85, 0.75);
            let k = DVec3::ONE / d;
            let (t0, t1) = ((b.a - o) * k, (b.b - o) * k);
            let (a, z) = (t0.min(t1).max_element().max(0.0), t0.max(t1).min_element());
            (a <= z && a < lim).then_some((i, a))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|a| a.0)
    }
    /// Clics sur l'eau ou la barque ; vrai si l'action est prise.
    pub fn barque_act(&mut self, inp: &Input) -> bool {
        if let Some(i) = self.barque_visee() {
            if inp.lmb_p {
                self.swing = 1.0;
                self.barques.remove(i);
                self.bord = self.bord.map(|b| if b > i { b - 1 } else { b });
                self.sound(Sfx::Break(Snd::Wood), None, 0.7);
                if !self.meta.creative {
                    let left = items::give(&mut self.inv, Stack::new(items::BARQUE, 1));
                    if !left.empty() { self.throw(left); }
                }
                return true;
            }
            if inp.rmb_p {
                self.bord = Some(i);
                self.helm = None;
                self.flag(crate::carnet::MER);
                self.sound(Sfx::Land(Snd::Wood), None, 0.5);
                self.say("Avant et arrière pour ramer, côtés pour virer, Maj pour descendre.");
                return true;
            }
        }
        if inp.rmb_p && self.held().id == items::BARQUE && !self.held().empty() && self.bord.is_none() {
            let (o, d) = (self.pl.eye(self.alpha as f64), self.pl.dir());
            let h = raycast(o, d, 5.5, true, &|x, y, z| self.world.get(x, y, z), &|_, _, _, _| true);
            let ok = h.as_ref().filter(|h| id(h.s) == EAU && h.n.y > 0).map(|h| h.pos.as_dvec3() + h.at.as_dvec3());
            match ok {
                Some(p) => {
                    self.barques.push(Barque::new(p + DVec3::Y * 0.05, self.pl.yaw));
                    self.spend();
                    self.swing = 1.0;
                    self.sound(Sfx::Splash, Some(p), 0.5);
                }
                None => self.say("La barque se pose sur l'eau."),
            }
            return true;
        }
        false
    }
    /// Descendre : berge voisine d'abord, sinon l'eau à côté.
    pub fn descendre(&mut self) {
        let Some(b) = self.bord.take().and_then(|i| self.barques.get(i)) else { return };
        let p = b.p;
        let free = |q: IVec3| !def(self.world.get(q.x, q.y, q.z)).solid && !wet(self.world.get(q.x, q.y, q.z));
        let mut best: Option<(f64, DVec3)> = None;
        let c = p.floor().as_ivec3();
        for dz in -3..=3 {
            for dx in -3..=3 {
                for dy in 0..=2 {
                    let q = c + IVec3::new(dx, dy, dz);
                    if !free(q) || !free(q + IVec3::Y) || !def(self.world.get(q.x, q.y - 1, q.z)).solid { continue; }
                    let at = q.as_dvec3() + DVec3::new(0.5, 0.02, 0.5);
                    let d = (at - p).length();
                    if best.map_or(true, |b| d < b.0) { best = Some((d, at)); }
                }
            }
        }
        let at = best.map_or(p + DVec3::Y * 0.7, |b| b.1);
        self.pl.pos = at;
        self.pl.prev = at;
        self.pl.vel = Vec3::ZERO;
        self.pl.peak = at.y;
    }
    pub fn barque_geo(&self, rigs: &[Vec<usize>], cam: DVec3, out: &mut Vec<(usize, EInst)>) {
        let r = &rigs[crate::sculpt::BARQUE];
        for b in &self.barques {
            let p = b.prev.lerp(b.p, self.alpha as f64);
            let rel = (p - cam).as_vec3();
            if rel.length() > 120.0 { continue; }
            let yaw = b.prev_yaw + (b.yaw - b.prev_yaw) * self.alpha;
            let k = if b.flot { 1.0 } else { 0.0 };
            let v = Vec3::new(b.v.x, 0.0, b.v.z).length();
            let w = Mat4::from_translation(rel - Vec3::Y * 2.0 / 16.0) * Mat4::from_rotation_y(yaw)
                * Mat4::from_rotation_z(((b.houle * 1.3).sin() * 0.022 + b.spin * 0.05) * k) * Mat4::from_rotation_x((b.houle * 0.9).sin() * 0.018 * k + v * 0.008);
            let mut put = |i: usize, m: Mat4| out.push((r[i], self.inst(m, p + DVec3::Y * 0.6, Vec4::ZERO)));
            put(0, w);
            let lamp = w * Mat4::from_translation(Vec3::new(0.0, 19.5, -21.0) / 16.0) * Mat4::from_rotation_x((b.houle * 1.7).sin() * 0.12);
            put(1, lamp);
            for (n, s) in [(0usize, -1.0f32), (1, 1.0)] {
                let (sin, cos) = b.ram[n].sin_cos();
                let a = b.amp[n];
                // au repos, les rames reposent le long du bord
                let sweep = 0.55 * cos * a + (1.0 - a) * 0.95;
                let dip = -0.30 + 0.22 * sin * a + 0.18 * (1.0 - a);
                let m = w * Mat4::from_translation(Vec3::new(9.2 * s, 9.5, 1.0) / 16.0);
                let m = if s > 0.0 { m * Mat4::from_rotation_y(-sweep) } else { m * Mat4::from_rotation_y(PI + sweep) };
                put(2, m * Mat4::from_rotation_z(dip));
            }
        }
    }
}
