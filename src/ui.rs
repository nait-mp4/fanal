//! Interface : atlas (police + icônes), primitives de dessin, thème.
use crate::font;
use crate::render::UV;
use std::collections::HashMap;

pub const ATLAS: u32 = 1024;
pub const ICON: u32 = 48;

pub type Col = [f32; 4];
pub const fn hex(h: u32, a: f32) -> Col {
    [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, a]
}
/// Palette du jeu : encre bleu nuit, laiton, crème.
pub const INK: Col = hex(0x141a2b, 0.88);
pub const INK2: Col = hex(0x1f2840, 0.92);
pub const LINE: Col = hex(0x4a5778, 1.0);
pub const BRASS: Col = hex(0xe0b566, 1.0);
pub const CREAM: Col = hex(0xf6efe2, 1.0);
pub const DIM: Col = hex(0xa9b0c4, 1.0);
pub const RED: Col = hex(0xe0564f, 1.0);
pub const TEAL: Col = hex(0x63d2c0, 1.0);

pub struct Atlas {
    pub px: Vec<u8>,
    glyphs: HashMap<char, (f32, f32, f32)>,
    icons: HashMap<u32, (f32, f32)>,
    next: (u32, u32),
}
impl Atlas {
    pub fn new() -> Atlas {
        let mut a = Atlas { px: vec![0; (ATLAS * ATLAS * 4) as usize], glyphs: HashMap::new(), icons: HashMap::new(), next: (0, 64) };
        // texel blanc
        for y in 0..4 {
            for x in 0..4 {
                a.put(x, y, [255; 4]);
            }
        }
        let (mut x, mut y) = (8, 0);
        for c in font::chars() {
            let Some((w, rows)) = font::glyph(c) else { continue };
            if x + w as u32 + 2 > ATLAS {
                x = 8;
                y += font::CELL_H as u32 + 1;
            }
            for (j, r) in rows.iter().enumerate() {
                for (i, on) in r.iter().enumerate() {
                    if *on {
                        a.put(x + i as u32, y + j as u32, [255; 4]);
                    }
                }
            }
            a.glyphs.insert(c, (x as f32, y as f32, w as f32));
            x += w as u32 + 2;
        }
        a
    }
    fn put(&mut self, x: u32, y: u32, c: [u8; 4]) {
        let i = ((y * ATLAS + x) * 4) as usize;
        self.px[i..i + 4].copy_from_slice(&c);
    }
    /// Ajoute une icône ICON x ICON.
    pub fn add_icon(&mut self, key: u32, rgba: &[u8]) {
        let (x, y) = self.next;
        for j in 0..ICON {
            for i in 0..ICON {
                let o = ((j * ICON + i) * 4) as usize;
                self.put(x + i, y + j, rgba[o..o + 4].try_into().unwrap());
            }
        }
        self.icons.insert(key, (x as f32, y as f32));
        self.next.0 += ICON + 1;
        if self.next.0 + ICON > ATLAS {
            self.next = (0, y + ICON + 1);
        }
    }
}

pub struct Ui<'a> {
    pub a: &'a Atlas,
    pub v: Vec<UV>,
    /// facteur entier d'agrandissement ; toutes les coordonnées sont en pixels logiques
    pub s: f32,
    pub w: f32,
    pub h: f32,
    pub mouse: (f32, f32),
    pub click: bool,
    pub rclick: bool,
}
impl<'a> Ui<'a> {
    pub fn new(a: &'a Atlas, w: u32, h: u32, mouse: (f32, f32), moins: u8) -> Ui<'a> {
        let s = ((h as f32 / 270.0).min(w as f32 / 440.0).floor() - moins as f32).max(1.0);
        Ui { a, v: vec![], s, w: w as f32 / s, h: h as f32 / s, mouse: (mouse.0 / s, mouse.1 / s), click: false, rclick: false }
    }
    pub fn quad(&mut self, p: [f32; 4], uv: [f32; 4], c: [Col; 2]) {
        let s = self.s;
        let q = |x: f32, y: f32, u: f32, v: f32, c: Col| UV { p: [(x * s).round(), (y * s).round()], uv: [u / ATLAS as f32, v / ATLAS as f32], c };
        let (x0, y0, x1, y1) = (p[0], p[1], p[0] + p[2], p[1] + p[3]);
        let (u0, v0, u1, v1) = (uv[0], uv[1], uv[0] + uv[2], uv[1] + uv[3]);
        let k = [q(x0, y0, u0, v0, c[0]), q(x1, y0, u1, v0, c[0]), q(x1, y1, u1, v1, c[1]), q(x0, y1, u0, v1, c[1])];
        self.v.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Col) {
        self.quad([x, y, w, h], [1.5, 1.5, 1.0, 1.0], [c, c]);
    }
    pub fn grad(&mut self, x: f32, y: f32, w: f32, h: f32, a: Col, b: Col) {
        self.quad([x, y, w, h], [1.5, 1.5, 1.0, 1.0], [a, b]);
    }
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, c: Col) {
        self.rect(x, y, w, 1.0, c);
        self.rect(x, y + h - 1.0, w, 1.0, c);
        self.rect(x, y + 1.0, 1.0, h - 2.0, c);
        self.rect(x + w - 1.0, y + 1.0, 1.0, h - 2.0, c);
    }
    /// Panneau à coins coupés, liseré de laiton aux angles.
    pub fn panel(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.rect(x + 2.0, y + 2.0, w, h, hex(0x05070d, 0.35));
        self.rect(x + 1.0, y, w - 2.0, h, INK);
        self.rect(x, y + 1.0, 1.0, h - 2.0, INK);
        self.rect(x + w - 1.0, y + 1.0, 1.0, h - 2.0, INK);
        self.frame(x + 2.0, y + 2.0, w - 4.0, h - 4.0, LINE);
        for (cx, cy, sx, sy) in [(x + 2.0, y + 2.0, 1.0, 1.0), (x + w - 3.0, y + 2.0, -1.0, 1.0), (x + 2.0, y + h - 3.0, 1.0, -1.0), (x + w - 3.0, y + h - 3.0, -1.0, -1.0)] {
            for i in 0..5 {
                self.rect(cx + sx * i as f32, cy, 1.0, 1.0, BRASS);
                self.rect(cx, cy + sy * i as f32, 1.0, 1.0, BRASS);
            }
        }
    }
    pub fn width(&self, t: &str) -> f32 {
        t.chars().map(|c| self.a.glyphs.get(&c).map_or(4.0, |g| g.2) + 1.0).sum::<f32>() - 1.0
    }
    /// y = haut des capitales.
    pub fn text(&mut self, x: f32, y: f32, t: &str, c: Col) {
        self.text_k(x, y, t, c, 1.0, true);
    }
    pub fn text_k(&mut self, x: f32, y: f32, t: &str, c: Col, k: f32, shadow: bool) {
        if shadow {
            self.glyphs(x + k, y + k, t, [0.02, 0.03, 0.06, 0.7 * c[3]], k);
        }
        self.glyphs(x, y, t, c, k);
    }
    fn glyphs(&mut self, mut x: f32, y: f32, t: &str, c: Col, k: f32) {
        for ch in t.chars() {
            let g = self.a.glyphs.get(&ch).copied().or_else(|| self.a.glyphs.get(&'?').copied()).unwrap();
            if ch != ' ' {
                self.quad([x, y - 3.0 * k, g.2 * k, font::CELL_H as f32 * k], [g.0, g.1, g.2, font::CELL_H as f32], [c, c]);
            }
            x += (g.2 + 1.0) * k;
        }
    }
    /// Coupe un texte en lignes d'une largeur donnée.
    pub fn wrap(&self, t: &str, w: f32) -> Vec<String> {
        let mut v = vec![String::new()];
        for m in t.split(' ') {
            let l = v.last_mut().unwrap();
            let k = if l.is_empty() { m.to_string() } else { format!("{l} {m}") };
            if !l.is_empty() && self.width(&k) > w { v.push(m.into()); } else { *l = k; }
        }
        v
    }
    pub fn center(&mut self, x: f32, y: f32, t: &str, c: Col) {
        let w = self.width(t);
        self.text((x - w / 2.0).round(), y, t, c);
    }
    pub fn right(&mut self, x: f32, y: f32, t: &str, c: Col) {
        let w = self.width(t);
        self.text(x - w, y, t, c);
    }
    pub fn icon(&mut self, key: u32, x: f32, y: f32, size: f32, c: Col) {
        if let Some(&(u, v)) = self.a.icons.get(&key) {
            self.quad([x, y, size, size], [u, v, ICON as f32, ICON as f32], [c, c]);
        }
    }
    pub fn over(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let (mx, my) = self.mouse;
        mx >= x && my >= y && mx < x + w && my < y + h
    }
    pub fn button(&mut self, x: f32, y: f32, w: f32, h: f32, t: &str, on: bool) -> bool {
        let hov = on && self.over(x, y, w, h);
        self.rect(x, y, w, h, if hov { hex(0x2e3b5e, 0.96) } else { INK2 });
        self.frame(x, y, w, h, if hov { BRASS } else { LINE });
        if hov {
            self.rect(x + 3.0, y + h / 2.0 - 1.0, 2.0, 2.0, BRASS);
            self.rect(x + w - 5.0, y + h / 2.0 - 1.0, 2.0, 2.0, BRASS);
        }
        self.center(x + w / 2.0, y + (h - 7.0) / 2.0, t, if !on { hex(0x6b7388, 1.0) } else if hov { BRASS } else { CREAM });
        hov && self.click
    }
    /// Curseur horizontal 0..1 ; renvoie la nouvelle valeur pendant la prise.
    pub fn slider(&mut self, x: f32, y: f32, w: f32, t: &str, v: f32, held: bool) -> Option<f32> {
        self.rect(x, y, w, 16.0, INK2);
        self.rect(x + 1.0, y + 1.0, (w - 2.0) * v, 14.0, hex(0x36507a, 0.95));
        let hov = self.over(x, y, w, 16.0);
        self.frame(x, y, w, 16.0, if hov { BRASS } else { LINE });
        self.rect(x + 1.0 + (w - 5.0) * v, y + 1.0, 3.0, 14.0, BRASS);
        self.center(x + w / 2.0, y + 4.0, t, CREAM);
        (hov && held).then(|| ((self.mouse.0 - x - 2.0) / (w - 4.0)).clamp(0.0, 1.0))
    }
}
