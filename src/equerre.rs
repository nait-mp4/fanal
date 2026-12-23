//! L'équerre : un bloc qui reflète ce qu'on bâtit autour de lui, d'un côté, de l'autre, ou en croix.
use crate::blocks::{self, *};
use crate::game::Game;
use crate::items;
use crate::models;
use crate::render::EV;
use glam::{DVec3, IVec3, Vec3};

pub const PORTEE: i32 = 24;

/// Image d'un état de bloc dans un miroir perpendiculaire à X (`z` faux) ou à Z.
pub fn refleter(s: State, z: bool) -> State {
    let (i, m) = (id(s), meta(s));
    let q = |r: u8| if z { (6 - r) & 3 } else { (4 - r) & 3 };
    match blocks::def(s).kind {
        Kind::Torch if m & 7 > 0 => state(i, q((m & 7) - 1) + 1),
        Kind::Ladder | Kind::Door | Kind::Bed | Kind::Chest => state(i, m & !0x30 | q(m >> 4 & 3) << 4),
        _ if i == FOURNEAU => state(i, m & !0x30 | q(m >> 4 & 3) << 4),
        _ if i == LENTILLE => {
            let f = (m >> 4 & 7).min(5);
            state(i, m & 0x0F | if f / 2 == if z { 2 } else { 0 } { f ^ 1 } else { f } << 4)
        }
        _ if i == MIROIR => {
            let o = (m >> 4 & 7).min(5);
            state(i, if o < 2 || (o < 4) == z { o ^ 1 } else { o } << 4)
        }
        _ if blocks::def(s).sculpt => state(i, m & !0x18 | q(m >> 3 & 3) << 3),
        _ => s,
    }
}
pub fn actif(i: u8) -> bool {
    matches!(i, COEUR | FOYER | EQUERRE | COEUR_AUBE)
}

impl Game {
    pub fn equerre_put(&mut self, p: IVec3, s: State) {
        let k = [p.x, p.y, p.z];
        if id(s) == EQUERRE {
            if !self.meta.equerres.contains(&k) { self.meta.equerres.push(k); }
        } else if !self.meta.equerres.is_empty() {
            self.meta.equerres.retain(|q| *q != k);
        }
    }
    /// L'équerre la plus proche dont le reflet couvre cette case.
    fn equerre(&self, q: IVec3) -> Option<(IVec3, u8)> {
        let c = self.meta.equerres.iter().map(|k| IVec3::from(*k)).filter(|k| {
            let d = (q - *k).abs();
            d.x <= PORTEE && d.z <= PORTEE && d.y <= PORTEE
        }).min_by_key(|k| (q - *k).length_squared())?;
        let s = self.world.get(c.x, c.y, c.z);
        (id(s) == EQUERRE).then(|| (c, (meta(s) >> 4 & 3).min(2)))
    }
    /// Reflets d'une case et de son contenu.
    pub fn reflets(&self, q: IVec3, s: State) -> Vec<(IVec3, State)> {
        let mut v: Vec<(IVec3, State)> = vec![];
        if actif(id(s)) { return v; }
        let Some((c, mode)) = self.equerre(q) else { return v };
        let x = |(p, s): (IVec3, State)| (IVec3::new(2 * c.x - p.x, p.y, p.z), refleter(s, false));
        let z = |(p, s): (IVec3, State)| (IVec3::new(p.x, p.y, 2 * c.z - p.z), refleter(s, true));
        let o = (q, s);
        for r in match mode { 0 => vec![x(o)], 1 => vec![z(o)], _ => vec![x(o), z(o), x(z(o))] } {
            if r.0 != q && r.0 != c && !v.iter().any(|k| k.0 == r.0) { v.push(r); }
        }
        v
    }
    /// Ce bloc tiendrait-il là ?
    fn tient(&self, q: IVec3, s: State) -> bool {
        if !self.free_cell(q) { return false; }
        let low = self.world.get(q.x, q.y - 1, q.z);
        match blocks::def(s).kind {
            Kind::Door => blocks::def(low).solid && self.free_cell(q + IVec3::Y),
            Kind::Cross | Kind::Crop => blocks::opaque(flat(), low),
            Kind::Torch if meta(s) & 7 == 0 => blocks::def(low).solid,
            Kind::Torch | Kind::Ladder => {
                let r = if blocks::def(s).kind == Kind::Torch { (meta(s) & 7) - 1 } else { meta(s) >> 4 & 3 };
                let d = [IVec3::NEG_Z, IVec3::X, IVec3::Z, IVec3::NEG_X][r as usize & 3];
                let m = q + d;
                blocks::def(self.world.get(m.x, m.y, m.z)).solid
            }
            _ => true,
        }
    }
    /// Pose les reflets d'un bloc qui vient d'être posé.
    pub fn refleter_pose(&mut self, q: IVec3, s: State) {
        if self.meta.equerres.is_empty() { return; }
        for (p, r) in self.reflets(q, s) {
            if !self.tient(p, r) { continue; }
            let b = id(r) as u16;
            if !self.meta.creative {
                // la pile en main d'abord, le reste du sac ensuite
                let k = if self.held().id == b { Some(self.sel) } else { self.inv.iter().position(|k| !k.empty() && k.id == b) };
                let Some(k) = k else {
                    self.say(format!("Il manque de quoi refléter : {}.", items::name(b)));
                    return;
                };
                self.inv[k].take(1);
            }
            let avant = self.world.get(p.x, p.y, p.z);
            self.geste_note(p, avant, r);
            self.put(p, r);
            self.flag(crate::carnet::REFLET);
            if id(r) == PORTE { self.put(p + IVec3::Y, r | 0x100); }
            self.eclats(p);
        }
    }
    /// Casse aussi les reflets, s'ils sont faits du même bloc façonné.
    pub fn refleter_casse(&mut self, q: IVec3, s: State) {
        // un coffre ou un fourneau garde ses affaires : on ne casse que celui qu'on vise
        if self.meta.equerres.is_empty() || !crate::nef::crafted(s) || matches!(id(s), COFFRE | FOURNEAU) { return; }
        for (p, _) in self.reflets(q, s) {
            let r = self.world.get(p.x, p.y, p.z);
            if id(r) == id(s) { self.break_block(p, r); self.eclats(p); }
        }
    }
    fn eclats(&mut self, p: IVec3) {
        for _ in 0..5 {
            let r = Vec3::new(self.rng.f(), self.rng.f(), self.rng.f());
            self.spark(p.as_dvec3() + (Vec3::splat(0.5) + (r - 0.5) * 1.1).as_dvec3(), (r - 0.5) * 1.2, [0.55, 0.85, 1.0], 0.035, 0.5, 0.0, true);
        }
    }
    /// Plans de symétrie en pointillés et contour des blocs à venir.
    pub fn equerre_geo(&self, cam: DVec3, out: &mut Vec<EV>) {
        if self.meta.equerres.is_empty() { return; }
        let k = 0.7 + 0.3 * (self.clock * 3.0).sin();
        let col = [(110.0 * k) as u8, (190.0 * k) as u8, (255.0 * k) as u8, 0];
        let bati = !self.held().empty() && (self.held().id < 256 || self.held().id == items::TRUELLE);
        let moi = self.pl.pos.floor().as_ivec3();
        if let (Some((c, mode)), true) = (self.equerre(moi), bati) {
            let o = (c.as_dvec3() + DVec3::splat(0.5) - cam).as_vec3();
            for (on, d) in [(mode != 1, Vec3::Z), (mode != 0, Vec3::X)] {
                if !on { continue; }
                for i in -PORTEE..=PORTEE {
                    if i == 0 { continue; }
                    let f = 1.0 - i.abs() as f32 / (PORTEE + 2) as f32;
                    for y in [0.0f32, 3.0, 6.0] {
                        let r = d * 0.14 + Vec3::splat(0.012);
                        let m = o + d * i as f32 + Vec3::Y * y;
                        models::cuboid(m - r, m + r, col.map(|v| (v as f32 * f * (1.0 - y * 0.10)) as u8), models::LUM, out);
                    }
                }
            }
            // colonne au-dessus de l'équerre
            models::cuboid(o + Vec3::new(-0.012, 0.5, -0.012), o + Vec3::new(0.012, 7.0, 0.012), col, models::LUM, out);
        }
        let mut cases = vec![];
        if !self.truelle.plan.is_empty() {
            for q in &self.truelle.plan { cases.extend(self.reflets(*q, self.truelle.s)); }
        } else if let Some(h) = &self.aim {
            if let Some((q, s)) = self.placement(h.pos, h.s, h.at, h.n) { cases = self.reflets(q, s); }
        }
        for (q, s) in cases {
            if !self.tient(q, s) { continue; }
            let c = (q.as_dvec3() + DVec3::splat(0.5) - cam).as_vec3();
            for a in 0..3 {
                let (u, v, w) = ([Vec3::X, Vec3::Y, Vec3::Z][a], [Vec3::Y, Vec3::Z, Vec3::X][a], [Vec3::Z, Vec3::X, Vec3::Y][a]);
                for (i, j) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let m = c + v * i * 0.49 + w * j * 0.49;
                    let r = u * 0.49 + Vec3::splat(0.010);
                    models::cuboid(m - r, m + r, col, models::LUM, out);
                }
            }
        }
    }
}
