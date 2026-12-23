@group(1) @binding(0) var t0: texture_2d<f32>;
@group(1) @binding(1) var t1: texture_2d<f32>;
@group(1) @binding(2) var t2: texture_2d<f32>;
struct FS { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs_post(@builtin(vertex_index) vi: u32) -> FS {
  let p = vec2f(f32((vi << 1u) & 2u), f32(vi & 2u));
  return FS(vec4f(p * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), p);
}
@fragment fn fs_copy(i: FS) -> @location(0) vec4f { return textureLoad(t0, vec2i(i.pos.xy), 0); }
@fragment fn fs_blit(i: FS) -> @location(0) vec4f { return textureSampleLevel(t0, s_clamp, i.uv, 0.0); }

// --- flou lumineux
@fragment fn fs_bright(i: FS) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(t0));
  var c = vec3f(0.0); var w = 0.0;
  for (var k = 0; k < 4; k++) {
    let o = (vec2f(f32(k & 1), f32(k >> 1u)) * 2.0 - 1.0) * t;
    let s = min(textureSampleLevel(t0, s_clamp, i.uv + o, 0.0).rgb, vec3f(24.0));
    let q = 1.0 / (1.0 + max(s.r, max(s.g, s.b)));
    c += s * q; w += q;
  }
  c /= w;
  let l = max(c.r, max(c.g, c.b)) * g.misc.w;
  return vec4f(c * smoothstep(1.0, 3.2, l), 1.0);
}
@fragment fn fs_down(i: FS) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(t0));
  var c = textureSampleLevel(t0, s_clamp, i.uv, 0.0).rgb * 4.0;
  for (var k = 0; k < 4; k++) {
    let o = (vec2f(f32(k & 1), f32(k >> 1u)) * 2.0 - 1.0) * t;
    c += textureSampleLevel(t0, s_clamp, i.uv + o, 0.0).rgb;
  }
  return vec4f(c / 8.0, 1.0);
}
@fragment fn fs_up(i: FS) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(t0));
  var c = vec3f(0.0);
  for (var k = 0; k < 8; k++) {
    let a = f32(k) * 0.7853982;
    let diag = (k & 1) == 1;
    c += textureSampleLevel(t0, s_clamp, i.uv + vec2f(cos(a), sin(a)) * t * 1.5, 0.0).rgb * select(2.0, 1.0, diag);
  }
  return vec4f(c / 12.0, 1.0);
}

// --- rayons du soleil et marée d'encre, en demi-résolution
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
  let t = textureSampleLevel(t_vit, s_clamp, uv, c, 0.0);
  return select(vec3f(1.0), t.rgb, p.z > t.a + 0.0008);
}
fn scene_pos(uv: vec2f, z: f32) -> vec3f {
  let p = g.ivp * vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(z, 1e-6), 1.0);
  return p.xyz / p.w;
}
fn lit(p: vec3f) -> f32 {
  let d = length(p);
  if (d > g.casc_d.z) { return 1.0; }
  var c = 0;
  if (d > g.casc_d.x) { c = 1; }
  if (d > g.casc_d.y) { c = 2; }
  let q = g.casc[c] * vec4f(p, 1.0);
  return textureSampleCompareLevel(t_sh, s_cmp, q.xy * vec2f(0.5, -0.5) + 0.5, c, q.z - 0.001);
}
/// 1 = zone protégée par un phare allumé.
fn ward(p: vec3f) -> f32 {
  var c = 0.0;
  for (var j = 0; j < 4; j++) {
    let B = g.beacons[j];
    if (B.w < 0.0) { c = max(c, smoothstep(52.0, 44.0, distance(p.xz, B.xyz.xz))); }
    if (B.w > 0.0) { c = max(c, smoothstep(104.0, 88.0, distance(p.xz, B.xyz.xz)) * min(B.w * 2.0, 1.0)); }
  }
  return c;
}
/// Faisceaux tournants des phares et éclat de leur foyer.
fn beams(d: vec3f, full: f32) -> vec3f {
  var o = vec3f(0.0);
  let night = 0.10 + 0.90 * g.glow.w;
  for (var j = 0; j < 4; j++) {
    let B = g.beacons[j];
    if (B.w <= 0.0) { continue; }
    let L = length(B.xyz);
    let vis = smoothstep(-6.0, 0.0, full - L);
    // de près, l'éclat s'efface pour laisser voir la salle
    let near = 0.05 + 0.95 * smoothstep(9.0, 48.0, L);
    let ang = acos(clamp(dot(d, B.xyz / L), -1.0, 1.0));
    o += vec3f(1.0, 0.78, 0.42) * vis * near * B.w * (0.55 * exp(-ang * ang * 5200.0 / (1.0 + 900.0 / (L * L) * 60.0)) + 0.035 / (1.0 + ang * ang * 900.0)) * (0.25 + 0.75 * night);
    for (var s = 0; s < 2; s++) {
      let a = g.cam_f.w * 0.32 + f32(j) * 1.7 + f32(s) * 3.14159;
      let u = normalize(vec3f(cos(a), 0.035, sin(a)));
      // plus courte distance entre le regard et le faisceau
      let b = dot(d, u);
      let de = max(1.0 - b * b, 1e-4);
      let db = dot(d, B.xyz); let ub = dot(u, B.xyz);
      var q = clamp((b * db - ub) / de, 0.0, 460.0);
      var t = clamp(dot(B.xyz + u * q, d), 0.0, full);
      q = clamp(dot(d * t - B.xyz, u), 0.0, 460.0);
      let r = distance(d * t, B.xyz + u * q);
      let w = 0.9 + q * 0.028;
      let x = r / w;
      o += vec3f(1.0, 0.80, 0.48) * near * B.w * night * exp(-x * x * 1.6) * 0.34 / (1.0 + q * 0.011) * min(1.0 / sqrt(de), 3.0) * smoothstep(460.0, 90.0, q);
    }
  }
  return o;
}
@fragment fn fs_vol(i: FS) -> @location(0) vec4f {
  let z = textureLoad(t0, vec2i(i.uv * vec2f(textureDimensions(t0))), 0).r;
  let e = scene_pos(i.uv, z);
  let full = length(e);
  let d = e / full;
  let far = min(full, select(150.0, 48.0, g.misc.z > 0.5));
  let jit = fract(52.9829189 * fract(dot(i.pos.xy, vec2f(0.06711056, 0.00583715))));
  var add = vec3f(0.0);
  var tr = 1.0;
  let sd = max(dot(d, g.sun.xyz), 0.0);
  let ph = 0.10 + 0.9 * pow(sd, 6.0);
  let sunk = g.sun_col.rgb * ph * g.fog.w * 1.5;
  let N = select(20, 44, g.misc.z > 0.5);
  var prev = 0.0;
  let inky = g.ink.y > 0.001;
  for (var k = 0; k < N; k++) {
    let t1_ = (f32(k) + 1.0) / f32(N);
    let t = far * t1_ * t1_;
    let dt = t - prev;
    let p = d * (prev + dt * select(jit, 0.46 + 0.08 * jit, g.misc.z > 0.5));
    prev = t;
    if (g.misc.z < 0.5) { add += tr * sunk * lit(p) * vitrail(p) * dt; }
    else {
      // rais descendant de la surface
      let w = wpos(p);
      let dw = 72.9 - w.y;
      if (dw > 0.0) {
        let c = caustic((w.xz + g.sun.xz / max(g.sun.y, 0.25) * dw) * 0.45, g.cam_f.w * 0.6);
        add += tr * g.sun_col.rgb * vec3f(0.10, 0.55, 0.60) * c * (0.25 + ph) * exp(-dw * 0.045 - t * 0.03) * dt * 0.055;
      }
    }
    if (inky) {
      let w = wpos(p);
      let sw = vnoise(w.xz * 0.045 + g.cam_f.w * 0.05) * 5.0 + vnoise3(vec3f(w.xz * 0.16, w.y * 0.22 - g.cam_f.w * 0.16)) * 3.2;
      var dens = smoothstep(1.2, -3.2, p.y - g.ink.x + sw - 3.5) * g.ink.y;
      if (dens > 0.001) {
        // la lumière repousse l'encre
        var clear = 0.0;
        for (var j = 0; j < 16; j++) {
          let L = g.lamps[j];
          if (L.w > 0.0) { clear = max(clear, smoothstep(L.w, L.w * 0.45, distance(p, L.xyz))); }
        }
        clear = max(clear, ward(p));
        if (g.lantern.w > 0.1) { clear = max(clear, smoothstep(g.lantern.w, g.lantern.w * 0.4, distance(p, g.lantern.xyz))); }
        let edge = clear * (1.0 - clear) * 4.0;
        dens *= 1.0 - clear;
        let a = exp(-dens * dt * 0.30);
        let ink = vec3f(0.020, 0.011, 0.050) + vec3f(0.05, 0.03, 0.13) * smoothstep(-2.0, 1.5, p.y - g.ink.x + sw - 3.0) * 0.55 + vec3f(0.30, 0.16, 0.05) * edge * 0.25;
        add += tr * (1.0 - a) * ink;
        tr *= a;
      }
    }
  }
  // au-delà de la marche : nappe d'encre vue de loin
  if (inky && full > far && d.y < 0.0) {
    let h = g.ink.x - 1.5;
    let th = h / d.y;
    if (h < 0.0 && th < full && th > far * 0.6) {
      let a = max(exp(-(full - max(th, far)) * g.ink.y * 0.22), ward(d * max(th, far)));
      let hz = clamp(th / 700.0, 0.0, 1.0);
      add += tr * (1.0 - a) * mix(vec3f(0.030, 0.018, 0.075), sky_base(vec3f(d.x, 0.02, d.z)) * 0.7, hz);
      tr *= a;
    }
  }
  return vec4f(add + beams(d, full) * mix(0.5, 1.0, tr), tr);
}

// --- image finale : t0 scène, t1 volumes, t2 flou
fn tonemap(x0: vec3f) -> vec3f {
  let x = x0 * g.misc.w;
  let m = mat3x3f(0.842, 0.0423, 0.0424, 0.0784, 0.8786, 0.0784, 0.0792, 0.0792, 0.8791);
  var v = m * x;
  v = clamp((log2(max(v, vec3f(1e-6))) + 11.4) / 15.4, vec3f(0.0), vec3f(1.0));
  let v2 = v * v; let v4 = v2 * v2;
  v = 15.5 * v4 * v2 - 40.14 * v4 * v + 31.96 * v4 - 6.868 * v2 * v + 0.4298 * v2 + 0.1191 * v - 0.00232;
  // caractère : contraste et saturation, sans délaver les hautes lumières
  let l = dot(v, vec3f(0.2126, 0.7152, 0.0722));
  v = l + (pow(max(v, vec3f(0.0)), vec3f(1.12)) - l) * 1.24;
  let mi = mat3x3f(1.1969, -0.0529, -0.0530, -0.0980, 1.1519, -0.0980, -0.0990, -0.0990, 1.1511);
  return pow(clamp(mi * v, vec3f(0.0), vec3f(1.0)), vec3f(2.2));
}
@fragment fn fs_final(i: FS) -> @location(0) vec4f {
  var uv = i.uv;
  if (g.misc.z > 0.5) { uv += vec2f(sin(uv.y * 22.0 + g.cam_f.w * 1.6), cos(uv.x * 18.0 + g.cam_f.w * 1.3)) * 0.0022; }
  var c = textureSampleLevel(t0, s_clamp, uv, 0.0).rgb;
  let vol = textureSampleLevel(t1, s_clamp, uv, 0.0);
  c = c * vol.a + vol.rgb;
  c += textureSampleLevel(t2, s_clamp, uv, 0.0).rgb * 0.30;
  if (g.misc.z > 0.5) { c = c * vec3f(0.80, 0.97, 1.0); }
  let q = i.uv - 0.5;
  let vig = dot(q, q);
  c *= 1.0 - vig * 0.42;
  c = tonemap(c);
  // le plein jour gagne un peu de couleur, les teintes déjà vives n'en prennent pas
  let lum = dot(c, vec3f(0.30, 0.59, 0.11));
  let vif = max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b));
  c = max(mix(vec3f(lum), c, 1.0 + 0.20 * g.sun.w * (1.0 - smoothstep(0.15, 0.55, vif))), vec3f(0.0));
  c = mix(c, vec3f(0.35, 0.02, 0.04), clamp(g.extra.y * smoothstep(0.05, 0.5, vig), 0.0, 0.8));
  c += (hash21(i.pos.xy + fract(g.cam_f.w)) - 0.5) / 255.0;
  return vec4f(c, 1.0);
}
