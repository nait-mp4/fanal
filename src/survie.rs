//! Règles de survie : santé, faim, encre, objets au sol, artisanat des blocs actifs, eau, végétation.
use crate::blocks::{self, *};
use crate::env;
use crate::game::*;
use crate::items::{self, Stack};
use crate::player::{sweep, Aabb, Ev};
use glam::{DVec3, IVec3, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sfx {
    Step(Snd),
    Dig(Snd),
    Break(Snd),
    Place(Snd),
    Hurt,
    Eat,
    Pop,
    Splash,
    Door,
    Lamp,
    Craft,
    Swing,
    Hit,
    Tide,
    Sleep,
    Phase,
    Land(Snd),
    Mob(u8, u8),
    Engine,
    Thunder,
    Roar,
    Tir,
    /// carillon : note, timbre
    Note(u8, u8),
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Drop {
    pub p: [f64; 3],
    #[serde(skip)]
    pub v: Vec3,
    pub s: Stack,
    pub age: f32,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Furnace {
    /// matière, combustible, résultat
    pub s: [Stack; 3],
    pub burn: f32,
    pub burn_max: f32,
    pub cook: f32,
}
pub const COOK: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Open {
    Bag,
    Bench,
    Chest(IVec3),
    Furnace(IVec3),
    Phare(IVec3),
    Book,
    /// hameau, métier
    Troc([i32; 3], u8),
}

impl Game {
    pub fn sound(&mut self, s: Sfx, at: Option<DVec3>, vol: f32) {
        if self.sfx.len() < 64 {
            self.sfx.push((s, at, vol));
        }
    }
    /// Modifie un bloc et réveille l'eau voisine.
    pub fn put(&mut self, p: IVec3, s: State) {
        if id(s) == COEUR_AUBE {
            self.meta.aubes.push([p.x, p.y, p.z]);
        } else if !self.meta.aubes.is_empty() {
            self.meta.aubes.retain(|q| *q != [p.x, p.y, p.z]);
        }
        self.optique_put(p, s);
        self.equerre_put(p, s);
        self.world.set(p.x, p.y, p.z, s);
        self.wake(p);
        for d in DIRS {
            self.wake(p + d);
        }
    }
    fn wake(&mut self, p: IVec3) {
        let near = std::iter::once(IVec3::ZERO).chain(DIRS).any(|d| { let q = p + d; id(self.world.get(q.x, q.y, q.z)) == EAU });
        if near {
            self.flow.insert(p);
        }
    }
    /// Un pas d'écoulement (5 fois par seconde).
    pub fn flow_step(&mut self) {
        let list: Vec<IVec3> = self.flow.drain().take(600).collect();
        for p in list {
            let g = |q: IVec3| self.world.get(q.x, q.y, q.z);
            let s = g(p);
            let free = replaceable(s) || matches!(blocks::def(s).kind, Kind::Cross | Kind::Crop | Kind::Torch);
            if !free || (s as u8 == EAU && meta(s) == 0) || id(s) == ALGUE || !self.world.loaded(p.x, p.z) {
                continue;
            }
            let mut want = None;
            if id(g(p + IVec3::Y)) == EAU {
                want = Some(8u8);
            } else {
                let mut best = 9;
                let mut src = 0;
                for d in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                    let n = g(p + d);
                    if id(n) != EAU {
                        continue;
                    }
                    let below = g(p + d - IVec3::Y);
                    // l'eau s'étale seulement si elle ne peut pas tomber
                    let held = blocks::def(below).solid || meta(n) == 0 || (id(below) == EAU && meta(below) == 0);
                    if held {
                        let l = if meta(n) & 8 != 0 { 0 } else { meta(n) & 7 };
                        best = best.min(l + 1);
                        src += (meta(n) == 0) as u8;
                    }
                }
                let below = g(p - IVec3::Y);
                if src >= 2 && (blocks::def(below).solid || below == EAU as u16) {
                    want = Some(0);
                } else if best <= 7 {
                    want = Some(best);
                }
            }
            let ns = want.map_or(if id(s) == EAU { 0 } else { s }, |m| state(EAU, m));
            if ns != s {
                if id(s) != EAU && id(s) != AIR && id(ns) == EAU {
                    self.drop_block(p, s, 9, true);
                }
                self.put(p, ns);
            }
        }
    }

    pub fn spill(&mut self, at: DVec3, s: Stack) {
        if s.empty() {
            return;
        }
        let v = Vec3::new(self.rng.range(-1.3, 1.3), self.rng.range(2.0, 3.2), self.rng.range(-1.3, 1.3));
        self.drops.push(Drop { p: at.into(), v, s, age: 0.0 });
    }
    pub fn drop_block(&mut self, p: IVec3, s: State, tier: u8, right: bool) {
        for d in items::drops(s, tier, right, &mut || self.rng.f()) {
            self.spill(p.as_dvec3() + DVec3::splat(0.5), d);
        }
        // contenu des rangements
        self.fill_chest(p, s);
        if let Some(c) = self.chests.remove(&key(p)) {
            for s in c {
                self.spill(p.as_dvec3() + DVec3::splat(0.5), s);
            }
        }
        if let Some(f) = self.furnaces.remove(&key(p)) {
            for s in f.s {
                self.spill(p.as_dvec3() + DVec3::splat(0.5), s);
            }
        }
    }
    pub fn throw(&mut self, s: Stack) {
        if s.empty() {
            return;
        }
        let d = self.pl.dir();
        let p = self.pl.eye(1.0) + (d * 0.4).as_dvec3() - DVec3::Y * 0.25;
        self.drops.push(Drop { p: p.into(), v: d * 6.0 + Vec3::Y * 1.2, s, age: -1.0 });
    }
    pub fn drops_step(&mut self, dt: f32) {
        let mut ds = std::mem::take(&mut self.drops);
        let me = self.pl.pos + DVec3::Y * 0.7;
        ds.retain_mut(|d| {
            let mut p = DVec3::from(d.p);
            if !self.world.loaded(p.x.floor() as i32, p.z.floor() as i32) {
                return true;
            }
            d.age += dt;
            let b = p.floor().as_ivec3();
            let wet = blocks::wet(self.world.get(b.x, b.y, b.z));
            d.v.y += if wet { 6.0 } else { -20.0 } * dt;
            if wet {
                d.v *= 1.0 - 3.0 * dt;
            }
            let to = me - p;
            let dist = to.length();
            let alive = self.hp > 0.0;
            if d.age > 0.45 && dist < 2.1 && alive && items::room(&self.inv, &d.s) {
                d.v = (to.normalize() * 9.0).as_vec3();
                if dist < 0.75 {
                    let left = items::give(&mut self.inv, d.s);
                    if left.n < d.s.n {
                        self.sfx.push((Sfx::Pop, None, 0.5));
                        self.picked.push((Stack { n: d.s.n - left.n, ..d.s }, 2.2));
                    }
                    d.s = left;
                    if left.empty() {
                        return false;
                    }
                }
                p += (d.v * dt).as_dvec3();
            } else {
                let m = sweep(&self.world, &[], Aabb::feet(p, 0.12, 0.24), (d.v * dt).as_dvec3(), 0.0, &self.glow());
                p += m.d;
                if m.hit[1] {
                    d.v = Vec3::new(d.v.x * 0.8, 0.0, d.v.z * 0.8);
                }
                if m.hit[0] { d.v.x = 0.0; }
                if m.hit[2] { d.v.z = 0.0; }
            }
            d.p = p.into();
            d.age < 600.0 && p.y > -10.0
        });
        self.drops.append(&mut ds);
        for p in &mut self.picked {
            p.1 -= dt;
        }
        self.picked.retain(|p| p.1 > 0.0);
        if self.picked.len() > 6 {
            self.picked.remove(0);
        }
    }

    pub fn furnaces_step(&mut self, dt: f32) {
        let mut lit = vec![];
        for (k, f) in &mut self.furnaces {
            let out = (!f.s[0].empty()).then(|| items::smelt(f.s[0].id)).flatten();
            let ok = out.map_or(false, |o| f.s[2].empty() || (f.s[2].id == o && f.s[2].n < items::max_stack(o)));
            let was = f.burn > 0.0;
            if f.burn <= 0.0 && ok && !f.s[1].empty() && items::fuel(f.s[1].id) > 0.0 {
                f.burn = items::fuel(f.s[1].id);
                f.burn_max = f.burn;
                f.s[1].take(1);
            }
            if f.burn > 0.0 {
                f.burn -= dt;
                if ok {
                    f.cook += dt;
                    if f.cook >= COOK {
                        f.cook = 0.0;
                        f.s[0].take(1);
                        let o = out.unwrap();
                        if f.s[2].empty() { f.s[2] = Stack::new(o, 1) } else { f.s[2].n += 1 }
                    }
                }
            }
            if !ok {
                f.cook = 0.0;
            }
            if was != (f.burn > 0.0) {
                lit.push((*k, f.burn > 0.0));
            }
        }
        for (k, on) in lit {
            let s = self.world.get(k.0, k.1, k.2);
            if id(s) == FOURNEAU {
                self.world.set(k.0, k.1, k.2, state(FOURNEAU, meta(s) & !8 | (on as u8) << 3));
            }
        }
    }

    pub fn hurt(&mut self, dmg: f32, from: Option<DVec3>, why: &'static str) -> bool {
        if self.meta.creative || self.hp <= 0.0 || (self.inv_t > 0.0 && from.is_some()) {
            return false;
        }
        let dmg = if from.is_some() { dmg * (1.0 - items::armor(self.equipped[0].id)) } else { dmg };
        self.hp -= dmg;
        self.flash = 1.0;
        self.inv_t = 0.45;
        self.sound(Sfx::Hurt, None, 0.9);
        if let Some(f) = from {
            let d = (self.pl.pos - f).as_vec3();
            let d = Vec3::new(d.x, 0.0, d.z).normalize_or(Vec3::Z);
            self.pl.vel += d * 6.0 + Vec3::Y * 3.0;
            self.kick = 0.05 * if d.dot(Vec3::new(self.pl.yaw.cos(), 0.0, -self.pl.yaw.sin())) > 0.0 { 1.0 } else { -1.0 };
        }
        if self.hp <= 0.0 {
            self.hp = 0.0;
            self.death = why;
            self.deaths += 1;
            let at = self.pl.pos + DVec3::Y * 0.6;
            for s in self.inv.iter_mut().chain(self.equipped.iter_mut()).map(std::mem::take).collect::<Vec<_>>() {
                self.spill(at, s);
            }
        }
        true
    }
    pub fn respawn(&mut self) {
        self.pl = crate::player::Player::new(DVec3::from(self.meta.spawn));
        self.bord = None;
        self.hp = 20.0;
        self.food = 20.0;
        self.air = 12.0;
        self.ink_t = 0.0;
        self.flash = 0.0;
        self.ready = false;
    }
    /// Lumière qui protège : blocs éclairants ou fanal porté.
    pub fn safe_light(&self, p: DVec3) -> f32 {
        let b = p.floor().as_ivec3();
        let mut l = (self.world.block_light(b.x, b.y, b.z) as f32).max(self.nef_light(p)).max(self.gobe_light(p)).max(self.celeste_light(p));
        let g = self.glow();
        if g.r > 0.0 {
            l = l.max(14.0 * (1.0 - (p - g.pos).length() as f32 / g.r).max(0.0));
        }
        l
    }
    /// La marée d'encre recouvre-t-elle ce point à découvert ?
    pub fn in_ink(&self, p: DVec3) -> bool {
        let (lvl, d) = self.ink();
        let b = p.floor().as_ivec3();
        d > 0.35 && p.y < lvl as f64 - 0.4 && !self.warded(p) && self.world.sky_light(b.x, b.y, b.z) >= 6
    }

    pub fn survive(&mut self, dt: f32) {
        self.inv_t -= dt;
        self.flash = (self.flash - dt * 1.8).max(0.0);
        self.kick -= self.kick * (dt * 9.0).min(1.0);
        let evs = std::mem::take(&mut self.pl.events);
        let f = (self.pl.pos - DVec3::Y * 0.3).floor().as_ivec3();
        let under = self.world.get(f.x, f.y, f.z);
        let snd = if self.pl.water { Snd::Water } else { blocks::def(under).snd };
        for e in evs {
            match e {
                Ev::Step => {
                    self.sound(Sfx::Step(snd), None, if self.pl.sneak > 0.5 { 0.12 } else { 0.4 });
                    self.food_use += if self.pl.sprint { 0.030 } else { 0.007 };
                }
                Ev::Jump => self.food_use += 0.04,
                Ev::Land(h) => {
                    self.sound(Sfx::Land(snd), None, (h * 0.18).min(1.0));
                    let b = self.pl.pos.floor().as_ivec3();
                    self.chips(b - IVec3::Y, under, (h * 3.0).min(24.0) as usize, None);
                    if h > 3.6 {
                        self.hurt(((h - 3.0) * 1.05).floor(), None, "Une chute de trop.");
                    }
                }
                Ev::Splash(v) => {
                    self.sound(Sfx::Splash, None, (v * 0.09).min(1.0));
                    let b = self.pl.pos.floor().as_ivec3();
                    self.splash(b, (v * 2.5) as usize);
                }
                Ev::None => {}
            }
        }
        if self.meta.creative {
            self.hp = 20.0;
            self.food = 20.0;
            self.ink_t = 0.0;
            return;
        }
        if self.hp <= 0.0 {
            return;
        }
        self.food_use += dt / 115.0;
        if self.food_use > 1.0 {
            self.food_use -= 1.0;
            self.food = (self.food - 1.0).max(0.0);
        }
        self.regen += dt;
        if self.food >= 15.0 && self.hp < 20.0 && self.regen > 3.2 {
            self.regen = 0.0;
            self.hp = (self.hp + 1.0).min(20.0);
            self.food_use += 0.5;
        } else if self.food <= 0.0 && self.hp > 3.0 && self.regen > 4.0 {
            self.regen = 0.0;
            self.hurt(1.0, None, "La faim a eu le dernier mot.");
        }
        let souffle = self.pl.eye_water && {
            let c = self.pl.eye(1.0).floor().as_ivec3();
            (-3..=3).any(|z| (-4..=2).any(|y| (-3..=3).any(|x| id(self.world.get(c.x + x, c.y + y, c.z + z)) == EVENT)))
        };
        if self.pl.eye_water && !souffle {
            self.air -= dt;
            if self.air < -1.0 {
                self.air = 0.0;
                self.hurt(2.0, None, "Plus d'air, plus de lumière.");
            }
        } else {
            self.air = (self.air + dt * 6.0).min(12.0);
        }
        // marée d'encre : supportable quelques secondes, puis elle ronge
        let chest = self.pl.pos + DVec3::Y * 0.9;
        // la roche ardente brûle qui s'y attarde debout
        if self.pl.ground && self.pl.sneak < 0.5 {
            let q = (self.pl.pos - DVec3::Y * 0.3).floor().as_ivec3();
            if id(self.world.get(q.x, q.y, q.z)) == MAGMA {
                self.burn_t += dt;
                if self.burn_t > 0.8 { self.burn_t = 0.0; self.hurt(1.0, None, "La roche ardente vous a consumé."); }
            }
        }
        let inked = self.in_ink(chest) && self.safe_light(chest) < 5.0;
        self.ink_t = if inked { self.ink_t + dt } else { (self.ink_t - dt * 1.6).max(0.0).min(4.0) };
        self.pl.speed_k = 1.0 - 0.35 * (self.ink_t / 4.0).min(1.0);
        if self.ink_t > 5.2 {
            self.ink_t = 4.0;
            self.hurt(1.5, None, "L'encre vous a effacé.");
        }
        // brûlure des épines et du corail
        let b = self.pl.pos.floor().as_ivec3();
        if DIRS.iter().any(|d| { let q = b + *d; id(self.world.get(q.x, q.y, q.z)) == AIGUILLON && (q.as_dvec3() + DVec3::splat(0.5) - self.pl.pos).length() < 0.86 }) && self.inv_t <= 0.0 {
            self.hurt(1.0, None, "Un aiguillon mal placé.");
        }
        // messages du premier crépuscule
        let t = env::tod(self.time);
        if t > 0.755 && t < 0.80 && self.dusk_day != env::day(self.time) {
            self.dusk_day = env::day(self.time);
            self.sound(Sfx::Tide, None, 0.8);
            self.say(if self.dusk_day == 1 { "La marée d'encre monte. Gagnez les hauteurs ou gardez une lumière." } else { "La marée d'encre monte." });
        }
    }
    pub fn splash(&mut self, b: IVec3, n: usize) {
        for _ in 0..n.min(40) {
            let r = Vec3::new(self.rng.f(), self.rng.f(), self.rng.f());
            let v = Vec3::new((r.x - 0.5) * 3.5, 2.0 + r.y * 3.0, (r.z - 0.5) * 3.5);
            self.spark(self.pl.pos + DVec3::new((r.x - 0.5) as f64, 0.6, (r.z - 0.5) as f64), v, [0.7, 0.9, 1.0], 0.05, 0.6, 12.0, false);
        }
        let _ = b;
    }

    /// Clic droit sur un bloc actif. Renvoie vrai si l'action est consommée.
    pub fn activate(&mut self, p: IVec3, s: State) -> bool {
        let c = p.as_dvec3() + DVec3::splat(0.5);
        match id(s) {
            LANTERNE => {
                self.put(p, s ^ 0x100);
                self.sound(Sfx::Lamp, Some(c), 0.7);
            }
            EQUERRE => {
                let m = ((meta(s) >> 4 & 3) + 1) % 3;
                self.put(p, state(EQUERRE, m << 4));
                self.say(["Équerre : reflet d'est en ouest.", "Équerre : reflet du nord au sud.", "Équerre : reflet en croix, quatre à la fois."][m as usize]);
                self.sound(Sfx::Lamp, Some(c), 0.6);
            }
            CARILLON => self.accorder(p, 1),
            MIROIR => {
                self.put(p, state(MIROIR, ((meta(s) >> 4 & 7) + 1) % 6 << 4));
                self.sound(Sfx::Lamp, Some(c), 0.6);
            }
            COEUR => return self.activate_heart(p),
            PORTE => {
                let o = if meta(s) & 1 == 1 { -1 } else { 1 };
                self.put(p, s ^ 0x200);
                let q = p + IVec3::Y * o;
                let t = self.world.get(q.x, q.y, q.z);
                if id(t) == PORTE {
                    self.put(q, state(PORTE, meta(t) & !2 | meta(s ^ 0x200) & 2));
                }
                self.sound(Sfx::Door, Some(c), 0.7);
            }
            ETABLI => self.open = Some(Open::Bench),
            FOURNEAU => {
                self.furnaces.entry(key(p)).or_default();
                self.open = Some(Open::Furnace(p));
            }
            COFFRE => {
                self.fill_chest(p, s);
                self.sound(Sfx::Door, Some(c), 0.4);
                self.open = Some(Open::Chest(p));
            }
            COUCHE => self.sleep(p),
            FOYER => self.kindle(p, s),
            BUISSON if meta(s) & 1 == 1 => {
                self.put(p, BUISSON as u16);
                let n = 2 + self.rng.int(0, 1) as u16;
                self.spill(c, Stack::new(items::BAIES, n));
                self.sound(Sfx::Break(Snd::Leaf), Some(c), 0.5);
            }
            _ => return false,
        }
        true
    }
    fn sleep(&mut self, p: IVec3) {
        let at = p.as_dvec3() + DVec3::new(0.5, 0.6, 0.5);
        self.meta.spawn = at.into();
        let t = env::tod(self.time);
        if t > 0.24 && t < 0.74 {
            self.say("Point de retour fixé. On ne dort qu'à la nuit tombée.");
            return;
        }
        if self.in_ink(at) && self.safe_light(at) < 5.0 {
            self.say("L'encre rôde ici. Il faut une lumière près de la couche.");
            return;
        }
        if self.threat_near(at) {
            self.say("Quelque chose rôde tout près.");
            return;
        }
        self.sleeping = Some(0.0);
        self.sound(Sfx::Sleep, None, 0.8);
    }
    pub fn sleep_step(&mut self, dt: f32) {
        let Some(was) = self.sleeping else { return };
        let t = was + dt;
        self.sleeping = Some(t);
        if was < 1.6 && t >= 1.6 {
            let d = (self.time / env::DAY).floor();
            let now = env::tod(self.time);
            self.time = (if now > 0.5 { d + 1.0 } else { d } + 0.262) * env::DAY;
            self.hp = (self.hp + 8.0).min(20.0);
            self.food = (self.food - 2.0).max(1.0);
            self.night_over();
            self.save();
        }
        if t >= 3.0 {
            self.sleeping = None;
            let d = env::day(self.time);
            self.say(format!("Jour {d}. L'encre s'est retirée."));
        }
    }
    /// Emploi d'un objet tenu qui n'est pas un bloc.
    pub fn use_item(&mut self, target: Option<(IVec3, State)>, edge: bool, dt: f32) -> bool {
        let it = self.held();
        if it.id == items::TRUELLE {
            if edge { self.truelle_use(); }
            return true;
        }
        if it.id == items::CELESTE {
            if edge { self.celeste_use(); }
            return true;
        }
        if it.id == items::LANCE {
            self.shoot();
            return true;
        }
        if let Some((p, s)) = target {
            let up = self.world.get(p.x, p.y + 1, p.z);
            if edge && matches!(items::tool(it.id), Some((Tool::Shovel, _))) && matches!(id(s), HERBE | TERRE) && !blocks::def(up).solid {
                self.put(p, LABOUR as u16);
                if up != 0 {
                    self.put(p + IVec3::Y, 0);
                }
                self.sound(Sfx::Dig(Snd::Dirt), None, 0.6);
                self.wear(1);
                return true;
            }
            if edge && it.id == items::GRAINES && id(s) == LABOUR && up == 0 {
                self.put(p + IVec3::Y, BLE as u16);
                self.sound(Sfx::Place(Snd::Leaf), None, 0.5);
                self.spend();
                return true;
            }
        }
        if let Some((f, h)) = items::food(it.id) {
            if self.food < 20.0 || (h > 0.0 && self.hp < 20.0) {
                self.eating += dt;
                if (self.eating * 5.0) as i32 != ((self.eating - dt) * 5.0) as i32 {
                    self.sound(Sfx::Eat, None, 0.5);
                }
                if self.eating > 1.1 {
                    self.eating = 0.0;
                    self.food = (self.food + f).min(20.0);
                    self.hp = (self.hp + h).min(20.0);
                    self.spend();
                }
                return true;
            }
        }
        false
    }
    pub fn spend(&mut self) {
        if !self.meta.creative {
            self.inv[self.sel].take(1);
        }
    }
    pub fn wear(&mut self, n: u16) {
        if self.meta.creative {
            return;
        }
        let s = &mut self.inv[self.sel];
        let m = items::durability(s.id);
        if m > 0 {
            s.d += n;
            if s.d >= m {
                *s = Stack::default();
                self.sound(Sfx::Break(Snd::Wood), None, 0.8);
            }
        }
    }
    pub fn mine_speed(&self, s: State) -> (f32, bool, u8) {
        let d = blocks::def(s);
        let (kind, tier) = items::tool(self.held().id).unwrap_or((Tool::None, 0));
        let right = d.tool == Tool::None || kind == d.tool;
        let k = if right && tier > 0 && d.tool != Tool::None { [1.0, 2.2, 3.6, 5.2, 7.5, 11.0][tier as usize] } else { 1.0 };
        let able = d.tier == 0 || (right && tier >= d.tier);
        (if able { k / 1.35 } else { k / 4.5 }, right, tier)
    }

    /// Vie lente du monde : herbe, cultures, baies, feuilles orphelines.
    /// Une pousse devient arbre si le ciel l'éclaire et que rien ne la coiffe.
    pub fn grow(&mut self, p: IVec3, k: u8) -> bool {
        if self.world.sky_light(p.x, p.y, p.z) < 11 || !matches!(id(self.world.get(p.x, p.y - 1, p.z)), HERBE | TERRE) { return false; }
        if (1..6).any(|y| def(self.world.get(p.x, p.y + y, p.z)).solid) { return false; }
        let (ox, oz) = (p.x - 16, p.z - 16);
        let mut b = vec![0u16; crate::gen::VOL];
        let mut r = crate::noise::Rng::new(crate::noise::hash3(self.meta.seed, p.x, p.y, p.z) as u64 + 1);
        {
            let mut t = crate::gen::Painter { b: &mut b, ox, oz };
            let f = [crate::gen::tree_aubier, crate::gen::tree_cuivre, crate::gen::tree_pin, crate::gen::tree_saule][k as usize & 3];
            f(&mut t, &mut r, p.x, p.y, p.z);
        }
        self.put(p, 0);
        for (i, s) in b.iter().enumerate().filter(|(_, s)| **s != 0) {
            let i = i as i32;
            let q = IVec3::new(ox + i % 32, i / 1024, oz + i / 32 % 32);
            let w = self.world.get(q.x, q.y, q.z);
            if w == 0 || replaceable(w) && id(w) != EAU { self.world.set(q.x, q.y, q.z, *s); }
        }
        self.sound(Sfx::Break(Snd::Leaf), Some(p.as_dvec3()), 0.8);
        true
    }
    pub fn random_ticks(&mut self) {
        let c = self.pl.pos.floor().as_ivec3();
        for _ in 0..90 {
            let p = c + IVec3::new(self.rng.int(-48, 48), self.rng.int(-14, 14), self.rng.int(-48, 48));
            let s = self.world.get(p.x, p.y, p.z);
            match id(s) {
                TERRE => {
                    let up = self.world.get(p.x, p.y + 1, p.z);
                    if !opaque(flat(), up) && id(up) != EAU && self.world.sky_light(p.x, p.y + 1, p.z) > 8 {
                        let q = p + IVec3::new(self.rng.int(-1, 1), self.rng.int(-1, 1), self.rng.int(-1, 1));
                        if id(self.world.get(q.x, q.y, q.z)) == HERBE {
                            self.world.set(p.x, p.y, p.z, HERBE as u16);
                        }
                    }
                }
                HERBE => {
                    if opaque(flat(), self.world.get(p.x, p.y + 1, p.z)) {
                        self.world.set(p.x, p.y, p.z, TERRE as u16);
                    }
                }
                BUISSON if meta(s) & 1 == 0 && self.rng.f() < 0.25 => self.world.set(p.x, p.y, p.z, BUISSON as u16 | 0x100),
                _ => {}
            }
        }
        // jeunes pousses : une à deux minutes de lumière suffisent, la pluie hâte
        if self.rng.f() < 0.14 + 0.2 * self.sky.rain {
            for _ in 0..260 {
                let p = c + IVec3::new(self.rng.int(-24, 24), self.rng.int(-8, 8), self.rng.int(-24, 24));
                let i = id(self.world.get(p.x, p.y, p.z));
                if (POUSSE_AUBIER..=POUSSE_SAULE).contains(&i) && self.rng.f() < 0.5 { self.grow(p, i - POUSSE_AUBIER); }
            }
        }
        // cultures suivies une à une : leur pousse ne dépend pas de la chance
        if self.rng.f() < 0.2 {
            for _ in 0..500 {
                let p = c + IVec3::new(self.rng.int(-24, 24), self.rng.int(-6, 6), self.rng.int(-24, 24));
                let s = self.world.get(p.x, p.y, p.z);
                if id(s) == BLE && meta(s) < 3 && self.rng.f() < 0.35 + 0.35 * self.sky.rain {
                    self.world.set(p.x, p.y, p.z, s + 0x100);
                }
            }
        }
        let n = self.decay.len().min(6);
        for _ in 0..n {
            let i = self.rng.int(0, self.decay.len() as i32 - 1) as usize;
            let p = self.decay.swap_remove(i);
            let s = self.world.get(p.x, p.y, p.z);
            if (FEUILLES_AUBIER..=FEUILLES_SAULE).contains(&id(s)) {
                self.chips(p, s, 4, None);
                self.drop_block(p, s, 0, true);
                self.put(p, 0);
            }
        }
    }
    /// Après l'abattage d'un tronc, les feuilles sans attache tombent.
    pub fn orphan_leaves(&mut self, c: IVec3) {
        const R: i32 = 7;
        let leaf = |s: State| (FEUILLES_AUBIER..=FEUILLES_SAULE).contains(&id(s));
        let trunk = |s: State| (TRONC_AUBIER..=TRONC_SAULE).contains(&id(s));
        let idx = |d: IVec3| ((d.y + R) * 15 * 15 + (d.z + R) * 15 + d.x + R) as usize;
        let mut dist = vec![255u8; 15 * 15 * 15];
        let mut q = std::collections::VecDeque::new();
        for y in -R..=R {
            for z in -R..=R {
                for x in -R..=R {
                    let d = IVec3::new(x, y, z);
                    let p = c + d;
                    if trunk(self.world.get(p.x, p.y, p.z)) {
                        dist[idx(d)] = 0;
                        q.push_back(d);
                    }
                }
            }
        }
        while let Some(d) = q.pop_front() {
            let v = dist[idx(d)];
            if v >= 7 {
                continue;
            }
            for n in DIRS {
                let e = d + n;
                if e.abs().max_element() > R || dist[idx(e)] <= v + 1 {
                    continue;
                }
                let p = c + e;
                if leaf(self.world.get(p.x, p.y, p.z)) {
                    dist[idx(e)] = v + 1;
                    q.push_back(e);
                }
            }
        }
        for y in -R..=R {
            for z in -R..=R {
                for x in -R..=R {
                    let d = IVec3::new(x, y, z);
                    let p = c + d;
                    // au bord de la zone, l'attache peut être hors de vue : on s'abstient
                    if d.abs().max_element() < R && dist[idx(d)] == 255 && leaf(self.world.get(p.x, p.y, p.z)) && !self.decay.contains(&p) {
                        self.decay.push(p);
                    }
                }
            }
        }
    }
}
pub fn key(p: IVec3) -> (i32, i32, i32) {
    (p.x, p.y, p.z)
}
