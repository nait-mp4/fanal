//! Scénarios de test joués par le robot, dans un dossier de mondes jetable.
use crate::app::Screen;
use crate::blocks::*;
use crate::game::{list_worlds, Game};
use crate::items::Stack;
use crate::tools::Bot;
use glam::{DVec3, IVec3};
use winit::keyboard::KeyCode as K;

pub fn run(b: &mut Bot, name: &str) {
    if std::env::var("FANAL_MONDES").is_err() {
        println!("définir FANAL_MONDES vers un dossier jetable");
        b.fail = 1;
        return;
    }
    b.a.set.radius = 5;
    match name {
        "base" => base(b),
        _ => {
            println!("scénario inconnu");
            b.fail = 1;
        }
    }
}
fn c(p: IVec3) -> DVec3 {
    p.as_dvec3() + DVec3::splat(0.5)
}
/// Aplanit une petite aire de jeu autour du joueur, pour des mesures fiables.
fn arena(b: &mut Bot, r: i32) -> IVec3 {
    let g = b.g();
    let p = g.pl.pos.floor().as_ivec3();
    for z in -r..=r {
        for x in -r..=r {
            for y in 0..7 {
                g.world.set(p.x + x, p.y + y, p.z + z, 0);
            }
            g.world.set(p.x + x, p.y - 1, p.z + z, HERBE as u16);
            g.world.set(p.x + x, p.y - 2, p.z + z, TERRE as u16);
        }
    }
    g.pl.pos = DVec3::new(p.x as f64 + 0.5, p.y as f64 + 0.01, p.z as f64 + 0.5);
    g.pl.prev = g.pl.pos;
    b.hold(&[], 0.4);
    p
}

fn base(b: &mut Bot) {
    let g = Game::create("Essai de base", "fanal", true, 5);
    b.a.play(g);
    b.load();
    let ready = b.g().ready;
    b.check("le monde se charge", ready);
    let p = arena(b, 7);

    // marche, saut, collisions
    b.g().pl.yaw = 0.0;
    b.g().pl.pitch = 0.0;
    b.hold(&[K::KeyW], 1.0);
    let d = b.g().pl.pos.z - (p.z as f64 + 0.5);
    b.check(&format!("avance de {:.2} blocs en 1 s", -d), (-5.0..-3.5).contains(&d));
    let g = b.g();
    let w = g.pl.pos.floor().as_ivec3() + IVec3::new(0, 0, -2);
    for x in -2..=2 {
        for y in 0..3 {
            g.world.set(w.x + x, w.y + y, w.z, ROCHE as u16);
        }
    }
    b.hold(&[K::KeyW, K::ControlLeft], 1.0);
    let z = b.g().pl.pos.z;
    b.check(&format!("le mur arrête le joueur (écart {:.4})", z - 0.3 - (w.z as f64 + 1.0)), (z - 0.3 - (w.z as f64 + 1.0)).abs() < 0.002);
    let y0 = b.g().pl.pos.y;
    let mut top = y0;
    b.press(K::Space);
    for _ in 0..40 {
        b.hold(&[], 0.017);
        top = top.max(b.g().pl.pos.y);
    }
    b.check(&format!("saut de {:.2} blocs", top - y0), (1.15..1.45).contains(&(top - y0)));

    // casser et poser avec précision
    b.look_at(c(w + IVec3::Y));
    b.hold(&[], 0.05);
    b.mouse(true, 0.05);
    let s = b.g().world.get(w.x, w.y + 1, w.z);
    b.check("le bloc visé est cassé", s == 0);
    b.g().inv[0] = Stack::new(PL_AUBIER as u16, 64);
    b.press(K::Digit1);
    b.look_at(c(w) + DVec3::new(0.0, 0.5, 0.2));
    b.hold(&[], 0.05);
    b.mouse(false, 0.03);
    let s = b.g().world.get(w.x, w.y + 1, w.z);
    b.check("une planche est posée au même endroit", id(s) == PL_AUBIER);
    // forme : escalier
    b.press(K::KeyR);
    b.press(K::KeyR);
    let shape_ok = b.g().shape == 2;
    b.check("R choisit l'escalier", shape_ok);
    let q = b.g().pl.pos.floor().as_ivec3() + IVec3::new(2, -1, 0);
    b.look_at(c(q) + DVec3::new(0.0, 0.5, 0.0));
    b.hold(&[], 0.05);
    b.mouse(false, 0.03);
    let st = b.g().world.get(q.x, q.y + 1, q.z);
    b.check(&format!("un escalier est posé (état {st:#x})"), id(st) == PL_AUBIER && shape(st).0 == 2);

    // lumière d'une lanterne
    let l = p + IVec3::new(-3, 0, 3);
    b.g().world.set(l.x, l.y, l.z, LANTERNE as u16);
    b.hold(&[], 0.05);
    let (a, e) = (b.g().world.block_light(l.x + 1, l.y, l.z), b.g().world.block_light(l.x + 5, l.y, l.z));
    b.check(&format!("la lanterne éclaire ({a} à 1 bloc, {e} à 5)"), a == 14 && e == 10);
    b.g().world.set(l.x, l.y, l.z, LANTERNE as u16 | 0x100);
    b.hold(&[], 0.05);
    let a = b.g().world.block_light(l.x + 1, l.y, l.z);
    b.check("éteinte, elle n'éclaire plus", a == 0);

    // sauvegarde, retour au menu, rechargement
    let pos = b.g().pl.pos;
    b.press(K::Escape);
    let paused = b.a.screen == Screen::Pause;
    b.check("Échap ouvre la pause", paused);
    b.g().save();
    b.a.game = None;
    let (dir, m) = list_worlds().into_iter().find(|w| w.1.name == "Essai de base").expect("monde listé");
    let g = Game::open(Some(dir), m, 5);
    b.a.play(g);
    b.load();
    let s = b.g().world.get(q.x, q.y + 1, q.z);
    b.check("l'escalier a survécu au rechargement", s == st);
    let s = b.g().world.get(w.x, w.y + 1, w.z);
    b.check("la planche a survécu au rechargement", id(s) == PL_AUBIER);
    let d = (b.g().pl.pos - pos).length();
    b.check(&format!("le joueur reprend sa place (écart {d:.3})"), d < 0.1);
}
