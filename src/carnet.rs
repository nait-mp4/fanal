//! Carnet du veilleur : étapes, lieux découverts et carte dessinée au fil des pas.
use crate::blocks::*;
use crate::env;
use crate::game::Game;
use crate::gen::{Gen, SEA};
use crate::input::Input;
use crate::inv::BagUi;
use crate::items;
use crate::ruins::{self, Lieu};
use crate::survie::Sfx;
use crate::ui::*;

pub const CASE: i32 = 64;
/// (titre, explication)
pub const PAS: [(&str, &str); 22] = [
    ("Abattre un arbre", "Mains nues, clic gauche maintenu sur un tronc."),
    ("Tailler une pioche", "Sac (E) : tronc, planches, bâtons, puis l'outil."),
    ("Porter une lumière", "Houille et bâton font une torche. Le fanal attend au pied du premier phare."),
    ("Allumer un fourneau", "Huit moellons à l'établi. Il cuit le pain et fond le métal."),
    ("Voir le jour se lever", "L'encre monte la nuit : des murs, de la hauteur ou de la lumière."),
    ("Apprivoiser une bête", "La moutelle aime les baies. Elle vous suivra."),
    ("Trouver un phare éteint", "Les tours sont marquées sur la boussole."),
    ("Rallumer un phare", "Fanal en main pour gravir l'escalier, quatre éclats de luminite au sommet."),
    ("Forger le fer", "Le minerai dort sous la surface. Il faut une pioche de cuivre."),
    ("Ouvrir un caveau", "La dalle violette n'est solide que dans le noir. Approchez une lumière."),
    ("Visiter un hameau", "Les maisons des Veilleurs, vides depuis la première marée."),
    ("Prendre son envol", "Une épave dort non loin. Son cœur réclame deux éclats."),
    ("Marcher sur une île du ciel", "Tout là-haut, un autel garde un trésor."),
    ("Éveiller trois phares", "Chaque phare affaiblit la marée. Quelque chose le sent."),
    ("Rendre l'aube", "Trois phares éveillés, attendez la nuit à ciel ouvert. Un lance-lueur sera utile."),
    ("Tendre un rayon", "Une lentille projette la lumière posée derrière elle. Pierre de veille devant."),
    ("Ramener la vie", "Rallumez les lampadaires d'un hameau. Quelqu'un reviendra, avec de quoi troquer."),
    ("Prendre la mer", "Établi : une barque. Posez-la sur l'eau, clic droit pour embarquer."),
    ("Voyager dans la lumière", "Un vitrail azur devant une lentille : le rayon porte. Les miroirs le font tourner."),
    ("Bâtir en miroir", "Posez une équerre : ce que vous bâtissez autour se reflète de l'autre côté."),
    ("Faire chanter la lumière", "Des carillons sur le trajet d'un rayon : chaque case est un temps, chaque couleur un timbre."),
    ("Adopter une lanterne vivante", "Le gobe-lueur des grottes avale les torches. Offrez-lui en trois : il vous suivra."),
];
/// Ordre de lecture : l'aube ferme la marche.
const ORDRE: [usize; 22] = [0, 1, 2, 3, 4, 19, 5, 17, 6, 7, 8, 9, 21, 10, 16, 11, 12, 13, 15, 18, 20, 14];
pub const CAVEAU: u32 = 1;
pub const VOL: u32 = 2;
pub const ILE: u32 = 4;
pub const BOIS: u32 = 8;
pub const AUBE: u32 = 16;
pub const MER: u32 = 32;
pub const PORTE_AZUR: u32 = 64;
pub const REFLET: u32 = 128;
pub const CHANT: u32 = 256;

impl Game {
    pub fn flag(&mut self, f: u32) {
        self.meta.flags |= f;
    }
    fn done(&self, i: usize) -> bool {
        let m = &self.meta;
        let has = |f: &dyn Fn(u16) -> bool| items::count(&self.inv, f) > 0;
        match i {
            0 => has(&|i| (TRONC_AUBIER as u16..=TRONC_SAULE as u16).contains(&i)),
            1 => has(&|i| items::tool(i).map_or(false, |t| t.0 == Tool::Pick)),
            2 => has(&|i| i == TORCHE as u16 || i == LANTERNE as u16) || !self.equipped[1].empty(),
            3 => self.furnaces.values().any(|f| f.burn > 0.0),
            4 => env::day(self.time) > 1 && env::tod(self.time) > 0.25,
            5 => self.mobs.iter().any(|b| b.tame && b.k != crate::gobe::GOBE),
            6 => !m.seen.is_empty() || !m.phares.is_empty(),
            7 => !m.phares.is_empty(),
            8 => has(&|i| i == items::L_FER),
            9 => m.flags & CAVEAU != 0,
            10 => m.lieux.iter().any(|l| l.1 == Lieu::Hameau as u8),
            11 => m.flags & VOL != 0,
            12 => m.flags & ILE != 0,
            13 => m.phares.len() >= 3,
            17 => m.flags & MER != 0,
            18 => m.flags & PORTE_AZUR != 0,
            21 => self.mobs.iter().any(|b| b.tame && b.k == crate::gobe::GOBE),
            20 => m.flags & CHANT != 0,
            19 => m.flags & REFLET != 0,
            16 => !m.habites.is_empty(),
            15 => self.optique.rais.values().any(|r| r.len() >= 6),
            _ => m.flags & AUBE != 0,
        }
    }
    /// Première étape encore à franchir.
    pub fn goal(&self) -> Option<usize> {
        ORDRE.into_iter().find(|i| self.meta.goals >> i & 1 == 0)
    }
    /// Suivi régulier : étapes, terrain vu, lieux approchés.
    pub fn carnet_step(&mut self) {
        let (x, z) = (self.pl.pos.x.floor() as i32, self.pl.pos.z.floor() as i32);
        self.reveal(x, z, 2);
        for (p, k) in ruins::lieux(&self.world.gen, x, z) {
            let d = (p[0] as f64 - self.pl.pos.x).hypot(p[2] as f64 - self.pl.pos.z);
            let r = if k == Lieu::Hameau { 30.0 } else { 16.0 };
            if d < r && (p[1] as f64 - self.pl.pos.y).abs() < 24.0 && !self.meta.lieux.iter().any(|l| l.0 == p) {
                self.meta.lieux.push((p, k as u8));
                self.say(match k {
                    Lieu::Hameau => format!("Hameau de {}. Personne ne répond.", ruins::nom(p)),
                    Lieu::Epave => "Une nef échouée. Son cœur est froid, mais entier.".into(),
                    Lieu::Caveau => "Un cercle de pierres, et une dalle qui boit la lumière.".into(),
                    Lieu::Temple => "Un temple noyé. Ses évents soufflent encore.".into(),
                    Lieu::Autel => "Un autel des Veilleurs, au-dessus du monde.".into(),
                });
                self.sound(Sfx::Phase, None, 0.6);
                if k == Lieu::Autel { self.flag(ILE); }
            }
        }
        if self.meta.creative { return; }
        for i in 0..PAS.len() {
            if self.meta.goals >> i & 1 == 0 && self.done(i) {
                self.meta.goals |= 1 << i;
                self.fait = Some((i, 5.0));
                self.sound(Sfx::Sleep, None, 0.55);
                break;
            }
        }
    }
    pub fn reveal(&mut self, x: i32, z: i32, r: i32) {
        let (cx, cz) = (x.div_euclid(CASE), z.div_euclid(CASE));
        for dz in -r..=r {
            for dx in -r..=r {
                if dx * dx + dz * dz <= r * r + 1 { self.meta.vu.insert(((cx + dx) as i16, (cz + dz) as i16)); }
            }
        }
    }
}

fn teinte(g: &Gen, x: i32, z: i32, st: i32) -> [f32; 3] {
    let (h, c) = g.far(x, z);
    let s = g.surf(x, z).h;
    if s < SEA as f32 {
        let d = ((SEA as f32 - s) / 26.0).clamp(0.0, 1.0);
        let band = if ((SEA as f32 - s) / 6.0).fract() < 0.18 { 0.03 } else { 0.0 };
        return [0.36 - 0.22 * d + band, 0.58 - 0.26 * d + band, 0.66 - 0.18 * d + band];
    }
    let (h2, _) = g.far(x + st, z + st);
    let k = 1.0 + ((h - h2) * 0.05).clamp(-0.22, 0.22);
    // encres sur papier : couleurs rabattues vers le crème
    let p = [0.93, 0.88, 0.76];
    std::array::from_fn(|i| ((c[i] * 0.72 + p[i] * 0.28) * k).clamp(0.0, 1.0))
}

impl BagUi {
    pub fn carnet(&mut self, ui: &mut Ui, g: &mut Game, inp: &Input) {
        let (pw, ph) = (372.0f32.min(ui.w - 12.0), 214.0);
        let (x0, y0) = (((ui.w - pw) / 2.0).floor(), ((ui.h - ph) / 2.0).floor());
        ui.panel(x0, y0, pw, ph);
        ui.text(x0 + 12.0, y0 + 10.0, "CARNET DU VEILLEUR", BRASS);
        for (i, t) in ["Étapes", "Carte"].iter().enumerate() {
            if ui.button(x0 + pw - 122.0 + i as f32 * 56.0, y0 + 6.0, 52.0, 14.0, t, self.page != i as u8) { self.page = i as u8; }
        }
        if self.page == 0 { self.etapes(ui, g, x0, y0, pw) } else { self.carte(ui, g, inp, x0, y0, pw, ph) }
    }
    fn etapes(&mut self, ui: &mut Ui, g: &Game, x0: f32, y0: f32, pw: f32) {
        let next = g.goal();
        let mut over = next;
        for (n, i) in ORDRE.into_iter().enumerate() {
            let t = PAS[i].0;
            let cw = ((pw - 20.0) / 2.0).floor();
            let (x0, y) = (x0 + (n / 11) as f32 * cw, y0 + 30.0 + (n % 11) as f32 * 13.0);
            let ok = g.meta.goals >> i & 1 == 1;
            if ui.over(x0 + 10.0, y - 2.0, cw - 2.0, 13.0) { over = Some(i); }
            let c = if ok { [0.62, 0.72, 0.60, 1.0] } else if Some(i) == next { CREAM } else { [0.50, 0.55, 0.68, 1.0] };
            if Some(i) == over { ui.rect(x0 + 10.0, y - 2.0, cw - 2.0, 13.0, hex(0x3b4a6e, 0.55)); }
            ui.frame(x0 + 14.0, y + 1.0, 6.0, 6.0, if ok { BRASS } else { LINE });
            if ok { ui.rect(x0 + 15.0, y + 2.0, 4.0, 4.0, BRASS); }
            ui.text(x0 + 26.0, y, t, c);
        }
        let n = g.meta.goals.count_ones();
        ui.right(x0 + pw - 14.0, y0 + 200.0, &format!("{n}/{}", PAS.len()), BRASS);
        ui.rect(x0 + 10.0, y0 + 174.0, pw - 20.0, 1.0, LINE);
        // une explication longue prend deux lignes
        let dit = ui.wrap(over.map_or("L'aube est revenue. Le monde est à vous.", |i| PAS[i].1), pw - 28.0);
        for (k, l) in dit.iter().take(2).enumerate() { ui.text(x0 + 14.0, y0 + if dit.len() > 1 { 178.0 } else { 183.0 } + k as f32 * 10.0, l, CREAM); }
        let l = &g.meta.lieux;
        let c = |k: Lieu| l.iter().filter(|l| l.1 == k as u8).count();
        ui.text(x0 + 14.0, y0 + 200.0, &format!("Phares {} · hameaux {} · caveaux {} · épaves {} · autels {}", g.meta.phares.len(), c(Lieu::Hameau), c(Lieu::Caveau), c(Lieu::Epave), c(Lieu::Autel)), DIM);
    }
    #[allow(clippy::too_many_arguments)]
    fn carte(&mut self, ui: &mut Ui, g: &mut Game, inp: &Input, x0: f32, y0: f32, pw: f32, ph: f32) {
        let px = 3.0;
        let (mx, my, mw, mh) = (x0 + 12.0, y0 + 26.0, ((pw - 24.0) / px).floor() * px, ((ph - 52.0) / px).floor() * px);
        self.zoom = (self.zoom - inp.wheel as i32).clamp(0, 3);
        let st = 4 << self.zoom;
        let (nx, nz) = ((mw / px) as i32, (mh / px) as i32);
        let (cx, cz) = ((g.pl.pos.x / st as f64).floor() as i32, (g.pl.pos.z / st as f64).floor() as i32);
        ui.rect(mx - 1.0, my - 1.0, mw + 2.0, mh + 2.0, hex(0xb98a4a, 1.0));
        ui.rect(mx, my, mw, mh, hex(0x2a2f45, 1.0));
        if self.tiles.len() > 60000 { self.tiles.clear(); }
        let mut left = 900;
        for j in 0..nz {
            // les cases voisines de même teinte forment un seul rectangle
            let mut run: Option<(i32, [u8; 3])> = None;
            for i in 0..=nx {
                let mut c = None;
                if i < nx {
                    let (qx, qz) = (cx - nx / 2 + i, cz - nz / 2 + j);
                    let (wx, wz) = (qx * st, qz * st);
                    if g.meta.vu.contains(&(wx.div_euclid(CASE) as i16, wz.div_euclid(CASE) as i16)) {
                        let k = (qx, qz, st);
                        if !self.tiles.contains_key(&k) && left > 0 {
                            left -= 1;
                            self.tiles.insert(k, teinte(&g.world.gen, wx, wz, st).map(|v| (v * 42.0) as u8 * 6));
                        }
                        c = self.tiles.get(&k).copied();
                    }
                }
                if run.map(|r| r.1) != c {
                    if let Some((a, k)) = run {
                        ui.rect(mx + a as f32 * px, my + j as f32 * px, (i - a) as f32 * px, px, [k[0] as f32 / 255.0, k[1] as f32 / 255.0, k[2] as f32 / 255.0, 1.0]);
                    }
                    run = c.map(|k| (i, k));
                }
            }
        }
        let at = |p: [f64; 2]| {
            let (x, y) = (mx + ((p[0] / st as f64) - (cx - nx / 2) as f64) as f32 * px, my + ((p[1] / st as f64) - (cz - nz / 2) as f64) as f32 * px);
            (x > mx + 3.0 && y > my + 3.0 && x < mx + mw - 3.0 && y < my + mh - 3.0).then_some((x.round(), y.round()))
        };
        let mut tip: Option<String> = None;
        let mut mark = |ui: &mut Ui, p: [f64; 2], c: Col, s: f32, name: String| {
            if let Some((x, y)) = at(p) {
                ui.rect(x - s - 1.0, y - s - 1.0, s * 2.0 + 2.0, s * 2.0 + 2.0, hex(0x141a2b, 1.0));
                ui.rect(x - s, y - s, s * 2.0, s * 2.0, c);
                if ui.over(x - 5.0, y - 5.0, 10.0, 10.0) { tip = Some(name); }
            }
        };
        for (p, k) in &g.meta.lieux {
            let (c, n) = match k { 0 => (hex(0x9b7bff, 1.0), "Caveau".to_string()), 1 => (hex(0xbfe8ff, 1.0), "Autel".to_string()), 4 => (hex(0x4fd0e0, 1.0), "Temple noyé".to_string()), 2 => (hex(0xd98a4e, 1.0), format!("Hameau de {}", ruins::nom(*p))), _ => (hex(0x63d2c0, 1.0), "Épave".to_string()) };
            mark(ui, [p[0] as f64, p[2] as f64], c, 1.5, n);
        }
        for (p, lit) in &g.near_ph {
            if *lit || g.meta.seen.contains(p) || g.meta.vu.contains(&(p[0].div_euclid(CASE) as i16, p[2].div_euclid(CASE) as i16)) {
                mark(ui, [p[0] as f64, p[2] as f64], if *lit { hex(0xffd76a, 1.0) } else { hex(0x8a93a8, 1.0) }, 2.5, format!("Phare de {}{}", ruins::nom(*p), if *lit { "" } else { ", éteint" }));
            }
        }
        for n in &g.nefs { mark(ui, [n.pos.x, n.pos.z], hex(0x63e0ff, 1.0), 2.0, "Votre nef".into()); }
        for b in &g.barques { mark(ui, [b.p.x, b.p.z], hex(0xc99a48, 1.0), 1.5, "Votre barque".into()); }
        mark(ui, [g.meta.spawn[0], g.meta.spawn[2]], hex(0xf6efe2, 1.0), 1.5, "Point de retour".into());
        // le joueur : une flèche qui pointe où il regarde
        if let Some((x, y)) = at([g.pl.pos.x, g.pl.pos.z]) {
            let (s, c) = g.pl.yaw.sin_cos();
            ui.rect((x - 4.0).round(), (y - 4.0).round(), 8.0, 8.0, hex(0x141a2b, 0.75));
            for k in -2..=7 {
                let w = if k < 0 { 3.0 } else { 4.0 - k as f32 * 0.5 };
                ui.rect((x - s * k as f32 - w / 2.0).round(), (y - c * k as f32 - w / 2.0).round(), w.max(1.0), w.max(1.0), RED);
            }
        }
        if let Some(t) = tip { let m = ui.mouse; crate::inv::bubble(ui, m.0 + 8.0, m.1 + 6.0, &[(t, CREAM)]); }
        ui.text(x0 + 12.0, y0 + ph - 18.0, &format!("Molette : échelle · {} blocs de large", nx * st), DIM);
        ui.right(x0 + pw - 12.0, y0 + ph - 18.0, &format!("x {:.0} · z {:.0}", g.pl.pos.x, g.pl.pos.z), DIM);
    }
}
