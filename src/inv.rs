//! Écrans d'inventaire : sac, artisanat, coffre, fourneau, catalogue créatif.
use crate::app::slot;
use crate::blocks::*;
use crate::game::Game;
use crate::input::Input;
use crate::items::{self, Ing, Stack};
use crate::survie::*;
use crate::ui::*;
use winit::keyboard::KeyCode as K;

#[derive(Default)]
pub struct BagUi {
    pub hand: Stack,
    cat: usize,
    rayon: usize,
    scroll: i32,
    pub page: u8,
    pub zoom: i32,
    pub tiles: rustc_hash::FxHashMap<(i32, i32, i32), [u8; 3]>,
}
/// Où cliquer pour ranger vite.
#[derive(Clone, Copy, PartialEq)]
enum Zone {
    Inv(usize),
    Coat,
    Lamp,
    Chest(usize),
    Fur(usize),
}

impl BagUi {
    pub fn close(&mut self, g: &mut Game) {
        let left = items::give(&mut g.inv, std::mem::take(&mut self.hand));
        g.throw(left);
        g.open = None;
    }
    fn cell<'g>(g: &'g mut Game, z: Zone, open: Open) -> Option<&'g mut Stack> {
        match z {
            Zone::Inv(i) => g.inv.get_mut(i),
            Zone::Coat => Some(&mut g.equipped[0]),
            Zone::Lamp => Some(&mut g.equipped[1]),
            Zone::Chest(i) => match open { Open::Chest(p) => g.chests.get_mut(&key(p))?.get_mut(i), _ => None },
            Zone::Fur(i) => match open { Open::Furnace(p) => g.furnaces.get_mut(&key(p))?.s.get_mut(i), _ => None },
        }
    }
    fn accepts(z: Zone, s: &Stack) -> bool {
        match z {
            Zone::Coat => (items::MANTEAU_F..=items::MANTEAU_R).contains(&s.id),
            Zone::Lamp => s.id == items::FANAL || s.id == items::GRAND_FANAL,
            Zone::Fur(1) => items::fuel(s.id) > 0.0,
            Zone::Fur(2) => false,
            _ => true,
        }
    }
    /// Envoie une pile de l'autre côté (Maj + clic).
    fn quick(g: &mut Game, z: Zone, open: Open) {
        let Some(c) = Self::cell(g, z, open) else { return };
        let s = std::mem::take(c);
        if s.empty() {
            return;
        }
        let mut left = s;
        match (z, open) {
            (Zone::Inv(_), _) if Self::accepts(Zone::Coat, &s) && g.equipped[0].empty() => {
                g.equipped[0] = s;
                left = Stack::default();
            }
            (Zone::Inv(_), _) if Self::accepts(Zone::Lamp, &s) && g.equipped[1].empty() => {
                g.equipped[1] = s;
                left = Stack::default();
            }
            (Zone::Inv(_), Open::Chest(p)) => {
                if let Some(ch) = g.chests.get_mut(&key(p)) {
                    left = items::give(ch, s);
                }
            }
            (Zone::Inv(_), Open::Furnace(p)) if items::smelt(s.id).is_some() || items::fuel(s.id) > 0.0 => {
                if let Some(f) = g.furnaces.get_mut(&key(p)) {
                    let i = if items::smelt(s.id).is_some() && !(items::fuel(s.id) > 0.0 && !f.s[0].empty() && f.s[0].id != s.id) { 0 } else { 1 };
                    left = items::give(&mut f.s[i..i + 1], s);
                }
            }
            (Zone::Inv(i), _) => {
                // barre rapide <-> sac
                left = if i < 9 { items::give(&mut g.inv[9..], s) } else { items::give(&mut g.inv[..9], s) };
            }
            _ => left = items::give(&mut g.inv, s),
        }
        if !left.empty() {
            if let Some(c) = Self::cell(g, z, open) {
                *c = left;
            }
        }
    }
    fn draw_cell(&mut self, ui: &mut Ui, g: &mut Game, inp: &Input, open: Open, z: Zone, x: f32, y: f32, tip: &mut Option<Stack>) {
        let hov = ui.over(x, y, 20.0, 20.0);
        ui.rect(x + 1.0, y + 1.0, 18.0, 18.0, if hov { hex(0x3b4a6e, 0.98) } else { hex(0x27314c, 0.95) });
        ui.rect(x + 1.0, y + 1.0, 18.0, 1.0, hex(0x10162a, 0.8));
        let Some(c) = Self::cell(g, z, open).map(|c| *c) else { return };
        if c.empty() && matches!(z, Zone::Coat | Zone::Lamp) {
            ui.icon(if z == Zone::Coat { items::MANTEAU_F } else { items::FANAL } as u32, x + 2.0, y + 2.0, 16.0, [0.5, 0.55, 0.7, 0.22]);
        }
        slot(ui, &c, x + 2.0, y + 2.0);
        if !hov {
            return;
        }
        ui.frame(x, y, 20.0, 20.0, BRASS);
        if self.hand.empty() && !c.empty() {
            *tip = Some(c);
        }
        // raccourcis 1-9 : échange avec la barre
        for (i, k) in [K::Digit1, K::Digit2, K::Digit3, K::Digit4, K::Digit5, K::Digit6, K::Digit7, K::Digit8, K::Digit9].into_iter().enumerate() {
            if inp.hit(k) && !matches!(z, Zone::Fur(_)) && (Self::accepts(z, &g.inv[i]) || g.inv[i].empty()) {
                let a = g.inv[i];
                if let Some(q) = Self::cell(g, z, open) {
                    let b = std::mem::replace(q, a);
                    g.inv[i] = b;
                }
            }
        }
        let shift = inp.down(K::ShiftLeft);
        if ui.click {
            g.sound(Sfx::Craft, None, 0.15);
            if shift && self.hand.empty() {
                Self::quick(g, z, open);
                return;
            }
            let hand = self.hand;
            let ok = Self::accepts(z, &hand);
            let Some(q) = Self::cell(g, z, open) else { return };
            if hand.empty() {
                self.hand = std::mem::take(q);
            } else if !q.empty() && q.fits(&hand) {
                if ok {
                    let k = (items::max_stack(q.id) - q.n.min(items::max_stack(q.id))).min(hand.n);
                    q.n += k;
                    self.hand.take(k);
                } else {
                    // sortie de fourneau : on ramasse
                    let k = (items::max_stack(q.id) - hand.n).min(q.n);
                    self.hand.n += k;
                    q.take(k);
                }
            } else if ok {
                self.hand = std::mem::replace(q, hand);
            }
        } else if ui.rclick {
            let hand = self.hand;
            let ok = Self::accepts(z, &hand);
            let Some(q) = Self::cell(g, z, open) else { return };
            if hand.empty() {
                self.hand = q.take(q.n.div_ceil(2));
            } else if ok && q.empty() {
                *q = self.hand.take(1);
            } else if ok && q.fits(&hand) && q.n < items::max_stack(q.id) {
                q.n += self.hand.take(1).n;
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, g: &mut Game, inp: &Input, open: Open) {
        let (w, h) = (ui.w, ui.h);
        ui.rect(0.0, 0.0, w, h, hex(0x0a0f1e, 0.45));
        if open == Open::Book {
            return self.carnet(ui, g, inp);
        }
        if let Open::Troc(c, m) = open {
            return self.troc(ui, g, c, m);
        }
        if let Open::Phare(p) = open {
            return self.voyage(ui, g, inp, p);
        }
        let mut tip = None;
        let (lw, rw, ph) = (182.0, 200.0, 172.0);
        let x0 = ((w - lw - rw - 6.0) / 2.0).floor();
        let y0 = ((h - ph) / 2.0 - 6.0).floor();
        let xr = x0 + lw + 6.0;
        // --- à droite : le sac
        ui.panel(xr, y0, rw, ph);
        ui.text(xr + 10.0, y0 + 9.0, "SAC", BRASS);
        if ui.button(xr + rw - 52.0, y0 + 6.0, 42.0, 13.0, "Ranger", true) || inp.hit(K::KeyR) {
            items::sort(&mut g.inv[9..]);
            g.sound(Sfx::Craft, None, 0.3);
        }
        self.draw_cell(ui, g, inp, open, Zone::Coat, xr + 10.0, y0 + 24.0, &mut tip);
        self.draw_cell(ui, g, inp, open, Zone::Lamp, xr + 32.0, y0 + 24.0, &mut tip);
        let arm = (items::armor(g.equipped[0].id) * 100.0) as i32;
        ui.text(xr + 58.0, y0 + 26.0, &format!("Protection {arm} %"), DIM);
        let gl = match g.equipped[1].id { items::FANAL => &format!("Fanal : 10 blocs ({})", crate::touches::nom(K::KeyL)), items::GRAND_FANAL => &format!("Fanal : 16 blocs ({})", crate::touches::nom(K::KeyL)), _ => "Aucun fanal porté" };
        ui.text(xr + 58.0, y0 + 37.0, gl, DIM);
        for i in 0..27 {
            self.draw_cell(ui, g, inp, open, Zone::Inv(i + 9), xr + 10.0 + (i % 9) as f32 * 20.0, y0 + 52.0 + (i / 9) as f32 * 20.0, &mut tip);
        }
        for i in 0..9 {
            self.draw_cell(ui, g, inp, open, Zone::Inv(i), xr + 10.0 + i as f32 * 20.0, y0 + 118.0, &mut tip);
        }
        ui.text(xr + 10.0, y0 + 146.0, "Maj+clic : transférer · droit : moitié", hex(0x7e88a4, 1.0));
        ui.text(xr + 10.0, y0 + 157.0, &format!("1-9 : échanger · {} : ranger · {} : jeter", crate::touches::nom(K::KeyR), crate::touches::nom(K::KeyG)), hex(0x7e88a4, 1.0));

        // --- à gauche : selon le contexte
        ui.panel(x0, y0, lw, ph);
        match open {
            Open::Chest(_) => {
                ui.text(x0 + 10.0, y0 + 9.0, "COFFRE", BRASS);
                for i in 0..27 {
                    self.draw_cell(ui, g, inp, open, Zone::Chest(i), x0 + 11.0 + (i % 8) as f32 * 20.0, y0 + 26.0 + (i / 8) as f32 * 20.0, &mut tip);
                }
            }
            Open::Furnace(p) => {
                ui.text(x0 + 10.0, y0 + 9.0, "FOURNEAU", BRASS);
                let f = g.furnaces.get(&key(p)).cloned().unwrap_or_default();
                self.draw_cell(ui, g, inp, open, Zone::Fur(0), x0 + 42.0, y0 + 34.0, &mut tip);
                self.draw_cell(ui, g, inp, open, Zone::Fur(1), x0 + 42.0, y0 + 84.0, &mut tip);
                self.draw_cell(ui, g, inp, open, Zone::Fur(2), x0 + 118.0, y0 + 58.0, &mut tip);
                let k = if f.burn_max > 0.0 { (f.burn / f.burn_max).clamp(0.0, 1.0) } else { 0.0 };
                ui.rect(x0 + 45.0, y0 + 59.0, 14.0, 20.0, hex(0x10162a, 0.9));
                ui.grad(x0 + 46.0, y0 + 60.0 + 18.0 * (1.0 - k), 12.0, 18.0 * k, hex(0xffd76a, 1.0), hex(0xf0641c, 1.0));
                ui.rect(x0 + 72.0, y0 + 66.0, 38.0, 5.0, hex(0x10162a, 0.9));
                ui.rect(x0 + 73.0, y0 + 67.0, 36.0 * (f.cook / COOK).min(1.0), 3.0, BRASS);
                ui.text(x0 + 10.0, y0 + 118.0, "Minerais, sable, argile, viande,", DIM);
                ui.text(x0 + 10.0, y0 + 129.0, "poisson, moellon et troncs.", DIM);
                ui.text(x0 + 10.0, y0 + 144.0, "Brûle : houille, bois, bâtons.", DIM);
            }
            _ if g.meta.creative => self.catalogue(ui, g, inp, x0, y0, lw, &mut tip),
            _ => self.craft(ui, g, inp, open, x0, y0, lw, ph),
        }
        // pile tenue ou bulle d'aide
        let (mx, my) = ui.mouse;
        if !self.hand.empty() {
            slot(ui, &self.hand.clone(), mx - 8.0, my - 8.0);
            let out = !(ui.over(x0, y0, lw, ph) || ui.over(xr, y0, rw, ph));
            if out && ui.click {
                let s = std::mem::take(&mut self.hand);
                g.throw(s);
            }
        } else if let Some(s) = tip {
            let mut l = vec![(items::name(s.id), CREAM)];
            if let Some((f, hp)) = items::food(s.id) {
                l.push((format!("Nourrit {f}{}", if hp > 0.0 { format!(" · soigne {hp}") } else { String::new() }), TEAL));
            }
            if items::tool(s.id).is_some() {
                l.push((format!("Dégâts {} · solidité {}/{}", items::attack(s.id), items::durability(s.id) - s.d, items::durability(s.id)), DIM));
            }
            if let Some(t) = hint(s.id) {
                l.push((t.into(), hex(0xc3b6ff, 1.0)));
            }
            bubble(ui, mx + 8.0, my + 4.0, &l);
        }
    }

    /// Liste des phares éveillés.
    fn voyage(&mut self, ui: &mut Ui, g: &mut Game, inp: &Input, p: glam::IVec3) {
        let (pw, ph) = (250.0, 190.0);
        let (x0, y0) = (((ui.w - pw) / 2.0).floor(), ((ui.h - ph) / 2.0).floor());
        ui.panel(x0, y0, pw, ph);
        let here = [p.x, p.y - crate::ruins::HAUT - 1, p.z];
        ui.text(x0 + 12.0, y0 + 10.0, &format!("PHARE DE {}", crate::ruins::nom(here).to_uppercase()), BRASS);
        ui.text(x0 + 12.0, y0 + 24.0, "La lumière porte loin. Voyager vers :", DIM);
        let mut l: Vec<[i32; 3]> = g.meta.phares.iter().copied().filter(|q| *q != here).collect();
        l.sort_by_key(|q| (q[0] - p.x).pow(2) as i64 + (q[2] - p.z).pow(2) as i64);
        if l.is_empty() {
            ui.text(x0 + 12.0, y0 + 48.0, "Aucun autre phare n'est encore éveillé.", CREAM);
            ui.text(x0 + 12.0, y0 + 62.0, "Suivez les tours sur la boussole.", DIM);
        }
        self.scroll = (self.scroll - inp.wheel as i32).clamp(0, (l.len() as i32 - 7).max(0));
        for (i, q) in l.iter().skip(self.scroll as usize).take(7).enumerate() {
            let d = ((q[0] - p.x) as f32).hypot((q[2] - p.z) as f32);
            let a = ((q[0] - p.x) as f32).atan2(-(q[2] - p.z) as f32);
            let dir = ["nord", "nord-est", "est", "sud-est", "sud", "sud-ouest", "ouest", "nord-ouest"][((a / std::f32::consts::TAU * 8.0).round() as i32).rem_euclid(8) as usize];
            if ui.button(x0 + 12.0, y0 + 42.0 + i as f32 * 19.0, pw - 24.0, 16.0, &format!("{} · {:.0} blocs, {dir}", crate::ruins::nom(*q), d), true) {
                g.travel(*q);
                return;
            }
        }
    }
    fn catalogue(&mut self, ui: &mut Ui, g: &mut Game, inp: &Input, x0: f32, y0: f32, lw: f32, tip: &mut Option<Stack>) {
        ui.text(x0 + 10.0, y0 + 9.0, "CATALOGUE", BRASS);
        let mut bulle = None;
        for (i, (k, nom)) in [(COFFRE as u16, "Tout"), (BRIQUE as u16, "Construction"), (LANTERNE as u16, "Lumière"), (FLEUR_A as u16, "Nature"), (items::tool_id(1, 0), "Objets")].into_iter().enumerate() {
            let x = x0 + lw - 109.0 + i as f32 * 20.0;
            let on = self.rayon == i;
            if ui.button(x, y0 + 4.0, 18.0, 17.0, "", true) { self.rayon = i; self.scroll = 0; }
            if on { ui.frame(x, y0 + 4.0, 18.0, 17.0, BRASS); }
            ui.icon(k as u32, x + 2.0, y0 + 5.0, 14.0, [1.0, 1.0, 1.0, if on { 1.0 } else { 0.55 }]);
            if ui.over(x, y0 + 4.0, 18.0, 17.0) { bulle = Some((x, nom)); }
        }
        let list: Vec<u16> = items::all().into_iter().filter(|i| self.rayon == 0 || items::rayon(*i) + 1 == self.rayon).collect();
        let rows = (list.len() as i32 + 7) / 8;
        if ui.over(x0, y0, lw, 172.0) {
            self.scroll -= inp.wheel as i32;
        }
        self.scroll = self.scroll.clamp(0, (rows - 7).max(0));
        for (n, id) in list.iter().enumerate().skip(self.scroll as usize * 8).take(56) {
            let k = n as i32 - self.scroll * 8;
            let (x, y) = (x0 + 9.0 + (k % 8) as f32 * 20.0, y0 + 24.0 + (k / 8) as f32 * 20.0);
            let hov = ui.over(x, y, 20.0, 20.0);
            ui.rect(x + 1.0, y + 1.0, 18.0, 18.0, if hov { hex(0x3b4a6e, 0.98) } else { hex(0x27314c, 0.95) });
            ui.icon(*id as u32, x + 2.0, y + 2.0, 16.0, [1.0; 4]);
            if hov {
                ui.frame(x, y, 20.0, 20.0, BRASS);
                let s = Stack::new(*id, items::max_stack(*id));
                *tip = Some(s);
                if ui.click {
                    if inp.down(K::ShiftLeft) {
                        items::give(&mut g.inv, s);
                    } else {
                        self.hand = if self.hand.empty() { s } else { Stack::default() };
                    }
                }
            }
        }
        let k = self.scroll as f32 / (rows - 7).max(1) as f32;
        ui.rect(x0 + lw - 11.0, y0 + 25.0, 3.0, 138.0, hex(0x10162a, 0.9));
        if rows > 7 { ui.rect(x0 + lw - 11.0, y0 + 25.0 + 114.0 * k, 3.0, 24.0, BRASS); }
        if let Some((x, t)) = bulle {
            let l = ui.width(t) + 8.0;
            ui.rect(x, y0 - 12.0, l, 13.0, hex(0x10162a, 0.95));
            ui.text(x + 4.0, y0 - 9.0, t, CREAM);
        }
    }

    fn craft(&mut self, ui: &mut Ui, g: &mut Game, inp: &Input, open: Open, x0: f32, y0: f32, lw: f32, ph: f32) {
        let bench = open == Open::Bench;
        ui.text(x0 + 10.0, y0 + 9.0, if bench { "ÉTABLI" } else { "ARTISANAT" }, BRASS);
        for (i, k) in [items::tool_id(1, 0), BRIQUE_ROCHE as u16, items::FANAL, items::PAIN].into_iter().enumerate() {
            let x = x0 + 92.0 + i as f32 * 21.0;
            let on = self.cat == i;
            if ui.button(x, y0 + 4.0, 19.0, 18.0, "", true) {
                self.cat = i;
            }
            if on {
                ui.frame(x, y0 + 4.0, 19.0, 18.0, BRASS);
            }
            ui.icon(k as u32, x + 2.0, y0 + 5.0, 15.0, [1.0, 1.0, 1.0, if on { 1.0 } else { 0.55 }]);
        }
        ui.text(x0 + 10.0, y0 + 27.0, items::CATS[self.cat], DIM);
        let list: Vec<&items::Recipe> = items::recipes().iter().filter(|r| r.cat as usize == self.cat).collect();
        let mut hover = None;
        for (n, r) in list.iter().enumerate() {
            let (x, y) = (x0 + 10.0 + (n % 8) as f32 * 20.0, y0 + 38.0 + (n / 8) as f32 * 20.0);
            let have = items::can_craft(&g.inv, r);
            let ok = have && (bench || !r.bench);
            let hov = ui.over(x, y, 20.0, 20.0);
            ui.rect(x + 1.0, y + 1.0, 18.0, 18.0, if ok { hex(0x3a5470, 0.98) } else { hex(0x20283e, 0.95) });
            ui.icon(r.out.id as u32, x + 2.0, y + 2.0, 16.0, if ok { [1.0; 4] } else { [0.6, 0.62, 0.7, 0.55] });
            if r.out.n > 1 {
                ui.right(x + 19.0, y + 12.0, &r.out.n.to_string(), if ok { CREAM } else { DIM });
            }
            if hov {
                ui.frame(x, y, 20.0, 20.0, if ok { BRASS } else { LINE });
                hover = Some((*r, ok, have));
                if ok && ui.click {
                    let times = if inp.down(K::ShiftLeft) { 64 } else { 1 };
                    for _ in 0..times {
                        if !items::can_craft(&g.inv, r) {
                            break;
                        }
                        let s = items::craft(&mut g.inv, r);
                        let left = items::give(&mut g.inv, s);
                        g.throw(left);
                    }
                    g.sound(Sfx::Craft, None, 0.6);
                }
            }
        }
        // fiche de la recette survolée
        let y = y0 + ph - 48.0;
        ui.rect(x0 + 8.0, y - 4.0, lw - 16.0, 1.0, LINE);
        if let Some((r, ok, have)) = hover {
            ui.text(x0 + 10.0, y, &items::name(r.out.id), if ok { BRASS } else { CREAM });
            let mut x = x0 + 10.0;
            for (k, n) in &r.ing {
                let c = items::count(&g.inv, &|i| k.ok(i));
                ui.icon(k.icon() as u32, x, y + 11.0, 14.0, [1.0; 4]);
                let t = format!("{}/{}", c.min(99), n);
                ui.text(x + 16.0, y + 15.0, &t, if c >= *n as u32 { TEAL } else { RED });
                x += 22.0 + ui.width(&t);
            }
            let names: Vec<String> = r.ing.iter().map(|(k, _)| Ing::name(k)).collect();
            let msg = if r.bench && !bench { "Demande un établi.".to_string() } else if !have { names.join(", ") } else if let Some(t) = hint(r.out.id) { t.into() } else { "Clic : fabriquer · Maj : en série".into() };
            let l = ui.wrap(&msg, lw - 18.0);
            for (k, t) in l.iter().take(2).enumerate() { ui.text(x0 + 10.0, y + if l.len() > 1 { 27.0 } else { 31.0 } + k as f32 * 9.0, t, if r.bench && !bench { RED } else { DIM }); }
        } else {
            ui.text(x0 + 10.0, y, "Survolez une recette.", DIM);
            if !bench {
                ui.text(x0 + 10.0, y + 12.0, "Un établi en ouvre d'autres.", DIM);
            }
        }
    }
}
/// Particularités utiles à connaître.
pub fn hint(i: u16) -> Option<&'static str> {
    Some(match i {
        items::FANAL => "Porté : compose la pierre de veille.",
        items::GRAND_FANAL => "Porté : éclaire à 16 blocs.",
        items::CELESTE => "Clic droit : elle monte et veille toute la nuit.",
        items::BARQUE => "Se pose sur l'eau. Clic droit : embarquer.",
        x if x == EVENT as u16 => "Souffle de l'air : on respire autour, sous l'eau.",
        items::TRUELLE => "Clic droit : prolonge toute la face. Accroupi : une rangée.",
        x if x == LENTILLE as u16 => "Projette la lumière reçue dans son dos.",
        x if x == CARILLON as u16 => "Sonne quand un rayon le traverse. Clic droit : note.",
        x if x == EQUERRE as u16 => "Reflète ce qu'on bâtit. Clic droit : tourner.",
        x if x == MIROIR as u16 => "Coude un rayon. Clic droit : le tourner.",
        x if x == VITRAIL_R as u16 => "Un rayon qui le traverse brûle les bêtes.",
        x if x == VITRAIL_V as u16 => "Un rayon qui le traverse fait pousser.",
        x if x == VITRAIL_A as u16 => "Un rayon qui le traverse vous porte.",
        x if x == VEILLEUSE as u16 => "S'allume seule à la tombée du jour.",
        items::ENCRE => "Laissée par les créatures de la nuit.",
        x if x == VOILE as u16 => "Solide seulement sous la lumière.",
        x if x == OMBRE as u16 => "Solide seulement dans l'obscurité.",
        x if x == LANTERNE as u16 => "Clic droit : allumer, éteindre.",
        x if x == COUCHE as u16 => "Dormir la nuit, fixer le retour.",
        x if x == COEUR as u16 => "Posez-le sur une coque, puis clic droit.",
        _ => return None,
    })
}
pub fn bubble(ui: &mut Ui, x: f32, y: f32, l: &[(String, Col)]) {
    let w = l.iter().map(|t| ui.width(&t.0)).fold(0.0, f32::max) + 10.0;
    let h = l.len() as f32 * 11.0 + 6.0;
    let x = x.min(ui.w - w - 3.0);
    let y = y.min(ui.h - h - 3.0);
    ui.rect(x, y, w, h, hex(0x0a0f1e, 0.96));
    ui.frame(x, y, w, h, LINE);
    for (i, (t, c)) in l.iter().enumerate() {
        ui.text(x + 5.0, y + 5.0 + i as f32 * 11.0, t, *c);
    }
}
