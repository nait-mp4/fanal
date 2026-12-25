//! Mode sans fenêtre : captures reproductibles et scénarios de test.
use crate::app::{App, Screen};
use crate::env;
use crate::game::{Game, Meta};
use crate::gen::{seed_from, Biome, Gen, SEA};
use crate::input::Input;
use crate::render::{save_png, Renderer};
use crate::blocks::*;
use crate::survie::Open;
use glam::{DVec3, IVec3};
use winit::keyboard::KeyCode;
use std::path::Path;
use std::time::Instant;

pub struct Opt<'a>(&'a [String]);
impl<'a> Opt<'a> {
    fn get(&self, k: &str) -> Option<&'a str> {
        self.0.iter().position(|a| a == k).and_then(|i| self.0.get(i + 1)).map(|s| s.as_str())
    }
    fn has(&self, k: &str) -> bool {
        self.0.iter().any(|a| a == k)
    }
    fn nums(&self, k: &str) -> Option<Vec<f64>> {
        self.get(k).map(|s| s.split([',', 'x']).filter_map(|v| v.trim().parse().ok()).collect())
    }
}

/// Avance le jeu jusqu'à ce que tout soit chargé autour du joueur.
pub fn settle(r: &mut Renderer, a: &mut App, w: u32, h: u32, max: f32) -> bool {
    let t = Instant::now();
    let inp = Input::default();
    let (mut calm, mut k) = (0, 0);
    while t.elapsed().as_secs_f32() < max {
        let f = a.tick(r, &inp, 1.0 / 60.0, w, h);
        k += 1;
        if !r.logiciel || k % 20 == 0 { r.draw(&f, w, h, None); }
        let g = a.game.as_ref().unwrap();
        if g.ready && g.world.ready_radius > g.world.radius as f32 && !g.world.busy() {
            calm += 1;
            if calm > 8 {
                return true;
            }
        } else {
            calm = 0;
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    false
}

pub fn run(args: &[String]) -> i32 {
    let o = Opt(args);
    let size = o.nums("--size").unwrap_or(vec![1920.0, 1080.0]);
    let (w, h) = (size[0] as u32, size[1] as u32);
    let inst = Renderer::instance();
    let r = match Renderer::new(&inst, None) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    // le système rend la mémoire graphique : inutile d'attendre la file à la fermeture
    let mut r = std::mem::ManuallyDrop::new(r);
    println!("carte : {}", r.adapter_name);
    let mut a = App::new(&mut r, false);
    if let Some(p) = o.get("--icones") {
        let _ = save_png(Path::new(p), crate::ui::ATLAS, crate::ui::ATLAS, &a.atlas.px);
        return 0;
    }
    if let Some(p) = o.get("--sons") {
        use crate::audio::*;
        use crate::survie::Sfx;
        let day = Mood { day: 1.0, wind: 0.25, forest: 0.8, water: 0.2, volume: 0.8, music: 0.6, ..Default::default() };
        let night = Mood { day: 0.0, wind: 0.2, forest: 0.8, ink: 1.0, volume: 0.8, music: 0.6, ..Default::default() };
        let cave = Mood { cave: 1.0, volume: 0.8, music: 0.6, ..Default::default() };
        let mut n = 0;
        for (name, m) in [("jour", day), ("nuit", night), ("grotte", cave)] {
            let r = render(&format!("{p}/{name}.wav"), 24.0, &|_| m, &[]).unwrap();
            println!("{name} : crête {:.2}, moyenne {:.3}", r.0, r.1);
            n += (r.0 < 0.05 || r.0 > 0.99) as i32;
        }
        let mute = Mood { volume: 0.8, ..Default::default() };
        let mut cues: Vec<(f32, Sfx)> = vec![];
        for (i, s) in [Snd::Stone, Snd::Dirt, Snd::Grass, Snd::Sand, Snd::Wood, Snd::Leaf, Snd::Glass, Snd::Snow, Snd::Wool, Snd::Water, Snd::Magic].into_iter().enumerate() {
            let t = i as f32 * 1.6;
            cues.extend([(t, Sfx::Step(s)), (t + 0.35, Sfx::Dig(s)), (t + 0.6, Sfx::Break(s)), (t + 1.1, Sfx::Place(s))]);
        }
        let r = render(&format!("{p}/matieres.wav"), 18.0, &|_| mute, &cues).unwrap();
        println!("matières : crête {:.2}, moyenne {:.3}", r.0, r.1);
        // carillons : une gamme par timbre
        let cues: Vec<(f32, Sfx)> = (0..60).map(|i| (0.2 + i as f32 * 0.25, Sfx::Note((i % 15) as u8, (i / 15) as u8))).collect();
        let r = render(&format!("{p}/carillons.wav"), 18.0, &|_| mute, &cues).unwrap();
        println!("carillons : crête {:.2}, moyenne {:.3}", r.0, r.1);
        let cues = [(0.2, Sfx::Roar), (4.5, Sfx::Thunder), (10.5, Sfx::Tir), (11.2, Sfx::Tir), (12.0, Sfx::Engine), (14.0, Sfx::Tide)];
        let r = render(&format!("{p}/grands.wav"), 21.0, &|_| mute, &cues).unwrap();
        println!("grands : crête {:.2}, moyenne {:.3}", r.0, r.1);
        let mut cues = vec![];
        for (i, k) in [0u8, 1, 5, 6, 7].into_iter().enumerate() {
            for w in 0..5 {
                if k > 1 || w < 4 && (k == 1 || w < 3) { cues.push((i as f32 * 7.0 + w as f32 * 1.4, Sfx::Mob(k, w))); }
            }
        }
        let r = render(&format!("{p}/betes.wav"), 36.0, &|_| mute, &cues).unwrap();
        println!("bêtes : crête {:.2}, moyenne {:.3}", r.0, r.1);
        return n;
    }
    if o.has("--ruines") {
        let g = Gen { seed: o.get("--graine").map_or(1, |s| s.parse().unwrap_or_else(|_| seed_from(s))) };
        println!("départ {:?}", g.spawn());
        println!("premier phare {:?}", crate::ruins::first(&g));
        for p in crate::ruins::phares(&g, 0, 0, 1200) { println!("phare {:?} {}", p, crate::ruins::nom(p)); }
        for p in crate::ruins::liste(&g, 0, 0) { println!("{p}"); }
        return 0;
    }
    if o.has("--biomes") {
        // point le plus proche de chaque biome
        let g = Gen { seed: o.get("--graine").map_or(1, |s| s.parse().unwrap_or_else(|_| seed_from(s))) };
        let mut seen: Vec<Biome> = vec![];
        for r in 1..400i32 {
            for i in 0..64 {
                let a = i as f32 * 0.0981748;
                let (x, z) = ((a.cos() * r as f32 * 8.0) as i32, (a.sin() * r as f32 * 8.0) as i32);
                let q = g.surf(x, z);
                let same = [(24, 0), (-24, 0), (0, 24), (0, -24)].iter().all(|d| g.surf(x + d.0, z + d.1).biome == q.biome);
                if r % 6 == 0 && i % 8 == 0 && q.h < 56.0 { println!("fond : {x},{z} (sol {:.0})", q.h); }
                if same && !seen.contains(&q.biome) { println!("{} : {x},{z} (sol {:.0})", q.biome.name(), q.h); seen.push(q.biome); }
            }
        }
        return 0;
    }
    if let Some(p) = o.get("--carte") {
        // carte vue du ciel : 1 pixel = 4 blocs
        let g = Gen { seed: o.get("--graine").map_or(1, |s| s.parse().unwrap_or_else(|_| seed_from(s))) };
        let n = 1000i32;
        let rows: Vec<Vec<u8>> = std::thread::scope(|sc| {
            let hs: Vec<_> = (0..10).map(|k| sc.spawn(move || {
                let mut v = vec![];
                for j in k * n / 10..(k + 1) * n / 10 {
                    for i in 0..n {
                        let (x, z) = ((i - n / 2) * 4, (j - n / 2) * 4);
                        let s = g.surf(x, z);
                        let mut c = match s.biome {
                            Biome::Ocean => { let d = ((SEA as f32 - s.h) / 50.0).clamp(0.0, 1.0); [40.0 - 20.0 * d, 120.0 - 80.0 * d, 160.0 - 70.0 * d] }
                            Biome::Plage => [235.0, 215.0, 170.0], Biome::Prairie => [200.0, 180.0, 90.0], Biome::Foret => [190.0, 95.0, 40.0], Biome::Pinede => [40.0, 110.0, 110.0],
                            Biome::Landes => [160.0, 110.0, 165.0], Biome::Dunes => [240.0, 200.0, 140.0], Biome::Marais => [90.0, 110.0, 60.0], Biome::Pics => [140.0, 145.0, 155.0],
                        };
                        if s.h < SEA as f32 && s.biome != Biome::Ocean { c = [70.0, 150.0, 190.0]; }
                        let sh = 1.0 + ((s.h - g.surf(x + 4, z + 4).h) * 0.06).clamp(-0.4, 0.4);
                        if s.isle.is_some() { c = [255.0, 60.0, 200.0]; }
                        if x.abs() < 8 && z.abs() < 8 { c = [255.0, 0.0, 0.0]; }
                        v.extend([(c[0] * sh) as u8, (c[1] * sh) as u8, (c[2] * sh) as u8, 255]);
                    }
                }
                v
            })).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let _ = save_png(Path::new(p), n as u32, n as u32, &rows.concat());
        println!("apparition : {:?}", g.spawn());
        return 0;
    }
    if let Some(v) = o.nums("--rayon") {
        a.set.radius = v[0] as i32;
    }
    if let Some(p) = o.get("--menu") {
        a.screen = match o.get("--ecran") { Some("creer") => Screen::Create, Some("reglages") => Screen::Settings, Some("commandes") => Screen::Keys, Some("mondes") => Screen::Worlds, _ => Screen::Title };
        let mut a = a;
        settle(&mut r, &mut a, w, h, 30.0);
        let (x, y, d) = r.capture();
        let _ = save_png(Path::new(p), x, y, &d);
        return 0;
    }
    if let Some(p) = o.get("--capture") {
        let seed = o.get("--graine").unwrap_or("fanal");
        let seed = seed.parse().unwrap_or_else(|_| seed_from(seed));
        let mut m = Meta { seed, creative: !o.has("--survie"), ..Default::default() };
        if let Some(t) = o.nums("--heure") {
            m.time = env::DAY * t[0] / 24.0 + env::DAY * o.nums("--jour").map_or(0.0, |j| j[0] - 1.0);
        }
        let mut g = Game::open(None, m, a.set.radius);
        if let Some(p) = o.nums("--pos") {
            let y = if p.len() > 2 { p[1] } else { g.world.gen.surf(p[0] as i32, p[1] as i32).h.max(SEA as f32) as f64 + 1.1 };
            g.pl.pos = DVec3::new(p[0], y, p[p.len() - 1]);
            g.pl.prev = g.pl.pos;
        }
        if let Some(d) = o.nums("--haut") {
            g.pl.pos.y += d[0];
            g.pl.prev = g.pl.pos;
        }
        g.pl.fly = !o.has("--survie");
        if let Some(n) = o.nums("--temple") {
            let mut l = crate::ruins::temples(&g.world.gen, 0, 0, 6);
            l.sort_by_key(|c| c[0].abs() + c[2].abs());
            println!("temples : {:?}", &l[..l.len().min(6)]);
            let c = l[(n[0] as usize).min(l.len() - 1)];
            g.pl.pos = DVec3::new(c[0] as f64 + 0.5 + n.get(1).copied().unwrap_or(0.0), c[1] as f64 + n.get(3).copied().unwrap_or(5.0), c[2] as f64 + 0.5 + n.get(2).copied().unwrap_or(14.0));
            g.pl.prev = g.pl.pos;
        }
        if let Some(l) = o.nums("--regard") {
            g.pl.yaw = (l[0] as f32).to_radians();
            g.pl.pitch = (l[1] as f32).to_radians();
        }
        g.freeze_time = true;
        println!("graine {} · position {:.1?} · {:?}", g.meta.seed, g.pl.pos, g.world.gen.surf(g.pl.pos.x as i32, g.pl.pos.z as i32).biome);
        a.play(g);
        a.hud = o.has("--hud");
        let t = Instant::now();
        let ok = settle(&mut r, &mut a, w, h, 60.0);
        println!("chargement : {:.1} s, complet : {ok}", t.elapsed().as_secs_f32());
        // l'exposition se stabilise
        let inp = Input::default();
        for _ in 0..90 {
            let f = a.tick(&mut r, &inp, 1.0 / 30.0, w, h);
            r.draw(&f, w, h, None);
        }
        // mise en scène facultative : objets portés et panneau ouvert
        let mut inp = inp;
        if let Some(g) = &mut a.game {
            if o.has("--objets") {
                use crate::items::{self as it, Stack};
                let l = [it::tool_id(1, 0), it::tool_id(2, 1), it::tool_id(1, 3), PL_AUBIER as u16, TORCHE as u16, MOELLON as u16, it::PAIN, it::L_CUIVRE, LANTERNE as u16, it::TRUELLE, it::BATON, it::HOUILLE, it::ENCRE, it::BAIES];
                for (i, k) in l.into_iter().enumerate() {
                    g.inv[i] = Stack::new(k, if it::max_stack(k) == 1 { 1 } else { 5 + i as u16 * 4 });
                }
                g.inv[0].d = 40;
                g.equipped = [Stack::new(it::MANTEAU_F + 1, 1), Stack::new(it::FANAL, 1)];
                (g.hp, g.food) = (13.0, 15.0);
            }
            // case tenue et avancement du coup
            if let Some(v) = o.nums("--main") { g.sel = v[0] as usize; if v.len() > 1 { g.swing = v[1] as f32; } }
            if o.has("--plateau") {
                let c = g.pl.pos.floor().as_ivec3();
                for z in -16..=16 {
                    for x in -16..=16 {
                        for y in -1..12 {
                            g.world.set(c.x + x, c.y + y, c.z + z, if y < 0 { HERBE as u16 } else { 0 });
                        }
                    }
                }
            }
            if let Some(v) = o.nums("--photo") {
                // œil libre : décalage, cap, site, focale en degrés
                g.oeil = Some((g.pl.pos + DVec3::new(v[0], v[1], v[2]), (v[3] as f32).to_radians(), (v[4] as f32).to_radians()));
            }
            // barque à flot sous le joueur
            if o.has("--barque") {
                let p = DVec3::new(g.pl.pos.x, crate::gen::SEA as f64 + 0.9, g.pl.pos.z);
                g.barques.push(crate::barque::Barque::new(p, g.pl.yaw));
                g.bord = Some(g.barques.len() - 1);
                g.pl.fly = false;
            }
            // rallume les lampadaires du hameau voisin
            if o.has("--allumer") {
                let (x, z) = (g.pl.pos.x as i32, g.pl.pos.z as i32);
                for (c, k) in crate::ruins::lieux(&g.world.gen, x, z) {
                    if k != crate::ruins::Lieu::Hameau { continue; }
                    for q in crate::hameaux::lampadaires(&g.world.gen, c) { if id(g.world.get(q.x, q.y - 1, q.z)) == PL_SAULE { g.put(q, LANTERNE as u16); } }
                }
            }
            // démonstration des lentilles sur une dalle devant le joueur
            if o.has("--lentilles") {
                let c = g.pl.pos.floor().as_ivec3();
                let mut p = |x: i32, y: i32, z: i32, s: u16| g.put(c + IVec3::new(x, y, z), s);
                p(-3, 0, -3, state(LENTILLE, 0));
                p(-4, 0, -3, TORCHE as u16);
                p(5, 0, -4, state(LENTILLE, 5 << 4));
                p(4, 0, -9, state(LENTILLE, 1 << 4));
                p(-4, 0, -10, state(LENTILLE, 2 << 4));
                for x in 9..14 { p(x, 0, -3, VOILE as u16); }
                p(-6, 0, -6, VEILLEUSE as u16);
                p(7, 0, -7, VEILLEUSE as u16);
            }
            // démonstration du chant : une mélodie pliée par deux miroirs, une basse rouge en dessous
            if o.has("--chant") {
                let c = g.pl.pos.floor().as_ivec3() + IVec3::new(-7, 1, -6);
                let mut p = |x: i32, y: i32, z: i32, s: u16| g.put(c + IVec3::new(x, y, z), s);
                for (z, y) in [(0, 0), (0, 2)] {
                    p(-1, y, z, state(LANTERNE, 0));
                    p(0, y, z, state(LENTILLE, 0));
                }
                p(-1, -1, 0, PL_AUBIER as u16); p(0, -1, 0, PL_AUBIER as u16); p(-1, 1, 0, PL_AUBIER as u16); p(0, 1, 0, PL_AUBIER as u16);
                p(1, 0, 0, VITRAIL_R as u16);
                for (i, n) in [(1, 7), (3, 9), (4, 11), (6, 10), (8, 9), (9, 7), (11, 8)] { p(1 + i, 2, 0, state(CARILLON, n)); }
                for (i, n) in [(1, 0), (5, 4), (9, 3), (12, 4)] { p(1 + i, 0, 0, state(CARILLON, n)); }
                p(16, 0, 0, PL_AUBIER as u16); p(16, 1, 0, PL_AUBIER as u16); p(16, 2, 0, PL_AUBIER as u16);
            }
            // démonstration de l'équerre : un quart de pavillon posé, le reste reflété
            if o.has("--equerre") {
                let c = g.pl.pos.floor().as_ivec3() + IVec3::new(0, 0, -7);
                g.put(c, state(EQUERRE, 2 << 4));
                let mut p = |x: i32, y: i32, z: i32, s: u16| { let q = c + IVec3::new(x, y, z); g.put(q, s); g.refleter_pose(q, s); };
                for y in 0..4 { p(4, y, 4, state(BRIQUE_ROCHE, shape_meta(4, 0, false))); }
                for (x, z) in [(3, 5), (2, 5), (1, 5), (0, 5), (4, 5)] { p(x, 4, z, state(TUILE_CUIVRE, shape_meta(3, 0, false))); }
                for (x, z) in [(5, 3), (5, 2), (5, 1), (5, 0), (5, 4)] { p(x, 4, z, state(TUILE_CUIVRE, shape_meta(3, 3, false))); }
                for x in 0..=4 { for z in 0..=4 { if x == 4 || z == 4 { p(x, 4, z, BRIQUE_ROCHE as u16); } } }
                for (x, z) in [(3, 4), (2, 4), (1, 4), (0, 4)] { p(x, 5, z, state(TUILE_CUIVRE, shape_meta(3, 0, false))); }
                for (x, z) in [(4, 3), (4, 2), (4, 1), (4, 0)] { p(x, 5, z, state(TUILE_CUIVRE, shape_meta(3, 3, false))); }
                for x in 0..=3 { for z in 0..=3 { p(x, if x.max(z) == 3 { 5 } else { 6 }, z, if x.max(z) == 3 { PL_PIN as u16 } else if x == 0 && z == 0 { BLOC_LUMINITE as u16 } else { VITRAIL_A as u16 }); } }
                p(3, 0, 4, state(PL_PIN, shape_meta(2, 0, false)));
                p(4, 0, 3, state(PL_PIN, shape_meta(2, 3, false)));
                p(4, 3, 3, state(LANTERNE, 2));
            }
            // démonstration des vitraux : une petite chapelle, des rayons teints et des miroirs
            if o.has("--vitraux") {
                let c = g.pl.pos.floor().as_ivec3();
                let mut p = |x: i32, y: i32, z: i32, s: u16| g.put(c + IVec3::new(x, y, z), s);
                for x in -4i32..=4 { for z in -12i32..=-3 { for y in 0..=6 {
                    let mur = x.abs() == 4 || z == -12 || z == -3;
                    let toit = y == 6;
                    if !mur && !toit { continue; }
                    let v = (mur && !toit && (2..=4).contains(&y) && (z + 12) % 3 != 0 && x.abs() == 4) || (z == -12 && (2..=4).contains(&y) && x.abs() < 3 && x != 0);
                    if z == -3 && x.abs() < 2 && y < 4 { continue; }
                    p(x, y, z, if v { VITRAIL_R as u16 + ((x + y * 2 + z).rem_euclid(3)) as u16 } else if toit { TUILE_CUIVRE as u16 } else { BRIQUE_ROCHE as u16 });
                } } }
                for (k, z) in [(0, -2), (1, -1), (2, 0)] {
                    p(-8, k, z, TORCHE as u16);
                    p(-7, k, z, state(LENTILLE, 0));
                    p(-6, k, z, VITRAIL_R as u16 + k as u16);
                    p(7 + k, k, z, state(MIROIR, 1 << 4));
                }
            }
            if let Some(k) = o.nums("--betes") {
                g.no_spawn = true;
                g.mobs.clear();
                let k: Vec<u8> = k.iter().map(|v| *v as u8).collect();
                crate::mobs::parade(g, &k, o.nums("--allure").map_or(0.0, |a| a[0] as f32));
                if !o.has("--vivant") { g.mob_acc = -1e9; }
            }
            if let Some(n) = o.nums("--nef") {
                g.demo_nef(DVec3::new(n[0], n[1], n[2]), n.get(3).map_or(0, |t| *t as u32), glam::Vec3::ZERO);
            }
            if o.has("--barre") {
                // pilote à bord, caméra reculée
                let i = g.nefs.len() - 1;
                g.pl.pos = g.nefs[i].pos + DVec3::new(0.5, 0.02, 1.5);
                g.pl.prev = g.pl.pos;
                g.pl.fly = false;
                g.helm = Some(i);
            }
            if o.has("--dehors") {
                g.outside = true;
            }
            if let Some(k) = o.nums("--pluie") {
                g.sky.force = Some(k[0] as f32);
            }
            if o.has("--foudre") {
                g.sky.force = Some(1.0);
                g.strike_bolt();
            }
            if let Some(k) = o.nums("--mouille") {
                g.sky.wet = k[0] as f32;
            }
            if let Some(k) = o.nums("--grotte") {
                // n-ième plus vaste cavité alentour, regard vers le plus long dégagement
                let (px, pz) = (g.pl.pos.x as i32, g.pl.pos.z as i32);
                let w = &g.world;
                let free = |x: i32, y: i32, z: i32| !crate::blocks::def(w.get(x, y, z)).solid && w.sky_light(x, y, z) < 2;
                let mut v: Vec<(i32, IVec3, f32)> = vec![];
                for x in (px - 90..px + 90).step_by(4) {
                    for z in (pz - 90..pz + 90).step_by(4) {
                        for y in 6..60 {
                            if !w.loaded(x, z) || !free(x, y, z) || !free(x, y + 1, z) || free(x, y - 1, z) || crate::blocks::id(w.get(x, y, z)) == crate::blocks::EAU { continue; }
                            let (mut sum, mut best) = (0, (0, 0.0f32));
                            for i in 0..24 {
                                let a = i as f32 * 0.2618;
                                let n = (1..36).take_while(|d| free(x + (-a.sin() * *d as f32) as i32, y + 2, z + (-a.cos() * *d as f32) as i32)).count() as i32;
                                sum += n;
                                if n > best.0 { best = (n, a); }
                            }
                            v.push((sum, IVec3::new(x, y, z), best.1));
                        }
                    }
                }
                v.sort_by_key(|q| -q.0);
                let mut keep: Vec<(i32, IVec3, f32)> = vec![];
                for q in v { if keep.iter().all(|k| (k.1 - q.1).as_vec3().length() > 30.0) { keep.push(q); } }
                println!("{} cavités, les plus vastes : {:?}", keep.len(), keep.iter().take(6).map(|q| (q.0, q.1)).collect::<Vec<_>>());
                if let Some(q) = keep.get(k[0] as usize) {
                    g.pl.pos = q.1.as_dvec3() + DVec3::new(0.5, 0.05, 0.5);
                    g.pl.prev = g.pl.pos;
                    g.pl.yaw = q.2;
                    g.pl.pitch = -0.05;
                    g.pl.fly = false;
                }
            }
            if let Some(k) = o.nums("--celestes") {
                // lâchers échelonnés dans un rayon autour de l'œil
                for i in 0..k[0] as i32 {
                    let (a, d) = (i as f64 * 2.4, 6.0 + (i as f64 * 5.7) % k.get(1).copied().unwrap_or(30.0));
                    let (x, z) = (g.pl.pos.x + a.cos() * d, g.pl.pos.z + a.sin() * d);
                    let y = g.world.gen.surf(x.floor() as i32, z.floor() as i32).h.max(SEA as f32) as f64 + 2.5;
                    g.meta.celestes.push(([x, y, z], g.time - 3.0 - (i as f64 * 3.7) % 45.0, 46.0));
                }
            }
            if o.has("--rebati") {
                let p = g.pl.pos;
                let mut l: Vec<_> = crate::ruins::lieux(&g.world.gen, p.x as i32, p.z as i32).into_iter().filter(|l| l.1 == crate::ruins::Lieu::Hameau).map(|l| l.0).collect();
                l.sort_by_key(|c| ((c[0] as f64 - p.x).powi(2) + (c[2] as f64 - p.z).powi(2)) as i64);
                if let Some(c) = l.first() {
                    let v = crate::ruins::chantier(&g.world.gen, *c);
                    println!("chantier : {} cases", v.len());
                    for (q, _, s) in v { g.put(q, s); }
                    for q in crate::hameaux::lampadaires(&g.world.gen, *c) { if id(g.world.get(q.x, q.y, q.z)) == LANTERNE { g.put(q, LANTERNE as u16); } }
                }
            }
            if let Some(k) = o.nums("--reste") { g.meta.goals = ((1u32 << crate::carnet::PAS.len()) - 1) & !(1 << k[0] as u32); }
            if let Some(k) = o.nums("--levi") {
                // Léviathan : secondes déjà passées, lumières restantes
                g.meta.levi = std::array::from_fn(|i| if (i as f64) < k.get(1).copied().unwrap_or(5.0) { crate::leviathan::VIE } else { 0.0 });
                g.summon();
                for _ in 0..(k[0] * 60.0) as i32 { g.levi_step(1.0 / 60.0); }
                g.shots.clear();
                g.parts.clear();
                // regard porté sur un point du corps
                if let (Some(l), Some(d)) = (&g.levi, o.nums("--vers")) {
                    let v = (l.at(d[0]) - g.pl.eye(1.0)).normalize().as_vec3();
                    g.pl.yaw = (-v.x).atan2(-v.z);
                    g.pl.pitch = v.y.asin();
                }
            }
            if o.has("--phare") {
                // premier phare, allumé
                let f = crate::ruins::first(&g.world.gen);
                g.meta.phares.push(f);
                g.phares_step();
            }
            let p = IVec3::new(0, 0, 0);
            match o.get("--ecran") {
                Some("sac") => g.open = Some(Open::Bag),
                Some("carnet") => g.open = Some(Open::Book),
                Some("carte") => {
                    let (x, z) = (g.pl.pos.x as i32, g.pl.pos.z as i32);
                    g.reveal(x, z, 6);
                    g.open = Some(Open::Book);
                    a.bag.page = 1;
                }
                Some("troc") => {
                    let m = o.get("--metier").and_then(|m| m.parse().ok()).unwrap_or(0);
                    crate::items::give(&mut g.inv, crate::items::Stack::new(crate::items::ECLAT, 7));
                    g.open = Some(Open::Troc([-46, 78, -52], m));
                }
                Some("etabli") => g.open = Some(Open::Bench),
                Some("coffre") => {
                    g.chests.insert((0, 0, 0), vec![crate::items::Stack::new(crate::items::ECLAT, 3); 27]);
                    g.open = Some(Open::Chest(p));
                }
                Some("four") => {
                    use crate::items::{self as it, Stack};
                    g.furnaces.insert((0, 0, 0), crate::survie::Furnace { s: [Stack::new(it::FER_BRUT, 9), Stack::new(it::HOUILLE, 4), Stack::new(it::L_CUIVRE, 2)], cook: 3.0, burn: 30.0, burn_max: 40.0 });
                    g.open = Some(Open::Furnace(p));
                }
                Some("mort") => {
                    g.hp = 0.0;
                    g.death = "L'encre vous a emporté.";
                }
                _ => {}
            }
        }
        if let Some(q) = o.nums("--souris") {
            inp.mouse = (q[0] as f32, q[1] as f32);
        }
        for _ in 0..(o.nums("--duree").map_or(0.0, |d| d[0]) * 60.0) as u32 {
            let f = a.tick(&mut r, &inp, 1.0 / 60.0, w, h);
            r.draw(&f, w, h, None);
        }
        r.wait();
        let t = Instant::now();
        let n = 60;
        for _ in 0..n {
            let f = a.tick(&mut r, &inp, 1.0 / 60.0, w, h);
            r.draw(&f, w, h, None);
            r.wait();
        }
        println!("image : {:.2} ms (CPU+GPU en série), sections visibles {}/{}", t.elapsed().as_secs_f32() * 1000.0 / n as f32, r.stats[0], r.stats[1]);
        let (x, y, d) = r.capture();
        match save_png(Path::new(p), x, y, &d) {
            Ok(()) => println!("écrit : {p}"),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
        return 0;
    }
    if o.has("--perf") {
        // survol à pleine vitesse : durées d'image, processeur et carte confondus
        let mut m = Meta { seed: seed_from("fanal"), creative: true, ..Default::default() };
        m.time = env::DAY * o.nums("--heure").map_or(10.0, |h| h[0]) / 24.0;
        a.play(Game::open(None, m, a.set.radius));
        settle(&mut r, &mut a, w, h, 60.0);
        let mut inp = Input::default();
        inp.held.extend([KeyCode::KeyW, KeyCode::ControlLeft]);
        {
            let g = a.game.as_mut().unwrap();
            g.pl.pos.y += 25.0;
            g.pl.fly = true;
            g.pl.pitch = -0.15;
        }
        let (mut cpu, mut all) = (vec![], vec![]);
        let t0 = Instant::now();
        let mut last = Instant::now();
        while t0.elapsed().as_secs_f32() < 20.0 {
            let dt = last.elapsed().as_secs_f32().min(0.1);
            last = Instant::now();
            let f = a.tick(&mut r, &inp, dt, w, h);
            let c = last.elapsed().as_secs_f32();
            r.draw(&f, w, h, None);
            let d = last.elapsed().as_secs_f32();
            r.wait();
            cpu.push((c * 1000.0, (d - c) * 1000.0));
            all.push(last.elapsed().as_secs_f32() * 1000.0);
            // cadence d'un écran à 165 Hz
            while last.elapsed().as_secs_f32() < 1.0 / 165.0 { std::thread::yield_now(); }
        }
        let pc = |v: &mut Vec<f32>| { v.sort_by(f32::total_cmp); let q = |k: f32| v[((v.len() - 1) as f32 * k) as usize]; format!("médiane {:.1} · 95 % {:.1} · 99 % {:.1} · max {:.1} ms", q(0.5), q(0.95), q(0.99), q(1.0)) };
        let worst = (0..all.len()).max_by(|a, b| all[*a].total_cmp(&all[*b])).unwrap();
        println!("{} images en {w}x{h}, la plus lente est la n° {worst}", all.len());
        println!("image entière : {}", pc(&mut all));
        println!("logique       : {}", pc(&mut cpu.iter().map(|c| c.0).collect()));
        println!("envoi dessin  : {}", pc(&mut cpu.iter().map(|c| c.1).collect()));
        println!("mémoire privée : {:.0} Mio", crate::tests::mem());
        return 0;
    }
    if let Some(t) = o.get("--test") {
        let mut b = Bot { r, a, w: 640, h: 360, n: 0, fail: 0, k: 0, skim: false };
        crate::tests::run(&mut b, t);
        println!("{} vérifications, {} échec(s)", b.n, b.fail);
        return (b.fail > 0) as i32;
    }
    eprintln!("option inconnue");
    2
}

/// Joueur automatique : passe par les mêmes entrées que la fenêtre.
pub struct Bot {
    pub k: u32,
    pub skim: bool,
    pub r: std::mem::ManuallyDrop<Renderer>,
    pub a: App,
    pub w: u32,
    pub h: u32,
    pub n: u32,
    pub fail: u32,
}
impl Bot {
    pub fn g(&mut self) -> &mut Game {
        self.a.game.as_mut().unwrap()
    }
    pub fn check(&mut self, what: &str, ok: bool) {
        self.n += 1;
        self.fail += !ok as u32;
        println!("  [{}] {what}", if ok { "ok" } else { "ÉCHEC" });
    }
    pub fn tick(&mut self, i: &mut Input) {
        let f = self.a.tick(&mut self.r, i, 1.0 / 60.0, self.w, self.h);
        self.k += 1;
        // `skim` ou pas de carte graphique : tout est simulé, une image dessinée sur vingt
        if !(self.skim || self.r.logiciel) || self.k % 20 == 0 { self.r.draw(&f, self.w, self.h, None); self.a.garder_vue(&self.r); }
        i.end();
    }
    pub fn load(&mut self) {
        settle(&mut self.r, &mut self.a, self.w, self.h, 30.0);
    }
    /// Tient des touches pendant `s` secondes simulées.
    pub fn hold(&mut self, keys: &[KeyCode], s: f32) {
        let mut i = Input::default();
        i.held.extend(keys);
        i.pressed.extend(keys);
        for _ in 0..(s * 60.0) as u32 {
            self.tick(&mut i);
        }
    }
    pub fn press(&mut self, k: KeyCode) {
        self.hold(&[k], 0.034);
    }
    pub fn look_at(&mut self, p: DVec3) {
        let g = self.g();
        let d = (p - g.pl.eye(1.0)).normalize();
        g.pl.yaw = (-d.x).atan2(-d.z) as f32;
        g.pl.pitch = d.y.asin() as f32;
    }
    pub fn mouse(&mut self, left: bool, s: f32) {
        let mut i = Input::default();
        i.lmb = left;
        i.lmb_p = left;
        i.rmb = !left;
        i.rmb_p = !left;
        for _ in 0..((s * 60.0) as u32).max(1) {
            self.tick(&mut i);
        }
        self.tick(&mut Input::default());
    }
    /// Clique un point de l'interface donné en pixels logiques.
    pub fn click_ui(&mut self, x: f32, y: f32) {
        let s = (self.h as f32 / 270.0).min(self.w as f32 / 440.0).floor().max(1.0);
        let mut i = Input { mouse: (x * s, y * s), lmb_p: true, ..Default::default() };
        self.tick(&mut i);
    }
}
