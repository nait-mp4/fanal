//! Son entièrement synthétisé : bruitages préparés au lancement, ambiances et musique composées en direct.
use crate::blocks::Snd;
use crate::mobs::*;
use crate::noise::Rng;
use crate::survie::Sfx;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rustc_hash::FxHashMap;
use std::f32::consts::TAU;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

pub const SR: f32 = 44100.0;
type Buf = Arc<Vec<f32>>;

/// Décor sonore du moment, lissé par le mélangeur.
#[derive(Clone, Copy, Default, Debug)]
pub struct Mood {
    pub day: f32,
    pub wind: f32,
    pub forest: f32,
    pub water: f32,
    pub cave: f32,
    pub ink: f32,
    pub under: f32,
    pub volume: f32,
    pub music: f32,
    pub menu: f32,
    pub danger: f32,
    pub engine: f32,
    pub bright: f32,
    pub rain: f32,
}
pub enum Cmd {
    Play { buf: Buf, l: f32, r: f32, rate: f32, wet: f32 },
    Mood(Mood),
}
pub struct Audio {
    tx: Option<Sender<Cmd>>,
    _stream: Option<cpal::Stream>,
    bank: Bank,
    rng: Rng,
}
pub type Bank = FxHashMap<u32, Vec<Buf>>;

// ---------------------------------------------------------------- synthèse
fn make(sec: f32, mut f: impl FnMut(f32, usize) -> f32) -> Vec<f32> {
    let n = (sec * SR) as usize;
    let mut v: Vec<f32> = (0..n).map(|i| f(i as f32 / SR, i)).collect();
    // jamais de claquement en fin de son
    let k = 200.min(n);
    for i in 0..k {
        v[n - 1 - i] *= i as f32 / k as f32;
    }
    v
}
fn norm(mut v: Vec<f32>, peak: f32) -> Vec<f32> {
    let m = v.iter().fold(1e-6f32, |a, b| a.max(b.abs()));
    v.iter_mut().for_each(|s| *s *= peak / m);
    v
}
/// Filtre à variable d'état : (grave, bande, aigu).
#[derive(Default, Clone, Copy)]
pub struct Svf {
    a: f32,
    b: f32,
}
impl Svf {
    pub fn run(&mut self, x: f32, hz: f32, q: f32) -> (f32, f32, f32) {
        let g = (std::f32::consts::PI * (hz / SR).min(0.45)).tan();
        let k = 1.0 / q;
        let h = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = h * (self.a + g * v3);
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v2, v1, x - k * v1 - v2)
    }
}
/// Frottement ou choc : grains de bruit filtré plus une résonance.
#[allow(clippy::too_many_arguments)]
fn thud(r: &mut Rng, sec: f32, hz: f32, q: f32, dec: f32, tone: f32, tone_hz: f32, grain: f32) -> Vec<f32> {
    let (mut f, mut g) = (Svf::default(), Svf::default());
    let j = 0.88 + 0.24 * r.f();
    let (hz, th) = (hz * j, tone_hz * j);
    let mut env = 1.0f32;
    let mut ph = 0.0;
    norm(make(sec, |t, _| {
        if grain > 0.0 && r.f() < grain / SR * 60.0 { env = env.max(0.4 + 0.6 * r.f()); }
        env *= 1.0 - 14.0 / SR * (1.0 + grain);
        let n = r.f() * 2.0 - 1.0;
        let gate = if grain > 0.0 { env } else { 1.0 };
        let x = f.run(n * gate, hz, q).1;
        let x = g.run(x, hz * 2.6, 0.7).0;
        ph += TAU * th * (1.0 + 1.2 * (-t * 60.0).exp()) / SR;
        (x + tone * ph.sin() * (-t * dec * 1.3).exp()) * (-t * dec).exp() * (t * 900.0).min(1.0)
    }), 0.8)
}
/// Cloche ou lame : somme de partiels.
fn bell(f0: f32, sec: f32, part: &[(f32, f32, f32)]) -> Vec<f32> {
    norm(make(sec, |t, _| part.iter().map(|(m, a, d)| (TAU * f0 * m * t).sin() * a * (-t * d).exp()).sum::<f32>() * (t * 400.0).min(1.0)), 0.8)
}
/// Voix animale : source riche modulée à travers deux formants.
#[allow(clippy::too_many_arguments)]
fn voice(r: &mut Rng, sec: f32, f: &dyn Fn(f32) -> f32, f1: f32, f2: f32, rasp: f32, breath: f32, vib: f32) -> Vec<f32> {
    let (mut a, mut b) = (Svf::default(), Svf::default());
    let mut ph = 0.0f32;
    let mut n1 = 0.0;
    norm(make(sec, |t, _| {
        let k = t / sec;
        let w = f(k) * (1.0 + vib * (TAU * 6.3 * t).sin());
        n1 += ((r.f() * 2.0 - 1.0) - n1) * 0.03;
        ph = (ph + w * (1.0 + rasp * n1 * 6.0) / SR).fract();
        let saw = 2.0 * ph - 1.0 + if ph < 0.45 { 0.6 } else { -0.6 };
        let x = saw * (1.0 - breath) + (r.f() * 2.0 - 1.0) * breath;
        let e = (k * 14.0).min(1.0) * ((1.0 - k) * 4.0).min(1.0);
        (a.run(x, f1 * (0.85 + 0.3 * (k * 3.1).sin()), 5.0).1 + b.run(x, f2, 7.0).1 * 0.7) * e
    }), 0.8)
}
fn mix(mut a: Vec<f32>, b: &[f32], at: f32, g: f32) -> Vec<f32> {
    let o = (at * SR) as usize;
    if a.len() < o + b.len() { a.resize(o + b.len(), 0.0); }
    for (i, s) in b.iter().enumerate() { a[o + i] += s * g; }
    a
}
fn mat(s: Snd) -> (f32, f32, f32, f32, f32, f32) {
    // (Hz, q, déclin, ton, Hz du ton, grain)
    match s {
        Snd::Stone => (1500.0, 0.9, 34.0, 0.35, 190.0, 0.0),
        Snd::Dirt => (520.0, 0.7, 26.0, 0.45, 95.0, 1.2),
        Snd::Grass => (2300.0, 0.6, 22.0, 0.16, 110.0, 2.6),
        Snd::Sand => (3000.0, 0.5, 20.0, 0.0, 90.0, 4.0),
        Snd::Wood => (760.0, 2.2, 30.0, 0.9, 235.0, 0.0),
        Snd::Leaf => (4200.0, 0.6, 18.0, 0.0, 120.0, 3.4),
        Snd::Glass => (5200.0, 3.0, 20.0, 0.25, 2100.0, 0.0),
        Snd::Snow => (1500.0, 0.5, 18.0, 0.10, 80.0, 6.0),
        Snd::Wool => (420.0, 0.6, 30.0, 0.2, 75.0, 0.0),
        Snd::Water => (900.0, 1.4, 14.0, 0.2, 260.0, 3.0),
        Snd::Magic => (2600.0, 2.0, 16.0, 0.5, 880.0, 0.6),
    }
}
/// Vitesse de lecture qui amène le registre enregistré à la note voulue.
fn hauteur(n: u8) -> f32 {
    let n = n.min(14) as usize;
    let g = crate::chant::GAMME;
    2f32.powf((g[n] - g[(n / 5).min(2) * 5 + 2]) as f32 / 12.0)
}
/// Clé de banque d'un bruitage.
fn code(s: Sfx) -> u32 {
    match s {
        Sfx::Step(m) => 100 + m as u32,
        Sfx::Land(m) => 100 + m as u32,
        Sfx::Dig(m) => 120 + m as u32,
        Sfx::Break(m) => 140 + m as u32,
        Sfx::Place(m) => 160 + m as u32,
        Sfx::Hurt => 1,
        Sfx::Eat => 2,
        Sfx::Pop => 3,
        Sfx::Splash => 4,
        Sfx::Door => 5,
        Sfx::Lamp => 6,
        Sfx::Craft => 7,
        Sfx::Swing => 8,
        Sfx::Hit => 9,
        Sfx::Tide => 10,
        Sfx::Sleep => 11,
        Sfx::Phase => 12,
        Sfx::Engine => 13,
        Sfx::Thunder => 14,
        Sfx::Roar => 15,
        Sfx::Tir => 16,
        Sfx::Note(n, c) => 400 + c as u32 * 3 + (n as u32 / 5).min(2),
        Sfx::Mob(k, w) => 200 + k as u32 * 10 + w as u32 + if k >= 10 { 20 } else { 0 },
    }
}
pub fn bank() -> Bank {
    let mut b: Bank = Default::default();
    let mut r = Rng::new(4242);
    let mut put = |k: u32, v: Vec<Vec<f32>>| { b.insert(k, v.into_iter().map(Arc::new).collect()); };
    for m in [Snd::Stone, Snd::Dirt, Snd::Grass, Snd::Sand, Snd::Wood, Snd::Leaf, Snd::Glass, Snd::Snow, Snd::Wool, Snd::Water, Snd::Magic] {
        let (hz, q, d, t, th, g) = mat(m);
        let i = m as u32;
        put(100 + i, (0..5).map(|_| {
            // talon puis pointe
            let a = thud(&mut r, 0.16, hz * 0.8, q, d * 1.5, t * 0.7, th * 0.8, g);
            let b = thud(&mut r, 0.14, hz * 1.15, q, d * 1.9, t * 0.3, th, g);
            mix(a, &b, 0.045 + 0.02 * r.f(), 0.55)
        }).collect());
        put(120 + i, (0..4).map(|_| thud(&mut r, 0.16, hz * 1.1, q, d * 1.3, t, th * 1.2, g)).collect());
        put(140 + i, (0..3).map(|_| {
            let mut a = thud(&mut r, 0.45, hz * 0.7, q, d * 0.42, t * 1.2, th * 0.75, g + 1.0);
            for k in 0..5 { let z = hz * (0.9 + r.f() * 0.6); let c = thud(&mut r, 0.12, z, q, d * 1.6, t * 0.4, th * 1.4, g); a = mix(a, &c, 0.03 + k as f32 * 0.045 + r.f() * 0.03, 0.42 - k as f32 * 0.06); }
            if m == Snd::Glass { for k in 0..7 { let c = bell(1900.0 + r.f() * 3600.0, 0.5, &[(1.0, 1.0, 14.0), (2.7, 0.5, 22.0)]); a = mix(a, &c, k as f32 * 0.03, 0.25); } }
            norm(a, 0.9)
        }).collect());
        put(160 + i, (0..3).map(|_| { let a = thud(&mut r, 0.2, hz * 0.75, q, d * 1.1, t * 1.3, th * 0.9, g * 0.5); let c = thud(&mut r, 0.08, hz * 1.4, q, d * 2.5, t * 0.3, th * 1.7, 0.0); mix(a, &c, 0.0, 0.5) }).collect());
    }
    put(1, (0..3).map(|i| { let a = thud(&mut r, 0.28, 300.0, 0.8, 16.0, 1.6, 78.0 + 6.0 * i as f32, 0.0); let v = voice(&mut r, 0.24, &|k| 170.0 - 60.0 * k + 8.0 * i as f32, 620.0, 1150.0, 0.5, 0.25, 0.0); mix(a, &v, 0.02, 0.4) }).collect());
    put(2, (0..3).map(|_| { let mut a = vec![]; for k in 0..3 { let c = thud(&mut r, 0.09, 1300.0, 1.0, 34.0, 0.2, 210.0, 3.0); a = mix(a, &c, k as f32 * 0.10, 0.9); } a }).collect());
    put(3, (0..3).map(|i| make(0.11, |t, _| { let f = 520.0 + 90.0 * i as f32 + 2600.0 * t; (TAU * f * t).sin() * (-t * 34.0).exp() * 0.6 })).collect());
    put(4, (0..3).map(|_| { let mut f = Svf::default(); let mut a = norm(make(0.7, |t, _| f.run(r.f() * 2.0 - 1.0, 500.0 + 1800.0 * (-t * 6.0).exp(), 0.9).1 * (-t * 6.5).exp() * (t * 90.0).min(1.0)), 0.8); for _ in 0..6 { let w = 380.0 + 900.0 * r.f(); let c = make(0.09, |t, _| (TAU * (w + 3800.0 * t) * t).sin() * (-t * 45.0).exp()); a = mix(a, &c, 0.08 + 0.4 * r.f(), 0.16); } a }).collect());
    put(5, (0..2).map(|i| { let a = thud(&mut r, 0.2, 500.0, 1.6, 20.0, 1.2, 140.0 + 20.0 * i as f32, 0.0); let c = voice(&mut r, 0.22, &|k| 90.0 + 50.0 * k, 900.0, 1500.0, 0.9, 0.2, 0.0); mix(a, &c, 0.0, 0.22) }).collect());
    put(6, (0..2).map(|i| { let a = bell(1240.0 + 180.0 * i as f32, 0.7, &[(1.0, 0.6, 7.0), (2.4, 0.3, 11.0), (3.9, 0.2, 18.0)]); let c = thud(&mut r, 0.1, 2600.0, 1.5, 40.0, 0.0, 200.0, 0.0); mix(a, &c, 0.0, 0.5) }).collect());
    put(7, (0..3).map(|i| { let a = thud(&mut r, 0.12, 1200.0, 2.0, 40.0, 0.9, 420.0 + 60.0 * i as f32, 0.0); let c = thud(&mut r, 0.1, 1900.0, 2.0, 50.0, 0.7, 620.0, 0.0); mix(a, &c, 0.06, 0.7) }).collect());
    put(8, (0..3).map(|i| { let mut f = Svf::default(); norm(make(0.24, |t, _| { let k = t / 0.24; f.run(r.f() * 2.0 - 1.0, 500.0 + 2400.0 * (k * 3.14).sin() + 160.0 * i as f32, 1.6).1 * (k * 3.14).sin().powi(2) }), 0.6) }).collect());
    put(9, (0..3).map(|_| { let a = thud(&mut r, 0.2, 900.0, 0.8, 26.0, 1.5, 105.0, 0.0); let c = thud(&mut r, 0.1, 3200.0, 0.8, 48.0, 0.0, 100.0, 0.0); mix(a, &c, 0.0, 0.6) }).collect());
    // la marée : gong grave et souffle montant
    let g = bell(55.0, 6.0, &[(1.0, 1.0, 0.7), (2.01, 0.6, 0.9), (2.98, 0.35, 1.3), (4.17, 0.25, 1.9), (5.43, 0.2, 2.6)]);
    let mut f = Svf::default();
    let w = norm(make(6.0, |t, _| f.run(r.f() * 2.0 - 1.0, 180.0 + 90.0 * t, 2.5).1 * (t / 6.0 * 3.14).sin()), 0.35);
    put(10, vec![mix(g, &w, 0.0, 1.0)]);
    let mut a = vec![];
    for (i, n) in [62, 69, 74, 66, 73].iter().enumerate() { let c = bell(midi(*n as f32), 2.2, &[(1.0, 1.0, 2.4), (2.0, 0.3, 4.0), (3.01, 0.1, 6.0)]); a = mix(a, &c, i as f32 * 0.26, 0.4); }
    put(11, vec![a]);
    put(12, (0..3).map(|i| bell(660.0 * [1.0, 1.125, 1.5][i], 0.9, &[(1.0, 0.6, 5.0), (1.5, 0.35, 6.0), (2.76, 0.2, 9.0)])).collect());
    put(13, vec![{ let a = bell(110.0, 1.8, &[(1.0, 1.0, 2.0), (1.5, 0.6, 2.4), (2.0, 0.5, 3.0), (3.0, 0.3, 4.0)]); let c = thud(&mut r, 0.5, 300.0, 0.8, 8.0, 1.0, 60.0, 0.0); mix(a, &c, 0.0, 0.8) }]);
    // gobe-lueur : coassement de verre, saut mou
    let gb = |w: u32| 320 + w;
    put(gb(0), (0..3).map(|i| { let p = 150.0 + 22.0 * i as f32; let a = voice(&mut r, 0.34, &|k| p * (1.0 + 0.5 * (k * 3.14).sin()), 520.0, 1500.0, 0.6, 0.06, 0.0); let c = bell(p * 6.0, 0.7, &[(1.0, 0.7, 6.0), (2.76, 0.3, 11.0)]); mix(a, &c, 0.12, 0.35) }).collect());
    put(gb(1), vec![voice(&mut r, 0.28, &|k| 330.0 - 150.0 * k, 700.0, 1900.0, 0.8, 0.12, 0.0)]);
    put(gb(2), vec![voice(&mut r, 0.7, &|k| 260.0 - 170.0 * k, 600.0, 1500.0, 0.7, 0.1, 0.05)]);
    put(gb(3), (0..2).map(|i| thud(&mut r, 0.14, 420.0 + 60.0 * i as f32, 0.8, 26.0, 0.8, 120.0, 0.0)).collect());
    // carillons : quatre timbres, trois registres chacun
    for reg in 0..3u32 {
        let f = midi(62.0 + crate::chant::GAMME[reg as usize * 5 + 2] as f32);
        put(400 + reg, vec![bell(f, 1.7, &[(1.0, 1.0, 3.0), (4.0, 0.28, 9.0), (9.8, 0.07, 22.0)])]);
        put(403 + reg, vec![bell(f * 0.5, 2.0, &[(1.0, 1.0, 2.6), (2.0, 0.55, 3.6), (3.0, 0.32, 5.0), (4.0, 0.2, 7.0), (5.0, 0.12, 9.0), (6.0, 0.07, 12.0)])]);
        put(406 + reg, vec![norm(make(1.5, |t, _| { let v = (t * TAU * 5.2).sin() * 0.10 * (t * 2.5).min(1.0); let w = TAU * f * t + v; (w.sin() + 0.16 * (2.0 * w).sin() + 0.05 * (3.0 * w).sin()) * (t * 22.0).min(1.0) * (-t * 2.2).exp() }), 0.8)]);
        put(409 + reg, vec![bell(f * 2.0, 2.6, &[(1.0, 1.0, 1.7), (2.0, 0.22, 2.8), (2.76, 0.30, 4.2), (5.4, 0.12, 8.0)])]);
    }
    // tonnerre : claquement puis roulement
    put(14, (0..3).map(|i| {
        let (mut f, mut h) = (Svf::default(), Svf::default());
        let mut lows = 0.0f32;
        let ph = i as f32 * 2.1;
        norm(make(5.5, |t, _| {
            let n = r.f() * 2.0 - 1.0;
            lows += (n - lows) * 0.02;
            let roll = 0.45 + 0.55 * ((t * 5.3 + ph).sin() * (t * 2.1 + ph).sin()).abs();
            let boom = f.run(lows * 9.0, 90.0 + 160.0 * (-t * 1.4).exp(), 0.9).0 * (-t * 0.75).exp() * roll * (t * 30.0).min(1.0);
            let crack = h.run(n, 1500.0, 0.7).1 * ((-t * 11.0).exp() + 0.5 * (-(t - 0.16).abs() * 26.0).exp()) * 0.55;
            boom * 2.4 + crack
        }), 0.95)
    }).collect());
    // rugissement du Léviathan : trois gorges désaccordées sur un souffle grave
    put(15, (0..2).map(|i| {
        let p = 46.0 + 7.0 * i as f32;
        let a = voice(&mut r, 3.4, &|k| p * (1.0 + 0.9 * (k * 3.14).sin() - 0.3 * k), 260.0, 780.0, 1.1, 0.45, 0.02);
        let c = voice(&mut r, 3.2, &|k| p * 1.51 * (1.0 + 0.7 * (k * 3.14).sin()), 420.0, 1300.0, 1.3, 0.35, 0.03);
        let e = voice(&mut r, 2.8, &|k| p * 6.1 * (1.0 + 0.5 * k - 0.9 * k * k), 900.0, 2100.0, 0.5, 0.3, 0.06);
        let mut f = Svf::default();
        let w = norm(make(3.6, |t, _| f.run(r.f() * 2.0 - 1.0, 110.0 + 120.0 * (t * 0.9).sin(), 1.4).0 * (t / 3.6 * 3.14).sin()), 0.9);
        norm(mix(mix(mix(a, &c, 0.08, 0.8), &e, 0.3, 0.35), &w, 0.0, 0.7), 0.95)
    }).collect());
    // lance-lueur : corde, puis tintement
    put(16, (0..3).map(|i| { let a = thud(&mut r, 0.16, 700.0, 1.6, 30.0, 1.2, 170.0 + 14.0 * i as f32, 0.0); let c = bell(1480.0 + 120.0 * i as f32, 0.35, &[(1.0, 0.5, 13.0), (2.3, 0.3, 18.0)]); mix(a, &c, 0.01, 0.35) }).collect());
    // --- bêtes : 0 appel, 1 blessure, 2 mort, 3 attaque ou effroi, 4 particulier
    let m = |k: u8, w: u32| 200 + k as u32 * 10 + w;
    put(m(MOUTELLE, 0), (0..3).map(|i| { let p = 210.0 + 24.0 * i as f32; voice(&mut r, 0.75, &|k| p * (1.0 + 0.22 * (k * 3.14).sin() - 0.15 * k), 520.0, 1250.0, 0.18, 0.08, 0.035) }).collect());
    put(m(MOUTELLE, 1), (0..2).map(|i| { let p = 330.0 + 30.0 * i as f32; voice(&mut r, 0.32, &|k| p * (1.2 - 0.4 * k), 700.0, 1500.0, 0.3, 0.1, 0.03) }).collect());
    put(m(MOUTELLE, 2), vec![voice(&mut r, 0.8, &|k| 290.0 - 150.0 * k, 560.0, 1200.0, 0.3, 0.15, 0.05)]);
    put(m(ECHASSIER, 0), (0..3).map(|i| { let mut a = vec![]; for k in 0..3 { let p = 620.0 + 70.0 * i as f32 + 90.0 * k as f32; let c = voice(&mut r, 0.16, &|q| p * (1.0 + 0.25 * q), 1300.0, 2500.0, 0.12, 0.05, 0.0); a = mix(a, &c, k as f32 * 0.19, 0.8); } a }).collect());
    put(m(ECHASSIER, 1), vec![voice(&mut r, 0.3, &|k| 980.0 - 300.0 * k, 1500.0, 2900.0, 0.4, 0.1, 0.0)]);
    put(m(ECHASSIER, 2), vec![voice(&mut r, 0.7, &|k| 800.0 - 480.0 * k, 1200.0, 2300.0, 0.4, 0.1, 0.06)]);
    put(m(ECHASSIER, 3), vec![{ let mut a = vec![]; for k in 0..5 { let c = voice(&mut r, 0.10, &|q| 900.0 + 200.0 * q, 1500.0, 2700.0, 0.3, 0.1, 0.0); a = mix(a, &c, k as f32 * 0.12, 0.8); } a }]);
    put(m(LAMPYRE, 1), vec![bell(1800.0, 0.4, &[(1.0, 1.0, 12.0)])]);
    put(m(LAMPYRE, 2), vec![bell(1500.0, 0.6, &[(1.0, 1.0, 8.0), (1.5, 0.5, 10.0)])]);
    put(m(ARGENTINE, 1), vec![thud(&mut r, 0.12, 1800.0, 1.0, 34.0, 0.2, 300.0, 2.0)]);
    put(m(ARGENTINE, 2), vec![thud(&mut r, 0.2, 1400.0, 1.0, 24.0, 0.3, 260.0, 2.0)]);
    // rôdeur : chuchotis et craquements
    put(m(RODEUR, 0), (0..3).map(|i| { let a = voice(&mut r, 1.5, &|k| 62.0 + 9.0 * i as f32 + 14.0 * (k * 9.0).sin(), 420.0, 1700.0, 1.2, 0.55, 0.0); let mut b = a; for _ in 0..6 { let c = thud(&mut r, 0.05, 2400.0, 3.0, 80.0, 0.0, 100.0, 0.0); b = mix(b, &c, r.f() * 1.2, 0.35); } b }).collect());
    put(m(VEILLEUR, 0), (0..4).map(|i| { let f0 = [150.0f32, 172.0, 138.0, 190.0][i]; let a = voice(&mut r, 0.26, &|k| f0 * (1.0 + 0.18 * (k * 3.1).sin()), 560.0, 1250.0, 0.15, 0.12, 0.01); let b = voice(&mut r, 0.34, &|k| f0 * (1.22 - 0.35 * k), 430.0, 1700.0, 0.15, 0.12, 0.01); mix(a, &b, 0.24, 0.8) }).collect());
    put(m(RODEUR, 1), (0..2).map(|_| voice(&mut r, 0.35, &|k| 190.0 - 90.0 * k, 900.0, 2300.0, 1.2, 0.5, 0.0)).collect());
    put(m(RODEUR, 2), vec![voice(&mut r, 1.4, &|k| 240.0 - 200.0 * k, 700.0, 1900.0, 1.4, 0.6, 0.1)]);
    put(m(RODEUR, 3), vec![{ let a = voice(&mut r, 0.9, &|k| 130.0 + 330.0 * k, 900.0, 2600.0, 1.3, 0.45, 0.04); let c = voice(&mut r, 0.9, &|k| 138.0 + 350.0 * k, 1100.0, 3100.0, 1.3, 0.3, 0.05); mix(a, &c, 0.02, 0.7) }]);
    put(m(RODEUR, 4), vec![{ let mut f = Svf::default(); let a = norm(make(1.4, |t, _| f.run(r.f() * 2.0 - 1.0, 160.0 + 260.0 * t, 3.0).1 * (t / 1.4 * 3.14).sin()), 0.7); let mut b = a; for k in 0..9 { let w = 90.0 + 150.0 * r.f(); let c = make(0.13, |t, _| (TAU * (w + 900.0 * t) * t).sin() * (-t * 28.0).exp()); b = mix(b, &c, k as f32 * 0.13, 0.35); } b }]);
    // souffleur : outre et flûte
    put(m(SOUFFLEUR, 0), (0..2).map(|i| { let p = 150.0 + 30.0 * i as f32; voice(&mut r, 1.3, &|k| p * (1.0 + 0.4 * (k * 6.3).sin()), 420.0, 850.0, 0.1, 0.35, 0.02) }).collect());
    put(m(SOUFFLEUR, 1), vec![voice(&mut r, 0.35, &|k| 420.0 - 200.0 * k, 600.0, 1400.0, 0.4, 0.3, 0.0)]);
    put(m(SOUFFLEUR, 2), vec![{ let a = voice(&mut r, 1.1, &|k| 520.0 - 430.0 * k, 700.0, 1300.0, 0.5, 0.4, 0.12); let c = thud(&mut r, 0.4, 500.0, 0.8, 9.0, 1.0, 90.0, 2.0); mix(a, &c, 0.0, 0.9) }]);
    put(m(SOUFFLEUR, 3), vec![{ let mut f = Svf::default(); norm(make(0.8, |t, _| f.run(r.f() * 2.0 - 1.0, 300.0 + 2600.0 * (-t * 5.0).exp(), 1.3).1 * (-t * 4.0).exp() * (t * 60.0).min(1.0)), 0.95) }]);
    put(m(SOUFFLEUR, 4), vec![{ let mut f = Svf::default(); let mut p = 0.0f32; norm(make(1.0, |t, _| { p += TAU * (180.0 + 320.0 * t * t) / SR; f.run(r.f() * 2.0 - 1.0, 400.0 + 900.0 * t, 4.0).1 * t + p.sin() * 0.05 * t }), 0.6) }]);
    // carapier : cliquetis, charge, choc de pierre
    put(m(CARAPIER, 0), (0..2).map(|_| { let mut a = vec![]; for k in 0..7 { let c = thud(&mut r, 0.05, 2200.0, 3.0, 70.0, 0.8, 900.0, 0.0); a = mix(a, &c, k as f32 * 0.075 + 0.02 * r.f(), 0.8); } a }).collect());
    put(m(CARAPIER, 1), vec![voice(&mut r, 0.3, &|k| 150.0 - 50.0 * k, 700.0, 2100.0, 1.0, 0.3, 0.0)]);
    put(m(CARAPIER, 2), vec![{ let a = voice(&mut r, 0.9, &|k| 160.0 - 120.0 * k, 600.0, 1900.0, 1.1, 0.3, 0.1); let c = thud(&mut r, 0.5, 700.0, 1.0, 9.0, 0.8, 90.0, 3.0); mix(a, &c, 0.25, 0.8) }]);
    put(m(CARAPIER, 3), vec![voice(&mut r, 0.8, &|k| 85.0 + 90.0 * k, 480.0, 1500.0, 1.0, 0.2, 0.0)]);
    put(m(CARAPIER, 4), vec![{ let a = thud(&mut r, 0.7, 420.0, 0.7, 7.0, 2.0, 52.0, 2.0); let c = thud(&mut r, 0.3, 1700.0, 1.0, 14.0, 0.0, 100.0, 3.0); mix(a, &c, 0.0, 0.7) }]);
    put(m(CARAPIER, 5), (0..3).map(|i| bell(1050.0 + 130.0 * i as f32, 0.5, &[(1.0, 0.8, 11.0), (1.72, 0.6, 14.0), (2.63, 0.5, 18.0), (4.1, 0.3, 26.0)])).collect());
    // oiseaux, gouttes
    put(300, (0..8).map(|i| {
        let mut a = vec![];
        let base = 2100.0 + 380.0 * (i % 5) as f32;
        let n = 2 + i % 4;
        let (up, sp) = (r.f() * 1.4 - 0.5, 0.09 + 0.07 * r.f());
        for k in 0..n {
            let p = base * (1.0 + 0.16 * r.f() - 0.05 * k as f32);
            let d = 0.05 + 0.09 * r.f();
            let mut ph = 0.0f32;
            let c = make(d, |t, _| { let q = t / d; ph += TAU * p * (1.0 + up * 0.3 * q + 0.03 * (TAU * 34.0 * t).sin()) / SR; ph.sin() * (q * 3.14).sin().powi(2) });
            a = mix(a, &c, k as f32 * sp, 0.6);
        }
        a
    }).collect());
    put(301, (0..4).map(|i| { let w = 700.0 + 260.0 * i as f32; make(0.4, |t, _| (TAU * (w + 1500.0 * t.min(0.04)) * t).sin() * (-t * 16.0).exp() * 0.7) }).collect());
    b
}
fn midi(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

// ---------------------------------------------------------------- mélangeur
struct Voice {
    buf: Buf,
    pos: f32,
    rate: f32,
    l: f32,
    r: f32,
    wet: f32,
}
#[derive(Clone, Copy)]
struct Note {
    f: f32,
    t: f32,
    a: f32,
    pan: f32,
    kind: u8,
    ph: f32,
    len: f32,
}
/// Réverbération à huit lignes à retard croisées.
struct Verb {
    d: Vec<Vec<f32>>,
    i: [usize; 8],
    lp: [f32; 8],
}
impl Verb {
    fn new() -> Verb {
        Verb { d: [1433, 1601, 1867, 2053, 2251, 2399, 2617, 2797].iter().map(|n| vec![0.0; *n * 5 / 4]).collect(), i: [0; 8], lp: [0.0; 8] }
    }
    fn run(&mut self, l: f32, r: f32, fb: f32, damp: f32) -> (f32, f32) {
        let mut o = [0.0f32; 8];
        for k in 0..8 {
            o[k] = self.d[k][self.i[k]];
            self.lp[k] += (o[k] - self.lp[k]) * damp;
        }
        let s: f32 = self.lp.iter().sum::<f32>() * 0.25;
        for k in 0..8 {
            let x = (self.lp[k] - s) * fb + if k % 2 == 0 { l } else { r } * 0.35;
            let i = self.i[k];
            self.d[k][i] = x;
            self.i[k] = (i + 1) % self.d[k].len();
        }
        (o[0] - o[2] + o[4] - o[6], o[1] - o[3] + o[5] - o[7])
    }
}
pub struct Mixer {
    rx: Receiver<Cmd>,
    voices: Vec<Voice>,
    m: Mood,
    to: Mood,
    r: Rng,
    t: f64,
    wind: [Svf; 2],
    wat: Svf,
    ink: Svf,
    eng: Svf,
    pink: f32,
    rain: [Svf; 3],
    birds: Vec<Buf>,
    drops: Vec<Buf>,
    next_bird: f32,
    next_drop: f32,
    verb: Verb,
    lpl: Svf,
    lpr: Svf,
    // musique
    notes: Vec<Note>,
    beat: f32,
    step: u32,
    chord: usize,
    motif: [i32; 8],
    rest: f32,
    limiter: f32,
}
/// Accords par humeur : fondamentale puis notes disponibles.
const DAY: [[i32; 6]; 4] = [[38, 57, 62, 66, 69, 73], [43, 59, 62, 66, 67, 74], [35, 57, 62, 66, 69, 71], [40, 59, 62, 64, 67, 71]];
const NIGHT: [[i32; 6]; 4] = [[33, 57, 60, 64, 67, 71], [41, 57, 60, 65, 67, 72], [38, 57, 62, 65, 69, 72], [40, 56, 59, 64, 67, 71]];
const CAVE: [[i32; 6]; 4] = [[30, 54, 57, 61, 66, 68], [30, 54, 59, 61, 66, 69], [28, 52, 56, 59, 66, 68], [33, 57, 61, 64, 66, 73]];

impl Mixer {
    pub fn new(rx: Receiver<Cmd>, b: &Bank) -> Mixer {
        Mixer {
            rx, voices: vec![], m: Mood::default(), to: Mood::default(), r: Rng::new(7), t: 0.0, wind: Default::default(), wat: Default::default(), ink: Default::default(), eng: Default::default(), pink: 0.0, rain: Default::default(),
            birds: b[&300].clone(), drops: b[&301].clone(), next_bird: 2.0, next_drop: 1.0, verb: Verb::new(), lpl: Default::default(), lpr: Default::default(),
            notes: vec![], beat: 1.5, step: 0, chord: 0, motif: [0, 2, 3, -1, 4, 3, -1, 2], rest: 0.0, limiter: 1.0,
        }
    }
    fn compose(&mut self) {
        let m = self.m;
        let set = if m.cave > 0.5 { &CAVE } else if m.day > 0.45 || m.menu > 0.5 { &DAY } else { &NIGHT };
        let bar = self.step % 16;
        if self.step % 32 == 0 {
            self.chord = (self.chord + 1 + (self.r.f() < 0.25) as usize) % 4;
        }
        if self.step % 64 == 0 {
            // nouveau motif, variante de l'ancien
            for i in 0..8 {
                if self.r.f() < 0.45 { self.motif[i] = if self.r.f() < 0.34 { -1 } else { self.r.int(0, 5) }; }
            }
            self.motif[0] = self.r.int(1, 4);
        }
        let ch = set[self.chord];
        if self.step % 32 == 0 {
            let l = 9.5;
            self.notes.push(Note { f: midi(ch[0] as f32 + if ch[0] < 36 { 12.0 } else { 0.0 }), t: 0.0, a: 0.15, pan: 0.0, kind: 1, ph: 0.0, len: l });
            for k in 1..4 {
                self.notes.push(Note { f: midi(ch[k] as f32 + (self.r.f() - 0.5) * 0.08), t: -0.12 * k as f32, a: 0.105, pan: k as f32 * 0.5 - 1.0, kind: 1, ph: 0.0, len: l });
            }
        }
        let dens = if m.cave > 0.5 { 0.35 } else if m.day > 0.45 { 0.9 } else { 0.6 };
        if bar % 2 == 0 {
            let k = self.motif[(bar / 2) as usize];
            if k >= 0 && self.r.f() < dens {
                let oct = if self.r.f() < 0.22 { 12.0 } else { 0.0 };
                let a = 0.20 + 0.09 * self.r.f() + if bar == 0 { 0.05 } else { 0.0 };
                let pan = self.r.f() * 1.2 - 0.6;
                self.notes.push(Note { f: midi(ch[k as usize % 6] as f32 + oct + if k == 0 { 24.0 } else { 0.0 }), t: -0.02 * self.r.f(), a, pan, kind: 0, ph: 0.0, len: 3.6 });
            }
        }
        if m.day > 0.45 && self.step % 64 >= 32 && bar % 8 == 4 && self.r.f() < 0.55 {
            // flûte lointaine
            let k = self.r.int(3, 5) as usize;
            self.notes.push(Note { f: midi(ch[k] as f32 + 12.0), t: 0.0, a: 0.075, pan: 0.3, kind: 2, ph: 0.0, len: 2.8 });
        }
        self.step += 1;
        if self.step % 384 == 0 {
            self.rest = 35.0 + 50.0 * self.r.f();
        }
    }
    pub fn fill(&mut self, out: &mut [f32], ch: usize, sr: f32) {
        while let Ok(c) = self.rx.try_recv() {
            match c {
                Cmd::Mood(m) => self.to = m,
                Cmd::Play { buf, l, r, rate, wet } => {
                    if self.voices.len() < 48 { self.voices.push(Voice { buf, pos: 0.0, rate, l, r, wet }); }
                }
            }
        }
        let k = SR / sr;
        for fr in out.chunks_mut(ch) {
            let (l, r) = self.tick(k);
            for (i, s) in fr.iter_mut().enumerate() { *s = if i == 0 { l } else if i == 1 { r } else { 0.0 }; }
        }
    }
    fn tick(&mut self, k: f32) -> (f32, f32) {
        let dt = k / SR;
        self.t += dt as f64;
        let s = dt * 1.6;
        let (a, b) = (&mut self.m, self.to);
        for (x, y) in [(&mut a.day, b.day), (&mut a.wind, b.wind), (&mut a.forest, b.forest), (&mut a.water, b.water), (&mut a.cave, b.cave), (&mut a.ink, b.ink), (&mut a.menu, b.menu), (&mut a.music, b.music), (&mut a.danger, b.danger), (&mut a.bright, b.bright), (&mut a.rain, b.rain)] {
            *x += (y - *x) * s;
        }
        a.volume += (b.volume - a.volume) * s * 8.0;
        a.under += (b.under - a.under) * s * 8.0;
        a.engine += (b.engine - a.engine) * s * 3.0;
        let m = self.m;
        let t64 = self.t;
        let t = (t64 % 7200.0) as f32;
        // phases en double précision : aucune dérive après des heures de jeu
        let osc = |f: f64| (TAU * (t64 * f).fract() as f32).sin();
        let (mut l, mut r, mut wl, mut wr) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        // bruitages
        self.voices.retain_mut(|v| {
            let i = v.pos as usize;
            if i + 1 >= v.buf.len() { return false; }
            let f = v.pos - i as f32;
            let x = v.buf[i] * (1.0 - f) + v.buf[i + 1] * f;
            v.pos += v.rate * k;
            l += x * v.l;
            r += x * v.r;
            wl += x * v.l * v.wet;
            wr += x * v.r * v.wet;
            true
        });
        // vent : deux bandes lentes en stéréo
        let n = self.r.f() * 2.0 - 1.0;
        self.pink += (n - self.pink) * 0.12;
        let gust = 0.55 + 0.45 * (t * 0.23).sin() * (t * 0.071 + 1.0).sin();
        if m.wind > 0.005 {
            let a = self.wind[0].run(self.pink, 260.0 + 320.0 * gust, 1.6).1;
            let b = self.wind[1].run(self.pink, 420.0 + 380.0 * (0.5 + 0.5 * (t * 0.17 + 2.0).sin()), 1.3).1;
            let g = m.wind * (0.35 + 0.65 * gust) * 0.55;
            l += (a + b * 0.4) * g;
            r += (b + a * 0.4) * g;
        }
        if m.water > 0.005 {
            let w = 0.5 + 0.5 * (t * 0.55).sin() * (t * 0.21).cos();
            let x = self.wat.run(n, 380.0 + 700.0 * w, 0.8).1 * m.water * (0.12 + 0.30 * w * w);
            l += x * (0.8 + 0.2 * (t * 0.3).sin());
            r += x * (0.8 - 0.2 * (t * 0.3).sin());
        }
        // pluie : rideau large, assourdi sous un toit, et gouttes proches
        if m.rain > 0.005 {
            let hz = 900.0 + 3300.0 * m.bright;
            let n2 = self.r.f() * 2.0 - 1.0;
            let sw = 0.85 + 0.15 * (t * 0.7).sin();
            l += self.rain[0].run(n, hz, 0.55).0 * m.rain * 0.105 * sw;
            r += self.rain[1].run(n2, hz * 0.93, 0.55).0 * m.rain * 0.105 * sw;
            if self.r.f() < dt * 34.0 * m.rain * m.bright {
                let (g, p) = (0.02 + 0.05 * self.r.f() * self.r.f(), self.r.f());
                let buf = self.drops[self.r.int(0, self.drops.len() as i32 - 1) as usize].clone();
                self.voices.push(Voice { buf, pos: 0.0, rate: 1.6 + 1.8 * self.r.f(), l: g * (1.0 - p), r: g * p, wet: 0.1 });
            }
        }
        // grillons
        let night = (1.0 - m.day) * m.forest;
        if night > 0.01 {
            let c = |f: f64, rate: f32, ph: f32| { let e = ((t * rate + ph).fract() * 9.0).min(1.0); let g = ((t * rate + ph).fract() < 0.32) as u8 as f32; let slow = ((t * 0.31 + ph).sin() * 1.4).clamp(0.0, 1.0); osc(f) * osc(31.0).max(0.0) * e * g * slow };
            l += (c(4130.0, 1.35, 0.0) * 0.8 + c(3710.0, 1.08, 0.4) * 0.3) * night * 0.020;
            r += (c(3710.0, 1.08, 0.4) * 0.8 + c(4470.0, 0.9, 0.7) * 0.5) * night * 0.020;
        }
        self.next_bird -= dt * m.day * m.forest * (1.0 - 0.85 * m.rain);
        if self.next_bird < 0.0 {
            self.next_bird = 0.8 + 4.5 * self.r.f();
            let (g, p) = (0.05 + 0.10 * self.r.f(), self.r.f());
            let buf = self.birds[self.r.int(0, self.birds.len() as i32 - 1) as usize].clone();
            self.voices.push(Voice { buf, pos: 0.0, rate: 0.85 + 0.3 * self.r.f(), l: g * (1.0 - p), r: g * p, wet: 0.7 });
        }
        self.next_drop -= dt * m.cave;
        if self.next_drop < 0.0 {
            self.next_drop = 0.7 + 5.0 * self.r.f();
            let (g, p) = (0.05 + 0.12 * self.r.f(), self.r.f());
            let buf = self.drops[self.r.int(0, self.drops.len() as i32 - 1) as usize].clone();
            self.voices.push(Voice { buf, pos: 0.0, rate: 0.7 + 0.6 * self.r.f(), l: g * (1.0 - p), r: g * p, wet: 1.6 });
        }
        if m.cave > 0.01 {
            let d = (osc(41.0) + 0.6 * osc(61.7) * (t * 0.4).sin()) * 0.045 * m.cave;
            l += d;
            r += d;
        }
        // encre : battement grave et murmures ; danger : cœur
        if m.ink > 0.01 {
            let d = (osc(48.0) + osc(50.7)) * 0.05;
            let w = self.ink.run(n, 700.0 + 500.0 * (t * 0.9).sin() * (t * 2.3).sin(), 6.0).1 * 0.05 * (0.4 + 0.6 * (t * 3.7).sin().max(0.0) * (t * 0.53).sin().max(0.0));
            l += (d + w) * m.ink;
            r += (d - w) * m.ink;
        }
        if m.danger > 0.01 {
            let b = (t * 1.5).fract();
            let p = |x: f32| if x > 0.0 { (TAU * 52.0 * x).sin() * (-x * 13.0).exp() } else { 0.0 };
            let x = (p(b / 1.5) + 0.7 * p((b - 0.27) / 1.5)) * 0.42 * m.danger;
            l += x;
            r += x;
        }
        if m.engine > 0.01 {
            let x = (osc(55.0) + 0.5 * osc(82.4) + 0.35 * osc(110.4)) * 0.05 + self.eng.run(self.pink, 300.0 + 700.0 * m.engine, 1.2).1 * 0.5 * m.engine;
            l += x * m.engine;
            r += x * m.engine;
        }
        // musique
        if self.rest > 0.0 {
            self.rest -= dt;
        } else {
            self.beat -= dt;
            if self.beat < 0.0 {
                self.beat += if m.day > 0.45 || m.menu > 0.5 { 0.29 } else { 0.34 };
                self.compose();
            }
        }
        let (mut ml, mut mr) = (0.0, 0.0);
        self.notes.retain_mut(|n| {
            n.t += dt;
            if n.t < 0.0 { return true; }
            let q = n.t;
            n.ph = (n.ph + n.f * dt).fract();
            let w = TAU * n.ph;
            let x = match n.kind {
                // lamelle : modulation de fréquence qui s'éteint vite
                0 => (w + (w * 3.0).sin() * 1.3 * (-q * 9.0).exp() + (w * 7.0).sin() * 0.35 * (-q * 24.0).exp()).sin() * (-q * 1.9).exp() * (q * 260.0).min(1.0),
                1 => (w.sin() + 0.38 * (w * 2.0 + (q * 0.7).sin()).sin() + 0.17 * (w * 3.0 + (q * 1.1).cos() * 1.3).sin()) * (q / 2.8).min(1.0) * ((n.len - q) / 3.2).clamp(0.0, 1.0),
                _ => (w + (q * TAU * 5.0).sin() * 0.12 * (q * 1.4).min(1.0)).sin() * (q * 4.0).min(1.0) * ((n.len - q) * 1.2).clamp(0.0, 1.0),
            } * n.a;
            ml += x * (1.0 - n.pan * 0.6);
            mr += x * (1.0 + n.pan * 0.6);
            q < n.len
        });
        let mg = m.music * 0.75 * (1.0 - 0.6 * m.danger);
        ml *= mg;
        mr *= mg;
        // espace
        let (vl, vr) = self.verb.run(wl + ml * 0.55, wr + mr * 0.55, 0.80 + 0.14 * m.cave.max(0.35), 0.42);
        l = l + ml + vl * (0.22 + 0.5 * m.cave);
        r = r + mr + vr * (0.22 + 0.5 * m.cave);
        if m.under > 0.01 {
            let hz = 18000.0 * (1.0 - m.under) + 420.0;
            l = self.lpl.run(l, hz, 0.7).0;
            r = self.lpr.run(r, hz, 0.7).0;
        }
        l *= m.volume;
        r *= m.volume;
        // limiteur doux
        let p = l.abs().max(r.abs());
        let g = if p > 0.85 { 0.85 / p } else { 1.0 };
        self.limiter = if g < self.limiter { g } else { self.limiter + (1.0 - self.limiter) * 0.0002 };
        (l * self.limiter, r * self.limiter)
    }
}

impl Audio {
    /// Démarre la sortie ; sans carte son, le jeu reste muet mais fonctionne.
    pub fn new(real: bool) -> Audio {
        let bank = bank();
        let mut a = Audio { tx: None, _stream: None, bank, rng: Rng::new(99) };
        if real {
            match a.open() {
                Ok(()) => {}
                Err(e) => eprintln!("son indisponible : {e}"),
            }
        }
        a
    }
    fn open(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let dev = cpal::default_host().default_output_device().ok_or("aucune sortie")?;
        let c = dev.default_output_config()?;
        let (ch, sr) = (c.channels() as usize, c.sample_rate().0 as f32);
        let (tx, rx) = channel();
        let mut mx = Mixer::new(rx, &self.bank);
        let err = |e| eprintln!("son : {e}");
        let conf: cpal::StreamConfig = c.clone().into();
        let st = match c.sample_format() {
            cpal::SampleFormat::F32 => dev.build_output_stream(&conf, move |o: &mut [f32], _| mx.fill(o, ch, sr), err, None)?,
            cpal::SampleFormat::I16 => {
                let mut tmp = vec![];
                dev.build_output_stream(&conf, move |o: &mut [i16], _| {
                    tmp.resize(o.len(), 0.0);
                    mx.fill(&mut tmp, ch, sr);
                    for (a, b) in o.iter_mut().zip(&tmp) { *a = (b.clamp(-1.0, 1.0) * 32767.0) as i16; }
                }, err, None)?
            }
            f => return Err(format!("format {f:?}").into()),
        };
        st.play()?;
        self.tx = Some(tx);
        self._stream = Some(st);
        Ok(())
    }
    pub fn mood(&self, m: Mood) {
        if let Some(t) = &self.tx { let _ = t.send(Cmd::Mood(m)); }
    }
    /// `rel` : position dans le repère de la tête (x à droite, z derrière) ; None = au centre.
    pub fn play(&mut self, s: Sfx, rel: Option<glam::Vec3>, vol: f32, wet: f32) {
        let Some(tx) = &self.tx else { return };
        let Some(v) = self.bank.get(&code(s)).filter(|v| !v.is_empty()) else { return };
        let buf = v[self.rng.int(0, v.len() as i32 - 1) as usize].clone();
        let loud = match s { Sfx::Step(_) => 0.42, Sfx::Dig(_) => 0.55, Sfx::Tide => 0.7, Sfx::Mob(..) => 0.75, Sfx::Pop => 0.5, Sfx::Note(..) => 0.55, _ => 0.7 };
        // un carillon porte plus loin qu'un pas : la mélodie s'étend sur tout le rayon
        let pres = if matches!(s, Sfx::Note(..)) { 15.0 } else { 5.5 };
        let (mut l, mut r, mut w) = (0.75, 0.75, 0.10 + wet);
        if let Some(p) = rel {
            let d = p.length();
            if d > 48.0 { return; }
            let g = 1.0 / (1.0 + (d / pres).powi(2)) * (1.0 - d / 48.0);
            let pan = (p.x / (d + 0.6)).clamp(-1.0, 1.0) * 0.8;
            l = g * (1.0 - pan).min(1.0);
            r = g * (1.0 + pan).min(1.0);
            w += (d / 30.0).min(0.6);
        }
        let k = vol * loud;
        let rate = match s { Sfx::Craft | Sfx::Lamp | Sfx::Tide | Sfx::Sleep => 1.0, Sfx::Note(n, _) => hauteur(n), _ => 0.92 + 0.16 * self.rng.f() };
        let _ = tx.send(Cmd::Play { buf, l: l * k, r: r * k, rate, wet: w });
    }
}
/// Rend un extrait dans un fichier WAV (vérification sans haut-parleur).
pub fn render(path: &str, sec: f32, scene: &dyn Fn(f32) -> Mood, cues: &[(f32, Sfx)]) -> std::io::Result<(f32, f32)> {
    let b = bank();
    let (tx, rx) = channel();
    let mut m = Mixer::new(rx, &b);
    let mut out = vec![];
    let block = 1024;
    for i in 0..(sec * SR) as usize / block {
        let t = (i * block) as f32 / SR;
        let _ = tx.send(Cmd::Mood(scene(t)));
        for (at, s) in cues {
            if *at >= t && *at < t + block as f32 / SR {
                let _ = tx.send(Cmd::Play { buf: b[&code(*s)][0].clone(), l: 0.5, r: 0.5, rate: if let Sfx::Note(n, _) = *s { hauteur(n) } else { 1.0 }, wet: 0.15 });
            }
        }
        let mut o = vec![0.0; block * 2];
        m.fill(&mut o, 2, SR);
        out.extend(o);
    }
    let peak = out.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    let rms = (out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32).sqrt();
    let data: Vec<u8> = out.iter().flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
    let mut f = vec![];
    f.extend(b"RIFF");
    f.extend((36 + data.len() as u32).to_le_bytes());
    f.extend(b"WAVEfmt ");
    f.extend(16u32.to_le_bytes());
    f.extend([1, 0, 2, 0]);
    f.extend((SR as u32).to_le_bytes());
    f.extend((SR as u32 * 4).to_le_bytes());
    f.extend([4, 0, 16, 0]);
    f.extend(b"data");
    f.extend((data.len() as u32).to_le_bytes());
    f.extend(data);
    std::fs::write(path, f)?;
    Ok((peak, rms))
}
