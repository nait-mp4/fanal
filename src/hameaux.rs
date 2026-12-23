//! Hameaux rallumés : trois lampadaires allumés ramènent des habitants, un refuge et du troc.
use crate::blocks::*;
use crate::env;
use crate::game::Game;
use crate::inv::BagUi;
use crate::items::{self, *};
use crate::mobs::{Mob, VEILLEUR};
use crate::noise::hash3;
use crate::ruins::{self, Lieu};
use crate::survie::{Open, Sfx};
use crate::ui::*;
use glam::{DVec3, IVec3, Vec3};

pub const METIERS: [&str; 4] = ["Moulin", "Forge", "Optique", "Cartes"];
/// Marchandises particulières : un lieu porté sur la carte.
const VOIR_PHARE: u16 = 900;
const VOIR_EPAVE: u16 = 901;
/// Échanges possibles par jour et par offre.
pub const PAR_JOUR: u8 = 4;
/// Secondes de jeu entre deux pierres remises en place.
const CADENCE: f64 = 7.0;
/// (on donne, on reçoit)
type Offre = ((u16, u16), (u16, u16));
pub fn offres(m: u8) -> [Offre; 5] {
    match m {
        0 => [((EPI, 6), (PAIN, 5)), ((BAIES, 12), (ECLAT, 1)), ((POISSON, 5), (ECLAT, 1)), ((ECLAT, 1), (SOUPE, 1)), ((ECLAT, 1), (GIGOT, 4))],
        1 => [((HOUILLE, 16), (ECLAT, 1)), ((CUIVRE_BRUT, 10), (ECLAT, 1)), ((ECLAT, 2), (L_FER, 3)), ((ECLAT, 5), (MANTEAU_C, 1)), ((ECLAT, 8), (tool_id(3, 3), 1))],
        2 => [((VERRE as u16, 8), (ECLAT, 1)), ((ENCRE, 5), (ECLAT, 1)), ((ECLAT, 1), (VOILE as u16, 6)), ((ECLAT, 1), (LENTILLE as u16, 2)), ((ECLAT, 1), (VEILLEUSE as u16, 2))],
        _ => [((FIBRE, 10), (ECLAT, 1)), ((CRISTAL as u16, 4), (ECLAT, 1)), ((ECLAT, 1), (DARD, 12)), ((ECLAT, 2), (VOIR_PHARE, 1)), ((ECLAT, 2), (VOIR_EPAVE, 1))],
    }
}
fn paroles(m: u8, k: u32) -> &'static str {
    let l: [&str; 4] = match m {
        0 => ["La meule tourne encore. Il suffisait d'y voir.", "Apportez du blé, vous repartirez avec du pain.", "Avant l'encre, on dansait autour du puits.", "Le soir a de nouveau une couleur."],
        1 => ["La houille ne craint pas le noir. Moi, si.", "Du bon fer contre de la bonne lumière.", "J'ai forgé les gonds du premier phare.", "Frappez vite, et gardez une lampe dans le dos."],
        2 => ["Une lentille ne crée rien. Elle insiste.", "La pierre de veille n'existe que si on la regarde briller.", "Coupez un rayon, vous coupez un pont.", "Je polis le verre. Le soleil fait le reste."],
        _ => ["Trois phares, et quelque chose lève la tête.", "Les nefs échouées dorment. Leur cœur attend.", "Je dessine ce que l'encre n'a pas encore bu.", "Le nord est là où l'aurore se couche."],
    };
    l[k as usize % 4]
}
/// Sommet des lampadaires d'un hameau, dans l'ordre du constructeur.
pub fn lampadaires(g: &crate::gen::Gen, c: [i32; 3]) -> [IVec3; 3] {
    [(6, 5), (-6, -5), (5, -7)].map(|(dx, dz)| {
        let (x, z) = (c[0] + dx, c[2] + dz);
        IVec3::new(x, g.surf(x, z).h.round() as i32 + 4, z)
    })
}
pub fn habitants(c: [i32; 3]) -> Vec<u8> {
    // trois métiers sur quatre, différents d'un hameau à l'autre
    let skip = (hash3(0x4AB, c[0], c[1], c[2]) % 4) as u8;
    (0..4).filter(|m| *m != skip).collect()
}
pub fn cap(dx: f32, dz: f32) -> &'static str {
    let a = dx.atan2(-dz);
    ["au nord", "au nord-est", "à l'est", "au sud-est", "au sud", "au sud-ouest", "à l'ouest", "au nord-ouest"][((a / std::f32::consts::TAU * 8.0).round() as i32).rem_euclid(8) as usize]
}

impl Game {
    pub fn hameaux_step(&mut self, dt: f32) {
        self.ham_t -= dt;
        if self.ham_t > 0.0 { return; }
        self.ham_t = 0.4;
        let p = self.pl.pos;
        let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
        for (c, k) in ruins::lieux(&self.world.gen, x, z) {
            if k != Lieu::Hameau || self.meta.habites.contains(&c) { continue; }
            let (mut posts, mut lit) = (0, 0);
            for q in lampadaires(&self.world.gen, c) {
                if !self.world.loaded(q.x, q.z) || id(self.world.get(q.x, q.y - 1, q.z)) != PL_SAULE { continue; }
                posts += 1;
                let s = self.world.get(q.x, q.y, q.z);
                lit += (id(s) == LANTERNE && meta(s) & 1 == 0 || id(s) == VEILLEUSE) as u8;
            }
            if posts == 0 { continue; }
            if self.ham_n.0 == c && lit > self.ham_n.1 && lit < posts {
                self.say(format!("Un lampadaire de {} brille ({lit}/{posts}).", ruins::nom(c)));
            }
            self.ham_n = (c, lit);
            if lit == posts { self.habiter(c); }
        }
        // les habitants attendent au bord du puits quand on revient
        for c in self.meta.habites.clone() {
            let o = DVec3::new(c[0] as f64 + 0.5, c[1] as f64, c[2] as f64 + 0.5);
            if (o - p).length() > 72.0 || !self.world.loaded(c[0] - 8, c[2] - 8) || !self.world.loaded(c[0] + 8, c[2] + 8) { continue; }
            for (i, m) in habitants(c).into_iter().enumerate() {
                if self.mobs.iter().any(|b| b.k == VEILLEUR && b.home == c && b.var == m) { continue; }
                let Some(q) = self.place_libre(c, i as f32 * 2.1 + 0.6) else { continue };
                let mut b = Mob::new(VEILLEUR, q, (0.13 + 0.29 * i as f32).fract());
                (b.var, b.home, b.size) = (m, c, 0.98 + 0.04 * i as f32);
                self.mobs.push(b);
            }
            self.rebatir(c);
        }
    }
    /// Les habitants relèvent les maisons, pierre après pierre ; le temps passé ailleurs compte aussi.
    fn rebatir(&mut self, c: [i32; 3]) {
        if self.plan.0 != c || self.plan.1.is_empty() { self.plan = (c, ruins::chantier(&self.world.gen, c)); }
        let i = match self.meta.chantiers.iter().position(|k| k.0 == c) {
            Some(i) => i,
            None => { self.meta.chantiers.push((c, 0, self.time)); self.meta.chantiers.len() - 1 }
        };
        let total = self.plan.1.len();
        if [(-20, -20), (20, -20), (-20, 20), (20, 20)].iter().any(|(x, z)| !self.world.loaded(c[0] + x, c[2] + z)) { return; }
        for _ in 0..12 {
            let (_, n, t) = self.meta.chantiers[i];
            let retard = self.time - t;
            if n as usize >= total { self.fete(c); return; }
            if retard < CADENCE { return; }
            let (q, a, b) = self.plan.1[n as usize];
            let vu = retard < CADENCE * 8.0;
            let o = q.as_dvec3() + DVec3::splat(0.5);
            if vu {
                // de jour seulement, et il faut quelqu'un sur place
                if !(0.24..0.78).contains(&env::tod(self.time)) { self.meta.chantiers[i].2 = self.time; return; }
                let l = |m: &Mob| (m.p - o).as_vec3().length();
                let mut eq: Vec<usize> = (0..self.mobs.len()).filter(|k| { let m = &self.mobs[*k]; m.k == VEILLEUR && m.home == c && m.dead == 0.0 }).collect();
                eq.sort_by(|a, b| l(&self.mobs[*a]).total_cmp(&l(&self.mobs[*b])));
                let Some(&k) = eq.first() else { return };
                // deux bâtisseurs, chacun par son côté : si l'un se coince, l'autre arrive
                if l(&self.mobs[k]) > 10.0 && retard < CADENCE * 2.0 {
                    let v = DVec3::new(c[0] as f64 + 0.5 - o.x, 0.0, c[2] as f64 + 0.5 - o.z).normalize_or_zero();
                    let w = DVec3::new(-v.z, 0.0, v.x) * 3.0;
                    for (n, k) in eq.into_iter().take(2).enumerate() {
                        let m = &mut self.mobs[k];
                        m.goal = o + v * 7.0 + if n == 0 { DVec3::ZERO } else if (m.p - o).dot(w) > 0.0 { w } else { -w };
                        m.cool = 6.0;
                    }
                    return;
                }
                let d = (o - self.mobs[k].p).as_vec3();
                self.mobs[k].face(d);
            }
            let s = self.world.get(q.x, q.y, q.z);
            let bb = crate::player::Aabb { a: q.as_dvec3(), b: q.as_dvec3() + DVec3::ONE };
            if def(b).solid && (bb.hits(&self.pl.aabb()) || self.mobs.iter().any(|m| bb.hits(&m.aabb()))) { return; }
            // une case que le joueur a changée lui appartient
            if s == a || a == 0 && matches!(def(s).kind, Kind::Cross) {
                self.put(q, b);
                if vu {
                    self.sound(Sfx::Place(def(b).snd), Some(o), 0.6);
                    for _ in 0..6 {
                        let r = Vec3::new(self.rng.f(), self.rng.f(), self.rng.f()) - 0.5;
                        self.spark(o + (r * 1.1).as_dvec3(), r * 1.2, [1.0, 0.78, 0.42], 0.03, 0.7, 0.0, true);
                    }
                }
            }
            self.meta.chantiers[i].1 += 1;
            self.meta.chantiers[i].2 = if vu { self.time } else { t + CADENCE };
            if n as usize + 1 == total { self.say(format!("{} est rebâti. Ce soir, levez les yeux.", ruins::nom(c))); }
        }
    }
    fn place_libre(&self, c: [i32; 3], a0: f32) -> Option<DVec3> {
        for i in 0..24 {
            let (a, r) = (a0 + i as f32 * 0.7, 4.0 + (i / 8) as f32);
            let (x, z) = (c[0] + (a.cos() * r).round() as i32, c[2] + (a.sin() * r).round() as i32);
            for y in (c[1] - 4..c[1] + 6).rev() {
                let g = |k: i32| self.world.get(x, y + k, z);
                if def(g(0)).solid && !def(g(1)).solid && !def(g(2)).solid && id(g(1)) != EAU { return Some(DVec3::new(x as f64 + 0.5, y as f64 + 1.02, z as f64 + 0.5)); }
                if def(g(0)).solid { break; }
            }
        }
        None
    }
    fn habiter(&mut self, c: [i32; 3]) {
        self.meta.habites.push(c);
        self.say(format!("{} a rallumé ses fenêtres. Quelqu'un revient.", ruins::nom(c)));
        self.sound(Sfx::Sleep, None, 0.8);
        for q in lampadaires(&self.world.gen, c) {
            for _ in 0..26 {
                let r = Vec3::new(self.rng.f() - 0.5, self.rng.f(), self.rng.f() - 0.5);
                self.spark(q.as_dvec3() + DVec3::splat(0.5), r * 2.4, [1.0, 0.76, 0.36], 0.04, 1.6, -0.8, true);
            }
        }
    }
    /// Flânerie de jour, veille autour du puits la nuit.
    pub fn think_veilleur(&mut self, m: &mut Mob) -> Vec3 {
        let to = (self.pl.pos - m.p).as_vec3() * Vec3::new(1.0, 0.0, 1.0);
        let home = DVec3::new(m.home[0] as f64 + 0.5, m.p.y, m.home[2] as f64 + 0.5);
        if to.length() < 4.0 {
            m.goal = m.p;
            m.cool = 1.5;
            m.face(to);
            return Vec3::ZERO;
        }
        let nuit = !(0.26..0.76).contains(&env::tod(self.time));
        if m.cool < 0.0 {
            let a = self.rng.f() * std::f32::consts::TAU;
            let r = if nuit { 3.6 + 1.6 * self.rng.f() } else { 4.0 + 8.0 * self.rng.f() };
            m.goal = home + DVec3::new((a.cos() * r) as f64, 0.0, (a.sin() * r) as f64);
            m.cool = if nuit { 9.0 } else { 4.0 } + 6.0 * self.rng.f();
        }
        let g = ((m.goal - m.p).as_vec3()) * Vec3::new(1.0, 0.0, 1.0);
        if g.length() < 0.7 { return Vec3::ZERO; }
        g.normalize() * 1.45
    }
    pub fn parler(&mut self, i: usize) {
        let (c, m, p) = (self.mobs[i].home, self.mobs[i].var, self.mobs[i].p);
        self.sound(Sfx::Mob(VEILLEUR, 0), Some(p + DVec3::Y * 1.6), 0.8);
        self.mot = self.rng.next();
        self.open = Some(Open::Troc(c, m));
    }
    pub fn restant(&self, c: [i32; 3], m: u8, o: u8) -> u8 {
        let d = env::day(self.time);
        PAR_JOUR - self.meta.troc.iter().find(|t| t.0 == c && t.1 == m && t.2 == o && t.3 == d).map_or(0, |t| t.4)
    }
    pub fn peut_troquer(&self, c: [i32; 3], m: u8, o: u8) -> bool {
        let ((a, n), _) = offres(m)[o as usize];
        self.restant(c, m, o) > 0 && (self.meta.creative || items::count(&self.inv, &|i| i == a) >= n as u32)
    }
    pub fn troquer(&mut self, c: [i32; 3], m: u8, o: u8) -> bool {
        if !self.peut_troquer(c, m, o) { return false; }
        let ((a, n), (b, k)) = offres(m)[o as usize];
        if b >= VOIR_PHARE {
            let Some(t) = self.renseigner(b == VOIR_PHARE) else { self.say("Rien de neuf à marquer dans les parages."); return false };
            self.say(t);
        }
        if !self.meta.creative { items::take(&mut self.inv, &|i| i == a, n as u32); }
        if b < VOIR_PHARE {
            let left = items::give(&mut self.inv, Stack::new(b, k));
            if !left.empty() { self.throw(left); }
        }
        let d = env::day(self.time);
        self.meta.troc.retain(|t| t.3 == d);
        match self.meta.troc.iter_mut().find(|t| t.0 == c && t.1 == m && t.2 == o) { Some(t) => t.4 += 1, None => self.meta.troc.push((c, m, o, d, 1)) }
        self.sound(Sfx::Craft, None, 0.6);
        self.sound(Sfx::Pop, None, 0.4);
        true
    }
    /// Porte sur la carte le lieu inconnu le plus proche.
    fn renseigner(&mut self, phare: bool) -> Option<String> {
        let (x, z) = (self.pl.pos.x as i32, self.pl.pos.z as i32);
        let far = |p: &[i32; 3]| ((p[0] - x) as f32).hypot((p[2] - z) as f32);
        let g = &self.world.gen;
        let m = &self.meta;
        let l: Vec<[i32; 3]> = if phare { ruins::phares(g, x, z, 1400).into_iter().filter(|p| !m.seen.contains(p) && !m.phares.contains(p)).collect() }
            else { ruins::epaves(g, x, z, 3).into_iter().filter(|p| !m.lieux.iter().any(|l| l.0 == *p)).collect() };
        let p = l.into_iter().min_by(|a, b| far(a).total_cmp(&far(b)))?;
        let t = format!("{} marquée sur la carte : {:.0} blocs {}.", if phare { format!("Tour de {}", ruins::nom(p)) } else { "Épave".into() }, far(&p), cap((p[0] - x) as f32, (p[2] - z) as f32));
        if phare { self.meta.seen.push(p); } else { self.meta.lieux.push((p, Lieu::Epave as u8)); }
        self.reveal(p[0], p[2], 2);
        Some(t)
    }
}

impl BagUi {
    pub fn troc(&mut self, ui: &mut Ui, g: &mut Game, c: [i32; 3], m: u8) {
        let (pw, ph) = (270.0, 176.0);
        let (x0, y0) = (((ui.w - pw) / 2.0).floor(), ((ui.h - ph) / 2.0).floor());
        ui.panel(x0, y0, pw, ph);
        ui.text(x0 + 12.0, y0 + 10.0, &format!("{} DE {}", METIERS[m as usize].to_uppercase(), ruins::nom(c).to_uppercase()), BRASS);
        ui.text(x0 + 12.0, y0 + 24.0, &format!("« {} »", paroles(m, g.mot)), CREAM);
        let slot = |ui: &mut Ui, x: f32, y: f32, i: u16, n: u16, a: f32| {
            ui.rect(x, y, 20.0, 20.0, hex(0x27314c, 0.95));
            // les renseignements portent l'image du lieu
            let icon = match i { VOIR_PHARE => FANAL as u32, VOIR_EPAVE => COEUR as u32, i => i as u32 };
            ui.icon(icon, x + 2.0, y + 2.0, 16.0, [1.0, 1.0, 1.0, a]);
            if n > 1 { ui.right(x + 20.0, y + 13.0, &n.to_string(), CREAM); }
        };
        for (o, ((a, n), (b, k))) in offres(m).into_iter().enumerate() {
            let y = y0 + 40.0 + o as f32 * 24.0;
            let ok = g.peut_troquer(c, m, o as u8);
            let al = if ok { 1.0 } else { 0.45 };
            slot(ui, x0 + 12.0, y, a, n, al);
            ui.text(x0 + 37.0, y + 7.0, ">", DIM);
            slot(ui, x0 + 48.0, y, b, k, al);
            let nom = match b { VOIR_PHARE => "Situer un phare".into(), VOIR_EPAVE => "Situer une épave".into(), b => items::name(b) };
            ui.text(x0 + 74.0, y + 2.0, &nom, if ok { CREAM } else { DIM });
            let have = items::count(&g.inv, &|i| i == a);
            ui.text(x0 + 74.0, y + 12.0, &format!("en sac : {have} · reste {}", g.restant(c, m, o as u8)), DIM);
            if ui.button(x0 + pw - 72.0, y + 2.0, 60.0, 16.0, "Échanger", ok) { g.troquer(c, m, o as u8); }
        }
        ui.text(x0 + 12.0, y0 + ph - 13.0, "Chaque échange se renouvelle à l'aube.", DIM);
    }
}
