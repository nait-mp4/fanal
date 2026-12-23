//! Annuler la dernière pose : le geste entier revient au sac, reflets et truelle compris.
use crate::blocks::*;
use crate::game::Game;
use crate::items::{self, Stack};
use crate::survie::Sfx;
use glam::{DVec3, IVec3};

const MEMOIRE: usize = 40;
const LOIN: f64 = 48.0;
/// Un geste : (case, ce qu'il y avait, ce qui a été posé).
pub type Geste = Vec<(IVec3, State, State)>;

impl Game {
    pub fn geste_neuf(&mut self) {
        if self.gestes.last().map_or(false, |g| g.is_empty()) { return; }
        if self.gestes.len() >= MEMOIRE { self.gestes.remove(0); }
        self.gestes.push(vec![]);
    }
    pub fn geste_note(&mut self, p: IVec3, avant: State, s: State) {
        if let Some(g) = self.gestes.last_mut() { g.push((p, avant, s)); }
    }
    pub fn annuler(&mut self) {
        self.truelle_stop();
        while let Some(g) = self.gestes.pop() {
            let mut n = 0;
            for (p, avant, s) in g.into_iter().rev() {
                // ce qui a changé depuis, ou qui a servi, reste en place
                if id(self.world.get(p.x, p.y, p.z)) != id(s) || crate::equerre::actif(id(s)) && id(s) != EQUERRE || matches!(id(s), COFFRE | FOURNEAU | COUCHE) { continue; }
                if (p.as_dvec3() - self.pl.pos).length() > LOIN { continue; }
                self.chips(p, s, 6, None);
                self.put(p, avant);
                if id(s) == PORTE { self.put(p + IVec3::Y, 0); }
                if !self.meta.creative {
                    let reste = items::give(&mut self.inv, Stack::new(id(s) as u16, 1));
                    self.spill(self.pl.pos + DVec3::Y, reste);
                }
                n += 1;
            }
            if n > 0 {
                self.sound(Sfx::Pop, None, 0.8);
                self.say(if n == 1 { "Pose annulée.".to_string() } else { format!("Pose annulée : {n} blocs repris.") });
                return;
            }
        }
        self.say("Rien à annuler.");
    }
}
