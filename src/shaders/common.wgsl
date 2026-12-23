struct Globals {
  vp: mat4x4f, ivp: mat4x4f,
  cam_i: vec4i, cam_f: vec4f,          // w = temps
  sun: vec4f, sun_col: vec4f,          // direction de l'astre éclairant ; w = jour
  zen: vec4f, hor: vec4f, glow: vec4f, // couleurs du ciel ; glow.w = nuit
  amb: vec4f, fog: vec4f,              // fog.w = densité
  casc: array<mat4x4f, 3>, casc_d: vec4f,
  lantern: vec4f, lantern_col: vec4f,  // position relative caméra, rayon
  misc: vec4f,                         // largeur, hauteur, sous l'eau, exposition
  ink: vec4f,                          // niveau relatif, densité, exposition au ciel, phase
  moon: vec4f, sund: vec4f, extra: vec4f, // extra: rayon chargé, dégâts, nuages, visée
  lamps: array<vec4f, 16>,
  beacons: array<vec4f, 4>,           // phares allumés : position relative du foyer, force
  wx: vec4f,                          // pluie, neige, sol mouillé, arc-en-ciel
  betes: array<vec4f, 2>,             // bêtes lumineuses : position relative caméra, rayon
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var t_alb: texture_2d_array<f32>;
@group(0) @binding(2) var t_nrm: texture_2d_array<f32>;
@group(0) @binding(3) var s_lin: sampler;
@group(0) @binding(4) var t_tint: texture_2d<f32>;
@group(0) @binding(5) var s_clamp: sampler;

fn hash21(p: vec2f) -> f32 {
  var q = fract(p * vec2f(0.1031, 0.1030));
  q += dot(q, q.yx + 33.33);
  return fract((q.x + q.y) * q.x);
}
fn hash31(p3: vec3f) -> f32 {
  var p = fract(p3 * 0.1031);
  p += dot(p, p.zyx + 31.32);
  return fract((p.x + p.y) * p.z);
}
fn vnoise(p: vec2f) -> f32 {
  let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash21(i), hash21(i + vec2f(1, 0)), u.x), mix(hash21(i + vec2f(0, 1)), hash21(i + vec2f(1, 1)), u.x), u.y);
}
fn vnoise3(p: vec3f) -> f32 {
  let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(mix(hash31(i), hash31(i + vec3f(1, 0, 0)), u.x), mix(hash31(i + vec3f(0, 1, 0)), hash31(i + vec3f(1, 1, 0)), u.x), u.y),
    mix(mix(hash31(i + vec3f(0, 0, 1)), hash31(i + vec3f(1, 0, 1)), u.x), mix(hash31(i + vec3f(0, 1, 1)), hash31(i + vec3f(1, 1, 1)), u.x), u.y), u.z);
}
fn fbm(p0: vec2f) -> f32 {
  var p = p0; var a = 0.5; var s = 0.0;
  for (var i = 0; i < 4; i++) { s += a * vnoise(p); p = p * 2.03 + vec2f(13.1, 7.7); a *= 0.5; }
  return s;
}
// Position monde repliée (les bruits restent précis loin de l'origine).
fn wpos(rel: vec3f) -> vec3f { return rel + g.cam_f.xyz + vec3f(g.cam_i.xyz & vec3i(8191)); }

fn cloud(p: vec2f) -> f32 {
  let q = p * 0.0021 + vec2f(g.cam_f.w * 0.0035, g.cam_f.w * 0.0012);
  let n = fbm(q * 2.0) + 0.35 * fbm(q * 7.0 + 3.0) - 0.17;
  return smoothstep(0.50 - g.extra.z, 0.74 - g.extra.z, n);
}
// Dégradé atmosphérique sans astres : sert aussi de couleur au brouillard.
fn sky_base(d: vec3f) -> vec3f {
  let h = max(d.y, 0.0);
  let k = pow(1.0 - h, 3.2);
  var c = mix(g.zen.rgb, g.hor.rgb, k);
  let s = max(dot(d, g.sund.xyz), 0.0);
  c += g.glow.rgb * (0.55 * pow(s, 5.0) * (0.35 + 0.65 * k) + 0.6 * pow(s, 42.0));
  // bande d'ombre opposée au soleil au crépuscule
  return c * (1.0 - 0.25 * smoothstep(0.0, -0.25, d.y));
}
/// Réseau de lumière dansant sur les fonds.
fn caustic(p: vec2f, t: f32) -> f32 {
  let a = vnoise(p * 0.75 + vec2f(t * 0.35, t * 0.22) + vnoise(p * 0.5 - t * 0.2) * 1.6);
  let b = vnoise(p * 0.75 * vec2f(-1.0, 1.0) + vec2f(-t * 0.28, t * 0.31) + 9.0 + vnoise(p * 0.6 + t * 0.17) * 1.6);
  let r = 1.0 - abs(a - b) * 3.2;
  return pow(max(r, 0.0), 5.0);
}
/// Couleur de l'eau au loin, plus sombre vers le fond.
fn sea_col(d: vec3f) -> vec3f {
  let dep = clamp(72.9 - f32(g.cam_i.y) - g.cam_f.y, 0.0, 60.0);
  let up = 0.5 + 0.5 * d.y;
  return (g.amb.rgb * 0.9 + g.sun_col.rgb * 0.22) * mix(vec3f(0.004, 0.034, 0.070), vec3f(0.030, 0.230, 0.260), up * up * up + 0.06) * exp(-dep * 0.022);
}
fn fog_apply(c: vec3f, rel: vec3f) -> vec3f {
  let dist = length(rel);
  let d = rel / max(dist, 0.001);
  if (g.misc.z > 0.5) { return c * exp(-dist * vec3f(0.048, 0.017, 0.013)) + sea_col(d) * (1.0 - exp(-dist * 0.024)); }
  let y0 = f32(g.cam_i.y) + g.cam_f.y - 72.0;
  // brume plus dense en bas : intégrale analytique
  let k = 0.018;
  let dy = d.y * k;
  var hz = exp(-max(y0, -20.0) * k);
  if (abs(dy) > 1e-4) { hz *= (1.0 - exp(-clamp(dist * dy, -30.0, 30.0))) / dy; } else { hz *= dist; }
  let f = 1.0 - exp(-g.fog.w * max(hz, 0.0));
  let dd = normalize(vec3f(d.x, max(d.y, 0.02), d.z));
  // sous terre, la brume n'a pas de ciel à refléter : elle s'éteint avec la distance
  let cave = vec3f(0.0085, 0.0165, 0.0235) + vec3f(0.006, 0.014, 0.016) * smoothstep(0.3, -0.6, d.y);
  let fc = mix(cave, sky_base(dd) * g.fog.rgb, g.ink.z);
  return mix(c, fc, clamp(max(f, (1.0 - exp(-max(dist - 6.0, 0.0) * 0.017)) * (1.0 - g.ink.z)), 0.0, 1.0));
}
const NRM = array<vec3f, 16>(
  vec3f(1, 0, 0), vec3f(-1, 0, 0), vec3f(0, 1, 0), vec3f(0, -1, 0), vec3f(0, 0, 1), vec3f(0, 0, -1), vec3f(0.7071, 0, 0.7071), vec3f(0.7071, 0, -0.7071),
  vec3f(0, 0.7071, 0.7071), vec3f(-0.7071, 0.7071, 0), vec3f(0, 0.7071, -0.7071), vec3f(0.7071, 0.7071, 0),
  vec3f(0, -0.7071, 0.7071), vec3f(-0.7071, -0.7071, 0), vec3f(0, -0.7071, -0.7071), vec3f(0.7071, -0.7071, 0));

// Texels nets mais sans crénelage, compatibles avec l'anisotropie.
fn sharp(uv: vec2f) -> vec2f {
  let p = uv * 32.0;
  let w = clamp(fwidth(p), vec2f(0.0001), vec2f(1.0));
  let i = floor(p) + 0.5; let f = fract(p) - 0.5;
  // rampe d'un pixel écran à la frontière entre deux texels
  let e = sign(f) * max(abs(f) - (0.5 - 0.5 * w), vec2f(0.0)) / w;
  return (i + e) / 32.0;
}
fn unpack_light(l: u32) -> vec4f { // rgb bloc, w ciel
  return vec4f(f32(l >> 8u & 15u), f32(l >> 4u & 15u), f32(l & 15u), f32(l >> 12u & 15u)) / 15.0;
}
