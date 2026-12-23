//! Génération procédurale du monde : relief, biomes, grottes, végétation, îles suspendues.
use crate::blocks::*;
use crate::noise::*;

pub const CS: i32 = 32;
pub const H: i32 = 256;
pub const SEA: i32 = 72;
pub const VOL: usize = (CS * CS * H) as usize;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Biome {
    Ocean,
    Plage,
    Prairie,
    Foret,
    Pinede,
    Landes,
    Dunes,
    Marais,
    Pics,
}
impl Biome {
    pub fn name(self) -> &'static str {
        match self {
            Biome::Ocean => "Océan",
            Biome::Plage => "Grève",
            Biome::Prairie => "Prairie d'ambre",
            Biome::Foret => "Forêt cuivrée",
            Biome::Pinede => "Pinède bleue",
            Biome::Landes => "Landes aux pierres",
            Biome::Dunes => "Dunes pâles",
            Biome::Marais => "Marais luisant",
            Biome::Pics => "Pics d'ardoise",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Surf {
    pub h: f32,
    pub biome: Biome,
    pub t: f32,
    pub hum: f32,
    /// île suspendue : (dessous, dessus), si présente
    pub isle: Option<(f32, f32)>,
}

#[derive(Clone, Copy)]
pub struct Gen {
    pub seed: u32,
}

pub fn seed_from(s: &str) -> u32 {
    s.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) & 0x7FFF_FFFF
}

fn spline(p: &[(f32, f32)], x: f32) -> f32 {
    if x <= p[0].0 {
        return p[0].1;
    }
    for w in p.windows(2) {
        if x < w[1].0 {
            let t = (x - w[0].0) / (w[1].0 - w[0].0);
            let t = t * t * (3.0 - 2.0 * t) * 0.5 + t * 0.5;
            return lerp(w[0].1, w[1].1, t);
        }
    }
    p[p.len() - 1].1
}

impl Gen {
    pub fn surf(&self, xi: i32, zi: i32) -> Surf {
        let s = self.seed;
        let (x, z) = (xi as f32, zi as f32);
        // légère déformation du domaine : côtes et vallées moins régulières
        let wx = x + 22.0 * n2(s ^ 0x51, x / 130.0, z / 130.0);
        let wz = z + 22.0 * n2(s ^ 0x52, x / 130.0, z / 130.0);
        let c = fbm2(s ^ 0x1001, wx / 900.0, wz / 900.0, 4) * 1.7 + 0.12;
        let e = fbm2(s ^ 0x2002, wx / 620.0, wz / 620.0, 2) * 1.6;
        let t = fbm2(s ^ 0x3003, wx / 700.0, wz / 700.0, 2) * 1.8 + 0.04 * n2(s ^ 7, x / 21.0, z / 21.0);
        let hum = fbm2(s ^ 0x4004, wx / 640.0, wz / 640.0, 2) * 1.8 + 0.04 * n2(s ^ 8, x / 21.0, z / 21.0);

        let base = spline(&[(-1.2, -52.0), (-0.55, -36.0), (-0.24, -14.0), (-0.09, -3.0), (0.0, 2.5), (0.14, 8.0), (0.45, 17.0), (1.1, 34.0)], c);
        let inland = smooth(-0.02, 0.22, c);
        let mount = smooth(0.12, 0.62, e) * inland;
        let hills = fbm2(s ^ 0x5005, x / 95.0, z / 95.0, 3);
        let detail = fbm2(s ^ 0x5006, x / 28.0, z / 28.0, 2);
        let mut h = SEA as f32 + base + hills * (3.0 + 9.0 * inland) + detail * (0.7 + 1.6 * inland);

        // poids de relief propres aux biomes, tous continus
        let w_dune = smooth(0.22, 0.42, t) * smooth(-0.02, -0.2, hum) * inland * (1.0 - mount);
        let w_marsh = smooth(0.0, 0.2, t) * smooth(0.18, 0.38, hum) * smooth(0.02, 0.12, c) * (1.0 - mount);
        let w_moor = smooth(0.12, -0.05, t) * smooth(-0.02, -0.2, hum) * inland * (1.0 - mount);

        if w_dune > 0.0 {
            let d = 1.0 - n2(s ^ 0x61, (x + 0.35 * z) / 58.0, z / 120.0).abs();
            h += w_dune * (d * d * 13.0 - 3.0);
        }
        if w_moor > 0.0 {
            // plateaux en gradins
            let q = 11.0;
            let k = (h - SEA as f32) / q;
            let fl = k.floor();
            let st = SEA as f32 + (fl + smooth(0.62, 0.92, k - fl)) * q + 1.5;
            h = lerp(h, st.max(SEA as f32 + 1.0) + detail, w_moor * 0.92);
        }
        if mount > 0.0 {
            let r = ridge2(s ^ 0x7007, wx / 210.0, wz / 210.0, 5);
            let big = ridge2(s ^ 0x7008, wx / 520.0, wz / 520.0, 2);
            h += mount * (r * 78.0 + big * 48.0 - 14.0);
        }
        // rivières : creusent vallées et gorges
        let r = fbm2(s ^ 0x8008, wx / 520.0, wz / 520.0, 3).abs();
        let valley = smooth(0.17, 0.045, r) * smooth(-0.05, 0.06, c);
        if h > SEA as f32 - 3.0 {
            let floor = SEA as f32 + 2.2 + detail * 0.8;
            if h > floor {
                h = lerp(h, floor + (h - floor) * 0.12, valley * (1.0 - 0.55 * mount));
            }
            let bed = smooth(0.036, 0.014, r) * smooth(-0.03, 0.05, c);
            h = lerp(h, SEA as f32 - 4.5 + detail, bed);
        }
        if w_marsh > 0.0 {
            let pond = n2(s ^ 0x91, x / 17.0, z / 17.0);
            h = lerp(h, SEA as f32 + 0.6 + pond * 2.3, w_marsh * 0.95);
        }
        h = h.min(238.0);

        let cold = t - (h - 110.0).max(0.0) / 130.0;
        let sea = SEA as f32;
        let biome = if h < sea - 1.2 && c < 0.05 {
            Biome::Ocean
        } else if w_marsh > 0.5 {
            Biome::Marais
        } else if h < sea + 2.3 && c < 0.07 && mount < 0.2 {
            Biome::Plage
        } else if mount > 0.42 && h > sea + 34.0 {
            Biome::Pics
        } else if w_dune > 0.45 {
            Biome::Dunes
        } else if cold < -0.26 {
            Biome::Pinede
        } else if w_moor > 0.4 {
            Biome::Landes
        } else if hum > 0.06 {
            Biome::Foret
        } else {
            Biome::Prairie
        };

        // archipels suspendus : rares, au-dessus de tout
        let mask = n2(s ^ 0xA1, x / 420.0, z / 420.0);
        let mut isle = None;
        if mask > 0.34 {
            let m = smooth(0.34, 0.6, mask);
            let v = fbm2(s ^ 0xA2, x / 62.0, z / 62.0, 3) * 1.5 - 0.42 + 0.35 * m;
            if v > 0.0 {
                let mid = 176.0 + 16.0 * n2(s ^ 0xA3, x / 230.0, z / 230.0);
                let top = mid + 2.0 + 9.0 * smooth(0.0, 0.35, v) + hills * 3.0 + detail;
                let bot = mid - v.powf(0.75) * 46.0 - 7.0 * n2(s ^ 0xA4, x / 11.0, z / 11.0).abs() * smooth(0.0, 0.12, v);
                if bot > h + 14.0 && top < 236.0 && top > bot {
                    isle = Some((bot, top));
                }
            }
        }
        Surf { h, biome, t, hum, isle }
    }

    /// Teinte de l'herbe et du feuillage bas (sRGB).
    pub fn tint(&self, s: &Surf) -> [f32; 3] {
        let amber = [0.97, 0.83, 0.37];
        let green = [0.58, 0.80, 0.36];
        let teal = [0.38, 0.72, 0.60];
        let violet = [0.72, 0.60, 0.70];
        let moss = [0.50, 0.68, 0.31];
        let m = |a: [f32; 3], b: [f32; 3], t: f32| [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)];
        let mut c = m(amber, green, smooth(-0.12, 0.26, s.hum));
        c = m(c, teal, smooth(-0.1, -0.36, s.t));
        c = m(c, violet, smooth(0.12, -0.02, s.t) * smooth(-0.04, -0.2, s.hum));
        c = m(c, moss, smooth(0.05, 0.25, s.t) * smooth(0.15, 0.4, s.hum));
        c
    }

    fn entrance(&self, x: i32, z: i32) -> bool {
        n2(self.seed ^ 0xE1, x as f32 / 46.0, z as f32 / 46.0) > 0.36
    }
    fn cave_noise(&self, x: i32, y: i32, z: i32) -> [f32; 3] {
        let s = self.seed;
        let (x, y, z) = (x as f32, y as f32, z as f32);
        [
            n3(s ^ 0xC1, x / 74.0, y / 42.0, z / 74.0) + 0.4 * n3(s ^ 0xC2, x / 27.0, y / 19.0, z / 27.0),
            n3(s ^ 0xC3, x / 52.0, y / 36.0, z / 52.0),
            n3(s ^ 0xC4, x / 52.0, y / 36.0, z / 52.0),
        ]
    }

    /// Terrain lointain : hauteur et couleur (sRGB) sans voxels.
    pub fn far(&self, x: i32, z: i32) -> (f32, [f32; 3]) {
        let s = self.surf(x, z);
        let mut h = s.h;
        let mut c = match s.biome {
            Biome::Ocean => [0.80, 0.70, 0.52],
            Biome::Plage | Biome::Dunes => [0.90, 0.80, 0.63],
            Biome::Pics => [0.45, 0.49, 0.54],
            _ => {
                let t = self.tint(&s);
                [t[0] * 0.8, t[1] * 0.8, t[2] * 0.8]
            }
        };
        let (dens, leaf, lift) = match s.biome {
            Biome::Foret => (0.75, [0.70, 0.38, 0.17], 9.0),
            Biome::Pinede => (0.65, [0.15, 0.35, 0.36], 9.0),
            Biome::Marais => (0.35, [0.70, 0.50, 0.62], 7.0),
            Biome::Prairie => (0.10, [0.42, 0.57, 0.26], 6.0),
            _ => (0.0, [0.0; 3], 0.0),
        };
        if dens > 0.0 && h > SEA as f32 {
            let n = n2(self.seed ^ 0xF1, x as f32 / 9.0, z as f32 / 9.0) * 0.5 + 0.5;
            let k = smooth(1.0 - dens, 1.0 - dens + 0.25, n);
            h += lift * k;
            for i in 0..3 {
                c[i] = lerp(c[i], leaf[i] * (0.8 + 0.4 * n), k);
            }
        }
        if self.snowy(&s, x, z) {
            c = lerp3(c, [0.93, 0.96, 0.99], 0.85);
        }
        if let Some((_, top)) = s.isle {
            let _ = top;
        }
        (h, c)
    }
    pub fn snowy(&self, s: &Surf, x: i32, z: i32) -> bool {
        let n = n2(self.seed ^ 0xF7, x as f32 / 30.0, z as f32 / 30.0);
        s.h > 148.0 + n * 9.0 + s.t * 45.0 || (s.t < -0.42 + 0.05 * n && s.biome == Biome::Pinede)
    }

    /// Génère la colonne (cx, cz). Renvoie blocs + teintes 8x8.
    pub fn column(&self, cx: i32, cz: i32) -> (Vec<u16>, Vec<[u8; 4]>) {
        let mut b = vec![AIR as u16; VOL];
        let (ox, oz) = (cx * CS, cz * CS);
        // surface avec une marge d'un bloc pour la pente
        const W: usize = CS as usize + 2;
        let surf: Vec<Surf> = (0..W * W).map(|i| self.surf(ox + (i % W) as i32 - 1, oz + (i / W) as i32 - 1)).collect();
        let sf = |x: i32, z: i32| &surf[(z + 1) as usize * W + (x + 1) as usize];
        let hmax = surf.iter().fold(0.0f32, |m, s| m.max(s.h)) as i32 + 2;

        // treillis 3D des grottes, pas de 4 blocs, aligné sur le monde
        let ny = (hmax.min(H - 1) / 4 + 2) as usize;
        let lat: Vec<[f32; 3]> = (0..9 * 9 * ny)
            .map(|i| {
                let (x, z, y) = ((i % 9) as i32, (i / 9 % 9) as i32, (i / 81) as i32);
                self.cave_noise(ox + x * 4, y * 4, oz + z * 4)
            })
            .collect();
        let cave = |x: i32, y: i32, z: i32| -> [f32; 3] {
            let (ix, iy, iz) = ((x / 4) as usize, (y / 4) as usize, (z / 4) as usize);
            let (fx, fy, fz) = ((x % 4) as f32 * 0.25, (y % 4) as f32 * 0.25, (z % 4) as f32 * 0.25);
            let at = |a: usize, b: usize, c: usize| &lat[(iy + b) * 81 + (iz + c) * 9 + ix + a];
            let mut o = [0.0; 3];
            for (k, v) in o.iter_mut().enumerate() {
                let l = |b: usize, c: usize| lerp(at(0, b, c)[k], at(1, b, c)[k], fx);
                *v = lerp(lerp(l(0, 0), l(1, 0), fy), lerp(l(0, 1), l(1, 1), fy), fz);
            }
            o
        };

        for z in 0..CS {
            for x in 0..CS {
                let s = *sf(x, z);
                let (wx, wz) = (ox + x, oz + z);
                let h = s.h.round() as i32;
                let slope = (sf(x + 1, z).h - sf(x - 1, z).h).abs().max((sf(x, z + 1).h - sf(x, z - 1).h).abs());
                let rnd = unit(hash2(self.seed ^ 0x99, wx, wz));
                let snowy = self.snowy(&s, wx, wz);
                let open = self.entrance(wx, wz) && h > SEA + 3;
                let depth_soil = 3 + (rnd * 2.0) as i32;
                let idx = |y: i32| (y * CS * CS + z * CS + x) as usize;
                let steep = slope > 3.4 + rnd * 0.8;
                for y in 0..=h.max(SEA).min(H - 1) {
                    if y > h {
                        b[idx(y)] = if y == SEA && snowy && s.t < -0.5 { GLACE } else { EAU } as u16;
                        continue;
                    }
                    let d = h - y;
                    let mut m = if y < 50 + (rnd * 5.0) as i32 + (8.0 * n2(self.seed ^ 0x71, wx as f32 / 40.0, wz as f32 / 40.0)) as i32 { ARDOISE } else { ROCHE };
                    if d < depth_soil {
                        m = match s.biome {
                            Biome::Ocean => if h < SEA - 22 { GRAVIER } else if rnd > 0.985 { ARGILE } else { SABLE },
                            Biome::Plage => if slope > 2.6 { CRAIE } else { SABLE },
                            Biome::Dunes => SABLE,
                            Biome::Pics if steep || h > 176 => m,
                            _ if steep && h > SEA + 6 => m,
                            Biome::Marais if h <= SEA => ARGILE,
                            _ if h < SEA => if rnd > 0.6 { GRAVIER } else { SABLE },
                            _ => if d == 0 { HERBE } else { TERRE },
                        };
                        if snowy && d < 2 && slope < 6.0 && y >= SEA {
                            m = NEIGE;
                        }
                    } else if s.biome == Biome::Dunes && d < 26 {
                        m = GRES;
                    } else if (s.biome == Biome::Plage || (s.biome == Biome::Ocean && h > SEA - 20)) && d < 22 {
                        m = CRAIE;
                    } else if s.biome == Biome::Landes && d < 14 {
                        m = CRAIE;
                    }
                    // grottes
                    let guard = if h < SEA + 3 { 9 } else if open { -1 } else { 6 };
                    if y > 3 && d > guard {
                        let n = cave(x, y, z);
                        let deep = 1.0 - (y as f32 / 90.0).min(1.0);
                        let cheese = n[0] > 0.60 - 0.17 * deep;
                        let tube = n[1] * n[1] + n[2] * n[2] < 0.0075 + 0.004 * deep;
                        if cheese || tube {
                            m = if y <= 12 { EAU } else { AIR };
                        }
                    }
                    if y < 4 && y as f32 <= rnd * 3.5 {
                        m = SOCLE;
                    }
                    b[idx(y)] = m as u16;
                }
                if let Some((bot, top)) = s.isle {
                    let (bi, ti) = (bot.round() as i32, top.round() as i32);
                    for y in bi.max(1)..=ti.min(H - 2) {
                        let d = ti - y;
                        b[idx(y)] = if d == 0 { HERBE } else if d < 4 { TERRE } else if d < 9 { CRAIE } else { ROCHE } as u16;
                    }
                }
            }
        }
        self.ores(cx, cz, &mut b);
        self.decor(cx, cz, &mut b, &surf);
        crate::ruins::place(self, cx, cz, &mut b);

        let mut tint = Vec::with_capacity(64);
        for j in 0..8 {
            for i in 0..8 {
                let c = self.tint(sf(i * 4 + 2, j * 4 + 2));
                tint.push([(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]);
            }
        }
        (b, tint)
    }

    fn ores(&self, cx: i32, cz: i32, b: &mut [u16]) {
        let mut r = Rng::new((hash2(self.seed ^ 0xB0, cx, cz) as u64) << 8 | 5);
        // (bloc, veines par colonne, taille, ymin, ymax)
        for (m, n, size, lo, hi) in [
            (MIN_HOUILLE, 34, 14, 24, 170),
            (MIN_CUIVRE, 24, 9, 18, 110),
            (MIN_FER, 20, 8, 5, 78),
            (MIN_LUMINITE, 8, 6, 4, 40),
            (ARGILE, 5, 26, 50, 74),
            (GRAVIER, 7, 26, 20, 90),
        ] {
            for _ in 0..n {
                let (mut x, mut y, mut z) = (r.range(0.0, 32.0), r.range(lo as f32, hi as f32), r.range(0.0, 32.0));
                let (dx, dy, dz) = (r.range(-1.0, 1.0), r.range(-0.6, 0.6), r.range(-1.0, 1.0));
                let k = r.int(size / 2, size);
                for _ in 0..k {
                    x += dx * 0.7 + r.range(-0.8, 0.8);
                    y += dy * 0.7 + r.range(-0.8, 0.8);
                    z += dz * 0.7 + r.range(-0.8, 0.8);
                    let (i, j, l) = (x as i32, y as i32, z as i32);
                    if x < 0.0 || z < 0.0 || i >= CS || l >= CS || j < 2 || j >= H {
                        continue;
                    }
                    let p = &mut b[(j * CS * CS + l * CS + i) as usize];
                    if *p == ROCHE as u16 || *p == ARDOISE as u16 {
                        *p = m as u16;
                    }
                }
            }
        }
    }

    fn decor(&self, cx: i32, cz: i32, b: &mut [u16], surf: &[Surf]) {
        let (ox, oz) = (cx * CS, cz * CS);
        const W: usize = CS as usize + 2;
        let mut p = Painter { b, ox, oz };
        // --- arbres : une graine par cellule de 5 blocs, y compris hors de la colonne
        let r = 10;
        let c0 = |v: i32| v.div_euclid(5);
        for gz in c0(oz - r)..=c0(oz + CS + r) {
            for gx in c0(ox - r)..=c0(ox + CS + r) {
                let hh = hash2(self.seed ^ 0x7E, gx, gz);
                let mut rg = Rng::new((hh as u64) << 3 | 1);
                let (x, z) = (gx * 5 + rg.int(0, 4), gz * 5 + rg.int(0, 4));
                let roll = rg.f();
                if roll > 0.75 {
                    continue;
                }
                let inside = x >= ox - 1 && z >= oz - 1 && x <= ox + CS && z <= oz + CS;
                let s = if inside { surf[(z - oz + 1) as usize * W + (x - ox + 1) as usize] } else { self.surf(x, z) };
                let grove = n2(self.seed ^ 0x7F, x as f32 / 48.0, z as f32 / 48.0);
                if let Some((bot, top)) = s.isle {
                    if top - bot > 9.0 && roll < 0.22 {
                        let y = top.round() as i32 + 1;
                        if rg.f() < 0.5 { tree_saule(&mut p, &mut rg, x, y, z) } else { tree_aubier(&mut p, &mut rg, x, y, z) }
                    }
                }
                let y = s.h.round() as i32 + 1;
                if y <= SEA || y > 200 || self.entrance(x, z) || crate::ruins::bare(self, x, z) {
                    continue;
                }
                let slope = (self.surf(x + 2, z).h - s.h).abs().max((self.surf(x, z + 2).h - s.h).abs());
                if slope > 4.2 {
                    continue;
                }
                match s.biome {
                    Biome::Foret if roll < 0.40 + 0.25 * grove => {
                        if rg.f() < 0.70 { tree_cuivre(&mut p, &mut rg, x, y, z) } else { tree_aubier(&mut p, &mut rg, x, y, z) }
                    }
                    Biome::Prairie if roll < 0.035 + 0.16 * smooth(0.25, 0.6, grove) => tree_aubier(&mut p, &mut rg, x, y, z),
                    Biome::Pinede if roll < 0.36 + 0.25 * grove => tree_pin(&mut p, &mut rg, x, y, z),
                    Biome::Landes if roll < 0.012 => tree_pin(&mut p, &mut rg, x, y, z),
                    Biome::Landes if roll > 0.74 => standing_stone(&mut p, &mut rg, x, y, z),
                    Biome::Marais if roll < 0.13 => tree_saule(&mut p, &mut rg, x, y, z),
                    Biome::Marais if roll < 0.21 => tree_champi(&mut p, &mut rg, x, y, z),
                    Biome::Pics if roll < 0.10 && s.h < 150.0 => tree_pin(&mut p, &mut rg, x, y, z),
                    Biome::Dunes if roll < 0.05 => {
                        let n = rg.int(2, 5);
                        for i in 0..n {
                            p.set(x, y + i, z, AIGUILLON);
                        }
                        if n > 3 {
                            let (dx, dz) = [(1, 0), (-1, 0), (0, 1), (0, -1)][rg.int(0, 3) as usize];
                            p.set(x + dx, y + 1, z + dz, AIGUILLON);
                            p.set(x + dx, y + 2, z + dz, AIGUILLON);
                        }
                    }
                    _ => {}
                }
            }
        }
        // --- petites plantes et vie des grottes
        for z in 0..CS {
            for x in 0..CS {
                let (wx, wz) = (ox + x, oz + z);
                let s = &surf[(z + 1) as usize * W + (x + 1) as usize];
                let h = s.h.round() as i32;
                let u = unit(hash2(self.seed ^ 0x33, wx, wz));
                let k = unit(hash2(self.seed ^ 0x34, wx, wz));
                let patch = n2(self.seed ^ 0x35, wx as f32 / 14.0, wz as f32 / 14.0);
                let mut tops = [h, -1];
                if let Some((_, t)) = s.isle {
                    tops[1] = t.round() as i32;
                }
                for (i, &h) in tops.iter().enumerate() {
                    if h < 0 || h >= H - 2 {
                        continue;
                    }
                    let ground = id(p.get(wx, h, wz));
                    let above = id(p.get(wx, h + 1, wz));
                    if i == 1 && ground == HERBE && above == AIR {
                        let m = if u < 0.35 { HERBES } else if u < 0.40 { FLEUR_B } else if u < 0.43 { FLEUR_A } else { AIR };
                        p.set(wx, h + 1, wz, m);
                        continue;
                    }
                    if ground == HERBE && above == AIR {
                        let (grass, fl) = match s.biome {
                            Biome::Prairie => (0.42 + 0.3 * patch, 0.05 + 0.16 * smooth(0.3, 0.6, patch)),
                            Biome::Foret => (0.22, 0.02),
                            Biome::Landes => (0.20, 0.22 + 0.4 * smooth(0.0, 0.5, patch)),
                            Biome::Marais => (0.34, 0.02),
                            Biome::Pinede => (0.16, 0.01),
                            _ => (0.12, 0.01),
                        };
                        let m = if u < grass {
                            if (s.biome == Biome::Foret || s.biome == Biome::Pinede) && k < 0.6 { FOUGERE } else { HERBES }
                        } else if u < grass + fl {
                            match s.biome {
                                Biome::Landes => FLEUR_C,
                                Biome::Prairie => if patch > 0.45 || k < 0.6 { FLEUR_A } else { FLEUR_B },
                                _ => FLEUR_B,
                            }
                        } else if u > 0.992 && matches!(s.biome, Biome::Prairie | Biome::Foret | Biome::Landes | Biome::Marais) {
                            BUISSON
                        } else if u > 0.975 && matches!(s.biome, Biome::Marais | Biome::Foret) {
                            CHAMPI_PETIT
                        } else {
                            AIR
                        };
                        let mt = if m == BUISSON { 1 } else { 0 };
                        if m != AIR {
                            p.set_state(wx, h + 1, wz, state(m, mt));
                        }
                    } else if ground == SABLE && above == AIR && s.biome == Biome::Dunes && u < 0.012 {
                        p.set(wx, h + 1, wz, BUISSON_SEC);
                    } else if h < SEA && above == EAU && matches!(ground, SABLE | GRAVIER | ARGILE | HERBE) {
                        let depth = SEA - h;
                        if depth == 1 && u < 0.12 && patch > 0.0 {
                            // roseaux : un pied dans l'eau, un au-dessus
                            p.set(wx, h + 2, wz, ROSEAU);
                        } else if depth > 4 && patch > 0.15 && u < 0.35 {
                            let n = (1.0 + k * (depth - 3).min(9) as f32) as i32;
                            for i in 1..=n {
                                p.set(wx, h + i, wz, ALGUE);
                            }
                        } else if depth > 3 && depth < 24 && patch < -0.3 && s.t > -0.05 && u < 0.3 {
                            p.set(wx, h + 1, wz, CORAIL);
                        }
                    }
                }
                // sols de grotte
                let mut below = AIR;
                for y in 5..h - 4 {
                    let c = id(p.get(wx, y, wz));
                    let rock = |m: u8| m == ROCHE || m == ARDOISE;
                    if c == AIR && rock(below) {
                        let q = unit(hash3(self.seed ^ 0x36, wx, y, wz));
                        let g = n3(self.seed ^ 0x37, wx as f32 / 24.0, y as f32 / 24.0, wz as f32 / 24.0);
                        match self.under(wx, y, wz) {
                            Under::Jardin => {
                                if g > -0.35 { p.set(wx, y - 1, wz, MOUSSE); }
                                let m = if q < 0.07 { CHAMPI_PETIT } else if q < 0.16 && g > -0.2 { FOUGERE } else { AIR };
                                if m != AIR { p.set(wx, y, wz, m); }
                                if q > 0.985 && (6..26).contains(&x) && (6..26).contains(&z) {
                                    let room = (0..16).take_while(|k| id(p.get(wx, y + k, wz)) == AIR).count() as i32;
                                    if room > 7 { cave_champi(&mut p, wx, y, wz, room, hash3(self.seed ^ 0x38, wx, y, wz)); }
                                }
                            }
                            Under::Geode => {
                                if g > -0.1 { p.set(wx, y - 1, wz, AMETHE); }
                                if q < 0.05 + 0.2 * smooth(0.0, 0.4, g) { p.set(wx, y, wz, CRISTAL); }
                            }
                            Under::Braise => {
                                let f = n3(self.seed ^ 0x39, wx as f32 / 9.0, y as f32 / 9.0, wz as f32 / 9.0);
                                if f.abs() < 0.07 || f > 0.5 { p.set(wx, y - 1, wz, MAGMA); } else if q < 0.03 { p.set(wx, y, wz, STALAGMITE); }
                            }
                            Under::Concretions => {
                                if q < 0.05 { p.set(wx, y, wz, STALAGMITE); } else if g > 0.42 && q < 0.13 { p.set(wx, y, wz, CHAMPI_PETIT); }
                                if q > 0.982 && (6..26).contains(&x) && (6..26).contains(&z) {
                                    let room = (0..34).take_while(|k| id(p.get(wx, y + k, wz)) == AIR).count() as i32;
                                    if (8..33).contains(&room) { pillar(&mut p, wx, y, wz, room, hash3(self.seed ^ 0x38, wx, y, wz)); }
                                }
                            }
                        }
                    } else if rock(c) && below == AIR {
                        // voûtes
                        let q = unit(hash3(self.seed ^ 0x3A, wx, y, wz));
                        match self.under(wx, y, wz) {
                            Under::Jardin if q < 0.06 => {
                                let n = 1 + (q * 120.0) as i32 % 7;
                                for k in 1..=n { if id(p.get(wx, y - k, wz)) != AIR || id(p.get(wx, y - k - 1, wz)) != AIR { break; } p.set(wx, y - k, wz, LIANE); }
                            }
                            Under::Geode if n3(self.seed ^ 0x37, wx as f32 / 11.0, y as f32 / 11.0, wz as f32 / 11.0) > 0.05 => p.set(wx, y, wz, AMETHE),
                            Under::Concretions | Under::Braise if q < 0.10 => p.set(wx, y - 1, wz, STALACTITE),
                            _ => {}
                        }
                    }
                    below = c;
                }
            }
        }
    }

    /// Milieu souterrain.
    pub fn under(&self, x: i32, y: i32, z: i32) -> Under {
        let a = n3(self.seed ^ 0x3B, x as f32 / 78.0, y as f32 / 46.0, z as f32 / 78.0);
        let b = n3(self.seed ^ 0x3C, x as f32 / 64.0, y as f32 / 40.0, z as f32 / 64.0);
        if a > 0.10 { Under::Jardin } else if a < -0.20 && y < 62 { Under::Geode } else if b > 0.16 && y < 44 { Under::Braise } else { Under::Concretions }
    }
    /// Cherche un point d'apparition agréable près de l'origine.
    pub fn spawn(&self) -> (i32, i32) {
        let mut best = (f32::MIN, 0, 0);
        for i in 0..900 {
            let a = i as f32 * 2.399_963;
            let r = 14.0 * (i as f32).sqrt();
            let (x, z) = ((a.cos() * r) as i32, (a.sin() * r) as i32);
            let s = self.surf(x, z);
            if s.isle.is_some() || self.entrance(x, z) || s.h < SEA as f32 + 4.0 || s.h > SEA as f32 + 34.0 {
                continue;
            }
            let mut score = -r * 0.012;
            score += match s.biome {
                Biome::Prairie => 4.0,
                Biome::Foret => 1.5,
                Biome::Landes => 0.5,
                _ => -6.0,
            };
            // belle vue : variété alentour, forêt et eau proches
            for (dx, dz) in [(60, 0), (-60, 0), (0, 60), (0, -60)] {
                let q = self.surf(x + dx, z + dz);
                score += match q.biome {
                    Biome::Foret => 0.9,
                    Biome::Ocean | Biome::Plage => 0.6,
                    Biome::Pics => 0.7,
                    _ => 0.0,
                };
                score += ((q.h - s.h).abs() * 0.02).min(0.6);
            }
            if score > best.0 {
                best = (score, x, z);
            }
        }
        (best.1, best.2)
    }
}
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

/// Écrit dans une colonne en ignorant ce qui dépasse.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Under {
    Jardin,
    Geode,
    Braise,
    Concretions,
}
pub struct Painter<'a> {
    pub b: &'a mut [u16],
    pub ox: i32,
    pub oz: i32,
}
impl Painter<'_> {
    fn i(&self, x: i32, y: i32, z: i32) -> Option<usize> {
        let (lx, lz) = (x - self.ox, z - self.oz);
        ((0..CS).contains(&lx) && (0..CS).contains(&lz) && (0..H).contains(&y)).then(|| (y * CS * CS + lz * CS + lx) as usize)
    }
    pub fn get(&self, x: i32, y: i32, z: i32) -> u16 {
        self.i(x, y, z).map_or(0, |i| self.b[i])
    }
    pub fn set(&mut self, x: i32, y: i32, z: i32, m: u8) {
        self.set_state(x, y, z, m as u16);
    }
    pub fn set_state(&mut self, x: i32, y: i32, z: i32, s: u16) {
        if let Some(i) = self.i(x, y, z) {
            self.b[i] = s;
        }
    }
    /// Pose seulement dans le vide ou la petite végétation (feuillage).
    pub fn soft(&mut self, x: i32, y: i32, z: i32, m: u8) {
        if let Some(i) = self.i(x, y, z) {
            if matches!(id(self.b[i]), AIR | HERBES | FOUGERE | FLEUR_A | FLEUR_B | FLEUR_C) {
                self.b[i] = m as u16;
            }
        }
    }
    fn blob(&mut self, c: [f32; 3], r: [f32; 3], m: u8, rg: &mut Rng) {
        let salt = rg.next();
        for y in (c[1] - r[1]).floor() as i32..=(c[1] + r[1]).ceil() as i32 {
            for z in (c[2] - r[2]).floor() as i32..=(c[2] + r[2]).ceil() as i32 {
                for x in (c[0] - r[0]).floor() as i32..=(c[0] + r[0]).ceil() as i32 {
                    let d = ((x as f32 - c[0]) / r[0]).powi(2) + ((y as f32 - c[1]) / r[1]).powi(2) + ((z as f32 - c[2]) / r[2]).powi(2);
                    if d < 0.78 + 0.34 * unit(hash3(salt, x, y, z)) {
                        self.soft(x, y, z, m);
                    }
                }
            }
        }
    }
}

pub fn tree_aubier(p: &mut Painter, r: &mut Rng, x: i32, y: i32, z: i32) {
    let big = r.f() < 0.12;
    let h = if big { r.int(9, 12) } else { r.int(5, 7) };
    let (fx, fz) = (x as f32, z as f32);
    let k = if big { 1.55 } else { 1.0 };
    p.blob([fx, (y + h) as f32, fz], [3.1 * k, 2.4 * k, 3.1 * k], FEUILLES_AUBIER, r);
    for _ in 0..if big { 5 } else { 2 } {
        let a = r.range(0.0, 6.28);
        let d = 2.0 * k;
        p.blob([fx + a.cos() * d, (y + h) as f32 - r.range(0.2, 1.6) * k, fz + a.sin() * d], [2.2 * k, 1.6 * k, 2.2 * k], FEUILLES_AUBIER, r);
        if big {
            for i in 0..4 {
                let q = i as f32;
                p.set(x + (a.cos() * q) as i32, y + h - 5 + i, z + (a.sin() * q) as i32, TRONC_AUBIER);
            }
        }
    }
    for i in -1..h {
        p.set(x, y + i, z, TRONC_AUBIER);
        if big {
            p.set(x + 1, y + i, z, TRONC_AUBIER);
            p.set(x, y + i, z + 1, TRONC_AUBIER);
            p.set(x + 1, y + i, z + 1, TRONC_AUBIER);
        }
    }
}
pub fn tree_cuivre(p: &mut Painter, r: &mut Rng, x: i32, y: i32, z: i32) {
    // silhouette en ombrelles étagées
    let h = r.int(8, 14);
    let (fx, fz) = (x as f32, z as f32);
    let n = if h > 11 { 3 } else { 2 };
    for i in 0..n {
        let yy = (y + h) as f32 - i as f32 * 3.4;
        let a = r.range(0.0, 6.28);
        let off = if i == 0 { 0.0 } else { 1.6 };
        let rad = 3.0 + i as f32 * 0.7 + r.range(-0.3, 0.5);
        p.blob([fx + a.cos() * off, yy, fz + a.sin() * off], [rad, 1.35, rad], FEUILLES_CUIVRE, r);
    }
    for i in -1..h {
        p.set(x, y + i, z, TRONC_CUIVRE);
    }
}
pub fn tree_pin(p: &mut Painter, r: &mut Rng, x: i32, y: i32, z: i32) {
    let h = r.int(9, 17);
    let base = r.int(2, 3);
    for i in base..=h + 1 {
        let t = (i - base) as f32 / (h + 1 - base) as f32;
        let layer = (i - base) % 3;
        let rad = (1.0 - t) * (h as f32 * 0.27) + [0.9, 0.35, -0.2][layer as usize];
        let ri = rad.ceil() as i32;
        for dz in -ri..=ri {
            for dx in -ri..=ri {
                if ((dx * dx + dz * dz) as f32) < rad * rad + 0.4 {
                    p.soft(x + dx, y + i, z + dz, FEUILLES_PIN);
                }
            }
        }
    }
    p.soft(x, y + h + 2, z, FEUILLES_PIN);
    for i in -1..h {
        p.set(x, y + i, z, TRONC_PIN);
    }
}
pub fn tree_saule(p: &mut Painter, r: &mut Rng, x: i32, y: i32, z: i32) {
    let h = r.int(6, 9);
    let (fx, fz) = (x as f32, z as f32);
    let rad = r.range(3.6, 4.8);
    p.blob([fx, (y + h) as f32, fz], [rad, 2.0, rad], FEUILLES_SAULE, r);
    p.blob([fx, (y + h) as f32 + 1.2, fz], [rad * 0.6, 1.8, rad * 0.6], FEUILLES_SAULE, r);
    // rideaux de feuilles pendantes
    let ri = rad.ceil() as i32;
    for dz in -ri..=ri {
        for dx in -ri..=ri {
            let d = ((dx * dx + dz * dz) as f32).sqrt();
            if d > rad - 1.5 && d < rad + 0.2 && r.f() < 0.55 {
                for i in 0..r.int(2, h - 2) {
                    p.soft(x + dx, y + h - 1 - i, z + dz, FEUILLES_SAULE);
                }
            }
        }
    }
    for i in -1..h {
        p.set(x, y + i, z, TRONC_SAULE);
    }
}
pub fn tree_champi(p: &mut Painter, r: &mut Rng, x: i32, y: i32, z: i32) {
    let h = r.int(5, 11);
    let rad = r.range(2.6, 4.4);
    let ri = rad.ceil() as i32;
    for dy in 0..3 {
        let rr = rad * [1.0, 0.82, 0.45][dy as usize];
        for dz in -ri..=ri {
            for dx in -ri..=ri {
                let d = ((dx * dx + dz * dz) as f32).sqrt();
                if d < rr + 0.2 {
                    p.set(x + dx, y + h + dy, z + dz, CHAMPI_CHAPEAU);
                } else if dy == 0 && d < rad + 0.9 {
                    p.set(x + dx, y + h - 1, z + dz, CHAMPI_CHAPEAU);
                }
            }
        }
    }
    for i in -1..h {
        p.set(x, y + i, z, CHAMPI_PIED);
    }
}
/// Lampignon géant de grotte, à la mesure de la voûte.
fn cave_champi(p: &mut Painter, x: i32, y: i32, z: i32, room: i32, h: u32) {
    let n = (4 + (h % 7) as i32).min(room - 3);
    let r = 2 + (h >> 4 & 1) as i32 + (n > 7) as i32;
    for dz in -r..=r {
        for dx in -r..=r {
            let d = dx * dx + dz * dz;
            if d <= r * r + 1 {
                let edge = d > (r - 1) * (r - 1);
                p.soft(x + dx, y + n - edge as i32, z + dz, CHAMPI_CHAPEAU);
                if edge && (h >> (dx & 7) & 3) == 0 { p.soft(x + dx, y + n - 2, z + dz, LIANE); }
            }
        }
    }
    for i in 0..n { p.set(x, y + i, z, CHAMPI_PIED); }
}
/// Colonne naturelle : deux cônes qui se rejoignent.
fn pillar(p: &mut Painter, x: i32, y: i32, z: i32, room: i32, h: u32) {
    let r0 = 1.6 + (h & 3) as f32 * 0.6 + room as f32 * 0.04;
    for i in -2..room + 2 {
        let t = (i as f32 / room as f32 * 2.0 - 1.0).abs().min(1.2);
        let r = 0.7 + r0 * t * t * t.sqrt();
        let c = r.ceil() as i32;
        for dz in -c..=c {
            for dx in -c..=c {
                let j = unit(hash3(h, x + dx, i, z + dz)) * 0.5;
                if ((dx * dx + dz * dz) as f32).sqrt() < r + j - 0.2 { p.soft(x + dx, y + i, z + dz, if i % 9 < 2 { CRAIE } else if y < 50 { ARDOISE } else { ROCHE }); }
            }
        }
    }
}
fn standing_stone(p: &mut Painter, r: &mut Rng, x: i32, y: i32, z: i32) {
    let h = r.int(2, 6);
    let along = r.f() < 0.5;
    for i in -2..h {
        for w in 0..2 {
            if i == h - 1 && w == 1 && r.f() < 0.6 {
                continue;
            }
            p.set(x + if along { w } else { 0 }, y + i, z + if along { 0 } else { w }, if i == 1 && h > 4 { BRIQUE_ANC } else { ARDOISE });
        }
    }
}
