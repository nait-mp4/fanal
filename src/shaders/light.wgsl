@group(2) @binding(0) var t_sh: texture_depth_2d_array;
@group(2) @binding(1) var s_cmp: sampler_comparison;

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
struct Mat { alb: vec3f, n: vec3f, light: vec4f, ao: f32, emi: f32, gloss: f32, leaf: f32 };
fn shade(m: Mat, rel: vec3f, gn: vec3f) -> vec3f {
  let v = -normalize(rel);
  let l = g.sun.xyz;
  let wp = wpos(rel);
  var nl = max(dot(m.n, l), 0.0);
  let geo = step(0.0, dot(gn, l));
  nl = mix(nl * geo, 0.55 + 0.3 * abs(dot(m.n, l)), m.leaf);
  var sun = vec3f(0.0);
  if (g.sun_col.r + g.sun_col.b > 0.001 && nl > 0.0 && m.light.w > 0.0) {
    let sh = shadow(rel, gn * (1.0 - m.leaf), m.light.w) * (1.0 - 0.62 * cloud(wp.xz + l.xz / max(l.y, 0.12) * (190.0 - wp.y)));
    sun = g.sun_col.rgb * sh;
    // lumière traversant les feuilles à contre-jour
    let back = pow(max(dot(-v, l), 0.0), 4.0) * m.leaf;
    let h = normalize(l + v);
    let sp = pow(max(dot(m.n, h), 0.0), 8.0 + 90.0 * m.gloss) * m.gloss * m.gloss * 1.6;
    sun = sun * (nl + back * 0.9 + sp * nl);
  }
  // ambiance : ciel au-dessus, rebond chaud du sol en dessous
  let s = m.light.w;
  let sk = s * s * (0.35 + 0.65 * s);
  let hemi = 0.5 + 0.5 * m.n.y;
  let amb = mix(g.amb.rgb * vec3f(0.62, 0.56, 0.50), g.amb.rgb, hemi) * (0.86 + 0.14 * abs(m.n.x));
  let ao = mix(1.0, m.ao, 0.9);
  var c = amb * sk * ao + vec3f(0.010, 0.012, 0.018) * ao;
  let b = m.light.rgb;
  let lamp = b * b * (0.45 + 0.75 * b) * vec3f(1.5, 1.32, 1.2);
  c += lamp * mix(ao, 1.0, 0.4);
  c += g.lantern_col.rgb * lantern_at(rel, m.n, m.leaf) * mix(ao, 1.0, 0.3);
  // éclaircissement léger au ras de l'horizon : détache les arêtes
  let rim = pow(1.0 - max(dot(gn, v), 0.0), 4.0) * 0.10 * sk * (1.0 - m.leaf);
  return m.alb * (c + sun) + g.amb.rgb * rim + m.alb * m.emi * 2.2;
}
