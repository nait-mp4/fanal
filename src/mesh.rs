//! Transformation des sections en géométrie : quads compacts fusionnés + sommets détaillés.
use crate::blocks::*;
use crate::gen::{Gen, SEA};
use crate::noise::{hash3, unit};
use crate::world::{li, Sec};

pub struct Input {
    pub secs: [(Sec, Sec); 27],
    pub org: [i32; 3],
}
/// Sommet détaillé (16 octets) : plantes, formes sculptées, eau.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Default, Debug)]
pub struct DV {
    pub p: [u16; 3],
    /// normale (4 bits) | balancement (2 bits) | teinte (1 bit) | drapeaux
    pub n: u16,
    pub tex: u16,
    /// ciel | rouge | vert | bleu, 4 bits chacun
    pub light: u16,
    pub uv: [u8; 2],
    pub ao: u8,
    pub x: u8,
}
#[derive(Default)]
pub struct MeshOut {
    /// quads opaques triés par face
    pub quads: Vec<[u32; 4]>,
    pub dirs: [u32; 7],
    pub cut: Vec<[u32; 4]>,
    pub phase: Vec<[u32; 4]>,
    pub detail: Vec<DV>,
    /// touffes de feuillage, dessinées seulement de près
    pub fluff: Vec<DV>,
    pub water: Vec<DV>,
    pub sky: bool,
    /// contient des vitraux : le soleil y prend couleur
    pub vit: bool,
    /// sources de lumière fortes, en coordonnées monde
    pub lamps: Vec<[i32; 3]>,
}

const P: usize = 34;
#[inline(always)]
fn pi(x: i32, y: i32, z: i32) -> usize {
    ((y + 1) as usize * P + (z + 1) as usize) * P + (x + 1) as usize
}
pub const DIR: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
/// Axes (a, b) du plan de chaque face, en coordonnées positives.
const AX: [[[i32; 3]; 2]; 6] = [
    [[0, 0, 1], [0, 1, 0]],
    [[0, 0, 1], [0, 1, 0]],
    [[1, 0, 0], [0, 0, 1]],
    [[1, 0, 0], [0, 0, 1]],
    [[1, 0, 0], [0, 1, 0]],
    [[1, 0, 0], [0, 1, 0]],
];

pub struct Vol {
    b: Vec<u16>,
    l: Vec<u16>,
}
impl Vol {
    #[inline(always)]
    pub fn b(&self, x: i32, y: i32, z: i32) -> u16 {
        self.b[pi(x, y, z)]
    }
}

fn avg(sum: [u32; 4], n: u32) -> u16 {
    if n == 0 {
        return 0;
    }
    let f = |v: u32| ((v * 2 + n) / (2 * n)).min(15) as u16;
    f(sum[0]) << 12 | f(sum[1]) << 8 | f(sum[2]) << 4 | f(sum[3])
}
fn add(s: &mut [u32; 4], l: u16) {
    s[0] += (l >> 12) as u32;
    s[1] += (l >> 8 & 15) as u32;
    s[2] += (l >> 4 & 15) as u32;
    s[3] += (l & 15) as u32;
}

pub fn build(inp: &Input) -> MeshOut {
    let mut v = Vol { b: vec![0; P * P * P], l: vec![0; P * P * P] };
    for y in -1..33i32 {
        for z in -1..33i32 {
            let (sy, sz) = (((y + 32) >> 5) as usize, ((z + 32) >> 5) as usize);
            for x in -1..33i32 {
                let sx = ((x + 32) >> 5) as usize;
                let s = &inp.secs[sy * 9 + sz * 3 + sx];
                let (i, j) = (pi(x, y, z), li(x, y, z));
                v.b[i] = s.0.get(j);
                v.l[i] = s.1.get(j);
            }
        }
    }
    build_vol(&v, inp.org)
}
/// Maille un petit volume libre (aéronefs, icônes) placé à l'origine.
pub fn build_small(get: &dyn Fn(i32, i32, i32) -> (u16, u16)) -> MeshOut {
    let mut v = Vol { b: vec![0; P * P * P], l: vec![0; P * P * P] };
    for y in -1..33 {
        for z in -1..33 {
            for x in -1..33 {
                let (b, l) = get(x, y, z);
                v.b[pi(x, y, z)] = b;
                v.l[pi(x, y, z)] = l;
            }
        }
    }
    build_vol(&v, [0; 3])
}

fn build_vol(v: &Vol, org: [i32; 3]) -> MeshOut {
    let f = flat();
    let op: Vec<bool> = v.b.iter().map(|b| opaque(f, *b)).collect();
    let mut out = MeshOut::default();
    let tb = table();

    // --- faces de cubes, par direction, avec fusion des zones uniformes
    let mut face_buf: Vec<(u64, u64)> = vec![(0, 0); 1024];
    for (d, dir) in DIR.iter().enumerate() {
        out.dirs[d] = out.quads.len() as u32;
        let [a, b] = AX[d];
        for w in 0..32 {
            let mut any = false;
            for bb in 0..32 {
                for aa in 0..32 {
                    let c = [
                        a[0] * aa + b[0] * bb + dir[0].abs() * w,
                        a[1] * aa + b[1] * bb + dir[1].abs() * w,
                        a[2] * aa + b[2] * bb + dir[2].abs() * w,
                    ];
                    let i = pi(c[0], c[1], c[2]);
                    let s = v.b[i];
                    let slot = &mut face_buf[(bb * 32 + aa) as usize];
                    slot.0 = 0;
                    let bid = id(s);
                    if bid == 0 {
                        continue;
                    }
                    let k = tb[bid as usize].kind;
                    let is_op = op[i];
                    if !is_op && k != Kind::Leaves && k != Kind::Phase {
                        continue;
                    }
                    let n = [c[0] + dir[0], c[1] + dir[1], c[2] + dir[2]];
                    let ni = pi(n[0], n[1], n[2]);
                    if op[ni] {
                        continue;
                    }
                    if k == Kind::Leaves && id(v.b[ni]) == bid {
                        continue;
                    }
                    let tex = face_tex(s, d) as u64;
                    if k == Kind::Phase {
                        let l = v.l[i] as u64;
                        out.phase.push(pack(c, d, 1, 1, tex as u32, 0xFF, bid as u32 & 1, l | l << 16 | l << 32 | l << 48));
                        continue;
                    }
                    // lumière lissée et occlusion aux quatre coins
                    let mut ls = 0u64;
                    let mut ao = 0u64;
                    for (ci, (da, db)) in [(-1, -1), (1, -1), (1, 1), (-1, 1)].into_iter().enumerate() {
                        let q = |ka: i32, kb: i32| pi(n[0] + a[0] * ka + b[0] * kb, n[1] + a[1] * ka + b[1] * kb, n[2] + a[2] * ka + b[2] * kb);
                        let (s1, s2, s3) = (q(da, 0), q(0, db), q(da, db));
                        let (o1, o2, o3) = (op[s1], op[s2], op[s3]);
                        let mut sum = [0u32; 4];
                        let mut cnt = 1;
                        add(&mut sum, v.l[ni]);
                        if !o1 {
                            add(&mut sum, v.l[s1]);
                            cnt += 1;
                        }
                        if !o2 {
                            add(&mut sum, v.l[s2]);
                            cnt += 1;
                        }
                        if !o3 && !(o1 && o2) {
                            add(&mut sum, v.l[s3]);
                            cnt += 1;
                        }
                        ls |= (avg(sum, cnt) as u64) << (ci * 16);
                        let occ = if o1 && o2 { 0 } else { 3 - o1 as u64 - o2 as u64 - o3 as u64 };
                        ao |= occ << (ci * 2);
                    }
                    let fl = d_tint(bid) as u64;
                    if ls >> 12 & 15 > 0 || ls >> 28 & 15 > 0 {
                        out.sky = true;
                    }
                    *slot = (1 | tex << 1 | ao << 12 | fl << 20 | (k == Kind::Leaves) as u64 * (1 << 22) | (bid as u64) << 24, ls);
                    any = true;
                }
            }
            if !any {
                continue;
            }
            for bb in 0..32usize {
                let mut aa = 0usize;
                while aa < 32 {
                    let k = face_buf[bb * 32 + aa];
                    if k.0 == 0 {
                        aa += 1;
                        continue;
                    }
                    let ao = (k.0 >> 12 & 255) as u32;
                    let l0 = k.1 & 0xFFFF;
                    let uniform = matches!(ao, 0 | 0x55 | 0xAA | 0xFF) && k.1 == l0 | l0 << 16 | l0 << 32 | l0 << 48;
                    let (mut w1, mut h1) = (1, 1);
                    if uniform {
                        while aa + w1 < 32 && face_buf[bb * 32 + aa + w1] == k {
                            w1 += 1;
                        }
                        'g: while bb + h1 < 32 {
                            for q in 0..w1 {
                                if face_buf[(bb + h1) * 32 + aa + q] != k {
                                    break 'g;
                                }
                            }
                            h1 += 1;
                        }
                        for j in 0..h1 {
                            for q in 0..w1 {
                                face_buf[(bb + j) * 32 + aa + q].0 = 0;
                            }
                        }
                    }
                    let c = [
                        a[0] * aa as i32 + b[0] * bb as i32 + dir[0].abs() * w,
                        a[1] * aa as i32 + b[1] * bb as i32 + dir[1].abs() * w,
                        a[2] * aa as i32 + b[2] * bb as i32 + dir[2].abs() * w,
                    ];
                    let q = pack(c, d, w1 as u32, h1 as u32, (k.0 >> 1 & 0x3FF) as u32, ao, (k.0 >> 20 & 3) as u32, k.1);
                    if k.0 >> 22 & 1 == 1 {
                        out.cut.push(q);
                    } else {
                        out.quads.push(q);
                    }
                    aa += w1;
                }
            }
        }
    }
    out.dirs[6] = out.quads.len() as u32;

    // --- tout ce qui n'est pas un cube plein
    let mut bx = vec![];
    for y in 0..32 {
        for z in 0..32 {
            for x in 0..32 {
                let i = pi(x, y, z);
                let s = v.b[i];
                if s == 0 {
                    continue;
                }
                if emission(f, s)[0] >= 12 && (id(s) != RAYON || (x + y + z) % 6 == 0) {
                    out.lamps.push([x + org[0], y + org[1], z + org[2]]);
                }
                if op[i] {
                    continue;
                }
                let bid = id(s);
                let d = &tb[bid as usize];
                let mut e = Emit { v, op: &op, x, y, z, org };
                match d.kind {
                    Kind::Air | Kind::Phase => {}
                    Kind::Leaves => {
                        let open = DIR.iter().any(|n| {
                            let j = pi(x + n[0], y + n[1], z + n[2]);
                            !op[j] && tb[id(v.b[j]) as usize].kind != Kind::Leaves
                        });
                        if open {
                            e.fluff(&mut out.fluff, tx::TOUFFE + (bid - FEUILLES_AUBIER) as u16);
                        }
                    }
                    Kind::Water => e.water(&mut out.water),
                    Kind::Cross | Kind::Crop => {
                        if wet(s) {
                            e.water(&mut out.water);
                        }
                        let mut t = d.tex[0];
                        if bid == BUISSON && meta(s) & 1 == 1 {
                            t = tx::BUISSON_B;
                        }
                        if bid == BLE {
                            t += (meta(s) & 3) as u16;
                        }
                        e.cross(&mut out.detail, t, d.tint, bid);
                    }
                    Kind::Torch => {
                        let m = meta(s) & 7;
                        let g = [0.4375, 0.0, 0.4375, 0.5625, 0.625, 0.5625];
                        let mut b = g;
                        if m > 0 {
                            let (ox, oz) = [(0.0, -0.36), (0.36, 0.0), (0.0, 0.36), (-0.36, 0.0)][(m - 1) as usize];
                            b = [g[0] + ox, 0.22, g[2] + oz, g[3] + ox, 0.845, g[5] + oz];
                        }
                        e.boxed(&mut out.detail, b, g, [tx::TORCHE; 6], false, false);
                    }
                    Kind::Lamp => {
                        let on = meta(s) & 1 == 0;
                        let t = if on { tx::LANT_ON } else { tx::LANT_OFF };
                        let o = if meta(s) & 2 != 0 { 0.35 } else { 0.0 };
                        let full = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
                        e.boxed(&mut out.detail, [0.28, o + 0.03, 0.28, 0.72, o + 0.5, 0.72], full, [t, t, tx::METAL, tx::METAL, t, t], false, false);
                        e.boxed(&mut out.detail, [0.23, o, 0.23, 0.77, o + 0.05, 0.77], full, [tx::METAL; 6], false, false);
                        e.boxed(&mut out.detail, [0.23, o + 0.5, 0.23, 0.77, o + 0.56, 0.77], full, [tx::METAL; 6], false, false);
                        e.boxed(&mut out.detail, [0.38, o + 0.56, 0.38, 0.62, o + 0.64, 0.62], full, [tx::METAL; 6], false, false);
                    }
                    Kind::Door => {
                        let b = door_box(s);
                        let t = if meta(s) & 1 == 1 { tx::PORTE_H } else { tx::PORTE_B };
                        e.boxed(&mut out.detail, b, b, [t; 6], false, false);
                    }
                    Kind::Ladder => {
                        let r = meta(s) >> 4 & 3;
                        let b = rot_box([0.0, 0.0, 0.05, 1.0, 1.0, 0.07], r);
                        e.boxed(&mut out.detail, b, b, [tx::ECHELLE; 6], false, true);
                    }
                    Kind::Bed => {
                        let r = meta(s) >> 4 & 3;
                        e.bed(&mut out.detail, r);
                    }
                    Kind::Chest => {
                        let mut t = d.tex;
                        t[FRONT[(meta(s) >> 4 & 3) as usize]] = tx::COFFRE_F;
                        let b = [0.0625, 0.0, 0.0625, 0.9375, 0.875, 0.9375];
                        e.boxed(&mut out.detail, b, [0.0, 0.0, 0.0, 1.0, 1.0, 1.0], t, false, false);
                    }
                    Kind::Chime => {
                        let b = |e: &mut Emit, o: &mut Vec<DV>, b: Box6, t: u16| e.box_faces(o, b, b, [t; 6], false, 0, 0);
                        let o = &mut out.detail;
                        for y in [0.0f32, 0.90] { b(&mut e, o, [0.18, y, 0.18, 0.82, y + 0.07, 0.82], tx::PLANCHES + 2); }
                        for (px, pz) in [(0.19f32, 0.19f32), (0.75, 0.19), (0.19, 0.75), (0.75, 0.75)] { b(&mut e, o, [px, 0.07, pz, px + 0.06, 0.90, pz + 0.06], tx::PLANCHES + 2); }
                        // plus la note est grave, plus le tube est long
                        let y = 0.12 + 0.32 * meta(s).min(14) as f32 / 14.0;
                        b(&mut e, o, [0.43, y, 0.43, 0.57, 0.84, 0.57], tx::METAL);
                        b(&mut e, o, [0.485, 0.84, 0.485, 0.515, 0.90, 0.515], tx::METAL);
                    }
                    Kind::Mirror => e.mirror(&mut out.detail, meta(s) >> 4 & 7),
                    Kind::Glass if shape(s).0 == 0 || !d.sculpt => {
                        // verre et glace : faces externes seulement
                        let mut hide = 0u8;
                        for (k, n) in DIR.iter().enumerate() {
                            let j = pi(x + n[0], y + n[1], z + n[2]);
                            let verre = |i: u8| i == VERRE || (VITRAIL_R..=VITRAIL_A).contains(&i);
                            if op[j] || id(v.b[j]) == bid || (verre(bid) && verre(id(v.b[j])) && shape(v.b[j]).0 == 0) {
                                hide |= 1 << k;
                            }
                        }
                        let u = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
                        let dst = if bid == GLACE || bid == VERRE || (VITRAIL_R..=VITRAIL_A).contains(&bid) { &mut out.water } else { &mut out.detail };
                        e.box_faces(dst, u, u, d.tex, false, hide, 0);
                    }
                    _ => {
                        if shape(s).0 == 3 {
                            e.slope(&mut out.detail, s, d);
                        } else {
                            bx.clear();
                            shape_boxes(s, &mut bx);
                            for b in &bx {
                                let dst = if d.kind == Kind::Glass { &mut out.water } else { &mut out.detail };
                                e.boxed(dst, *b, *b, d.tex, d.tint, false);
                            }
                        }
                    }
                }
            }
        }
    }
    out.vit = out.water.iter().any(|d| (tx::VITRAIL_R..=tx::VITRAIL_A).contains(&d.tex));
    if !out.sky {
        out.sky = out.detail.iter().chain(&out.water).any(|d| d.light >> 12 > 0);
    }
    out
}
fn d_tint(b: u8) -> u32 {
    (b == HERBE) as u32
}
fn pack(c: [i32; 3], face: usize, w: u32, h: u32, tex: u32, ao: u32, fl: u32, l: u64) -> [u32; 4] {
    let g = |k: u32| ao >> (k * 2) & 3;
    // choisit la diagonale qui interpole le mieux
    let lum = |k: u32| {
        let q = (l >> (k * 16)) as u32;
        (q >> 12 & 15) + (q >> 8 & 15) + (q >> 4 & 15) + g(k) * 5
    };
    let flip = (lum(0) + lum(2) < lum(1) + lum(3)) as u32;
    [
        c[0] as u32 | (c[1] as u32) << 5 | (c[2] as u32) << 10 | (face as u32) << 15 | (w - 1) << 18 | (h - 1) << 23 | flip << 28,
        tex | ao << 10 | fl << 18,
        l as u32,
        (l >> 32) as u32,
    ]
}

struct Emit<'a> {
    v: &'a Vol,
    op: &'a [bool],
    x: i32,
    y: i32,
    z: i32,
    org: [i32; 3],
}
/// Indices de normale du nuanceur : 0-5 faces, 6 feuillage, 8-15 pentes.
impl Emit<'_> {
    /// Lumière et occlusion interpolées au coin le plus proche.
    fn corner(&self, p: [f32; 3]) -> (u16, u8) {
        let mut acc = [0.0f32; 4];
        let mut ao = 0.0;
        for k in 0..8 {
            let c = [k & 1, k >> 1 & 1, k >> 2 & 1];
            let mut w = 1.0;
            for i in 0..3 {
                w *= if c[i] == 1 { p[i] } else { 1.0 - p[i] };
            }
            if w < 0.01 {
                continue;
            }
            let (mut sum, mut n, mut occ) = ([0u32; 4], 0, 0);
            for q in 0..8 {
                let j = pi(self.x + c[0] - (q & 1), self.y + c[1] - (q >> 1 & 1), self.z + c[2] - (q >> 2 & 1));
                if self.op[j] {
                    occ += 1;
                } else {
                    add(&mut sum, self.v.l[j]);
                    n += 1;
                }
            }
            for i in 0..4 {
                acc[i] += w * sum[i] as f32 / n.max(1) as f32;
            }
            ao += w * (1.0 - 0.13 * (occ as f32 - 1.0).max(0.0)).max(0.35);
        }
        let g = |v: f32| (v + 0.5).min(15.0) as u16;
        (g(acc[0]) << 12 | g(acc[1]) << 8 | g(acc[2]) << 4 | g(acc[3]), (ao * 255.0) as u8)
    }
    fn own(&self) -> u16 {
        self.v.l[pi(self.x, self.y, self.z)]
    }
    fn vert(&self, p: [f32; 3], n: u16, uv: [f32; 2], tex: u16, light: u16, ao: u8) -> DV {
        let q = |v: f32, o: i32| ((v + o as f32 + 4.0) * 512.0 + 0.5) as u16;
        DV {
            p: [q(p[0], self.x), q(p[1], self.y), q(p[2], self.z)],
            n,
            uv: [(uv[0] * 32.0 + 0.5) as u8, (uv[1] * 32.0 + 0.5) as u8],
            tex, light, ao, x: 0,
        }
    }
    fn boxed(&mut self, out: &mut Vec<DV>, b: Box6, uv: Box6, tex: [u16; 6], tint: bool, front_only: bool) {
        let mut hide = 0;
        for (k, n) in DIR.iter().enumerate() {
            let edge = [b[3] >= 1.0, b[0] <= 0.0, b[4] >= 1.0, b[1] <= 0.0, b[5] >= 1.0, b[2] <= 0.0][k];
            if edge && self.op[pi(self.x + n[0], self.y + n[1], self.z + n[2])] {
                hide |= 1 << k;
            }
        }
        if front_only {
            // plaque fine : on ne garde que la plus grande paire de faces
            let s = [b[3] - b[0], b[4] - b[1], b[5] - b[2]];
            let k = if s[0] < s[2] { 0 } else { 2 };
            hide = !(1 << (k * 2)) & 63;
        }
        self.box_faces(out, b, uv, tex, tint, hide, 0);
    }
    fn box_faces(&mut self, out: &mut Vec<DV>, b: Box6, uv: Box6, tex: [u16; 6], tint: bool, hide: u8, flags: u16) {
        for k in 0..6usize {
            if hide >> k & 1 == 1 {
                continue;
            }
            for c in face_corners(k) {
                let pick = |b: &Box6| [if c[0] == 1 { b[3] } else { b[0] }, if c[1] == 1 { b[4] } else { b[1] }, if c[2] == 1 { b[5] } else { b[2] }];
                let p = pick(&b);
                let u = pick(&uv);
                let t = match k {
                    0 => [1.0 - u[2], 1.0 - u[1]],
                    1 => [u[2], 1.0 - u[1]],
                    2 => [u[0], u[2]],
                    3 => [u[0], 1.0 - u[2]],
                    4 => [u[0], 1.0 - u[1]],
                    _ => [1.0 - u[0], 1.0 - u[1]],
                };
                let (l, ao) = self.corner(p);
                out.push(self.vert(p, k as u16 | (tint as u16) << 6 | flags, t, tex[k], l, ao));
            }
        }
    }
    /// Plaque polie : deux faces argentées, une tranche de laiton.
    fn mirror(&mut self, out: &mut Vec<DV>, o: u8) {
        let n = crate::optique::normale(o).as_vec3() * std::f32::consts::FRAC_1_SQRT_2;
        let axe = [glam::Vec3::Y, glam::Vec3::X, glam::Vec3::Z][(o as usize / 2).min(2)];
        let u = axe.cross(n);
        let code = [6u16, 7, 8, 10, 11, 9][(o as usize).min(5)];
        let c = glam::Vec3::splat(0.5);
        let (w, h, e) = (0.60, 0.44, 0.035);
        for (sg, k) in [(1.0f32, 0u16), (-1.0, 2)] {
            for (a, b, t) in [(-1.0f32, -1.0f32, [0.0, 1.0]), (1.0, -1.0, [1.0, 1.0]), (1.0, 1.0, [1.0, 0.0]), (-1.0, 1.0, [0.0, 0.0])] {
                let p = (c + u * a * sg * w + axe * b * h + n * sg * e).to_array();
                let (l, ao) = self.corner(p);
                out.push(self.vert(p, code | k << 6, t, tx::MIROIR, l, ao.max(200)));
            }
        }
        for (d, l, r) in [(u, w, axe * h), (-u, w, axe * h), (axe, h, u * w), (-axe, h, u * w)] {
            let f = (0..6).max_by(|a, b| { let g = |k: usize| d.dot(glam::Vec3::from([DIR[k][0] as f32, DIR[k][1] as f32, DIR[k][2] as f32])); g(*a).total_cmp(&g(*b)) }).unwrap();
            for (a, b, t) in [(-1.0f32, -1.0f32, [0.0, 1.0]), (1.0, -1.0, [1.0, 1.0]), (1.0, 1.0, [1.0, 0.9]), (-1.0, 1.0, [0.0, 0.9])] {
                let p = (c + d * l + r * a + n * b * e).to_array();
                let (l, ao) = self.corner(p);
                out.push(self.vert(p, f as u16, t, tx::METAL, l, ao));
            }
        }
    }
    fn bed(&mut self, out: &mut Vec<DV>, r: u8) {
        let b = [0.03, 0.0, 0.03, 0.97, 0.38, 0.97];
        let t = [tx::COUCHE_C, tx::COUCHE_C, tx::COUCHE_H, tx::COUCHE_C, tx::COUCHE_C, tx::COUCHE_C];
        let s = out.len();
        self.box_faces(out, b, [0.0, 0.0, 0.0, 1.0, 0.8, 1.0], t, false, 0, 0);
        // tourne l'oreiller selon l'orientation
        for v in &mut out[s + 8..s + 12] {
            let (mut a, mut c) = (v.uv[0] as i32, v.uv[1] as i32);
            for _ in 0..r {
                (a, c) = (c, 32 - a);
            }
            v.uv = [a as u8, c as u8];
        }
    }
    fn slope(&mut self, out: &mut Vec<DV>, s: State, d: &Block) {
        let (_, r, flip) = shape(s);
        // pente montant vers -Z : points du prisme dans l'espace local
        let tr = |p: [f32; 3]| {
            let mut p = p;
            for _ in 0..r {
                p = [1.0 - p[2], p[1], p[0]];
            }
            if flip {
                p[1] = 1.0 - p[1];
            }
            p
        };
        let nr = |f: usize| -> usize {
            // rotation d'une face : +X->+Z->-X->-Z
            let mut f = f;
            for _ in 0..r {
                f = [4, 5, 2, 3, 1, 0][f];
            }
            if flip { [0, 1, 3, 2, 4, 5][f] } else { f }
        };
        let mut poly = |pts: [[f32; 3]; 4], n: u16, tex: u16, uv: [[f32; 2]; 4]| {
            let mut q: Vec<DV> = pts.iter().zip(uv).map(|(p, u)| {
                let p = tr(*p);
                let (l, ao) = self.corner(p);
                self.vert(p, n | (d.tint as u16) << 6, u, tex, l, ao)
            }).collect();
            if flip {
                q.reverse();
            }
            out.extend(q);
        };
        let hidden = |f: usize| {
            let n = DIR[nr(f)];
            self.op[pi(self.x + n[0], self.y + n[1], self.z + n[2])]
        };
        let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        let sl = 8 + r as u16 + if flip { 4 } else { 0 };
        poly([[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]], sl, d.tex[4], uvs);
        if !hidden(5) {
            poly([[1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]], nr(5) as u16, d.tex[5], uvs);
        }
        if !hidden(3) {
            poly([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]], nr(3) as u16, d.tex[3], uvs);
        }
        if !hidden(0) {
            poly([[1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 0.0]], nr(0) as u16, d.tex[0], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [1.0, 0.0]]);
        }
        if !hidden(1) {
            poly([[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0]], nr(1) as u16, d.tex[1], [[0.0, 1.0], [1.0, 1.0], [0.0, 0.0], [0.0, 0.0]]);
        }
    }
    fn cross(&mut self, out: &mut Vec<DV>, tex: u16, tint: bool, bid: u8) {
        let (wx, wy, wz) = (self.x + self.org[0], self.y + self.org[1], self.z + self.org[2]);
        let h = hash3(5, wx, if matches!(bid, ALGUE | ROSEAU) { 0 } else { wy }, wz);
        let l = self.own();
        let j = |s: u32| (unit(h.wrapping_mul(s)) - 0.5) * 0.32;
        let fixed = matches!(bid, BLE | CRISTAL);
        let (jx, jz) = if fixed { (0.0, 0.0) } else { (j(0x9E37_79B1), j(0x85EB_CA77)) };
        let top = match bid {
            HERBES => 0.72 + 0.5 * unit(h.wrapping_mul(77)),
            FOUGERE => 0.8 + 0.3 * unit(h.wrapping_mul(77)),
            _ => 1.0,
        };
        let sway = !matches!(bid, CRISTAL | CORAIL | CHAMPI_PETIT);
        let r = 0.46;
        // angle aléatoire : évite l'alignement en grille
        let a = if bid == BLE { 0.785 } else { unit(h.wrapping_mul(991)) * 1.57 };
        for k in 0..2 {
            let an = a + k as f32 * 1.5708;
            let (dx, dz) = (an.cos() * r, an.sin() * r);
            let (cx, cz) = (0.5 + jx, 0.5 + jz);
            let pts = [[cx - dx, 0.0, cz - dz], [cx + dx, 0.0, cz + dz], [cx + dx, top, cz + dz], [cx - dx, top, cz - dz]];
            for (i, p) in pts.into_iter().enumerate() {
                let up = i >= 2;
                let fl = 6 | (tint as u16) << 6 | if up && sway { 1 << 4 } else { 0 } | 1 << 7;
                out.push(self.vert(p, fl, [if i == 1 || i == 2 { 1.0 } else { 0.0 }, if up { 0.0 } else { 1.0 }], tex, l, if up { 255 } else { 150 }));
            }
        }
    }
    fn fluff(&mut self, out: &mut Vec<DV>, tex: u16) {
        let (wx, wy, wz) = (self.x + self.org[0], self.y + self.org[1], self.z + self.org[2]);
        let h = hash3(9, wx, wy, wz);
        let u = |s: u32| unit(h.wrapping_mul(s | 1).rotate_left(9));
        // lumière la plus claire autour, pour que la lisière capte le soleil
        let mut l = self.own();
        for n in DIR {
            let j = pi(self.x + n[0], self.y + n[1], self.z + n[2]);
            if !self.op[j] && self.v.l[j] >> 12 > l >> 12 {
                l = self.v.l[j];
            }
        }
        let a = u(3) * 3.14;
        let r = 0.80 + 0.14 * u(5);
        let c = [0.5 + (u(7) - 0.5) * 0.3, 0.5 + (u(11) - 0.5) * 0.3, 0.5 + (u(13) - 0.5) * 0.3];
        for k in 0..2 {
            let an = a + k as f32 * 1.5708;
            let tilt = (u(17 + k) - 0.5) * 0.9;
            let (dx, dz) = (an.cos() * r, an.sin() * r);
            let (tx_, tz) = (-an.sin() * tilt * r, an.cos() * tilt * r);
            let pts = [[-dx - tx_, -r, -dz - tz], [dx - tx_, -r, dz - tz], [dx + tx_, r, dz + tz], [-dx + tx_, r, -dz + tz]];
            for (i, p) in pts.into_iter().enumerate() {
                let up = i >= 2;
                let ao = if up { 255 } else { 185 };
                out.push(self.vert([c[0] + p[0], c[1] + p[1], c[2] + p[2]], 6 | 2 << 4 | 1 << 7, [if i == 1 || i == 2 { 1.0 } else { 0.0 }, if up { 0.0 } else { 1.0 }], tex, l, ao));
            }
        }
    }
    fn water(&mut self, out: &mut Vec<DV>) {
        let g = |x: i32, y: i32, z: i32| self.v.b(x, y, z);
        let (x, y, z) = (self.x, self.y, self.z);
        let lvl = |s: u16| if id(s) != EAU { 8.0 / 9.0 } else if meta(s) & 8 != 0 { 1.0 } else { (8 - (meta(s) & 7)) as f32 / 9.0 };
        // hauteur de chaque coin : moyenne des cellules d'eau adjacentes
        let hc = |cx: i32, cz: i32| {
            let (mut s, mut n) = (0.0, 0.0);
            for (dx, dz) in [(0, 0), (-1, 0), (0, -1), (-1, -1)] {
                let (a, b) = (x + cx + dx, z + cz + dz);
                let w = g(a, y, b);
                if wet(w) {
                    if y < 32 && wet(g(a, y + 1, b)) {
                        return 1.0;
                    }
                    let k = if meta(w) == 0 || id(w) != EAU { 6.0 } else { 1.0 };
                    s += lvl(w) * k;
                    n += k;
                }
            }
            if n == 0.0 { 0.88 } else { s / n }
        };
        let hs = [[hc(0, 0), hc(0, 1)], [hc(1, 0), hc(1, 1)]];
        let l = self.own();
        for (k, n) in DIR.iter().enumerate() {
            let o = g(x + n[0], y + n[1], z + n[2]);
            if wet(o) || (k != 2 && self.op[pi(x + n[0], y + n[1], z + n[2])]) {
                continue;
            }
            for c in face_corners(k) {
                let h = hs[c[0] as usize][c[2] as usize];
                let p = [c[0] as f32, if c[1] == 1 { h } else { 0.0 }, c[2] as f32];
                out.push(self.vert(p, k as u16 | 1 << 8, [0.0, 0.0], tx::EAU, l, 255));
            }
        }
    }
}
/// Coins d'une face, sens antihoraire vu de l'extérieur, en partant du bas à gauche.
pub fn face_corners(k: usize) -> [[u8; 3]; 4] {
    match k {
        0 => [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]],
        1 => [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]],
        2 => [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]],
        3 => [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
        4 => [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]],
        _ => [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]],
    }
}

pub const FAR_TILE: i32 = 256;
pub const FAR_STEP: i32 = 8;
pub const FAR_N: i32 = FAR_TILE / FAR_STEP + 1;
/// Relief lointain : hauteur + couleur sur une grille lâche.
pub fn far_tile(g: &Gen, tx: i32, tz: i32) -> Vec<[f32; 4]> {
    let mut v = Vec::with_capacity((FAR_N * FAR_N) as usize);
    for j in 0..FAR_N {
        for i in 0..FAR_N {
            let (h, c) = g.far(tx * FAR_TILE + i * FAR_STEP, tz * FAR_TILE + j * FAR_STEP);
            v.push([h.max(SEA as f32 - 26.0), c[0], c[1], c[2]]);
        }
    }
    v
}
