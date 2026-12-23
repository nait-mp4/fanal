//! Cycle jour/nuit : astres, couleurs du ciel, marée d'encre.
use crate::noise::{lerp, smooth};
use crate::render::Sky;
use glam::Vec3;

pub const DAY: f64 = 1200.0;

/// Heure du jour 0..1 (0 = minuit, 0.25 = aube, 0.5 = midi).
pub fn tod(time: f64) -> f32 {
    (time / DAY).fract() as f32
}
pub fn day(time: f64) -> u32 {
    (time / DAY) as u32 + 1
}
/// Phase de lune 0..1 (0.5 = pleine lune), cycle de huit jours.
pub fn moon(time: f64) -> f32 {
    (((time / DAY + 0.5) / 8.0 + 0.5).fract()) as f32
}
fn key(k: &[(f32, [f32; 3])], x: f32) -> Vec3 {
    if x <= k[0].0 {
        return Vec3::from(k[0].1);
    }
    for w in k.windows(2) {
        if x < w[1].0 {
            return Vec3::from(w[0].1).lerp(Vec3::from(w[1].1), smooth(w[0].0, w[1].0, x));
        }
    }
    Vec3::from(k[k.len() - 1].1)
}
pub fn sky(time: f64) -> Sky {
    let t = tod(time);
    let a = (t - 0.25) * std::f32::consts::TAU;
    let sun = Vec3::new(a.cos(), a.sin() * 0.94, 0.36).normalize();
    let e = sun.y;
    let zen = key(&[(-0.30, [0.006, 0.011, 0.034]), (-0.10, [0.030, 0.045, 0.14]), (0.02, [0.10, 0.15, 0.36]), (0.18, [0.085, 0.27, 0.62]), (0.5, [0.050, 0.25, 0.70])], e);
    let hor = key(&[(-0.30, [0.014, 0.027, 0.062]), (-0.10, [0.14, 0.09, 0.19]), (0.0, [0.62, 0.27, 0.20]), (0.12, [0.88, 0.58, 0.40]), (0.4, [0.50, 0.74, 0.90])], e);
    let glow = key(&[(-0.22, [0.0, 0.0, 0.0]), (-0.05, [0.75, 0.20, 0.08]), (0.05, [1.55, 0.62, 0.20]), (0.3, [0.85, 0.62, 0.36]), (0.7, [0.55, 0.50, 0.38])], e);
    let amb = key(&[(-0.25, [0.030, 0.045, 0.095]), (-0.05, [0.11, 0.12, 0.23]), (0.06, [0.34, 0.33, 0.42]), (0.35, [0.46, 0.60, 0.82])], e);
    let night = smooth(0.02, -0.22, e);
    let m = moon(time);
    let full = 0.5 - 0.5 * (m * std::f32::consts::TAU).cos();
    let (light, light_col) = if e > -0.035 {
        let c = key(&[(-0.03, [0.0, 0.0, 0.0]), (0.04, [1.5, 0.52, 0.18]), (0.16, [2.5, 1.45, 0.78]), (0.45, [2.72, 2.30, 1.74])], e);
        (sun, c)
    } else {
        (-sun, Vec3::new(0.085, 0.125, 0.22) * smooth(-0.04, -0.2, e) * (0.35 + 0.9 * full))
    };
    // jamais rasante au point d'étirer les ombres à l'infini
    let light = Vec3::new(light.x, light.y.max(0.07), light.z).normalize();
    let mist = smooth(0.30, 0.02, e.abs()) * 0.0024;
    Sky { sun, light, light_col, zen, hor, glow, amb: amb * lerp(1.0, 0.8 + 0.4 * full, night), night, fog: lerp(0.0011, 0.00078, smooth(0.25, 0.65, e)) + mist, clouds: 0.04, moon_phase: m, spin: a, }
}
/// Marée d'encre : (niveau en blocs, densité). Monte au crépuscule, reflue à l'aube.
pub fn ink(time: f64) -> (f32, f32) {
    let t = tod(time);
    let up = smooth(0.77, 0.90, t) + smooth(0.27, 0.19, t);
    let m = moon(time);
    let full = 0.5 - 0.5 * (m * std::f32::consts::TAU).cos();
    // marées de vive-encre à la nouvelle lune
    let top = 79.0 + 9.0 * (1.0 - full);
    (lerp(64.0, top, up.min(1.0)), up.min(1.0))
}
