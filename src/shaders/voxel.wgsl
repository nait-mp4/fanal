@group(1) @binding(0) var<storage, read> quads: array<vec4u>;
@group(1) @binding(1) var<storage, read> orgs: array<vec4i>;

struct VO {
  @builtin(position) pos: vec4f,
  @location(0) rel: vec3f,
  @location(1) uv: vec2f,
  @location(2) light: vec4f,
  @location(3) ao: f32,
  @location(4) @interpolate(flat) tex: u32,
  @location(5) @interpolate(flat) face: u32, // normale | drapeaux<<4
  @location(6) @interpolate(flat) cen: vec3f,
  @location(7) @interpolate(flat) lim: vec2f, // bornes verticales de la texture sur la face
};

fn origin(ii: u32) -> vec3f { return vec3f(orgs[ii].xyz - g.cam_i.xyz) - g.cam_f.xyz; }

fn quad(vi: u32, ii: u32) -> VO {
  let q = quads[vi >> 2u];
  var k = vi & 3u;
  let face = q.x >> 15u & 7u;
  if ((q.x >> 28u & 1u) == 1u) { k = (k + 1u) & 3u; }
  let rev = face == 0u || face == 2u || face == 5u;
  if (rev) { k = (4u - k) & 3u; }
  let w = f32((q.x >> 18u & 31u) + 1u);
  let h = f32((q.x >> 23u & 31u) + 1u);
  // débord infime : évite les fissures aux jonctions en T
  let ca = select(-0.0012, w + 0.0012, k == 1u || k == 2u);
  let cb = select(-0.0012, h + 0.0012, k >= 2u);
  var p = vec3f(f32(q.x & 31u), f32(q.x >> 5u & 31u), f32(q.x >> 10u & 31u));
  var uv: vec2f;
  let n = NRM[face];
  let c0 = p;
  switch face {
    case 0u, 1u: { p += vec3f(0.0, cb, ca); uv = vec2f(select(ca, -ca, face == 0u), -cb); }
    case 2u, 3u: { p += vec3f(ca, 0.0, cb); uv = vec2f(ca, select(-cb, cb, face == 2u)); }
    default: { p += vec3f(ca, cb, 0.0); uv = vec2f(select(ca, -ca, face == 5u), -cb); }
  }
  p += max(n, vec3f(0.0));
  var o: VO;
  let org = origin(ii);
  o.rel = org + p;
  o.pos = g.vp * vec4f(o.rel, 1.0);
  o.uv = uv;
  let l = select(q.z, q.w, k >= 2u) >> ((k & 1u) * 16u) & 0xFFFFu;
  o.light = unpack_light(l);
  let a = f32(q.y >> (10u + k * 2u) & 3u);
  o.ao = 0.40 + 0.20 * a;
  o.tex = q.y & 1023u;
  o.face = face | (q.y >> 18u & 3u) << 4u;
  o.cen = org + c0 + 0.5;
  o.lim = select(vec2f(-h, 0.0), vec2f(-1e4, 1e4), face == 2u || face == 3u);
  return o;
}
@vertex fn vs_quad(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VO { return quad(vi, ii); }

fn wind(wp: vec3f, k: f32) -> vec3f {
  let t = g.cam_f.w;
  let gust = 0.55 + 0.45 * sin(t * 0.6 + wp.x * 0.05 + wp.z * 0.07);
  return vec3f(sin(t * 1.9 + wp.x * 0.7 + wp.y * 0.35), 0.25 * sin(t * 2.3 + wp.z * 0.8), cos(t * 1.6 + wp.z * 0.6 + wp.x * 0.2)) * k * gust;
}
struct DI { @location(0) p: vec4u, @location(1) uv: vec2u, @location(2) tl: vec2u, @location(3) ax: vec2f };
fn detail(v: DI, ii: u32) -> VO {
  var o: VO;
  let org = origin(ii);
  var p = vec3f(v.p.xyz) / 512.0 - 4.0;
  let sway = v.p.w >> 4u & 3u;
  o.rel = org + p;
  if (sway > 0u) { o.rel += wind(wpos(o.rel), select(0.045, 0.075, sway == 1u)); }
  if (sway == 1u) {
    // les herbes se couchent et s'écartent autour du promeneur
    let feet = o.rel + vec3f(0.0, 1.62, 0.0);
    let r = length(feet.xz);
    let k = smoothstep(1.75, 0.45, r) * smoothstep(1.9, 1.2, abs(feet.y - 0.4));
    o.rel.y -= k * 0.74;
    let away = feet.xz / max(r, 0.05) * k * 0.42;
    o.rel.x += away.x; o.rel.z += away.y;
  }
  o.pos = g.vp * vec4f(o.rel, 1.0);
  o.uv = vec2f(v.uv) / 32.0;
  o.light = unpack_light(v.tl.y);
  o.ao = v.ax.x;
  o.tex = v.tl.x;
  o.face = v.p.w & 15u | (v.p.w >> 6u & 7u) << 4u;
  o.cen = vec3f(0.0);
  o.lim = vec2f(-1e4, 1e4);
  return o;
}

@vertex fn vs_detail(v: DI, @builtin(instance_index) ii: u32) -> VO { return detail(v, ii); }

fn perturb(n: vec3f, m: vec2f) -> vec3f {
  let t = (m - 0.5) * 2.0;
  if (abs(n.y) > 0.9) { return normalize(n + vec3f(t.x, 0.0, t.y)); }
  if (abs(n.x) > 0.9) { return normalize(n + vec3f(0.0, -t.y, -t.x * n.x)); }
  if (abs(n.z) > 0.9) { return normalize(n + vec3f(t.x * n.z, -t.y, 0.0)); }
  return n;
}
fn tint_at(rel: vec3f) -> vec3f {
  let w = rel.xz + g.cam_f.xz + vec2f(g.cam_i.xz & vec2i(1023));
  let c = textureSampleLevel(t_tint, s_lin, w / 1024.0, 0.0).rgb;
  let q = wpos(rel);
  // grandes nappes de couleur : casse la répétition
  let n = fbm(q.xz * 0.035);
  return c * (0.80 + 0.42 * n);
}
fn surface(i: VO, front: bool, cut: bool) -> vec3f {
  let dx = dpdx(i.uv); let dy = dpdy(i.uv);
  // le bas d'un flanc d'herbe ne doit pas reboucler sur son haut
  let bord = clamp(0.5 * max(abs(dx.y), abs(dy.y)), 0.5 / 32.0, 0.45);
  var uv = sharp(i.uv);
  uv.y = clamp(uv.y, i.lim.x + bord, i.lim.y - bord);
  if (cut && i.lim.y > 1.0 && uv.y > -0.2 && uv.y < 1.2) { uv.y = clamp(uv.y, bord, 1.0 - bord); }
  let a = textureSampleGrad(t_alb, s_lin, uv, i.tex, dx, dy);
  let b = textureSampleGrad(t_nrm, s_lin, uv, i.tex, dx, dy);
  let gn0 = NRM[i.face & 15u];
  var m: Mat;
  m.alb = a.rgb;
  let fl = i.face >> 4u;
  let tint = (fl & 1u) == 1u;
  var leaf = 0.0;
  if (cut) {
    if (a.a < 0.5) { discard; }
    if ((fl & 2u) != 0u) {
      leaf = 1.0;
      // tout contre l'œil, elles s'effacent grain par grain
      let d = length(i.rel);
      if (d < 0.75 && all(i.cen == vec3f(0.0))) {
        let q = floor(i.uv * 32.0);
        if (hash21(q + f32(i.tex) * 7.0) > smoothstep(0.45, 0.75, d)) { discard; }
      }
    }
  }
  if (tint) {
    let k = select(a.a, 1.0, cut);
    m.alb = mix(m.alb, m.alb * tint_at(i.rel), k);
  } else if (!cut) {
    let q = wpos(i.rel);
    m.alb *= 0.90 + 0.2 * vnoise3(q * 0.21);
  }
  m.n = perturb(gn0, b.xy);
  if (i.tex == 132u) {
    // miroir : il renvoie le ciel, ou l'ombre du lieu
    let v = normalize(i.rel);
    let mn = gn0 * -sign(dot(gn0, v));
    let e = min(min(fract(i.uv.x), 1.0 - fract(i.uv.x)), min(fract(i.uv.y), 1.0 - fract(i.uv.y)));
    if (e > 0.094) {
      let r = reflect(v, mn);
      let w = i.light.w * i.light.w;
      let gr = mix(vec3f(0.05, 0.06, 0.07), (g.amb.rgb * 0.6 + g.sun_col.rgb * 0.4) * vec3f(0.16, 0.22, 0.10), w);
      let c = mix(gr, sky_base(normalize(vec3f(r.x, abs(r.y) + 0.02, r.z))) * w + vec3f(0.03), smoothstep(-0.16, 0.03, r.y + 0.05 * (fbm(r.xz * 9.0) - 0.5))) + i.light.rgb * i.light.rgb * 0.22;
      return fog_apply(c * (0.62 + 0.42 * a.g) + a.rgb * a.rgb * g.amb.rgb * 0.05 * w, i.rel);
    }
    m.n = mn;
  }
  m.light = i.light;
  m.ao = i.ao;
  m.emi = b.z;
  m.gloss = b.w;
  m.leaf = leaf;
  return fog_apply(shade(m, i.rel, gn0), i.rel);
}
@fragment fn fs_opaque(i: VO) -> @location(0) vec4f { return vec4f(surface(i, true, false), 1.0); }
@fragment fn fs_cut(i: VO, @builtin(front_facing) f: bool) -> @location(0) vec4f { return vec4f(surface(i, f, true), 1.0); }

// --- blocs de phase : la matière se compose ou se défait selon la lumière reçue
fn presence(i: VO) -> f32 {
  var l = max(i.light.r, max(i.light.g, i.light.b)) * 15.0;
  let d = distance(i.cen, g.lantern.xyz);
  if (g.lantern.w > 0.1) { l = max(l, 13.0 * (1.0 - d / g.lantern.w) + 1.5); }
  let k = smoothstep(4.2, 5.4, l);
  return select(1.0 - k, k, (i.face >> 4u & 1u) == 1u);
}
@fragment fn fs_phase(i: VO, @builtin(front_facing) f: bool) -> @location(0) vec4f {
  let pr = presence(i);
  // le drapeau de teinte distingue ici voile et ombre : il ne doit pas colorer la matière
  var j = i;
  j.face = i.face & 0xFFFFFFEFu;
  let q = floor((i.rel + g.cam_f.xyz + vec3f(g.cam_i.xyz & vec3i(255))) * 16.0 + 0.01);
  let n = hash31(q);
  let e = min(fract(i.uv), 1.0 - fract(i.uv));
  let edge = min(e.x, e.y);
  let isv = (i.face >> 4u & 1u) == 1u;
  let col = select(vec3f(0.55, 0.42, 1.0), vec3f(1.0, 0.76, 0.36), isv);
  if (pr < 0.02) {
    // absent : seul un liseré de poussière trahit le bloc
    let tw = 0.5 + 0.5 * sin(g.cam_f.w * 1.7 + n * 40.0);
    if (edge > 0.04 || n > 0.42 || i.pos.w < 0.0) { discard; }
    return vec4f(fog_apply(col * (0.05 + 0.30 * tw), i.rel), 1.0);
  }
  if (n > pr * 1.02) { discard; }
  let lum = smoothstep(0.35, 0.0, pr - n) * (1.0 - smoothstep(0.96, 1.0, pr));
  return vec4f(surface(j, f, false) + col * lum * 2.5, 1.0);
}

// --- carte d'ombre
struct SC { m: mat4x4f };
@group(2) @binding(0) var<uniform> sc: SC;
struct SO { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) tex: u32, @location(2) @interpolate(flat) pr: f32 };
@vertex fn vs_quad_sh(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> SO {
  let v = quad(vi, ii);
  return SO(sc.m * vec4f(v.rel, 1.0), v.uv, v.tex, 1.0);
}
@vertex fn vs_phase_sh(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> SO {
  let v = quad(vi, ii);
  return SO(sc.m * vec4f(v.rel, 1.0), v.uv, v.tex, presence(v));
}
@vertex fn vs_detail_sh(v: DI, @builtin(instance_index) ii: u32) -> SO {
  let o = detail(v, ii);
  return SO(sc.m * vec4f(o.rel, 1.0), o.uv, o.tex, 1.0);
}
@fragment fn fs_cut_sh(i: SO) {
  if (i.pr < 0.5 || textureSampleLevel(t_alb, s_lin, i.uv, i.tex, 1.0).a < 0.4) { discard; }
}

// --- vitraux : couleur posée sur la lumière du soleil, avec la profondeur du verre
struct VS { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) tex: u32, @location(2) @interpolate(flat) nf: u32 };
@vertex fn vs_vit(v: DI, @builtin(instance_index) ii: u32) -> VS {
  let o = detail(v, ii);
  return VS(sc.m * vec4f(o.rel, 1.0), o.uv, o.tex, v.p.w & 15u);
}
@fragment fn fs_vit(i: VS) -> @location(0) vec4f {
  if (i.tex < 129u || i.tex > 131u || dot(NRM[i.nf], g.sun.xyz) <= 0.0) { discard; }
  let a = textureSampleLevel(t_alb, s_lin, i.uv, i.tex, 1.0);
  let k = a.rgb / max(max(a.r, max(a.g, a.b)), 0.01);
  return vec4f(mix(pow(k, vec3f(1.15)) * 1.25, vec3f(0.05), smoothstep(0.60, 0.98, a.a)), i.pos.z);
}
