//! La truelle : prolonge d'un geste toute la face visée, avec le même bloc et la même forme.
use crate::survie::Sfx;
use crate::blocks::{self, *};
use crate::game::Game;
use crate::items;
use crate::models;
use crate::player::Aabb;
use crate::render::EV;
use glam::{DVec3, IVec3, Vec3};
use std::collections::VecDeque;

/// Blocs posés au plus d'un seul geste.
pub const MAX: usize = 32;
const PAS: f32 = 0.028;

#[derive(Default)]
pub struct Truelle {
    /// cases que le prochain clic remplirait
    pub plan: Vec<IVec3>,
    pub n: IVec3,
    pub s: State,
    file: VecDeque<(IVec3, State)>,
    t: f32,
    rang: u32,
}

impl Game {
    pub fn free_cell(&self, q: IVec3) -> bool {
        if q.y < 1 || q.y >= crate::gen::H - 1 || !replaceable(self.world.get(q.x, q.y, q.z)) { return false; }
        let o = q.as_dvec3();
        let e = Aabb { a: o + DVec3::splat(1e-3), b: o + DVec3::splat(1.0 - 1e-3) };
        !e.hits(&self.pl.aabb()) && !self.mobs.iter().any(|m| e.hits(&m.aabb()))
    }
    /// Calcule le tracé : de proche en proche dans le plan de la face visée.
    fn tracer(&mut self) {
        self.truelle.plan.clear();
        if self.held().id != items::TRUELLE || self.open.is_some() { return; }
        let Some((p, n, s)) = self.aim.as_ref().map(|h| (h.pos, h.n, h.s)) else { return };
        if n == IVec3::ZERO || !matches!(blocks::def(s).kind, Kind::Cube | Kind::Glass | Kind::Leaves | Kind::Phase) || blocks::def(s).hard < 0.0 { return; }
        let b = id(s) as u16;
        let have = if self.meta.creative { MAX } else { (items::count(&self.inv, &|i| i == b) as usize).min(MAX) };
        let (u, v) = if n.y != 0 { (IVec3::X, IVec3::Z) } else if n.x != 0 { (IVec3::Z, IVec3::Y) } else { (IVec3::X, IVec3::Y) };
        // accroupi : une seule rangée, en travers du regard
        let dirs: Vec<IVec3> = if self.pl.sneak > 0.5 {
            let r = if n.y != 0 { let d = self.pl.dir(); if d.x.abs() > d.z.abs() { IVec3::Z } else { IVec3::X } } else { u };
            vec![r, -r]
        } else {
            vec![u, -u, v, -v]
        };
        let (mut seen, mut i) = (vec![p], 0);
        let mut plan = vec![];
        while i < seen.len() && plan.len() < have {
            let q = seen[i];
            i += 1;
            if !self.free_cell(q + n) { continue; }
            plan.push(q + n);
            for d in &dirs {
                let k = q + *d;
                if !seen.contains(&k) && self.world.get(k.x, k.y, k.z) == s { seen.push(k); }
            }
        }
        self.truelle.plan = plan;
        self.truelle.n = n;
        self.truelle.s = s;
    }
    pub fn truelle_step(&mut self, dt: f32) {
        self.tracer();
        self.truelle.t -= dt;
        while self.truelle.t <= 0.0 {
            let Some((q, s)) = self.truelle.file.pop_front() else { self.truelle.t = 0.0; break };
            self.truelle.t += PAS;
            if !self.free_cell(q) { continue; }
            if !self.meta.creative {
                let b = id(s) as u16;
                let Some(k) = self.inv.iter().position(|k| !k.empty() && k.id == b) else { self.truelle.file.clear(); break };
                self.inv[k].take(1);
            }
            let avant = self.world.get(q.x, q.y, q.z);
            self.geste_note(q, avant, s);
            self.put(q, s);
            self.refleter_pose(q, s);
            self.truelle.rang += 1;
            if self.truelle.rang % 2 == 1 {
                self.sound(Sfx::Place(blocks::def(s).snd), Some(q.as_dvec3() + DVec3::splat(0.5)), 0.55);
            }
            let n = self.truelle.n.as_vec3();
            for _ in 0..2 {
                let r = Vec3::new(self.rng.f(), self.rng.f(), self.rng.f());
                let at = q.as_dvec3() + (Vec3::splat(0.5) + (r - 0.5) * 1.05).as_dvec3();
                self.spark(at, n * 0.6 + (r - 0.5) * 0.8, [1.0, 0.72, 0.30], 0.035, 0.45, 0.0, true);
            }
        }
    }
    pub fn truelle_stop(&mut self) { self.truelle.file.clear(); }
    /// Clic droit : engage le tracé.
    pub fn truelle_use(&mut self) {
        if self.truelle.plan.is_empty() {
            if let Some(h) = &self.aim {
                let b = id(h.s) as u16;
                if !self.meta.creative && blocks::def(h.s).solid && items::count(&self.inv, &|i| i == b) == 0 {
                    self.say(format!("Il manque de quoi prolonger : {}.", items::name(b)));
                }
            }
            return;
        }
        let s = self.truelle.s;
        self.truelle.file = std::mem::take(&mut self.truelle.plan).into_iter().map(|q| (q, s)).collect();
        self.truelle.rang = 0;
        self.geste_neuf();
        self.swing = 1.0;
    }
    /// Contour doré de ce qui va être posé.
    pub fn truelle_geo(&self, cam: DVec3, out: &mut Vec<EV>) {
        let t = &self.truelle;
        if t.plan.is_empty() { return; }
        let n = t.n;
        let (u, v) = if n.y != 0 { (IVec3::X, IVec3::Z) } else if n.x != 0 { (IVec3::Z, IVec3::Y) } else { (IVec3::X, IVec3::Y) };
        let k = 0.75 + 0.25 * (self.clock * 5.0).sin();
        let col = [(255.0 * k) as u8, (190.0 * k) as u8, (90.0 * k) as u8, 0];
        let e = 0.012;
        for q in &t.plan {
            let c = (q.as_dvec3() - cam).as_vec3() + 0.5;
            for (d, w) in [(u, v), (-u, v), (v, u), (-v, u)] {
                if t.plan.contains(&(*q + d)) { continue; }
                // arête au ras du mur, puis arête à l'avant
                for side in [-0.49f32, 0.5] {
                    let m = c + d.as_vec3() * 0.5 + n.as_vec3() * side;
                    let h = w.as_vec3().abs() * 0.5 + Vec3::splat(e);
                    models::cuboid(m - h, m + h, col, models::LUM, out);
                }
            }
        }
    }
}
