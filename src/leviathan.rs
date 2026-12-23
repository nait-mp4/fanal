//! Le Léviathan d'encre : il a avalé cinq lumières, trois phares rallumés l'éveillent.
use crate::blocks::*;
use crate::env;
use crate::game::Game;
use crate::items::{self, Stack};
use crate::mobs::Shot;
use crate::render::EInst;
use crate::survie::Sfx;
use glam::{DVec3, IVec3, Mat4, Vec3, Vec4};
use std::collections::VecDeque;

pub const SEG: usize = 27;
const PAS: f64 = 2.45;
const FIN: f64 = 0.5;
/// Anneaux porteurs d'une lumière avalée.
pub const ORG: [usize; 5] = [3, 8, 13, 18, 23];
pub const VIE: f32 = 26.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lv {
    /// surgit de l'encre
    Leve,
    Cercle,
    /// ajuste sa charge, gueule ouverte
    Vise,
    Charge,
    /// aveuglé par une lumière
    Sonne,
    /// replonge et ressort ailleurs
    Plonge,
    Fuit,
    Meurt,
}
pub struct Levi {
    pub p: DVec3,
    pub vel: Vec3,
    path: VecDeque<DVec3>,
    pub st: Lv,
    pub t: f32,
    goal: DVec3,
    turn: f32,
    a: f32,
    pub jaw: f32,
    pub flash: [f32; 5],
    spit: f32,
    pub gone: usize,
    hit: bool,
    age: f32,
}
impl Levi {
    pub fn new(p: DVec3, turn: f32) -> Levi {
        let mut path = VecDeque::new();
        for i in 0..((SEG + 4) as f64 * PAS / FIN) as usize { path.push_back(p - DVec3::Y * i as f64 * FIN); }
        Levi { p, vel: Vec3::Y * 14.0, path, st: Lv::Leve, t: 0.0, goal: p, turn, a: 0.0, jaw: 0.0, flash: [0.0; 5], spit: 3.0, gone: SEG, hit: false, age: 0.0 }
    }
    fn set(&mut self, s: Lv) { self.st = s; self.t = 0.0; self.hit = false; }
    /// Position le long du corps, à une distance donnée derrière la tête.
    pub fn at(&self, d: f64) -> DVec3 {
        let off = (self.p - self.path[0]).length();
        if d <= off { return self.p.lerp(self.path[0], if off > 1e-6 { d / off } else { 0.0 }); }
        let k = (d - off) / FIN;
        let i = (k as usize).min(self.path.len() - 2);
        self.path[i].lerp(self.path[i + 1], (k - i as f64).min(1.0))
    }
    pub fn seg(&self, i: usize) -> DVec3 { self.at(3.0 + i as f64 * PAS) }
    fn trail(&mut self) {
        while (self.p - self.path[0]).length() > FIN {
            let q = self.path[0] + (self.p - self.path[0]).normalize() * FIN;
            self.path.push_front(q);
            self.path.pop_back();
        }
    }
}
fn girth(i: usize) -> f32 {
    let k = i as f32 / SEG as f32;
    (0.86 + 0.34 * (k * 4.2).sin().max(0.0)) * (1.0 - (k - 0.45).max(0.0) * 1.35)
}
fn look(d: Vec3) -> Mat4 {
    let d = d.normalize_or(Vec3::NEG_Z);
    Mat4::from_rotation_y((-d.x).atan2(-d.z)) * Mat4::from_rotation_x(d.y.clamp(-1.0, 1.0).asin())
}

impl Game {
    pub fn organs(&self) -> usize { self.meta.levi.iter().filter(|h| **h > 0.0).count() }
    fn vast_ink(&self) -> bool { let t = env::tod(self.time); t > 0.84 || t < 0.17 }
    /// Fait surgir la bête à distance du joueur.
    pub fn summon(&mut self) {
        let a = self.rng.f() * std::f32::consts::TAU;
        let q = self.pl.pos + DVec3::new(a.cos() as f64 * 52.0, 0.0, a.sin() as f64 * 52.0);
        let y = (self.world.gen.surf(q.x as i32, q.z as i32).h as f64).max(crate::gen::SEA as f64) - 6.0;
        let turn = if self.rng.f() < 0.5 { 1.0 } else { -1.0 };
        self.levi = Some(Levi::new(DVec3::new(q.x, y, q.z), turn));
        self.quake = 0.6;
        self.sound(Sfx::Roar, None, 1.0);
        self.say("Le Léviathan d'encre remonte. Cinq lumières brillent dans ses flancs.");
        self.say("Visez-les. Une lumière sur sa route l'aveugle.");
    }
    fn burst(&mut self, p: DVec3, n: usize, v: f32) {
        for _ in 0..n {
            let r = Vec3::new(self.rng.f() - 0.5, self.rng.f() - 0.4, self.rng.f() - 0.5);
            let (s, l) = (0.05 + 0.07 * self.rng.f(), 0.8 + 1.2 * self.rng.f());
            self.spark(p, r * v * 2.0, [1.0, 0.78, 0.40], s, l, 1.0, true);
        }
    }
    /// Une lumière avalée reçoit un coup.
    pub fn wound(&mut self, k: usize, dmg: f32) {
        let Some(l) = &mut self.levi else { return };
        if self.meta.levi[k] <= 0.0 || matches!(l.st, Lv::Meurt | Lv::Fuit) { return; }
        let dmg = if l.st == Lv::Sonne { dmg * 2.0 } else { dmg };
        l.flash[k] = 1.0;
        let p = l.seg(ORG[k]);
        self.meta.levi[k] -= dmg;
        self.mark = 0.35;
        self.sound(Sfx::Hit, Some(p), 1.0);
        if self.meta.levi[k] > 0.0 {
            self.burst(p, 14, 3.0);
            return;
        }
        self.meta.levi[k] = 0.0;
        self.burst(p, 90, 7.0);
        self.ink_puff(p, 30, 5.0);
        self.sound(Sfx::Break(Snd::Glass), None, 1.0);
        self.sound(Sfx::Phase, None, 1.0);
        self.quake = 0.4;
        let n = self.organs();
        if n > 0 {
            self.say(match n { 4 => "Une lumière s'échappe. Il en reste quatre.", 3 => "Trois lumières encore.", 2 => "Plus que deux.", _ => "La dernière vacille." });
            self.sound(Sfx::Roar, None, 0.8);
            if let Some(l) = &mut self.levi { l.set(Lv::Plonge); }
        } else {
            self.sound(Sfx::Roar, None, 1.0);
            self.say("Le Léviathan se défait.");
            if let Some(l) = &mut self.levi { l.set(Lv::Meurt); l.goal = l.p; }
        }
    }
    /// Lumière touchée par un rayon : (indice, distance).
    pub fn levi_ray(&self, o: DVec3, d: DVec3, reach: f64) -> Option<(usize, f64)> {
        let l = self.levi.as_ref()?;
        (0..5).filter(|k| self.meta.levi[*k] > 0.0).filter_map(|k| {
            let c = l.seg(ORG[k]) - o;
            let r = 1.75;
            let b = c.dot(d);
            let h = b * b - c.length_squared() + r * r;
            if h < 0.0 { return None; }
            let t = (b - h.sqrt()).max(0.0);
            (b > -r && t < reach).then_some((k, t))
        }).min_by(|a, b| a.1.total_cmp(&b.1))
    }
    /// Le corps arrête un projectile sans rien sentir.
    pub fn levi_body(&self, p: DVec3) -> bool {
        self.levi.as_ref().map_or(false, |l| l.st != Lv::Meurt && ((l.p - p).length() < 1.7 || (0..SEG).any(|i| (l.seg(i) - p).length() < 1.1 * girth(i) as f64)))
    }
    pub fn levi_step(&mut self, dt: f32) {
        let dt = dt.min(0.05);
        self.mark = (self.mark - dt).max(0.0);
        if self.aube {
            // la nuit s'achève d'un trait
            self.time += dt as f64 * env::DAY * 0.085;
            let t = env::tod(self.time);
            if (0.262..0.5).contains(&t) {
                self.aube = false;
                self.night_over();
                self.say("L'aube revient, plus tôt que prévu.");
                self.save();
            }
        }
        let day = env::day(self.time);
        if self.levi.is_none() {
            if self.meta.creative || self.no_spawn || self.meta.flags & crate::carnet::AUBE != 0 || self.meta.phares.len() < 3 || self.hp <= 0.0 { return; }
            let t = env::tod(self.time);
            if t > 0.74 && t < 0.80 && self.omen != day {
                self.omen = day;
                self.say("La mer d'encre frémit. Quelque chose a senti les phares.");
                self.sound(Sfx::Roar, None, 0.25);
            }
            let q = self.pl.pos.floor().as_ivec3();
            if self.vast_ink() && self.levi_day != day && self.world.sky_light(q.x, q.y + 1, q.z) >= 13 {
                self.levi_wait += dt;
                if self.levi_wait > 6.0 {
                    self.levi_wait = 0.0;
                    self.levi_day = day;
                    if self.organs() == 0 { self.meta.levi = [VIE; 5]; }
                    self.summon();
                }
            }
            return;
        }
        let mut l = self.levi.take().unwrap();
        let keep = self.levi_think(&mut l, dt);
        if keep { self.levi = Some(l); }
    }
    fn levi_think(&mut self, l: &mut Levi, dt: f32) -> bool {
        l.t += dt;
        l.age += dt;
        l.a += dt;
        for f in &mut l.flash { *f = (*f - dt * 3.0).max(0.0); }
        let me = self.pl.eye(1.0) - DVec3::Y * 0.5;
        let to = (me - l.p).as_vec3();
        let dist = to.length();
        let dir = l.vel.normalize_or(Vec3::Y);
        let alive = self.hp > 0.0;
        // relief sous la tête, deux secondes en avant
        let ahead = l.p + (dir * 9.0).as_dvec3();
        let floor = [l.p, ahead].iter().map(|q| self.world.gen.surf(q.x.floor() as i32, q.z.floor() as i32).h.max(crate::gen::SEA as f32)).fold(0.0, f32::max) as f64;
        let n = self.organs();
        let rage = (5 - n.min(5)) as f32;
        let mut want;
        let mut agil = 1.5;
        let mut speed = 15.0;
        let mut jaw = 0.08 + 0.05 * (l.age * 1.7).sin();
        match l.st {
            Lv::Leve => {
                want = Vec3::new(to.x * 0.01, 1.0, to.z * 0.01);
                speed = 20.0;
                jaw = if l.t > 0.8 { 0.7 } else { 0.1 };
                if l.t < 1.5 { self.ink_puff(l.p, 5, 6.0); }
                if l.p.y > floor + 24.0 || l.t > 4.0 { l.set(Lv::Cercle); }
            }
            Lv::Cercle => {
                let c = self.pl.pos;
                let r = DVec3::new(l.p.x - c.x, 0.0, l.p.z - c.z).as_vec3();
                let rn = r.normalize_or(Vec3::X);
                let tan = Vec3::new(-rn.z, 0.0, rn.x) * l.turn;
                let y = c.y + 13.0 + 6.0 * (l.age * 0.55).sin() as f64;
                want = tan - rn * ((r.length() - 27.0) * 0.06).clamp(-1.0, 1.0) + Vec3::Y * ((y - l.p.y) as f32 * 0.09).clamp(-0.9, 0.9);
                speed = 15.0 + rage;
                l.spit -= dt;
                if l.spit < 0.0 && alive && dist < 60.0 && self.sees(l.p, me) {
                    l.spit = 3.4 - rage * 0.3;
                    // crachats en cloche
                    for k in 0..3 {
                        let t = (dist / 24.0).max(0.5);
                        let j = Vec3::new(self.rng.f() - 0.5, 0.0, self.rng.f() - 0.5) * (1.0 + k as f32 * 3.0);
                        let v = (to + j + self.pl.vel * t * 0.5) / t + Vec3::Y * 4.5 * t;
                        self.shots.push(Shot { p: l.p + (dir * 2.4).as_dvec3(), v, life: 6.0 });
                    }
                    l.jaw = 0.8;
                    self.sound(Sfx::Mob(crate::mobs::SOUFFLEUR, 3), Some(me - (to.normalize_or(Vec3::Y) * dist.min(14.0)).as_dvec3()), 1.0);
                }
                if l.t > 7.5 - rage * 0.9 && alive && !self.warded(l.p) && dist < 70.0 && self.sees(l.p, me) {
                    l.set(Lv::Vise);
                    self.sound(Sfx::Roar, Some(me - (to.normalize_or(Vec3::Y) * dist.min(10.0)).as_dvec3()), 1.0);
                } else if l.t > 16.0 { l.turn = -l.turn; l.t = 3.0; }
                if !self.vast_ink() && !self.aube { l.set(Lv::Fuit); self.say("Le jour le chasse. Il reviendra à la nuit."); }
            }
            Lv::Vise => {
                want = to;
                agil = 4.2;
                speed = 5.0;
                jaw = 0.95;
                l.goal = me + (self.pl.vel * (dist / 34.0).min(0.8)).as_dvec3();
                if l.t > 1.25 {
                    l.set(Lv::Charge);
                    l.vel = (l.goal - l.p).as_vec3().normalize_or(Vec3::NEG_Y) * 30.0;
                }
            }
            Lv::Charge => {
                want = if l.t < 0.45 { (l.goal - l.p).as_vec3() } else { dir };
                agil = 1.6;
                speed = 33.0 + rage;
                jaw = 0.85;
                let q = (l.p + (dir * 2.0).as_dvec3()).floor().as_ivec3();
                let lit = self.world.block_light(q.x, q.y, q.z);
                if lit >= 8 || self.warded(l.p) {
                    l.set(Lv::Sonne);
                    self.quake = 0.35;
                    self.burst(l.p, 50, 6.0);
                    self.sound(Sfx::Roar, Some(me - (to.normalize_or(Vec3::Y) * dist.min(12.0)).as_dvec3()), 0.7);
                    self.say("La lumière l'aveugle. Frappez !");
                } else if !l.hit && dist < 3.0 && self.sees(l.p, me) {
                    l.hit = true;
                    self.hurt(7.0, Some(l.p), "Le Léviathan vous a happé.");
                    self.ink_t = (self.ink_t + 1.5).min(4.0);
                    self.quake = 0.5;
                } else if l.t > 2.0 || (l.p.y < floor + 1.0 && l.t > 0.6) {
                    self.ink_puff(l.p, 30, 6.0);
                    l.turn = -l.turn;
                    l.set(Lv::Cercle);
                }
            }
            Lv::Sonne => {
                // il dérive bas, à portée de lame
                let c = self.pl.pos;
                let r = DVec3::new(l.p.x - c.x, 0.0, l.p.z - c.z).as_vec3();
                let rn = r.normalize_or(Vec3::X);
                want = Vec3::new(-rn.z, 0.0, rn.x) * l.turn - rn * ((r.length() - 7.0) * 0.12).clamp(-1.0, 1.0) + Vec3::Y * ((c.y + 2.2 - l.p.y) as f32 * 0.25).clamp(-1.0, 1.0);
                speed = 5.5;
                agil = 2.2;
                jaw = 0.4 + 0.2 * (l.t * 9.0).sin();
                if self.rng.f() < dt * 24.0 { self.burst(l.p + DVec3::Y * 1.4, 1, 1.0); }
                if l.t > 7.0 { l.set(Lv::Cercle); }
            }
            Lv::Plonge => {
                want = if l.t < 0.5 { dir + Vec3::NEG_Y } else { Vec3::NEG_Y };
                speed = 28.0;
                agil = 2.6;
                jaw = 0.6;
                if l.p.y < floor + 2.0 && l.p.y > floor - 4.0 { self.ink_puff(l.p, 4, 6.0); }
                if l.t > 5.0 {
                    let a = self.rng.f() * std::f32::consts::TAU;
                    let q = self.pl.pos + DVec3::new(a.cos() as f64 * 42.0, 0.0, a.sin() as f64 * 42.0);
                    let y = self.world.gen.surf(q.x as i32, q.z as i32).h.max(crate::gen::SEA as f32) as f64 - 5.0;
                    let mut k = Levi::new(DVec3::new(q.x, y, q.z), l.turn);
                    k.flash = l.flash;
                    *l = k;
                    self.quake = 0.35;
                    self.sound(Sfx::Roar, None, 0.6);
                }
            }
            Lv::Fuit => {
                want = dir * 0.4 + Vec3::NEG_Y;
                speed = 26.0;
                if l.t > 5.0 { return false; }
            }
            Lv::Meurt => {
                want = Vec3::new((l.age * 2.2).cos(), 1.1, (l.age * 2.2).sin());
                speed = 11.0;
                agil = 3.0;
                jaw = 1.0;
                // les anneaux éclatent de la queue vers la tête
                let left = SEG.saturating_sub((l.t / 5.0 * SEG as f32) as usize);
                while l.gone > left {
                    l.gone -= 1;
                    let p = l.seg(l.gone);
                    self.ink_puff(p, 10, 4.0);
                    self.burst(p, 26, 5.0);
                    if l.gone % 3 == 0 { self.sound(Sfx::Phase, None, 0.6); }
                }
                if l.t > 5.4 {
                    let p = l.p;
                    self.burst(p, 260, 13.0);
                    self.quake = 0.8;
                    self.flash = 0.0;
                    self.hop = 0.85;
                    self.sound(Sfx::Sleep, None, 1.0);
                    self.sound(Sfx::Thunder, None, 0.5);
                    self.flag(crate::carnet::AUBE);
                    self.aube = true;
                    self.shots.clear();
                    let d = self.pl.pos + DVec3::new(0.0, 2.2, 0.0) + (self.pl.dir() * 1.5).as_dvec3();
                    for (i, k) in [(COEUR_AUBE as u16, 1), (items::ECLAT, 12), (items::ENCRE, 8)] { self.spill(d, Stack::new(i, k)); }
                    self.say("Il vous laisse un cœur d'aube. Posez-le : l'encre n'y viendra plus.");
                    return false;
                }
            }
        }
        // ne traverse le sol que pour plonger ou charger
        if !matches!(l.st, Lv::Plonge | Lv::Fuit | Lv::Charge | Lv::Leve) {
            let low = floor + if l.st == Lv::Sonne { 1.6 } else { 6.0 };
            if l.p.y < low { want = want.normalize_or(Vec3::X) + Vec3::Y * ((low - l.p.y) as f32 * 0.5).min(2.5); agil *= 1.6; }
        }
        // ondulation du corps
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let wave = if matches!(l.st, Lv::Charge | Lv::Vise | Lv::Plonge) { 0.05 } else { 0.42 };
        let want = want.normalize_or(Vec3::Y) + side * (l.age * 2.1).sin() * wave + Vec3::Y * (l.age * 1.5).cos() * wave * 0.4;
        let nd = (dir + (want.normalize_or(dir) - dir) * (agil * dt).min(1.0)).normalize_or(dir);
        let sp = l.vel.length() + (speed - l.vel.length()) * (dt * 2.4).min(1.0);
        l.vel = nd * sp;
        l.p += (l.vel * dt).as_dvec3();
        l.trail();
        l.jaw += (jaw - l.jaw) * (dt * 6.0).min(1.0);
        // le corps qui passe bouscule
        if alive && l.st != Lv::Meurt && l.st != Lv::Sonne {
            for i in (0..SEG).step_by(2) {
                if (l.seg(i) - me).length() < 1.5 * girth(i) as f64 + 0.3 { self.hurt(2.0, Some(l.seg(i)), "Le Léviathan vous a écrasé."); break; }
            }
        }
        if self.rng.f() < dt * 20.0 {
            let i = self.rng.int(0, SEG as i32 - 1) as usize;
            self.ink_puff(l.seg(i), 1, 0.6);
        }
        true
    }
    pub fn levi_lamps(&self, cam: DVec3) -> Vec<Vec4> {
        let Some(l) = &self.levi else { return vec![] };
        (0..5).filter(|k| self.meta.levi[*k] > 0.0 && ORG[*k] < l.gone).map(|k| (l.seg(ORG[k]) - cam).as_vec3().extend(9.0)).collect()
    }
    pub fn levi_geo(&self, rigs: &[Vec<usize>], cam: DVec3, out: &mut Vec<(usize, EInst)>) {
        let (Some(l), Some(rig)) = (&self.levi, rigs.get(crate::sculpt::LEVIATHAN)) else { return };
        let mut add = |i: usize, m: Mat4, at: DVec3, glow: f32, hurt: f32| {
            let mut e = self.inst(m, at, if hurt > 0.0 { Vec4::new(1.0, 0.95, 0.75, hurt * 0.8) } else { Vec4::ZERO });
            // il porte sa propre lueur : jamais tout à fait noir
            e.light = [e.light[0].max(glow), e.light[1].max(glow * 0.85), e.light[2].max(glow * 1.1), e.light[3].max(0.75)];
            out.push((rig[i], e));
        };
        let stun = if l.st == Lv::Sonne { 0.35 } else { 0.0 };
        let w = Mat4::from_translation((l.p - cam).as_vec3()) * look(l.vel) * Mat4::from_rotation_z(if l.st == Lv::Sonne { (l.t * 2.0).sin() * 0.35 } else { 0.0 });
        add(0, w, l.p, 0.22, stun);
        add(1, w * Mat4::from_translation(Vec3::new(0.0, -0.45, 1.0)) * Mat4::from_rotation_x(-l.jaw * 0.75), l.p, 0.22, stun);
        for i in 0..l.gone.min(SEG) {
            let p = l.seg(i);
            let d = (l.at(3.0 + i as f64 * PAS - 1.0) - l.at(3.0 + i as f64 * PAS + 1.0)).as_vec3();
            let g = girth(i);
            let m = Mat4::from_translation((p - cam).as_vec3()) * look(d) * Mat4::from_rotation_z((l.age * 1.3 - i as f32 * 0.35).sin() * 0.16);
            if let Some(k) = ORG.iter().position(|o| *o == i) {
                let on = self.meta.levi[k] > 0.0;
                let beat = 1.0 + 0.06 * (l.age * 5.0 - i as f32).sin();
                add(if on { 3 } else { 4 }, m * Mat4::from_scale(Vec3::splat(g.max(0.8) * if on { beat } else { 1.0 })), p, if on { 0.9 } else { 0.10 }, l.flash[k]);
            } else {
                add(if i == SEG - 1 { 6 } else { 2 }, m * Mat4::from_scale(Vec3::new(g, g, 1.0)), p, 0.16, 0.0);
                if i % 5 == 0 && i < SEG - 3 {
                    for s in [1.0f32, -1.0] {
                        let f = (l.age * 2.4 - i as f32 * 0.4).sin() * 0.38;
                        add(5, m * Mat4::from_scale(Vec3::new(s, 1.0, 1.0)) * Mat4::from_translation(Vec3::X * 0.9 * g) * Mat4::from_rotation_z(f), p, 0.3, 0.0);
                    }
                }
            }
        }
    }

    // --- lance-lueur
    pub fn shoot(&mut self) {
        if self.shoot_t > 0.0 { return; }
        let n = items::count(&self.inv, &|i| i == items::DARD);
        if n == 0 && !self.meta.creative {
            self.say("Plus de dards. Un éclat et des bâtons en donnent huit.");
            self.shoot_t = 0.5;
            return;
        }
        if !self.meta.creative { items::take(&mut self.inv, &|i| i == items::DARD, 1); }
        self.shoot_t = 0.42;
        self.swing = 0.55;
        self.kick -= 0.012;
        let d = self.pl.dir();
        let p = self.pl.eye(1.0) + (d * 0.4 + Vec3::NEG_Y * 0.10).as_dvec3();
        self.darts.push(Shot { p, v: d * 52.0 + Vec3::Y * 1.2, life: 4.0 });
        self.sound(Sfx::Tir, None, 0.8);
    }
    pub fn darts_step(&mut self, dt: f32) {
        self.shoot_t = (self.shoot_t - dt).max(0.0);
        let mut l = std::mem::take(&mut self.darts);
        l.retain_mut(|s| {
            s.life -= dt;
            s.v.y -= 11.0 * dt;
            let (o, step) = (s.p, s.v * dt);
            let len = step.length() as f64;
            let d = step.normalize_or(Vec3::Z).as_dvec3();
            if let Some((k, t)) = self.levi_ray(o, d, len + 0.2) {
                self.spark(o + d * t, Vec3::ZERO, [1.0, 0.9, 0.6], 0.3, 0.2, 0.0, true);
                self.wound(k, 9.0);
                return false;
            }
            let n = (len / 0.25).ceil().max(1.0) as i32;
            for i in 1..=n {
                let q = o + d * len * i as f64 / n as f64;
                if let Some(i) = self.mobs.iter().position(|m| m.dead == 0.0 && { let mut b = m.aabb(); b.a -= DVec3::splat(0.15); b.b += DVec3::splat(0.15); b.hits(&crate::player::Aabb { a: q, b: q + DVec3::splat(0.01) }) }) {
                    self.dart_mob(i, s.v);
                    return false;
                }
                if self.levi_body(q) {
                    self.ink_puff(q, 6, 2.0);
                    self.sound(Sfx::Splash, Some(q), 0.4);
                    return false;
                }
                let b = q.floor().as_ivec3();
                let st = self.world.get(b.x, b.y, b.z);
                // le dard éclaire : il se fiche dans la voile et traverse l'ombre
                if def(st).solid && id(st) != OMBRE {
                    let c = (q - d * 0.45).floor().as_ivec3();
                    let v = [c, b + IVec3::Y].into_iter().find(|c| { let w = self.world.get(c.x, c.y, c.z); w == 0 || id(w) == BRAISE || replaceable(w) && id(w) != EAU });
                    if let Some(c) = v {
                        self.put(c, BRAISE as u16);
                        self.meta.braises.retain(|b| b.0 != [c.x, c.y, c.z]);
                        self.meta.braises.push(([c.x, c.y, c.z], 40.0));
                    }
                    self.sound(Sfx::Lamp, Some(q), 0.8);
                    self.burst(q, 8, 1.6);
                    return false;
                }
                if id(st) == EAU { self.sound(Sfx::Splash, Some(q), 0.5); return false; }
            }
            s.p = o + step.as_dvec3();
            self.spark(o, Vec3::ZERO, [1.0, 0.82, 0.45], 0.05, 0.28, 0.0, true);
            self.spark(o + step.as_dvec3() * 0.5, Vec3::ZERO, [1.0, 0.72, 0.35], 0.04, 0.24, 0.0, true);
            s.life > 0.0
        });
        l.append(&mut self.darts);
        self.darts = l;
        // les braises s'éteignent une à une
        let mut b = std::mem::take(&mut self.meta.braises);
        b.retain_mut(|(p, t)| {
            if !self.world.loaded(p[0], p[2]) { return true; }
            *t -= dt;
            if *t > 0.0 { return id(self.world.get(p[0], p[1], p[2])) == BRAISE; }
            if id(self.world.get(p[0], p[1], p[2])) == BRAISE {
                self.put(IVec3::from(*p), 0);
                self.burst(IVec3::from(*p).as_dvec3() + DVec3::splat(0.5), 5, 0.6);
            }
            false
        });
        b.append(&mut self.meta.braises);
        self.meta.braises = b;
    }
    pub fn dart_geo(&self, rigs: &[Vec<usize>], cam: DVec3, out: &mut Vec<(usize, EInst)>) {
        let Some(rig) = rigs.get(crate::sculpt::LEVIATHAN) else { return };
        for s in &self.darts {
            let mut e = self.inst(Mat4::from_translation((s.p - cam).as_vec3()) * look(s.v), s.p, Vec4::ZERO);
            e.light = [1.0; 4];
            out.push((rig[7], e));
        }
    }
}
