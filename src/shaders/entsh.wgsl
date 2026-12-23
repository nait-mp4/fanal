struct SC { m: mat4x4f };
@group(2) @binding(0) var<uniform> sc: SC;
struct EI { @location(0) p: vec3f, @location(5) m0: vec4f, @location(6) m1: vec4f, @location(7) m2: vec4f };
@vertex fn vs_ent_sh(v: EI) -> @builtin(position) vec4f {
  let p = vec4f(v.p, 1.0);
  return sc.m * vec4f(dot(v.m0, p), dot(v.m1, p), dot(v.m2, p), 1.0);
}
