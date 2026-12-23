//! Phares des Veilleurs : allumage, protection, voyage, boussole.
use crate::blocks::*;
use crate::game::{Game, Meta};
use crate::items;
use crate::render::EInst;
use crate::ruins::{self, foyer};
use crate::survie::{key, Open, Sfx};
use glam::{DVec3, IVec3, Mat4, Vec3, Vec4};

pub const RAYON: f64 = 96.0;
pub const PRIX: u32 = 4;

impl Game {
    /// Remplit un coffre ancien à sa première ouverture.
    pub fn fill_chest(&mut self, p: IVec3, s: State) {
        if id(s) != COFFRE || self.chests.contains_key(&key(p)) {
            return;
        }
        let k = meta(s) & 15;
        if k == 4 || k == 5 { self.flag(crate::carnet::CAVEAU); }
        let c = if k == 0 { vec![items::Stack::default(); 27] } else { ruins::loot(self.meta.seed, [p.x, p.y, p.z], k) };
        self.chests.insert(key(p), c);
    }
    /// Un phare allumé veille-t-il sur ce lieu ?
    pub fn warded(&self, p: DVec3) -> bool {
        self.meta.phares.iter().any(|q| (q[0] as f64 - p.x).hypot(q[2] as f64 - p.z) < RAYON)
            || self.meta.habites.iter().chain(&self.meta.aubes).any(|q| (q[0] as f64 - p.x).hypot(q[2] as f64 - p.z) < 48.0)
    }
    pub fn kindle(&mut self, p: IVec3, s: State) {
        if meta(s) & 1 == 1 {
            self.open = Some(Open::Phare(p));
            return;
        }
        let n = items::count(&self.inv, &|i| i == items::ECLAT);
        if n < PRIX && !self.meta.creative {
            self.say(format!("Le foyer réclame {PRIX} éclats de luminite ({n}/{PRIX})."));
            self.sound(Sfx::Phase, Some(p.as_dvec3()), 0.5);
            return;
        }
        if !self.meta.creative {
            items::take(&mut self.inv, &|i| i == items::ECLAT, PRIX);
        }
        self.put(p, state(FOYER, 1));
        let base = [p.x, p.y - ruins::HAUT - 1, p.z];
        self.meta.phares.push(base);
        self.meta.spawn = [p.x as f64 + 0.5, p.y as f64 + 0.02, p.z as f64 + 2.5];
        self.ph_now();
        self.reveal(p.x, p.z, 7);
        let c = p.as_dvec3() + DVec3::splat(0.5);
        for i in 0..140 {
            let a = i as f32 * 2.4;
            let r = Vec3::new(a.cos(), self.rng.f() * 1.6, a.sin());
            let k = 2.0 + 6.0 * self.rng.f();
            self.spark(c, r * k, [1.0, 0.8, 0.45], 0.06, 1.8, 2.0, true);
        }
        for m in &mut self.mobs {
            if crate::mobs::hostile(m.k) && m.k != crate::mobs::CARAPIER && m.dead == 0.0 { m.dead = 0.01; }
        }
        self.quake = 0.4;
        self.sound(Sfx::Tide, None, 0.9);
        self.sound(Sfx::Sleep, None, 1.0);
        self.say(format!("Le phare de {} s'éveille. L'encre recule.", ruins::nom(base)));
        self.say("Touchez son foyer pour voyager d'un phare à l'autre.");
        self.save();
    }
    fn ph_now(&mut self) {
        let (x, z) = (self.pl.pos.x as i32, self.pl.pos.z as i32);
        let mut v: Vec<_> = ruins::phares(&self.world.gen, x, z, 1100).into_iter().map(|p| (p, self.meta.phares.contains(&p))).collect();
        v.sort_by_key(|p| (p.0[0] - x).pow(2) + (p.0[2] - z).pow(2));
        self.near_ph = v;
    }
    /// Conseils de départ, un par étape franchie.
    fn tips(&mut self) {
        if self.meta.creative || self.meta.tips >= 6 || self.toast.len() > 1 { return; }
        let has = |f: &dyn Fn(u16) -> bool| items::count(&self.inv, f) > 0;
        let p = self.meta.played;
        let log = has(&|i| (TRONC_AUBIER as u16..=TRONC_SAULE as u16).contains(&i) || (PL_AUBIER as u16..=PL_SAULE as u16).contains(&i));
        let tool = has(&|i| items::tool(i).is_some());
        let t: Option<String> = match self.meta.tips {
            0 if p > 2.5 => Some("Mains vides. Gardez le clic gauche sur un tronc pour l'abattre.".into()),
            1 if log => Some("E : votre sac. Du bois naissent planches, bâtons et établi.".into()),
            2 if tool => Some("Avec une pioche : moellon, houille, puis fourneau et torches.".into()),
            3 if p > 75.0 => self.near_ph.iter().find(|q| !q.1).map(|q| format!("La boussole montre une tour éteinte : le phare de {}.", ruins::nom(q.0))),
            4 if crate::env::tod(self.time) > 0.66 => Some("Le jour décline. Il faudra une lumière, des murs ou de la hauteur.".into()),
            5 if self.hp < 14.0 => Some("Manger rend des forces : le ventre plein, les flammes remontent.".into()),
            _ => None,
        };
        if let Some(t) = t {
            self.meta.tips += 1;
            self.toast.push((t, 7.0));
        }
    }
    pub fn phares_step(&mut self) {
        self.ph_now();
        self.tips();
        // découverte
        if let Some((p, lit)) = self.near_ph.first().copied() {
            let d = (p[0] as f64 - self.pl.pos.x).hypot(p[2] as f64 - self.pl.pos.z);
            if d < 26.0 && !lit && !self.meta.seen.contains(&p) {
                self.meta.seen.push(p);
                self.say(format!("Phare de {}, éteint depuis longtemps.", ruins::nom(p)));
                self.say("Des marches manquent. Seule la lumière les rappelle.");
                self.sound(Sfx::Phase, None, 0.8);
            }
        }
    }
    pub fn beacons(&self, cam: DVec3) -> [Vec4; 4] {
        let mut o = [Vec4::ZERO; 4];
        // les cœurs d'aube voisins prennent les dernières places, force négative : ni tour ni faisceau
        let mut h: Vec<_> = self.meta.habites.iter().chain(&self.meta.aubes).map(|q| (DVec3::new(q[0] as f64 + 0.5, q[1] as f64, q[2] as f64 + 0.5) - cam).as_vec3()).filter(|r| r.length() < 400.0).collect();
        h.sort_by(|a, b| a.length().total_cmp(&b.length()));
        for (b, r) in o.iter_mut().rev().zip(h.iter().take(2)) { *b = r.extend(-1.0); }
        let lit = self.near_ph.iter().filter(|p| p.1).count();
        if lit > 0 && o[3].w < 0.0 && lit > 2 && h.len() > 1 { o[2] = Vec4::ZERO; }
        let n = 4 - o.iter().filter(|b| b.w < 0.0).count();
        for (b, (p, _)) in o[..n].iter_mut().zip(self.near_ph.iter().filter(|p| p.1)) {
            let f = foyer(*p);
            let r = (DVec3::new(f[0] as f64 + 0.5, f[1] as f64 + 0.6, f[2] as f64 + 0.5) - cam).as_vec3();
            *b = r.extend(1.0);
        }
        o
    }
    /// Silhouettes des phares au-delà du terrain chargé.
    pub fn phare_geo(&self, rigs: &[Vec<usize>], cam: DVec3, out: &mut Vec<(usize, EInst)>) {
        let Some(rig) = rigs.get(crate::sculpt::PHARE) else { return };
        for (p, _) in &self.near_ph {
            if self.world.loaded(p[0], p[2]) { continue; }
            let at = DVec3::new(p[0] as f64 + 0.5, p[1] as f64, p[2] as f64 + 0.5);
            let mut e = self.inst(Mat4::from_translation((at - cam).as_vec3()), DVec3::new(at.x, 250.0, at.z), Vec4::ZERO);
            e.light = [0.0, 0.0, 0.0, 1.0];
            out.push((rig[0], e));
        }
    }
    pub fn travel(&mut self, p: [i32; 3]) {
        let f = foyer(p);
        self.open = None;
        self.pl.pos = DVec3::new(f[0] as f64 + 0.5, f[1] as f64 + 0.05, f[2] as f64 + 2.5);
        self.pl.prev = self.pl.pos;
        self.pl.vel = Vec3::ZERO;
        self.pl.peak = self.pl.pos.y;
        self.bord = None;
        self.ready = false;
        self.hop = 1.0;
        self.sound(Sfx::Phase, None, 1.0);
        self.mobs.retain(|m| m.tame);
        for m in &mut self.mobs { m.p = self.pl.pos; m.prev = m.p; }
        self.ph_now();
        self.save();
    }
}
#[allow(dead_code)]
fn _m(_: &Meta) {}
