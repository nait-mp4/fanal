@group(1) @binding(0) var<storage, read> quads: array<vec4u>;
@group(1) @binding(1) var<storage, read> orgs: array<vec4i>;
@group(3) @binding(0) var t_scene: texture_2d<f32>;
@group(3) @binding(1) var t_depth: texture_2d<f32>;

struct DI { @location(0) p: vec4u, @location(1) uv: vec2u, @location(2) tl: vec2u, @location(3) ax: vec2f };
struct WO {
  @builtin(position) pos: vec4f, @location(0) rel: vec3f, @location(1) uv: vec2f, @location(2) light: vec4f,
  @location(3) @interpolate(flat) tex: u32, @location(4) @interpolate(flat) nf: u32,
};
@vertex fn vs_water(v: DI, @builtin(instance_index) ii: u32) -> WO {
  var o: WO;
  o.rel = vec3f(orgs[ii].xyz - g.cam_i.xyz) - g.cam_f.xyz + vec3f(v.p.xyz) / 512.0 - 4.0;
  o.nf = v.p.w; o.tex = v.tl.x;
  let w = wpos(o.rel);
  if ((v.p.w & 256u) != 0u && fract(w.y + 0.001) > 0.1) {
    o.rel.y += (sin(w.x * 0.8 + g.cam_f.w * 1.3) + sin(w.z * 0.6 - g.cam_f.w * 1.1)) * 0.022 - 0.02;
  }
  o.pos = g.vp * vec4f(o.rel, 1.0);
  o.uv = vec2f(v.uv) / 32.0;
  o.light = unpack_light(v.tl.y);
  return o;
}
fn lin_pos(uv: vec2f, z: f32) -> vec3f {
  let p = g.ivp * vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, z, 1.0);
  return p.xyz / p.w;
}
/// Pente de la surface : houle croisée dont le lit est tordu par un bruit lent, sans grille apparente.
fn waves(p: vec2f, t: f32, dist: f32) -> vec2f {
  let q = p + 2.6 * vec2f(vnoise(p * 0.11 + t * 0.03), vnoise(p * 0.11 + 37.0 - t * 0.03)) + 0.7 * vec2f(vnoise(p * 0.47 - t * 0.09), vnoise(p * 0.47 + 71.0 + t * 0.08));
  var s = vec2f(0.0);
  var f = 0.42; var a = 0.7;
  for (var i = 0; i < 9; i++) {
    a += 2.399;
    let d = vec2f(cos(a), sin(a));
    let far = 1.0 - smoothstep(26.0 / f, 90.0 / f, dist);
    if (far > 0.0) { s += d * cos(dot(d, q) * f - t * sqrt(f) * 1.7) * 0.30 * far * (0.75 + 0.5 * sin(dot(d.yx, p) * f * 0.23 + a)); }
    f *= 1.46;
  }
  return s;
}
@fragment fn fs_water(i: WO, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let size = g.misc.xy;
  let uv = i.pos.xy / size;
  let zs = textureLoad(t_depth, vec2i(i.pos.xy), 0).r;
  if (zs > i.pos.z) { discard; }
  let v = normalize(i.rel);
  let gn = NRM[i.nf & 15u];
  if (i.tex != 5u) {
    // verre et glace
    let a = textureSampleGrad(t_alb, s_lin, sharp(i.uv), i.tex, dpdx(i.uv), dpdy(i.uv));
    let bg = textureSampleLevel(t_scene, s_clamp, uv + (a.rg - 0.7) * 0.01, 0.0).rgb;
    var m: Mat;
    m.alb = a.rgb; m.n = gn; m.light = i.light; m.ao = 1.0; m.emi = 0.0; m.gloss = 0.9; m.leaf = 0.0;
    let lit = shade(m, i.rel, gn);
    let fr = 0.05 + 0.6 * pow(1.0 - abs(dot(v, gn)), 4.0);
    let vit = i.tex >= 129u && i.tex <= 131u;
    let c = mix(bg * mix(vec3f(1.0), a.rgb * select(1.0, 1.25, vit), select(0.35, 0.92, vit)), lit, select(a.a * a.a, max(a.a * a.a, 0.16), vit));
    return vec4f(mix(c, fog_apply(sky_base(reflect(v, gn)) * i.light.w * i.light.w, i.rel), fr * (1.0 - a.a * 0.6)), 1.0);
  }
  let wp = wpos(i.rel);
  var n = gn;
  let dist = length(i.rel);
  if (gn.y > 0.5) {
    let w = waves(wp.xz, g.cam_f.w, dist) * mix(0.17, 0.09, smoothstep(10.0, 160.0, dist));
    n = normalize(vec3f(-w.x, 1.0, -w.y));
  } else {
    let w = waves(vec2f(wp.x + wp.z, wp.y + g.cam_f.w * 2.2), g.cam_f.w, dist) * 0.2;
    n = normalize(gn + vec3f(w.x, 0.0, w.x));
  }
  let under = g.misc.z > 0.5;
  if (under) { n = -n; }
  // réfraction, sans aspirer ce qui est devant l'eau
  let bend = n.xz * 0.06 / (1.0 + dist * 0.12);
  var ruv = clamp(uv + bend, vec2f(0.001), vec2f(0.999));
  var rz = textureLoad(t_depth, vec2i(ruv * size), 0).r;
  if (rz > i.pos.z) { ruv = uv; rz = zs; }
  let bottom = lin_pos(ruv, max(rz, 1e-6));
  let thick = select(length(bottom - i.rel), 60.0, rz < 1e-6);
  var refr = textureSampleLevel(t_scene, s_clamp, ruv, 0.0).rgb;
  let sl = i.light.w * i.light.w;
  let lamp = i.light.rgb * i.light.rgb;
  let body = (g.amb.rgb * 0.8 + g.sun_col.rgb * 0.30) * sl + lamp * 0.5 + g.lantern_col.rgb * lantern_at(i.rel, n, 0.5);
  if (!under) {
    let ab = exp(-thick * vec3f(0.34, 0.105, 0.075));
    refr = refr * ab + vec3f(0.010, 0.105, 0.125) * body * (1.0 - exp(-thick * 0.14));
  }
  // réflexion : marche dans l'écran, sinon le ciel
  var r = reflect(v, n);
  if (!under) { r.y = abs(r.y); }
  var refl = sky_base(r) * mix(0.12, 1.0, sl);
  if (!under && gn.y > 0.5) {
    let sd = max(dot(r, g.sun.xyz), 0.0);
    refl += g.sun_col.rgb * (pow(sd, 900.0) * 26.0 + pow(sd, 90.0) * 0.5) * shadow(i.rel, gn, i.light.w);
    var st = 0.6; var p = i.rel;
    let jit = hash21(i.pos.xy);
    for (var k = 0; k < 22; k++) {
      p += r * st * (0.7 + 0.6 * jit);
      st *= 1.22;
      let c = g.vp * vec4f(p, 1.0);
      if (c.w <= 0.05) { break; }
      let q = c.xyz / c.w;
      let su = vec2f(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
      if (any(su < vec2f(0.0)) || any(su > vec2f(1.0))) { break; }
      let z = textureLoad(t_depth, vec2i(su * size), 0).r;
      if (z > q.z) {
        let hit = lin_pos(su, z);
        if (length(p) - length(hit) < st * 2.2 + 0.6) {
          let e = smoothstep(0.0, 0.08, min(min(su.x, 1.0 - su.x), min(su.y, 1.0 - su.y)));
          refl = mix(refl, textureSampleLevel(t_scene, s_clamp, su, 0.0).rgb, e);
        }
        break;
      }
    }
  }
  let ct = max(dot(-v, n), 0.0);
  var fr = 0.025 + 0.975 * pow(1.0 - ct, 5.0);
  if (under) { fr = smoothstep(0.75, 0.55, ct); refl = sea_col(r); }
  var c = mix(refr, refl, clamp(fr, 0.0, 1.0));
  // écume au bord et sur les chutes
  if (!under) {
    let f = fbm(wp.xz * 2.3 + vec2f(g.cam_f.w * 0.25, 0.0));
    var foam = smoothstep(0.75, 0.0, thick + f * 0.55 + 0.18 * sin(g.cam_f.w * 1.2 + wp.x * 0.3 + wp.z * 0.4)) * 0.75;
    if (gn.y < 0.5) { foam = 0.25 + 0.4 * smoothstep(0.45, 0.6, fbm(vec2f((wp.x + wp.z) * 3.0, wp.y * 0.6 + g.cam_f.w * 2.5))); }
    c = mix(c, vec3f(0.85, 0.93, 0.95) * (body * 1.15), foam);
  }
  return vec4f(fog_apply(c, i.rel), 1.0);
}
