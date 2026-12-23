//! Touches réassignables. Le jeu ne connaît que les touches d'origine ; la fenêtre traduit
//! ce que la main presse avant de le lui donner.
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use winit::keyboard::{Key, KeyCode as K, NamedKey};

/// (touche d'origine, nom, effet)
pub const ACTIONS: [(K, &str, &str); 18] = [
    (K::KeyW, "Z", "avancer"), (K::KeyS, "S", "reculer"), (K::KeyA, "Q", "aller à gauche"), (K::KeyD, "D", "aller à droite"),
    (K::Space, "Espace", "sauter, monter"), (K::ShiftLeft, "Maj", "s'accroupir, descendre"), (K::ControlLeft, "Ctrl", "courir, nager vite"),
    (K::KeyR, "R", "forme du bloc"), (K::KeyU, "U", "annuler la dernière pose"), (K::KeyG, "G", "jeter"),
    (K::KeyE, "E", "sac et fabrication"), (K::KeyJ, "J", "carnet et carte"), (K::KeyL, "L", "allumer le fanal"), (K::KeyT, "T", "vue extérieure"),
    (K::KeyP, "P", "mode photo"), (K::KeyF, "F", "voler (créatif)"), (K::KeyV, "V", "tenir la barre d'une nef"), (K::KeyC, "C", "amarrer la nef"),
];
/// Une touche déplacée : origine, touche physique, nom sur le clavier.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Lien(pub K, pub K, pub String);

static NOMS: Mutex<Vec<Lien>> = Mutex::new(vec![]);
/// Publie les réglages pour que les aides affichent les bonnes touches.
pub fn publier(l: &[Lien]) {
    if let Ok(mut n) = NOMS.lock() { if *n != l { *n = l.to_vec(); } }
}
/// Nom à l'écran d'une touche d'origine.
pub fn nom(k: K) -> String {
    let lie = NOMS.lock().ok().and_then(|n| n.iter().find(|l| l.0 == k).map(|l| l.2.clone()));
    lie.unwrap_or_else(|| ACTIONS.iter().find(|a| a.0 == k).map_or("?", |a| a.1).to_string())
}
/// Touche pressée -> touche d'origine ; rien si elle a été libérée.
pub fn traduire(l: &[Lien], k: K) -> Option<K> {
    if let Some(l) = l.iter().find(|l| l.1 == k) { return Some(l.0); }
    if l.iter().any(|l| l.0 == k) { None } else { Some(k) }
}
/// Donne une touche à une action ; si elle servait ailleurs, les deux s'échangent.
pub fn lier(l: &mut Vec<Lien>, action: K, touche: K, nom_t: String) {
    let (avant, nom_avant) = l.iter().find(|l| l.0 == action).map_or((action, nom(action)), |l| (l.1, l.2.clone()));
    let autre = traduire(l, touche).filter(|o| *o != action && ACTIONS.iter().any(|a| a.0 == *o));
    l.retain(|l| l.0 != action && Some(l.0) != autre);
    if touche != action { l.push(Lien(action, touche, nom_t)); }
    if let Some(o) = autre.filter(|o| *o != avant) { l.push(Lien(o, avant, nom_avant)); }
    publier(l);
}
/// Touches qui gardent leur rôle.
pub fn fixe(k: K) -> bool {
    matches!(k, K::Escape | K::Enter | K::Backspace | K::F1 | K::F2 | K::F3 | K::F5 | K::F11 | K::Digit1 | K::Digit2 | K::Digit3 | K::Digit4 | K::Digit5 | K::Digit6 | K::Digit7 | K::Digit8 | K::Digit9)
}
/// Nom d'une touche d'après la disposition du clavier.
pub fn libelle(logique: &Key, code: K) -> String {
    match logique {
        Key::Character(s) if !s.trim().is_empty() => s.to_uppercase(),
        Key::Named(n) => match n {
            NamedKey::Space => "Espace".into(), NamedKey::Shift => "Maj".into(), NamedKey::Control => "Ctrl".into(), NamedKey::Alt => "Alt".into(), NamedKey::AltGraph => "AltGr".into(),
            NamedKey::ArrowUp => "Haut".into(), NamedKey::ArrowDown => "Bas".into(), NamedKey::ArrowLeft => "Gauche".into(), NamedKey::ArrowRight => "Droite".into(),
            NamedKey::CapsLock => "Verr".into(), NamedKey::Delete => "Suppr".into(), NamedKey::Insert => "Inser".into(), NamedKey::Home => "Début".into(), NamedKey::End => "Fin".into(),
            NamedKey::PageUp => "Page+".into(), NamedKey::PageDown => "Page-".into(),
            n => format!("{n:?}").chars().take(7).collect(),
        },
        _ => format!("{code:?}").trim_start_matches("Key").chars().take(7).collect(),
    }
}
