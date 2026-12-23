//! État des entrées, alimenté par la fenêtre ou par un scénario de test.
use std::collections::HashSet;
use winit::keyboard::KeyCode;

#[derive(Default)]
pub struct Input {
    pub held: HashSet<KeyCode>,
    pub pressed: Vec<KeyCode>,
    pub text: String,
    /// déplacement brut de la souris (vue)
    pub look: (f32, f32),
    pub mouse: (f32, f32),
    pub lmb: bool,
    pub rmb: bool,
    pub lmb_p: bool,
    pub rmb_p: bool,
    pub mmb_p: bool,
    pub wheel: f32,
    /// dernière touche physique pressée et son nom, pour les réglages
    pub brute: Option<(KeyCode, String)>,
}
impl Input {
    pub fn down(&self, k: KeyCode) -> bool {
        self.held.contains(&k)
    }
    pub fn hit(&self, k: KeyCode) -> bool {
        self.pressed.contains(&k)
    }
    /// Oublie les impulsions d'une image, garde les touches tenues.
    pub fn end(&mut self) {
        self.pressed.clear();
        self.text.clear();
        self.look = (0.0, 0.0);
        self.lmb_p = false;
        self.rmb_p = false;
        self.mmb_p = false;
        self.wheel = 0.0;
        self.brute = None;
    }
    pub fn release_all(&mut self) {
        self.held.clear();
        self.lmb = false;
        self.rmb = false;
        self.end();
    }
}
