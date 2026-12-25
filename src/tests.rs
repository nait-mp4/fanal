//! Scénarios de test joués par le robot, dans un dossier de mondes jetable.
use crate::app::Screen;
use crate::blocks::*;
use crate::game::{list_worlds, Game};
use crate::input::Input;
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
        "survie" => survie(b),
        "betes" => betes(b),
        "phare" => phare(b),
        "nef" => nef(b),
        "temps" => temps(b),
        "carnet" => carnet(b),
        "levi" => levi(b),
        "partie" => partie(b),
        "grotte" => grotte(b),
        "batir" => batir(b),
        "rayon" => rayon(b),
        "hameau" => hameau(b),
        "mer" => mer(b),
        "photo" => photo(b),
        "equerre" => equerre(b),
        "chant" => chant(b),
        "gobe" => gobe(b),
        "celeste" => celeste(b),
        "anciens" => anciens(b),
        "touches" => touches(b),
        "vitrail" => vitrail(b),
        n if n.starts_with("singe") => singe(b, n[5..].parse().unwrap_or(1)),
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

/// Première journée : récolte à mains nues, outils, fourneau, coffre, nourriture, encre, sommeil, mort.
fn survie(b: &mut Bot) {
    use crate::items::{self as it, count};
    use crate::survie::Open;
    let g = Game::create("Essai survie", "fanal", false, 5);
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.g().mobs.clear();
    let vide = b.g().inv.iter().all(|s| s.empty());
    b.check("on part les mains vides", vide);
    let p = arena(b, 9);
    // un tronc à portée, cassé à la main
    let t = p + IVec3::new(0, 1, -2);
    for i in 0..4 {
        b.g().world.set(t.x + i, t.y, t.z, TRONC_AUBIER as u16);
    }
    for i in 0..4 {
        b.look_at(c(t + IVec3::new(i, 0, 0)));
        b.mouse(true, 3.2);
    }
    b.hold(&[K::KeyW], 0.6);
    b.look_at(c(t));
    b.hold(&[K::KeyW], 0.7);
    b.hold(&[], 0.8);
    let n = count(&b.g().inv, &|i| i == TRONC_AUBIER as u16);
    b.check(&format!("troncs récoltés à la main et ramassés : {n}/4"), n == 4);
    let mk = |b: &mut Bot, out: u16, times: usize, bench: bool| -> bool {
        let r = it::recipes().iter().find(|r| r.out.id == out).unwrap();
        let g = b.g();
        (0..times).all(|_| {
            if r.bench && !bench || !it::can_craft(&g.inv, r) {
                return false;
            }
            let s = it::craft(&mut g.inv, r);
            it::give(&mut g.inv, s).empty()
        })
    };
    let ok = mk(b, PL_AUBIER as u16, 4, false) && mk(b, it::BATON, 1, false) && mk(b, ETABLI as u16, 1, false) && mk(b, it::tool_id(0, 0), 1, false);
    b.check("planches, bâtons, établi, pioche en bois", ok);
    let bench_only = !mk(b, it::tool_id(1, 0), 1, false);
    b.check("la pioche en pierre demande un établi", bench_only);
    // la pioche va dans la main, casse la roche plus vite et la récolte
    let i = b.g().inv.iter().position(|s| s.id == it::tool_id(0, 0)).unwrap();
    b.g().inv.swap(0, i);
    b.press(K::Digit1);
    let me = b.g().pl.pos.floor().as_ivec3();
    let r = me + IVec3::new(0, 1, -2);
    let mut time = vec![];
    for k in 0..12 {
        b.g().world.set(r.x, r.y, r.z, ROCHE as u16);
        b.look_at(c(r));
        let mut f = 0;
        let mut i = Input { lmb: true, lmb_p: true, ..Default::default() };
        while b.g().world.get(r.x, r.y, r.z) != 0 && f < 600 {
            b.tick(&mut i);
            f += 1;
        }
        b.tick(&mut Input::default());
        if k == 0 { time.push(f as f32 / 60.0); }
    }
    b.hold(&[K::KeyW], 0.6);
    b.hold(&[], 0.8);
    let n = count(&b.g().inv, &|i| i == MOELLON as u16);
    b.check(&format!("12 roches minées ({:.1} s pièce), {n} moellons", time[0]), n >= 11 && time[0] < 2.5);
    let used = b.g().inv[0].d;
    b.check(&format!("la pioche s'use ({used})"), used == 12);
    let ok = mk(b, it::tool_id(1, 0), 1, true) && mk(b, FOURNEAU as u16, 1, true);
    b.check("pioche en pierre et fourneau à l'établi", ok);
    // fourneau
    let f = b.g().pl.pos.floor().as_ivec3() + IVec3::new(2, 0, 0);
    b.g().world.set(f.x, f.y, f.z, FOURNEAU as u16);
    b.hold(&[], 0.1);
    b.look_at(c(f));
    b.hold(&[], 0.05);
    b.mouse(false, 0.03);
    let o = b.g().open;
    b.check("clic droit ouvre le fourneau", o == Some(Open::Furnace(f)));
    let fu = b.g().furnaces.get_mut(&(f.x, f.y, f.z)).unwrap();
    fu.s = [Stack::new(it::CUIVRE_BRUT, 2), Stack::new(it::HOUILLE, 1), Stack::default()];
    b.press(K::KeyE);
    b.hold(&[], 12.5);
    let fu = b.g().furnaces[&(f.x, f.y, f.z)].clone();
    let lit = meta(b.g().world.get(f.x, f.y, f.z)) & 8 != 0;
    b.check(&format!("2 cuivres fondus en 12 s ({:?}), foyer allumé : {lit}", fu.s[2]), fu.s[2] == Stack::new(it::L_CUIVRE, 2) && lit);
    // nourriture
    b.g().food = 10.0;
    b.g().inv[1] = Stack::new(it::PAIN, 2);
    b.press(K::Digit2);
    b.g().pl.pitch = 1.2;
    b.mouse(false, 1.3);
    let fd = b.g().food;
    b.check(&format!("manger du pain : faim {fd:.1}"), fd > 15.0);
    // chute
    b.g().hp = 20.0;
    b.g().pl.pos.y += 9.0;
    b.g().pl.prev = b.g().pl.pos;
    b.g().pl.peak = b.g().pl.pos.y;
    b.hold(&[], 1.6);
    let hp = b.g().hp;
    b.check(&format!("chute de 9 blocs : santé {hp}"), (13.0..=15.0).contains(&hp));
    // encre : blesse à découvert, une torche protège
    b.g().world.set(f.x, f.y, f.z, 0);
    b.g().hp = 20.0;
    b.g().time = env_time(1, 23.0);
    let lvl = crate::env::ink(b.g().time).0;
    let y = b.g().pl.pos.y;
    b.hold(&[], 9.0);
    let hp = b.g().hp;
    b.check(&format!("encre (niveau {lvl:.0}, joueur {y:.0}) : santé {hp}"), (y as f32) < lvl && hp < 19.0);
    let q = b.g().pl.pos.floor().as_ivec3() + IVec3::new(1, 0, 1);
    b.g().world.set(q.x, q.y, q.z, TORCHE as u16);
    b.g().hp = 15.0;
    b.g().food = 10.0;
    b.hold(&[], 8.0);
    let hp = b.g().hp;
    b.check(&format!("près d'une torche, l'encre ne blesse plus ({hp})"), hp >= 15.0);
    // dormir
    let q = b.g().pl.pos.floor().as_ivec3() + IVec3::new(-1, 0, 0);
    b.g().world.set(q.x, q.y, q.z, COUCHE as u16);
    b.hold(&[], 0.1);
    b.look_at(c(q) - DVec3::Y * 0.3);
    b.hold(&[], 0.05);
    b.mouse(false, 0.03);
    b.hold(&[], 3.4);
    let (d, t) = (crate::env::day(b.g().time), crate::env::tod(b.g().time));
    b.check(&format!("dormir mène au matin (jour {d}, {:.1} h)", t * 24.0), d == 2 && (0.25..0.30).contains(&t));
    // mort et renaissance, affaires au sol
    let n0 = b.g().inv.iter().filter(|s| !s.empty()).count();
    b.g().hurt(99.0, None, "essai");
    b.hold(&[], 0.5);
    let (e, dr) = (b.g().inv.iter().all(|s| s.empty()), b.g().drops.len());
    b.check(&format!("à la mort, {dr} piles tombent au sol ({n0} portées)"), e && dr >= n0);
    let s = (b.h as f32 / 270.0).min(b.w as f32 / 440.0).floor().max(1.0);
    b.click_ui((b.w as f32 / s / 2.0).round(), b.h as f32 / s * 0.6 + 8.0);
    b.load();
    let hp = b.g().hp;
    b.check("« Rallumer » fait renaître", hp > 19.0);
    // coffre : contenu conservé après rechargement
    let q = b.g().pl.pos.floor().as_ivec3() + IVec3::new(0, 0, 2);
    b.g().world.set(q.x, q.y, q.z, COFFRE as u16);
    b.g().chests.insert((q.x, q.y, q.z), vec![Stack::new(it::ECLAT, 7); 27]);
    b.g().save();
    b.a.game = None;
    let (dir, m) = list_worlds().into_iter().find(|w| w.1.name == "Essai survie").unwrap();
    b.a.play(Game::open(Some(dir), m, 5));
    b.load();
    let ok = b.g().chests.get(&(q.x, q.y, q.z)).map_or(false, |c| c[26] == Stack::new(it::ECLAT, 7)) && id(b.g().world.get(q.x, q.y, q.z)) == COFFRE;
    b.check("le coffre garde son contenu après rechargement", ok);
    // eau : une source s'écoule puis se retire
    let p = arena(b, 9);
    let q = p + IVec3::new(4, 0, 0);
    b.g().put(q, EAU as u16);
    b.hold(&[], 2.5);
    let w = b.g().world.get(q.x + 3, q.y, q.z);
    b.check(&format!("l'eau s'étale (niveau {} à 3 blocs)", meta(w)), id(w) == EAU && meta(w) == 3);
    b.g().put(q, 0);
    b.hold(&[], 4.0);
    let w = b.g().world.get(q.x + 3, q.y, q.z);
    b.check("sans source, elle se retire", w == 0);
}
/// Créatures : apparition, fuite, chasse, lumière, combat, apprivoisement, tenue en temps.
fn betes(b: &mut Bot) {
    use crate::items as it;
    use crate::mobs::{self, *};
    let g = Game::create("Essai bêtes", "fanal", false, 5);
    b.a.play(g);
    b.load();
    b.hold(&[], 1.0);
    let n = b.g().count(|k| k <= ECHASSIER);
    b.check(&format!("la région est peuplée au départ ({n} bêtes)"), n >= 4);
    b.g().no_spawn = true;
    b.g().mobs.clear();
    let p = arena(b, 14);
    let at = |x: i32, z: i32| (p + IVec3::new(x, 0, z)).as_dvec3() + DVec3::new(0.5, 0.02, 0.5);
    b.g().time = env_time(1, 11.0);
    // apprivoiser
    b.g().spawn(MOUTELLE, at(0, -2));
    b.g().inv[0] = Stack::new(it::BAIES, 5);
    b.press(K::Digit1);
    b.hold(&[], 0.3);
    let q = b.g().mobs[0].p + DVec3::Y * 0.6;
    b.look_at(q);
    b.mouse(false, 0.03);
    let (t, n) = (b.g().mobs[0].tame, b.g().inv[0].n);
    b.check(&format!("offrir des baies apprivoise la moutelle (reste {n})"), t && n == 4);
    b.g().mobs.clear();
    // combat contre une moutelle sauvage : fuite, mort, butin
    b.g().spawn(MOUTELLE, at(0, -2)).size = 1.0;
    b.g().inv[0] = Stack::new(it::tool_id(1, 3), 1);
    b.hold(&[], 0.6);
    let q = b.g().mobs[0].p + DVec3::Y * 0.6;
    b.look_at(q);
    b.mouse(true, 0.03);
    let (hp, st) = (b.g().mobs[0].hp, b.g().mobs[0].st);
    b.check(&format!("un coup d'épée en pierre la blesse et elle fuit (santé {hp:.1})"), hp < 4.0 && st == St::Flee);
    b.hold(&[], 1.5);
    let d = (b.g().mobs[0].p - b.g().pl.pos).length();
    b.check(&format!("elle s'est éloignée à {d:.1} blocs"), d > 5.0);
    b.g().mobs[0].hp = 0.1;
    b.g().mobs[0].st = St::Idle;
    b.g().mobs[0].p = at(0, -2);
    b.hold(&[], 0.6);
    let q = b.g().mobs[0].p + DVec3::Y * 0.6;
    b.look_at(q);
    b.g().mobs[0].vel = glam::Vec3::ZERO;
    b.mouse(true, 0.03);
    b.hold(&[], 1.0);
    let (alive, dr) = (b.g().mobs.len(), b.g().drops.len() + it::count(&b.g().inv, &|i| i == it::VIANDE) as usize);
    b.check(&format!("elle laisse un butin ({dr})"), alive == 0 && dr >= 1);
    // rôdeur : chasse dans le noir
    b.g().time = env_time(1, 23.0);
    b.g().hp = 20.0;
    b.g().pl.pos = at(0, 0);
    b.g().pl.prev = at(0, 0);
    let t = p + IVec3::new(0, 1, 0);
    b.g().spawn(RODEUR, at(0, -11));
    let mut hit = 99.0;
    for i in 0..60 {
        b.g().ink_t = 0.0;
        b.hold(&[], 0.1);
        if b.g().hp < 17.0 { hit = i as f32 * 0.1; break; }
    }
    b.check(&format!("dans le noir, le rôdeur attaque après {hit:.1} s"), hit < 6.0);
    // rôdeur : la lumière le tient à distance puis le consume
    b.g().mobs.clear();
    b.g().hp = 20.0;
    for (x, z) in [(2, 0), (-2, 0), (0, 2), (0, -2)] { b.g().world.set(t.x + x, p.y, t.z + z, TORCHE as u16); }
    b.hold(&[], 0.3);
    b.g().pl.pos = at(0, 0);
    b.g().spawn(RODEUR, at(0, -11));
    b.hold(&[], 5.0);
    let me = b.g().pl.pos;
    let (hp, d) = (b.g().hp, b.g().mobs.first().map_or(99.0, |m| (m.p - me).length()));
    b.check(&format!("quatre torches le tiennent à {d:.1} blocs (santé {hp})"), hp >= 19.0 && d > 3.5);
    // souffleur : éteint les torches
    b.g().mobs.clear();
    b.g().spawn(SOUFFLEUR, at(5, 5) + DVec3::Y * 2.0);
    b.hold(&[], 9.0);
    let left = [(2, 0), (-2, 0), (0, 2), (0, -2)].iter().filter(|(x, z)| id(b.g().world.get(t.x + x, p.y, t.z + z)) == TORCHE).count();
    b.check(&format!("le souffleur éteint des torches (reste {left}/4)"), left < 4);
    // carapier : se sonne contre un mur
    b.g().mobs.clear();
    b.g().hp = 20.0;
    b.g().pl.pos = at(0, 0);
    b.g().pl.prev = at(0, 0);
    for x in -14..=14 { for y in 0..3 { b.g().world.set(p.x + x, p.y + y, p.z + 4, ROCHE as u16); } }
    b.g().spawn(CARAPIER, at(0, -7)).yaw = std::f32::consts::PI;
    let mut seen = [false; 3];
    for i in 0..70 {
        if i == 24 { b.g().pl.pos = at(6, 0); b.g().pl.prev = at(6, 0); }
        b.hold(&[], 0.1);
        for m in &b.g().mobs { seen[0] |= m.st == St::Wind; seen[1] |= m.st == St::Charge; seen[2] |= m.st == St::Stun; }
    }
    b.check(&format!("carapier : arme, charge, se sonne {seen:?}"), seen[0] && seen[1]);
    // jour : les bêtes d'encre fondent
    b.g().mobs.clear();
    b.g().time = env_time(2, 9.0);
    b.g().spawn(RODEUR, at(8, -8));
    b.hold(&[], 5.0);
    let n = b.g().count(mobs::hostile);
    b.check("au jour, le rôdeur fond", n == 0);
    // nuit normale : apparition de créatures hostiles
    b.g().time = env_time(1, 22.5);
    b.g().no_spawn = false;
    b.hold(&[], 25.0);
    let n = b.g().count(mobs::hostile);
    b.check(&format!("la nuit, elles sortent de l'encre ({n})"), (1..=9).contains(&n));
}
/// Mécanique maîtresse : escalier de pierre de veille, foyer, reflux de l'encre, voyage, caveau d'ombre.
fn phare(b: &mut Bot) {
    use crate::items as it;
    use crate::ruins;
    use crate::survie::Open;
    let g = Game::create("Essai phare", "fanal", false, 5);
    b.a.play(g);
    b.g().no_spawn = true;
    b.load();
    b.g().mobs.clear();
    let f = ruins::first(&b.g().world.gen);
    let s = b.g().pl.pos;
    let d = (f[0] as f64 - s.x).hypot(f[2] as f64 - s.z);
    b.check(&format!("le premier phare est à {d:.0} blocs du départ"), (60.0..150.0).contains(&d));
    b.g().time = env_time(1, 9.0);
    let c = DVec3::new(f[0] as f64 + 0.5, f[1] as f64, f[2] as f64 + 0.5);
    let go = |b: &mut Bot, p: DVec3| {
        b.g().pl.pos = p;
        b.g().pl.prev = p;
        b.g().pl.vel = glam::Vec3::ZERO;
        b.g().pl.peak = p.y;
    };
    go(b, c + DVec3::new(3.0, 1.05, -0.8));
    b.load();
    // coffre du pied : le fanal
    let mut chest = None;
    for z in -4..=4 { for x in -4..=4 { if id(b.g().world.get(f[0] + x, f[1] + 1, f[2] + z)) == COFFRE { chest = Some(IVec3::new(f[0] + x, f[1] + 1, f[2] + z)); } } }
    let has = chest.map_or(false, |q| { let s = b.g().world.get(q.x, q.y, q.z); b.g().fill_chest(q, s); b.g().chests[&(q.x, q.y, q.z)].iter().any(|s| s.id == it::FANAL) });
    b.check("un fanal attend dans le coffre du pied", has);
    // gravit l'escalier en suivant l'hélice ; renvoie l'altitude atteinte
    let climb = |b: &mut Bot| -> f64 {
        let mut best = 0.0f64;
        let mut a = 0.10f32;
        let mut stuck = 0;
        while a < 13.2 && stuck < 90 {
            let t = a / 13.0 * 2.0 * std::f32::consts::TAU * 0.5 * 2.0;
            let t = t * 1.0;
            let p = c + DVec3::new((t.cos() * 3.1) as f64, 0.0, (t.sin() * 3.1) as f64);
            let me = b.g().pl.pos;
            let v = DVec3::new(p.x - me.x, 0.0, p.z - me.z);
            if v.length() < 0.55 { a += 0.25; stuck = 0; continue; }
            b.g().pl.yaw = (-v.x).atan2(-v.z) as f32;
            let before = b.g().pl.pos;
            b.hold(&[K::KeyW], 0.05);
            if (b.g().pl.pos - before).length() < 0.08 { b.hold(&[K::KeyW, K::Space], 0.12); }
            stuck += 1;
            best = best.max(b.g().pl.pos.y - c.y);
            if b.g().pl.pos.y > c.y + ruins::HAUT as f64 + 0.9 { break; }
        }
        best
    };
    let h = climb(b);
    b.check(&format!("sans lumière, les marches manquent (monté de {h:.1})"), h < 8.0);
    go(b, c + DVec3::new(3.0, 1.05, -0.8));
    b.g().equipped[1] = Stack::new(it::FANAL, 1);
    b.g().lit = true;
    b.hold(&[], 0.4);
    let h = climb(b);
    b.check(&format!("fanal en main, elles se composent (monté de {h:.1} sur {})", ruins::HAUT), h > ruins::HAUT as f64 * 0.9);
    // rallumer
    let y = ruins::foyer(f);
    let q = IVec3::new(y[0], y[1], y[2]);
    go(b, c + DVec3::new(0.0, ruins::HAUT as f64 + 1.05, 2.4));
    b.hold(&[], 0.4);
    b.look_at(c_of(q));
    b.hold(&[], 0.05);
    b.mouse(false, 0.03);
    let off = meta(b.g().world.get(q.x, q.y, q.z)) & 1 == 0;
    b.check("le foyer refuse sans luminite", off);
    b.g().inv[5] = Stack::new(it::ECLAT, 5);
    b.hold(&[], 0.4);
    b.mouse(false, 0.03);
    let on = meta(b.g().world.get(q.x, q.y, q.z)) & 1 == 1;
    let left = b.g().inv[5].n;
    b.check(&format!("quatre éclats le rallument (reste {left})"), on && left == 1);
    b.hold(&[], 0.5);
    // protection
    b.g().time = env_time(1, 23.5);
    let mut wet = 0;
    let mut dry = 0;
    for i in 0..400 {
        let a = i as f64 * 2.399963;
        let r = 10.0 * (i as f64).sqrt();
        let (x, z) = (c.x + a.cos() * r, c.z + a.sin() * r);
        if !b.g().world.loaded(x as i32, z as i32) { continue; }
        let p = DVec3::new(x, 74.5, z);
        if b.g().world.sky_light(x.floor() as i32, 74, z.floor() as i32) < 6 { continue; }
        let k = b.g().in_ink(p);
        if r < 90.0 { wet += k as i32; } else if r > 100.0 { dry += k as i32; }
    }
    b.check(&format!("l'encre se retire autour du phare (dedans {wet}, au-delà {dry})"), wet == 0 && dry > 0);
    // voyage
    let far = b.g().near_ph.iter().map(|p| p.0).find(|p| *p != f).unwrap();
    b.g().meta.phares.push(far);
    b.g().time = env_time(2, 9.0);
    b.g().travel(far);
    b.load();
    b.hold(&[], 0.6);
    let e = (b.g().pl.pos - DVec3::new(far[0] as f64 + 0.5, (far[1] + ruins::HAUT + 1) as f64, far[2] as f64 + 2.5)).length();
    b.check(&format!("voyage vers {} ({:.0} blocs, écart {e:.2})", ruins::nom(far), ((far[0] - f[0]) as f64).hypot((far[2] - f[2]) as f64)), e < 0.2);
    // interface ouverte sur un foyer allumé
    b.g().open = Some(Open::Phare(q));
    b.hold(&[], 0.1);
    b.press(K::KeyE);
    let o = b.g().open;
    b.check("le panneau de voyage se ferme", o.is_none());
    // caveau : la dalle d'ombre porte sans lumière, cède avec
    let l = ruins::liste(&b.g().world.gen, f[0], f[2]);
    let v: Vec<i32> = l.iter().find(|s| s.starts_with("caveau")).unwrap()[7..].trim_matches(|c| c == '[' || c == ']').split(", ").map(|s| s.trim_matches(['[', ']', ' ']).parse().unwrap()).collect();
    b.g().lit = false;
    go(b, DVec3::new(v[0] as f64 + 0.5, v[1] as f64 + 1.02, v[2] as f64 + 0.5));
    b.load();
    b.hold(&[], 0.8);
    let y0 = b.g().pl.pos.y - v[1] as f64;
    b.g().lit = true;
    b.hold(&[], 1.6);
    let y1 = b.g().pl.pos.y - v[1] as f64;
    b.check(&format!("la dalle d'ombre porte ({y0:.2}) puis cède à la lumière ({y1:.2})"), (y0 - 1.0).abs() < 0.05 && y1 < -5.0);
    // persistance
    b.g().save();
    b.a.game = None;
    let (dir, m) = list_worlds().into_iter().find(|w| w.1.name == "Essai phare").unwrap();
    b.a.play(Game::open(Some(dir), m, 5));
    b.load();
    let ok = b.g().meta.phares.contains(&f);
    b.check("le phare reste éveillé après rechargement", ok);
}
/// Aéronef : décollage, pilotage, passager libre, virage, collision, amarrage, coffre, sauvegarde en vol.
fn nef(b: &mut Bot) {
    use crate::items as it;
    let g = Game::create("Essai nef", "fanal", false, 6);
    b.a.play(g);
    b.g().no_spawn = true;
    b.load();
    b.g().mobs.clear();
    b.g().time = env_time(1, 9.0);
    let p = arena(b, 14);
    let h = p + IVec3::new(0, 3, -4);
    let ship = crate::nef::esquisse();
    for (q, s) in &ship {
        let w = h + *q;
        b.g().world.set(w.x, w.y, w.z, *s);
    }
    let chest = h + IVec3::new(1, 0, 5);
    b.g().chests.insert((chest.x, chest.y, chest.z), vec![Stack::new(it::ECLAT, 7)]);
    let deck = c(h) + DVec3::new(0.0, -0.49, 1.6);
    b.g().pl.pos = deck;
    b.g().pl.prev = deck;
    b.g().pl.peak = deck.y;
    b.hold(&[], 0.5);
    b.look_at(c(h));
    b.hold(&[], 0.05);
    b.mouse(false, 0.03);
    let n = b.g().nefs.first().map_or(0, |n| n.map.len());
    let gone = ship.iter().all(|(q, _)| { let w = h + *q; b.g().world.get(w.x, w.y, w.z) == 0 });
    let held = b.g().helm.is_some();
    b.check(&format!("le cœur soulève {n} blocs sur {}", ship.len()), n == ship.len() && gone && held);
    let vue = b.a.game.as_ref().unwrap().nefs.first().and_then(|n| n.model).is_some_and(|m| b.r.model_ready(m));
    b.check("la coque en vol est bien envoyée à la carte graphique", vue);
    let vides = b.r.item_models.values().chain(b.r.rigs.iter().flatten()).filter(|m| !b.r.model_ready(**m)).count();
    b.check(&format!("aucun objet ni créature invisible ({vides})"), vides == 0);
    let y0 = b.g().nefs[0].pos.y;
    b.hold(&[K::Space], 6.0);
    b.hold(&[], 2.0);
    let (y1, me) = (b.g().nefs[0].pos.y, b.g().pl.pos.y);
    b.check(&format!("elle monte de {:.1} blocs avec son pilote (écart au pont {:.2})", y1 - y0, me - y1), y1 - y0 > 25.0 && (me - y1).abs() < 0.1);
    b.g().pl.yaw = 0.0;
    b.g().pl.pitch = 0.0;
    let z0 = b.g().nefs[0].pos.z;
    b.hold(&[K::KeyW, K::ControlLeft], 5.0);
    let v = b.g().nefs[0].vel.length();
    let z1 = b.g().nefs[0].pos.z;
    let held = b.g().helm.is_some();
    b.check(&format!("elle file à {v:.1} blocs/s ({:.0} blocs vers le nord)", z0 - z1), v > 15.0 && z0 - z1 > 40.0 && held);
    // le passager marche sur le pont en vol
    b.press(K::KeyV);
    let r0 = b.g().pl.pos - b.g().nefs[0].pos;
    b.hold(&[K::KeyS], 0.25);
    let r1 = b.g().pl.pos - b.g().nefs[0].pos;
    let held = b.g().helm.is_some();
    b.check(&format!("on marche sur le pont en vol ({:.2} blocs)", (r1 - r0).length()), (r1 - r0).length() > 0.3 && (r1.y - r0.y).abs() < 0.05 && !held);
    b.hold(&[], 5.0);
    b.load();
    // virage
    b.press(K::KeyV);
    let hi = b.g().nefs[0].hi - b.g().nefs[0].lo;
    b.press(K::KeyR);
    b.hold(&[], 1.0);
    let ht = b.g().nefs[0].hi - b.g().nefs[0].lo;
    let (d, held) = { let g = b.g(); ((g.pl.pos - g.nefs[0].pos).y, g.helm.is_some()) };
    b.check(&format!("un quart de tour ({hi} → {ht}), pilote à {d:.2} du pont"), hi.x == ht.z && hi.z == ht.x && d.abs() < 0.1 && held);
    // quatre quarts de tour rendent l'état initial
    let ok = ship.iter().all(|(_, s)| (0..4).fold(*s, |s, _| crate::nef::turn_state(s)) == *s);
    b.check("quatre virages redonnent chaque bloc", ok);
    // sauvegarde en plein ciel
    b.g().save();
    let at = b.g().nefs[0].pos;
    b.a.game = None;
    let (dir, m) = list_worlds().into_iter().find(|w| w.1.name == "Essai nef").unwrap();
    b.a.play(Game::open(Some(dir), m, 6));
    b.g().no_spawn = true;
    b.load();
    b.hold(&[], 1.0);
    let (k, e, me) = { let g = b.g(); (g.nefs.first().map_or(0, |n| n.map.len()), g.nefs.first().map_or(99.0, |n| (n.pos - at).length()), g.pl.pos.y - at.y) };
    b.check(&format!("rechargée en vol : {k} blocs, écart {e:.2}, pilote à {me:.2} du pont"), k == ship.len() && e < 0.1 && me.abs() < 0.2);
    // descente jusqu'à toucher
    b.press(K::KeyV);
    b.hold(&[K::ShiftLeft], 14.0);
    let y2 = b.g().nefs[0].pos.y;
    b.hold(&[K::ShiftLeft], 1.0);
    let y3 = b.g().nefs[0].pos.y;
    let hit = { let g = b.g(); let n = &g.nefs[0]; n.map.keys().any(|q| { let w = (n.pos + q.as_dvec3() + DVec3::splat(0.5)).floor().as_ivec3(); let s = g.world.get(w.x, w.y, w.z); def(s).solid && def(s).kind != Kind::Leaves }) };
    b.check(&format!("le sol ou l'eau l'arrête à y = {y3:.1}, sans traverser"), (y2 - y3).abs() < 7.0 && !hit);
    // amarrage
    b.press(K::KeyC);
    b.hold(&[], 0.5);
    let left = b.g().nefs.len();
    let me = b.g().pl.pos.floor().as_ivec3();
    let mut heart = None;
    for y in -4..4 { for z in -6..=6 { for x in -6..=6 { let q = me + IVec3::new(x, y, z); if id(b.g().world.get(q.x, q.y, q.z)) == COEUR { heart = Some(q); } } } }
    b.check("amarrée : le cœur est redevenu un bloc du monde", left == 0 && heart.is_some());
    let ok = b.g().chests.values().any(|v| v.first().map_or(false, |s| s.id == it::ECLAT && s.n == 7));
    b.check("le coffre du bord a gardé son contenu", ok);
    if let Some(q) = heart {
        b.g().save();
        b.a.game = None;
        let (dir, m) = list_worlds().into_iter().find(|w| w.1.name == "Essai nef").unwrap();
        b.a.play(Game::open(Some(dir), m, 6));
        b.load();
        let s = id(b.g().world.get(q.x, q.y, q.z)) == COEUR;
        let none = b.g().nefs.is_empty();
        b.check("la nef amarrée est toujours là après rechargement", s && none);
    }
}
/// Météo : fréquence, première journée claire, toits étanches, encre lavée, foudre, eau autour des algues.
fn temps(b: &mut Bot) {
    use crate::meteo::trouble;
    let s = crate::gen::seed_from("fanal");
    let n = 20000;
    let wet = (0..n).filter(|i| trouble(s, *i as f64 * 6.0) > 0.25).count() as f32 / n as f32;
    b.check(&format!("il pleut {:.0} % du temps", wet * 100.0), (0.10..0.40).contains(&wet));
    let first = (0..90).all(|i| trouble(s, i as f64 * 10.0) == 0.0);
    b.check("la première journée est claire", first);
    let g = Game::create("Essai temps", "fanal", false, 5);
    b.a.play(g);
    b.g().no_spawn = true;
    b.load();
    b.g().mobs.clear();
    b.g().time = env_time(1, 12.0);
    let p = arena(b, 8);
    // un toit de planches sur la moitié du terrain
    for z in -4..=4 { for x in 0..=4 { b.g().world.set(p.x + x, p.y + 4, p.z + z, PL_AUBIER as u16); } }
    b.g().sky.force = Some(1.0);
    b.hold(&[], 1.0);
    let (t0, t1) = (b.g().top_at(p.x + 2, p.z), b.g().top_at(p.x - 3, p.z));
    b.check(&format!("le toit arrête la pluie ({t0:?}), le pré la reçoit ({t1:?})"), t0 == Some(p.y + 4) && t1 == Some(p.y - 1));
    let w = b.g().sky.wet;
    b.check("le sol se mouille", w > 0.9);
    b.g().time = env_time(1, 23.0);
    let a = b.g().ink();
    b.g().sky.force = Some(0.0);
    b.hold(&[], 0.1);
    let c0 = b.g().ink();
    b.check(&format!("la pluie abaisse l'encre ({:.1} contre {:.1})", a.0, c0.0), a.0 < c0.0 - 3.0);
    b.g().sky.force = Some(1.0);
    b.hold(&[], 0.1);
    b.g().strike_bolt();
    let f = b.g().sky.flash;
    b.hold(&[], 1.0);
    let e = b.g().sky.flash;
    b.check("un éclair illumine puis s'éteint", f == 1.0 && e < 1.0);
    // une algue arrachée laisse l'eau
    let q = p + IVec3::new(-3, 0, 3);
    for z in -1..=1 { for x in -1..=1 { b.g().world.set(q.x + x, q.y - 1, q.z + z, EAU as u16); b.g().world.set(q.x + x, q.y - 2, q.z + z, SABLE as u16); } }
    let q = q - IVec3::Y;
    b.g().world.set(q.x, q.y, q.z, ALGUE as u16);
    b.g().break_block(q, ALGUE as u16);
    let k = id(b.g().world.get(q.x, q.y, q.z));
    b.check("une algue arrachée laisse l'eau", k == EAU);
}
/// Lance-lueur, voile à distance, puis le Léviathan de bout en bout.
fn levi(b: &mut Bot) {
    use crate::items as it;
    use crate::leviathan::{Lv, ORG};
    let g = Game::create("Essai Leviathan", "fanal", false, 6);
    b.a.play(g);
    b.g().no_spawn = true;
    b.load();
    b.g().mobs.clear();
    b.g().time = env_time(3, 22.0);
    let p = arena(b, 16);
    b.hold(&[], 0.3);
    // un pont de voile, éteint, s'éclaire de loin
    for z in 4..14 { b.g().world.set(p.x, p.y + 1, p.z - z, VOILE as u16); }
    let wall = IVec3::new(p.x, p.y + 1, p.z - 14);
    b.g().world.set(wall.x, wall.y, wall.z, MOELLON as u16);
    b.g().inv[0] = Stack::new(it::LANCE, 1);
    b.g().inv[1] = Stack::new(it::DARD, 64);
    b.g().inv[2] = Stack::new(it::DARD, 64);
    b.g().sel = 0;
    b.hold(&[], 0.4);
    let gl = crate::player::Glow::default();
    let far = |g: &Game| (4..14).filter(|z| crate::player::phase_solid(&g.world, VOILE as u16, p.x, p.y + 1, p.z - z, &gl)).count();
    let dark = far(b.g());
    b.look_at(c(wall) + DVec3::new(0.0, 0.0, 0.5));
    b.mouse(false, 0.05);
    b.hold(&[], 0.8);
    let lit = far(b.g());
    let br = b.g().meta.braises.len();
    b.check(&format!("un dard rend le pont de voile solide à 14 blocs ({dark} → {lit} blocs, {br} braise)"), dark == 0 && lit >= 6 && br == 1);
    b.hold(&[], 41.0);
    let out = far(b.g());
    let nobr = b.g().meta.braises.is_empty();
    b.check("la braise s'éteint et le pont s'efface", out == 0 && nobr);
    for z in 4..15 { b.g().world.set(p.x, p.y + 1, p.z - z, 0); }
    // un rôdeur
    b.g().spawn(crate::mobs::RODEUR, c(p) + DVec3::new(0.0, -0.4, -10.0));
    let mut n = 0;
    while b.g().count(|k| k == crate::mobs::RODEUR) > 0 && n < 14 {
        let q = b.g().mobs[0].p + DVec3::Y * 1.2;
        b.look_at(q);
        b.mouse(false, 0.03);
        b.hold(&[], 0.45);
        n += 1;
    }
    b.check(&format!("un rôdeur tombe sous les dards ({n} tirs)"), n <= 5);
    b.g().mobs.clear();
    // trois phares : il vient
    b.g().hp = 20.0;
    b.g().no_spawn = false;
    b.g().meta.phares = vec![[9000, 80, 0], [9000, 80, 900]];
    for _ in 0..90 { b.hold(&[], 0.1); b.g().mobs.clear(); }
    let two = b.g().levi.is_none();
    b.g().meta.phares.push([9900, 80, 0]);
    for _ in 0..90 { b.hold(&[], 0.1); b.g().mobs.clear(); }
    let three = b.g().levi.is_some();
    b.check("deux phares ne l'éveillent pas, trois l'appellent", two && three);
    b.g().no_spawn = true;
    // une lumière sur sa route l'aveugle
    let me = b.g().pl.pos;
    for (x, z) in [(3, 0), (-3, 0), (0, 3), (0, -3)] { b.g().put(p + IVec3::new(x, 0, z), TORCHE as u16); }
    let (mut stun, mut hurt, mut t) = (false, 0, 0.0);
    while t < 60.0 && !stun {
        b.hold(&[], 0.1);
        t += 0.1;
        let g = b.g();
        g.mobs.clear();
        if g.hp < 19.0 { hurt += 1; }
        g.hp = 20.0;
        g.pl.pos = me;
        stun = g.levi.as_ref().map_or(false, |l| l.st == Lv::Sonne);
    }
    b.check(&format!("sa charge se brise sur la lumière des torches (en {t:.0} s, {hurt} coups reçus)"), stun);
    // le combat : le robot vise les lumières avec un peu d'avance
    let (mut shots, mut t, mut day0) = (0, 0.0, 0.0);
    while t < 240.0 && b.g().levi.is_some() {
        let g = b.g();
        g.hp = 20.0;
        g.food = 20.0;
        g.mobs.clear();
        g.pl.pos = me;
        if items_n(g) < 20 { g.inv[2] = Stack::new(it::DARD, 64); }
        day0 = g.time;
        let e = g.pl.eye(1.0);
        let l = g.levi.as_ref().unwrap();
        let mut best = None;
        if !matches!(l.st, Lv::Leve | Lv::Plonge | Lv::Meurt) {
            for k in 0..5 {
                if g.meta.levi[k] > 0.0 {
                    let q = l.seg(ORG[k]);
                    let d = (q - e).length();
                    if d < 46.0 && q.y > e.y - 1.0 && best.map_or(true, |b: (f64, DVec3)| d < b.0) {
                        let v = (l.at(3.0 + ORG[k] as f64 * 2.45 - 0.5) - q) / 0.5 * l.vel.length() as f64;
                        let tt = d / 52.0;
                        best = Some((d, q + v * tt + DVec3::Y * (5.5 * tt * tt - 1.2 * tt)));
                    }
                }
            }
        }
        if let Some((_, q)) = best {
            b.look_at(q);
            b.mouse(false, 0.02);
            shots += 1;
            b.hold(&[], 0.43);
            t += 0.45;
        } else {
            b.hold(&[], 0.2);
            t += 0.2;
        }
    }
    let win = b.g().levi.is_none() && b.g().meta.flags & crate::carnet::AUBE != 0;
    b.check(&format!("le Léviathan se défait en {t:.0} s et {shots} dards"), win && shots > 8);
    b.hold(&[], 6.0);
    let td = crate::env::tod(b.g().time);
    let fast = b.g().time - day0;
    b.check(&format!("l'aube se lève aussitôt (heure {:.1}, {fast:.0} s sautées)", td * 24.0), (0.25..0.4).contains(&td));
    let got = it::count(&b.g().inv, &|i| i == COEUR_AUBE as u16) + b.g().drops.iter().filter(|d| d.s.id == COEUR_AUBE as u16).count() as u32;
    b.check("il laisse un cœur d'aube", got >= 1);
    b.g().meta.phares.clear();
    let q = p + IVec3::new(2, 0, 2);
    let before = b.g().warded(c(q));
    b.g().put(q, COEUR_AUBE as u16);
    let (w1, w2) = (b.g().warded(c(q) + DVec3::X * 40.0), b.g().warded(c(q) + DVec3::X * 60.0));
    b.g().save();
    b.a.game = None;
    let (dir, mt) = list_worlds().into_iter().find(|w| w.1.name == "Essai Leviathan").unwrap();
    let kept = mt.aubes.len() == 1 && mt.flags & crate::carnet::AUBE != 0;
    b.a.play(Game::open(Some(dir), mt, 5));
    b.load();
    let s = b.g().world.get(q.x, q.y, q.z);
    b.check("posé, il protège 48 blocs, et cela survit au rechargement", !before && w1 && !w2 && kept && id(s) == COEUR_AUBE);
}
/// Lentilles et veilleuses : la lumière canalisée.
fn vitrail(b: &mut Bot) {
    let mut g = Game::create("Essai vitrail", "fanal", false, 6);
    g.meta.tips = 6;
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.g().mobs.clear();
    b.g().freeze_time = true;
    b.g().time = env_time(1, 22.0);
    let p = arena(b, 4);
    let o = IVec3::new(p.x, p.y + 60, p.z);
    for x in -8..=20 { for z in -20..=8 { for y in -1..=14 { b.g().world.set(o.x + x, o.y + y, o.z + z, if y < 0 { ROCHE as u16 } else { 0 }); } } }
    b.g().pl.pos = o.as_dvec3() + DVec3::new(0.5, 0.01, 4.5);
    b.g().pl.prev = b.g().pl.pos;
    b.hold(&[], 0.3);
    let l = o + IVec3::new(-6, 0, 0);
    let ray = |b: &mut Bot| b.g().optique.rais.get(&[l.x, l.y, l.z]).cloned().unwrap_or_default();
    // un miroir posé à la main, tourné au clic
    b.g().inv[0] = Stack::new(MIROIR as u16, 4);
    b.g().sel = 0;
    let m = o + IVec3::new(0, 0, 0);
    b.look_at(c(m - IVec3::Y) + DVec3::Y * 0.5);
    b.hold(&[], 0.05);
    b.mouse(false, 0.02);
    let s0 = b.g().world.get(m.x, m.y, m.z);
    b.look_at(c(m));
    b.hold(&[], 0.3);
    b.mouse(false, 0.02);
    let s1 = b.g().world.get(m.x, m.y, m.z);
    b.check(&format!("le miroir se pose et tourne au clic droit ({s0:#x} puis {s1:#x})"), id(s0) == MIROIR && id(s1) == MIROIR && s0 != s1);
    // rayon vers +X, coudé vers -Z
    b.g().put(m, state(MIROIR, 0));
    b.g().put(l - IVec3::X, TORCHE as u16);
    b.g().put(l, state(LENTILLE, 0));
    b.hold(&[], 0.8);
    let r = ray(b);
    let (bout, lum) = (r.last().copied(), b.g().world.block_light(m.x, m.y, m.z - 15));
    b.check(&format!("le rayon tourne au miroir : {} cases, lumière {lum} à 15 blocs du coude", r.len()), r.len() == 30 && bout.unwrap().p == m - IVec3::Z * 24 && lum >= 12);
    // second miroir : vers le haut
    let n = m - IVec3::Z * 6;
    b.g().put(n, state(MIROIR, 2 << 4));
    b.hold(&[], 0.8);
    let r = ray(b);
    b.check(&format!("un second le dresse vers le ciel ({:?})", r.last().unwrap().d), r.last().unwrap().d == IVec3::Y);
    // vitrail : couleur
    b.g().put(l + IVec3::X, VITRAIL_R as u16);
    b.hold(&[], 0.6);
    let t = b.g().world.light(m.x, m.y, m.z - 3);
    let r = ray(b);
    b.check(&format!("le vitrail garance teint tout le rayon (rouge {}, vert {}, bleu {})", t >> 8 & 15, t >> 4 & 15, t & 15), t >> 8 & 15 >= 14 && t >> 4 & 15 <= 5 && r.iter().all(|q| q.c == 1));
    // le rouge brûle
    b.g().mobs.clear();
    let mut bete = crate::mobs::Mob::new(crate::mobs::MOUTELLE, c(m - IVec3::Z * 3) - DVec3::Y * 0.5, 0.5);
    bete.hp = 6.0;
    b.g().mobs.push(bete);
    b.g().mob_acc = -1e9;
    b.hold(&[], 0.5);
    let hp = b.g().mobs.iter().map(|m| m.hp).fold(0.0, f32::max);
    b.hold(&[], 1.5);
    let mort = b.g().mobs.iter().all(|m| m.dead > 0.0);
    b.check(&format!("il brûle une bête ({hp:.1} sur 6 après une demi-seconde) et la consume"), hp < 6.0 && mort);
    b.g().mobs.clear();
    b.g().mob_acc = 0.0;
    // le vert fait pousser
    b.g().put(l + IVec3::X, VITRAIL_V as u16);
    let ble: Vec<IVec3> = (1..=5).map(|k| m - IVec3::Z * k).collect();
    for q in &ble { b.g().put(*q - IVec3::Y, LABOUR as u16); b.g().put(*q, BLE as u16); }
    b.hold(&[], 24.0);
    let mur = ble.iter().filter(|q| { let s = b.g().world.get(q.x, q.y, q.z); id(s) == BLE && meta(s) == 3 }).count();
    let som: u32 = ble.iter().map(|q| meta(b.g().world.get(q.x, q.y, q.z)) as u32).sum();
    b.check(&format!("le vert fait lever le blé : {mur} épis mûrs, {som} étapes sur 15 en 24 s"), som >= 9);
    for q in &ble { b.g().put(*q, 0); b.g().put(*q - IVec3::Y, ROCHE as u16); }
    // l'azur porte, tourne avec les miroirs et monte
    b.g().put(l + IVec3::X, VITRAIL_A as u16);
    b.hold(&[], 0.8);
    b.g().pl.pos = (l + IVec3::X * 2).as_dvec3() + DVec3::new(0.5, 0.05, 0.5);
    b.g().pl.prev = b.g().pl.pos;
    b.g().pl.vel = glam::Vec3::ZERO;
    let y0 = b.g().pl.pos.y;
    let mut haut = y0;
    let mut t = 0.0;
    while t < 4.0 && haut < y0 + 12.0 { b.hold(&[], 0.05); t += 0.05; haut = haut.max(b.g().pl.pos.y); }
    let q = b.g().pl.pos;
    b.check(&format!("l'azur porte le joueur par deux miroirs et l'élève de {:.1} blocs en {t:.1} s", haut - y0), haut > y0 + 12.0 && (q.x - n.x as f64 - 0.5).abs() < 0.6 && (q.z - n.z as f64 - 0.5).abs() < 0.6);
    // s'accroupir en sort
    b.g().pl.pos = (l + IVec3::X * 2).as_dvec3() + DVec3::new(0.5, 0.05, 0.5);
    b.g().pl.prev = b.g().pl.pos;
    b.g().pl.vel = glam::Vec3::ZERO;
    b.g().pl.peak = b.g().pl.pos.y;
    b.hold(&[K::ShiftLeft], 0.5);
    let dx = b.g().pl.pos.x - l.x as f64 - 2.5;
    b.check(&format!("accroupi, on y reste sans bouger ({dx:.2})"), dx.abs() < 0.3);
    // reprise
    b.g().pl.pos = o.as_dvec3() + DVec3::new(4.5, 0.01, 5.5);
    b.hold(&[], 0.6);
    let n0 = ray(b).len();
    b.g().save();
    let (dir, mt) = list_worlds().into_iter().find(|w| w.1.name == "Essai vitrail").expect("monde listé");
    let g = Game::open(Some(dir), mt, 6);
    b.a.play(g);
    b.g().no_spawn = true;
    b.load();
    b.hold(&[], 0.4);
    let n1 = ray(b);
    b.check(&format!("le rayon coudé et teint revient au chargement ({n0} puis {} cases)", n1.len()), n0 == n1.len() && n1.last().map_or(false, |q| q.c == 3));
    // retirer la lentille efface tout
    b.g().put(l, 0);
    b.hold(&[], 1.2);
    let mut reste = 0;
    for x in -8..=20 { for z in -20..=8 { for y in 0..=14 { if id(b.g().world.get(o.x + x, o.y + y, o.z + z)) == RAYON { reste += 1; } } } }
    b.check(&format!("sans lentille, il ne reste rien du rayon ({reste})"), reste == 0);
}
fn touches(b: &mut Bot) {
    use crate::touches::{lier, nom, traduire};
    let mut l = vec![];
    // une touche libre
    lier(&mut l, K::KeyE, K::KeyI, "I".into());
    b.check("E passe sur I, l'ancienne touche se tait", traduire(&l, K::KeyI) == Some(K::KeyE) && traduire(&l, K::KeyE).is_none() && nom(K::KeyE) == "I");
    // une touche prise : échange
    lier(&mut l, K::KeyL, K::KeyT, "T".into());
    b.check("L prend la touche T, la vue passe sur L", traduire(&l, K::KeyT) == Some(K::KeyL) && traduire(&l, K::KeyL) == Some(K::KeyT) && nom(K::KeyT) == "L");
    // retour à l'origine
    lier(&mut l, K::KeyL, K::KeyL, "L".into());
    lier(&mut l, K::KeyE, K::KeyE, "E".into());
    b.check(&format!("tout remettre en place ne laisse rien ({} liens)", l.len()), l.is_empty());
    // les flèches pour marcher, puis une chaîne d'échanges : jamais deux actions sur une touche
    for (a, k, n) in [(K::KeyW, K::ArrowUp, "Haut"), (K::KeyS, K::ArrowDown, "Bas"), (K::KeyA, K::KeyW, "Z"), (K::KeyG, K::ArrowUp, "Haut"), (K::KeyR, K::KeyW, "Z"), (K::Space, K::KeyG, "G"), (K::KeyG, K::Space, "Espace")] { lier(&mut l, a, k, n.into()); }
    let mut vus = std::collections::HashSet::new();
    let ok = crate::touches::ACTIONS.iter().all(|a| {
        let k = l.iter().find(|x| x.0 == a.0).map_or(a.0, |x| x.1);
        vus.insert(k) && traduire(&l, k) == Some(a.0)
    });
    b.check(&format!("après sept changements, chaque action a sa touche ({} liens)", l.len()), ok);
    // par l'écran des commandes
    b.a.set.touches.clear();
    b.a.screen = Screen::Settings;
    b.hold(&[], 0.05);
    b.a.screen = Screen::Keys;
    b.hold(&[], 0.05);
    let (x, y) = (320.0 - 188.0, 180.0 - 104.0);
    b.click_ui(x + 12.0 + 180.0 + 20.0, y + 37.5 + 6.0);
    let mut i = crate::input::Input { brute: Some((K::KeyI, "I".into())), ..Default::default() };
    b.tick(&mut i);
    let t = b.a.set.touches.clone();
    b.check(&format!("cliquer puis presser I change la touche du sac ({t:?})"), t.len() == 1 && t[0].1 == K::KeyI);
    b.click_ui(x + 12.0 + 180.0 + 20.0, y + 37.5 + 6.0);
    let mut i = crate::input::Input { brute: Some((K::Escape, "Échap".into())), ..Default::default() };
    i.pressed.push(K::Escape);
    b.tick(&mut i);
    let ok = b.a.screen == Screen::Keys && b.a.set.touches.len() == 1;
    b.check("Échap annule la saisie sans quitter la page", ok);
    let relu = crate::app::Settings::load();
    b.check("le réglage est écrit sur le disque", relu.touches == b.a.set.touches);
    b.click_ui(320.0 - 54.0, y + 208.0 - 15.0);
    let n = b.a.set.touches.len();
    b.check("« Par défaut » rend les touches d'origine", n == 0);
    crate::touches::publier(&[]);
}
/// Ouvre, joue, enregistre et rouvre chaque monde du dossier (créés par des versions passées).
fn anciens(b: &mut Bot) {
    let l = list_worlds();
    b.check(&format!("{} mondes trouvés", l.len()), !l.is_empty());
    for (dir, mt) in l {
        let nom = mt.name.clone();
        let (p0, inv, t) = (mt.pos, mt.inv.iter().filter(|s| !s.empty()).count(), mt.time);
        let g = Game::open(Some(dir.clone()), mt, 6);
        b.a.play(g);
        b.load();
        // même endroit avant et après : un nageur dérive
        let q = DVec3::from(p0).floor().as_ivec3();
        let blocs = |b: &mut Bot| { let mut v = vec![]; for y in -12..12 { for z in -20..20 { for x in -20..20 { v.push(b.g().world.get(q.x + x, q.y + y, q.z + z)); } } } v };
        b.g().no_spawn = true;
        b.g().freeze_time = true;
        let a = blocs(b);
        let faits = a.iter().filter(|s| crate::nef::crafted(**s)).count();
        let d = (b.g().pl.pos - DVec3::from(p0)).length();
        b.g().save();
        let (dir, mt) = list_worlds().into_iter().find(|w| w.0 == dir).expect("monde listé");
        let g = Game::open(Some(dir), mt, 6);
        b.a.play(g);
        b.load();
        let c = blocs(b);
        let ecarts = a.iter().zip(&c).filter(|(x, y)| x != y).count();
        b.check(&format!("« {nom} » : place à {d:.2}, {inv} piles, jour {}, {faits} blocs façonnés autour, {ecarts} écarts après réécriture", crate::env::day(t)), d < 1.5 && ecarts < 12);
    }
}
fn celeste(b: &mut Bot) {
    use crate::celeste::{place, VIE};
    let mut g = Game::create("Essai celeste", "fanal", false, 6);
    g.meta.tips = 6;
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.g().mobs.clear();
    b.g().time = env_time(1, 21.0);
    let p = arena(b, 8);
    let r = crate::items::recipes().iter().find(|r| r.out.id == crate::items::CELESTE).unwrap();
    b.g().inv[0] = Stack::new(TORCHE as u16, 1);
    b.g().inv[1] = Stack::new(crate::items::FIBRE, 2);
    b.g().inv[2] = Stack::new(crate::items::BATON, 1);
    let s = crate::items::craft(&mut b.g().inv, r);
    let vide = b.g().inv.iter().all(|s| s.empty());
    b.check(&format!("une torche, deux fibres, un bâton : {} lanternes", s.n), s.n == 2 && vide);
    b.g().inv[0] = s;
    b.g().sel = 0;
    b.g().pl.pitch = 0.2;
    b.hold(&[], 0.1);
    b.mouse(false, 0.02);
    b.hold(&[], 0.3);
    let (n, k) = (b.g().meta.celestes.len(), b.g().inv[0].n);
    b.check(&format!("un clic en lâche une ({n} en l'air, reste {k})"), n == 1 && k == 1);
    let l = b.g().meta.celestes[0];
    let h = |b: &mut Bot| { let t = b.g().time; place(&l, t).y - l.0[1] };
    let (h0, c0) = (h(b), { let q = b.g().pl.eye(1.0); b.g().celeste_light(q) });
    b.hold(&[], 10.0);
    let (h1, c1) = (h(b), { let q = b.g().pl.eye(1.0); b.g().celeste_light(q) });
    for _ in 0..50 { b.hold(&[], 1.0); b.g().hp = 20.0; b.g().food = 20.0; }
    let h2 = h(b);
    b.check(&format!("elle monte ({h0:.1}, {h1:.1}, {h2:.1} blocs) et sa lueur s'éloigne ({c0:.1} puis {c1:.1})"), h0 < 1.5 && h1 > 6.0 && h2 > 35.0 && c0 > 4.0 && c1 < c0);
    // sous un plafond, elle reste et tient l'encre à distance
    for x in -3..=3 { for z in -3..=3 { b.g().put(p + IVec3::new(x, 4, z), BRIQUE as u16); } }
    b.hold(&[], 0.1);
    b.mouse(false, 0.02);
    for _ in 0..20 { b.hold(&[], 1.0); b.g().hp = 20.0; }
    let (l2, t) = (*b.g().meta.celestes.last().unwrap(), b.g().time);
    let y = place(&l2, t).y - p.y as f64;
    let q = b.g().pl.eye(1.0);
    let (c, vide) = (b.g().celeste_light(q), b.g().inv[0].empty());
    b.check(&format!("sous un plafond à 4 blocs, elle s'arrête à {y:.1} et éclaire ({c:.1})"), y > 2.4 && y < 3.7 && c > 7.0 && vide);
    // retrouvée au rechargement, éteinte à l'aube
    b.g().save();
    let (dir, mt) = list_worlds().into_iter().find(|w| w.1.name == "Essai celeste").expect("monde listé");
    let g = Game::open(Some(dir), mt, 6);
    b.a.play(g);
    b.load();
    let t = b.g().time;
    let n = b.g().meta.celestes.len();
    let d = b.g().meta.celestes.last().map_or(9.0, |l| (place(l, t) - place(&l2, t)).length());
    b.check(&format!("{n} lanternes toujours en l'air au rechargement (écart {d:.2})"), n == 2 && d < 0.01);
    b.g().time += VIE;
    b.hold(&[], 0.2);
    let c = b.g().celeste_light(q);
    b.check("leur flamme s'éteint après dix minutes", c == 0.0);
}
fn gobe(b: &mut Bot) {
    use crate::gobe::{portee, GOBE};
    let mut g = Game::create("Essai gobe", "fanal", false, 6);
    g.meta.tips = 6;
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.g().mobs.clear();
    b.g().freeze_time = true;
    b.g().time = env_time(1, 12.0);
    let p = arena(b, 12);
    let at = |x: i32, z: i32| (p + IVec3::new(x, 0, z)).as_dvec3() + DVec3::new(0.5, 0.02, 0.5);
    // il repère une torche et l'avale
    let q = p + IVec3::new(3, 0, -9);
    b.g().put(q, TORCHE as u16);
    b.g().spawn(GOBE, at(-4, -8));
    b.hold(&[], 0.5);
    let mut t = 0.0;
    while id(b.g().world.get(q.x, q.y, q.z)) == TORCHE && t < 15.0 { b.hold(&[], 0.1); t += 0.1; }
    b.hold(&[], 0.2);
    let v = b.g().mobs[0].var;
    b.check(&format!("il traverse le pré et avale la torche ({t:.1} s, ventre {v})"), t < 15.0 && v == 1);
    let m = b.g().mobs[0].p;
    let (l, loin) = (b.g().gobe_light(m + DVec3::Y * 0.5), b.g().gobe_light(m + DVec3::X * 20.0));
    b.check(&format!("son ventre éclaire alentour ({l:.1} de près, {loin:.1} au loin)"), l > 10.0 && loin == 0.0);
    // bousculé, il rend la torche et détale
    b.g().drops.clear();
    b.g().mobs[0].p = at(0, -2);
    b.g().mobs[0].prev = at(0, -2);
    b.g().mobs[0].vel = glam::Vec3::ZERO;
    b.look_at(at(0, -2) + DVec3::Y * 0.45);
    b.hold(&[], 0.03);
    b.mouse(true, 0.05);
    let n: u16 = b.g().drops.iter().filter(|d| d.s.id == TORCHE as u16).map(|d| d.s.n).sum();
    let (v, d0) = (b.g().mobs[0].var, (b.g().mobs[0].p - b.g().pl.pos).length());
    b.hold(&[], 2.0);
    let d1 = (b.g().mobs[0].p - b.g().pl.pos).length();
    b.check(&format!("frappé, il recrache {n} torche et s'enfuit ({d0:.1} puis {d1:.1} blocs)"), n == 1 && v == 0 && d1 > d0 + 2.0);
    // apprivoisé avec trois torches
    b.g().mobs.clear();
    b.g().drops.clear();
    b.g().spawn(GOBE, at(0, -2));
    b.g().inv[0] = Stack::new(TORCHE as u16, 5);
    b.g().sel = 0;
    for _ in 0..3 {
        b.g().mobs[0].p = at(0, -2);
        b.g().mobs[0].prev = at(0, -2);
        b.g().mobs[0].vel = glam::Vec3::ZERO;
        b.look_at(at(0, -2) + DVec3::Y * 0.45);
        b.hold(&[], 0.02);
        b.mouse(false, 0.02);
        b.hold(&[], 0.35);
    }
    let (t, v, n) = (b.g().mobs[0].tame, b.g().mobs[0].var, b.g().inv[0].n);
    b.check(&format!("trois torches offertes l'attachent (ventre {v}, reste {n})"), t && v == 3 && n == 2);
    // il suit, et sa lumière vaut un fanal
    b.g().pl.pos = at(0, 10);
    b.g().pl.prev = at(0, 10);
    b.hold(&[], 6.0);
    let d = (b.g().mobs[0].p - b.g().pl.pos).length();
    let g = b.g().glow();
    b.check(&format!("il suit ({d:.1} blocs) et sert de fanal (portée {:.1})", g.r), d < 5.0 && g.r == portee(3));
    // sa lumière compose la pierre de veille
    let k = b.g().mobs[0].p.floor().as_ivec3() + IVec3::new(1, 0, 0);
    b.g().time = env_time(1, 23.0);
    b.g().put(k, VOILE as u16);
    b.hold(&[], 0.1);
    let g = b.g().glow();
    let mur = |b: &mut Bot, r: f32| crate::player::phase_solid(&b.g().world, VOILE as u16, k.x, k.y, k.z, &crate::player::Glow { pos: g.pos, r });
    let (avec, sans) = (mur(b, g.r), mur(b, 0.0));
    b.check(&format!("sa lumière rend solide la pierre de veille ({avec}), le noir l'efface ({sans})"), avec && !sans);
    b.g().put(k, 0);
    // il ne mange plus les torches de son ami
    b.g().time = env_time(1, 12.0);
    let q = p + IVec3::new(2, 0, 8);
    b.g().put(q, TORCHE as u16);
    b.hold(&[], 4.0);
    let s = b.g().world.get(q.x, q.y, q.z);
    b.check("apprivoisé, il laisse vos torches en paix", id(s) == TORCHE);
    // retrouvé au rechargement
    b.g().save();
    let (dir, mt) = list_worlds().into_iter().find(|w| w.1.name == "Essai gobe").expect("monde listé");
    let g = Game::open(Some(dir), mt, 6);
    b.a.play(g);
    b.load();
    let ok = b.g().mobs.iter().any(|m| m.k == GOBE && m.tame && m.var == 3);
    b.check("le compagnon est là au rechargement, ventre plein", ok);
    // et les grottes en abritent
    let y = 34;
    let c0 = IVec3::new(p.x, y, p.z);
    for x in -20..=20 { for z in -20..=20 { for h in -1..5 { b.g().world.set(c0.x + x, c0.y + h, c0.z + z, if h < 0 || h == 4 || x.abs() == 20 || z.abs() == 20 || (x.rem_euclid(7) == 0 && z.rem_euclid(5) < 3) { ROCHE as u16 } else { 0 }); } } }
    b.g().mobs.clear();
    b.g().pl.pos = c0.as_dvec3() + DVec3::new(3.5, 0.02, 0.5);
    b.g().pl.prev = b.g().pl.pos;
    b.g().no_spawn = false;
    let mut t = 0.0;
    while b.g().count(|k| k == GOBE) == 0 && t < 40.0 { b.hold(&[], 0.5); b.g().hp = 20.0; b.g().mobs.retain(|m| m.k == GOBE); t += 0.5; }
    let n = b.g().count(|k| k == GOBE);
    b.check(&format!("un gobe-lueur apparaît sous terre ({t:.1} s)"), n >= 1);
}
fn chant(b: &mut Bot) {
    let mut g = Game::create("Essai chant", "fanal", false, 6);
    g.meta.tips = 6;
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.g().mobs.clear();
    b.g().freeze_time = true;
    b.g().time = env_time(1, 22.0);
    let p = arena(b, 9);
    for x in -9..=9 { for z in -9..=9 { for y in 0..6 { b.g().put(p + IVec3::new(x, y, z), 0); } } }
    b.g().pl.pos = p.as_dvec3() + DVec3::new(0.5, 0.01, 4.5);
    b.g().pl.prev = b.g().pl.pos;
    b.hold(&[], 0.2);
    let get = |b: &mut Bot, x: i32, y: i32, z: i32| b.g().world.get(p.x + x, p.y + y, p.z + z);
    let clic = |b: &mut Bot, q: DVec3| { b.look_at(q); b.hold(&[], 0.03); b.mouse(false, 0.02); b.hold(&[], 0.25); };
    // pose, accord au clic droit et à la touche R
    b.g().inv[0] = Stack::new(CARILLON as u16, 5);
    b.g().sel = 0;
    clic(b, c(p + IVec3::new(0, -1, 1)) + DVec3::Y * 0.5);
    let s0 = get(b, 0, 0, 1);
    clic(b, c(p + IVec3::new(0, 0, 1)));
    let s1 = get(b, 0, 0, 1);
    b.press(K::KeyR);
    b.press(K::KeyR);
    let s2 = get(b, 0, 0, 1);
    b.check(&format!("le carillon se pose et s'accorde ({s0:#x}, {s1:#x}, {s2:#x})"), id(s0) == CARILLON && meta(s1) == meta(s0) + 1 && meta(s2) + 2 == meta(s1));
    // annuler rend le bloc
    let n0 = b.g().inv[0].n;
    b.press(K::KeyU);
    let (s, n1) = (get(b, 0, 0, 1), b.g().inv[0].n);
    b.check(&format!("U annule la pose et rend le bloc ({n0} puis {n1})"), s == 0 && n0 == 4 && n1 == 5);
    // un geste de truelle s'annule d'un coup
    for x in -2..=2 { b.g().put(p + IVec3::new(x, 0, 1), BRIQUE_ROCHE as u16); }
    b.g().inv[1] = Stack::new(crate::items::TRUELLE, 1);
    b.g().inv[2] = Stack::new(BRIQUE_ROCHE as u16, 9);
    b.g().sel = 1;
    clic(b, c(p + IVec3::new(0, 0, 1)) + DVec3::Z * 0.5);
    b.hold(&[], 0.6);
    let a = (-2..=2).filter(|x| id(get(b, *x, 0, 2)) == BRIQUE_ROCHE).count();
    b.press(K::KeyU);
    let d = (-2..=2).filter(|x| id(get(b, *x, 0, 2)) == BRIQUE_ROCHE).count();
    let n = b.g().inv[2].n;
    b.check(&format!("un mur de truelle s'annule d'un coup ({a} blocs, puis {d}, sac {n})"), a == 5 && d == 0 && n == 9);
    // ni duplication ni bloc fantôme après une casse
    b.g().sel = 2;
    clic(b, c(p + IVec3::new(0, -1, 3)) + DVec3::Y * 0.5);
    let q = p + IVec3::new(0, 0, 3);
    let s = b.g().world.get(q.x, q.y, q.z);
    b.g().put(q, 0);
    b.g().inv[2].n = 5;
    for _ in 0..3 { b.press(K::KeyU); }
    let n = b.g().inv[2].n;
    b.check(&format!("rien n'est rendu pour un bloc déjà cassé (posé {}, sac {n})", id(s) == BRIQUE_ROCHE), id(s) == BRIQUE_ROCHE && n == 5);
    for x in -2..=2 { b.g().put(p + IVec3::new(x, 0, 1), 0); }
    // un rayon fait sonner la mélodie dans l'ordre, en boucle
    let y = 1;
    b.g().pl.pos = p.as_dvec3() + DVec3::new(0.5, 0.01, 6.5);
    b.g().pl.prev = b.g().pl.pos;
    for (x, s) in [(-8, state(LANTERNE, 0)), (-7, state(LENTILLE, 0)), (-5, state(CARILLON, 0)), (-3, state(CARILLON, 4)), (0, state(CARILLON, 9)), (5, ROCHE as u16)] { b.g().put(p + IVec3::new(x, y, -4), s); }
    b.hold(&[], 1.2);
    let l = p + IVec3::new(-7, y, -4);
    let n = b.g().optique.rais.get(&[l.x, l.y, l.z]).map_or(0, |v| v.len());
    b.check(&format!("le rayon traverse les carillons ({n} cases)"), n == 11);
    let ecoute = |b: &mut Bot, sec: f32| {
        let mut v: Vec<(f32, u8, u8)> = vec![];
        let mut t = 0.0;
        while t < sec {
            b.g().sfx.clear();
            b.g().chant_step(1.0 / 60.0);
            v.extend(b.g().sfx.iter().filter_map(|s| if let crate::survie::Sfx::Note(n, c) = s.0 { Some((t, n, c)) } else { None }));
            t += 1.0 / 60.0;
        }
        b.g().sfx.clear();
        v
    };
    b.g().chant.temps = -0.01;
    let v = ecoute(b, 4.0);
    let notes: Vec<u8> = v.iter().map(|k| k.1).collect();
    let ecarts: Vec<f32> = v.windows(2).map(|w| ((w[1].0 - w[0].0) * 6.0).round()).collect();
    b.check(&format!("la mélodie boucle en mesure : notes {notes:?}, écarts {ecarts:?} temps"), notes == [0, 4, 9, 0, 4, 9] && ecarts == [2.0, 3.0, 7.0, 2.0, 3.0]);
    // un vitrail change le timbre
    b.g().put(p + IVec3::new(-6, y, -4), VITRAIL_A as u16);
    b.hold(&[], 1.0);
    let v = ecoute(b, 2.0);
    b.check(&format!("le vitrail azur change le timbre ({v:?})"), v.len() == 3 && v.iter().all(|k| k.2 == 3));
    // les bêtes dansent
    b.g().spawn(crate::mobs::MOUTELLE, p.as_dvec3() + DVec3::new(1.5, 0.05, -1.5));
    let mut sauts = 0;
    for _ in 0..600 { b.hold(&[], 1.0 / 60.0); if b.g().mobs.iter().any(|m| m.vel.y > 3.5) { sauts += 1; } }
    b.check(&format!("la moutelle saute en mesure ({sauts} instants)"), sauts > 0);
    // couper la lumière coupe la musique
    b.g().put(p + IVec3::new(-8, y, -4), 0);
    b.hold(&[], 1.5);
    let v = ecoute(b, 2.5);
    b.check(&format!("sans lumière, silence ({} notes)", v.len()), v.is_empty());
    b.g().put(p + IVec3::new(-8, y, -4), state(LANTERNE, 0));
    b.g().save();
    let (dir, mt) = list_worlds().into_iter().find(|w| w.1.name == "Essai chant").expect("monde listé");
    let g = Game::open(Some(dir), mt, 6);
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.hold(&[], 1.5);
    let v = ecoute(b, 2.5);
    b.check(&format!("la boîte à musique rejoue après rechargement ({} notes)", v.len()), v.len() >= 3);
}
fn equerre(b: &mut Bot) {
    let mut g = Game::create("Essai equerre", "fanal", false, 6);
    g.meta.tips = 6;
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.g().mobs.clear();
    b.g().freeze_time = true;
    let p = arena(b, 9);
    let vide = |b: &mut Bot| { for x in -9..=9 { for z in -9..=9 { for y in 0..6 { b.g().put(p + IVec3::new(x, y, z), 0); } } } };
    vide(b);
    b.g().pl.pos = p.as_dvec3() + DVec3::new(3.5, 0.01, 3.5);
    b.g().pl.prev = b.g().pl.pos;
    b.hold(&[], 0.2);
    let pose = |b: &mut Bot, q: IVec3| {
        b.look_at(c(q - IVec3::Y) + DVec3::Y * 0.5);
        b.hold(&[], 0.03);
        b.mouse(false, 0.02);
        b.hold(&[], 0.25);
    };
    let get = |b: &mut Bot, x: i32, y: i32, z: i32| b.g().world.get(p.x + x, p.y + y, p.z + z);
    b.g().inv[0] = Stack::new(EQUERRE as u16, 1);
    b.g().inv[1] = Stack::new(PL_AUBIER as u16, 5);
    b.g().sel = 0;
    b.g().pl.yaw = 0.0;
    pose(b, p + IVec3::new(0, 0, 0) + IVec3::new(1, 0, 1));
    let e = get(b, 1, 0, 1);
    let n = b.g().meta.equerres.len();
    b.check(&format!("l'équerre se pose et se retient (état {e:#x})"), id(e) == EQUERRE && n == 1);
    // recentre sur l'origine, reflet d'est en ouest
    b.g().put(p + IVec3::new(1, 0, 1), 0);
    b.g().put(p, EQUERRE as u16);
    b.g().sel = 1;
    b.g().shape = 2;
    pose(b, p + IVec3::new(2, 0, 2));
    let (s, r) = (get(b, 2, 0, 2), get(b, -2, 0, 2));
    let n = b.g().inv[1].n;
    b.check(&format!("un escalier posé, son reflet en face ({s:#x} et {r:#x}), {n} planches restent sur 5"), id(s) == PL_AUBIER && r == crate::equerre::refleter(s, false) && shape(r).0 == 2 && n == 3);
    // en croix
    b.g().sel = 0;
    b.look_at(c(p));
    b.hold(&[], 0.1);
    b.mouse(false, 0.02);
    b.hold(&[], 0.2);
    b.look_at(c(p));
    b.mouse(false, 0.02);
    b.hold(&[], 0.2);
    let m = get(b, 0, 0, 0);
    b.check(&format!("deux clics la mettent en croix (état {m:#x})"), meta(m) >> 4 == 2);
    b.g().inv[1] = Stack::new(PL_AUBIER as u16, 4);
    b.g().sel = 1;
    b.g().shape = 0;
    pose(b, p + IVec3::new(3, 0, 1));
    let q = [(3, 1), (-3, 1), (3, -1), (-3, -1)].iter().filter(|k| id(get(b, k.0, 0, k.1)) == PL_AUBIER).count();
    let n = b.g().inv[1].n;
    b.check(&format!("un clic, {q} blocs aux quatre coins, sac {n}"), q == 4 && n == 0);
    // sans réserve : seul le bloc posé apparaît
    b.g().inv[1] = Stack::new(PL_AUBIER as u16, 2);
    pose(b, p + IVec3::new(1, 0, 3));
    let q = [(1, 3), (-1, 3), (1, -3), (-1, -3)].iter().filter(|k| id(get(b, k.0, 0, k.1)) == PL_AUBIER).count();
    let fini = b.g().inv[1].empty();
    b.check(&format!("avec deux planches, deux blocs seulement ({q})"), q == 2 && fini);
    // casser reflète aussi, mais jamais le terrain
    b.look_at(c(p + IVec3::new(3, 0, 1)));
    b.hold(&[], 0.05);
    b.mouse(true, 3.0);
    let q = [(3, 1), (-3, 1), (3, -1), (-3, -1)].iter().filter(|k| id(get(b, k.0, 0, k.1)) == PL_AUBIER).count();
    b.check(&format!("casser l'un casse les quatre ({q} restent)"), q == 0);
    // rangements : reflétés à la pose, jamais cassés à distance
    b.g().put(p + IVec3::new(4, 0, 3), COFFRE as u16);
    b.g().inv[8] = Stack::new(COFFRE as u16, 9);
    b.g().refleter_pose(p + IVec3::new(4, 0, 3), COFFRE as u16);
    let d = id(get(b, -4, 0, 3));
    b.g().refleter_casse(p + IVec3::new(4, 0, 3), COFFRE as u16);
    let reste = id(get(b, -4, 0, 3));
    b.check("un coffre a son reflet, mais n'emporte pas l'autre quand on le casse", d == COFFRE && reste == COFFRE);
    let sol = get(b, -4, -1, 2);
    b.look_at(c(p + IVec3::new(4, -1, 2)) + DVec3::Y * 0.4);
    b.hold(&[], 0.05);
    let vise = b.g().aim.as_ref().map(|h| h.pos);
    b.g().break_block(p + IVec3::new(4, -1, 2), sol);
    b.g().refleter_casse(p + IVec3::new(4, -1, 2), sol);
    let autre = get(b, -4, -1, 2);
    b.check(&format!("creuser le sol n'ouvre pas de trou en face (visé {vise:?})"), autre == sol && sol != 0);
    // toutes les formes orientées : deux reflets rendent l'original
    let mut faux = 0;
    for i in 1..=EQUERRE { for m in 0..=255u8 {
        let s = state(i, m);
        let z = |s| crate::equerre::refleter(crate::equerre::refleter(s, true), true);
        let x = |s| crate::equerre::refleter(crate::equerre::refleter(s, false), false);
        let valide = match i { LENTILLE | MIROIR => m >> 4 < 6, TORCHE => m & 7 < 5, _ => true };
        if valide && (id(z(s)) != i || (def(s).sculpt && (x(s) != s || z(s) != s)) || (matches!(i, LENTILLE) && (x(s) != s || z(s) != s))) { faux += 1; }
    } }
    b.check(&format!("refléter deux fois rend le bloc d'origine ({faux} écarts)"), faux == 0);
    // la forme reflétée est géométriquement juste
    let mut ecart = 0;
    for sh in 1..8u8 { for r in 0..4u8 { for f in [false, true] { for z in [false, true] {
        let s = state(PL_AUBIER, shape_meta(sh, r, f));
        let (mut a, mut d) = (vec![], vec![]);
        shape_boxes(s, &mut a);
        shape_boxes(crate::equerre::refleter(s, z), &mut d);
        for k in &a {
            let w = if z { [k[0], k[1], 1.0 - k[5], k[3], k[4], 1.0 - k[2]] } else { [1.0 - k[3], k[1], k[2], 1.0 - k[0], k[4], k[5]] };
            if !d.iter().any(|q| q.iter().zip(&w).all(|(u, v)| (u - v).abs() < 1e-4)) { ecart += 1; }
        }
    } } } }
    b.check(&format!("les 56 formes orientées ont le bon reflet ({ecart} écarts)"), ecart == 0);
    // truelle et rechargement
    vide(b);
    b.g().put(p, EQUERRE as u16);
    for x in 2..5 { b.g().put(p + IVec3::new(x, 0, -2), BRIQUE_ROCHE as u16); }
    b.g().inv[0] = Stack::new(crate::items::TRUELLE, 1);
    b.g().inv[2] = Stack::new(BRIQUE_ROCHE as u16, 20);
    b.g().sel = 0;
    b.look_at(c(p + IVec3::new(3, 0, -2)) + DVec3::Z * 0.5);
    b.hold(&[], 0.1);
    b.mouse(false, 0.02);
    b.hold(&[], 0.8);
    let (a, d) = ((2..5).filter(|x| id(get(b, *x, 0, -1)) == BRIQUE_ROCHE).count(), (2..5).filter(|x| id(get(b, -*x, 0, -1)) == BRIQUE_ROCHE).count());
    b.check(&format!("la truelle se reflète aussi ({a} et {d})"), a == 3 && d == 3);
    b.g().save();
    let (dir, mt) = list_worlds().into_iter().find(|w| w.1.name == "Essai equerre").expect("monde listé");
    let g = Game::open(Some(dir), mt, 6);
    b.a.play(g);
    b.load();
    let n = b.g().reflets(p + IVec3::new(2, 0, 2), PL_AUBIER as u16).len();
    b.check(&format!("l'équerre agit encore après rechargement ({n} reflet)"), n == 1);
}
fn photo(b: &mut Bot) {
    let mut g = Game::create("Essai photo", "fanal", false, 6);
    g.meta.tips = 6;
    b.a.play(g);
    b.load();
    b.hold(&[], 0.5);
    let (p0, t0, x0) = { let g = b.g(); (g.pl.pos, g.time, g.expo) };
    b.press(K::KeyP);
    let on = b.a.photo.is_some();
    b.check("P ouvre le mode photo", on);
    if !on { return; }
    let (e0, h0) = { let p = b.a.photo.as_ref().unwrap(); (p.pos, b.a.game.as_ref().unwrap().time) };
    b.hold(&[K::KeyW, K::Space], 2.0);
    let e1 = b.a.photo.as_ref().unwrap().pos;
    let same = b.g().pl.pos == p0 && b.g().time == h0;
    b.check(&format!("l'œil avance de {:.1} blocs, le corps et l'heure ne bougent pas", (e1 - e0).length()), (e1 - e0).length() > 5.0 && same);
    b.hold(&[K::ArrowRight, K::ControlLeft], 2.0);
    let h = (b.g().time - h0) / crate::env::DAY * 24.0;
    b.check(&format!("la flèche avance l'heure de {h:.1} h"), h > 5.0);
    b.hold(&[K::KeyW, K::ControlLeft], 9.0);
    let l = (b.a.photo.as_ref().unwrap().pos - p0).length();
    b.check(&format!("l'œil reste à portée ({l:.0} blocs)"), l <= 90.5);
    b.look_at(p0);
    let q = b.g().pl.pos;
    b.a.photo.as_mut().unwrap().pos = q + DVec3::Y * 4.0;
    b.a.photo.as_mut().unwrap().pitch = -1.5;
    b.hold(&[K::KeyW, K::ControlLeft], 3.0);
    let e = b.a.photo.as_ref().unwrap().pos;
    let k = e.floor().as_ivec3();
    let s = b.g().world.get(k.x, k.y, k.z);
    b.check(&format!("l'œil s'arrête au sol ({:.2} blocs au-dessus des pieds)", e.y - q.y), !def(s).solid && e.y > q.y - 2.5);
    let shot = { b.mouse(true, 0.02); std::mem::take(&mut b.a.shot) };
    b.check("le clic déclenche", shot);
    b.press(K::KeyP);
    let g = b.a.game.as_ref().unwrap();
    let ok = b.a.photo.is_none() && g.oeil.is_none() && (g.time - t0).abs() < 3.0 && (g.expo - x0).abs() < 0.3 && (g.pl.pos - p0).length() < 0.2;
    b.check("P rend la main : heure, place et regard retrouvés", ok);
    b.press(K::KeyP);
    b.press(K::Escape);
    let ok = b.a.photo.is_none() && b.a.screen == crate::app::Screen::Play;
    b.check("Échap referme sans ouvrir la pause", ok);
}
fn mer(b: &mut Bot) {
    use crate::gen::SEA;
    let g = Game::create("Essai mer", "fanal", false, 6);
    let l = {
        let mut l = crate::ruins::temples(&g.world.gen, 0, 0, 6);
        l.sort_by_key(|c| c[0].abs() + c[2].abs());
        l
    };
    b.check(&format!("{} temples noyés dans un rayon de 1 700 blocs", l.len()), l.len() >= 3);
    let c = l[0];
    let mut g = g;
    g.meta.tips = 6;
    g.pl.pos = DVec3::new(c[0] as f64 + 0.5, SEA as f64 + 1.0, c[2] as f64 + 12.5);
    g.pl.prev = g.pl.pos;
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.g().mobs.clear();
    b.g().freeze_time = true;
    b.g().time = env_time(1, 12.0);
    // mise à l'eau à la nage, puis embarquement
    b.g().inv[0] = Stack::new(crate::items::BARQUE, 1);
    b.g().sel = 0;
    b.hold(&[K::Space], 2.0);
    b.g().pl.yaw = 0.0;
    b.g().pl.pitch = -0.55;
    b.hold(&[K::Space], 0.1);
    b.mouse(false, 0.02);
    b.hold(&[K::Space], 0.5);
    let n = b.g().barques.len();
    let reste = b.g().inv[0].n;
    b.check(&format!("la barque se pose sur l'eau depuis l'eau ({n}, reste {reste})"), n == 1 && reste == 0);
    if n == 0 { return; }
    let p = b.g().barques[0].p;
    b.look_at(p + DVec3::Y * 0.3);
    b.hold(&[K::Space], 0.05);
    b.mouse(false, 0.02);
    b.hold(&[], 1.0);
    let (bord, y, eau) = { let g = b.g(); (g.bord, g.barques[0].p.y, g.pl.water) };
    b.check(&format!("un clic embarque, la coque flotte à {y:.2}"), bord == Some(0) && (y - (SEA as f64 + 0.875)).abs() < 0.12 && !eau);
    // ramer, virer
    let (p0, y0) = { let b = &b.g().barques[0]; (b.p, b.yaw) };
    b.hold(&[K::KeyW, K::ControlLeft], 5.0);
    let (p1, v) = { let b = &b.g().barques[0]; (b.p, b.v.length()) };
    b.hold(&[K::KeyW, K::KeyD], 2.0);
    let y1 = b.g().barques[0].yaw;
    b.check(&format!("cinq secondes de rame : {:.1} blocs, {v:.1} blocs/s, virage de {:.0}°", (p1 - p0).length(), (y1 - y0).to_degrees()), (p1 - p0).length() > 18.0 && v > 6.7 && v < 9.5 && y1 < y0 - 0.5);
    let e = (b.g().pl.pos - b.g().barques[0].siege()).length();
    b.check(&format!("le rameur reste assis (écart {e:.3})"), e < 0.02);
    // la lampe de proue éclaire et compose la pierre de veille
    let gl = b.g().glow();
    b.check(&format!("sans fanal, la proue éclaire à {:.0} blocs", gl.r), gl.r == 11.0);
    // descente
    b.hold(&[K::ShiftLeft], 0.1);
    b.hold(&[], 0.2);
    let hors = b.g().bord.is_none();
    b.check("Maj fait descendre", hors);
    // contre un mur : pas de traversée
    let q = { let b = &mut b.g().barques[0]; b.v = Default::default(); b.yaw = 0.0; b.prev_yaw = 0.0; b.p.floor().as_ivec3() };
    for x in -4..=4 { for y in -1..=2 { b.g().world.set(q.x + x, SEA + y, q.z - 5, ROCHE as u16); } }
    b.g().bord = Some(0);
    b.hold(&[K::KeyW, K::ControlLeft], 3.0);
    let z = b.g().barques[0].p.z;
    b.check(&format!("un mur l'arrête ({:.2} blocs avant la paroi)", z - (q.z - 4) as f64), z > (q.z - 4) as f64 + 0.5 && z < (q.z - 1) as f64);
    // plongée : le souffle baisse, puis revient près d'un évent
    b.g().bord = None;
    let d = DVec3::new(c[0] as f64 + 0.5, c[1] as f64 + 2.0, c[2] as f64 + 14.5);
    b.g().pl.pos = d;
    b.g().pl.prev = d;
    b.g().pl.vel = Default::default();
    b.hold(&[K::ShiftLeft], 4.0);
    let a0 = b.g().air;
    let d = DVec3::new(c[0] as f64 + 3.5, c[1] as f64 + 2.2, c[2] as f64 + 1.5);
    b.g().pl.pos = d;
    b.g().pl.prev = d;
    b.hold(&[K::ShiftLeft], 2.5);
    let (a1, sous) = (b.g().air, b.g().pl.eye_water);
    b.check(&format!("souffle : {a0:.1} après quatre secondes, {a1:.1} près de l'évent, toujours sous l'eau"), a0 < 9.0 && a1 > 11.5 && sous);
    // coffre du temple
    let k = IVec3::new(c[0], c[1] + 3, c[2]);
    let s = b.g().world.get(k.x, k.y, k.z);
    b.g().activate(k, s);
    let n = b.g().chests.get(&(k.x, k.y, k.z)).map_or(0, |v| v.iter().filter(|s| !s.empty()).count());
    b.g().open = None;
    b.check(&format!("le coffre du temple contient {n} trésors"), id(s) == COFFRE && n >= 4);
    // méduses : elles restent dans l'eau et montent la nuit
    b.g().time = env_time(1, 23.0);
    for i in 0..6 { b.g().spawn(crate::mobs::MEDUSE, DVec3::new(c[0] as f64 + 3.0 * i as f64 - 8.0, c[1] as f64 + 9.0, c[2] as f64 + 16.0)); }
    let y0: f64 = b.g().mobs.iter().map(|m| m.p.y).sum::<f64>() / 6.0;
    b.g().meta.creative = true;
    b.hold(&[], 22.0);
    let l: Vec<f64> = b.g().mobs.iter().filter(|m| m.k == crate::mobs::MEDUSE).map(|m| m.p.y).collect();
    let y1 = l.iter().sum::<f64>() / l.len().max(1) as f64;
    let max = l.iter().cloned().fold(0.0, f64::max);
    b.check(&format!("{} méduses montent la nuit de {y0:.1} à {y1:.1}, sans sortir ({max:.1})", l.len()), l.len() == 6 && max < SEA as f64 + 0.6 && y1 > SEA as f64 - 7.0);
    b.g().meta.creative = false;
    // reprise
    let p = b.g().barques[0].p;
    b.g().save();
    let (dir, mt) = list_worlds().into_iter().find(|w| w.1.name == "Essai mer").expect("monde listé");
    let g = Game::open(Some(dir), mt, 6);
    b.a.play(g);
    b.load();
    b.hold(&[], 0.5);
    let e = b.g().barques.first().map_or(99.0, |b| (b.p - p).length());
    b.check(&format!("la barque attend après reprise (écart {e:.2})"), e < 0.3);
}
fn hameau(b: &mut Bot) {
    use crate::hameaux as ham;
    let mut g = Game::create("Essai hameau", "fanal", false, 6);
    g.meta.tips = 6;
    let c = [-46, 78, -52];
    g.pl.pos = DVec3::new(c[0] as f64 + 3.5, c[1] as f64 + 3.0, c[2] as f64 + 3.5);
    g.pl.prev = g.pl.pos;
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.g().mobs.clear();
    b.g().freeze_time = true;
    b.g().time = env_time(1, 12.0);
    b.hold(&[], 1.0);
    let l = ham::lampadaires(&b.g().world.gen, c);
    let posts: Vec<IVec3> = l.into_iter().filter(|q| id(b.g().world.get(q.x, q.y - 1, q.z)) == PL_SAULE).collect();
    let v = |b: &mut Bot| b.g().mobs.iter().filter(|m| m.k == crate::mobs::VEILLEUR).count();
    let n0 = v(b);
    b.check(&format!("hameau éteint : {} lampadaires, {n0} habitant", posts.len()), !posts.is_empty() && n0 == 0 && b.a.game.as_ref().unwrap().meta.habites.is_empty());
    for q in &posts { b.g().put(*q, LANTERNE as u16); }
    b.hold(&[], 1.2);
    let n = v(b);
    let set = b.g().meta.habites.clone();
    b.check(&format!("tous rallumés : le hameau revit, {n} habitants"), set == vec![c] && n == 3);
    let w = b.g().warded(DVec3::new(c[0] as f64, c[1] as f64, c[2] as f64 + 20.0));
    b.check("l'encre n'y monte plus", w);
    // ils flânent sans s'éloigner ni se noyer
    b.g().pl.pos += DVec3::Y * 30.0;
    b.g().pl.fly = true;
    let a: Vec<DVec3> = b.g().mobs.iter().filter(|m| m.k == crate::mobs::VEILLEUR).map(|m| m.p).collect();
    let mut loin: f64 = 0.0;
    let mut pas: f64 = 0.0;
    for _ in 0..40 {
        b.hold(&[], 0.5);
        b.g().pl.pos.y = c[1] as f64 + 33.0;
        for (i, m) in b.g().mobs.iter().filter(|m| m.k == crate::mobs::VEILLEUR).enumerate() {
            loin = loin.max((m.p.x - c[0] as f64).hypot(m.p.z - c[2] as f64));
            pas = pas.max(a.get(i).map_or(0.0, |a| (m.p - *a).length()));
        }
    }
    let n = v(b);
    b.check(&format!("ils se promènent ({pas:.1} blocs) sans quitter le hameau ({loin:.1})"), n == 3 && pas > 2.0 && loin < 20.0);
    // conversation : viser et clic droit
    b.g().pl.fly = false;
    b.g().inv = vec![Stack::default(); 36];
    let p = b.g().mobs.iter().find(|m| m.k == crate::mobs::VEILLEUR).unwrap().p;
    let o = [DVec3::X, -DVec3::X, DVec3::Z, -DVec3::Z].into_iter().map(|d| p + d * 1.8 + DVec3::Y * 0.1).find(|q| { let q = q.floor().as_ivec3(); (0..2).all(|k| !def(b.a.game.as_ref().unwrap().world.get(q.x, q.y + k, q.z)).solid) }).unwrap_or(p + DVec3::X * 1.8);
    b.g().pl.pos = o;
    b.g().pl.prev = o;
    b.g().pl.vel = Default::default();
    b.g().pl.peak = o.y;
    b.g().hp = 20.0;
    b.hold(&[], 0.2);
    let vie = b.g().hp;
    let p = b.g().mobs.iter().filter(|m| m.k == crate::mobs::VEILLEUR).min_by(|a, b| (a.p - o).length().total_cmp(&(b.p - o).length())).unwrap().p;
    b.look_at(p + DVec3::Y * 1.3);
    b.hold(&[], 0.05);
    b.mouse(false, 0.02);
    let t = b.g().open;
    b.check(&format!("un clic ouvre le troc ({t:?}, vie {vie})"), matches!(t, Some(crate::survie::Open::Troc(q, _)) if q == c));
    b.g().open = None;
    // troc : prix exact, limite du jour, renouvellement à l'aube
    let m = ham::habitants(c)[0];
    let ((a, n), (r, k)) = ham::offres(m)[1];
    b.g().inv[0] = Stack::new(a, 1);
    let sans = b.g().troquer(c, m, 1);
    b.g().inv[0] = Stack::default();
    crate::items::give(&mut b.g().inv, Stack::new(a, n * 6));
    let mut faits = 0;
    while b.g().troquer(c, m, 1) { faits += 1; }
    let (ra, rr) = (crate::items::count(&b.g().inv, &|i| i == a), crate::items::count(&b.g().inv, &|i| i == r));
    b.check(&format!("troc : refus sans le prix, puis {faits} échanges, {rr} reçus, {ra} restants"), !sans && faits == ham::PAR_JOUR as u32 && rr == faits * k as u32 && ra == n as u32 * 2);
    b.g().time = env_time(2, 12.0);
    let neuf = b.g().restant(c, m, 1);
    b.check(&format!("le lendemain, {neuf} échanges de nouveau"), neuf == ham::PAR_JOUR);
    // renseignements du cartographe
    let vus = b.g().meta.seen.len() + b.g().meta.lieux.len();
    b.g().inv[20] = Stack::new(crate::items::ECLAT, 8);
    let (x, y) = (b.g().troquer(c, 3, 3), b.g().troquer(c, 3, 4));
    let d = b.g().meta.seen.len() + b.g().meta.lieux.len() - vus;
    b.check(&format!("le cartographe situe un phare et une épave ({d} lieux)"), x && y && d == 2);
    // ils relèvent les maisons
    let plan = crate::ruins::chantier(&b.g().world.gen, c);
    b.g().meta.chantiers = vec![(c, 0, b.g().time)];
    b.g().freeze_time = false;
    b.g().time = env_time(2, 9.0);
    b.g().meta.chantiers[0].2 = b.g().time;
    b.g().pl.fly = true;
    b.g().pl.pos = DVec3::new(c[0] as f64, c[1] as f64 + 16.0, c[2] as f64);
    // une case gardée par le joueur
    let mien = plan.iter().position(|k| k.1 == 0 && def(k.2).solid).unwrap();
    b.g().put(plan[mien].0, LAINE_ROUGE as u16);
    let mut pres = 0;
    for _ in 0..90 {
        b.hold(&[], 1.0);
        b.g().pl.pos.y = c[1] as f64 + 16.0;
        b.g().hp = 20.0;
        let n = b.g().meta.chantiers[0].1 as usize;
        if n > 0 { let q = plan[n - 1].0.as_dvec3(); if b.g().mobs.iter().any(|m| m.k == crate::mobs::VEILLEUR && (m.p - q).length() < 11.0) { pres += 1; } }
    }
    let n = b.g().meta.chantiers[0].1;
    b.check(&format!("au travail : {n} pierres remises en 90 s, un habitant sur place {pres} s"), n >= 6 && n <= 14 && pres > 40);
    // deux jours passés ailleurs
    b.g().time += 2.0 * crate::env::DAY;
    b.hold(&[], 25.0);
    let fait = plan.iter().filter(|k| b.a.game.as_ref().unwrap().world.get(k.0.x, k.0.y, k.0.z) == k.2).count();
    let (s, n) = (b.g().world.get(plan[mien].0.x, plan[mien].0.y, plan[mien].0.z), b.g().meta.chantiers[0].1);
    b.check(&format!("deux jours plus tard : {fait} cases sur {} rebâties (compteur {n})", plan.len()), n as usize == plan.len() && fait * 100 >= plan.len() * 95);
    b.check("ce que le joueur a posé reste en place", id(s) == LAINE_ROUGE);
    // le soir venu, ils lâchent leurs lanternes
    b.g().time = env_time(5, 19.1);
    b.hold(&[], 30.0);
    let l = b.g().meta.celestes.clone();
    let t = b.g().time;
    let h = l.iter().map(|l| crate::celeste::place(l, t).y - l.0[1]).fold(0.0, f64::max);
    b.check(&format!("hameau rebâti : {} lanternes montent au soir, la plus haute à {h:.0} blocs", l.len()), l.len() >= 6 && h > 25.0);
    b.g().freeze_time = true;
    b.g().time = env_time(5, 12.0);
    // reprise
    b.g().save();
    let (dir, mt) = list_worlds().into_iter().find(|w| w.1.name == "Essai hameau").expect("monde listé");
    let ok = mt.habites == vec![c] && !mt.troc.is_empty() && mt.chantiers.len() == 1;
    let g = Game::open(Some(dir), mt, 6);
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.hold(&[], 1.5);
    let n = v(b);
    b.check(&format!("après reprise, {n} habitants attendent"), ok && n == 3);
}
fn rayon(b: &mut Bot) {
    let mut g = Game::create("Essai rayon", "fanal", false, 6);
    g.meta.tips = 6;
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.g().mobs.clear();
    b.g().freeze_time = true;
    b.g().time = env_time(1, 22.0);
    let p = arena(b, 4);
    // couloir dégagé en hauteur, loin de tout
    let o = IVec3::new(p.x, p.y + 60, p.z);
    for x in -5..=5 { for z in -34..=6 { for y in -1..=4 { b.g().world.set(o.x + x, o.y + y, o.z + z, if y < 0 { ROCHE as u16 } else { 0 }); } } }
    b.g().pl.pos = o.as_dvec3() + DVec3::new(0.5, 0.01, 2.5);
    b.g().pl.prev = b.g().pl.pos;
    b.hold(&[], 0.3);
    let ray = |b: &mut Bot, k: IVec3| b.g().optique.rais.get(&[k.x, k.y, k.z]).map_or(0, |r| r.len());
    // posée à la main : elle vise où l'on regarde
    b.g().inv[0] = Stack::new(LENTILLE as u16, 4);
    b.g().sel = 0;
    let l = o + IVec3::new(0, 0, -1);
    b.look_at(c(l - IVec3::Y) + DVec3::Y * 0.5);
    b.hold(&[], 0.05);
    b.mouse(false, 0.02);
    let s = b.g().world.get(l.x, l.y, l.z);
    b.hold(&[], 0.3);
    let r0 = ray(b, l);
    b.check(&format!("la lentille posée vise au loin (état {s:#x}), éteinte sans lumière : rayon {r0}"), id(s) == LENTILLE && crate::optique::sens(s) != IVec3::ZERO && r0 == 0);
    b.g().put(l, state(LENTILLE, 5 << 4));
    // le plein soleil dans le dos suffit
    b.g().time = env_time(1, 12.0);
    b.hold(&[], 0.8);
    let jour = ray(b, l);
    b.g().time = env_time(1, 22.0);
    b.hold(&[], 0.8);
    let nuit = ray(b, l);
    b.check(&format!("elle projette le soleil de midi ({jour}) et s'éteint la nuit ({nuit})"), jour == 24 && nuit == 0);
    // une torche dans le dos
    b.g().put(l + IVec3::Z, TORCHE as u16);
    b.hold(&[], 0.8);
    let r = ray(b, l);
    let lum = b.g().world.block_light(l.x, l.y, l.z - 20);
    b.check(&format!("torche derrière : rayon de {r} cases, lumière {lum} à 20 blocs"), r == 24 && lum >= 12);
    // un voile au loin se compose et arrête le rayon
    let v = l - IVec3::Z * 15;
    b.g().put(v, VOILE as u16);
    b.hold(&[], 0.5);
    let g = b.g().glow();
    let solid = crate::player::phase_solid(&b.g().world, VOILE as u16, v.x, v.y, v.z, &g);
    let r = ray(b, l);
    b.check(&format!("la pierre de veille devient solide à 15 blocs et borne le rayon ({r})"), solid && r == 14);
    // le joueur coupe le rayon
    b.g().pl.pos = (l - IVec3::Z * 6).as_dvec3() + DVec3::new(0.5, 0.01, 0.5);
    b.g().pl.prev = b.g().pl.pos;
    b.hold(&[], 0.6);
    let g = b.g().glow();
    let open = !crate::player::phase_solid(&b.g().world, VOILE as u16, v.x, v.y, v.z, &g);
    let r = ray(b, l);
    b.check(&format!("un corps le coupe : rayon {r}, le passage s'ouvre"), open && r <= 6);
    b.g().pl.pos.x += 3.0;
    b.g().pl.prev = b.g().pl.pos;
    b.hold(&[], 0.6);
    let r = ray(b, l);
    b.check(&format!("il se rétablit quand on s'écarte ({r})"), r == 14);
    // relais : une seconde lentille dont le dos est baigné par le premier rayon
    let m = l - IVec3::Z * 8 + IVec3::X;
    b.g().put(m, state(LENTILLE, 0));
    b.hold(&[], 0.6);
    let r2 = ray(b, m);
    b.check(&format!("une lentille au bord du rayon le relaie ({r2} cases)"), r2 == 24);
    // sauvegarde et reprise
    b.g().save();
    let (dir, mt) = list_worlds().into_iter().find(|w| w.1.name == "Essai rayon").expect("monde listé");
    let g = Game::open(Some(dir), mt, 6);
    b.a.play(g);
    b.g().no_spawn = true;
    b.g().freeze_time = true;
    b.load();
    b.hold(&[], 0.5);
    let (a, e) = (ray(b, l), ray(b, m));
    b.check(&format!("rayons retrouvés après rechargement ({a}, {e})"), a == 14 && e == 24);
    // retirer la lentille éteint tout, y compris le relais
    let s = b.g().world.get(l.x, l.y, l.z);
    b.g().break_block(l, s);
    b.hold(&[], 1.0);
    let mut left = 0;
    for x in -5..=30 { for z in -34..=6 { left += (id(b.g().world.get(o.x + x, o.y, o.z + z)) == RAYON) as u32; } }
    let k = ray(b, m);
    b.check(&format!("lentille retirée : {left} case éclairée, relais {k}"), left == 0 && k == 0);
    // veilleuse
    let q = o + IVec3::new(-3, 0, 0);
    b.g().time = env_time(1, 12.0);
    b.g().put(l + IVec3::Z, 0);
    b.g().put(q, VEILLEUSE as u16);
    b.hold(&[], 0.3);
    let day = b.g().world.block_light(q.x, q.y + 1, q.z);
    b.g().time = env_time(1, 22.0);
    b.hold(&[], 0.4);
    let night = b.g().world.block_light(q.x, q.y + 1, q.z);
    b.check(&format!("la veilleuse dort le jour ({day}) et s'allume la nuit ({night})"), day == 0 && night >= 13);
}
/// Mémoire vive occupée, en Mio ; mesurée sous Windows seulement.
#[cfg(not(windows))]
pub fn mem() -> f64 { 0.0 }
#[cfg(windows)]
pub fn mem() -> f64 {
    #[repr(C)]
    #[derive(Default)]
    struct C { cb: u32, faults: u32, v: [usize; 8] }
    #[link(name = "kernel32")]
    extern "system" { fn GetCurrentProcess() -> isize; fn K32GetProcessMemoryInfo(h: isize, c: *mut C, cb: u32) -> i32; }
    let mut c = C::default();
    let n = std::mem::size_of::<C>() as u32;
    c.cb = n;
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, n); }
    // v[1] : espace de travail, v[6] : mémoire privée
    c.v[6] as f64 / 1_048_576.0
}
/// Un singe au clavier : gestes au hasard, longs voyages, sauvegardes et reprises. Rien ne doit casser.
fn singe(b: &mut Bot, n: u32) {
    let mut r = crate::noise::Rng::new(n as u64 * 7919);
    let creative = n % 2 == 0;
    let name = format!("Singe {n}");
    let g = Game::create(&name, &format!("singe{n}"), creative, 5);
    b.a.play(g);
    b.load();
    let t0 = std::time::Instant::now();
    let all = crate::items::all();
    let keys = [K::KeyW, K::KeyA, K::KeyS, K::KeyD, K::Space, K::ShiftLeft, K::ControlLeft, K::KeyE, K::KeyR, K::KeyL, K::KeyG, K::KeyF, K::KeyJ, K::KeyV, K::KeyC, K::KeyT, K::KeyU, K::Escape, K::F1, K::F3, K::Digit1, K::Digit5, K::Digit9];
    let (mut frames, mut trips, mut saves, mut deaths, mut worst) = (0u32, 0, 0, 0, 0.0f32);
    let mut bad = vec![];
    let mut m0 = 0.0;
    let mut curve = vec![];
    b.skim = true;
    while t0.elapsed().as_secs_f32() < 45.0 {
        let mut i = Input::default();
        for k in &keys { if r.f() < if matches!(k, K::KeyW) { 0.6 } else { 0.07 } { i.held.insert(*k); i.pressed.push(*k); } }
        i.lmb = r.f() < 0.45;
        i.lmb_p = i.lmb;
        i.rmb = r.f() < 0.35;
        i.rmb_p = i.rmb;
        i.mmb_p = r.f() < 0.05;
        i.wheel = if r.f() < 0.2 { (r.f() * 5.0 - 2.5).round() } else { 0.0 };
        // la souris évite « Effacer » et « Quitter »
        if b.a.screen != Screen::Play && b.a.screen != Screen::Pause { b.a.screen = Screen::Play; }
        i.mouse = (r.f() * 640.0, r.f() * 194.0);
        i.look = (r.f() * 160.0 - 80.0, r.f() * 90.0 - 45.0);
        for f in 0..(4.0 + r.f() * 36.0) as u32 {
            let t = std::time::Instant::now();
            b.tick(&mut i);
            if f % 9 == 0 { i.look = (r.f() * 160.0 - 80.0, r.f() * 90.0 - 45.0); }
            if frames > 200 { worst = worst.max(t.elapsed().as_secs_f32() * 1000.0); }
            frames += 1;
        }
        if b.a.game.is_none() { bad.push("jeu perdu".into()); break; }
        let g = b.g();
        let p = g.pl.pos;
        if !p.is_finite() || p.y < -40.0 || p.y > 2000.0 { bad.push(format!("position {p:?}")); break; }
        if g.inv.iter().any(|s| s.n > crate::items::max_stack(s.id) && !s.empty()) { bad.push(format!("pile trop haute {:?}", g.inv.iter().find(|s| s.n > crate::items::max_stack(s.id)))); break; }
        if !g.hp.is_finite() || g.hp > 20.0 || g.food > 20.0 || g.food < 0.0 { bad.push(format!("santé {} faim {}", g.hp, g.food)); break; }
        if r.f() < 0.10 { let k = (r.f() * 27.0) as usize; let id = all[(r.f() * all.len() as f32) as usize % all.len()]; g.inv[k] = Stack::new(id, crate::items::max_stack(id)); }
        if r.f() < 0.02 { g.time += 300.0 * r.f() as f64; }
        if g.hp <= 0.0 { deaths += 1; b.a.game.as_mut().unwrap().respawn(); }
        if r.f() < 0.012 {
            trips += 1;
            let g = b.g();
            g.pl.pos = DVec3::new((r.f() as f64 - 0.5) * 9000.0, 150.0, (r.f() as f64 - 0.5) * 9000.0);
            g.pl.prev = g.pl.pos;
            b.a.screen = Screen::Play;
            b.load();
            if trips == 2 { m0 = mem(); }
            if trips % 6 == 0 { curve.push(mem() as u32); }
        }
        if r.f() < 0.008 {
            saves += 1;
            b.g().open = None;
            b.g().save();
            let (hp, inv) = (b.g().hp, b.g().inv.clone());
            let Some((dir, m)) = list_worlds().into_iter().find(|w| w.1.name == name) else { bad.push("monde introuvable".into()); break };
            let g = Game::open(Some(dir), m, 5);
            b.a.play(g);
            if b.g().inv != inv || (b.g().hp - hp).abs() > 3.0 { let d: Vec<_> = inv.iter().zip(&b.g().inv).enumerate().filter(|(_, (a, c))| a != c).map(|(i, (a, c))| (i, *a, *c)).collect(); bad.push(format!("reprise différente : santé {hp} -> {}, sac {d:?}", b.g().hp)); break; }
            b.load();
        }
    }
    let m = mem();
    b.check(&format!("{} : {frames} pas de jeu, {trips} voyages, {saves} reprises, {deaths} morts, {bad:?}", if creative { "créatif" } else { "survie" }), bad.is_empty() && frames > 1500);
    b.check(&format!("mémoire : {m0:.0} puis {m:.0} Mio ; pas le plus lent {worst:.0} ms ; courbe {curve:?}"), m0 == 0.0 || m < m0 * 1.8 + 200.0);
}
/// Truelle, clic du milieu : les gestes du bâtisseur.
fn batir(b: &mut Bot) {
    let l = crate::items::all();
    let mut u = l.clone();
    u.sort();
    u.dedup();
    let n: Vec<usize> = (0..4).map(|k| l.iter().filter(|i| crate::items::rayon(**i) == k).count()).collect();
    b.check(&format!("catalogue : {} objets sans doublon, rayons {n:?}", l.len()), u.len() == l.len() && n.iter().all(|k| *k > 8));
    use crate::items as it;
    let mut g = Game::create("Essai batir", "fanal", false, 5);
    g.meta.tips = 6;
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.g().mobs.clear();
    let p = arena(b, 9);
    let pl = PL_AUBIER as u16;
    // une rangée de cinq planches devant le joueur
    for x in -2..=2 { b.g().world.set(p.x + x, p.y, p.z - 3, pl); }
    b.g().inv[0] = Stack::new(it::TRUELLE, 1);
    b.g().inv[20] = Stack::new(pl, 12);
    b.g().sel = 0;
    let n = |b: &mut Bot| it::count(&b.g().inv, &|i| i == PL_AUBIER as u16);
    let row = |b: &mut Bot, y: i32, z: i32| (-2..=2).filter(|x| b.g().world.get(p.x + x, p.y + y, p.z + z) == PL_AUBIER as u16).count();
    b.look_at(c(p + IVec3::new(0, 0, -3)) + DVec3::Y * 0.5);
    b.hold(&[], 0.1);
    let plan = b.g().truelle.plan.len();
    b.check(&format!("la truelle annonce {plan} blocs sur la rangée"), plan == 5);
    b.mouse(false, 0.02);
    b.hold(&[], 0.4);
    let (r, k) = (row(b, 1, -3), n(b));
    b.check(&format!("un clic monte le mur d'un rang ({r} posés, {k} planches restantes)"), r == 5 && k == 7);
    // face avant du mur : 10 cases visibles, 7 planches en réserve
    b.look_at(c(p + IVec3::new(0, 1, -3)) + DVec3::Z * 0.5);
    b.hold(&[], 0.1);
    let plan = b.g().truelle.plan.len();
    b.mouse(false, 0.02);
    b.hold(&[], 0.5);
    let (r, k) = (row(b, 0, -2) + row(b, 1, -2), n(b));
    b.check(&format!("jamais plus que la réserve ({plan} annoncés, {r} posés, {k} restantes)"), plan == 7 && r == 7 && k == 0);
    // accroupi : une seule rangée sur un sol, sans emmurer le joueur
    for x in -3..=3 { for z in -1..=3 { b.g().world.set(p.x + x, p.y - 1, p.z + z, ROCHE as u16); } }
    b.g().inv[20] = Stack::new(ROCHE as u16, 40);
    b.g().pl.yaw = std::f32::consts::PI;
    b.hold(&[K::ShiftLeft], 0.3);
    b.look_at(c(p + IVec3::new(0, -1, 2)) + DVec3::Y * 0.5);
    b.hold(&[K::ShiftLeft], 0.1);
    let one = b.g().truelle.plan.len();
    b.hold(&[], 0.4);
    b.look_at(c(p + IVec3::new(0, -1, 2)) + DVec3::Y * 0.5);
    b.hold(&[], 0.1);
    let all = b.g().truelle.plan.clone();
    let me = b.g().pl.pos.floor().as_ivec3();
    b.check(&format!("accroupi {one} cases, debout {} ; la case du joueur reste libre", all.len()), one == 7 && all.len() == 32 && !all.contains(&me));
    // clic du milieu : ramène le bloc visé en main
    b.g().inv[25] = Stack::new(BRIQUE as u16, 9);
    b.g().world.set(p.x, p.y + 1, p.z + 3, BRIQUE as u16);
    b.look_at(c(p + IVec3::new(0, 1, 3)));
    b.hold(&[], 0.05);
    b.tick(&mut Input { mmb_p: true, ..Default::default() });
    let h = b.g().held();
    b.check(&format!("clic du milieu : {} ×{} en main", it::name(h.id), h.n), h.id == BRIQUE as u16 && h.n == 9);
}
/// Le monde d'en dessous : quatre milieux, lianes qui tombent, roche ardente.
fn grotte(b: &mut Bot) {
    let mut g = Game::create("Essai grotte", "fanal", false, 5);
    g.meta.tips = 6;
    b.a.play(g);
    b.load();
    b.g().no_spawn = true;
    b.g().mobs.clear();
    let p = b.g().pl.pos.floor().as_ivec3();
    // comptage dans le monde généré autour du départ
    let kinds = [LIANE, MOUSSE, MAGMA, AMETHE, STALACTITE, STALAGMITE];
    let mut n = [0u32; 6];
    let mut lone = 0;
    for x in -140..140 { for z in -140..140 {
        if !b.g().world.loaded(p.x + x, p.z + z) { continue; }
        for y in 4..64 {
            let w = &b.g().world;
            let q = id(w.get(p.x + x, y, p.z + z));
            let Some(i) = kinds.iter().position(|k| *k == q) else { continue };
            n[i] += 1;
            let hang = |s: State| def(s).solid || matches!(id(s), LIANE | STALACTITE);
            if i == 0 || i == 4 { lone += !hang(w.get(p.x + x, y + 1, p.z + z)) as u32; }
            if i == 5 { lone += !def(w.get(p.x + x, y - 1, p.z + z)).solid as u32; }
        }
    } }
    b.check(&format!("les quatre milieux existent autour du départ : {n:?}"), n.iter().all(|k| *k > 0));
    b.check(&format!("rien ne pend ni ne pousse dans le vide ({lone})"), lone == 0);
    // une liane tombe entière quand on casse son attache
    let p = arena(b, 6);
    let r = p + IVec3::new(0, 4, -2);
    b.g().world.set(r.x, r.y, r.z, ROCHE as u16);
    for k in 1..4 { b.g().world.set(r.x, r.y - k, r.z, LIANE as u16); }
    b.hold(&[], 0.1);
    let l = b.g().world.block_light(p.x, p.y + 1, p.z - 1);
    b.check(&format!("la liane éclaire ({l})"), l >= 6);
    let s = b.g().world.get(r.x, r.y, r.z);
    b.g().break_block(r, s);
    b.hold(&[], 0.4);
    let left = (0..4).filter(|k| b.g().world.get(r.x, r.y - k, r.z) != 0).count();
    b.check(&format!("sans attache, elle tombe ({left} restants)"), left == 0);
    // roche ardente
    for x in -2..=2 { for z in -2..=2 { b.g().world.set(p.x + x, p.y - 1, p.z + z, MAGMA as u16); } }
    b.g().hp = 20.0;
    b.g().food = 10.0;
    b.hold(&[K::ShiftLeft], 3.0);
    let a = b.g().hp;
    b.hold(&[], 3.0);
    let c1 = b.g().hp;
    b.check(&format!("roche ardente : accroupi {a}, debout {c1}"), a == 20.0 && (15.0..=18.0).contains(&c1));
}
// ---------------------------------------------------------------- partie complète
/// Marche vers un point avec les seules touches ; saute quand quelque chose bloque.
fn walk(b: &mut Bot, to: DVec3, near: f64, max: f32) -> bool {
    let mut t = 0.0;
    let mut stuck = 0;
    while t < max {
        let p = b.g().pl.pos;
        let d = DVec3::new(to.x - p.x, 0.0, to.z - p.z);
        if d.length() < near { return true; }
        let side = if stuck > 14 { if stuck / 14 % 2 == 0 { 1.1 } else { -1.1 } } else { 0.0 };
        b.g().pl.yaw = (-d.x).atan2(-d.z) as f32 + side;
        b.g().pl.pitch = -0.2;
        if d.length() < 0.9 && stuck == 0 { b.hold(&[K::KeyW, K::ShiftLeft], 0.05); }
        else if stuck > 0 { b.hold(&[K::KeyW, K::Space], 0.1); } else { b.hold(&[K::KeyW], 0.1); }
        let q = b.g().pl.pos;
        let m = (q.x - p.x).hypot(q.z - p.z);
        stuck = if m < if d.length() < 0.9 { 0.01 } else { 0.12 } { stuck + 1 } else if stuck > 14 { stuck + 1 } else { 0 };
        if stuck > 70 { stuck = 0; }
        t += 0.1;
    }
    false
}
fn aimed(b: &mut Bot) -> Option<(IVec3, IVec3)> {
    b.hold(&[], 0.034);
    b.g().aim.as_ref().map(|h| (h.pos, h.n))
}
/// Casse un bloc en le visant ; vrai si le bloc a disparu.
fn dig(b: &mut Bot, q: IVec3) -> bool {
    for _ in 0..4 {
        if b.g().world.get(q.x, q.y, q.z) == 0 { return true; }
        b.look_at(c(q));
        let Some((p, _)) = aimed(b) else { return false };
        // une feuille devant ? on l'écarte d'abord
        let mut i = Input { lmb: true, lmb_p: true, ..Default::default() };
        let mut f = 0;
        while b.g().world.get(p.x, p.y, p.z) != 0 && f < 420 { b.tick(&mut i); f += 1; }
        b.tick(&mut Input::default());
        b.hold(&[], 0.12);
    }
    b.g().world.get(q.x, q.y, q.z) == 0
}
fn hold_item(b: &mut Bot, f: &dyn Fn(u16) -> bool) -> bool {
    let g = b.g();
    let Some(i) = g.inv.iter().position(|s| !s.empty() && f(s.id)) else { return false };
    if i < 9 { g.sel = i; } else { g.inv.swap(4, i); g.sel = 4; }
    true
}
/// Arrache la plante qui occuperait une case (une fleur ne se laisse pas recouvrir).
fn clear(b: &mut Bot, q: IVec3) {
    let s = b.g().world.get(q.x, q.y, q.z);
    if s != 0 && !def(s).solid && !replaceable(s) { dig(b, q); }
}
/// Pose le bloc tenu dans une case, en cherchant une face voisine visible.
fn put_at(b: &mut Bot, q: IVec3) -> bool {
    let solid = |b: &mut Bot, p: IVec3| def(b.g().world.get(p.x, p.y, p.z)).solid;
    if solid(b, q) { return true; }
    clear(b, q);
    let mut tries = vec![];
    for d in crate::game::DIRS {
        if solid(b, q + d) {
            let n = d.as_dvec3();
            for o in [DVec3::ZERO, DVec3::new(0.3, 0.3, 0.3), DVec3::new(-0.3, -0.3, -0.3), DVec3::new(0.3, -0.3, -0.3), DVec3::new(-0.3, 0.3, 0.3)] { tries.push(c(q) + n * 0.5 + o * (DVec3::ONE - n.abs())); }
        }
    }
    tries.push(c(q) - DVec3::Y * 0.3);
    for t in tries {
        b.look_at(t);
        if let Some((p, n)) = aimed(b) {
            if p + n == q || p == q {
                b.mouse(false, 0.02);
                b.hold(&[], 0.2);
                if solid(b, q) { return true; }
            }
        }
    }
    false
}
/// Fabrique en cliquant la recette dans le vrai panneau d'artisanat.
fn craft_ui(b: &mut Bot, out: u16, all: bool) -> bool {
    let (w, h) = (640.0f32, 360.0f32);
    let (x0, y0) = (((w - 182.0 - 200.0 - 6.0) / 2.0).floor(), ((h - 172.0) / 2.0 - 6.0).floor());
    let r = crate::items::recipes().iter().find(|r| r.out.id == out).unwrap();
    let n = crate::items::recipes().iter().filter(|q| q.cat == r.cat).position(|q| q.out.id == out).unwrap();
    let had = crate::items::count(&b.g().inv, &|i| i == out);
    b.click_ui(x0 + 92.0 + r.cat as f32 * 21.0 + 9.0, y0 + 12.0);
    b.hold(&[], 0.05);
    let mut i = Input { mouse: (x0 + 20.0 + (n % 8) as f32 * 20.0, y0 + 48.0 + (n / 8) as f32 * 20.0), lmb_p: true, ..Default::default() };
    if all { i.held.insert(K::ShiftLeft); }
    b.tick(&mut i);
    b.hold(&[], 0.05);
    crate::items::count(&b.g().inv, &|i| i == out) > had
}
fn pick_up(b: &mut Bot) {
    for _ in 0..10 {
        let p = b.g().pl.pos;
        let Some(d) = b.g().drops.iter().map(|d| DVec3::from(d.p)).filter(|d| (*d - p).length() < 9.0).min_by(|a, c| (*a - p).length().total_cmp(&(*c - p).length())) else { return };
        walk(b, d, 0.5, 2.5);
        b.hold(&[], 0.3);
    }
}
/// La promesse du jeu : mains vides, un refuge avant la nuit, et le retrouver le lendemain.
fn partie(b: &mut Bot) {
    use crate::items as it;
    let mut g = Game::create("Partie complete", "fanal", false, 5);
    g.meta.tips = 6;
    b.a.play(g);
    b.load();
    let empty = b.g().inv.iter().all(|s| s.empty());
    let t0 = b.g().time;
    b.check("départ les mains vides, dans le vrai monde", empty);
    // --- du bois, à mains nues
    let logs = |b: &mut Bot| it::count(&b.g().inv, &|i| (TRONC_AUBIER as u16..=TRONC_SAULE as u16).contains(&i));
    let mut trees = 0;
    let mut skip: Vec<IVec3> = vec![];
    while logs(b) < 13 && trees < 9 {
        trees += 1;
        let p = b.g().pl.pos.floor().as_ivec3();
        let mut best: Option<(f64, IVec3)> = None;
        for x in -34..=34 { for z in -34..=34 { for y in -8..=10 {
            let q = p + IVec3::new(x, y, z);
            let g = b.g();
            if (TRONC_AUBIER..=TRONC_SAULE).contains(&id(g.world.get(q.x, q.y, q.z))) && matches!(id(g.world.get(q.x, q.y - 1, q.z)), HERBE | TERRE | NEIGE) && !skip.contains(&q) {
                let d = (c(q) - g.pl.pos).length();
                if best.map_or(true, |b| d < b.0) { best = Some((d, q)); }
            }
        } } }
        let Some((_, t)) = best else { break };
        skip.push(t);
        if !walk(b, c(t), 1.9, 22.0) { continue; }
        for y in 0..6 {
            let q = t + IVec3::Y * y;
            if (TRONC_AUBIER..=TRONC_SAULE).contains(&id(b.g().world.get(q.x, q.y, q.z))) { dig(b, q); }
        }
        pick_up(b);
    }
    let n = logs(b);
    b.check(&format!("{n} troncs abattus à la main sur {trees} arbres"), n >= 13);
    // --- outils, par le panneau d'artisanat
    b.press(K::KeyE);
    let mut ok = true;
    for k in 0..4 { let has = it::count(&b.g().inv, &|i| i == (TRONC_AUBIER + k) as u16) > 0; if has { ok &= craft_ui(b, (PL_AUBIER + k) as u16, true); } }
    ok &= craft_ui(b, it::BATON, false) && craft_ui(b, ETABLI as u16, false) && craft_ui(b, it::tool_id(0, 0), false);
    b.press(K::KeyE);
    let pl = it::count(&b.g().inv, &|i| (PL_AUBIER as u16..=PL_SAULE as u16).contains(&i));
    b.check(&format!("planches, établi et pioche fabriqués à la souris ({pl} planches restantes)"), ok);
    // --- un coin plat
    let p = b.g().pl.pos.floor().as_ivec3();
    let mut best: Option<(f64, IVec3)> = None;
    for x in -30..=30 { for z in -30..=30 {
        let h = b.g().world.gen.surf(p.x + x, p.z + z).h.round() as i32;
        let g = b.g();
        let flat = (-3..=3).all(|i| (-3..=3).all(|j| { let (a, e) = (p.x + x + i, p.z + z + j); def(g.world.get(a, h, e)).solid && (1..5).all(|k| !def(g.world.get(a, h + k, e)).solid && id(g.world.get(a, h + k, e)) != EAU) }));
        if flat { let q = IVec3::new(p.x + x, h + 1, p.z + z); let d = (c(q) - g.pl.pos).length(); if best.map_or(true, |b| d < b.0) { best = Some((d, q)); } }
    } }
    let Some((_, home)) = best else { b.check("un terrain plat existe à portée", false); return };
    walk(b, c(home), 0.35, 30.0);
    let me = b.g().pl.pos;
    b.check(&format!("à pied jusqu'au terrain choisi (écart {:.2})", (me - c(home)).length()), (me.x - c(home).x).hypot(me.z - c(home).z) < 0.6);
    // --- pierre et terre : un escalier vers le bas, à cinq pas
    hold_item(b, &|i| i == it::tool_id(0, 0));
    let mut f = home + IVec3::new(3, 0, 0);
    walk(b, c(f), 0.3, 6.0);
    let stock = |b: &mut Bot| it::count(&b.g().inv, &|i| i == MOELLON as u16 || i == TERRE as u16);
    let mut steps = 0;
    while stock(b) < 36 && steps < 15 {
        steps += 1;
        f += IVec3::X;
        for y in [1, 0, -1] {
            let q = f + IVec3::Y * y;
            let s = b.g().world.get(q.x, q.y, q.z);
            let tool = def(s).snd == Snd::Stone;
            if tool { hold_item(b, &|i| i == it::tool_id(0, 0)); }
            if def(s).solid || s != 0 { dig(b, q); }
        }
        f -= IVec3::Y;
        walk(b, c(f), 0.25, 2.0);
        b.hold(&[], 0.4);
    }
    let (st, dp) = (stock(b), home.y - f.y);
    b.check(&format!("{st} moellons et mottes extraits, {dp} blocs plus bas"), st >= 24);
    for _ in 0..3 { if walk(b, c(home), 0.3, 25.0) && (b.g().pl.pos.y - home.y as f64).abs() < 0.6 { break; } }
    b.hold(&[], 0.4);
    // --- le refuge : 5 x 5 sans les angles, murs de trois, toit
    let mat = |i: u16| i == MOELLON as u16 || (PL_AUBIER as u16..=PL_SAULE as u16).contains(&i) || i == TERRE as u16;
    let ring: Vec<IVec3> = (-2..=2).flat_map(|x: i32| (-2..=2).map(move |z: i32| IVec3::new(x, 0, z))).filter(|q| q.x.abs().max(q.z.abs()) == 2 && q.x.abs() + q.z.abs() < 4).collect();
    let mut plan: Vec<IVec3> = vec![];
    for y in 0..2 { plan.extend(ring.iter().map(|q| home + *q + IVec3::Y * y)); }
    let mut miss = 0;
    for q in &plan { hold_item(b, &mat); if !put_at(b, *q) { miss += 1; } }
    // un bloc sous les pieds pour atteindre le toit
    walk(b, c(home), 0.2, 2.0);
    clear(b, home);
    hold_item(b, &mat);
    b.g().pl.pitch = -1.55;
    for _ in 0..4 {
        if def(b.g().world.get(home.x, home.y, home.z)).solid { break; }
        b.hold(&[K::Space], 0.3);
        b.mouse(false, 0.02);
        b.hold(&[], 0.6);
    }
    let up = b.g().pl.pos.y - home.y as f64;
    let mut roof: Vec<IVec3> = ring.iter().map(|q| home + *q + IVec3::Y * 2).collect();
    roof.extend([(1, 1), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1)].iter().map(|q| home + IVec3::new(q.0, 2, q.1)));
    for q in &roof { hold_item(b, &mat); if !put_at(b, *q) { miss += 1; } }
    hold_item(b, &|i| i == it::tool_id(0, 0));
    dig(b, home);
    b.hold(&[], 0.7);
    let last = home + IVec3::Y * 2;
    hold_item(b, &mat);
    if !put_at(b, last) { miss += 1; }
    plan.extend(roof);
    plan.push(last);
    let hour = crate::env::tod(b.g().time) * 24.0;
    let total = plan.len();
    b.check(&format!("refuge de {total} blocs bâti à la main, {miss} manquants, à {hour:.1} h (monté de {up:.1})"), miss == 0 && hour < 19.0);
    if hold_item(b, &|i| i == ETABLI as u16) { put_at(b, home + IVec3::new(1, 0, 1)); }
    let q = b.g().pl.pos;
    let inside = (q.x - c(home).x).abs() < 1.3 && (q.z - c(home).z).abs() < 1.3 && (q.y - home.y as f64).abs() < 0.1;
    let sky = b.g().world.sky_light(home.x, home.y + 1, home.z);
    b.check(&format!("le joueur est dedans, à couvert (lumière du ciel {sky})"), inside && sky < 6);
    // --- la nuit
    b.skim = true;
    let (mut low, mut t) = (20.0f32, 0.0);
    while crate::env::day(b.g().time) < 2 || crate::env::tod(b.g().time) < 0.27 {
        b.hold(&[], 2.0);
        t += 2.0;
        low = low.min(b.g().hp);
        if t > 1300.0 || b.g().hp <= 0.0 { break; }
    }
    b.skim = false;
    let foes = b.g().count(crate::mobs::hostile);
    let (hp, food) = (b.g().hp, b.g().food);
    let d = crate::env::day(b.g().time);
    b.check(&format!("nuit passée à l'abri : jour {d}, santé {hp:.0} (minimum {low:.0}), faim {food:.0}, {foes} bêtes autour"), hp >= 10.0 && d == 2 && low >= 10.0);
    // --- sauvegarder et quitter par le menu, puis reprendre
    let snap: Vec<State> = plan.iter().map(|q| b.g().world.get(q.x, q.y, q.z)).collect();
    let built = snap.iter().filter(|s| def(**s).solid).count();
    let (pos, time) = (b.g().pl.pos, b.g().time);
    let inv: Vec<(u16, u16)> = b.g().inv.iter().map(|s| (s.id, s.n)).collect();
    b.press(K::Escape);
    b.click_ui(320.0, 180.0 - 72.0 + 112.0);
    b.hold(&[], 0.2);
    let title = b.a.screen == Screen::Title;
    b.check("Échap puis « Sauvegarder et quitter » ramène au titre", title);
    let vue = list_worlds().first().and_then(|w| crate::render::load_png(&w.0.join("vue.png")));
    let nuance = vue.as_ref().map_or(0, |v| { let c = || v.2.chunks_exact(4).flat_map(|p| p[..3].iter()); c().max().unwrap() - c().min().unwrap() });
    b.check(&format!("le monde garde une vignette de l'endroit quitté (contraste {nuance})"), vue.is_some_and(|v| (v.0, v.1) == (256, 144)) && nuance > 40);
    b.click_ui(320.0, 138.0);
    b.hold(&[], 0.1);
    let again = b.a.screen == Screen::Play && b.g().meta.name == "Partie complete";
    b.check("« Reprendre » rouvre le monde", again);
    if !again { return; }
    b.load();
    let same = plan.iter().zip(&snap).filter(|(q, s)| b.g().world.get(q.x, q.y, q.z) == **s).count();
    let bench = { let q = home + IVec3::new(1, 0, 1); id(b.g().world.get(q.x, q.y, q.z)) == ETABLI };
    b.check(&format!("la construction est là : {same}/{total} blocs identiques ({built} posés), établi {}", if bench { "présent" } else { "absent" }), same == total && built == total && bench);
    let inv2: Vec<(u16, u16)> = b.g().inv.iter().map(|s| (s.id, s.n)).collect();
    let (dp, dt) = ((b.g().pl.pos - pos).length(), b.g().time - time);
    b.check(&format!("sac, place et heure conservés (écart {dp:.2} bloc, {dt:.1} s)"), inv == inv2 && dp < 0.1 && dt.abs() < 5.0);
    // --- sortir au matin
    let door = home + IVec3::new(0, 0, 2);
    hold_item(b, &|i| i == it::tool_id(0, 0));
    dig(b, door);
    dig(b, door + IVec3::Y);
    walk(b, c(door) + DVec3::Z * 3.0, 0.5, 5.0);
    let out = b.g().pl.pos.z > door.z as f64 + 1.0;
    let span = (b.g().time - t0) / 60.0;
    b.check(&format!("dehors au matin du deuxième jour, après {span:.0} min de jeu"), out);
}
fn items_n(g: &Game) -> u32 { crate::items::count(&g.inv, &|i| i == crate::items::DARD) }

/// Carnet, épave à ranimer, hameau, pousses.
fn carnet(b: &mut Bot) {
    use crate::carnet as ca;
    use crate::items as it;
    use crate::ruins;
    use crate::survie::Open;
    let g = Game::create("Essai carnet", "fanal", false, 6);
    b.a.play(g);
    b.g().no_spawn = true;
    b.load();
    b.g().mobs.clear();
    b.g().time = env_time(1, 9.0);
    let a = b.g().goal();
    b.g().inv[0] = Stack::new(TRONC_AUBIER as u16, 3);
    b.hold(&[], 0.9);
    let c1 = b.g().goal();
    b.check(&format!("un tronc fait avancer le carnet ({a:?} → {c1:?})"), a == Some(0) && c1 == Some(1));
    b.press(K::KeyJ);
    let o = b.g().open;
    b.a.bag.page = 1;
    b.hold(&[], 0.3);
    let n = b.a.bag.tiles.len();
    b.press(K::KeyJ);
    let o2 = b.g().open;
    b.check(&format!("J ouvre et ferme le carnet, la carte se dessine ({n} cases)"), o == Some(Open::Book) && o2.is_none() && n > 1500);
    // pousses : chacune donne son arbre
    let p = arena(b, 12);
    for k in 0..4u8 {
        let q = p + IVec3::new([-8, 8, -8, 8][k as usize], 0, [-8, -8, 8, 8][k as usize]);
        b.g().world.set(q.x, q.y, q.z, (POUSSE_AUBIER + k) as u16);
    }
    b.hold(&[], 0.1);
    let mut grown = 0;
    for k in 0..4u8 {
        let q = p + IVec3::new([-8, 8, -8, 8][k as usize], 0, [-8, -8, 8, 8][k as usize]);
        b.g().grow(q, k);
        grown += (id(b.g().world.get(q.x, q.y + 1, q.z)) == TRONC_AUBIER + k) as i32;
    }
    b.check(&format!("les quatre pousses deviennent des arbres ({grown}/4)"), grown == 4);
    // épave : le coeur est froid, deux éclats le raniment, et la coque s'arrache
    let l = ruins::liste(&b.g().world.gen, 0, 0);
    let at = |s: &str| -> [i32; 3] { let l = l.iter().find(|x| x.starts_with(s)).unwrap(); let (i, j) = (l.find('[').unwrap(), l.find(']').unwrap()); let v: Vec<i32> = l[i + 1..j].split(", ").map(|v| v.parse().unwrap()).collect(); [v[0], v[1], v[2]] };
    let e = at("épave");
    let sp = b.g().meta.spawn;
    let d = (e[0] as f64 - sp[0]).hypot(e[2] as f64 - sp[2]);
    let h = IVec3::new(e[0], e[1] + 3, e[2]);
    let go = |b: &mut Bot, p: DVec3| { b.g().pl.pos = p; b.g().pl.prev = p; b.g().pl.vel = glam::Vec3::ZERO; b.g().pl.peak = p.y; };
    go(b, h.as_dvec3() + DVec3::new(0.5, 1.02, 0.5));
    b.load();
    b.hold(&[], 0.8);
    let s = b.g().world.get(h.x, h.y, h.z);
    let known = b.g().meta.lieux.iter().any(|l| l.0 == e);
    b.check(&format!("une épave à {d:.0} blocs du départ, cœur froid, notée au carnet"), s == state(COEUR, 2) && d < 280.0 && known);
    b.g().activate_heart(h);
    let cold = id(b.g().world.get(h.x, h.y, h.z)) == COEUR && b.g().nefs.is_empty();
    b.g().inv[3] = Stack::new(it::ECLAT, 5);
    b.g().activate_heart(h);
    let left = b.g().inv[3].n;
    b.g().activate_heart(h);
    b.hold(&[K::Space], 4.0);
    let (n, y) = b.g().nefs.first().map_or((0, 0.0), |n| (n.map.len(), n.pos.y - h.y as f64));
    b.check(&format!("deux éclats la raniment (reste {left}) : {n} blocs s'élèvent de {y:.1}"), cold && left == 3 && n > 150 && y > 8.0);
    let f = b.g().meta.flags & ca::VOL != 0;
    b.check("l'envol est noté", f);
    b.g().helm = None;
    // hameau
    let m = at("hameau");
    go(b, DVec3::new(m[0] as f64 + 3.5, m[1] as f64 + 3.0, m[2] as f64 + 0.5));
    b.load();
    b.hold(&[], 1.0);
    let (mut chests, mut lamps, mut loot) = (0, 0, 0);
    for z in -20..=20 { for x in -20..=20 { for y in -6..14 {
        let q = IVec3::new(m[0] + x, m[1] + y, m[2] + z);
        let s = b.g().world.get(q.x, q.y, q.z);
        if id(s) == COFFRE { chests += 1; b.g().fill_chest(q, s); loot += b.g().chests[&(q.x, q.y, q.z)].iter().filter(|s| !s.empty()).count(); }
        lamps += (id(s) == LANTERNE) as i32;
    } } }
    let known = b.g().meta.lieux.iter().any(|l| l.0 == m);
    b.check(&format!("hameau : {chests} coffres, {loot} trouvailles, {lamps} lampadaires"), chests >= 3 && loot > 6 && lamps >= 1 && known);
    // le carnet survit au rechargement
    let (v, g0) = (b.g().meta.vu.len(), b.g().meta.goals);
    b.g().save();
    b.a.game = None;
    let (dir, mt) = list_worlds().into_iter().find(|w| w.1.name == "Essai carnet").unwrap();
    b.check(&format!("carte et étapes conservées ({v} cases, {} étapes)", g0.count_ones()), mt.vu.len() == v && mt.goals == g0 && g0.count_ones() >= 3);
    b.a.play(Game::open(Some(dir), mt, 5));
}
fn c_of(p: IVec3) -> DVec3 {
    c(p)
}
fn env_time(day: u32, h: f64) -> f64 {
    (day as f64 - 1.0 + h / 24.0) * crate::env::DAY
}
