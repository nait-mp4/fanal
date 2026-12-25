//! Aéronefs : un Cœur soulève les blocs bâtis qui le touchent, d'un seul tenant.
use crate::blocks::*;
use crate::game::Game;
use crate::gen::H;
use crate::input::Input;
use crate::items::Stack;
use crate::mesh;
use crate::models;
use crate::player::*;
use crate::render::{EInst, Renderer, EV};
use crate::survie::{key, Furnace, Sfx};
use glam::{DVec3, IVec3, Mat4, Vec3, Vec4};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use winit::keyboard::KeyCode as K;

pub const MAX: usize = 2400;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct NefS {
    pub pos: [f64; 3],
    pub blocks: Vec<([i32; 3], u16)>,
    pub chests: Vec<([i32; 3], Vec<Stack>)>,
    pub furnaces: Vec<([i32; 3], Furnace)>,
}
pub struct Nef {
    /// coin bas de la case du cœur, dans le monde
    pub pos: DVec3,
    pub prev: DVec3,
    pub vel: Vec3,
    pub map: FxHashMap<IVec3, State>,
    pub lo: IVec3,
    pub hi: IVec3,
    pub turn: f32,
    dirty: bool,
    pub model: Option<usize>,
    pub lamps: Vec<IVec3>,
    chests: Vec<([i32; 3], Vec<Stack>)>,
    furnaces: Vec<([i32; 3], Furnace)>,
}
/// Bâti par une main : le reste appartient au monde et ne s'envole pas.
pub fn crafted(s: State) -> bool {
    let i = id(s);
    matches!(i, LENTILLE | VEILLEUSE | MIROIR | CARILLON | VITRAIL_R | VITRAIL_V | VITRAIL_A | PL_AUBIER..=PL_SAULE | MOELLON..=COEUR) && !matches!(i, HERBES | FLEUR_A | FLEUR_B | FLEUR_C | BUISSON | ROSEAU | CHAMPI_PETIT | ALGUE | CORAIL | BUISSON_SEC | AIGUILLON | FOUGERE | BRIQUE_ANC | CRISTAL | LABOUR | BLE)
}
/// État d'un bloc après un quart de tour.
pub fn turn_state(s: State) -> State {
    let (i, m) = (id(s), meta(s));
    let d = def(s);
    match d.kind {
        Kind::Torch if m & 7 > 0 => state(i, (m & 7) % 4 + 1),
        Kind::Ladder | Kind::Door | Kind::Bed | Kind::Chest => state(i, m & !0x30 | ((m >> 4 & 3) + 1 & 3) << 4),
        _ if i == FOURNEAU => state(i, m & !0x30 | ((m >> 4 & 3) + 1 & 3) << 4),
        _ if i == LENTILLE => state(i, m & 0x0F | [4u8, 5, 2, 3, 1, 0][(m >> 4 & 7).min(5) as usize] << 4),
        _ if i == MIROIR => state(i, [1u8, 0, 5, 4, 2, 3][(m >> 4 & 7).min(5) as usize] << 4),
        _ if d.sculpt => state(i, m & !0x18 | ((m >> 3 & 3) + 1 & 3) << 3),
        _ => s,
    }
}
pub fn spin(c: IVec3) -> IVec3 {
    IVec3::new(-c.z, c.y, c.x)
}
impl Nef {
    fn new(pos: DVec3, map: FxHashMap<IVec3, State>) -> Nef {
        let mut n = Nef { pos, prev: pos, vel: Vec3::ZERO, map, lo: IVec3::ZERO, hi: IVec3::ONE, turn: 0.0, dirty: true, model: None, lamps: vec![], chests: vec![], furnaces: vec![] };
        n.measure();
        n
    }
    fn measure(&mut self) {
        self.lo = self.map.keys().fold(IVec3::ZERO, |a, b| a.min(*b));
        self.hi = self.map.keys().fold(IVec3::ZERO, |a, b| a.max(*b)) + IVec3::ONE;
        let f = flat();
        self.lamps = self.map.iter().filter(|(_, s)| emission(f, **s)[0] >= 11 || id(**s) == COEUR).map(|(p, _)| *p).collect();
        self.dirty = true;
    }
    pub fn load(s: &NefS) -> Nef {
        let mut n = Nef::new(DVec3::from(s.pos), s.blocks.iter().map(|(p, s)| (IVec3::from(*p), *s)).collect());
        n.chests = s.chests.clone();
        n.furnaces = s.furnaces.clone();
        n
    }
    pub fn store(&self) -> NefS {
        NefS { pos: self.pos.into(), blocks: self.map.iter().map(|(p, s)| ((*p).into(), *s)).collect(), chests: self.chests.clone(), furnaces: self.furnaces.clone() }
    }
    /// Volume emporté : la coque et un peu d'air au-dessus du pont.
    pub fn hold(&self) -> Aabb {
        Aabb { a: self.pos + self.lo.as_dvec3() - DVec3::new(0.05, 0.05, 0.05), b: self.pos + self.hi.as_dvec3() + DVec3::new(0.05, 2.6, 0.05) }
    }
    pub fn boxes_near(&self, q: &Aabb, out: &mut Vec<Aabb>) {
        let a = (q.a - self.pos).floor().as_ivec3().max(self.lo);
        let b = (q.b - self.pos).floor().as_ivec3().min(self.hi - IVec3::ONE);
        let mut bx = vec![];
        for y in a.y..=b.y {
            for z in a.z..=b.z {
                for x in a.x..=b.x {
                    let Some(&s) = self.map.get(&IVec3::new(x, y, z)) else { continue };
                    if !def(s).solid || id(s) == OMBRE { continue; }
                    boxes(s, true, &mut bx);
                    let o = self.pos + DVec3::new(x as f64, y as f64, z as f64);
                    out.extend(bx.iter().map(|b| Aabb { a: o + DVec3::new(b[0] as f64, b[1] as f64, b[2] as f64), b: o + DVec3::new(b[3] as f64, b[4] as f64, b[5] as f64) }));
                }
            }
        }
    }
    fn mesh(&self) -> Vec<EV> {
        let mut v = vec![];
        let mut z = self.lo.z;
        while z < self.hi.z {
            let mut y = self.lo.y;
            while y < self.hi.y {
                let mut x = self.lo.x;
                while x < self.hi.x {
                    let o = IVec3::new(x, y, z);
                    let m = mesh::build_small(&|a, b, c| (self.map.get(&(o + IVec3::new(a, b, c))).copied().unwrap_or(0), 0xFFFF));
                    v.extend(models::to_ev(&m, o.as_vec3()));
                    x += 32;
                }
                y += 32;
            }
            z += 32;
        }
        v
    }
}

/// Petite nef de démonstration : coque, cabine, mât et voile. Le cœur est à l'origine.
pub fn esquisse() -> Vec<(IVec3, State)> {
    let mut m: FxHashMap<IVec3, State> = Default::default();
    let v = IVec3::new;
    let hw = |z: i32| match z { -9 => 0, -8 => 1, -7 => 2, -6..=5 => 3, 6 | 7 => 2, _ => -1 };
    let sh = |i: u8, s: u8, r: u8, f: u8| state(i, s | r << 3 | f << 5);
    for z in -9..=7 {
        let w = hw(z);
        for x in -w..=w {
            let x: i32 = x;
            let edge = x.abs() == w || hw(z - 1) < x.abs() || hw(z + 1) < x.abs();
            m.insert(v(x, -1, z), if edge { PL_CUIVRE as u16 } else { PL_AUBIER as u16 });
            if edge { m.insert(v(x, 0, z), sh(PL_CUIVRE, 1, 0, 0)); }
            if x.abs() < w { m.insert(v(x, -2, z), PL_CUIVRE as u16); }
            if x.abs() < w - 1 { m.insert(v(x, -3, z), PL_SAULE as u16); }
        }
    }
    // cabine de poupe
    for z in 3..=6i32 { for x in -2..=2i32 {
        let w = x.abs() == 2 || z == 3 || z == 6;
        for y in 0..3 {
            if w && !(z == 3 && x == 0 && y < 2) {
                m.insert(v(x, y, z), if y == 1 && (x == 0 || z == 4 || z == 5) { VERRE as u16 } else { PL_PIN as u16 });
            }
        }
        m.insert(v(x, 3, z), TUILE_CUIVRE as u16);
    } }
    for z in 2..=7 { for x in -3..=3i32 { if x.abs() == 3 || z == 2 || z == 7 { m.insert(v(x, 3, z), sh(TUILE_CUIVRE, 1, 0, 0)); } } }
    m.insert(v(0, 4, 4), LANTERNE as u16);
    m.insert(v(1, 0, 5), COFFRE as u16);
    // mât, vergue et voile gonflée
    for y in 0..=11 { m.insert(v(0, y, -3), sh(PL_SAULE, 4, 0, 0)); }
    for y in 3..=9 { for x in -4..=4i32 {
        let w = if y == 3 { 4 } else if y > 7 { 3 } else { 4 };
        if x.abs() <= w {
            let belly = (4..=7).contains(&y) && x.abs() < 3;
            m.insert(v(x, y, if belly { -5 } else { -4 }), if (x + 40) % 3 == 1 || y == 3 { LAINE_ROUGE as u16 } else { LAINE as u16 });
            if y == 8 && x.abs() < 3 { m.insert(v(x, y, -5), if (x + 40) % 3 == 1 { LAINE_ROUGE as u16 } else { LAINE as u16 }); }
        }
    } }
    for x in -4..=4 { m.insert(v(x, 10, -4), sh(PL_SAULE, 6, 0, 0)); }
    m.insert(v(0, 10, -3), PL_SAULE as u16);
    m.insert(v(0, 12, -3), LANTERNE as u16);
    m.insert(v(0, 0, -9), PL_CUIVRE as u16);
    m.insert(v(0, 1, -9), LANTERNE as u16);
    m.insert(IVec3::ZERO, COEUR as u16);
    m.into_iter().collect()
}

impl Game {
    /// Capture : fait apparaître la nef d'essai déjà en vol.
    pub fn demo_nef(&mut self, p: DVec3, turns: u32, vel: Vec3) {
        let mut l = esquisse();
        for _ in 0..turns { l = l.into_iter().map(|(c, s)| (spin(c), turn_state(s))).collect(); }
        for e in &mut l { if id(e.1) == COEUR { e.1 = state(COEUR, 1); } }
        let mut n = Nef::new(p, l.into_iter().collect());
        n.vel = vel;
        self.nefs.push(n);
    }
    /// Le joueur, visible quand la caméra recule.
    pub fn gardien_geo(&self, rigs: &[Vec<usize>], cam: DVec3, out: &mut Vec<(usize, EInst)>) -> Option<Mat4> {
        if !self.outside && self.oeil.is_none() { return None; }
        let p = self.pl.prev.lerp(self.pl.pos, self.alpha as f64) + DVec3::Y * self.pl.smooth_y as f64;
        let t = |x: f32, y: f32, z: f32| Mat4::from_translation(Vec3::new(x, y, z) / 16.0);
        let rx = Mat4::from_rotation_x;
        let root = Mat4::from_translation((p - cam).as_vec3()) * Mat4::from_rotation_y(self.pl.yaw);
        let (w, a) = (self.pl.bob * 1.0, self.pl.bob_amt.min(1.0));
        let c = self.clock;
        let sn = self.pl.sneak;
        let hip = 10.0 - 2.0 * sn;
        let b = root * t(0.0, hip - 10.0 + (w * 2.0).cos().abs() * 0.5 * a, 0.0) * t(0.0, 10.0, 0.0) * rx(-0.10 * a - 0.35 * sn) * t(0.0, -10.0, 0.0);
        let r = &rigs[crate::sculpt::GARDIEN];
        let mut put = |k: usize, m: Mat4| out.push((r[k], self.inst(m, p + DVec3::Y, Vec4::ZERO)));
        put(0, b);
        put(1, b * t(0.0, 23.0, 0.0) * rx(self.pl.pitch * 0.6));
        let sw = w.sin() * 0.7 * a;
        let helm = self.helm.is_some();
        let hit = if self.swing > 0.0 { ((1.0 - self.swing) * std::f32::consts::PI).sin() * 1.6 } else { 0.0 };
        let bras = b * t(5.4, 22.5, 0.0) * rx(if helm { 1.1 } else { sw + hit + if self.held().empty() { 0.0 } else { 0.35 } });
        put(2, bras);
        let l = b * t(-5.4, 22.5, 0.0) * rx(if helm { 1.1 } else if self.lit && !self.equipped[1].empty() { 0.95 + 0.04 * (c * 2.0).sin() } else { -sw });
        put(2, l);
        if self.lit && !self.equipped[1].empty() { put(4, l * t(0.0, -9.5, -0.5) * rx(-0.95 + 0.08 * (c * 3.1).sin() + 0.2 * sw)); }
        if self.bord.is_some() {
            // assis, les mains aux rames
            put(3, b * t(2.1, 10.0, 0.0) * rx(1.45));
            put(3, b * t(-2.1, 10.0, 0.0) * rx(1.45));
            return None;
        }
        let ls = w.sin() * 0.75 * a;
        put(3, root * t(2.1, hip, 0.0) * rx(ls));
        put(3, root * t(-2.1, hip, 0.0) * rx(-ls));
        (!self.held().empty()).then(|| bras * t(0.0, -10.0, 0.0))
    }
    /// Soulève la construction attachée au cœur `p`.
    pub fn activate_heart(&mut self, p: IVec3) -> bool {
        // cœur d'épave : deux éclats le raniment
        if meta(self.world.get(p.x, p.y, p.z)) & 2 != 0 {
            let n = crate::items::count(&self.inv, &|i| i == crate::items::ECLAT);
            if n < 2 && !self.meta.creative {
                self.say(format!("Le cœur est froid. Il réclame deux éclats de luminite ({n}/2)."));
                self.sound(Sfx::Phase, Some(p.as_dvec3()), 0.5);
                return true;
            }
            if !self.meta.creative { crate::items::take(&mut self.inv, &|i| i == crate::items::ECLAT, 2); }
            self.put(p, COEUR as u16);
            self.sound(Sfx::Phase, Some(p.as_dvec3()), 1.0);
            self.say("Le cœur se rallume. Touchez-le encore pour décoller.");
            return true;
        }
        let mut seen: FxHashMap<IVec3, State> = Default::default();
        let mut st = vec![p];
        seen.insert(IVec3::ZERO, state(COEUR, 1));
        while let Some(q) = st.pop() {
            for d in crate::game::DIRS {
                let n = q + d;
                let s = self.world.get(n.x, n.y, n.z);
                if crafted(s) && !seen.contains_key(&(n - p)) {
                    seen.insert(n - p, s);
                    st.push(n);
                }
            }
            if seen.len() > MAX {
                self.say(format!("Trop lourd pour un seul cœur : {MAX} blocs au plus."));
                return true;
            }
        }
        if seen.len() < 4 {
            self.say("Le cœur cherche une coque : bâtissez autour de lui.");
            return true;
        }
        let mut n = Nef::new(p.as_dvec3(), seen);
        for c in n.map.keys() {
            let q = p + *c;
            if let Some(v) = self.chests.remove(&key(q)) { n.chests.push(((*c).into(), v)); }
            if let Some(v) = self.furnaces.remove(&key(q)) { n.furnaces.push(((*c).into(), v)); }
        }
        for c in n.map.keys() {
            let q = p + *c;
            self.put(q, 0);
        }
        self.flag(crate::carnet::VOL);
        self.sound(Sfx::Engine, None, 1.0);
        self.quake = 0.35;
        let k = n.map.len();
        for i in 0..90 {
            let a = i as f32 * 2.4;
            let r = 1.0 + (i % 9) as f32 * 0.5;
            self.spark(p.as_dvec3() + DVec3::new(0.5 + (a.cos() * r) as f64, n.lo.y as f64, 0.5 + (a.sin() * r) as f64), Vec3::new(a.cos(), 0.6, a.sin()) * 2.0, [0.4, 0.9, 1.0], 0.06, 1.2, -1.0, true);
        }
        n.vel.y = 1.6;
        let on = n.hold().hits(&self.pl.aabb());
        if on { self.pl.fly = false; } else { n.vel.y = 0.5; }
        self.nefs.push(n);
        if on {
            self.helm = Some(self.nefs.len() - 1);
            self.say(format!("{k} blocs s'arrachent au sol. À vous la barre !"));
        } else {
            self.say(format!("{k} blocs s'arrachent au sol. Montez à bord, clic droit sur le cœur."));
        }
        true
    }
    fn free(&self, n: &Nef, pos: DVec3) -> bool {
        const E: f64 = 1e-4;
        n.map.iter().all(|(c, s)| {
            if !def(*s).solid { return true; }
            let a = (pos + c.as_dvec3() + DVec3::splat(E)).floor().as_ivec3();
            let b = (pos + c.as_dvec3() + DVec3::splat(1.0 - E)).floor().as_ivec3();
            for y in a.y..=b.y {
                if y < 1 || y >= H { return false; }
                for z in a.z..=b.z {
                    for x in a.x..=b.x {
                        let w = self.world.get(x, y, z);
                        if w != 0 && def(w).solid && def(w).kind != Kind::Leaves { return false; }
                        if w == 0 && !self.world.loaded(x, z) { return false; }
                    }
                }
            }
            true
        })
    }
    /// Un pas de vol : inertie, collisions, passagers.
    pub fn nefs_step(&mut self, w: &Wish, dt: f32) {
        for i in 0..self.nefs.len() {
            let mut n = std::mem::replace(&mut self.nefs[i], Nef::new(DVec3::ZERO, Default::default()));
            n.prev = n.pos;
            n.turn -= n.turn * (dt * 7.0).min(1.0);
            let mut t = Vec3::ZERO;
            if self.helm == Some(i) {
                let (s, c) = self.pl.yaw.sin_cos();
                t = Vec3::new(-s * w.fwd + c * w.side, 0.0, -c * w.fwd - s * w.side).clamp_length_max(1.0) * if w.sprint { 21.0 } else { 11.0 };
                t.y = (w.jump as i32 - w.sneak as i32) as f32 * 6.5;
            }
            let k = 1.5 / (1.0 + n.map.len() as f32 / 900.0);
            n.vel += (t - n.vel) * (k * dt);
            if t == Vec3::ZERO && n.vel.length() < 0.03 { n.vel = Vec3::ZERO; }
            let mut moved = DVec3::ZERO;
            for ax in 0..3 {
                let d = (n.vel[ax] * dt) as f64;
                if d == 0.0 { continue; }
                let mut p = n.pos;
                p[ax] += d;
                // la collision ne change qu'en entrant dans une nouvelle rangée
                let lead = |v: f64| if d > 0.0 { (v + 1.0 - 1e-4).floor() } else { (v + 1e-4).floor() };
                if lead(p[ax]) != lead(n.pos[ax]) {
                    if !self.free(&n, p) {
                        if n.vel[ax].abs() > 4.0 {
                            self.sound(Sfx::Hit, Some(n.pos), 0.8);
                            self.quake = self.quake.max((n.vel[ax].abs() * 0.03).min(0.5));
                        }
                        n.vel[ax] = 0.0;
                        p[ax] = if d > 0.0 { n.pos[ax].ceil() } else { n.pos[ax].floor() };
                        if (p[ax] - n.pos[ax]).abs() > d.abs() + 1e-3 { p[ax] = n.pos[ax]; }
                        moved[ax] = p[ax] - n.pos[ax];
                        n.pos = p;
                        continue;
                    }
                    moved[ax] = d;
                    n.pos = p;
                    self.rustle(&n);
                    continue;
                }
                moved[ax] = d;
                n.pos = p;
            }
            if n.hold().hits(&self.pl.aabb()) && !self.pl.fly {
                let r = sweep(&self.world, &[], self.pl.aabb(), moved, 0.0, &self.glow());
                self.pl.pos += r.d;
                self.pl.peak += r.d.y;
            }
            for m in self.mobs.iter_mut().filter(|m| m.tame) {
                if n.hold().hits(&m.aabb()) { m.p += moved; m.prev += moved; }
            }
            self.nefs[i] = n;
        }
        // tomber du bord lâche la barre
        if let Some(i) = self.helm {
            if self.nefs.get(i).map_or(true, |n| !n.hold().hits(&self.pl.aabb())) || self.hp <= 0.0 { self.helm = None; }
        }
    }
    /// Écarte feuillages et herbes sur le passage de la coque.
    fn rustle(&mut self, n: &Nef) {
        let mut hit = vec![];
        for (c, s) in &n.map {
            if !def(*s).solid { continue; }
            let a = (n.pos + c.as_dvec3() + DVec3::splat(1e-4)).floor().as_ivec3();
            let b = (n.pos + c.as_dvec3() + DVec3::splat(1.0 - 1e-4)).floor().as_ivec3();
            for y in a.y..=b.y { for z in a.z..=b.z { for x in a.x..=b.x {
                let w = self.world.get(x, y, z);
                if w != 0 && matches!(def(w).kind, Kind::Leaves | Kind::Cross | Kind::Crop) { hit.push((IVec3::new(x, y, z), w)); }
            } } }
        }
        hit.sort_by_key(|h| key(h.0));
        hit.dedup();
        for (i, (p, s)) in hit.iter().enumerate() {
            self.put(*p, 0);
            if i < 12 { self.chips(*p, *s, 4, None); }
        }
        if let Some((p, s)) = hit.first() { self.sound(Sfx::Break(def(*s).snd), Some(p.as_dvec3()), 0.5); }
    }
    pub fn nef_boxes(&self, q: &Aabb) -> Vec<Aabb> {
        let mut v = vec![];
        for n in &self.nefs {
            if n.hold().hits(q) { n.boxes_near(q, &mut v); }
        }
        v
    }
    /// Commandes de vol ; renvoie vrai si la touche a servi.
    pub fn helm_keys(&mut self, inp: &Input) {
        if inp.hit(K::F5) || inp.hit(K::KeyT) { self.outside = !self.outside; }
        if self.nefs.is_empty() { return; }
        let me = self.pl.aabb();
        let on = self.nefs.iter().position(|n| n.hold().hits(&me));
        if inp.hit(K::KeyF) && !self.meta.creative || inp.hit(K::KeyV) {
            if self.helm.is_some() {
                self.helm = None;
                self.say(format!("Barre lâchée : la nef reste en l'air. {} pour la reprendre.", crate::touches::nom(K::KeyV)));
            } else if on.is_some() {
                self.helm = on;
                self.pl.fly = false;
                self.say("À la barre.");
            }
        }
        if inp.hit(K::KeyC) {
            if let Some(i) = self.helm.or(on) { self.dock(i); }
        } else if inp.hit(K::KeyR) {
            if let Some(i) = self.helm { self.spin_nef(i); }
        }
    }
    fn spin_nef(&mut self, i: usize) {
        let n = &self.nefs[i];
        let map: FxHashMap<IVec3, State> = n.map.iter().map(|(c, s)| (spin(*c), turn_state(*s))).collect();
        let mut t = Nef::new(n.pos, map);
        if !self.free(&t, t.pos) {
            self.say("Pas assez de place pour virer.");
            return;
        }
        let n = &mut self.nefs[i];
        t.vel = n.vel;
        t.prev = n.prev;
        t.model = n.model;
        t.turn = std::f32::consts::FRAC_PI_2;
        let sp = |p: &[i32; 3]| -> [i32; 3] { spin(IVec3::from(*p)).into() };
        t.chests = n.chests.iter().map(|(p, v)| (sp(p), v.clone())).collect();
        t.furnaces = n.furnaces.iter().map(|(p, v)| (sp(p), v.clone())).collect();
        // le pilote tourne avec le pont
        let c = n.pos + DVec3::new(0.5, 0.0, 0.5);
        let r = self.pl.pos - c;
        *n = t;
        self.pl.pos = c + DVec3::new(-r.z, r.y, r.x);
        self.pl.prev = self.pl.pos;
        self.pl.yaw -= std::f32::consts::FRAC_PI_2;
        self.sound(Sfx::Engine, None, 0.5);
    }
    /// Repose la coque sur la grille du monde.
    pub fn dock(&mut self, i: usize) {
        let base = self.nefs[i].pos.round();
        let mut best: Option<(f64, DVec3)> = None;
        for y in [0.0, -1.0, 1.0] {
            for z in [0.0, -1.0, 1.0] {
                for x in [0.0, -1.0, 1.0] {
                    let p = base + DVec3::new(x, y, z);
                    let d = (p - self.nefs[i].pos).length();
                    if best.map_or(true, |b| d < b.0) && self.free(&self.nefs[i], p) { best = Some((d, p)); }
                }
            }
        }
        let Some((_, p)) = best else {
            self.say("Impossible d'amarrer ici : quelque chose gêne la coque.");
            return;
        };
        let mut n = self.nefs.remove(i);
        self.helm = None;
        let o = p.as_ivec3();
        for (c, s) in &n.map {
            let s = if id(*s) == COEUR { COEUR as u16 } else { *s };
            self.put(o + *c, s);
        }
        for (c, v) in std::mem::take(&mut n.chests) { self.chests.insert(key(o + IVec3::from(c)), v); }
        for (c, v) in std::mem::take(&mut n.furnaces) { self.furnaces.insert(key(o + IVec3::from(c)), v); }
        if n.hold().hits(&self.pl.aabb()) {
            self.pl.pos += p - n.pos + DVec3::Y * 0.02;
            self.pl.prev = self.pl.pos;
        }
        self.pl.peak = self.pl.pos.y;
        self.sound(Sfx::Engine, None, 0.8);
        self.sound(Sfx::Place(Snd::Wood), None, 1.0);
        self.say("Nef amarrée. Ses blocs font de nouveau partie du monde.");
        self.save();
    }
    /// Bloc de nef visé : (indice, case, état, distance).
    pub fn nef_aim(&self, reach: f32) -> Option<(usize, IVec3, State, f32)> {
        let o = self.pl.eye(self.alpha as f64);
        self.nefs.iter().enumerate().filter_map(|(i, n)| {
            let p = n.prev.lerp(n.pos, self.alpha as f64);
            raycast(o - p, self.pl.dir(), reach, false, &|x, y, z| n.map.get(&IVec3::new(x, y, z)).copied().unwrap_or(0), &|_, _, _, _| true).map(|h| (i, h.pos, h.s, h.t))
        }).min_by(|a, b| a.3.total_cmp(&b.3))
    }
    pub fn nef_geo(&mut self, r: &mut Renderer, cam: DVec3, out: &mut Vec<(usize, EInst)>) {
        let al = self.alpha as f64;
        for i in 0..self.nefs.len() {
            if self.nefs[i].dirty {
                let v = self.nefs[i].mesh();
                match self.nefs[i].model {
                    Some(m) => r.set_model(m, v),
                    None => {
                        // réemploie l'emplacement d'une nef disparue
                        let used: Vec<usize> = self.nefs.iter().filter_map(|n| n.model).collect();
                        let m = r.nef_models.iter().copied().find(|m| !used.contains(m));
                        let m = match m { Some(m) => { r.set_model(m, v); m } None => { let m = r.add_model(v); r.nef_models.push(m); m } };
                        self.nefs[i].model = Some(m);
                    }
                }
                self.nefs[i].dirty = false;
            }
            let n = &self.nefs[i];
            let p = n.prev.lerp(n.pos, al);
            let rel = (p - cam).as_vec3();
            if rel.length() > 700.0 { continue; }
            let h = Vec3::new(0.5, 0.0, 0.5);
            let sway = Vec3::new(n.vel.z, 0.0, -n.vel.x) * 0.0016;
            let ride = self.helm == Some(i) || n.hold().hits(&self.pl.aabb());
            let tilt = if ride { Mat4::IDENTITY } else { Mat4::from_rotation_x(sway.x) * Mat4::from_rotation_z(sway.z) };
            let m = Mat4::from_translation(rel + h) * Mat4::from_rotation_y(n.turn) * tilt * Mat4::from_translation(-h);
            let mut e = self.inst(m, p + DVec3::new(0.5, n.hi.y as f64 + 0.5, 0.5), Vec4::ZERO);
            if n.lamps.len() > 1 { e.light[0] = e.light[0].max(0.62); e.light[1] = e.light[1].max(0.50); e.light[2] = e.light[2].max(0.32); } else { e.light[2] = e.light[2].max(0.35); e.light[1] = e.light[1].max(0.28); }
            out.push((n.model.unwrap(), e));
        }
    }
    /// Lampes embarquées, relatives à la caméra.
    pub fn nef_lamps(&self, cam: DVec3) -> Vec<Vec4> {
        let mut v = vec![];
        for n in &self.nefs {
            let p = n.prev.lerp(n.pos, self.alpha as f64);
            for c in n.lamps.iter().take(6) {
                v.push(((p + c.as_dvec3() + DVec3::splat(0.5)) - cam).as_vec3().extend(12.0));
            }
        }
        v
    }
    pub fn nef_light(&self, p: DVec3) -> f32 {
        self.nefs.iter().flat_map(|n| n.lamps.iter().map(move |c| 14.0 - (n.pos + c.as_dvec3() + DVec3::splat(0.5) - p).length() as f32)).fold(0.0, f32::max)
    }
    pub fn nef_fx(&mut self, dt: f32) {
        for i in 0..self.nefs.len() {
            let (p, v, lo, hi) = { let n = &self.nefs[i]; (n.pos, n.vel, n.lo, n.hi) };
            if self.rng.f() < dt * 26.0 {
                let r = |g: &mut Game, a: i32, b: i32| a as f64 + (b - a) as f64 * g.rng.f() as f64;
                let q = p + DVec3::new(r(self, lo.x, hi.x), lo.y as f64 - 0.1, r(self, lo.z, hi.z));
                self.spark(q, v * 0.3 - Vec3::Y * 1.4, [0.42, 0.88, 1.0], 0.05, 1.1, 0.0, true);
            }
            if v.length() > 9.0 && self.helm == Some(i) && self.rng.f() < dt * 40.0 {
                let e = self.pl.eye(1.0);
                let r = Vec3::new(self.rng.f() - 0.5, self.rng.f() - 0.35, self.rng.f() - 0.5) * 16.0;
                self.spark(e + (v.normalize() * 14.0 + r).as_dvec3(), -v * 0.7, [0.85, 0.92, 1.0], 0.025, 0.6, 0.0, false);
            }
        }
    }
}
