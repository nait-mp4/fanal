@group(2) @binding(0) var t_sh: texture_depth_2d_array;
@group(2) @binding(1) var s_cmp: sampler_comparison;
@group(2) @binding(2) var t_vit: texture_2d_array<f32>;

/// Couleur prise par le soleil à travers les vitraux.
fn vitrail(rel: vec3f) -> vec3f {
  let d = length(rel);
  if (d > g.casc_d.y) { return vec3f(1.0); }
  let c = select(0, 1, d > g.casc_d.x);
  let p = g.casc[c] * vec4f(rel, 1.0);
  let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
  if (any(uv < vec2f(0.002)) || any(uv > vec2f(0.998))) { return vec3f(1.0); }
  // le plus sombre des quatre voisins : pas de liseré blanc entre le verre et le mur
  let e = 0.9 / 1024.0;
  var t = textureSampleLevel(t_vit, s_clamp, uv + vec2f(e, e), c, 0.0);
  t = min(t, textureSampleLevel(t_vit, s_clamp, uv + vec2f(-e, e), c, 0.0));
  t = min(t, textureSampleLevel(t_vit, s_clamp, uv + vec2f(e, -e), c, 0.0));
  t = min(t, textureSampleLevel(t_vit, s_clamp, uv + vec2f(-e, -e), c, 0.0));
  return select(vec3f(1.0), t.rgb, p.z > t.a + 0.0008);
}

fn shadow(rel: vec3f, n: vec3f, sky: f32) -> f32 {
  let d = length(rel);
  let far = smoothstep(0.62, 0.95, sky);
  if (d > g.casc_d.z) { return far; }
  var c = 0;
  if (d > g.casc_d.x) { c = 1; }
  if (d > g.casc_d.y) { c = 2; }
  let bias = array<f32, 3>(0.035, 0.09, 0.3);
  let p = g.casc[c] * vec4f(rel + n * bias[c], 1.0);
  let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
  if (any(uv < vec2f(0.002)) || any(uv > vec2f(0.998))) { return far; }
  let t = 1.0 / 2048.0;
  var s = 0.0;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      s += textureSampleCompareLevel(t_sh, s_cmp, uv + vec2f(f32(x), f32(y)) * t, c, p.z - 0.0004);
    }
  }
  s /= 9.0;
  return mix(s, far, smoothstep(g.casc_d.z * 0.85, g.casc_d.z, d));
}
fn lantern_at(rel: vec3f, n: vec3f, wrap: f32) -> f32 {
  let v = g.lantern.xyz - rel;
  let d = length(v);
  let r = g.lantern.w;
  if (r < 0.1 || d > r) { return 0.0; }
  let k = 1.0 - d / r;
  return k * k * mix(0.35 + 0.65 * max(dot(n, v / max(d, 0.01)), 0.0), 1.0, wrap);
}
/// Lueur des bêtes qui portent de la lumière.
fn betes_at(rel: vec3f, n: vec3f, wrap: f32) -> f32 {
  var s = 0.0;
  for (var i = 0; i < 2; i++) {
    let b = g.betes[i];
    let v = b.xyz - rel;
    let d = length(v);
    if (b.w < 0.1 || d > b.w) { continue; }
    let k = 1.0 - d / b.w;
    s += k * k * mix(0.35 + 0.65 * max(dot(n, v / max(d, 0.01)), 0.0), 1.0, wrap);
  }
  return s;
}
struct Mat { alb: vec3f, n: vec3f, light: vec4f, ao: f32, emi: f32, gloss: f32, leaf: f32 };
fn shade(m0: Mat, rel: vec3f, gn: vec3f) -> vec3f {
  var m = m0;
  let v = -normalize(rel);
  let l = g.sun.xyz;
  let wp = wpos(rel);
  // sous l'eau, la profondeur a déjà mangé la lumière du ciel : on la rend, teintée plus bas
  let uw = g.misc.z > 0.5 && wp.y < 72.95;
  let skyw = select(m.light.w, min(m.light.w + max(72.9 - wp.y, 0.0) / 15.0 * step(0.01, m.light.w + step(38.0, wp.y)), 1.0), uw);
  // neige fraîche : elle gagne par plaques les faces tournées vers le ciel
  if (g.extra.w > 0.01 && gn.y > 0.35) {
    let q = floor(wp.xz * 16.0 + 0.01) / 16.0;
    let sn = smoothstep(0.0, 0.10, g.extra.w * 1.25 - 0.62 * fbm(q * 0.55) - 0.40 * vnoise(q * 5.0)) * smoothstep(0.78, 0.95, m.light.w) * step(1.6, length(rel));
    m.alb = mix(m.alb, vec3f(0.62, 0.68, 0.79) * (0.93 + 0.10 * vnoise(q * 16.0)), sn);
    m.gloss = mix(m.gloss, 0.25, sn);
    m.leaf *= 1.0 - sn;
  }
  // sol mouillé : plus sombre, luisant, avec des flaques
  let soak = g.wx.z * smoothstep(0.72, 0.95, m.light.w) * (1.0 - m.leaf);
  var pud = 0.0;
  if (soak > 0.01) {
    pud = soak * step(0.9, gn.y) * smoothstep(0.50, 0.60, fbm(wp.xz * 0.42));
    m.alb *= 1.0 - 0.34 * soak;
    m.gloss = max(m.gloss, 0.62 * soak);
    m.n = normalize(mix(m.n, gn, pud * 0.9));
  }
  var nl = max(dot(m.n, l), 0.0);
  let geo = step(0.0, dot(gn, l));
  nl = mix(nl * geo, 0.55 + 0.3 * abs(dot(m.n, l)), m.leaf);
  var sun = vec3f(0.0);
  if (g.sun_col.r + g.sun_col.b > 0.001 && nl > 0.0 && skyw > 0.0) {
    let sh = shadow(rel, gn * (1.0 - m.leaf), skyw) * (1.0 - 0.62 * cloud(wp.xz + l.xz / max(l.y, 0.12) * (190.0 - wp.y)));
    sun = g.sun_col.rgb * sh * vitrail(rel + gn * 0.03);
    // lumière traversant les feuilles à contre-jour
    let back = pow(max(dot(-v, l), 0.0), 4.0) * m.leaf;
    let h = normalize(l + v);
    let sp = pow(max(dot(m.n, h), 0.0), 8.0 + 90.0 * m.gloss) * m.gloss * m.gloss * 1.6;
    sun = sun * (nl + back * 0.9 + sp * nl);
  }
  if (g.misc.z > 0.5 && wp.y < 72.95) {
    let dw = max(72.9 - wp.y, 0.0);
    sun *= exp(-dw * vec3f(0.060, 0.022, 0.018)) * (0.42 + 2.5 * caustic(wp.xz + l.xz / max(l.y, 0.2) * dw, g.cam_f.w) * exp(-dw * 0.03));
  }
  // ambiance : ciel au-dessus, rebond chaud du sol en dessous
  let s = skyw;
  let sk = s * s * (0.35 + 0.65 * s);
  let hemi = 0.5 + 0.5 * m.n.y;
  let amb = mix(g.amb.rgb * vec3f(0.62, 0.56, 0.50), g.amb.rgb, hemi) * (0.86 + 0.14 * abs(m.n.x));
  let ao = mix(1.0, m.ao, 0.9);
  var c = amb * sk * ao + vec3f(0.010, 0.012, 0.018) * ao;
  if (g.misc.z > 0.5) { c += vec3f(0.010, 0.045, 0.060) * g.amb.rgb * ao; }
  let b = m.light.rgb;
  let lamp = b * b * (0.45 + 0.75 * b) * vec3f(1.5, 1.32, 1.2);
  c += lamp * mix(ao, 1.0, 0.4);
  c += g.lantern_col.rgb * lantern_at(rel, m.n, m.leaf) * mix(ao, 1.0, 0.3);
  c += vec3f(1.55, 1.02, 0.50) * betes_at(rel, m.n, m.leaf) * mix(ao, 1.0, 0.3);
  // éclaircissement léger au ras de l'horizon : détache les arêtes
  let rim = pow(1.0 - max(dot(gn, v), 0.0), 4.0) * 0.10 * sk * (1.0 - m.leaf);
  var o = m.alb * (c + sun) + g.amb.rgb * rim + m.alb * m.emi * 2.2;
  if (pud > 0.01) {
    // ronds des gouttes dans les flaques
    let cell = floor(wp.xz * 3.0); let f = fract(wp.xz * 3.0) - 0.5;
    let ph = fract(g.cam_f.w * 1.3 + hash21(cell));
    let ring = smoothstep(0.07, 0.0, abs(length(f) - ph * 0.5)) * (1.0 - ph) * g.wx.x;
    var r = reflect(-v, normalize(gn + vec3f(f.x, 0.0, f.y) * ring * 0.8));
    r.y = abs(r.y);
    let fr = 0.06 + 0.94 * pow(1.0 - max(dot(gn, v), 0.0), 4.0);
    o = mix(o, sky_base(r) * sk, clamp(fr * pud, 0.0, 0.85));
  }
  return o;
}
