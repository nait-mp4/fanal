//! Bruits procéduraux déterministes (gradient noise à base de hachage entier).

#[inline(always)]
pub fn hash2(seed: u32, x: i32, z: i32) -> u32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}
#[inline(always)]
pub fn hash3(seed: u32, x: i32, y: i32, z: i32) -> u32 {
    hash2(seed ^ (y as u32).wrapping_mul(0xC2B2_AE3D), x, z)
}
#[inline(always)]
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}
#[inline(always)]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}
#[inline(always)]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
#[inline(always)]
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline(always)]
fn grad2(h: u32, x: f32, y: f32) -> f32 {
    const D: f32 = 0.707_106_77;
    match h & 7 {
        0 => x,
        1 => -x,
        2 => y,
        3 => -y,
        4 => (x + y) * D,
        5 => (x - y) * D,
        6 => (-x + y) * D,
        _ => (-x - y) * D,
    }
}
/// Bruit 2D, environ [-1, 1].
pub fn n2(seed: u32, x: f32, y: f32) -> f32 {
    let (xf, yf) = (x.floor(), y.floor());
    let (xi, yi) = (xf as i32, yf as i32);
    let (dx, dy) = (x - xf, y - yf);
    let (u, v) = (fade(dx), fade(dy));
    let g = |ox: i32, oy: i32| grad2(hash2(seed, xi + ox, yi + oy) >> 7, dx - ox as f32, dy - oy as f32);
    lerp(lerp(g(0, 0), g(1, 0), u), lerp(g(0, 1), g(1, 1), u), v) * 1.55
}
#[inline(always)]
fn grad3(h: u32, x: f32, y: f32, z: f32) -> f32 {
    match h % 12 {
        0 => x + y,
        1 => -x + y,
        2 => x - y,
        3 => -x - y,
        4 => x + z,
        5 => -x + z,
        6 => x - z,
        7 => -x - z,
        8 => y + z,
        9 => -y + z,
        10 => y - z,
        _ => -y - z,
    }
}
/// Bruit 3D, environ [-1, 1].
pub fn n3(seed: u32, x: f32, y: f32, z: f32) -> f32 {
    let (xf, yf, zf) = (x.floor(), y.floor(), z.floor());
    let (xi, yi, zi) = (xf as i32, yf as i32, zf as i32);
    let (dx, dy, dz) = (x - xf, y - yf, z - zf);
    let (u, v, w) = (fade(dx), fade(dy), fade(dz));
    let g = |a: i32, b: i32, c: i32| {
        grad3(hash3(seed, xi + a, yi + b, zi + c) >> 5, dx - a as f32, dy - b as f32, dz - c as f32)
    };
    let l0 = lerp(lerp(g(0, 0, 0), g(1, 0, 0), u), lerp(g(0, 1, 0), g(1, 1, 0), u), v);
    let l1 = lerp(lerp(g(0, 0, 1), g(1, 0, 1), u), lerp(g(0, 1, 1), g(1, 1, 1), u), v);
    lerp(l0, l1, w) * 1.05
}
pub fn fbm2(seed: u32, mut x: f32, mut y: f32, oct: u32) -> f32 {
    let (mut a, mut s, mut n) = (1.0, 0.0, 0.0);
    for i in 0..oct {
        s += a * n2(seed.wrapping_add(i * 1013), x, y);
        n += a;
        a *= 0.5;
        x = x * 2.03 + 17.7;
        y = y * 2.03 - 9.2;
    }
    s / n
}
/// Bruit à crêtes [0, 1].
pub fn ridge2(seed: u32, mut x: f32, mut y: f32, oct: u32) -> f32 {
    let (mut a, mut s, mut n, mut w) = (1.0, 0.0, 0.0, 1.0);
    for i in 0..oct {
        let v = 1.0 - n2(seed.wrapping_add(i * 733), x, y).abs();
        let v = v * v * w;
        s += a * v;
        n += a;
        w = (v * 1.6).clamp(0.0, 1.0);
        a *= 0.5;
        x = x * 2.07 + 3.1;
        y = y * 2.07 + 7.9;
    }
    s / n
}

/// Petit générateur pseudo-aléatoire (xorshift*).
#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
    pub fn f(&mut self) -> f32 {
        unit(self.next())
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn int(&mut self, a: i32, b: i32) -> i32 {
        a + (self.next() % ((b - a + 1).max(1) as u32)) as i32
    }
}
