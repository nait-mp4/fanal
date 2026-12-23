//! Le gobe-lueur : un batracien des grottes au ventre de lampion. Il avale les torches qu'on y laisse,
//! les recrache si on le bouscule, et s'attache à qui le nourrit de lumière : une lanterne vivante.
use crate::blocks::*;
use crate::game::Game;
use crate::items::{self, Stack};
use crate::player::Glow;
use crate::mobs::{fwd, yaw_of, Mob, St};
use crate::survie::Sfx;
use glam::{DVec3, IVec3, Mat4, Vec3, Vec4};

pub const GOBE: u8 = 10;
/// Lumières qu'il peut garder ; plein, il n'en cherche plus.
pub const PLEIN: u8 = 3;

/// Rayon éclairé selon ce qu'il a avalé.
pub fn portee(var: u8) -> f32 {
    if var == 0 { 0.0 } else { 5.0 + 2.5 * var.min(PLEIN) as f32 }
}

/// D'où part sa lumière : juste devant le ventre.
fn foyer(m: &Mob) -> DVec3 {
    m.p + DVec3::Y * 0.45 + (fwd(m.yaw) * 0.6).as_dvec3()
}
impl Game {
    pub fn think_gobe(&mut self, m: &mut Mob) {
        let me = self.pl.pos;
        let to = (me - m.p).as_vec3();
        let d = Vec3::new(to.x, 0.0, to.z).length();
        // resté trop loin derrière, il rejoint son porteur de lumière d'un bond hors de vue
        if m.tame && (to.length() > 26.0 && to.length() < 90.0) && self.pl.ground && !self.pl.fly {
            let q = me - (self.pl.dir() * Vec3::new(1.0, 0.0, 1.0)).normalize_or(Vec3::Z).as_dvec3() * 2.0;
            let k = q.floor().as_ivec3();
            let vide = |y: i32| !def(self.world.get(k.x, k.y + y, k.z)).solid;
            if vide(0) && vide(1) && !vide(-1) {
                m.p = DVec3::new(k.x as f64 + 0.5, k.y as f64 + 0.05, k.z as f64 + 0.5);
                m.prev = m.p;
                m.vel = Vec3::ZERO;
            }
        }
        // une torche à portée ?
        if m.st != St::Flee && m.st != St::Strike && !m.tame && m.var < PLEIN && m.cool <= 0.0 {
            m.cool = 0.4;
            let c = m.p + DVec3::Y * 0.6;
            let mut best = 13.0;
            let mut vu = None;
            for l in &self.near_lamps {
                let q = IVec3::new(l.x as i32, l.y as i32, l.z as i32);
                let o = q.as_dvec3() + DVec3::splat(0.5);
                let k = (o - c).length();
                if k < best && (o.y - c.y).abs() < 4.0 && id(self.world.get(q.x, q.y, q.z)) == TORCHE && self.sees(c, o) { best = k; vu = Some(q); }
            }
            match vu {
                Some(q) => {
                    m.goal = q.as_dvec3() + DVec3::splat(0.5);
                    m.set(if (m.goal - c).length() < 2.6 { St::Strike } else { St::Hunt });
                }
                None if m.st == St::Hunt => m.set(St::Idle),
                None => {}
            }
        }
        if m.tame && m.st != St::Follow && d > 4.0 { m.set(St::Follow); }
        let g = (m.goal - m.p).as_vec3();
        let (mut cap, mut elan, mut pause) = (Vec3::ZERO, 2.6, 0.9);
        match m.st {
            St::Strike => {
                // la langue part, la torche suit
                m.turn(yaw_of(g), 0.2);
                let q = m.goal.floor().as_ivec3();
                let s = self.world.get(q.x, q.y, q.z);
                if m.st_t > 0.28 && id(s) == TORCHE {
                    self.put(q, 0);
                    m.var += 1;
                    let c = m.p + DVec3::Y * 0.5;
                    for i in 0..14 {
                        let k = i as f64 / 14.0;
                        self.spark(m.goal.lerp(c, k), (c - m.goal).as_vec3() * 1.2, [1.0, 0.72, 0.3], 0.05, 0.35 + 0.3 * k as f32, 0.0, true);
                    }
                    self.sound(Sfx::Eat, Some(c), 0.7);
                    if (me - m.p).length() < 24.0 && !self.meta.creative { self.say("Un gobe-lueur a avalé une torche."); }
                }
                if m.st_t > 0.75 { m.set(St::Idle); m.cool = 2.0; }
            }
            St::Hunt => { cap = g; elan = 3.6; pause = 0.30; }
            St::Flee => {
                cap = -to;
                elan = 4.6;
                pause = 0.12;
                if m.st_t > 5.0 { m.set(St::Idle); }
            }
            St::Follow => {
                if d > 3.0 { cap = to; elan = if d > 9.0 { 5.2 } else { 3.4 }; pause = if d > 9.0 { 0.10 } else { 0.35 }; } else { m.set(St::Idle); }
            }
            _ => {
                if d < 7.0 { m.turn(yaw_of(to), 0.03); }
                if self.rng.f() < 0.004 {
                    let a = self.rng.f() * std::f32::consts::TAU;
                    cap = Vec3::new(a.cos(), 0.0, a.sin());
                    pause = 0.0;
                }
                if self.rng.f() < 0.0016 { self.sound(Sfx::Mob(GOBE, 0), Some(m.p), 0.6); }
            }
        }
        cap.y = 0.0;
        // il ne marche pas : il saute
        if cap.length() > 0.4 && (m.ground || m.wet) && m.walk > pause {
            let v = self.steer(m, cap.normalize(), 4, 99.0);
            if v != Vec3::ZERO {
                m.yaw = yaw_of(v);
                m.vel = v * elan + Vec3::Y * 7.6;
                m.ground = false;
                self.sound(Sfx::Mob(GOBE, 3), Some(m.p), 0.35);
            }
            m.walk = 0.0;
        }
        let w = m.walk;
        let air = !m.ground;
        self.walk_phys(m, Vec3::ZERO, 0.0);
        // `walk` compte ici les secondes passées au sol
        m.walk = if m.ground { if air { 0.0 } else { w + crate::mobs::STEP } } else { w };
        m.amp = m.amp * 0.8 + if m.ground { 0.0 } else { 0.2 };
    }
    /// Bousculé, il rend ce qu'il a pris.
    pub fn gobe_rend(&mut self, m: &mut Mob) {
        let c = m.p + DVec3::Y * 0.6;
        if m.var > 0 && !self.meta.creative { self.spill(c, Stack::new(TORCHE as u16, m.var as u16)); }
        for _ in 0..m.var * 8 {
            let r = Vec3::new(self.rng.f() - 0.5, self.rng.f(), self.rng.f() - 0.5);
            self.spark(c, r * 4.0 + Vec3::Y, [1.0, 0.75, 0.35], 0.05, 0.8, 4.0, true);
        }
        m.var = 0;
        m.cool = 14.0;
        if !m.tame { m.set(St::Flee); }
    }
    /// Offrir de la lumière.
    pub fn gobe_nourrir(&mut self, i: usize) -> bool {
        let h = self.held().id;
        let n = if h == TORCHE as u16 { 1 } else if h == items::LUEUR || h == LANTERNE as u16 { PLEIN } else { return false };
        let m = &mut self.mobs[i];
        if m.var >= PLEIN && m.tame { return false; }
        m.var = (m.var + n).min(PLEIN);
        m.hp = 10.0;
        m.set(St::Idle);
        let neuf = m.var >= PLEIN && !m.tame;
        m.tame |= neuf;
        let p = m.p + DVec3::Y * 0.7;
        let reste = PLEIN - m.var;
        self.spend();
        self.swing = 1.0;
        self.sound(Sfx::Mob(GOBE, 0), Some(p), 0.9);
        self.sound(Sfx::Eat, Some(p), 0.5);
        for _ in 0..12 {
            let r = Vec3::new(self.rng.f() - 0.5, self.rng.f(), self.rng.f() - 0.5);
            self.spark(p, r * 1.6, [1.0, 0.78, 0.4], 0.05, 1.0, -1.0, true);
        }
        if neuf { self.say("Repu, le gobe-lueur éclairera vos pas."); } else if reste > 0 { self.say(format!("Le gobe-lueur en veut encore {reste}.")); }
        true
    }
    /// Compagnon le plus proche : il remplace le fanal porté.
    pub fn gobe_proche(&self) -> Option<Glow> {
        self.mobs.iter().filter(|m| m.k == GOBE && m.tame && m.var > 0 && m.dead == 0.0).map(|m| (foyer(m), portee(m.var), (m.p - self.pl.pos).length()))
            .filter(|k| k.2 < 14.0).min_by(|a, b| a.2.total_cmp(&b.2)).map(|k| Glow { pos: k.0, r: k.1 })
    }
    pub fn gobe_lamps(&self, cam: DVec3) -> Vec<Vec4> {
        let mut l: Vec<Vec4> = self.mobs.iter().filter(|m| m.k == GOBE && m.var > 0 && m.dead == 0.0)
            .map(|m| (foyer(m) - cam).as_vec3().extend(portee(m.var))).filter(|v| v.truncate().length() < 60.0).collect();
        l.sort_by(|a, b| a.truncate().length().total_cmp(&b.truncate().length()));
        l.truncate(3);
        l
    }
    /// Lumière qu'il répand, telle que l'encre la craint.
    pub fn gobe_light(&self, p: DVec3) -> f32 {
        self.mobs.iter().filter(|m| m.k == GOBE && m.var > 0 && m.dead == 0.0).map(|m| 14.0 * (1.0 - (m.p + DVec3::Y * 0.5 - p).length() as f32 / portee(m.var)).max(0.0)).fold(0.0, f32::max)
    }
}

/// Membres : corps, ventre éteint, ventre allumé, tête, mâchoire, patte arrière, patte avant, langue.
pub fn pose(m: &Mob, clock: f32) -> Vec<(usize, Mat4)> {
    let t = |x: f32, y: f32, z: f32| Mat4::from_translation(Vec3::new(x, y, z) / 16.0);
    let (rx, ry, rz) = (Mat4::from_rotation_x, Mat4::from_rotation_y, Mat4::from_rotation_z);
    let sc = |x: f32, y: f32, z: f32| Mat4::from_scale(Vec3::new(x, y, z));
    let c = clock + m.seed * 20.0;
    let a = m.amp;
    let souffle = 1.0 + 0.03 * (c * 2.4).sin();
    // tassé avant le saut et à la réception, étiré en l'air
    let tasse = if m.ground { 0.12 * (1.0 - (m.walk * 5.0).min(1.0)) } else { 0.0 };
    let b = rx(a * 0.35 * (m.vel.y / 8.0).clamp(-1.0, 1.0)) * sc(1.0 + tasse, 1.0 - tasse * 1.6, 1.0 + tasse) * t(0.0, 0.5 * (c * 2.4).sin(), 0.0);
    let gueule = if m.st == St::Strike { (m.st_t * 9.0).min(1.0) * ((0.75 - m.st_t) * 6.0).clamp(0.0, 1.0) } else { 0.10 * (c * 0.7).sin().max(0.0).powi(8) };
    let g = 1.0 + 0.10 * m.var as f32;
    let mut o = vec![(0, b)];
    o.push((if m.var > 0 { 2 } else { 1 }, b * t(0.0, 5.0, -2.0) * sc(g * souffle, g * souffle, g)));
    let h = b * t(0.0, 8.0, -3.0) * ry((c * 0.41).sin().powi(3) * 0.35 * (1.0 - gueule));
    o.push((3, h * rx(gueule * 0.62)));
    o.push((4, h * rx(-gueule * 0.45)));
    for s in [1.0f32, -1.0] {
        let y = ry(if s < 0.0 { std::f32::consts::PI } else { 0.0 });
        // le miroir gauche tourne d'un demi-tour : l'angle s'inverse avec lui
        o.push((5, b * t(5.4 * s, 5.0, 4.5) * rx(a * 1.25) * y));
        o.push((6, b * t(4.8 * s, 5.0, -4.6) * rx(-a * 0.8) * rz(0.1 * s) * y));
    }
    if m.st == St::Strike && m.st_t < 0.42 {
        let d = (m.goal - m.p).as_vec3() - Vec3::Y * 0.5;
        let l = (d.length() * 16.0 - 6.0).max(1.0) * (std::f32::consts::PI * (m.st_t / 0.42)).sin();
        let pente = d.y.atan2(Vec3::new(d.x, 0.0, d.z).length());
        o.push((7, b * t(0.0, 8.0, -6.0) * rx(pente) * sc(1.0, 1.0, l / 8.0)));
    }
    o
}
