// --- ciel
struct FS { @builtin(position) pos: vec4f, @location(0) ndc: vec2f };
@vertex fn vs_full(@builtin(vertex_index) vi: u32) -> FS {
  let p = vec2f(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
  return FS(vec4f(p, 0.0, 1.0), p);
}
fn ray(ndc: vec2f) -> vec3f {
  let a = g.ivp * vec4f(ndc, 0.5, 1.0);
  return normalize(a.xyz / a.w);
}
fn sky_full(d: vec3f) -> vec3f {
  var c = sky_base(d);
  let night = g.glow.w * (1.0 - 0.95 * max(g.wx.x, g.wx.y));
  let up = smoothstep(-0.02, 0.12, d.y);
  if (night > 0.01 && d.y > -0.02) {
    // étoiles accrochées à une grille cubique tournante
    let a = g.moon.w;
    let r = vec3f(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a), d.z);
    for (var k = 0; k < 2; k++) {
      let sc = select(95.0, 210.0, k == 1);
      let q = r * sc; let id = floor(q);
      let h = hash31(id + f32(k) * 91.0);
      if (h > 0.984) {
        let o = fract(q) - 0.5 - (vec3f(hash31(id + 5.0), hash31(id + 9.0), hash31(id + 13.0)) - 0.5) * 0.5;
        let tw = 0.7 + 0.3 * sin(g.cam_f.w * (1.0 + 3.0 * h) + h * 900.0);
        c += mix(vec3f(0.6, 0.75, 1.0), vec3f(1.0, 0.82, 0.6), fract(h * 517.0)) * smoothstep(0.22, 0.0, length(o)) * tw * night * up * select(1.6, 0.6, k == 1);
      }
    }
    // voie lactée et aurore
    let mw = exp(-pow(dot(r, normalize(vec3f(0.3, 0.25, 0.9))) * 4.2, 2.0));
    c += vec3f(0.10, 0.09, 0.17) * mw * (0.35 + fbm(r.xy * 5.0 + r.z * 3.0)) * night * up * 0.6;
    let pl = d.xz / max(d.y + 0.12, 0.05);
    let band = fbm(vec2f(pl.x * 0.45 + g.cam_f.w * 0.012, pl.y * 0.13));
    let cur = pow(clamp(1.0 - abs(band - 0.46) * 9.0, 0.0, 1.0), 2.0) * (0.5 + 0.5 * vnoise(vec2f(pl.x * 5.0 + g.cam_f.w * 0.15, pl.y * 0.3)));
    c += mix(vec3f(0.05, 0.75, 0.50), vec3f(0.42, 0.18, 0.80), clamp(d.y * 1.4, 0.0, 1.0)) * cur * night * 0.38 * smoothstep(0.03, 0.3, d.y) * smoothstep(1.0, 0.55, d.y);
  }
  // soleil et lune
  let sd = dot(d, g.sund.xyz);
  c += g.glow.rgb * smoothstep(0.99925, 0.99945, sd) * 18.0 * smoothstep(-0.06, 0.0, d.y);
  let md = dot(d, g.moon.xyz);
  if (md > 0.9985 && d.y > -0.05) {
    let right = normalize(cross(vec3f(0, 1, 0), g.moon.xyz));
    let upv = cross(g.moon.xyz, right);
    let p = vec2f(dot(d, right), dot(d, upv)) / 0.047;
    let r2 = dot(p, p);
    if (r2 < 1.0) {
      let nz = sqrt(1.0 - r2);
      let ph = g.ink.w * 6.2832;
      let lit = smoothstep(-0.08, 0.16, dot(vec3f(p, nz), vec3f(sin(ph), 0.0, -cos(ph))));
      let cr = 0.72 + 0.28 * fbm(p * 4.0 + 9.0);
      c = mix(c, vec3f(0.95, 0.92, 0.82) * cr * (0.03 + 1.5 * lit), smoothstep(1.0, 0.93, r2) * smoothstep(0.0, 0.25, night + 0.12));
    }
  }
  c += vec3f(0.20, 0.26, 0.42) * pow(max(md, 0.0), 60.0) * 0.35 * night;
  // arc-en-ciel, à l'opposé du soleil
  if (g.wx.w > 0.01 && night < 0.5) {
    let a = acos(clamp(dot(d, -g.sund.xyz), -1.0, 1.0));
    let q = (a - 0.70) / 0.050;
    if (q > -0.3 && q < 1.3) {
      let col = clamp(vec3f(1.0 - abs(q - 1.0) * 2.4, 1.0 - abs(q - 0.55) * 2.6, 1.0 - abs(q - 0.15) * 2.4), vec3f(0.0), vec3f(1.0));
      c += col * col * g.wx.w * 0.42 * (1.0 - night) * smoothstep(-0.02, 0.10, d.y);
    }
  }
  // nuages : deux nappes éclairées par la lumière dominante
  if (d.y > 0.015) {
    let cp = wpos(vec3f(0.0)).xz;
    let h = 190.0 - (f32(g.cam_i.y) + g.cam_f.y);
    if (h > 5.0) {
      let p = d.xz / d.y * h;
      let k = cloud(cp + p);
      let thick = cloud(cp + p + g.sun.xz * 26.0);
      let fade = smoothstep(0.015, 0.16, d.y);
      let lit = g.sun_col.rgb * (0.50 * (1.0 - 0.62 * thick) + 0.6 * pow(max(sd, 0.0), 8.0) * (1.0 - k * 0.7)) + g.amb.rgb * 0.75;
      c = mix(c, lit, k * 0.88 * fade);
    }
  }
  return c;
}
@fragment fn fs_sky(i: FS) -> @location(0) vec4f {
  if (g.misc.z > 0.5) { return vec4f(sea_col(ray(i.ndc)), 1.0); }
  return vec4f(sky_full(ray(i.ndc)), 1.0);
}

// --- terrain lointain
struct FO { @builtin(position) pos: vec4f, @location(0) rel: vec3f, @location(1) col: vec3f };
@vertex fn vs_far(@location(0) v: vec4f, @builtin(vertex_index) vi: u32, @location(1) org: vec2i) -> FO {
  let i = vi % 33u; let j = vi / 33u;
  let xz = vec2f(org * 256 - g.cam_i.xz) - g.cam_f.xz + vec2f(f32(i), f32(j)) * 8.0;
  var o: FO;
  o.rel = vec3f(xz.x, v.x - f32(g.cam_i.y) - g.cam_f.y - 1.5, xz.y);
  o.pos = g.vp * vec4f(o.rel, 1.0);
  o.col = v.yzw;
  return o;
}
@fragment fn fs_far(i: FO) -> @location(0) vec4f {
  let d = length(i.rel.xz);
  if (d < g.extra.x) { discard; }
  let n = normalize(cross(dpdy(i.rel), dpdx(i.rel)));
  let y = i.rel.y + f32(g.cam_i.y) + g.cam_f.y;
  var c = i.col * i.col;
  let rock = smoothstep(0.80, 0.62, abs(n.y));
  c = mix(c, vec3f(0.17, 0.19, 0.23), rock * step(76.0, y));
  let wp = wpos(i.rel);
  c *= 0.85 + 0.3 * vnoise(wp.xz * 0.12);
  let sh = 1.0 - 0.62 * cloud(wp.xz + g.sun.xz / max(g.sun.y, 0.12) * (190.0 - wp.y));
  let nn = vec3f(n.x, abs(n.y), n.z);
  var l = c * (g.amb.rgb * (0.6 + 0.4 * nn.y) + g.sun_col.rgb * max(dot(nn, g.sun.xyz), 0.0) * sh);
  // plan d'eau lointain
  if (y < 72.8) {
    let v = normalize(i.rel);
    let hit = i.rel * ((72.8 - f32(g.cam_i.y) - g.cam_f.y) / min(i.rel.y, -0.01));
    let dp = clamp((72.8 - y) / 12.0, 0.0, 1.0);
    let fr = 0.04 + 0.96 * pow(1.0 - max(-v.y, 0.0), 5.0);
    let deep = vec3f(0.012, 0.075, 0.11) * (g.amb.rgb + g.sun_col.rgb * 0.35);
    l = mix(mix(l, deep, 0.45 + 0.55 * dp), sky_base(reflect(v, vec3f(0, 1, 0))), fr * 0.8);
    return vec4f(fog_apply(l, hit), 1.0);
  }
  return vec4f(fog_apply(l, i.rel), 1.0);
}

// --- créatures, objets, particules
struct EI {
  @location(0) p: vec3f, @location(1) n: vec4f, @location(2) uv: vec2f, @location(3) col: vec4f, @location(4) tex: u32,
  @location(5) m0: vec4f, @location(6) m1: vec4f, @location(7) m2: vec4f, @location(8) light: vec4f, @location(9) tint: vec4f,
};
struct EO {
  @builtin(position) pos: vec4f, @location(0) rel: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f, @location(3) col: vec4f,
  @location(4) @interpolate(flat) tex: u32, @location(5) @interpolate(flat) light: vec4f, @location(6) @interpolate(flat) tint: vec4f,
};
fn ent(v: EI) -> EO {
  var o: EO;
  let p = vec4f(v.p, 1.0);
  o.rel = vec3f(dot(v.m0, p), dot(v.m1, p), dot(v.m2, p));
  o.n = normalize(vec3f(dot(v.m0.xyz, v.n.xyz), dot(v.m1.xyz, v.n.xyz), dot(v.m2.xyz, v.n.xyz)));
  o.uv = v.uv; o.col = v.col; o.tex = v.tex; o.light = v.light; o.tint = v.tint;
  return o;
}
@vertex fn vs_ent(v: EI) -> EO { var o = ent(v); o.pos = g.vp * vec4f(o.rel, 1.0); return o; }
@fragment fn fs_ent(i: EO) -> @location(0) vec4f {
  var m: Mat;
  m.alb = i.col.rgb * i.col.rgb; m.emi = i.col.a; m.gloss = 0.1;
  if (i.tex < 1000u) {
    let uv = sharp(i.uv);
    let a = textureSampleGrad(t_alb, s_lin, uv, i.tex, dpdx(i.uv), dpdy(i.uv));
    let b = textureSampleGrad(t_nrm, s_lin, uv, i.tex, dpdx(i.uv), dpdy(i.uv));
    if (a.a < 0.4 && i.tex != 2u && i.tex != 3u) { discard; }
    m.alb = a.rgb * i.col.rgb; m.emi = b.z; m.gloss = b.w;
    if ((i.tex == 2u || i.tex == 3u) && i.tint.a >= 0.0) { m.alb = i.col.rgb * mix(a.rgb, a.rgb * tint_ent(i.rel), a.a); }
  } else if (i.tex == 1001u) {
    // surface lumineuse pure (lueurs, yeux)
    return vec4f(fog_apply(i.col.rgb * i.col.rgb * (1.0 + 3.0 * i.col.a) * i.tint.rgb, i.rel), 1.0);
  }
  if (i.tint.a < 0.0) { return vec4f(fog_apply(m.alb + m.alb * m.emi * 2.0, i.rel), 1.0); }
  m.alb = mix(m.alb, i.tint.rgb, i.tint.a);
  m.n = normalize(i.n); m.light = i.light; m.ao = 1.0; m.leaf = 0.0;
  return vec4f(fog_apply(shade(m, i.rel, m.n), i.rel), 1.0);
}
fn tint_ent(rel: vec3f) -> vec3f {
  let w = rel.xz + g.cam_f.xz + vec2f(g.cam_i.xz & vec2i(1023));
  return textureSampleLevel(t_tint, s_lin, w / 1024.0, 0.0).rgb;
}
