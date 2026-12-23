//! Application : menus, réglages, interface en jeu ; indépendante de la fenêtre.
use crate::blocks::*;
use crate::env;
use crate::game::{list_worlds, Game, Meta};
use crate::input::Input;
use crate::items;
use crate::models;
use crate::render::{Frame, Renderer};
use crate::ui::*;
use glam::{DVec3, Mat3, Vec3};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use winit::keyboard::KeyCode as K;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub fov: f32,
    pub sens: f32,
    pub radius: i32,
    pub scale: f32,
    pub vsync: bool,
    pub shadows: bool,
    pub full: bool,
    pub volume: f32,
    pub music: f32,
    /// balancement de la marche, secousses, élan de la course
    pub balance: bool,
    /// crans retirés à la taille de l'interface
    pub menu: u8,
    pub touches: Vec<crate::touches::Lien>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { fov: 75.0, sens: 1.0, radius: 11, scale: 1.0, vsync: true, shadows: true, full: false, volume: 0.8, music: 0.6, balance: true, menu: 0, touches: vec![] }
    }
}
impl Settings {
    fn path() -> PathBuf {
        crate::save::root().join("reglages.json")
    }
    pub fn load() -> Settings {
        std::fs::read(Self::path()).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
    }
    pub fn store(&self) {
        let _ = std::fs::create_dir_all(crate::save::root());
        let _ = std::fs::write(Self::path(), serde_json::to_vec_pretty(self).unwrap_or_default());
    }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Screen {
    Title,
    Worlds,
    Create,
    Settings,
    /// liste des commandes
    Keys,
    Play,
    Pause,
}
/// Mode photo : l'œil quitte le corps, le monde retient son souffle.
pub struct Photo {
    pub pos: DVec3,
    vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    time0: f64,
    expo0: f32,
    pub vie: bool,
    pub aide: bool,
}
/// Rayon d'action de l'œil autour du joueur.
const LAISSE: f64 = 90.0;
/// Taille d'une vignette de monde et place dans le bas de l'atlas.
const VUE: (u32, u32) = (256, 144);
fn vue_place(k: usize) -> (u32, u32) {
    (k as u32 % 4 * VUE.0, ATLAS - 2 * VUE.1 + k as u32 / 4 * VUE.1)
}
pub struct App {
    pub photo: Option<Photo>,
    idee: String,
    /// commande qui attend sa nouvelle touche
    saisie: Option<usize>,
    pub set: Settings,
    pub screen: Screen,
    back: Screen,
    pub game: Option<Game>,
    pub atlas: std::rc::Rc<Atlas>,
    pub quit: bool,
    pub want_grab: bool,
    pub hud: bool,
    pub debug: bool,
    pub shot: bool,
    /// prochaine image sans interface : elle servira de vignette au monde
    pub vue: bool,
    /// vignettes chargées dans l'atlas, par emplacement
    vues: [Option<PathBuf>; 8],
    worlds: Vec<(PathBuf, Meta)>,
    scroll: usize,
    confirm_del: Option<usize>,
    name: String,
    seed: String,
    creative: bool,
    field: u8,
    pub fps: f32,
    pub t: f32,
    pub apply: bool,
    pub bag: crate::inv::BagUi,
    pub audio: crate::audio::Audio,
    mood: crate::audio::Mood,
    mood_t: f32,
}

impl App {
    pub fn new(r: &mut Renderer, sound: bool) -> App {
        let mut atlas = Atlas::new();
        build_items(r, &mut atlas);
        r.set_ui_atlas(ATLAS, &atlas.px);
        let set = Settings::load();
        let mut a = App {
            photo: None, saisie: None, idee: String::new(),
            set, screen: Screen::Title, back: Screen::Title, game: None, atlas: std::rc::Rc::new(atlas), quit: false, want_grab: false, hud: true, debug: false, shot: false, vue: false, vues: Default::default(), worlds: list_worlds(), scroll: 0,
            confirm_del: None, name: String::new(), seed: String::new(), creative: false, field: 0, fps: 0.0, t: 0.0, apply: true, bag: Default::default(), audio: crate::audio::Audio::new(sound), mood: Default::default(), mood_t: 0.0,
        };
        a.panorama();
        a.proposer();
        a
    }
    /// Décor vivant derrière les menus.
    fn panorama(&mut self) {
        let meta = Meta { seed: 20261223, time: env::DAY * 0.262, creative: true, ..Default::default() };
        let mut g = Game::open(None, meta, 8);
        g.pl.fly = true;
        g.pl.pos.y += 13.0;
        g.pl.pitch = -0.08;
        g.freeze_time = true;
        self.game = Some(g);
        self.screen = Screen::Title;
    }
    /// Garde l'image qui vient d'être dessinée comme vignette du monde ouvert.
    pub fn garder_vue(&mut self, r: &Renderer) {
        if !std::mem::take(&mut self.vue) { return; }
        let Some(d) = self.game.as_ref().and_then(|g| g.dir.clone()) else { return };
        let (w, h, px) = r.capture();
        let mut v = crate::render::reduire(w, h, &px, VUE.0, VUE.1);
        // une vue de nuit ou d'abri reste lisible en petit
        let mut l: Vec<u8> = v.chunks_exact(4).map(|p| p[0].max(p[1]).max(p[2])).collect();
        l.sort_unstable();
        let k = (150.0 / l[l.len() * 98 / 100].max(1) as f32).clamp(1.0, 5.0);
        for p in v.chunks_exact_mut(4) { for c in &mut p[..3] { *c = (*c as f32 * k).min(255.0) as u8; } }
        let _ = crate::render::save_png(&d.join("vue.png"), VUE.0, VUE.1, &v);
    }
    /// Charge les vignettes des mondes affichés.
    fn montrer_vues(&mut self, r: &Renderer) {
        for k in 0..self.vues.len() {
            let Some((p, _)) = self.worlds.get(self.scroll + k) else { break };
            if self.vues[k].as_ref() == Some(p) { continue; }
            let px = match crate::render::load_png(&p.join("vue.png")) {
                Some((w, h, px)) if (w, h) == VUE => px,
                _ => (0..VUE.1).flat_map(|y| (0..VUE.0).flat_map(move |_| { let t = y as f32 / VUE.1 as f32; [(26.0 + 46.0 * t) as u8, (34.0 + 36.0 * t) as u8, (62.0 + 30.0 * t) as u8, 255] })).collect(),
            };
            let (x, y) = vue_place(k);
            r.ui_patch(x, y, VUE.0, VUE.1, &px);
            self.vues[k] = Some(p.clone());
        }
    }
    pub fn play(&mut self, g: Game) {
        self.game = Some(g);
        self.screen = Screen::Play;
        self.want_grab = true;
    }
    fn leave(&mut self) {
        if let Some(g) = &mut self.game {
            g.save();
        }
        self.worlds = list_worlds();
        self.vues = Default::default();
        self.panorama();
        self.want_grab = false;
    }
    /// Une image complète : logique puis description du rendu.
    /// Transmet les bruitages en attente et le décor sonore.
    fn sounds(&mut self, dt: f32) {
        let menu = matches!(self.screen, Screen::Title | Screen::Worlds | Screen::Create) || (matches!(self.screen, Screen::Settings | Screen::Keys) && self.back == Screen::Title);
        if let Some(g) = &mut self.game {
            let (s, c) = g.pl.yaw.sin_cos();
            let e = g.pl.eye(1.0);
            for (f, at, v) in std::mem::take(&mut g.sfx) {
                if menu {
                    continue;
                }
                let rel = at.map(|p| { let d = (p - e).as_vec3(); glam::Vec3::new(d.x * c - d.z * s, d.y, d.x * s + d.z * c) });
                self.audio.play(f, rel, v, 0.5 * self.mood.cave);
            }
        }
        self.mood_t -= dt;
        if self.mood_t < 0.0 {
            self.mood_t = 0.1;
            let mut m = self.game.as_ref().map_or(Default::default(), |g| g.mood());
            if menu {
                m = crate::audio::Mood { day: 0.7, wind: 0.10, menu: 1.0, ..Default::default() };
            }
            m.volume = self.set.volume * if self.screen == Screen::Pause { 0.6 } else { 1.0 };
            m.music = self.set.music * if self.game.as_ref().map_or(false, |g| g.chant.vif > 0.0) { 0.0 } else { 1.0 };
            self.mood = m;
            self.audio.mood(m);
        }
    }
    pub fn tick(&mut self, r: &mut Renderer, inp: &Input, dt: f32, w: u32, h: u32) -> Frame {
        self.t += dt;
        self.sounds(dt);
        r.scale = self.set.scale;
        r.shadows = self.set.shadows;
        let playing = self.screen == Screen::Play;
        let menu_bg = matches!(self.screen, Screen::Title | Screen::Worlds | Screen::Create) || (matches!(self.screen, Screen::Settings | Screen::Keys) && self.back == Screen::Title);
        if self.photo.is_some() && (!playing || self.game.as_ref().map_or(true, |g| g.hp <= 0.0)) { self.photo_fin(); }
        let photo = self.photo_step(inp, dt);
        crate::touches::publier(&self.set.touches);
        // --- sac et panneaux
        let mut toggled = photo;
        if self.screen != Screen::Keys { self.saisie = None; }
        if let (Some(i), Some((k, n))) = (self.saisie, inp.brute.clone()) {
            toggled = true;
            if k == K::Escape { self.saisie = None; }
            else if !crate::touches::fixe(k) {
                crate::touches::lier(&mut self.set.touches, crate::touches::ACTIONS[i].0, k, n);
                self.set.store();
                self.saisie = None;
            }
        }
        if playing && self.photo.is_none() && !photo {
            if let Some(g) = &mut self.game {
                if g.open.is_some() && (inp.hit(K::Escape) || inp.hit(K::KeyE) || inp.hit(K::KeyJ)) {
                    self.bag.close(g);
                    toggled = true;
                } else if g.ready && g.hp > 0.0 && g.sleeping.is_none() && inp.hit(K::KeyE) {
                    g.open = Some(crate::survie::Open::Bag);
                } else if g.ready && g.hp > 0.0 && g.sleeping.is_none() && inp.hit(K::KeyJ) {
                    g.open = Some(crate::survie::Open::Book);
                }
            }
        }
        if inp.hit(K::Escape) && !toggled {
            match self.screen {
                Screen::Play => {
                    self.screen = Screen::Pause;
                    self.want_grab = false;
                    self.vue = self.game.as_ref().is_some_and(|g| g.ready && g.dir.is_some());
                    if let Some(g) = &mut self.game {
                        g.save();
                    }
                }
                Screen::Pause => {
                    self.screen = Screen::Play;
                    self.want_grab = true;
                }
                Screen::Settings => {
                    self.set.store();
                    self.screen = self.back.clone();
                }
                Screen::Keys => self.screen = if self.back == Screen::Pause { Screen::Pause } else { Screen::Settings },
                Screen::Worlds | Screen::Create => self.screen = Screen::Title,
                Screen::Title => {}
            }
        }
        if inp.hit(K::F1) {
            self.hud = !self.hud;
        }
        if inp.hit(K::F3) {
            self.debug = !self.debug;
        }
        if inp.hit(K::F2) {
            self.shot = true;
        }
        if self.screen == Screen::Worlds { self.montrer_vues(r); }
        let Some(g) = &mut self.game else { unreachable!() };
        if g.world.radius != self.set.radius && !menu_bg {
            g.world.set_radius(self.set.radius);
        }
        if menu_bg {
            g.pl.yaw = 0.6 + self.t * 0.012;
        }
        let paused = self.screen == Screen::Pause || (matches!(self.screen, Screen::Settings | Screen::Keys) && !menu_bg);
        let fige = self.photo.as_ref().is_some_and(|p| !p.vie);
        if g.hp <= 0.0 && g.open.is_some() {
            self.bag.close(g);
        }
        g.balance = self.set.balance;
        g.update(if playing && g.open.is_none() && self.photo.is_none() && !photo { Some(inp) } else { None }, if paused || fige { 0.0 } else { dt }, 0.0021 * self.set.sens);
        let mut f = g.frame(r, if menu_bg { 62.0 } else { self.photo.as_ref().map_or(self.set.fov, |p| p.fov) }, self.hud && !menu_bg && self.photo.is_none());
        if menu_bg {
            f.view_ents.clear();
            f.parts.clear();
        }
        let atlas = self.atlas.clone();
        let mut ui = Ui::new(&atlas, w, h, inp.mouse, self.set.menu);
        ui.click = inp.lmb_p;
        ui.rclick = inp.rmb_p;
        match self.screen.clone() {
            Screen::Play => {
                if let Some(p) = &self.photo {
                    if p.aide && !self.shot { cadre(&mut ui, g, p); }
                } else if self.hud {
                    hud(&mut ui, g, self.debug, self.fps, r);
                }
                if let Some(o) = g.open {
                    self.bag.show(&mut ui, g, inp, o);
                }
                if g.hp <= 0.0 && death(&mut ui, g) {
                    g.respawn();
                }
                self.want_grab = g.open.is_none() && g.hp > 0.0;
            }
            s => {
                if s == Screen::Pause && self.hud {
                    hud(&mut ui, g, false, self.fps, r);
                }
                self.menus(&mut ui, inp, s);
            }
        }
        f.ui = ui.v;
        if self.vue {
            f.ui.clear();
            f.view_ents.clear();
        }
        f
    }

    fn photo_fin(&mut self) {
        if let (Some(p), Some(g)) = (self.photo.take(), &mut self.game) {
            if !p.vie || (g.time - p.time0).abs() > 0.0 { g.time = p.time0; }
            g.expo = p.expo0;
            g.oeil = None;
        }
    }
    /// Commandes du mode photo ; vrai si l'image en cours lui appartient.
    fn photo_step(&mut self, inp: &Input, dt: f32) -> bool {
        if self.screen != Screen::Play { return false; }
        let Some(g) = &mut self.game else { return false };
        let Some(p) = &mut self.photo else {
            if inp.hit(K::KeyP) && g.ready && g.hp > 0.0 && g.open.is_none() && g.sleeping.is_none() {
                let (s, c) = g.pl.yaw.sin_cos();
                let eye = g.pl.eye(1.0);
                // recule un peu pour voir le veilleur, si la place existe
                let d = Vec3::new(s, 0.35, c).normalize();
                let t = crate::player::raycast(eye, d, 3.6, false, &|x, y, z| g.world.get(x, y, z), &|s, _, _, _| def(s).solid).map_or(3.2, |h| (h.t - 0.4).max(0.0));
                self.photo = Some(Photo { pos: eye + (d * t).as_dvec3(), vel: Vec3::ZERO, yaw: g.pl.yaw, pitch: g.pl.pitch - 0.12, fov: 60.0, time0: g.time, expo0: g.expo, vie: false, aide: true });
                return true;
            }
            return false;
        };
        if inp.hit(K::KeyP) || inp.hit(K::Escape) {
            self.photo_fin();
            return true;
        }
        let k = 0.0021 * self.set.sens * p.fov / 75.0;
        p.yaw -= inp.look.0 * k;
        p.pitch = (p.pitch - inp.look.1 * k).clamp(-1.55, 1.55);
        p.fov = (p.fov * (1.0 - inp.wheel * 0.07)).clamp(12.0, 110.0);
        let ax = |a: K, b: K| inp.down(a) as i32 as f32 - inp.down(b) as i32 as f32;
        let (s, c) = p.yaw.sin_cos();
        let f = Vec3::new(-s * p.pitch.cos(), p.pitch.sin(), -c * p.pitch.cos());
        let want = (f * ax(K::KeyW, K::KeyS) + Vec3::new(c, 0.0, -s) * ax(K::KeyD, K::KeyA) + Vec3::Y * ax(K::Space, K::ShiftLeft)).normalize_or_zero() * if inp.down(K::ControlLeft) { 16.0 } else { 4.5 };
        p.vel += (want - p.vel) * (dt * 5.0).min(1.0);
        // l'œil glisse contre la matière
        let lueur = g.glow();
        let m = crate::player::sweep(&g.world, &[], crate::player::Aabb::feet(p.pos - DVec3::Y * 0.18, 0.18, 0.36), (p.vel * dt).as_dvec3(), 0.0, &lueur);
        p.pos += m.d;
        let o = p.pos - g.pl.pos;
        if o.length() > LAISSE { p.pos = g.pl.pos + o.normalize() * LAISSE; }
        let h = ax(K::ArrowRight, K::ArrowLeft) as f64;
        g.time = (g.time + h * dt as f64 * env::DAY / 24.0 * if inp.down(K::ControlLeft) { 4.0 } else { 1.0 }).max(0.0);
        if inp.hit(K::KeyV) { p.vie = !p.vie; }
        if inp.hit(K::F1) { p.aide = !p.aide; self.hud = !self.hud; }
        if inp.lmb_p || inp.hit(K::Enter) { self.shot = true; }
        g.oeil = Some((p.pos, p.yaw, p.pitch));
        g.expo += (g.expo_but(p.pos) - g.expo) * (dt * 2.5).min(1.0);
        true
    }
    fn menus(&mut self, ui: &mut Ui, inp: &Input, s: Screen) {
        let (w, h) = (ui.w, ui.h);
        let cx = (w / 2.0).round();
        match s {
            Screen::Title => {
                ui.grad(0.0, 0.0, w, h * 0.5, hex(0x0a0f1e, 0.55), hex(0x0a0f1e, 0.0));
                ui.grad(0.0, h * 0.5, w, h * 0.5, hex(0x0a0f1e, 0.0), hex(0x0a0f1e, 0.75));
                logo(ui, cx, 34.0, self.t);
                ui.center(cx, 96.0, "Ici, la lumière est une matière.", CREAM);
                let (bw, x) = (150.0, cx - 75.0);
                let mut y = 128.0;
                if let Some((p, m)) = self.worlds.first().cloned() {
                    if ui.button(x, y, bw, 20.0, &format!("Reprendre « {} »", clipn(&m.name, 14)), true) {
                        self.load(p, m);
                        return;
                    }
                    y += 24.0;
                }
                if ui.button(x, y, bw, 20.0, "Nouveau monde", true) {
                    self.open_create();
                }
                if ui.button(x, y + 24.0, bw, 20.0, "Mondes", !self.worlds.is_empty()) {
                    self.screen = Screen::Worlds;
                    self.scroll = 0;
                }
                if ui.button(x, y + 48.0, 73.0, 20.0, "Réglages", true) {
                    self.back = Screen::Title;
                    self.screen = Screen::Settings;
                }
                if ui.button(x + 77.0, y + 48.0, 73.0, 20.0, "Quitter", true) {
                    self.quit = true;
                }
                ui.text(5.0, h - 11.0, concat!("FANAL ", env!("CARGO_PKG_VERSION")), DIM);
            }
            Screen::Worlds => {
                ui.rect(0.0, 0.0, w, h, hex(0x0a0f1e, 0.45));
                let (pw, x) = (300.0, cx - 150.0);
                ui.panel(x, 16.0, pw, h - 32.0);
                ui.center(cx, 25.0, "MONDES", BRASS);
                let rows = (((h - 86.0) / 44.0) as usize).clamp(1, 8);
                let max = self.worlds.len().saturating_sub(rows);
                self.scroll = (self.scroll as i32 - inp.wheel as i32).clamp(0, max as i32) as usize;
                let mut act = None;
                for (i, (_, m)) in self.worlds.iter().enumerate().skip(self.scroll).take(rows) {
                    let y = 42.0 + (i - self.scroll) as f32 * 44.0;
                    ui.rect(x + 8.0, y, pw - 16.0, 40.0, INK2);
                    ui.frame(x + 8.0, y, pw - 16.0, 40.0, LINE);
                    let (vx, vy) = vue_place(i - self.scroll);
                    ui.quad([x + 10.0, y + 2.0, 64.0, 36.0], [vx as f32, vy as f32, VUE.0 as f32, VUE.1 as f32], [[1.0; 4]; 2]);
                    ui.text(x + 81.0, y + 11.0, &clipn(&m.name, 20), CREAM);
                    ui.text(x + 81.0, y + 23.0, &format!("{} · jour {} · {} min", if m.creative { "Créatif" } else { "Survie" }, env::day(m.time), (m.played / 60.0) as u32), DIM);
                    if ui.button(x + pw - 58.0, y + 2.0, 48.0, 18.0, "Jouer", true) {
                        act = Some((i, true));
                    }
                    let sure = self.confirm_del == Some(i);
                    if ui.button(x + pw - 58.0, y + 20.0, 48.0, 18.0, if sure { "Sûr ?" } else { "Effacer" }, true) {
                        act = Some((i, false));
                    }
                }
                if ui.button(cx - 50.0, h - 42.0, 100.0, 18.0, "Retour", true) {
                    self.screen = Screen::Title;
                }
                match act {
                    Some((i, true)) => {
                        let (p, m) = self.worlds[i].clone();
                        self.load(p, m);
                    }
                    Some((i, false)) if self.confirm_del == Some(i) => {
                        // ne supprime que des dossiers de monde reconnus
                        let p = &self.worlds[i].0;
                        if p.join("monde.json").exists() && p.parent() == Some(&crate::save::root()) {
                            let _ = std::fs::remove_dir_all(p);
                        }
                        self.confirm_del = None;
                        self.worlds = list_worlds();
                    }
                    Some((i, false)) => self.confirm_del = Some(i),
                    None => {}
                }
            }
            Screen::Create => {
                ui.rect(0.0, 0.0, w, h, hex(0x0a0f1e, 0.45));
                let (pw, x, y) = (260.0, cx - 130.0, h / 2.0 - 92.0);
                ui.panel(x, y, pw, 184.0);
                ui.center(cx, y + 9.0, "NOUVEAU MONDE", BRASS);
                if inp.hit(K::Tab) {
                    self.field ^= 1;
                }
                for (k, label) in ["Nom", "Graine (vide : au hasard)"].into_iter().enumerate() {
                    let fy = y + 26.0 + k as f32 * 36.0;
                    ui.text(x + 14.0, fy, label, DIM);
                    let on = self.field == k as u8;
                    ui.rect(x + 14.0, fy + 11.0, pw - 28.0, 17.0, hex(0x0c1120, 0.95));
                    ui.frame(x + 14.0, fy + 11.0, pw - 28.0, 17.0, if on { BRASS } else { LINE });
                    if ui.click && ui.over(x + 14.0, fy + 11.0, pw - 28.0, 17.0) {
                        self.field = k as u8;
                    }
                    let v = if k == 0 { &mut self.name } else { &mut self.seed };
                    if on {
                        for c in inp.text.chars().filter(|c| !c.is_control() && crate::font::glyph(*c).is_some()) {
                            if v.chars().count() < 28 {
                                v.push(c);
                            }
                        }
                        if inp.hit(K::Backspace) {
                            v.pop();
                        }
                    }
                    if k == 0 && v.is_empty() { ui.text(x + 19.0, fy + 16.0, &self.idee, [0.55, 0.60, 0.72, 0.65]); }
                    let s = if on && (self.t * 2.0) as i32 % 2 == 0 { format!("{v}_") } else { v.clone() };
                    ui.text(x + 19.0, fy + 16.0, &s, CREAM);
                }
                let my = y + 102.0;
                for (k, (t, d)) in [("Survie", "Mains vides. La nuit monte."), ("Créatif", "Tous les blocs, et le vol.")].into_iter().enumerate() {
                    let bx = x + 14.0 + k as f32 * 118.0;
                    let on = self.creative == (k == 1);
                    if ui.button(bx, my, 114.0, 18.0, t, true) {
                        self.creative = k == 1;
                    }
                    if on {
                        ui.frame(bx, my, 114.0, 18.0, BRASS);
                        ui.center(cx, my + 24.0, d, DIM);
                    }
                }
                if ui.button(x + 14.0, y + 152.0, 114.0, 20.0, "Retour", true) {
                    self.screen = Screen::Title;
                }
                if ui.button(x + 132.0, y + 152.0, 114.0, 20.0, "Créer", true) || inp.hit(K::Enter) {
                    let n = if self.name.trim().is_empty() { self.idee.clone() } else { self.name.trim().to_string() };
                    let g = Game::create(&n, &self.seed, self.creative, self.set.radius);
                    self.play(g);
                }
            }
            Screen::Settings => {
                ui.rect(0.0, 0.0, w, h, hex(0x0a0f1e, 0.45));
                let (pw, x, y) = (280.0, cx - 140.0, h / 2.0 - 90.0);
                ui.panel(x, y, pw, 180.0);
                ui.center(cx, y + 9.0, "RÉGLAGES", BRASS);
                let held = inp.lmb;
                let s = &mut self.set;
                let (a, b, sw) = (x + 12.0, x + 142.0, 126.0);
                let mut row = y + 26.0;
                if let Some(v) = ui.slider(a, row, sw, &format!("Champ de vision : {}°", s.fov as i32), (s.fov - 50.0) / 60.0, held) {
                    s.fov = (50.0 + v * 60.0).round();
                }
                if let Some(v) = ui.slider(b, row, sw, &format!("Souris : {} %", (s.sens * 100.0).round()), (s.sens - 0.2) / 2.3, held) {
                    s.sens = ((0.2 + v * 2.3) * 20.0).round() / 20.0;
                }
                row += 22.0;
                if let Some(v) = ui.slider(a, row, sw, &format!("Vue : {} blocs", s.radius * 32), (s.radius - 5) as f32 / 13.0, held) {
                    s.radius = 5 + (v * 13.0).round() as i32;
                }
                if let Some(v) = ui.slider(b, row, sw, &format!("Finesse : {} %", (s.scale * 100.0).round()), (s.scale - 0.5) / 0.5, held) {
                    s.scale = ((0.5 + v * 0.5) * 20.0).round() / 20.0;
                }
                row += 22.0;
                if let Some(v) = ui.slider(a, row, sw, &format!("Volume : {} %", (s.volume * 100.0).round()), s.volume, held) {
                    s.volume = v;
                }
                if let Some(v) = ui.slider(b, row, sw, &format!("Musique : {} %", (s.music * 100.0).round()), s.music, held) {
                    s.music = v;
                }
                row += 22.0;
                let oui = |b: bool| if b { "oui" } else { "non" };
                if ui.button(a, row, sw, 16.0, &format!("Ombres : {}", oui(s.shadows)), true) {
                    s.shadows = !s.shadows;
                }
                if ui.button(b, row, sw, 16.0, &format!("Synchro verticale : {}", oui(s.vsync)), true) {
                    s.vsync = !s.vsync;
                    self.apply = true;
                }
                row += 20.0;
                if ui.button(a, row, sw, 16.0, &format!("Plein écran : {}", oui(s.full)), true) {
                    s.full = !s.full;
                    self.apply = true;
                }
                if ui.button(b, row, sw, 16.0, "Commandes", true) {
                    self.screen = Screen::Keys;
                }
                row += 20.0;
                if ui.button(a, row, sw, 16.0, &format!("Balancement : {}", oui(s.balance)), true) { s.balance = !s.balance; }
                if ui.button(b, row, sw, 16.0, &format!("Interface : {}", ["grande", "moyenne", "petite"][s.menu.min(2) as usize]), true) { s.menu = (s.menu + 1) % 3; }
                if ui.button(cx - 50.0, y + 154.0, 100.0, 18.0, "Retour", true) {
                    self.set.store();
                    self.screen = self.back.clone();
                }
            }
            Screen::Keys => {
                ui.rect(0.0, 0.0, w, h, hex(0x0a0f1e, 0.55));
                let (pw, ph) = (376.0, 208.0);
                let (x, y) = ((cx - pw / 2.0).round(), (h / 2.0 - ph / 2.0).round());
                ui.panel(x, y, pw, ph);
                ui.center(cx, y + 9.0, "COMMANDES", BRASS);
                for (i, (k, _, t)) in crate::touches::ACTIONS.iter().enumerate() {
                    let (c, l) = (i / 9, i % 9);
                    let (kx, ky) = (x + 12.0 + c as f32 * 180.0, y + 24.0 + l as f32 * 13.5);
                    let attend = self.saisie == Some(i);
                    let n = if attend { if self.t.fract() < 0.6 { "?".to_string() } else { String::new() } } else { crate::touches::nom(*k) };
                    if ui.button(kx, ky, 46.0, 12.0, &n, true) { self.saisie = if attend { None } else { Some(i) }; }
                    if attend { ui.frame(kx, ky, 46.0, 12.0, BRASS); }
                    ui.text(kx + 52.0, ky + 2.0, t, if attend { CREAM } else { DIM });
                }
                let by = y + 149.0;
                ui.rect(x + 10.0, by - 2.0, pw - 20.0, 1.0, LINE);
                if self.saisie.is_some() {
                    ui.center(cx, by + 9.0, "Pressez la nouvelle touche. Échap : annuler.", BRASS);
                } else {
                    ui.text(x + 12.0, by + 3.0, "Clic gauche casser, frapper · droit poser, activer · milieu prendre", DIM);
                    ui.text(x + 12.0, by + 13.0, "Molette, 1-9 objet · F1 interface · F2 image · F3 infos · F11 écran", DIM);
                    ui.text(x + 12.0, by + 23.0, "Cliquez sur une touche pour la changer.", CREAM);
                }
                if ui.button(cx - 104.0, y + ph - 23.0, 100.0, 17.0, "Par défaut", !self.set.touches.is_empty()) {
                    self.set.touches.clear();
                    self.set.store();
                }
                if ui.button(cx + 4.0, y + ph - 23.0, 100.0, 17.0, "Retour", true) {
                    self.screen = if self.back == Screen::Pause { Screen::Pause } else { Screen::Settings };
                }
            }
            Screen::Pause => {
                ui.rect(0.0, 0.0, w, h, hex(0x0a0f1e, 0.5));
                let (x, y) = (cx - 80.0, h / 2.0 - 72.0);
                ui.panel(x, y, 160.0, 136.0);
                ui.center(cx, y + 9.0, "PAUSE", BRASS);
                if ui.button(x + 12.0, y + 24.0, 136.0, 20.0, "Reprendre", true) {
                    self.screen = Screen::Play;
                    self.want_grab = true;
                }
                if ui.button(x + 12.0, y + 48.0, 136.0, 20.0, "Réglages", true) {
                    self.back = Screen::Pause;
                    self.screen = Screen::Settings;
                }
                if ui.button(x + 12.0, y + 72.0, 136.0, 20.0, "Commandes", true) {
                    self.back = Screen::Pause;
                    self.screen = Screen::Keys;
                }
                if ui.button(x + 12.0, y + 102.0, 136.0, 20.0, "Sauvegarder et quitter", true) {
                    self.leave();
                }
            }
            Screen::Play => {}
        }
    }
    fn open_create(&mut self) {
        self.screen = Screen::Create;
        self.proposer();
        self.name.clear();
        self.seed.clear();
        self.field = 0;
    }
    /// Nom de monde proposé, différent à chaque fois.
    fn proposer(&mut self) {
        let k = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.subsec_millis() as i32 * 31 + d.as_secs() as i32 % 9973);
        let lieu = crate::ruins::nom([k, 3, k / 7]);
        self.idee = format!("{} {lieu}", ["Les rives de", "La combe de", "Le guet de", "Les hauts de", "Le val de", "La veille de"][k as usize % 6]);
    }
    fn load(&mut self, p: PathBuf, m: Meta) {
        let g = Game::open(Some(p), m, self.set.radius);
        self.play(g);
    }
    pub fn finish(&mut self) {
        if let Some(g) = &mut self.game {
            if g.dir.is_some() {
                g.save();
            }
        }
        self.set.store();
    }
}
fn clipn(s: &str, n: usize) -> String {
    if s.chars().count() > n { s.chars().take(n - 1).chain(['…']).collect() } else { s.into() }
}

/// Titre dessiné en gros pixels, le second A est une lanterne allumée.
pub fn logo(ui: &mut Ui, cx: f32, y: f32, t: f32) {
    let k = 6.0;
    let word = "FANAL";
    let w = ui.width(word) * k;
    let mut x = (cx - w / 2.0).round();
    for (i, c) in word.chars().enumerate() {
        let (gw, rows) = crate::font::glyph(c).unwrap();
        for (j, r) in rows.iter().enumerate().skip(3).take(7) {
            for (n, on) in r.iter().enumerate() {
                let (px, py) = (x + n as f32 * k, y + (j - 3) as f32 * k);
                if *on {
                    ui.rect(px + 2.0, py + 2.0, k, k, hex(0x05070d, 0.6));
                }
            }
        }
        for (j, r) in rows.iter().enumerate().skip(3).take(7) {
            for (n, on) in r.iter().enumerate() {
                let (px, py) = (x + n as f32 * k, y + (j - 3) as f32 * k);
                let f = (j - 3) as f32 / 7.0;
                if *on {
                    let a = [1.0 - 0.10 * f, 0.95 - 0.23 * f, 0.84 - 0.42 * f, 1.0];
                    ui.rect(px, py, k, k, a);
                    ui.rect(px, py, k, 1.0, hex(0xffffff, 0.45));
                } else if i == 3 && (1..=2).contains(&(j - 3)) && (1..=3).contains(&n) {
                    let fl = 0.75 + 0.25 * (t * 5.0 + n as f32).sin() * (t * 2.3).cos();
                    ui.rect(px, py, k, k, [1.0, 0.72, 0.26, fl]);
                }
            }
        }
        x += (gw as f32 + 1.0) * k;
    }
}

/// Repères du mode photo : tiers, heure, focale.
fn cadre(ui: &mut Ui, g: &Game, p: &Photo) {
    let (w, h) = (ui.w, ui.h);
    for i in 1..3 {
        ui.rect((w * i as f32 / 3.0).round(), 0.0, 1.0, h, hex(0xfff6e0, 0.10));
        ui.rect(0.0, (h * i as f32 / 3.0).round(), w, 1.0, hex(0xfff6e0, 0.10));
    }
    ui.grad(0.0, h - 34.0, w, 34.0, hex(0x0a0f1e, 0.0), hex(0x0a0f1e, 0.75));
    let t = env::tod(g.time) * 24.0;
    let mm = 12.0 / (p.fov.to_radians() / 2.0).tan();
    ui.text(8.0, 8.0, "PHOTO", BRASS);
    ui.text(44.0, 8.0, &format!("{:02} h {:02} · {mm:.0} mm · {}", t as i32, (t.fract() * 60.0) as i32, if p.vie { "le monde vit" } else { "monde figé" }), CREAM);
    ui.center(w / 2.0, h - 24.0, &format!("Clic : enregistrer · Molette : focale · Flèches : heure · {} : figer ou non", crate::touches::nom(K::KeyV)), CREAM);
    ui.center(w / 2.0, h - 12.0, "ZQSD, Espace, Maj : déplacer l'œil · F1 : cacher l'aide · P : revenir", DIM);
}
fn hud(ui: &mut Ui, g: &Game, debug: bool, fps: f32, r: &Renderer) {
    let (w, h) = (ui.w, ui.h);
    let (cx, cy) = ((w / 2.0).floor(), (h / 2.0).floor());
    if !g.ready {
        ui.rect(0.0, 0.0, w, h, hex(0x0a0f1e, 1.0));
        logo(ui, cx, cy - 50.0, g.clock);
        let p = (g.world.ready_radius / 2.5).clamp(0.0, 1.0);
        ui.rect(cx - 60.0, cy + 20.0, 120.0, 4.0, INK2);
        ui.rect(cx - 60.0, cy + 20.0, 120.0 * p, 4.0, BRASS);
        ui.center(cx, cy + 32.0, "Le monde se dessine…", DIM);
        return;
    }
    // réticule
    for (x, y, a, b) in [(-3.0, 0.0, 2.0, 1.0), (2.0, 0.0, 2.0, 1.0), (0.0, -3.0, 1.0, 2.0), (0.0, 2.0, 1.0, 2.0)] {
        ui.rect(cx + x, cy + y, a, b, hex(0xfff6e0, 0.85));
    }
    if g.mark > 0.0 {
        let k = (g.mark * 4.0).min(1.0);
        for (x, y) in [(-5.0, -5.0), (4.0, -5.0), (-5.0, 4.0), (4.0, 4.0)] {
            ui.rect(cx + x, cy + y, 1.0, 1.0, [1.0, 0.85, 0.45, k]);
            ui.rect(cx + x * 0.8, cy + y * 0.8, 1.0, 1.0, [1.0, 0.85, 0.45, k]);
        }
    }
    if let Some(l) = &g.levi {
        // cinq lumières à délivrer
        let on = (l.t * 6.0).sin() > 0.0 && l.st == crate::leviathan::Lv::Vise;
        ui.center(cx, 25.0, "LÉVIATHAN D'ENCRE", if on { RED } else { CREAM });
        for k in 0..5 {
            let x = cx - 62.0 + k as f32 * 25.0;
            let v = (g.meta.levi[k] / crate::leviathan::VIE).clamp(0.0, 1.0);
            ui.rect(x, 36.0, 24.0, 6.0, hex(0x141a2b, 0.85));
            ui.rect(x + 1.0, 37.0, 22.0 * v, 4.0, if l.flash[k] > 0.3 { CREAM } else { BRASS });
        }
    }
    hotbar(ui, g, cx, h - 24.0);
    if !g.meta.creative {
        vitals(ui, g, cx, h - 37.0);
    }
    tide(ui, g);
    compass(ui, g);
    // étape en cours, puis annonce quand elle est franchie
    if let (Some((i, t)), None) = (g.fait, g.open) {
        let a = (t * 1.5).min(1.0) * ((5.0 - t) * 3.0).min(1.0);
        let s = crate::carnet::PAS[i].0;
        let bw = ui.width(s).max(70.0) + 40.0;
        ui.rect(cx - bw / 2.0, 62.0, bw, 27.0, [0.06, 0.08, 0.15, 0.80 * a]);
        ui.rect(cx - bw / 2.0, 62.0, bw, 1.0, [BRASS[0], BRASS[1], BRASS[2], a]);
        ui.rect(cx - bw / 2.0, 88.0, bw, 1.0, [BRASS[0], BRASS[1], BRASS[2], a]);
        ui.center(cx, 66.0, "Étape franchie", [BRASS[0], BRASS[1], BRASS[2], a]);
        ui.center(cx, 77.0, s, [0.96, 0.94, 0.88, a]);
    }
    if !g.meta.creative && g.open.is_none() {
        if let Some(i) = g.goal() {
            ui.rect(6.0, 8.0, 3.0, 3.0, BRASS);
            ui.text(12.0, 6.0, crate::carnet::PAS[i].0, [0.88, 0.80, 0.62, 0.9]);
            if g.meta.played < 90.0 && 70.0 + ui.width(crate::carnet::PAS[i].0) < cx - 98.0 { ui.text(12.0 + ui.width(crate::carnet::PAS[i].0) + 8.0, 6.0, &format!("{} : carnet", crate::touches::nom(K::KeyJ)), DIM); }
        }
    }
    if g.hop > 0.0 {
        ui.rect(0.0, 0.0, w, h, [1.0, 0.93, 0.75, g.hop.min(1.0)]);
    }
    for (i, (s, l)) in g.picked.iter().rev().enumerate() {
        let a = l.min(1.0);
        let y = h - 22.0 - i as f32 * 13.0;
        ui.icon(s.id as u32, w - 16.0, y, 12.0, [1.0, 1.0, 1.0, a]);
        ui.right(w - 19.0, y + 3.0, &format!("{} +{}", items::name(s.id), s.n), [0.96, 0.94, 0.88, a]);
    }
    if let Some(t) = g.sleeping {
        let k = (1.0 - (t - 1.5).abs() / 1.5).clamp(0.0, 1.0) * 1.6;
        ui.rect(0.0, 0.0, w, h, hex(0x05070d, k.min(1.0)));
    }
    if let Some(n) = g.helm.and_then(|i| g.nefs.get(i)) {
        let s = format!("Altitude {:.0} · {:.0} blocs/s", n.pos.y - crate::gen::SEA as f64, n.vel.length());
        ui.center(cx, h - 74.0, &s, BRASS);
        ui.center(cx, h - 63.0, &{ let n = crate::touches::nom; format!("{} monter · {} descendre · {} virer · {} vue · {} lâcher · {} amarrer", n(K::Space), n(K::ShiftLeft), n(K::KeyR), n(K::KeyT), n(K::KeyV), n(K::KeyC)) }, CREAM);
    } else if g.nefs.iter().any(|n| n.hold().hits(&g.pl.aabb())) {
        ui.center(cx, h - 63.0, "V prendre la barre · C amarrer", CREAM);
    }
    if !g.truelle.plan.is_empty() && g.open.is_none() {
        let n = g.truelle.plan.len();
        ui.center(cx, cy + 12.0, &format!("{} × {n}", items::name(id(g.truelle.s) as u16)), BRASS);
    }
    if g.shape_t > 0.0 {
        ui.center(cx, h - 58.0, SHAPES[g.shape as usize], [BRASS[0], BRASS[1], BRASS[2], (g.shape_t * 2.0).min(1.0)]);
    }
    let mut y = if g.levi.is_some() { 50.0 } else { 20.0 };
    for (t, l) in &g.toast {
        let a = l.min(1.0);
        // la colonne s'arrête avant la boussole
        let v = ui.wrap(t, cx - 112.0);
        ui.rect(6.0, y + 1.0, 1.0, v.len() as f32 * 10.0 - 2.0, [BRASS[0], BRASS[1], BRASS[2], 0.8 * a]);
        for s in &v { ui.text(11.0, y, s, [0.96, 0.94, 0.88, a]); y += 10.0; }
        y += 4.0;
    }
    if debug {
        let p = g.pl.pos;
        let s = g.world.gen.surf(p.x.floor() as i32, p.z.floor() as i32);
        let td = env::tod(g.time) * 24.0;
        for (i, t) in [
            format!("{fps:.0} i/s · {} ", r.adapter_name),
            format!("x {:.1}  y {:.1}  z {:.1} · graine {}", p.x, p.y, p.z, g.meta.seed),
            format!("{} · jour {} {:02}:{:02}", s.biome.name(), env::day(g.time), td as i32, (td.fract() * 60.0) as i32),
            format!("sections {}/{} · travaux {:?} · rayon {:.1}", r.stats[0], r.stats[1], g.world.inflight, g.world.ready_radius),
        ].iter().enumerate() {
            ui.text(5.0, 6.0 + i as f32 * 11.0, t, CREAM);
        }
    }
}
/// Petit dessin en pixels : une chaîne par ligne.
fn pix(ui: &mut Ui, x: f32, y: f32, rows: &[&str], pal: &[(char, Col)], cut: f32) {
    for (j, r) in rows.iter().enumerate() {
        for (i, c) in r.chars().enumerate() {
            if let Some(p) = pal.iter().find(|p| p.0 == c) {
                let c = if i as f32 >= cut { hex(0x2a3350, 0.9) } else { p.1 };
                ui.rect(x + i as f32, y + j as f32, 1.0, 1.0, c);
            }
        }
    }
}
/// Santé en flammes, faim en épis, souffle, encre.
fn vitals(ui: &mut Ui, g: &Game, cx: f32, y: f32) {
    const FLAME: [&str; 8] = ["...o...", "..oo...", "..omo..", ".omho..", ".omhmo.", "ommhmo.", "omhhmo.", ".ooooo."];
    const GRAIN: [&str; 8] = ["...o...", "..oho..", ".ohmmo.", ".omhmo.", "..ohmo.", ".ohmo..", "..oso..", "...s..."];
    let fp = [('o', hex(0xb8322c, 1.0)), ('m', hex(0xf0641c, 1.0)), ('h', hex(0xffd76a, 1.0))];
    let gp = [('o', hex(0x9a6b22, 1.0)), ('m', hex(0xd9a441, 1.0)), ('h', hex(0xffe08c, 1.0)), ('s', hex(0x7a8f48, 1.0))];
    for i in 0..10 {
        let k = (g.hp - i as f32 * 2.0).clamp(0.0, 2.0) / 2.0;
        let bob = if g.hp <= 6.0 { ((g.clock * 9.0 + i as f32).sin()).round() } else { 0.0 };
        pix(ui, cx - 91.0 + i as f32 * 8.5, y + bob, &FLAME, &fp, if k >= 1.0 { 9.0 } else if k > 0.0 { 3.0 } else { 0.0 });
        let k = (g.food - i as f32 * 2.0).clamp(0.0, 2.0) / 2.0;
        pix(ui, cx + 84.0 - i as f32 * 8.5, y, &GRAIN, &gp, if k >= 1.0 { 9.0 } else if k > 0.0 { 3.0 } else { 0.0 });
    }
    if g.air < 11.9 {
        let k = (g.air / 12.0).clamp(0.0, 1.0);
        ui.rect(cx + 6.0, y - 7.0, 85.0, 4.0, hex(0x10162a, 0.8));
        ui.rect(cx + 7.0 + 83.0 * (1.0 - k), y - 6.0, 83.0 * k, 2.0, hex(0x9bd3e8, 1.0));
    }
    if g.ink_t > 0.05 {
        let k = (g.ink_t / 4.0).min(1.0);
        ui.rect(cx - 91.0, y - 7.0, 85.0, 4.0, hex(0x10162a, 0.8));
        ui.rect(cx - 90.0, y - 6.0, 83.0 * k, 2.0, hex(0xa58bff, 1.0));
        let v = 0.55 * k;
        ui.grad(0.0, 0.0, ui.w, ui.h * 0.45, [0.05, 0.02, 0.12, v], [0.05, 0.02, 0.12, 0.0]);
        ui.grad(0.0, ui.h * 0.55, ui.w, ui.h * 0.45, [0.05, 0.02, 0.12, 0.0], [0.05, 0.02, 0.12, v]);
    }
}
/// Échelle de la marée : altitude de l'encre par rapport au joueur.
fn tide(ui: &mut Ui, g: &Game) {
    let (lvl, d) = g.ink();
    let t = env::tod(g.time);
    let (x, y, h) = (ui.w - 14.0, 24.0, 70.0);
    // cadran du jour
    let a = (t - 0.25) * std::f32::consts::TAU;
    let (cx, cy) = (ui.w - 13.0, 13.0);
    let (dx, dy) = (-(a.cos()) * 8.0, -(a.sin()) * 8.0);
    ui.rect(cx - 10.0, cy, 21.0, 1.0, hex(0x7e88a4, 0.7));
    ui.rect(cx + dx.round() - 1.0, cy + dy.round() - 1.0, 3.0, 3.0, if dy < 0.0 { hex(0xffd76a, 1.0) } else { hex(0x7a5a2c, 0.8) });
    ui.rect(cx - dx.round() - 1.0, cy - dy.round() - 1.0, 3.0, 3.0, if dy > 0.0 { hex(0xe8eefc, 1.0) } else { hex(0x4a5778, 0.6) });
    if d < 0.02 || g.world.sky_light(g.pl.pos.x.floor() as i32, g.pl.pos.y as i32 + 1, g.pl.pos.z.floor() as i32) < 3 {
        return;
    }
    let rel = (lvl as f64 - g.pl.pos.y) as f32;
    if rel < -24.0 {
        return;
    }
    let al = (d * 3.0).min(1.0);
    ui.rect(x, y, 6.0, h, [0.06, 0.08, 0.15, 0.7 * al]);
    let k = (0.5 + rel / 40.0).clamp(0.02, 1.0);
    ui.grad(x + 1.0, y + 1.0 + (h - 2.0) * (1.0 - k), 4.0, (h - 2.0) * k, [0.50, 0.40, 0.95, al], [0.14, 0.09, 0.30, al]);
    ui.rect(x - 3.0, y + h * 0.5, 12.0, 1.0, [1.0, 0.95, 0.8, al]);
}
/// Ruban d'orientation : points cardinaux, phares proches, point de retour.
fn compass(ui: &mut Ui, g: &Game) {
    let cx = (ui.w / 2.0).round();
    let (half, y) = (92.0, 6.0);
    ui.grad(cx - half, y, half, 12.0, [0.04, 0.06, 0.12, 0.0], [0.04, 0.06, 0.12, 0.0]);
    ui.rect(cx - half, y + 11.0, half * 2.0, 1.0, hex(0xd9a441, 0.45));
    ui.rect(cx, y + 9.0, 1.0, 5.0, BRASS);
    let px = |a: f32| { let d = (a - g.pl.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI; (d.abs() < 1.25).then(|| (cx - d / 1.25 * half, 1.0 - (d.abs() / 1.25).powi(3))) };
    for (i, n) in ["N", "O", "S", "E"].iter().enumerate() {
        if let Some((x, a)) = px(i as f32 * std::f32::consts::FRAC_PI_2) { ui.center(x, y, n, [0.95, 0.93, 0.86, 0.9 * a]); }
        for k in 1..6 { if let Some((x, a)) = px((i as f32 + k as f32 / 6.0) * std::f32::consts::FRAC_PI_2) { ui.rect(x.round(), y + 8.0, 1.0, 3.0, [0.95, 0.93, 0.86, 0.35 * a]); } }
    }
    let to = |p: [f64; 3]| ((-(p[0] - g.pl.pos.x)) as f32).atan2(-(p[2] - g.pl.pos.z) as f32);
    let dist = |p: [f64; 3]| (p[0] - g.pl.pos.x).hypot(p[2] - g.pl.pos.z);
    let s = g.meta.spawn;
    if dist(s) > 12.0 {
        if let Some((x, a)) = px(to(s)) {
            let x = x.round();
            ui.rect(x - 2.0, y + 14.0, 5.0, 3.0, [0.62, 0.86, 0.80, a]);
            ui.rect(x - 1.0, y + 13.0, 3.0, 1.0, [0.62, 0.86, 0.80, a]);
        }
    }
    let mut dark = 0;
    for (p, lit) in &g.near_ph {
        let q = [p[0] as f64 + 0.5, 0.0, p[2] as f64 + 0.5];
        // les trois phares éteints les plus proches suffisent à guider
        if !lit { dark += 1; if dark > 3 { continue; } }
        let d = dist(q);
        if d < 7.0 { continue; }
        if let Some((x, a)) = px(to(q)) {
            let x = x.round();
            let c = if *lit { hex(0xffd76a, a) } else { hex(0x9fb0d0, 0.85 * a) };
            ui.rect(x, y + 14.0, 1.0, 2.0, c);
            ui.rect(x - 1.0, y + 16.0, 3.0, 5.0, c);
            ui.rect(x - 2.0, y + 21.0, 5.0, 1.0, c);
            if (x - cx).abs() < 14.0 { ui.center(cx, y + 24.0, &format!("{:.0}", d), [c[0], c[1], c[2], a]); }
        }
    }
}
fn death(ui: &mut Ui, g: &Game) -> bool {
    let (w, h) = (ui.w, ui.h);
    let cx = (w / 2.0).round();
    ui.grad(0.0, 0.0, w, h, hex(0x1c0812, 0.75), hex(0x05070d, 0.9));
    ui.text_k((cx - ui.width("Votre lumière s'éteint") * 1.0).round(), h * 0.3, "Votre lumière s'éteint", CREAM, 2.0, true);
    ui.center(cx, h * 0.3 + 28.0, g.death, DIM);
    ui.center(cx, h * 0.3 + 41.0, "Vos affaires vous attendent là où vous êtes tombé.", DIM);
    ui.button(cx - 60.0, h * 0.6, 120.0, 20.0, "Rallumer", true)
}
pub fn hotbar(ui: &mut Ui, g: &Game, cx: f32, y: f32) {
    let x0 = cx - 9.0 * 20.0 / 2.0;
    ui.rect(x0 - 2.0, y - 2.0, 184.0, 24.0, INK);
    for i in 0..9 {
        let x = x0 + i as f32 * 20.0;
        let on = i == g.sel;
        ui.rect(x + 1.0, y + 1.0, 18.0, 18.0, if on { hex(0x33415f, 0.95) } else { hex(0x1f2840, 0.8) });
        slot(ui, &g.inv[i], x + 2.0, y + 2.0);
        if on {
            ui.frame(x, y, 20.0, 20.0, BRASS);
        }
    }
}
pub fn slot(ui: &mut Ui, s: &items::Stack, x: f32, y: f32) {
    if s.empty() {
        return;
    }
    ui.icon(s.id as u32, x, y, 16.0, [1.0; 4]);
    if s.n > 1 {
        ui.right(x + 17.0, y + 10.0, &s.n.to_string(), CREAM);
    }
    let m = items::durability(s.id);
    if m > 0 && s.d > 0 {
        let k = 1.0 - s.d as f32 / m as f32;
        ui.rect(x + 1.0, y + 15.0, 14.0, 1.0, hex(0x05070d, 1.0));
        ui.rect(x + 1.0, y + 15.0, (14.0 * k).max(1.0), 1.0, [1.0 - k * 0.6, 0.3 + 0.6 * k, 0.3, 1.0]);
    }
}

/// Modèles en main et icônes de tous les objets.
fn build_items(r: &mut Renderer, a: &mut Atlas) {
    let list = items::all();
    // icônes tracées en parallèle
    let jobs: Vec<(u16, Vec<crate::render::EV>, Mat3, f32, Vec3)> = list.iter().map(|&i| {
        if let Some(px) = items::pixel(i) {
            (i, models::extrude(&px, 16, false), Mat3::IDENTITY, 0.96, Vec3::ZERO)
        } else {
            let s = state(i as u8, if i as u8 == BUISSON { 1 } else { 0 });
            let k = def(s).kind;
            if matches!(k, Kind::Cross | Kind::Torch | Kind::Ladder) {
                let t = if i as u8 == BUISSON { tx::BUISSON_B } else { def(s).tex[0] };
                let tint = def(s).tint;
                let px = move |x: i32, y: i32| {
                    let c = crate::textures::texel(t, x, y);
                    let m = if tint { [0.62, 0.78, 0.40] } else { [1.0; 3] };
                    (c[3] > 0.5).then(|| [(c[0] * m[0] * 255.0) as u8, (c[1] * m[1] * 255.0) as u8, (c[2] * m[2] * 255.0) as u8])
                };
                (i, models::extrude(&px, 32, false), Mat3::IDENTITY, 0.96, Vec3::ZERO)
            } else {
                let off = if k == Kind::Lamp { Vec3::new(0.0, 0.18, 0.0) } else { Vec3::ZERO };
                (i, models::block(s), models::iso(), if k == Kind::Lamp { 0.92 } else { 0.60 }, off)
            }
        }
    }).collect();
    let n = 8;
    let icons: Vec<Vec<(u16, Vec<u8>)>> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..n).map(|k| { let jobs = &jobs; sc.spawn(move || jobs.iter().skip(k).step_by(n).map(|j| (j.0, models::icon(&j.1, ICON as usize, j.2, j.3, j.4))).collect()) }).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let rigs = crate::sculpt::all();
    r.rigs = rigs.into_iter().map(|k| k.into_iter().map(|p| r.add_model(p)).collect()).collect();
    let mut all: Vec<_> = icons.into_iter().flatten().collect();
    all.sort_by_key(|i| i.0);
    for (i, px) in all {
        a.add_icon(i as u32, &px);
    }
    for (i, v, ..) in jobs {
        let m = r.add_model(v);
        r.item_models.insert(i as u32, m);
        if i < 256 && def(i).sculpt {
            for sh in 1..8u32 {
                let m = r.add_model(models::block(state(i as u8, sh as u8)));
                r.item_models.insert(i as u32 | sh << 16, m);
            }
        }
    }
}
