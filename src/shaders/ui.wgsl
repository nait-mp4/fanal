struct U { size: vec4f };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var t: texture_2d<f32>;
@group(0) @binding(2) var s: sampler;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) col: vec4f };
@vertex fn vs(@location(0) p: vec2f, @location(1) uv: vec2f, @location(2) c: vec4f) -> V {
  return V(vec4f(p.x / u.size.x * 2.0 - 1.0, 1.0 - p.y / u.size.y * 2.0, 0.0, 1.0), uv, c);
}
@fragment fn fs(i: V) -> @location(0) vec4f {
  let c = textureSampleLevel(t, s, i.uv, 0.0) * vec4f(pow(i.col.rgb, vec3f(2.2)), i.col.a);
  return c;
}
