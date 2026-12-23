//! Créatures : comportements, combat, apparition et animation.
use crate::blocks::*;
use crate::env;
use crate::game::Game;
use crate::gen::{Biome, SEA};
use crate::gobe::GOBE;
use crate::items::{self, Stack};
use crate::models;
use crate::player::{sweep, Aabb};
use crate::render::EInst;
use crate::survie::Sfx;
use glam::{DVec3, IVec3, Mat4, Vec3, Vec4};
use std::f32::consts::{PI, TAU};

pub const MOUTELLE: u8 = 0;
pub const ECHASSIER: u8 = 1;
pub const LAMPYRE: u8 = 2;
pub const ARGENTINE: u8 = 3;
pub const RAIE: u8 = 4;
pub const RODEUR: u8 = 5;
pub const SOUFFLEUR: u8 = 6;
pub const CARAPIER: u8 = 7;
/// Habitant d'un hameau rallumé.
pub const VEILLEUR: u8 = 8;
pub const MEDUSE: u8 = 9;
pub const NAMES: [&str; 10] = ["Moutelle", "Échassier", "Lampyre", "Argentine", "Raie céleste", "Rôdeur d'encre", "Souffleur", "Carapier", "Veilleur", "Méduse veilleuse"];
pub const STEP: f32 = 1.0 / 60.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum St {
    Idle,
    Walk,
    Graze,
    Flee,
    Follow,
    Rise,
    Hunt,
    Strike,
    Back,
    Wind,
    Charge,
    Stun,
}
#[derive(Clone)]
pub struct Mob {
    pub k: u8,
    pub var: u8,
    pub p: DVec3,
    pub prev: DVec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub hp: f32,
    pub ground: bool,
    pub st: St,
    pub st_t: f32,
    pub age: f32,
    pub walk: f32,
    pub amp: f32,
    pub goal: DVec3,
    pub hurt: f32,
    pub dead: f32,
    pub tame: bool,
    pub home: [i32; 3],
    pub seed: f32,
    lift: f32,
    side: f32,
    pub cool: f32,
    a: f32,
    pub size: f32,
    pub wet: bool,
    bump: bool,
}
pub struct Shot {
    pub p: DVec3,
    pub v: Vec3,
    pub life: f32,
}
/// (demi-largeur, hauteur, santé)
pub fn body(k: u8) -> (f64, f64, f32) {
    match k {
        MOUTELLE => (0.46, 1.15, 8.0),
        ECHASSIER => (0.42, 2.5, 9.0),
        LAMPYRE => (0.16, 0.3, 1.0),
        ARGENTINE => (0.16, 0.35, 2.0),
        RODEUR => (0.36, 2.25, 18.0),
        SOUFFLEUR => (0.52, 1.15, 12.0),
        VEILLEUR => (0.30, 1.85, 20.0),
        GOBE => (0.42, 0.85, 8.0),
        MEDUSE => (0.42, 0.9, 4.0),
        _ => (0.70, 1.05, 26.0),
    }
}
pub fn hostile(k: u8) -> bool {
    (RODEUR..=CARAPIER).contains(&k)
}
pub fn fwd(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}
pub fn yaw_of(d: Vec3) -> f32 {
    (-d.x).atan2(-d.z)
}
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
fn flat(d: DVec3) -> Vec3 {
    Vec3::new(d.x as f32, 0.0, d.z as f32)
}
impl Mob {
    pub fn new(k: u8, p: DVec3, seed: f32) -> Mob {
        Mob {
            k, var: 0, p, prev: p, vel: Vec3::ZERO, yaw: seed * TAU, hp: body(k).2, ground: false, st: if k == RODEUR { St::Rise } else { St::Idle }, st_t: 0.0, age: 0.0,
            walk: seed * 9.0, amp: 0.0, goal: p, hurt: 0.0, dead: 0.0, tame: false, home: [0; 3], seed, lift: 0.0, side: if seed > 0.5 { 1.0 } else { -1.0 }, cool: 1.0, a: 0.0,
            size: 0.88 + 0.24 * (seed * 7.3).fract(), wet: false, bump: false,
        }
    }
    pub fn aabb(&self) -> Aabb {
        let (w, h, _) = body(self.k);
        Aabb::feet(self.p, w, h)
    }
    pub fn set(&mut self, s: St) {
        if self.st != s {
            self.st = s;
            self.st_t = 0.0;
        }
    }
    pub fn face(&mut self, d: Vec3) {
        self.turn(yaw_of(d), 0.08);
    }
    pub fn turn(&mut self, to: f32, rate: f32) {
        self.yaw += wrap(to - self.yaw).clamp(-rate, rate);
    }
}
fn ray_box(o: DVec3, d: DVec3, b: &Aabb) -> Option<f64> {
    let i = DVec3::ONE / d;
    let (t0, t1) = ((b.a - o) * i, (b.b - o) * i);
    let a = t0.min(t1).max_element().max(0.0);
    let z = t0.max(t1).min_element();
    (a <= z).then_some(a)
}

impl Game {
    fn hard(&self, p: IVec3) -> bool {
        def(self.world.get(p.x, p.y, p.z)).solid
    }
    fn wet_at(&self, p: DVec3) -> bool {
        let q = p.floor().as_ivec3();
        wet(self.world.get(q.x, q.y, q.z))
    }
    /// Cherche un cap praticable proche de `d` : ni mur, ni gouffre, ni trop de lumière pour les bêtes d'encre.
    pub fn steer(&mut self, m: &mut Mob, d: Vec3, drop: i32, lmax: f32) -> Vec3 {
        let (w, h, _) = body(m.k);
        for i in 0..8 {
            let a = [0.0f32, 0.5, -0.5, 1.05, -1.05, 1.7, -1.7, 2.6][i] * m.side;
            let (s, c) = a.sin_cos();
            let v = Vec3::new(d.x * c - d.z * s, 0.0, d.x * s + d.z * c);
            let q = m.p + (v * (w as f32 + 0.7)).as_dvec3();
            let f = q.floor().as_ivec3();
            let top = h.ceil() as i32;
            if (1..=top).any(|y| self.hard(f + IVec3::Y * y)) {
                continue;
            }
            if self.hard(f) && self.hard(m.p.floor().as_ivec3() + IVec3::Y * top) {
                continue;
            }
            if m.ground && !(0..=drop).any(|y| self.hard(f - IVec3::Y * y) || id(self.world.get(f.x, f.y - y, f.z)) == EAU && m.k != RODEUR) {
                continue;
            }
            if lmax < 15.0 {
                let (l1, l0) = (self.safe_light(q + DVec3::Y), self.safe_light(m.p + DVec3::Y));
                if l1 > lmax && l1 > l0 - 0.01 {
                    continue;
                }
            }
            if i > 2 {
                m.side = if i % 2 == 1 { m.side } else { -m.side };
            }
            return v;
        }
        m.side = -m.side;
        Vec3::ZERO
    }
    pub fn sees(&self, a: DVec3, b: DVec3) -> bool {
        let d = b - a;
        let n = (d.length() * 2.5).ceil() as i32;
        (1..n).all(|i| {
            let q = (a + d * (i as f64 / n as f64)).floor().as_ivec3();
            let s = self.world.get(q.x, q.y, q.z);
            !def(s).solid || !flat_opaque(s)
        })
    }
    fn prey(&self) -> bool {
        self.hp > 0.0 && !self.meta.creative && self.sleeping.is_none()
    }

    pub fn mobs_step(&mut self, dt: f32) {
        self.mob_acc += dt.min(0.1);
        while self.mob_acc >= STEP {
            self.mob_acc -= STEP;
            let mut l = std::mem::take(&mut self.mobs);
            for m in &mut l {
                m.prev = m.p;
                m.age += STEP;
                m.st_t += STEP;
                m.cool -= STEP;
                m.hurt = (m.hurt - STEP * 3.5).max(0.0);
                m.lift *= 0.80;
                if m.dead > 0.0 {
                    m.dead += STEP;
                    m.vel.x *= 0.9;
                    m.vel.z *= 0.9;
                    self.walk_phys(m, Vec3::ZERO, 0.0);
                    continue;
                }
                if !self.world.loaded(m.p.x.floor() as i32, m.p.z.floor() as i32) {
                    continue;
                }
                match m.k {
                    MOUTELLE | ECHASSIER => self.think_grazer(m),
                    LAMPYRE => self.think_lampyre(m),
                    ARGENTINE => self.think_fish(m),
                    RODEUR => self.think_rodeur(m),
                    SOUFFLEUR => self.think_souffleur(m),
                    CARAPIER => self.think_carapier(m),
                    MEDUSE => self.think_meduse(m),
                    GOBE => self.think_gobe(m),
                    VEILLEUR => {
                        let w = self.think_veilleur(m);
                        let v = if w == Vec3::ZERO { w } else { self.steer(m, w.normalize(), 2, 99.0) * w.length() };
                        if v != Vec3::ZERO { m.turn(yaw_of(v), 0.09); }
                        self.walk_phys(m, v, 0.0);
                    }
                    _ => {}
                }
            }
            // elles ne se marchent pas dessus
            for i in 0..l.len() {
                for j in 0..i {
                    let d = flat(l[i].p - l[j].p);
                    let r = (body(l[i].k).0 + body(l[j].k).0) as f32;
                    let n = d.length();
                    if n < r && n > 1e-3 && (l[i].p.y - l[j].p.y).abs() < 1.0 && l[i].k != LAMPYRE && l[i].k != ARGENTINE {
                        let v = d / n * (r - n) * 3.0;
                        l[i].vel += v;
                        l[j].vel -= v;
                    }
                }
            }
            let here = self.pl.pos;
            l.retain(|m| {
                let far = flat(m.p - here).length();
                let gone = m.dead > if hostile(m.k) { 0.9 } else { 0.75 };
                !(gone || (!m.tame && far > 100.0) || (hostile(m.k) && far > 62.0) || (m.k == LAMPYRE && far > 48.0) || (m.k == GOBE && !m.tame && far > 62.0) || (m.k == MEDUSE && far > 72.0) || m.p.y < -8.0)
            });
            l.append(&mut self.mobs);
            self.mobs = l;
            self.shots_step(STEP);
        }
        self.spawn_t -= dt;
        if self.spawn_t < 0.0 && !self.no_spawn {
            self.spawn_t = 0.5;
            self.spawn_some();
        }
    }

    /// Marche, chute, flottaison. `want` = vitesse voulue.
    pub fn walk_phys(&mut self, m: &mut Mob, want: Vec3, jump: f32) {
        let (w, h, _) = body(m.k);
        m.wet = self.wet_at(m.p + DVec3::Y * h * 0.35);
        let k = if m.ground { 11.0 } else if m.wet { 4.0 } else { 1.6 } * STEP;
        if want != Vec3::ZERO || m.ground || m.wet {
            m.vel.x += (want.x - m.vel.x) * k;
            m.vel.z += (want.z - m.vel.z) * k;
        }
        if m.wet {
            m.vel.y += (2.2 - m.vel.y) * 5.0 * STEP;
        } else {
            m.vel.y = (m.vel.y - 27.0 * STEP).max(-40.0);
        }
        if jump > 0.0 && m.ground {
            m.vel.y = jump;
        }
        let g = self.glow();
        let r = sweep(&self.world, &[], Aabb::feet(m.p, w, h), (m.vel * STEP).as_dvec3(), if m.ground || m.wet { 1.05 } else { 0.0 }, &g);
        m.p += r.d;
        m.lift += r.stepped as f32;
        let was = m.ground;
        m.ground = r.hit[1] && m.vel.y <= 0.0 || r.stepped > 0.0;
        if r.hit[1] {
            if !was && m.vel.y < -14.0 && m.dead == 0.0 && !hostile(m.k) && m.k != ECHASSIER && m.k != VEILLEUR {
                m.hp -= (-m.vel.y - 13.0) * 0.6;
                m.hurt = 1.0;
                if m.hp <= 0.0 { m.dead = 0.01; }
            }
            m.vel.y = 0.0;
        }
        m.bump = r.hit[0] || r.hit[2];
        if r.hit[0] { m.vel.x *= 0.3; }
        if r.hit[2] { m.vel.z *= 0.3; }
        let v = Vec3::new(m.vel.x, 0.0, m.vel.z).length();
        m.amp += ((v / 3.0).min(1.0) - m.amp) * 0.16;
        let stride = match m.k { MOUTELLE => 4.6, ECHASSIER => 2.1, RODEUR => 2.6, VEILLEUR => 3.4, _ => 5.0 };
        let before = (m.walk / PI).floor();
        m.walk += v * stride * STEP;
        if m.ground && v > 0.8 && (m.walk / PI).floor() != before && m.dead == 0.0 {
            let b = (m.p - DVec3::Y * 0.2).floor().as_ivec3();
            let s = def(self.world.get(b.x, b.y, b.z)).snd;
            self.sound(Sfx::Step(s), Some(m.p), if m.k == CARAPIER { 0.5 } else { 0.22 });
        }
    }
    fn fly_phys(&mut self, m: &mut Mob, want: Vec3, k: f32) {
        let (w, h, _) = body(m.k);
        m.vel += (want - m.vel) * k * STEP;
        let g = self.glow();
        let r = sweep(&self.world, &[], Aabb::feet(m.p, w, h), (m.vel * STEP).as_dvec3(), 0.0, &g);
        m.p += r.d;
        m.bump = r.hit[0] || r.hit[2];
        for a in 0..3 {
            if r.hit[a] { m.vel[a] *= -0.3; }
        }
    }

    // --- animaux paisibles
    fn think_grazer(&mut self, m: &mut Mob) {
        let to = flat(self.pl.pos - m.p);
        let d = to.length();
        let long = m.k == ECHASSIER;
        let bait = !long && self.held().id == items::BAIES && d < 11.0;
        if long && m.st != St::Flee && !m.tame && d < if self.pl.sprint { 9.0 } else { 4.2 } && self.pl.sneak < 0.5 && !self.meta.creative {
            m.set(St::Flee);
            m.goal = self.pl.pos;
            m.a = 2.6;
            self.sound(Sfx::Mob(m.k, 3), Some(m.p), 0.8);
        }
        if m.st != St::Flee && (bait || m.tame && d > 7.0 && d < 40.0) {
            m.set(St::Follow);
        }
        let r = self.rng.f();
        let mut want = Vec3::ZERO;
        let mut jump = 0.0;
        match m.st {
            St::Flee => {
                let away = -flat(m.goal - m.p).normalize_or(fwd(m.yaw));
                let wob = (m.age * 1.7 + m.seed * 9.0).sin() * 0.7;
                let (s, c) = wob.sin_cos();
                let v = self.steer(m, Vec3::new(away.x * c - away.z * s, 0.0, away.x * s + away.z * c), if long { 12 } else { 3 }, 99.0);
                want = v * if long { 6.6 } else { 5.0 };
                if long && m.ground && r < 0.02 { jump = 8.5; }
                if long && m.vel.y < -2.5 { m.vel.y = -2.5; } // plane, ailes ouvertes
                if m.st_t > m.a { m.set(St::Walk); m.goal = m.p + (v * 6.0).as_dvec3(); }
            }
            St::Follow => {
                if d > 2.4 { want = self.steer(m, to / d.max(0.1), 3, 99.0) * if d > 8.0 { 4.6 } else { 2.6 }; } else { m.turn(yaw_of(to), 0.05); }
                if !(bait || m.tame && d > 4.0) { m.set(St::Idle); }
            }
            St::Walk => {
                let g = flat(m.goal - m.p);
                if g.length() < 0.8 || m.st_t > 7.0 { m.set(if r < 0.6 { St::Graze } else { St::Idle }); } else {
                    want = self.steer(m, g.normalize(), 2, 99.0) * if long { 1.7 } else { 1.25 };
                    if want == Vec3::ZERO { m.set(St::Idle); }
                }
            }
            _ => {
                if m.st_t > 2.0 + m.seed * 3.0 && r < 0.012 {
                    let a = self.rng.f() * TAU;
                    let l = 3.0 + self.rng.f() * 9.0;
                    m.goal = m.p + DVec3::new((a.cos() * l) as f64, 0.0, (a.sin() * l) as f64);
                    m.set(if self.rng.f() < 0.3 { St::Graze } else { St::Walk });
                }
                if d < 6.0 && m.st == St::Idle { m.turn(yaw_of(to), 0.02); }
            }
        }
        if want != Vec3::ZERO {
            m.turn(yaw_of(want), 0.10);
        }
        self.walk_phys(m, want, jump);
        if r < 0.0009 {
            self.sound(Sfx::Mob(m.k, 0), Some(m.p), 0.6);
        }
    }
    fn think_lampyre(&mut self, m: &mut Mob) {
        if m.age > m.a {
            m.a = m.age + 0.8 + self.rng.f() * 2.0;
            let a = self.rng.f() * TAU;
            let l = 1.0 + self.rng.f() * 3.5;
            let q = m.goal + DVec3::new((a.cos() * l) as f64, 0.0, (a.sin() * l) as f64);
            let g = self.floor_at(q);
            m.cool = (g + 0.8 + self.rng.f() as f64 * 2.4 - m.p.y) as f32;
            m.side = (q.x - m.p.x) as f32;
            m.lift = 0.0;
            m.vel += Vec3::new((q.x - m.p.x) as f32, m.cool, (q.z - m.p.z) as f32) * 0.35;
            m.vel = m.vel.clamp_length_max(1.6);
        }
        let v = m.vel * 0.995 + Vec3::Y * (m.age * 3.0 + m.seed * 9.0).sin() * 0.03;
        if v.length() > 0.1 { m.turn(yaw_of(v), 0.08); }
        self.fly_phys(m, v, 3.0);
        let t = env::tod(self.time);
        if t > 0.27 && t < 0.70 && self.rng.f() < 0.004 {
            m.dead = 0.6;
        }
    }
    /// Dérive par battements ; la nuit, elle monte vers la surface.
    fn think_meduse(&mut self, m: &mut Mob) {
        if !self.wet_at(m.p + DVec3::Y * 0.3) {
            self.walk_phys(m, Vec3::ZERO, 0.0);
            m.a += STEP;
            if m.a > 14.0 { m.dead = 0.01; }
            return;
        }
        if m.st_t > 5.0 + m.seed * 6.0 || m.bump {
            m.st_t = 0.0;
            m.side = self.rng.f() * TAU;
        }
        m.a = 0.0;
        m.turn(m.side, 0.012);
        let nuit = self.ink().1 > 0.2;
        let but = SEA as f32 - if nuit { 1.4 + m.seed * 4.0 } else { 5.0 + m.seed * 9.0 };
        let bat = (m.age * 1.9 + m.seed * 20.0).sin().max(0.0).powi(2);
        let mont = (but - m.p.y as f32).clamp(-1.0, 1.0);
        let mut v = fwd(m.yaw) * (0.12 + 0.75 * bat) + Vec3::Y * (mont * (0.25 + 0.8 * bat) - 0.12 * (1.0 - bat));
        if !self.wet_at(m.p + DVec3::Y * 1.5) { v.y = v.y.min(-0.15); }
        let bas = m.p - DVec3::Y * 1.2;
        if self.hard(bas.floor().as_ivec3()) { v.y = v.y.max(0.3); }
        self.fly_phys(m, v, 2.2);
        m.lift = 0.0;
        if self.rng.f() < 0.01 { let p = m.p; self.spark(p, Vec3::Y * 0.2, [0.75, 0.85, 1.0], 0.03, 2.0, -0.05, true); }
    }
    /// Lueur des méduses proches, pour le halo dans l'eau et sur les fonds.
    pub fn meduse_lamps(&self, cam: DVec3) -> Vec<Vec4> {
        let mut l: Vec<Vec4> = self.mobs.iter().filter(|m| m.k == MEDUSE && m.dead == 0.0).map(|m| (m.p + DVec3::Y * 0.5 - cam).as_vec3().extend(6.0)).filter(|v| v.truncate().length() < 40.0).collect();
        l.sort_by(|a, b| a.truncate().length().total_cmp(&b.truncate().length()));
        l.truncate(5);
        l
    }
    fn think_fish(&mut self, m: &mut Mob) {
        if !self.wet_at(m.p + DVec3::Y * 0.2) {
            // hors de l'eau : il frétille
            m.a += STEP;
            let r = self.rng.f();
            self.walk_phys(m, Vec3::ZERO, if r < 0.05 { 3.5 } else { 0.0 });
            if m.a > 9.0 { m.hp = 0.0; m.dead = 0.01; }
            return;
        }
        let near = flat(self.pl.pos - m.p);
        let scared = near.length() < 3.5 && (self.pl.pos.y - m.p.y).abs() < 3.0;
        if m.st_t > 1.5 + m.seed * 3.0 || m.bump || scared && m.st != St::Flee {
            m.set(if scared { St::Flee } else { St::Walk });
            m.st_t = 0.0;
            let a = if scared { yaw_of(-near) + (self.rng.f() - 0.5) } else { m.yaw + (self.rng.f() - 0.5) * 2.4 + if m.bump { PI } else { 0.0 } };
            m.a = 0.0;
            m.side = a;
            m.cool = (self.rng.f() - 0.5) * 0.7;
        }
        m.turn(m.side, if scared { 0.3 } else { 0.06 });
        let mut v = fwd(m.yaw) * if m.st == St::Flee { 4.2 } else { 1.1 } + Vec3::Y * m.cool;
        if !self.wet_at(m.p + DVec3::Y * 0.9) { v.y = v.y.min(-0.4); }
        self.fly_phys(m, v, 4.0);
        m.walk += (2.0 + m.vel.length() * 3.0) * STEP * 3.0;
        m.lift = 0.0;
    }

    // --- créatures de la nuit
    /// Lame d'ombre : tourne à la lisière de la lumière, puis s'y jette.
    fn think_rodeur(&mut self, m: &mut Mob) {
        let to = flat(self.pl.pos - m.p);
        let d = to.length();
        let dir = to / d.max(0.01);
        let dy = (self.pl.pos.y - m.p.y).abs() as f32;
        let l = self.safe_light(m.p + DVec3::Y);
        let hunt = self.prey() && d < 34.0;
        let lit = self.safe_light(self.pl.pos + DVec3::Y);
        let mut want = Vec3::ZERO;
        let day = self.ink().1 < 0.05 && self.world.sky_light(m.p.x.floor() as i32, m.p.y as i32 + 1, m.p.z.floor() as i32) > 9 || self.warded(m.p);
        if m.st != St::Rise && (l > 10.5 || day) {
            // la lumière vive le consume
            m.hp -= STEP * if day { 9.0 } else { 3.0 };
            m.hurt = m.hurt.max(0.35);
            let y = self.rng.f() as f64 * 2.0;
            if y < 0.8 { self.ink_puff(m.p + DVec3::Y * y * 2.5, 1, 1.0); }
            if m.hp <= 0.0 {
                self.slay(m, false);
                return;
            }
            if m.st != St::Back && m.st != St::Strike && l > 10.5 { m.set(St::Back); }
        }
        match m.st {
            St::Rise => {
                if self.rng.f() < 0.5 { self.ink_puff(m.p, 1, 1.6); }
                m.turn(yaw_of(to), 0.03);
                if m.st_t > 1.3 { m.set(St::Hunt); }
            }
            St::Strike => {
                m.turn(yaw_of(to), 0.06);
                if m.st_t < 0.35 { want = dir * 1.0; } else if m.st_t < 0.52 { want = dir * 6.0; }
                if m.st_t >= 0.42 && m.a >= 0.0 {
                    m.a = -1.0;
                    self.sound(Sfx::Swing, Some(m.p), 0.6);
                    if d < 2.35 && dy < 2.0 && self.prey() { self.hurt(4.0, Some(m.p), "Un rôdeur vous a fauché."); }
                }
                if m.st_t > 0.95 { m.set(St::Back); m.cool = 1.1 + self.rng.f(); m.a = 0.0; }
            }
            St::Back => {
                want = self.steer(m, -dir, 4, 99.0) * 4.0;
                if m.st_t > 1.0 && l < 9.0 { m.set(St::Hunt); }
                if m.st_t > 3.0 { m.set(St::Hunt); }
            }
            St::Charge => {
                want = self.steer(m, dir, 6, 99.0) * 6.2;
                if d < 2.0 && dy < 2.0 && m.cool < 0.0 { m.set(St::Strike); m.a = 0.0; }
                if m.st_t > 2.6 { m.set(St::Back); m.a = 0.0; }
            }
            _ => {
                if hunt {
                    if lit < 6.5 {
                        want = self.steer(m, dir, 6, 10.0) * if d > 12.0 { 5.0 } else { 4.4 };
                    } else {
                        // rôde autour du halo en prenant courage
                        let ring = if self.glow().r > 0.0 { self.glow().r * 0.62 } else { 8.0 };
                        let tang = Vec3::new(-dir.z, 0.0, dir.x) * m.side;
                        let v = (tang + dir * ((d - ring) * 0.5).clamp(-1.5, 1.5)).normalize_or(dir);
                        want = self.steer(m, v, 6, 9.5) * 2.7;
                        m.a += STEP * (0.13 + 0.02 * env::day(self.time) as f32).min(0.3);
                        if m.a > 1.0 && d < 13.0 {
                            m.set(St::Charge);
                            self.sound(Sfx::Mob(m.k, 3), Some(m.p), 0.9);
                        }
                    }
                    if d < 2.0 && dy < 2.0 && m.cool < 0.0 && m.st == St::Hunt { m.set(St::Strike); m.a = 0.0; }
                } else {
                    if m.st_t > 5.0 { m.st_t = 0.0; m.side = self.rng.f() * TAU; }
                    want = self.steer(m, fwd(m.side * 3.0), 4, 8.0) * 1.3;
                    if m.side.abs() != 1.0 && self.prey() && d < 34.0 { m.side = 1.0; }
                }
                if self.rng.f() < 0.0022 { self.sound(Sfx::Mob(m.k, 0), Some(m.p), 0.8); }
            }
        }
        if m.st == St::Hunt && hunt { m.turn(yaw_of(to), 0.10); } else if want != Vec3::ZERO && m.st != St::Strike { m.turn(yaw_of(want), 0.12); }
        self.walk_phys(m, want, 0.0);
    }
    /// Éteint les lampes, puis le fanal, puis crache de l'encre.
    fn think_souffleur(&mut self, m: &mut Mob) {
        let c = m.p + DVec3::Y * 0.5;
        let day = self.ink().1 < 0.05 && self.world.sky_light(c.x.floor() as i32, c.y as i32, c.z.floor() as i32) > 9 || self.warded(c);
        if day {
            m.hp -= STEP * 4.0;
            m.hurt = m.hurt.max(0.3);
            if m.hp <= 0.0 { self.slay(m, false); return; }
        }
        // lampe à souffler ?
        let mut lamp = None;
        let mut best = 24.0;
        for l in &self.near_lamps {
            let q = IVec3::new(l.x as i32, l.y as i32, l.z as i32);
            let d = (q.as_dvec3() + DVec3::splat(0.5) - c).length();
            if d < best {
                let s = self.world.get(q.x, q.y, q.z);
                if id(s) == TORCHE || id(s) == LANTERNE && meta(s) & 1 == 0 {
                    best = d;
                    lamp = Some(q);
                }
            }
        }
        let me = self.pl.eye(1.0);
        let pd = (me - c).length() as f32;
        let hunt = self.prey() && pd < 28.0;
        if hunt && (pd as f64) < best * 0.7 { lamp = None; }
        let (aim, hold) = match lamp { Some(q) => (q.as_dvec3() + DVec3::splat(0.5), 2.6), None => (me, if self.glow().r > 0.0 { 4.2 } else { 8.0 }) };
        let to = (aim - c).as_vec3();
        let d = to.length();
        let bob = (m.age * 1.6 + m.seed * 9.0).sin();
        let mut want = Vec3::Y * bob * 0.4;
        if lamp.is_some() || hunt {
            m.turn(yaw_of(to), 0.06);
            let f = Vec3::new(to.x, 0.0, to.z).normalize_or(Vec3::Z);
            if m.st == St::Wind {
                want *= 0.3;
                if m.st_t > 1.0 {
                    m.set(St::Back);
                    m.cool = 2.2 + self.rng.f() * 1.5;
                    self.sound(Sfx::Mob(m.k, 3), Some(c), 1.0);
                    m.vel -= f * 3.0;
                    let dv = to / d.max(0.1);
                    for _ in 0..26 {
                        let r = Vec3::new(self.rng.f() - 0.5, self.rng.f() - 0.5, self.rng.f() - 0.5);
                        self.spark(c + (f * 0.8).as_dvec3(), dv * (7.0 + r.x * 3.0) + r * 3.0, [0.62, 0.55, 0.95], 0.05, 0.6, 0.0, false);
                    }
                    if let (Some(q), true) = (lamp, d < 5.5) {
                        let s = self.world.get(q.x, q.y, q.z);
                        if id(s) == TORCHE { self.break_block_quiet(q, s); } else { self.put(q, s ^ 0x100); }
                        self.sound(Sfx::Lamp, Some(aim), 0.9);
                        self.say("Un souffleur a éteint une lumière !");
                    } else if lamp.is_none() && d < 6.5 && self.glow().r > 0.0 {
                        self.lit = false;
                        self.pl.vel += dv * 7.0 + Vec3::Y * 2.0;
                        self.sound(Sfx::Lamp, None, 1.0);
                        self.say(format!("Fanal soufflé ! {} pour le rallumer.", crate::touches::nom(winit::keyboard::KeyCode::KeyL)));
                    } else if hunt {
                        let v = dv * 15.0 + Vec3::Y * d * 0.42;
                        self.shots.push(Shot { p: c + (f * 0.9).as_dvec3(), v, life: 4.0 });
                    }
                }
            } else {
                want += f * ((d - hold) * 0.9).clamp(-2.5, 3.2);
                want += Vec3::new(-f.z, 0.0, f.x) * m.side * if lamp.is_some() { 0.2 } else { 1.1 };
                want.y += (to.y + if lamp.is_some() { 0.6 } else { 1.8 }).clamp(-2.0, 2.0);
                if m.bump { want.y += 3.0; }
                if m.cool < 0.0 && d < hold + 2.5 && self.sees(c, aim - (to * 0.12).as_dvec3()) {
                    m.set(St::Wind);
                    self.sound(Sfx::Mob(m.k, 4), Some(c), 0.8);
                }
            }
        } else {
            let g = self.floor_at(m.p);
            want += fwd(m.age * 0.13 + m.seed * 9.0) * 1.0 + Vec3::Y * ((g + 4.0 - m.p.y) as f32).clamp(-1.0, 1.0);
            m.turn(yaw_of(want), 0.03);
            if self.rng.f() < 0.002 { self.sound(Sfx::Mob(m.k, 0), Some(c), 0.7); }
        }
        self.fly_phys(m, want, 2.6);
        m.lift = 0.0;
        m.amp = Vec3::new(m.vel.x, 0.0, m.vel.z).length() / 3.0;
    }
    /// Bélier des grottes : prévisible, blindé devant, vulnérable sonné.
    fn think_carapier(&mut self, m: &mut Mob) {
        let to = flat(self.pl.pos - m.p);
        let d = to.length();
        let dy = (self.pl.pos.y - m.p.y).abs() as f32;
        let sees = self.prey() && d < 15.0 && dy < 3.5 && self.sees(m.p + DVec3::Y * 0.8, self.pl.pos + DVec3::Y * 1.2);
        let mut want = Vec3::ZERO;
        match m.st {
            St::Wind => {
                m.turn(yaw_of(to), 0.07);
                if self.rng.f() < 0.3 { self.dust(m.p, 1); }
                if m.st_t > 0.85 {
                    m.set(St::Charge);
                    m.goal = m.p;
                    m.a = 0.0;
                    self.sound(Sfx::Mob(m.k, 3), Some(m.p), 1.0);
                }
            }
            St::Charge => {
                m.turn(yaw_of(to), 0.012);
                want = fwd(m.yaw) * 10.5;
                if self.rng.f() < 0.6 { self.dust(m.p, 1); }
                if d < 1.45 && dy < 1.5 && m.a == 0.0 && self.prey() {
                    m.a = 1.0;
                    if self.hurt(5.0, Some(m.p), "Un carapier vous a renversé.") { self.pl.vel += fwd(m.yaw) * 7.0 + Vec3::Y * 2.5; }
                    m.set(St::Back);
                    m.vel *= 0.2;
                } else if m.bump && m.st_t > 0.12 && Vec3::new(m.vel.x, 0.0, m.vel.z).length() < 6.0 {
                    m.set(St::Stun);
                    m.vel = -fwd(m.yaw) * 3.0 + Vec3::Y * 4.0;
                    self.dust(m.p + (fwd(m.yaw) * 0.9).as_dvec3(), 14);
                    self.sound(Sfx::Mob(m.k, 4), Some(m.p), 1.0);
                    self.quake = if d < 14.0 { 0.5 } else { 0.0 };
                } else if m.st_t > 1.7 {
                    m.set(St::Back);
                }
            }
            St::Stun => {
                if m.st_t > 3.0 { m.set(St::Idle); m.cool = 0.4; }
            }
            St::Back => {
                if m.st_t > 0.9 { m.set(St::Idle); m.cool = 0.5; }
            }
            _ => {
                if sees && m.cool < 0.0 {
                    if d > 3.0 || m.st_t > 1.0 { m.set(St::Wind); self.sound(Sfx::Mob(m.k, 0), Some(m.p), 0.9); }
                    m.turn(yaw_of(to), 0.05);
                } else {
                    let g = flat(m.goal - m.p);
                    if g.length() < 0.8 || m.st_t > 6.0 {
                        if self.rng.f() < 0.01 {
                            let a = self.rng.f() * TAU;
                            m.goal = m.p + DVec3::new(a.cos() as f64, 0.0, a.sin() as f64) * 5.0;
                            m.st_t = 0.0;
                        }
                    } else {
                        want = self.steer(m, g.normalize(), 2, 99.0) * 1.1;
                        if want != Vec3::ZERO { m.turn(yaw_of(want), 0.05); } else { m.goal = m.p; }
                    }
                }
            }
        }
        self.walk_phys(m, want, 0.0);
    }

    fn shots_step(&mut self, dt: f32) {
        let mut l = std::mem::take(&mut self.shots);
        l.retain_mut(|s| {
            s.life -= dt;
            s.v.y -= 9.0 * dt;
            s.p += (s.v * dt).as_dvec3();
            self.spark(s.p, Vec3::ZERO, [0.42, 0.30, 0.75], 0.07, 0.35, 0.0, false);
            let q = s.p.floor().as_ivec3();
            let b = self.world.get(q.x, q.y, q.z);
            let me = self.pl.aabb();
            let hit = Aabb { a: s.p - DVec3::splat(0.2), b: s.p + DVec3::splat(0.2) }.hits(&me);
            if hit && self.prey() {
                self.hurt(3.0, Some(s.p - s.v.as_dvec3() * 0.1), "Un crachat d'encre vous a noyé.");
                self.ink_t = (self.ink_t + 1.5).min(4.0);
            }
            if id(b) == TORCHE {
                self.break_block_quiet(q, b);
            }
            if hit || def(b).solid || s.life < 0.0 {
                self.ink_puff(s.p, 14, 2.5);
                self.sound(Sfx::Splash, Some(s.p), 0.4);
                return false;
            }
            true
        });
        l.append(&mut self.shots);
        self.shots = l;
    }
    fn break_block_quiet(&mut self, p: IVec3, s: State) {
        self.put(p, 0);
        self.spill(p.as_dvec3() + DVec3::splat(0.5), Stack::new(id(s) as u16, 1));
    }
    pub fn ink_puff(&mut self, p: DVec3, n: usize, v: f32) {
        for _ in 0..n {
            let r = Vec3::new(self.rng.f() - 0.5, self.rng.f() * 0.8, self.rng.f() - 0.5);
            let c = if self.rng.f() < 0.25 { [0.56, 0.42, 1.0] } else { [0.16, 0.11, 0.28] };
            let (sz, life) = (0.05 + 0.08 * self.rng.f(), 0.5 + 0.6 * self.rng.f());
            self.spark(p + (r * 0.5).as_dvec3(), r * v * 1.6, c, sz, life, -0.8, false);
        }
    }
    fn dust(&mut self, p: DVec3, n: usize) {
        let b = (p - DVec3::Y * 0.3).floor().as_ivec3();
        let s = self.world.get(b.x, b.y, b.z);
        if s != 0 { self.chips(b + IVec3::Y, s, n, None); }
    }

    // --- combat
    /// Créature visée, avant tout bloc.
    pub fn mob_aim(&self, reach: f64) -> Option<usize> {
        let (o, d) = (self.pl.eye(self.alpha as f64), self.pl.dir().as_dvec3());
        let lim = self.aim.as_ref().map_or(reach, |h| (h.t as f64).min(reach));
        self.mobs.iter().enumerate().filter(|(_, m)| m.dead == 0.0).filter_map(|(i, m)| {
            let mut b = m.aabb();
            b.a -= DVec3::splat(0.12);
            b.b += DVec3::splat(0.12);
            ray_box(o, d, &b).filter(|t| *t < lim).map(|t| (i, t))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|a| a.0)
    }
    /// Porte un coup ; la force dépend du temps laissé entre deux coups.
    pub fn strike(&mut self, i: usize) {
        if self.mobs[i].k == VEILLEUR {
            // on ne lève pas la main sur qui a rallumé sa fenêtre
            self.swing = 1.0;
            return;
        }
        let k = (self.hit_t / 0.42).min(1.0);
        self.hit_t = 0.0;
        self.swing = 1.0;
        let crit = self.pl.vel.y < -1.0 && !self.pl.ground && !self.pl.fly && k > 0.8;
        let mut dmg = items::attack(self.held().id) * (0.25 + 0.75 * k * k) * if crit { 1.5 } else { 1.0 };
        let dir = self.pl.dir();
        let push = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::Z);
        let mut m = std::mem::replace(&mut self.mobs[i], Mob::new(LAMPYRE, DVec3::ZERO, 0.0));
        let c = m.p + DVec3::Y * body(m.k).1 * 0.55;
        if m.k == CARAPIER {
            if m.st == St::Stun {
                dmg *= 2.0;
            } else if fwd(m.yaw).dot(push) < 0.25 {
                dmg *= 0.12;
                self.sound(Sfx::Mob(CARAPIER, 5), Some(c), 0.9);
                for _ in 0..8 {
                    let r = Vec3::new(self.rng.f() - 0.5, self.rng.f(), self.rng.f() - 0.5);
                    self.spark(c - (push * 0.8).as_dvec3(), r * 5.0 - push * 2.0, [1.0, 0.8, 0.4], 0.03, 0.35, 12.0, true);
                }
            }
        }
        m.hp -= dmg;
        m.hurt = 1.0;
        let kb = if m.k == CARAPIER { 1.2 } else { 5.0 + if self.pl.sprint { 3.0 } else { 0.0 } } * (0.4 + 0.6 * k);
        m.vel += push * kb + Vec3::Y * if m.k == CARAPIER { 0.0 } else { 3.2 };
        m.ground = false;
        self.sound(Sfx::Hit, Some(c), 0.7 + 0.3 * k);
        self.kick -= 0.008;
        let col = if hostile(m.k) && m.k != CARAPIER { [0.45, 0.32, 0.85] } else { [0.95, 0.75, 0.55] };
        for _ in 0..(6 + crit as usize * 12) {
            let r = Vec3::new(self.rng.f() - 0.5, self.rng.f(), self.rng.f() - 0.5);
            self.spark(c, r * 4.0 + push * 1.5, if crit { [1.0, 0.85, 0.45] } else { col }, 0.045, 0.45, 11.0, crit);
        }
        if items::tool(self.held().id).is_some() { self.wear(1); }
        if m.hp <= 0.0 {
            self.slay(&mut m, true);
        } else {
            self.sound(Sfx::Mob(m.k, 1), Some(c), 0.8);
            match m.k {
                MOUTELLE | ECHASSIER => {
                    m.set(St::Flee);
                    m.goal = self.pl.pos;
                    m.a = 5.0;
                }
                GOBE => self.gobe_rend(&mut m),
                SOUFFLEUR if m.st == St::Wind => { m.set(St::Back); m.cool = 1.6; }
                RODEUR if m.st == St::Strike && m.st_t < 0.42 && k > 0.8 => { m.set(St::Back); m.cool = 0.8; }
                _ => {}
            }
        }
        let (kind, at) = (m.k, m.p);
        self.mobs[i] = m;
        for o in &mut self.mobs {
            if o.k == kind && kind <= ECHASSIER && (o.p - at).length() < 12.0 && !o.tame && o.st != St::Flee {
                o.set(St::Flee);
                o.goal = at;
                o.a = 3.0;
            }
        }
    }
    /// Un dard touche une bête : la lumière brûle l'encre.
    pub fn dart_mob(&mut self, i: usize, v: Vec3) {
        let mut m = std::mem::replace(&mut self.mobs[i], Mob::new(LAMPYRE, DVec3::ZERO, 0.0));
        let c = m.p + DVec3::Y * body(m.k).1 * 0.55;
        let ink = m.k == RODEUR || m.k == SOUFFLEUR;
        m.hp -= if ink { 9.5 } else if m.k == CARAPIER && m.st != St::Stun { 1.5 } else { 5.0 };
        m.hurt = 1.0;
        m.vel += v.normalize_or(Vec3::Z) * 4.0 + Vec3::Y * 2.0;
        self.mark = 0.25;
        self.sound(Sfx::Hit, Some(c), 0.8);
        for _ in 0..14 {
            let r = Vec3::new(self.rng.f() - 0.5, self.rng.f(), self.rng.f() - 0.5);
            self.spark(c, r * 4.0, [1.0, 0.8, 0.42], 0.05, 0.6, 6.0, true);
        }
        if m.hp <= 0.0 { self.slay(&mut m, true); } else {
            self.sound(Sfx::Mob(m.k, 1), Some(c), 0.8);
            if m.k <= ECHASSIER { m.set(St::Flee); m.goal = self.pl.pos; m.a = 5.0; }
        }
        self.mobs[i] = m;
    }
    pub fn slay(&mut self, m: &mut Mob, loot: bool) {
        m.dead = 0.01;
        m.hp = 0.0;
        let c = m.p + DVec3::Y * body(m.k).1 * 0.5;
        self.sound(Sfx::Mob(m.k, 2), Some(c), 0.9);
        if m.k == RODEUR || m.k == SOUFFLEUR { self.ink_puff(c, 26, 3.0); }
        if !loot || self.meta.creative { return; }
        let r = self.rng.int(0, 2) as u16;
        let l: Vec<(u16, u16)> = match m.k {
            GOBE => vec![(TORCHE as u16, m.var as u16), (items::LUEUR, 1)],
            MEDUSE => vec![(items::LUEUR, 1)],
            MOUTELLE => vec![(items::VIANDE, 1 + r), (items::FIBRE, 2 + r)],
            ECHASSIER => vec![(items::VIANDE, 1 + r / 2), (items::FIBRE, 1)],
            ARGENTINE => vec![(items::POISSON, 1)],
            LAMPYRE => vec![(items::LUEUR, 1)],
            RODEUR => vec![(items::ENCRE, 1 + r)],
            SOUFFLEUR => vec![(items::ENCRE, 2 + r), (items::LUEUR, r.min(1))],
            _ => vec![(items::ECLAT, 1 + r), (items::CUIVRE_BRUT, r)],
        };
        for (i, n) in l {
            if n > 0 { self.spill(c, Stack::new(i, n)); }
        }
    }
    /// Clic droit sur une bête : la nourrir.
    pub fn pet(&mut self, i: usize) -> bool {
        if self.mobs[i].k == VEILLEUR { self.parler(i); return true; }
        if self.mobs[i].k == GOBE { return self.gobe_nourrir(i); }
        if self.mobs[i].k != MOUTELLE || self.held().id != items::BAIES || self.mobs[i].tame && self.mobs[i].hp >= 8.0 {
            return false;
        }
        let new = !self.mobs[i].tame;
        self.mobs[i].tame = true;
        self.mobs[i].hp = 12.0;
        self.mobs[i].set(St::Graze);
        let p = self.mobs[i].p + DVec3::Y * 1.1;
        for _ in 0..12 {
            let r = Vec3::new(self.rng.f() - 0.5, self.rng.f(), self.rng.f() - 0.5);
            self.spark(p, r * 1.6, [1.0, 0.72, 0.80], 0.05, 1.0, -1.0, true);
        }
        self.spend();
        self.swing = 1.0;
        self.sound(Sfx::Mob(MOUTELLE, 0), Some(p), 0.9);
        self.sound(Sfx::Eat, Some(p), 0.5);
        if new { self.say("La moutelle vous suivra désormais."); }
        true
    }
    /// Décor sonore autour du joueur.
    pub fn mood(&self) -> crate::audio::Mood {
        let e = self.pl.eye(1.0);
        let q = e.floor().as_ivec3();
        let sky = self.world.sky_light(q.x, q.y, q.z) as f32 / 15.0;
        let s = self.world.gen.surf(q.x, q.z);
        let deep = ((s.h as f64 - e.y) / 14.0).clamp(0.0, 1.0) as f32 * (1.0 - sky);
        let open = 1.0 - deep;
        let mut wet = 0;
        for i in 0..40 {
            let a = i as f32 * 2.4;
            let r = 2.0 + i as f32 * 0.45;
            let (x, z) = (q.x + (a.cos() * r) as i32, q.z + (a.sin() * r) as i32);
            wet += (-6..2).any(|y| id(self.world.get(x, q.y + y, z)) == EAU) as i32;
        }
        let (lvl, d) = self.ink();
        let day = 1.0 - env::sky(self.time).night;
        let wood = match s.biome { Biome::Foret | Biome::Pinede => 1.0, Biome::Prairie | Biome::Landes => 0.65, Biome::Ocean => 0.0, _ => 0.2 };
        let near = self.mobs.iter().filter(|m| hostile(m.k) && m.dead == 0.0).map(|m| (m.p - self.pl.pos).length()).fold(99.0, f64::min) as f32;
        crate::audio::Mood {
            day, wind: (0.14 + ((e.y as f32 - 90.0) / 90.0).clamp(0.0, 0.75) + 0.2 * (self.pl.vel.length() / 18.0).min(1.0)) * open * (0.3 + 0.7 * sky),
            forest: wood * open * (0.35 + 0.65 * sky), water: (wet as f32 / 16.0).min(1.0) * 0.8, cave: deep, ink: d * open * if self.warded(e) { 0.15 } else { 1.0 } * ((lvl as f64 + 12.0 - e.y) / 14.0).clamp(0.0, 1.0) as f32,
            under: self.pl.eye_water as u8 as f32, engine: self.helm.map_or(0.0, |i| 0.3 + (self.nefs[i].vel.length() / 21.0).min(0.7)), danger: if self.levi.is_some() { 1.0 } else if self.meta.creative { 0.0 } else { ((14.0 - near) / 9.0).clamp(0.0, 1.0) }, bright: sky, rain: self.sky.rain * open, ..Default::default()
        }
    }
    pub fn threat_near(&self, p: DVec3) -> bool {
        self.mobs.iter().any(|m| hostile(m.k) && m.dead == 0.0 && (m.p - p).length() < 9.0)
    }
    pub fn night_over(&mut self) {
        self.mobs.retain(|m| !hostile(m.k) || m.k == CARAPIER);
        self.shots.clear();
    }

    // --- apparition
    fn floor_at(&self, p: DVec3) -> f64 {
        let q = p.floor().as_ivec3();
        for y in 0..14 {
            if self.hard(q - IVec3::Y * y) || self.wet_at((q - IVec3::Y * y).as_dvec3()) { return (q.y - y + 1) as f64; }
        }
        (q.y - 14) as f64
    }
    /// Sol à ciel ouvert d'une colonne chargée.
    fn top(&self, x: i32, z: i32) -> Option<i32> {
        if !self.world.loaded(x, z) { return None; }
        let h = self.world.gen.surf(x, z).h as i32;
        (h - 8..h.max(SEA) + 16).rev().find(|y| { let s = self.world.get(x, *y, z); s != 0 && (def(s).solid && def(s).kind != Kind::Leaves || id(s) == EAU) })
    }
    pub fn count(&self, f: impl Fn(u8) -> bool) -> usize {
        self.mobs.iter().filter(|m| f(m.k) && m.dead == 0.0).count()
    }
    pub fn spawn(&mut self, k: u8, p: DVec3) -> &mut Mob {
        let s = self.rng.f();
        self.mobs.push(Mob::new(k, p, s));
        self.mobs.last_mut().unwrap()
    }
    fn spawn_some(&mut self) {
        let here = self.pl.pos;
        let first = !self.seeded;
        self.seeded = true;
        let night = self.ink().1;
        for _ in 0..if first { 60 } else { 4 } {
            let a = self.rng.f() * TAU;
            let r = if first { 12.0 + self.rng.f() * 52.0 } else { 30.0 + self.rng.f() * 34.0 };
            let (x, z) = ((here.x as f32 + a.cos() * r).floor() as i32, (here.z as f32 + a.sin() * r).floor() as i32);
            let Some(y) = self.top(x, z) else { continue };
            let s = self.world.get(x, y, z);
            let b = self.world.gen.surf(x, z).biome;
            let at = DVec3::new(x as f64 + 0.5, y as f64 + 1.05, z as f64 + 0.5);
            let roll = self.rng.f();
            if id(s) == EAU {
                if y == SEA && roll < 0.45 && id(self.world.get(x, y - 7, z)) == EAU && self.count(|k| k == MEDUSE) < if night > 0.2 { 16 } else { 8 } {
                    for i in 0..2 + (roll * 10.0) as i32 {
                        let o = DVec3::new((i % 3) as f64 * 2.6 - 2.0, -3.0 - self.rng.f() as f64 * 3.0, (i / 2) as f64 * 2.9 - 2.0);
                        if self.wet_at(at + o) && self.wet_at(at + o + DVec3::Y) { self.spawn(MEDUSE, at + o); }
                    }
                    continue;
                }
                if y == SEA && id(self.world.get(x, y - 3, z)) == EAU && self.count(|k| k == ARGENTINE) < 14 {
                    let col = self.rng.f();
                    for i in 0..5 {
                        let o = DVec3::new((i % 3) as f64 * 0.7, -1.8 - (i % 2) as f64 * 0.5, (i / 2) as f64 * 0.7);
                        if self.wet_at(at + o) { self.spawn(ARGENTINE, at + o).yaw = col * TAU; }
                    }
                }
                continue;
            }
            if hostile_ground(s) && night > 0.6 && !self.warded(at) && self.count(|k| k == RODEUR || k == SOUFFLEUR) < (3 + env::day(self.time) as usize).min(9) && !first && !self.meta.creative && self.safe_light(at) < 5.0 && self.world.block_light(x, y + 1, z) < 4 && roll < 0.35 {
                if self.rng.f() < 0.68 {
                    self.spawn(RODEUR, at);
                    self.sound(Sfx::Mob(RODEUR, 4), Some(at), 0.7);
                } else {
                    self.spawn(SOUFFLEUR, at + DVec3::Y * 4.0);
                }
                continue;
            }
            let live = matches!(id(s), HERBE) || matches!(id(s), SABLE);
            if !live { continue; }
            if night > 0.2 && matches!(b, Biome::Foret | Biome::Prairie | Biome::Landes | Biome::Pinede) && self.count(|k| k == LAMPYRE) < 14 {
                for _ in 0..3 {
                    let o = DVec3::new(self.rng.f() as f64 * 4.0 - 2.0, 1.0 + self.rng.f() as f64, self.rng.f() as f64 * 4.0 - 2.0);
                    self.spawn(LAMPYRE, at + o);
                }
                continue;
            }
            if self.count(|k| k == MOUTELLE || k == ECHASSIER) >= 13 || (night > 0.3 && !first) { continue; }
            let shore = b == Biome::Plage || (y - SEA) < 5;
            let k = if shore { ECHASSIER } else if matches!(b, Biome::Prairie | Biome::Foret | Biome::Landes | Biome::Pinede) { if roll < 0.82 { MOUTELLE } else { ECHASSIER } } else { continue };
            let var = match b { Biome::Foret => 1, Biome::Landes => 2, _ => 0 };
            for i in 0..2 + (roll * 7.0) as i32 % 3 {
                let (x, z) = (x + i * 2 - 2, z + (i * 5) % 4);
                if let Some(y) = self.top(x, z) {
                    if self.hard(IVec3::new(x, y, z)) { self.spawn(k, DVec3::new(x as f64 + 0.5, y as f64 + 1.05, z as f64 + 0.5)).var = var; }
                }
            }
        }
        // lampyres des jardins souterrains
        if here.y < self.world.gen.surf(here.x as i32, here.z as i32).h as f64 - 9.0 && self.count(|k| k == LAMPYRE) < 10 {
            let q = here.floor().as_ivec3() + IVec3::new(self.rng.int(-22, 22), self.rng.int(-5, 7), self.rng.int(-22, 22));
            if self.world.loaded(q.x, q.z) && self.world.get(q.x, q.y, q.z) == 0 && (1..7).any(|k| id(self.world.get(q.x, q.y - k, q.z)) == MOUSSE) { self.spawn(LAMPYRE, q.as_dvec3() + DVec3::splat(0.5)); }
        }
        // gobe-lueurs : un ou deux par réseau de grottes
        if here.y < self.world.gen.surf(here.x as i32, here.z as i32).h as f64 - 9.0 && self.rng.f() < 0.12 && self.count(|k| k == GOBE) < 2 {
            for _ in 0..10 {
                let a = self.rng.f() * TAU;
                let r = 11.0 + self.rng.f() * 13.0;
                let q = IVec3::new((here.x as f32 + a.cos() * r) as i32, here.y as i32 + self.rng.int(-5, 5), (here.z as f32 + a.sin() * r) as i32);
                if !self.world.loaded(q.x, q.z) || self.world.get(q.x, q.y, q.z) != 0 || self.hard(q + IVec3::Y) || !self.hard(q - IVec3::Y) || self.world.block_light(q.x, q.y, q.z) > 5 || self.world.sky_light(q.x, q.y, q.z) > 2 { continue; }
                if self.sees(self.pl.eye(1.0), q.as_dvec3() + DVec3::splat(0.5)) { continue; }
                self.spawn(GOBE, q.as_dvec3() + DVec3::new(0.5, 0.05, 0.5));
                break;
            }
        }
        // sous terre
        if here.y < self.world.gen.surf(here.x as i32, here.z as i32).h as f64 - 9.0 && !self.meta.creative && self.count(|k| k == CARAPIER) < 3 {
            for _ in 0..12 {
                let a = self.rng.f() * TAU;
                let r = 13.0 + self.rng.f() * 15.0;
                let q = IVec3::new((here.x as f32 + a.cos() * r) as i32, here.y as i32 + self.rng.int(-6, 5), (here.z as f32 + a.sin() * r) as i32);
                if !self.world.loaded(q.x, q.z) || self.hard(q) || self.hard(q + IVec3::Y) || !hostile_ground(self.world.get(q.x, q.y - 1, q.z)) || self.world.block_light(q.x, q.y, q.z) > 5 || self.world.sky_light(q.x, q.y, q.z) > 2 { continue; }
                if [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z].iter().any(|d| self.hard(q + *d)) { continue; }
                if id(self.world.get(q.x, q.y, q.z)) == EAU { continue; }
                self.spawn(CARAPIER, q.as_dvec3() + DVec3::new(0.5, 0.05, 0.5));
                break;
            }
        }
    }

    // --- animation
    pub fn mob_geo(&self, rigs: &[Vec<usize>], cam: DVec3, out: &mut Vec<(usize, EInst)>) {
        let al = (self.mob_acc / STEP).clamp(0.0, 1.0) as f64;
        for m in &self.mobs {
            let p = m.prev.lerp(m.p, al);
            let rel = (p - cam).as_vec3();
            if rel.length() > 110.0 { continue; }
            let rig = &rigs[if m.k == VEILLEUR { crate::sculpt::HABITANT + m.var.min(3) as usize } else if m.k == GOBE { crate::sculpt::GOBE } else if m.k == MEDUSE { crate::sculpt::MEDUSE } else if m.k == MOUTELLE && m.var > 0 { 7 + m.var as usize } else { m.k as usize }];
            let mut w = Mat4::from_translation(rel - Vec3::Y * m.lift) * Mat4::from_rotation_y(m.yaw) * Mat4::from_scale(Vec3::splat(m.size));
            let mut tint = Vec4::ZERO;
            if m.hurt > 0.0 { tint = Vec4::new(1.0, 0.16, 0.12, m.hurt * 0.6); }
            if m.dead > 0.0 {
                let k = (m.dead / 0.7).min(1.0);
                if m.k == RODEUR || m.k == SOUFFLEUR {
                    w *= Mat4::from_scale(Vec3::new(1.0 + k * 0.7, (1.0 - k).max(0.02), 1.0 + k * 0.7));
                } else {
                    w *= Mat4::from_rotation_z((k * 1.6).min(PI / 2.0)) * Mat4::from_scale(Vec3::splat(1.0 - (k - 0.8).max(0.0) * 4.0));
                }
            }
            if m.k == RODEUR && m.st == St::Rise {
                let k = (m.st_t / 1.3).min(1.0);
                let k = k * k * (3.0 - 2.0 * k);
                w *= Mat4::from_translation(Vec3::Y * (k - 1.0) * 1.1) * Mat4::from_scale(Vec3::new(1.4 - 0.4 * k, 0.05 + 0.95 * k, 1.4 - 0.4 * k));
            }
            let at = p + DVec3::Y * (body(m.k).1 * 0.6).min(1.4);
            let li = self.inst(Mat4::IDENTITY, at, tint);
            for (i, l) in if m.k == GOBE { crate::gobe::pose(m, self.clock) } else { pose(m, self.clock) } {
                let q = w * l;
                out.push((rig[i], EInst { m: [q.row(0).into(), q.row(1).into(), q.row(2).into()], ..li }));
            }
        }
        for s in &self.shots {
            let mut v = self.inst(Mat4::from_translation((s.p - cam).as_vec3()) * Mat4::from_rotation_y(s.life * 9.0) * Mat4::from_scale(Vec3::splat(0.26)), s.p, Vec4::ZERO);
            v.tint = [0.20, 0.12, 0.40, 1.0];
            out.push((rigs[LAMPYRE as usize][0], v));
        }
        self.raies(rigs, cam, out);
    }
    /// Une raie géante par région de 700 blocs, sur une orbite calculée depuis l'heure du monde.
    fn raies(&self, rigs: &[Vec<usize>], cam: DVec3, out: &mut Vec<(usize, EInst)>) {
        const R: f64 = 700.0;
        let c = (cam / R).floor().as_ivec3();
        for dz in -1..=1 {
            for dx in -1..=1 {
                let h = crate::noise::hash3(self.meta.seed, c.x + dx, 991, c.z + dz);
                let u = |s: u32| crate::noise::unit(h.wrapping_mul(2654435761).wrapping_add(s.wrapping_mul(0x9E37_79B9)) ^ (h >> s));
                let o = DVec3::new(((c.x + dx) as f64 + 0.3 + 0.4 * u(1) as f64) * R, 168.0 + 22.0 * u(2) as f64, ((c.z + dz) as f64 + 0.3 + 0.4 * u(3) as f64) * R);
                let r = 150.0 + 90.0 * u(4) as f64;
                let t = self.time * 7.5 / r + u(5) as f64 * 6.28;
                let p = o + DVec3::new(t.cos() * r, (t * 2.0).sin() * 9.0, t.sin() * r);
                let rel = (p - cam).as_vec3();
                let yaw = yaw_of(Vec3::new(-t.sin() as f32, 0.0, t.cos() as f32));
                let w = Mat4::from_translation(rel) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z(-0.16);
                let li = self.inst(Mat4::IDENTITY, DVec3::new(p.x, 240.0, p.z), Vec4::ZERO);
                let f = self.clock * 0.85 + u(6) * 9.0;
                let s = 5.0 / 16.0;
                let rig = &rigs[RAIE as usize];
                let mut add = |i: usize, l: Mat4| {
                    let q = w * l;
                    out.push((rig[i], EInst { m: [q.row(0).into(), q.row(1).into(), q.row(2).into()], ..li }));
                };
                add(0, Mat4::from_translation(Vec3::Y * f.sin() * -0.5));
                for side in [1.0f32, -1.0] {
                    // miroir par symétrie : l'échelle négative inverse aussi les faces, dessinées des deux côtés
                    let b = Mat4::from_scale(Vec3::new(side, 1.0, 1.0)) * Mat4::from_translation(Vec3::new(5.0 * s, -f.sin() * 0.5, 0.0)) * Mat4::from_rotation_z(f.sin() * 0.26 + 0.05);
                    add(1, b);
                    let b = b * Mat4::from_translation(Vec3::X * 10.8 * s) * Mat4::from_rotation_z((f - 0.8).sin() * 0.34);
                    add(2, b);
                    let b = b * Mat4::from_translation(Vec3::X * 10.8 * s) * Mat4::from_rotation_z((f - 1.6).sin() * 0.42);
                    add(3, b);
                }
                let mut b = Mat4::from_translation(Vec3::new(0.0, -f.sin() * 0.5, 13.0 * s));
                for i in 0..3 {
                    b = b * Mat4::from_rotation_y((f * 0.7 - i as f32 * 0.7).sin() * 0.14) * Mat4::from_rotation_x((f - i as f32 * 0.8).sin() * 0.10);
                    add(4, b * Mat4::from_scale(Vec3::new(1.0 - 0.28 * i as f32, 1.0 - 0.28 * i as f32, 1.0)));
                    b = b * Mat4::from_translation(Vec3::Z * 15.6 * s);
                }
            }
        }
    }
}
fn hostile_ground(s: State) -> bool {
    matches!(id(s), HERBE | TERRE | ROCHE | SABLE | NEIGE | ARDOISE | GRAVIER | ARGILE) || def(s).snd == Snd::Dirt || def(s).snd == Snd::Stone && def(s).tier <= 1
}
fn flat_opaque(s: State) -> bool {
    !matches!(def(s).kind, Kind::Leaves | Kind::Cross | Kind::Phase) && id(s) != VERRE
}

/// Position de chaque membre selon l'état. Unités : 1/16 de bloc.
fn pose(m: &Mob, clock: f32) -> Vec<(usize, Mat4)> {
    let t = |x: f32, y: f32, z: f32| Mat4::from_translation(Vec3::new(x, y, z) / 16.0);
    let (rx, ry, rz) = (Mat4::from_rotation_x, Mat4::from_rotation_y, Mat4::from_rotation_z);
    let sc = |x: f32, y: f32, z: f32| Mat4::from_scale(Vec3::new(x, y, z));
    let c = clock + m.seed * 20.0;
    let (w, a) = (m.walk, m.amp);
    let ease = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
    let mut o = Vec::with_capacity(16);
    match m.k {
        MEDUSE => {
            let ph = m.age * 1.9 + m.seed * 20.0;
            let bat = ph.sin().max(0.0);
            let (l, h) = (1.0 + 0.12 * (ph + 0.9).sin(), 1.0 - 0.14 * (ph + 0.9).sin());
            let b = t(0.0, 9.0, 0.0) * rx(-0.35 * bat);
            o.push((0, b * sc(l, h, l)));
            o.push((1, b * t(0.0, 1.0, 0.0) * sc(0.8 + 0.2 * bat, 0.8 + 0.2 * bat, 0.8 + 0.2 * bat)));
            for i in 0..6 {
                let a = i as f32 * 1.0472;
                let f = 0.22 * (ph - 0.9 - i as f32 * 0.35).sin();
                o.push((2, b * ry(a) * t(4.6 * l, -1.5, 0.0) * rz(0.12 + f * 0.6) * rx(f)));
            }
        }
        VEILLEUR => {
            let bob = (w * 2.0).cos().abs() * 0.5 * a;
            let b = t(0.0, bob + 0.12 * (c * 1.6).sin(), 0.0) * rx(-0.08 * a);
            o.push((0, b));
            let look = (c * 0.37).sin().powi(3) * 0.7 * (1.0 - a);
            o.push((1, b * t(0.0, 23.0, 0.0) * ry(look) * rx(0.06 * (c * 0.9).sin())));
            let sw = w.sin() * 0.7 * a;
            o.push((2, b * t(5.4, 22.5, 0.0) * rx(sw + 0.05 * (c * 1.3).sin())));
            // la main gauche tient la lampe
            let l = b * t(-5.4, 22.5, 0.0) * rx(0.80 + 0.05 * (c * 2.0).sin());
            o.push((2, l));
            o.push((4, l * t(0.0, -9.5, -0.5) * rx(-0.80 + 0.10 * (c * 3.1).sin() + 0.25 * sw)));
            let ls = w.sin() * 0.75 * a;
            o.push((3, t(2.1, 10.0, 0.0) * rx(ls)));
            o.push((3, t(-2.1, 10.0, 0.0) * rx(-ls)));
        }
        MOUTELLE => {
            let run = (a - 0.55).max(0.0) * 2.0;
            let bob = (w * 2.0).sin().abs() * a * 0.9;
            let br = 1.0 + 0.015 * (c * 2.2).sin();
            let b = t(0.0, bob, 0.0) * t(0.0, 8.0, 0.0) * rx((w).sin() * 0.10 * run) * rz((w).sin() * 0.05 * a) * t(0.0, -8.0, 0.0);
            o.push((0, b * sc(br, br, 1.0)));
            let eat = if m.st == St::Graze { ease(m.st_t * 1.6) } else { 0.0 };
            let look = (c * 0.31).sin().powi(3) * 0.6 * (1.0 - a);
            let h = b * t(0.0, 12.5 - eat * 4.0, -8.0) * ry(look * (1.0 - eat)) * rx(-eat * 0.95 + eat * 0.09 * (c * 9.0).sin() + 0.05 * (w * 2.0).sin() * a);
            o.push((1, h));
            for s in [1.0f32, -1.0] {
                let flop = 0.30 + 0.05 * (c * 1.3).sin() + 0.35 * a * (w * 2.0).sin().abs();
                o.push((2, h * t(3.8 * s, 3.6, -2.6) * ry(if s < 0.0 { PI } else { 0.0 }) * rz(flop)));
            }
            for (i, (x, z)) in [(3.6, -5.4), (-3.6, -5.4), (3.6, 5.6), (-3.6, 5.6)].into_iter().enumerate() {
                let ph = w + if run > 0.3 { if i < 2 { 0.0 } else { PI * 0.8 } } else if i == 0 || i == 3 { 0.0 } else { PI };
                o.push((3, t(x, 6.0 + bob * 0.4, z) * rx(ph.sin() * 0.85 * a)));
            }
            o.push((4, b * t(0.0, 12.0, 8.6) * rz((c * 5.0).sin() * 0.25 * if m.tame { 2.2 } else { 1.0 })));
        }
        ECHASSIER => {
            let flee = m.st == St::Flee;
            let air = flee && !m.ground;
            let bob = (w * 2.0).cos() * 0.7 * a;
            let peck = if m.st == St::Graze { let p = (m.st_t * 0.55).fract(); ease(p * 5.0) * ease((0.6 - p) * 5.0) } else { 0.0 };
            let b = t(0.0, 29.0 + bob, 0.0) * rx(if flee { -0.16 } else { 0.05 } - peck * 0.35);
            o.push((0, b));
            let nod = (w * 2.0).sin() * 0.13 * a;
            let n1 = b * t(0.0, 2.0, -6.0) * rx(-0.55 + nod - peck * 1.15 - if flee { 0.45 } else { 0.0 });
            o.push((1, n1));
            let look = (c * 0.27).sin().powi(3) * 0.9 * (1.0 - a) * (1.0 - peck);
            let n2 = n1 * t(0.0, 10.5, 0.0) * ry(look) * rx(0.34 - nod - peck * 0.35 + if flee { 0.3 } else { 0.0 });
            o.push((2, n2));
            for s in [1.0f32, -1.0] {
                let open = if air { 1.45 + (clock * 9.0).sin() * 0.35 } else if flee { 0.7 + (clock * 15.0).sin() * 0.45 } else { 0.06 + 0.03 * (c * 1.5).sin() };
                o.push((3, b * t(4.4 * s, 4.0, -3.5) * rz(open * s)));
                let ph = w + if s > 0.0 { 0.0 } else { PI };
                let rest = if a < 0.1 && m.st == St::Idle && (s > 0.0) == (m.seed > 0.5) { ease(m.st_t) } else { 0.0 };
                let (th, kn) = if air { (-0.7, 1.9) } else { (ph.sin() * 0.55 * a + rest * 0.9, (ph.cos().max(0.0) * 0.9 * a) + rest * 2.0) };
                let hip = t(2.4 * s, 26.0 + bob, 1.0) * rx(th);
                o.push((4, hip));
                o.push((5, hip * t(0.0, -12.3, 0.0) * rx(-kn)));
            }
        }
        LAMPYRE => {
            let b = t(0.0, 2.0, 0.0) * rx(0.35);
            o.push((0, b));
            let f = (clock * 46.0 + m.seed * 9.0).sin() * 0.9 + 0.3;
            o.push((1, b * t(0.5, 1.5, -1.0) * rz(f)));
            o.push((1, b * t(-0.5, 1.5, -1.0) * ry(PI) * rz(f)));
        }
        ARGENTINE => {
            let sw = (w).sin();
            let out = !m.wet && m.a > 0.0;
            let b = t(0.0, 3.0, 0.0) * if out { rz(PI / 2.0 + (clock * 14.0).sin() * 0.3) } else { ry(sw * 0.16) };
            o.push((0, b));
            o.push((1, b * t(0.0, 0.0, 4.0) * ry(-sw * 0.6)));
        }
        RODEUR => {
            let st = if m.st == St::Strike { m.st_t } else { -1.0 };
            // armé puis abattu
            let (wind, slash) = if st >= 0.0 { (ease(st / 0.34) * (1.0 - ease((st - 0.36) / 0.1)), ease((st - 0.36) / 0.1) * (1.0 - ease((st - 0.6) / 0.35))) } else { (0.0, 0.0) };
            let rush = m.st == St::Charge;
            let bob = (w * 2.0).sin().abs() * 1.3 * a;
            let lean = -0.30 - 0.22 * a - if rush { 0.25 } else { 0.0 } + wind * 0.45 - slash * 0.5;
            let hips = 20.0 - 1.6 * a - slash * 2.0;
            let b = t(0.0, hips + bob, 0.0) * rx(lean) * ry((w).sin() * 0.14 * a) * rz((c * 0.9).sin() * 0.04);
            o.push((0, b));
            let tw = if (c * 0.77).sin() > 0.93 { (c * 31.0).sin() * 0.35 } else { 0.0 };
            o.push((1, b * t(0.0, 15.0, -1.5) * rz(tw + (c * 0.4).sin() * 0.16) * rx(-lean * 0.75)));
            for s in [1.0f32, -1.0] {
                let ph = w + if s > 0.0 { PI } else { 0.0 };
                let sw = ph.sin() * 0.55 * a + (c * 1.1 + s).sin() * 0.06;
                let sh = b * t(6.0 * s, 13.0, 0.0) * rx(-lean * 0.8 + sw + wind * 2.5 + slash * 0.9 + if rush { -0.9 } else { 0.0 }) * rz(s * (0.14 + wind * 0.35 - slash * 0.35));
                o.push((2, sh));
                o.push((3, sh * t(0.0, -11.5, 0.0) * rx(0.32 + wind * 0.7 + slash * 0.2 + if rush { 0.7 } else { 0.0 })));
                let ph = w + if s > 0.0 { 0.0 } else { PI };
                let hip = t(2.4 * s, hips + bob, 0.0) * rx(0.22 + ph.sin() * 0.75 * a);
                o.push((4, hip));
                o.push((5, hip * t(0.0, -9.5, 0.0) * rx(-0.40 - (ph.cos().max(0.0)) * 0.9 * a)));
            }
        }
        SOUFFLEUR => {
            let k = if m.st == St::Wind { ease(m.st_t) } else { 0.0 };
            let blow = if m.st == St::Back { (1.0 - m.st_t * 2.5).max(0.0) } else { 0.0 };
            let q = 1.0 + 0.32 * k - 0.24 * blow + 0.03 * (c * 2.0).sin();
            let shake = if k > 0.6 { (clock * 60.0).sin() * 0.03 } else { 0.0 };
            let b = t(0.0, 9.0, 0.0) * rx(-0.12 * m.amp + k * 0.25 - blow * 0.35) * rz((c * 0.8).sin() * 0.08 + shake);
            o.push((0, b * sc(q, q * (1.0 + 0.04 * (c * 2.0).cos()), q)));
            o.push((1, b * t(0.0, -0.5, -6.0 * q) * sc(1.0 - 0.25 * k + 0.5 * blow, 1.0 - 0.25 * k + 0.5 * blow, 1.0 - 0.35 * k + 0.45 * blow)));
            o.push((2, b * t(0.0, -2.5, 0.0) * ry(c * 0.25) * sc(q, 1.0, q)));
            for i in 0..5 {
                let an = i as f32 * TAU / 5.0 + 0.4;
                let f = b * t(an.cos() * 4.4, -6.2 * q, an.sin() * 4.4 + 1.0) * rx(0.18 * (c * 1.7 + i as f32).sin() + 0.35 * m.amp) * rz(0.18 * (c * 1.4 + i as f32 * 2.0).cos());
                o.push((3, f));
                o.push((3, f * t(0.0, -9.0, 0.0) * rx(0.3 * (c * 1.7 + i as f32 - 0.9).sin() + 0.3 * m.amp) * sc(0.8, 0.9, 0.8)));
            }
        }
        _ => {
            let stun = m.st == St::Stun;
            let roll = if stun { ease(m.st_t / 0.35) * (1.0 - ease((m.st_t - 2.65) / 0.35)) } else { 0.0 };
            let wind = if m.st == St::Wind { ease(m.st_t * 2.0) } else { 0.0 };
            let ch = m.st == St::Charge;
            let j = if wind > 0.0 { (clock * 50.0).sin() * 0.35 } else { 0.0 };
            let b = t(j, 0.6 + (w * 2.0).sin().abs() * 0.5 * a + roll * 15.0, wind * 2.5) * rz(roll * PI) * rx(if ch { -0.10 } else { 0.07 * wind });
            o.push((0, b));
            o.push((3, b));
            o.push((1, b * t(0.0, 6.0, -10.0) * rx(if ch { -0.35 } else { -0.2 * wind } + 0.05 * (c * 1.4).sin())));
            for i in 0..6 {
                let s = if i % 2 == 0 { 1.0f32 } else { -1.0 };
                let ph = w * 1.6 + (i / 2) as f32 * 2.1 + if s > 0.0 { 0.0 } else { PI };
                let (sw, up) = if stun { ((clock * 13.0 + i as f32).sin() * 0.5, (clock * 11.0 + i as f32 * 1.7).cos() * 0.35) } else { (ph.sin() * 0.5 * a, ph.cos().max(0.0) * 0.4 * a) };
                o.push((2, b * t(6.4 * s, 5.0, (i / 2) as f32 * 6.2 - 5.4) * ry(if s < 0.0 { PI } else { 0.0 }) * ry(sw * s) * rz(up)));
            }
        }
    }
    o
}
/// Ligne de présentation pour les captures.
pub fn parade(g: &mut Game, kinds: &[u8], pace: f32) {
    let f = fwd(g.pl.yaw);
    let r = Vec3::new(-f.z, 0.0, f.x);
    let n = kinds.len() as f32;
    for (i, k) in kinds.iter().enumerate() {
        let o = f * 4.2 + r * (i as f32 - (n - 1.0) * 0.5) * 1.9;
        let mut p = g.pl.pos + o.as_dvec3();
        p.y = g.top(p.x.floor() as i32, p.z.floor() as i32).map_or(p.y, |y| y as f64 + 1.0) + match *k { SOUFFLEUR => 0.9, LAMPYRE => 1.3, ARGENTINE => 0.7, _ => 0.0 };
        let mut m = Mob::new(*k, p, 0.3 + 0.1 * i as f32);
        m.yaw = g.pl.yaw + PI + 0.55;
        m.size = 1.0;
        m.st = if pace > 0.0 { St::Walk } else { St::Idle };
        m.amp = pace;
        m.walk = 1.0;
        if *k == GOBE {
            m.var = i as u8 % 4;
            if i == 1 { (m.st, m.st_t, m.goal) = (St::Strike, 0.2, p + (fwd(m.yaw) * 1.8).as_dvec3() + DVec3::Y * 0.9); }
            if i == 2 { (m.amp, m.vel) = (1.0, Vec3::Y * 4.0); m.p.y += 0.5; m.prev = m.p; } else { m.ground = true; }
        }
        g.mobs.push(m);
    }
}
#[allow(dead_code)]
const _: u32 = models::LUM;
