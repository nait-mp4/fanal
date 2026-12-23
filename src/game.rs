//! Une partie en cours : règles, interactions, construction de l'image.
use crate::blocks::{self, *};
use crate::env;
use crate::gen::{seed_from, CS, H};
use crate::input::Input;
use crate::items::{self, Stack};
use crate::models;
use crate::noise::Rng;
use crate::player::*;
use crate::render::{Camera, EInst, Frame, Renderer, EV};
use crate::save::{root, Store};
use crate::survie::*;
use crate::world::World;
use glam::{DVec3, IVec3, Mat4, Vec3, Vec4};
use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use winit::keyboard::KeyCode as K;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Meta {
    pub name: String,
    pub seed: u32,
    pub creative: bool,
    pub time: f64,
    pub pos: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub inv: Vec<Stack>,
    pub sel: usize,
    pub spawn: [f64; 3],
    pub fresh: bool,
    pub version: String,
    pub played: f64,
    pub hp: f32,
    pub food: f32,
    pub equipped: [Stack; 2],
    pub drops: Vec<Drop>,
    pub chests: Vec<((i32, i32, i32), Vec<Stack>)>,
    pub furnaces: Vec<((i32, i32, i32), Furnace)>,
    pub dusk_day: u32,
    pub deaths: u32,
    pub lit: bool,
    pub mobs: Vec<Beast>,
    pub phares: Vec<[i32; 3]>,
    pub seen: Vec<[i32; 3]>,
    pub tips: u8,
    pub nefs: Vec<crate::nef::NefS>,
    pub goals: u32,
    pub flags: u32,
    pub lieux: Vec<([i32; 3], u8)>,
    pub vu: rustc_hash::FxHashSet<(i16, i16)>,
    /// lumières que le Léviathan garde encore
    pub levi: [f32; 5],
    pub aubes: Vec<[i32; 3]>,
    /// hameaux rallumés, et échanges du jour (hameau, métier, offre, jour, nombre)
    #[serde(default)]
    pub habites: Vec<[i32; 3]>,
    /// lanternes célestes en vol
    #[serde(default)]
    pub celestes: Vec<crate::celeste::Celeste>,
    /// réparation des hameaux : lieu, pierres remises, heure de la dernière
    #[serde(default)]
    pub chantiers: Vec<([i32; 3], u32, f64)>,
    #[serde(default)]
    pub troc: Vec<([i32; 3], u8, u8, u32, u8)>,
    /// barques à flot (position, cap)
    #[serde(default)]
    pub barques: Vec<([f64; 3], f32)>,
    /// lentilles et veilleuses posées
    #[serde(default)]
    pub optiques: Vec<[i32; 3]>,
    pub equerres: Vec<[i32; 3]>,
    pub braises: Vec<([i32; 3], f32)>,
}
/// Bête paisible conservée avec le monde.
#[derive(Serialize, Deserialize, Clone)]
pub struct Beast {
    pub k: u8,
    pub var: u8,
    pub p: [f64; 3],
    pub hp: f32,
    pub tame: bool,
    pub seed: f32,
}
impl Default for Meta {
    fn default() -> Self {
        Meta {
            name: "Monde".into(), seed: 1, creative: false, time: env::DAY * 0.285, pos: [0.0, 120.0, 0.0], yaw: 0.0, pitch: 0.0, inv: vec![], sel: 0,
            spawn: [0.0; 3], fresh: true, version: env!("CARGO_PKG_VERSION").into(), played: 0.0, hp: 20.0, food: 20.0, equipped: Default::default(), drops: vec![],
            chests: vec![], furnaces: vec![], dusk_day: 0, deaths: 0, lit: true, mobs: vec![], phares: vec![], seen: vec![], tips: 0, nefs: vec![], goals: 0, flags: 0, lieux: vec![], vu: Default::default(), levi: [0.0; 5], aubes: vec![], optiques: vec![], equerres: vec![], barques: vec![], habites: vec![], chantiers: vec![], celestes: vec![], troc: vec![], braises: vec![],
        }
    }
}
pub struct Particle {
    pos: DVec3,
    vel: Vec3,
    life: f32,
    max: f32,
    size: f32,
    tex: u32,
    uv: [f32; 2],
    col: [f32; 3],
    grav: f32,
}
pub struct Game {
    pub meta: Meta,
    pub dir: Option<PathBuf>,
    pub world: World,
    pub pl: Player,
    pub time: f64,
    pub clock: f32,
    pub inv: Vec<Stack>,
    pub sel: usize,
    pub shape: u8,
    pub rng: Rng,
    acc: f32,
    pub alpha: f32,
    pub parts: Vec<Particle>,
    pub breaking: Option<(IVec3, f32)>,
    pub truelle: crate::truelle::Truelle,
    pub optique: crate::optique::Optique,
    pub chant: crate::chant::Chant,
    /// dernière note réglée, reprise à la pose suivante
    pub note: u8,
    pub gestes: Vec<crate::retour::Geste>,
    /// œil du mode photo : position, cap, site
    pub oeil: Option<(DVec3, f32, f32)>,
    pub barques: Vec<crate::barque::Barque>,
    pub bord: Option<usize>,
    pub bulle_t: f32,
    pub ham_t: f32,
    /// plan du chantier en cours
    pub plan: ([i32; 3], Vec<(IVec3, State, State)>),
    /// dernier hameau observé et ses lampadaires allumés
    pub ham_n: ([i32; 3], u8),
    pub mot: u32,
    cool: f32,
    pub swing: f32,
    pub equip: f32,
    last_item: u16,
    pub aim: Option<Hit>,
    pub lamps: FxHashMap<(i32, i32, usize), Vec<[i32; 3]>>,
    pub near_lamps: Vec<Vec4>,
    lamp_t: f32,
    pub expo: f32,
    /// ouverture sur le ciel, adoucie : règle la brume des grottes
    pub open_s: f32,
    pub burn_t: f32,
    pub autosave: f32,
    pub toast: Vec<(String, f32)>,
    pub fov_kick: f32,
    /// la vue suit le pas et les chocs
    pub balance: bool,
    pub ready: bool,
    pub freeze_time: bool,
    pub shape_t: f32,
    pub sfx: Vec<(Sfx, Option<DVec3>, f32)>,
    pub flow: FxHashSet<IVec3>,
    pub drops: Vec<Drop>,
    pub picked: Vec<(Stack, f32)>,
    pub chests: FxHashMap<(i32, i32, i32), Vec<Stack>>,
    pub furnaces: FxHashMap<(i32, i32, i32), Furnace>,
    pub hp: f32,
    pub food: f32,
    pub food_use: f32,
    pub regen: f32,
    pub air: f32,
    pub ink_t: f32,
    pub inv_t: f32,
    pub flash: f32,
    pub kick: f32,
    pub equipped: [Stack; 2],
    pub lit: bool,
    pub open: Option<Open>,
    pub sleeping: Option<f32>,
    pub eating: f32,
    pub decay: Vec<IVec3>,
    pub death: &'static str,
    pub deaths: u32,
    pub dusk_day: u32,
    tick_t: f32,
    dig_t: f32,
    flow_t: f32,
    pub mobs: Vec<crate::mobs::Mob>,
    pub shots: Vec<crate::mobs::Shot>,
    pub mob_acc: f32,
    pub spawn_t: f32,
    pub no_spawn: bool,
    pub seeded: bool,
    pub hit_t: f32,
    pub quake: f32,
    /// Phares des environs : base, allumé.
    pub near_ph: Vec<([i32; 3], bool)>,
    ph_t: f32,
    pub hop: f32,
    pub nefs: Vec<crate::nef::Nef>,
    pub helm: Option<usize>,
    pub outside: bool,
    pub levi: Option<crate::leviathan::Levi>,
    pub levi_day: u32,
    pub levi_wait: f32,
    pub omen: u32,
    /// la nuit s'achève en accéléré
    pub aube: bool,
    pub darts: Vec<crate::mobs::Shot>,
    pub shoot_t: f32,
    /// coup porté, pour le réticule
    pub mark: f32,
    /// étape tout juste franchie, et durée d'affichage restante
    pub fait: Option<(usize, f32)>,
    pub sky: crate::meteo::Meteo,
}

pub fn slug(n: &str) -> String {
    let s: String = n.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    if s.is_empty() { "monde".into() } else { s }
}
pub fn list_worlds() -> Vec<(PathBuf, Meta)> {
    let mut v: Vec<(PathBuf, Meta, std::time::SystemTime)> = std::fs::read_dir(root()).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        let f = p.join("monde.json");
        let m: Meta = serde_json::from_slice(&std::fs::read(&f).ok()?).ok()?;
        let t = f.metadata().and_then(|m| m.modified()).ok()?;
        Some((p, m, t))
    }).collect();
    v.sort_by(|a, b| b.2.cmp(&a.2));
    v.into_iter().map(|(p, m, _)| (p, m)).collect()
}

impl Game {
    pub fn create(name: &str, seed: &str, creative: bool, radius: i32) -> Game {
        let seed = match seed.trim() {
            "" => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u32) & 0x7FFF_FFFF,
            s => s.parse::<u32>().map_or_else(|_| seed_from(s), |v| v & 0x7FFF_FFFF),
        };
        let mut dir = root().join(slug(name));
        let mut n = 2;
        while dir.exists() {
            dir = root().join(format!("{}_{n}", slug(name)));
            n += 1;
        }
        let _ = std::fs::create_dir_all(&dir);
        let meta = Meta { name: name.into(), seed, creative, ..Default::default() };
        let mut g = Game::open(Some(dir), meta, radius);
        g.save();
        g
    }
    pub fn open(dir: Option<PathBuf>, mut meta: Meta, radius: i32) -> Game {
        let world = World::new(meta.seed, Store::new(dir.clone()), radius);
        if meta.fresh {
            let (x, z) = world.gen.spawn();
            let h = world.gen.surf(x, z).h;
            meta.pos = [x as f64 + 0.5, h.round() as f64 + 1.02, z as f64 + 0.5];
            meta.spawn = meta.pos;
            meta.fresh = false;
        }
        meta.inv.resize(36, Stack::default());
        if meta.creative && meta.inv.iter().all(|s| s.empty()) {
            for (i, b) in [PL_AUBIER, BRIQUE_ROCHE, CHAUME, TUILE_CUIVRE, VERRE, LANTERNE, TORCHE, HERBE, FEUILLES_CUIVRE].into_iter().enumerate() {
                meta.inv[i] = Stack::new(b as u16, 64);
            }
        }
        let mut pl = Player::new(DVec3::from(meta.pos));
        pl.yaw = meta.yaw;
        pl.pitch = meta.pitch;
        pl.can_fly = meta.creative;
        Game {
            time: meta.time, inv: meta.inv.clone(), sel: meta.sel.min(8), rng: Rng::new(meta.seed as u64 ^ 0x5EED), dir, world, pl, clock: 0.0, shape: 0, acc: 0.0, alpha: 0.0,
            parts: vec![], breaking: None, truelle: Default::default(), optique: Default::default(), chant: Default::default(), note: 7, gestes: vec![], barques: meta.barques.iter().map(|b| crate::barque::Barque::new(DVec3::from(b.0), b.1)).collect(), oeil: None, bord: None, bulle_t: 0.0, ham_t: 0.0, plan: Default::default(), ham_n: ([0; 3], 9), mot: 0, cool: 0.0, swing: 0.0, equip: 0.0, last_item: 0, aim: None, lamps: Default::default(), near_lamps: vec![], lamp_t: 0.0,
            expo: 1.0, open_s: 1.0, burn_t: 0.0, autosave: 0.0, toast: vec![], fov_kick: 0.0, balance: true, ready: false, freeze_time: false, shape_t: 0.0,
            sfx: vec![], flow: Default::default(), drops: meta.drops.clone(), picked: vec![], chests: meta.chests.iter().cloned().collect(), furnaces: meta.furnaces.iter().cloned().collect(),
            hp: if meta.hp <= 0.0 { 20.0 } else { meta.hp }, food: meta.food, food_use: 0.0, regen: 0.0, air: 12.0, ink_t: 0.0, inv_t: 0.0, flash: 0.0, kick: 0.0, equipped: meta.equipped, lit: meta.lit,
            open: None, sleeping: None, eating: 0.0, decay: vec![], death: "", deaths: meta.deaths, dusk_day: meta.dusk_day, tick_t: 0.0, dig_t: 0.0, flow_t: 0.0,
            mobs: meta.mobs.iter().map(|s| { let mut m = crate::mobs::Mob::new(s.k, DVec3::from(s.p), s.seed); m.var = s.var; m.hp = s.hp; m.tame = s.tame; m }).collect(),
            shots: vec![], mob_acc: 0.0, spawn_t: 0.0, no_spawn: false, seeded: !meta.mobs.is_empty(), hit_t: 9.0, quake: 0.0, near_ph: vec![], ph_t: 0.0, hop: 0.0, nefs: meta.nefs.iter().map(crate::nef::Nef::load).collect(), helm: None, outside: false, fait: None, levi: None, levi_day: 0, levi_wait: 0.0, omen: 0, aube: false, darts: vec![], shoot_t: 0.0, mark: 0.0, sky: Default::default(), meta,
        }
    }
    pub fn save(&mut self) {
        self.world.save_all();
        self.meta.time = self.time;
        self.meta.pos = self.pl.pos.into();
        self.meta.yaw = self.pl.yaw;
        self.meta.pitch = self.pl.pitch;
        self.meta.inv = self.inv.clone();
        self.meta.sel = self.sel;
        self.meta.hp = self.hp;
        self.meta.food = self.food;
        self.meta.equipped = self.equipped;
        self.meta.lit = self.lit;
        self.meta.drops = self.drops.clone();
        self.meta.chests = self.chests.iter().map(|(k, v)| (*k, v.clone())).collect();
        self.meta.furnaces = self.furnaces.iter().map(|(k, v)| (*k, v.clone())).collect();
        self.meta.dusk_day = self.dusk_day;
        self.meta.deaths = self.deaths;
        self.meta.barques = self.barques.iter().map(|b| (b.p.into(), b.yaw)).collect();
        self.meta.nefs = self.nefs.iter().map(|n| n.store()).collect();
        self.meta.mobs = self.mobs.iter().filter(|m| (m.k <= crate::mobs::ECHASSIER || m.k == crate::gobe::GOBE && m.tame) && m.dead == 0.0).map(|m| Beast { k: m.k, var: m.var, p: m.p.into(), hp: m.hp, tame: m.tame, seed: m.seed }).collect();
        if self.hp <= 0.0 {
            // mort au moment de quitter : on reprendra au point de retour
            self.meta.pos = self.meta.spawn;
        }
        self.meta.version = env!("CARGO_PKG_VERSION").into();
        if let Some(d) = &self.dir {
            let tmp = d.join("monde.tmp");
            if let Ok(j) = serde_json::to_vec_pretty(&self.meta) {
                if std::fs::write(&tmp, j).is_ok() {
                    let _ = std::fs::rename(&tmp, d.join("monde.json"));
                }
            }
        }
        self.autosave = 0.0;
    }
    pub fn held(&self) -> Stack {
        self.inv[self.sel]
    }
    pub fn glow(&self) -> Glow {
        let r = if !self.lit { 0.0 } else { match self.equipped[1].id { items::FANAL => 10.0, items::GRAND_FANAL => 16.0, _ => 0.0 } };
        // en barque, la lampe de proue remplace le fanal
        if let (true, Some(b)) = (r <= 0.0, self.bord.and_then(|i| self.barques.get(i))) { return Glow { pos: b.proue(), r: 11.0 }; }
        // à défaut, le gobe-lueur apprivoisé qui se tient tout près
        if let (true, Some(g)) = (r <= 0.0, self.gobe_proche()) { return g; }
        Glow { pos: self.pl.pos + DVec3::Y * 1.1, r }
    }
    pub fn say(&mut self, t: impl Into<String>) {
        self.toast.push((t.into(), 3.5));
        if self.toast.len() > 5 {
            self.toast.remove(0);
        }
    }

    /// Avance la partie. `inp` = None quand un menu est ouvert.
    pub fn update(&mut self, inp: Option<&Input>, dt: f32, sens: f32) {
        self.clock += dt;
        self.world.stream(self.pl.pos.x as f32, self.pl.pos.z as f32);
        self.world.flush_edits();
        let here = self.world.loaded(self.pl.pos.x.floor() as i32, self.pl.pos.z.floor() as i32);
        if !self.ready {
            self.ready = here && self.world.ready_radius >= 2.5;
            if !self.ready {
                return;
            }
        }
        if !self.freeze_time {
            self.time += dt as f64;
        }
        self.meta.played += dt as f64;
        self.autosave += dt;
        if self.autosave > 60.0 {
            self.save();
        }
        let empty = Input::default();
        let playing = inp.is_some() && self.hp > 0.0 && self.sleeping.is_none();
        let inp = if playing { inp.unwrap() } else { &empty };
        self.pl.yaw = (self.pl.yaw - inp.look.0 * sens).rem_euclid(std::f32::consts::TAU);
        self.pl.pitch = (self.pl.pitch - inp.look.1 * sens).clamp(-1.553, 1.553);
        for (i, k) in [K::Digit1, K::Digit2, K::Digit3, K::Digit4, K::Digit5, K::Digit6, K::Digit7, K::Digit8, K::Digit9].into_iter().enumerate() {
            if inp.hit(k) {
                self.sel = i;
            }
        }
        if inp.wheel != 0.0 {
            self.sel = (self.sel as i32 - inp.wheel.signum() as i32).rem_euclid(9) as usize;
        }
        if self.bord.is_some() && (inp.hit(K::ShiftLeft) || self.hp <= 0.0) { self.descendre(); }
        self.helm_keys(inp);
        if inp.hit(K::KeyU) { self.annuler(); }
        let tube = self.aim.as_ref().filter(|h| id(h.s) == CARILLON).map(|h| h.pos);
        if let (Some(p), true) = (tube, inp.hit(K::KeyR)) {
            self.accorder(p, -1);
        } else if inp.hit(K::KeyR) && self.helm.is_none() && self.held().id < 256 && blocks::def(self.held().id).sculpt {
            let d = if inp.down(K::ShiftLeft) { 7 } else { 1 };
            self.shape = (self.shape + d) % 8;
            self.shape_t = 1.6;
        }
        if inp.hit(K::KeyL) {
            if self.equipped[1].empty() {
                self.say("Aucun fanal équipé.");
            } else {
                self.lit = !self.lit;
                self.sound(Sfx::Lamp, None, 0.7);
            }
        }
        if inp.hit(K::KeyG) {
            let s = self.inv[self.sel].take(if inp.down(K::ControlLeft) { 64 } else { 1 });
            self.throw(s);
        }
        self.shape_t -= dt;
        if inp.hit(K::KeyF) && self.pl.can_fly {
            self.pl.fly = !self.pl.fly;
        }
        // --- physique à pas fixe
        let ax = |a: K, b: K| inp.down(a) as i32 as f32 - inp.down(b) as i32 as f32;
        let mut w = Wish {
            fwd: ax(K::KeyW, K::KeyS), side: ax(K::KeyD, K::KeyA), jump: inp.down(K::Space), jump_edge: inp.hit(K::Space),
            sneak: inp.down(K::ShiftLeft), sprint: inp.down(K::ControlLeft) && (self.food > 4.0 || self.meta.creative),
        };
        self.acc += dt.min(0.1);
        let g = self.glow();
        while self.acc >= DT {
            self.acc -= DT;
            if here {
                let p0 = self.pl.pos;
                self.nefs_step(&w, DT);
                let own = if self.helm.is_some() { Wish::default() } else { w };
                let near = if self.nefs.is_empty() { vec![] } else { let b = self.pl.aabb(); self.nef_boxes(&Aabb { a: b.a - DVec3::splat(1.0), b: b.b + DVec3::splat(1.0) }) };
                self.barques_step(&w, DT);
                self.pl.porte = self.portance();
                if self.pl.porte.is_some() { self.flag(crate::carnet::PORTE_AZUR); }
                if self.bord.is_none() { self.pl.step(&self.world, &own, &g, &near, DVec3::ZERO); }
                self.pl.prev = p0;
            }
            w.jump_edge = false;
        }
        self.alpha = self.acc / DT;
        self.survive(dt);
        self.sleep_step(dt);
        self.drops_step(dt);
        self.furnaces_step(dt);
        self.mobs_step(dt);
        self.levi_step(dt);
        self.darts_step(dt);
        self.nef_fx(dt);
        self.meteo_step(dt);
        self.ph_t -= dt;
        if self.ph_t < 0.0 {
            self.ph_t = 0.7;
            self.phares_step();
            self.carnet_step();
        }
        if let (Some(f), None) = (&mut self.fait, self.open) {
            f.1 -= dt;
            if f.1 <= 0.0 { self.fait = None; }
        }
        self.hop = (self.hop - dt * 0.8).max(0.0);
        self.hit_t += dt;
        self.quake = (self.quake - dt * 1.6).max(0.0);
        self.flow_t += dt;
        if self.flow_t > 0.2 {
            self.flow_t = 0.0;
            self.flow_step();
        }
        self.tick_t += dt;
        if self.tick_t > 0.1 {
            self.tick_t = 0.0;
            self.random_ticks();
        }
        if self.pl.pos.y < -20.0 {
            self.pl.pos = DVec3::from(self.meta.spawn);
            self.pl.vel = Vec3::ZERO;
        }
        // --- visée et actions
        let reach = if self.meta.creative { 6.5 } else { 4.8 };
        self.aim = raycast(self.pl.eye(self.alpha as f64), self.pl.dir(), reach, false, &|x, y, z| self.world.get(x, y, z), &|s, x, y, z| {
            blocks::def(s).kind != Kind::Phase || phase_solid(&self.world, s, x, y, z, &g)
        });
        self.cool -= dt;
        self.swing = (self.swing - dt * 3.6).max(0.0);
        let it = self.held().id;
        if it != self.last_item {
            self.last_item = it;
            self.equip = 0.0;
        }
        self.equip = (self.equip + dt * 5.0).min(1.0);
        if playing {
            self.act(inp, dt);
        }
        self.truelle_step(dt);
        self.optique_step(dt);
        self.chant_step(dt);
        self.hameaux_step(dt);
        self.feuilles(dt);
        self.particles(dt);
        self.fov_kick += ((self.pl.sprint as u8 as f32) - self.fov_kick) * (dt * 8.0).min(1.0);
        for t in &mut self.toast {
            t.1 -= dt;
        }
        self.toast.retain(|t| t.1 > 0.0);
        self.lamp_t -= dt;
        if self.lamp_t < 0.0 {
            self.lamp_t = 0.2;
            let p = self.pl.pos;
            let mut v: Vec<(f64, [i32; 3])> = self.lamps.iter().filter(|(k, _)| ((k.0 * CS + 16) as f64 - p.x).abs() < 100.0 && ((k.1 * CS + 16) as f64 - p.z).abs() < 100.0)
                .flat_map(|(_, v)| v.iter().map(|l| ((DVec3::new(l[0] as f64, l[1] as f64, l[2] as f64) - p).length_squared(), *l))).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            self.near_lamps = v.iter().take(16).map(|(_, l)| Vec4::new(l[0] as f32, l[1] as f32, l[2] as f32, 11.0)).collect();
        }
        // adaptation de l'œil
        let want = self.expo_but(self.pl.eye(1.0));
        let e = self.pl.eye(1.0).floor().as_ivec3();
        let sk = self.world.sky_light(e.x, e.y, e.z) as f32 / 15.0;
        self.open_s += ((sk * 3.0).min(1.0) - self.open_s) * (dt * 1.2).min(1.0);
        self.expo += (want - self.expo) * (dt * 1.4).min(1.0);
    }

    /// Exposition vers laquelle tend l'œil placé en `p`.
    pub fn expo_but(&self, p: DVec3) -> f32 {
        let e = p.floor().as_ivec3();
        let sk = self.world.sky_light(e.x, e.y, e.z) as f32 / 15.0;
        let day = (env::sky(self.time).amb.y / 0.62).clamp(0.0, 1.0);
        let lum = (sk * sk * day).max(self.world.block_light(e.x, e.y, e.z) as f32 / 15.0 * 0.45);
        1.15 + 1.6 * (1.0 - lum.sqrt()).powf(1.6)
    }
    fn act(&mut self, inp: &Input, dt: f32) {
        if inp.mmb_p {
            if let Some(h) = &self.aim {
                let i = id(h.s) as u16;
                if !self.meta.creative {
                    // en survie, le clic du milieu va chercher le bloc visé dans le sac
                    if let Some(k) = self.inv.iter().position(|s| s.id == i && !s.empty()) {
                        if k < 9 { self.sel = k; } else { self.inv.swap(self.sel, k); }
                    }
                } else
                if let Some(k) = (0..9).find(|k| self.inv[*k].id == i && !self.inv[*k].empty()) {
                    self.sel = k;
                } else {
                    self.inv[self.sel] = Stack::new(i, 64);
                }
            }
        }
        // nef : le cœur donne la barre, la coque arrête les coups
        if !self.nefs.is_empty() {
            if let Some((i, _, s, t)) = self.nef_aim(5.0) {
                if self.aim.as_ref().map_or(true, |h| t < h.t) {
                    if inp.rmb_p && id(s) == COEUR {
                        self.helm = if self.helm.is_some() { None } else { Some(i) };
                        self.swing = 1.0;
                        self.say(if self.helm.is_some() { "À la barre." } else { "Barre lâchée." });
                    } else if inp.rmb_p || inp.lmb_p {
                        self.say(format!("Amarrez la nef ({}) pour la modifier ou ouvrir ses coffres.", crate::touches::nom(K::KeyC)));
                    }
                    self.breaking = None;
                    return;
                }
            }
        }
        // une lumière du Léviathan à portée de lame
        if inp.lmb_p && self.levi.is_some() {
            if let Some((k, _)) = self.levi_ray(self.pl.eye(1.0), self.pl.dir().as_dvec3(), 4.6) {
                let f = (self.hit_t / 0.42).min(1.0);
                self.hit_t = 0.0;
                self.swing = 1.0;
                self.cool = 0.25;
                self.wound(k, crate::items::attack(self.held().id) * (0.3 + 0.7 * f));
                if crate::items::tool(self.held().id).is_some() { self.wear(1); }
                self.breaking = None;
                return;
            }
        }
        if self.barque_act(inp) {
            self.cool = 0.4;
            self.breaking = None;
            return;
        }
        // bêtes d'abord
        if inp.lmb_p || inp.rmb_p {
            if let Some(i) = self.mob_aim(3.6) {
                if inp.lmb_p {
                    self.strike(i);
                    self.cool = 0.25;
                    self.breaking = None;
                    return;
                } else if self.pet(i) {
                    self.cool = 0.4;
                    return;
                }
            }
        }
        // casser
        let target = self.aim.as_ref().map(|h| (h.pos, h.s, h.at, h.n));
        if inp.lmb && self.cool <= 0.0 {
            if let Some((p, s, at, n)) = target {
                if self.swing <= 0.35 {
                    self.swing = 1.0;
                }
                let hard = blocks::def(s).hard;
                let prog = match self.breaking {
                    Some((q, v)) if q == p => v,
                    _ => 0.0,
                };
                let k = if self.meta.creative { 1.0 } else if hard < 0.0 { 0.0 } else { dt * self.mine_speed(s).0 / hard.max(0.04) };
                if self.rng.f() < dt * 14.0 {
                    self.chips(p, s, 1, Some((at, n)));
                }
                self.dig_t -= dt;
                if self.dig_t < 0.0 && k < 1.0 {
                    self.dig_t = 0.23;
                    self.sound(Sfx::Dig(blocks::def(s).snd), Some(p.as_dvec3() + DVec3::splat(0.5)), 0.45);
                }
                if prog + k >= 1.0 {
                    self.break_block(p, s);
                    self.refleter_casse(p, s);
                    self.breaking = None;
                    self.cool = if self.meta.creative { 0.16 } else { 0.10 };
                } else {
                    self.breaking = Some((p, prog + k));
                }
            } else {
                self.breaking = None;
                if inp.lmb_p {
                    self.sound(Sfx::Swing, None, 0.35);
                    self.swing = 1.0;
                    self.hit_t = self.hit_t.min(0.2);
                }
            }
        } else if !inp.lmb {
            self.breaking = None;
        }
        // poser : répétition au maintien
        if inp.rmb_p && self.pl.sneak <= 0.5 {
            if let Some((p, s, ..)) = target {
                if self.activate(p, s) {
                    self.cool = 0.3;
                    self.swing = 1.0;
                    return;
                }
            }
        }
        if inp.rmb && self.use_item(target.map(|t| (t.0, t.1)), inp.rmb_p, dt) {
            return;
        }
        if !inp.rmb {
            self.eating = 0.0;
        }
        if inp.rmb && (inp.rmb_p || self.cool <= 0.0) {
            if let Some((p, s, at, n)) = target {
                self.cool = 0.2;
                if self.place(p, s, at, n, inp.rmb_p) {
                    self.swing = 1.0;
                }
            }
        }
    }
    pub fn break_block(&mut self, p: IVec3, s: State) {
        self.chips(p, s, 22, None);
        // une algue arrachée laisse l'eau, pas un trou
        self.put(p, if id(s) == ALGUE || id(s) == CORAIL { EAU as u16 } else { 0 });
        self.sound(Sfx::Break(blocks::def(s).snd), Some(p.as_dvec3() + DVec3::splat(0.5)), 0.8);
        if id(s) == FOYER {
            self.meta.phares.retain(|q| crate::ruins::foyer(*q) != [p.x, p.y, p.z]);
        }
        if id(s) == PORTE {
            let o = if meta(s) & 1 == 1 { -1 } else { 1 };
            if id(self.world.get(p.x, p.y + o, p.z)) == PORTE {
                self.put(p + IVec3::Y * o, 0);
                if o < 0 && !self.meta.creative {
                    self.spill(p.as_dvec3() + DVec3::splat(0.5), Stack::new(PORTE as u16, 1));
                }
            }
        }
        // ce qui reposait dessus tombe
        let up = p + IVec3::Y;
        let u = self.world.get(up.x, up.y, up.z);
        let q = self.world.get(p.x, p.y - 1, p.z);
        if matches!(id(q), LIANE | STALACTITE) { self.break_block(p - IVec3::Y, q); }
        if (matches!(blocks::def(u).kind, Kind::Cross | Kind::Crop) && !matches!(id(u), LIANE | STALACTITE)) || (id(u) == TORCHE && meta(u) & 7 == 0) {
            self.break_block(up, u);
        }
        if !self.meta.creative {
            let (_, right, tier) = self.mine_speed(s);
            self.drop_block(p, s, tier, right);
            if blocks::def(s).hard > 0.1 {
                self.wear(1);
            }
        }
        if (TRONC_AUBIER..=TRONC_SAULE).contains(&id(s)) {
            self.orphan_leaves(p);
        }
    }
    /// État à poser selon l'objet tenu, la face visée et le regard.
    pub fn placement(&self, p: IVec3, s: State, at: Vec3, n: IVec3) -> Option<(IVec3, State)> {
        let it = self.held();
        if it.empty() || it.id >= 256 {
            return None;
        }
        let b = it.id as u8;
        let d = blocks::def(b as u16);
        let q = if replaceable(s) { p } else { p + n };
        if !replaceable(self.world.get(q.x, q.y, q.z)) || q.y < 1 || q.y >= H - 1 {
            return None;
        }
        let r = self.pl.facing();
        let low = self.world.get(q.x, q.y - 1, q.z);
        let floor = blocks::def(low).solid;
        let m = match d.kind {
            Kind::Torch => {
                let wall = match (n.x, n.z) { (0, 1) => 0, (-1, 0) => 1, (0, -1) => 2, (1, 0) => 3, _ => 9 };
                if n.y == 0 && wall < 9 && !replaceable(s) { 1 + wall } else if floor { 0 } else { return None }
            }
            Kind::Lamp => if n.y < 0 { 2 } else { 0 },
            Kind::Ladder => {
                let wall = match (n.x, n.z) { (0, 1) => 0, (-1, 0) => 1, (0, -1) => 2, (1, 0) => 3, _ => return None };
                wall << 4
            }
            Kind::Door => {
                if !floor || !replaceable(self.world.get(q.x, q.y + 1, q.z)) {
                    return None;
                }
                r << 4
            }
            Kind::Cross | Kind::Crop => {
                if !blocks::opaque(flat(), low) && id(low) != LABOUR && id(low) != ALGUE {
                    return None;
                }
                (b == BUISSON) as u8
            }
            Kind::Bed | Kind::Chest => r << 4,
            _ if b == FOURNEAU => r << 4,
            // la lentille vise où l'on regarde ; accroupi, elle vise le joueur
            _ if b == LENTILLE => (crate::optique::vers(self.pl.dir()) ^ (self.pl.sneak > 0.5) as u8) << 4,
            // la ligne de l'équerre part devant soi
            _ if b == EQUERRE => { let d = self.pl.dir(); (d.x.abs() > d.z.abs()) as u8 * 16 }
            _ if b == CARILLON => self.note,
            _ if b == MIROIR => crate::optique::pose(self.pl.dir(), self.pl.sneak > 0.5) << 4,
            _ if b == VEILLEUSE => !(0.27..0.73).contains(&env::tod(self.time)) as u8,
            _ if d.sculpt && self.shape > 0 => {
                let upper = n.y < 0 || (n.y == 0 && at.y > 0.5);
                let flip = upper && matches!(self.shape, 1 | 2 | 3 | 6 | 7);
                shape_meta(self.shape, if self.shape == 1 || self.shape == 4 { 0 } else { r }, flip)
            }
            _ => 0,
        };
        let st = state(b, m);
        // ne s'emmure pas soi-même
        if d.solid && d.kind != Kind::Phase {
            let mut bx = vec![];
            boxes(st, true, &mut bx);
            let o = q.as_dvec3();
            let me = self.pl.aabb();
            for b in bx {
                let e = Aabb { a: o + DVec3::new(b[0] as f64, b[1] as f64, b[2] as f64), b: o + DVec3::new(b[3] as f64, b[4] as f64, b[5] as f64) };
                if e.hits(&Aabb { a: me.a + DVec3::splat(1e-4), b: me.b - DVec3::splat(1e-4) }) {
                    return None;
                }
            }
        }
        Some((q, st))
    }
    fn place(&mut self, p: IVec3, s: State, at: Vec3, n: IVec3, edge: bool) -> bool {
        // blocs actionnables : une action par clic, pas de répétition
        if self.pl.sneak <= 0.5 {
            if !edge && matches!(id(s), LANTERNE | PORTE | ETABLI | FOURNEAU | COFFRE | COUCHE | COEUR | FOYER | MIROIR | EQUERRE | CARILLON) {
                return false;
            }
        }
        let Some((q, st)) = self.placement(p, s, at, n) else { return false };
        let avant = self.world.get(q.x, q.y, q.z);
        self.geste_neuf();
        self.geste_note(q, avant, st);
        self.put(q, st);
        if id(st) == PORTE {
            self.put(q + IVec3::Y, st | 0x100);
        }
        self.sound(Sfx::Place(blocks::def(st).snd), Some(q.as_dvec3() + DVec3::splat(0.5)), 0.7);
        self.spend();
        self.refleter_pose(q, st);
        true
    }

    // --- particules
    pub fn chips(&mut self, p: IVec3, s: State, n: usize, face: Option<(Vec3, IVec3)>) {
        let d = blocks::def(s);
        for _ in 0..n {
            let r = Vec3::new(self.rng.f(), self.rng.f(), self.rng.f());
            let mut l = r;
            let mut v = (r - 0.5) * 3.0 + Vec3::Y * 1.4;
            if let Some((at, n)) = face {
                l = at + n.as_vec3() * 0.06 + (r - 0.5) * 0.3;
                v = n.as_vec3() * 1.4 + (r - 0.5) * 1.6 + Vec3::Y * 0.8;
            }
            let pos = p.as_dvec3() + l.as_dvec3();
            let c = self.shade_at(pos);
            let tint = if d.tint { let s = self.world.gen.surf(p.x, p.z); let t = self.world.gen.tint(&s); Vec3::from(t).powf(2.2) } else { Vec3::ONE };
            let life = 0.4 + 0.5 * self.rng.f();
            self.parts.push(Particle {
                pos, vel: v, life, max: life, size: 0.045 + 0.05 * self.rng.f(), tex: d.tex[4] as u32,
                uv: [(self.rng.f() * 7.0).floor() / 8.0, (self.rng.f() * 7.0).floor() / 8.0], col: (c * tint).into(), grav: 13.0,
            });
        }
        if self.parts.len() > 3000 {
            let k = self.parts.len() - 3000;
            self.parts.drain(..k);
        }
    }
    /// Éclairement approché d'un point (particules, icônes en main).
    pub fn shade_at(&self, p: DVec3) -> Vec3 {
        let b = p.floor().as_ivec3();
        let l = self.world.light(b.x, b.y, b.z);
        let f = |k: u16| ((l >> k & 15) as f32 / 15.0).powi(2);
        let sk = env::sky(self.time);
        (sk.amb * 0.9 + sk.light_col * 0.45) * f(12) + Vec3::new(f(8), f(4), f(0)) * 1.4 + Vec3::splat(0.012)
    }
    /// Quelques feuilles se détachent des houppiers voisins.
    fn feuilles(&mut self, dt: f32) {
        let k = dt * (55.0 + 90.0 * self.sky.rain);
        for _ in 0..k as i32 + (self.rng.f() < k.fract()) as i32 {
            let (a, r) = (self.rng.f() * std::f32::consts::TAU, 3.0 + 17.0 * self.rng.f().sqrt());
            let q = (self.pl.pos + DVec3::new((a.cos() * r) as f64, 1.0 + 12.0 * self.rng.f() as f64, (a.sin() * r) as f64)).floor().as_ivec3();
            let s = self.world.get(q.x, q.y, q.z);
            if blocks::def(s).kind != Kind::Leaves || self.world.get(q.x, q.y - 1, q.z) != 0 || self.parts.len() > 900 { continue; }
            // les aiguilles des pins restent discrètes
            if id(s) == FEUILLES_PIN && self.rng.f() < 0.7 { continue; }
            let at = Vec3::new(self.rng.f(), 0.0, self.rng.f());
            self.chips(q, s, 1, Some((at, IVec3::NEG_Y)));
            let v = Vec3::new(0.35 + 0.5 * self.rng.f(), -0.55 - 0.45 * self.rng.f(), 0.5 * self.rng.f() - 0.1);
            let l = 6.0 + 4.0 * self.rng.f();
            if let Some(p) = self.parts.last_mut() { (p.vel, p.grav, p.life, p.max, p.size) = (v, 0.015, l, l, 0.05); }
        }
    }
    fn particles(&mut self, dt: f32) {
        let c = self.clock;
        let mut ps = std::mem::take(&mut self.parts);
        ps.retain_mut(|p| {
            p.life -= dt;
            p.vel.y -= p.grav * dt;
            // une feuille se balance en tombant
            let sway = if p.grav > 0.0 && p.grav < 0.1 && p.vel.y < -0.3 { Vec3::new((c * 2.1 + p.max * 9.0).sin(), 0.0, (c * 1.7 + p.max * 5.0).cos()) * 0.55 } else { Vec3::ZERO };
            let np = p.pos + ((p.vel + sway) * dt).as_dvec3();
            let b = np.floor().as_ivec3();
            if p.grav > 0.0 && opaque(flat(), self.world.get(b.x, b.y, b.z)) {
                p.vel *= if p.grav < 0.1 { Vec3::ZERO } else { Vec3::new(0.3, -0.2, 0.3) };
            } else {
                p.pos = np;
            }
            p.life > 0.0
        });
        self.parts = ps;
    }
    fn part_geo(&self, cam: DVec3, out: &mut Vec<EV>) {
        let d = self.oeil.map_or(self.pl.dir(), |(_, y, p)| Vec3::new(-y.sin() * p.cos(), p.sin(), -y.cos() * p.cos()));
        let r = d.cross(Vec3::Y).normalize_or(Vec3::X);
        let u = r.cross(d);
        for p in &self.parts {
            let c = (p.pos - cam).as_vec3();
            if c.length_squared() < 0.5 && p.size > 0.05 { continue; }
            let s = p.size * (p.life / p.max * 2.0).min(1.0);
            let k = p.col.map(|v| (v.min(1.0) * 255.0) as u8);
            let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| EV {
                p: (c + r * a * s + u * b * s).into(), n: [0, 127, 0, 0],
                uv: [p.uv[0] + (a + 1.0) * 0.0625, p.uv[1] + (1.0 - b) * 0.0625], col: [k[0], k[1], k[2], 0], tex: p.tex,
            });
            out.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
        }
    }
    /// Contour du bloc visé et fissures.
    fn select_geo(&self, cam: DVec3, out: &mut Vec<EV>) {
        let Some(h) = &self.aim else { return };
        let o = (h.pos.as_dvec3() - cam).as_vec3();
        if blocks::def(h.s).kind == Kind::Cross {
            return;
        }
        let mut bx = vec![];
        boxes(h.s, false, &mut bx);
        let e = 0.0011 * h.t.max(1.2);
        for b in &bx {
            let a = o + Vec3::new(b[0], b[1], b[2]) - 0.002;
            let c = o + Vec3::new(b[3], b[4], b[5]) + 0.002;
            for ax in 0..3 {
                for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (u, v) = ((ax + 1) % 3, (ax + 2) % 3);
                    let (mut p, mut q) = (a, c);
                    p[u] = if i == 0 { a[u] } else { c[u] } - e;
                    q[u] = p[u] + 2.0 * e;
                    p[v] = if j == 0 { a[v] } else { c[v] } - e;
                    q[v] = p[v] + 2.0 * e;
                    models::cuboid(p, q, [28, 24, 40, 0], models::LUM, out);
                }
            }
            if let Some((p, k)) = self.breaking.filter(|b| b.0 == h.pos) {
                let _ = p;
                let t = tx::FISSURE as u32 + (k * 8.0).min(7.0) as u32;
                let mut v = vec![];
                models::cuboid(a - 0.003, c + 0.003, [255; 4], t, &mut v);
                for (i, w) in v.iter_mut().enumerate() {
                    let c = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0], [1.0, 0.0], [0.0, 0.0]][i % 6];
                    w.uv = c;
                    w.col = [40, 34, 52, 0];
                }
                out.extend(v);
            }
        }
    }

    pub fn camera(&self, fov: f32) -> Camera {
        if let Some((pos, yaw, pitch)) = self.oeil { return Camera { pos, yaw, pitch, roll: 0.0, fov: fov.to_radians() }; }
        let mut pos = self.pl.eye(self.alpha as f64);
        let b = self.pl.bob;
        let m = self.balance as u8 as f32;
        let a = self.pl.bob_amt * m;
        let (s, c) = self.pl.yaw.sin_cos();
        let side = (b * 1.0).sin() * 0.035 * a;
        if self.outside {
            // recule jusqu'au premier obstacle
            let far = self.helm.map_or(4.2, |i| { let n = &self.nefs[i]; 7.0 + (n.hi - n.lo).as_vec3().length() * 0.9 });
            let d = -self.pl.dir();
            let up = if self.helm.is_some() { 2.5 } else { 0.25 };
            pos.y += up;
            let t = raycast(pos, d, far + 0.4, false, &|x, y, z| self.world.get(x, y, z), &|s, _, _, _| blocks::def(s).solid && blocks::def(s).kind != Kind::Leaves).map_or(far, |h| (h.t - 0.4).max(0.3));
            pos += (d * t).as_dvec3();
            return Camera { pos, yaw: self.pl.yaw, pitch: self.pl.pitch, roll: 0.0, fov: (fov + 7.0 * self.fov_kick).to_radians() };
        }
        pos += DVec3::new((c * side) as f64, (-(b * 1.0).cos().abs() * 0.05 * a) as f64, (-s * side) as f64);
        Camera { pos, yaw: self.pl.yaw, pitch: self.pl.pitch, roll: (self.kick + (self.clock * 47.0).sin() * 0.03 * self.quake + self.pl.tilt) * m + (b).sin() * 0.0022 * a, fov: (fov + 7.0 * self.fov_kick * m).to_radians() }
    }

    pub fn frame(&mut self, r: &mut Renderer, fov: f32, show_hand: bool) -> Frame {
        for (x, z) in std::mem::take(&mut self.world.unloaded) {
            r.unload(x, z);
            self.lamps.retain(|k, _| k.0 != x || k.1 != z);
        }
        for (x, z, s, m) in std::mem::take(&mut self.world.meshes) {
            r.upload(x, z, s, &m);
            if m.lamps.is_empty() {
                self.lamps.remove(&(x, z, s));
            } else {
                self.lamps.insert((x, z, s), m.lamps);
            }
        }
        for (x, z) in std::mem::take(&mut self.world.new_tints) {
            if let Some(c) = self.world.cols.get(&(x, z)) {
                r.upload_tint(x, z, &c.tint);
            }
        }
        for (x, z, v) in std::mem::take(&mut self.world.far) {
            r.upload_far(x, z, &v);
        }
        let (fx, fz) = ((self.pl.pos.x / 256.0).floor() as i32, (self.pl.pos.z / 256.0).floor() as i32);
        const FR: i32 = 7;
        for k in r.trim_far(fx, fz, FR + 1) {
            self.world.forget_far(k);
        }
        let mut want: Vec<(i32, i32)> = (-FR..=FR).flat_map(|z| (-FR..=FR).map(move |x| (x, z))).collect();
        want.sort_by_key(|(x, z)| x * x + z * z);
        for (i, (x, z)) in want.into_iter().enumerate() {
            self.world.want_far(fx + x, fz + z, i as i64);
        }

        let cam = self.camera(fov);
        let cp = cam.pos;
        let mut parts = vec![];
        if show_hand {
            self.select_geo(cp, &mut parts);
            self.truelle_geo(cp, &mut parts);
            self.equerre_geo(cp, &mut parts);
        }
        self.optique_geo(cp, &mut parts);
        self.chant_geo(cp, &mut parts);
        self.celeste_geo(cp, &mut parts);
        self.part_geo(cp, &mut parts);
        self.meteo_geo(cp, &mut parts);
        let mut ents = vec![];
        self.drop_geo(r, cp, &mut ents);
        self.mob_geo(&r.rigs, cp, &mut ents);
        self.phare_geo(&r.rigs, cp, &mut ents);
        self.levi_geo(&r.rigs, cp, &mut ents);
        self.dart_geo(&r.rigs, cp, &mut ents);
        self.nef_geo(r, cp, &mut ents);
        if let Some(m) = self.gardien_geo(&r.rigs, cp, &mut ents) {
            // l'objet tenu, au bout du bras
            let it = self.held();
            if let Some(&k) = r.item_models.get(&(it.id as u32)) {
                let bloc = it.id < 256 && !matches!(blocks::def(it.id).kind, Kind::Cross | Kind::Torch | Kind::Ladder);
                let l = if bloc { Mat4::from_translation(Vec3::new(0.0, -0.10, -0.14)) * Mat4::from_rotation_y(0.7) * Mat4::from_scale(Vec3::splat(0.30)) }
                    else { Mat4::from_translation(Vec3::new(0.0, 0.02, -0.26)) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2) * Mat4::from_rotation_z(-0.55) * Mat4::from_scale(Vec3::splat(0.62)) };
                ents.push((k, self.inst(m * l, self.pl.pos + DVec3::Y, Vec4::ZERO)));
            }
        }
        self.barque_geo(&r.rigs, cp, &mut ents);
        let mut view_ents = vec![];
        if show_hand && !self.outside && self.oeil.is_none() && !(self.bord.is_some() && self.held().empty()) {
            self.hand(r, &cam, &mut view_ents);
        }
        let noye = match self.oeil {
            Some((p, ..)) => { let q = p.floor().as_ivec3(); wet(self.world.get(q.x, q.y, q.z)) && (p.y.fract() < 0.875 || wet(self.world.get(q.x, q.y + 1, q.z))) }
            None => self.pl.eye_water,
        };
        let (lvl, dens) = self.ink();
        let mut sky = env::sky(self.time);
        self.sky.apply(&mut sky);
        let gl = self.glow();
        // à bord, le cœur éclaire à défaut de fanal
        let ship = self.helm.or_else(|| self.nefs.iter().position(|n| n.hold().hits(&self.pl.aabb()))).map(|i| { let n = &self.nefs[i]; n.prev.lerp(n.pos, self.alpha as f64) + DVec3::new(0.5, 1.4, 0.5) });
        let lantern = if let (Some(p), true) = (ship, gl.r <= 0.0) { Some(((p - cp).as_vec3(), 15.0, Vec3::new(0.8, 1.15, 1.35))) } else { (gl.r > 0.0).then(|| {
            let k = 0.94 + 0.06 * (self.clock * 9.0).sin() * (self.clock * 5.3).cos();
            ((gl.pos - cp).as_vec3(), gl.r, if gl.r > 12.0 { Vec3::new(1.75, 1.6, 1.25) } else { Vec3::new(1.6, 1.08, 0.58) } * k)
        }) };
        let eb = cp.floor().as_ivec3();
        let open = self.world.sky_light(eb.x, eb.y, eb.z) as f32 / 15.0;
        Frame {
            time: self.clock, sky, lantern, wx: self.wx(), frost: self.sky.cover,
            betes: { let mut l = self.gobe_lamps(cp); l.extend(self.celeste_lamps(cp)); l.sort_by(|a, b| a.truncate().length().total_cmp(&b.truncate().length())); std::array::from_fn(|i| l.get(i).copied().filter(|v| gl.r <= 0.0 || ((gl.pos - cp).as_vec3() - v.truncate()).length() > 0.5).unwrap_or(Vec4::ZERO)) },
            lamps: self.levi_lamps(cp).into_iter().chain(self.meduse_lamps(cp)).chain(self.gobe_lamps(cp)).chain(self.celeste_lamps(cp)).chain(self.nef_lamps(cp)).chain(self.near_lamps.iter().map(|l| Vec4::new((l.x as f64 + 0.5 - cp.x) as f32, (l.y as f64 + 0.5 - cp.y) as f32, (l.z as f64 + 0.5 - cp.z) as f32, l.w))).collect(),
            underwater: noye, exposure: self.expo, ink: Vec4::new(lvl, dens * if noye { 0.22 } else { 1.0 } * (0.25 + 0.75 * open.min(1.0)) * if open > 0.05 { 1.0 } else { 0.0 }, self.open_s, 0.0), hurt: self.flash * 0.8 + if self.hp <= 4.0 && !self.meta.creative { 0.25 + 0.1 * (self.clock * 4.0).sin() } else { 0.0 },
            beacons: self.beacons(cp),
            far_cut: (self.world.ready_radius * CS as f32 - 26.0).max(0.0), ents, view_ents, parts, ui: vec![], cam,
        }
    }
    fn drop_geo(&self, r: &Renderer, cam: DVec3, out: &mut Vec<(usize, EInst)>) {
        for d in &self.drops {
            let p = DVec3::from(d.p);
            let rel = (p - cam).as_vec3();
            if rel.length() > 60.0 {
                continue;
            }
            let Some(&m) = r.item_models.get(&(d.s.id as u32)) else { continue };
            let k = if d.s.id < 256 && !matches!(blocks::def(d.s.id).kind, Kind::Cross | Kind::Torch | Kind::Ladder) { 0.26 } else { 0.40 };
            let y = 0.24 + 0.05 * (d.age * 2.4).sin();
            for i in 0..(1 + (d.s.n > 1) as u32 + (d.s.n > 20) as u32) {
                let o = Vec3::new(0.09 * i as f32, 0.07 * i as f32, -0.06 * i as f32);
                let w = Mat4::from_translation(rel + Vec3::Y * y + o) * Mat4::from_rotation_y(d.age * 1.3 + i as f32 * 0.3) * Mat4::from_scale(Vec3::splat(k));
                out.push((m, self.inst(w, p + DVec3::Y * 0.3, Vec4::ZERO)));
            }
        }
    }
    /// Étincelle ou goutte de couleur unie.
    #[allow(clippy::too_many_arguments)]
    pub fn spark(&mut self, pos: DVec3, vel: Vec3, col: [f32; 3], size: f32, life: f32, grav: f32, glow: bool) {
        self.parts.push(Particle { pos, vel, life, max: life, size, tex: if glow { models::LUM } else { models::FLAT }, uv: [0.0; 2], col, grav });
    }
    /// Objet tenu, avec balancement, coup et changement d'arme.
    fn hand(&self, r: &Renderer, cam: &Camera, out: &mut Vec<(usize, EInst)>) {
        let it = self.held();
        let b = self.pl.bob;
        let a = self.pl.bob_amt;
        let sw = 1.0 - self.swing;
        let arc = if self.swing > 0.0 { (sw * std::f32::consts::PI).sin() } else { 0.0 };
        let eq = (1.0 - self.equip) * 0.5;
        let pos = Vec3::new(0.46 + b.sin() * 0.018 * a - arc * 0.22, -0.40 - b.cos().abs() * 0.022 * a - eq + arc * 0.10 + self.pl.vel.y.clamp(-9.0, 9.0) * -0.004, -0.78 - arc * 0.24);
        let view = cam.view().inverse();
        let fore = r.rigs.get(crate::sculpt::GARDIEN).and_then(|g| g.get(5));
        if it.empty() {
            // mains nues : le poing part en avant, puis revient
            if let Some(&m) = fore {
                let p = pos + Vec3::new(-0.02 - arc * 0.10, 0.02 + arc * 0.13, 0.10 - arc * 0.16);
                let l = Mat4::from_translation(p) * Mat4::from_rotation_y(0.42 + arc * 0.30) * Mat4::from_rotation_x(0.42 - arc * 0.25) * Mat4::from_rotation_z(0.25);
                out.push((m, self.inst(view * l, cam.pos, Vec4::ZERO)));
            }
            return;
        }
        let Some(&m) = r.item_models.get(&self.held_key()) else { return };
        let block = it.id < 256 && blocks::def(it.id).kind != Kind::Cross && blocks::def(it.id).kind != Kind::Torch;
        let l = if block {
            Mat4::from_translation(pos) * Mat4::from_rotation_x(-arc * 0.9) * Mat4::from_rotation_y(0.72 + arc * 0.4) * Mat4::from_scale(Vec3::splat(0.30))
        } else {
            Mat4::from_translation(pos + Vec3::new(0.02, 0.10, 0.02)) * Mat4::from_rotation_x(-arc * 1.25) * Mat4::from_rotation_y(-1.25) * Mat4::from_rotation_z(0.42) * Mat4::from_scale(Vec3::splat(0.52))
        };
        out.push((m, self.inst(view * l, cam.pos, Vec4::ZERO)));
        if let Some(&m) = fore {
            // le poing suit le manche, ou soutient le bloc
            let g = if block { l * Mat4::from_translation(Vec3::new(0.0, -0.62, 0.0)) } else { l * Mat4::from_translation(Vec3::new(-0.33, -0.33, 0.0)) };
            let p = g.w_axis.truncate();
            let a = Mat4::from_translation(p + Vec3::new(0.01, 0.01, 0.05)) * Mat4::from_rotation_y(0.34 + arc * 0.2) * Mat4::from_rotation_x(0.50 - arc * 0.45) * Mat4::from_scale(Vec3::splat(0.86));
            out.push((m, self.inst(view * a, cam.pos, Vec4::ZERO)));
        }
    }
    fn held_key(&self) -> u32 {
        let it = self.held();
        if it.id < 256 && blocks::def(it.id).sculpt { it.id as u32 | (self.shape as u32) << 16 } else { it.id as u32 }
    }
    pub fn inst(&self, m: Mat4, at: DVec3, tint: Vec4) -> EInst {
        let b = at.floor().as_ivec3();
        let l = self.world.light(b.x, b.y, b.z);
        let f = |k: u16| (l >> k & 15) as f32 / 15.0;
        let t = if tint.w == 0.0 { Vec4::new(1.0, 1.0, 1.0, 0.0) } else { tint };
        EInst { m: [m.row(0).into(), m.row(1).into(), m.row(2).into()], light: [f(8), f(4), f(0), f(12)], tint: t.into() }
    }
}
pub const DIRS: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];
