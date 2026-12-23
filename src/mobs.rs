//! Créatures (version suivante).
use crate::game::Game;
use glam::{DVec3, IVec3};
impl Game {
    pub fn threat_near(&self, _p: DVec3) -> bool {
        false
    }
    pub fn night_over(&mut self) {}
    pub fn activate_heart(&mut self, _p: IVec3) -> bool {
        false
    }
}
