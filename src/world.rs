//! Monde voxel : stockage par sections, lumière RVB propagée, chargement en tâches de fond.
use crate::blocks::*;
use crate::gen::{Gen, CS, H, VOL};
use crate::mesh::{self, MeshOut};
use crate::save::Store;
use rustc_hash::FxHashMap;
use std::collections::BinaryHeap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

pub const SEC: usize = (CS * CS * CS) as usize;
pub const NS: usize = (H / CS) as usize;
pub const SKY: u16 = 0xF000;

#[derive(Clone)]
pub enum Sec {
    Uni(u16),
    Dense(Arc<Vec<u16>>),
}
impl Sec {
    #[inline(always)]
    pub fn get(&self, i: usize) -> u16 {
        match self {
            Sec::Uni(v) => *v,
            Sec::Dense(d) => d[i],
        }
    }
    pub fn set(&mut self, i: usize, v: u16) {
        if let Sec::Uni(u) = self {
            if *u == v {
                return;
            }
            *self = Sec::Dense(Arc::new(vec![*u; SEC]));
        }
        if let Sec::Dense(d) = self {
            Arc::make_mut(d)[i] = v;
        }
    }
    pub fn from(s: &[u16]) -> Sec {
        if s.iter().all(|v| *v == s[0]) {
            Sec::Uni(s[0])
        } else {
            Sec::Dense(Arc::new(s.to_vec()))
        }
    }
}
pub type Secs = [Sec; NS];
pub fn secs(v: &[u16]) -> Secs {
    std::array::from_fn(|i| Sec::from(&v[i * SEC..(i + 1) * SEC]))
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Stage {
    Wait,
    Gen,
    Lighting,
    Lit,
}
pub struct Column {
    pub blocks: Secs,
    pub light: Secs,
    pub tint: Vec<[u8; 4]>,
    pub stage: Stage,
    pub rev: u32,
    /// sections à (re)mailler
    pub dirty: u8,
    pub urgent: u8,
    pub mesh_req: [u32; NS],
    pub mesh_got: [u32; NS],
    pub modified: bool,
}

#[inline(always)]
pub fn li(x: i32, y: i32, z: i32) -> usize {
    (((y & 31) << 10) | ((z & 31) << 5) | (x & 31)) as usize
}

pub enum Job {
    Gen(i32, i32),
    Light(i32, i32, Box<[Secs; 9]>, u32),
    Mesh(i32, i32, usize, Box<mesh::Input>, u32),
    Far(i32, i32),
}
pub enum Done {
    Gen(i32, i32, Secs, Vec<[u8; 4]>, bool),
    Light(i32, i32, Secs, u32),
    Mesh(i32, i32, usize, MeshOut, u32),
    Far(i32, i32, Vec<[f32; 4]>),
}
struct Prio(i64, Job);
impl PartialEq for Prio {
    fn eq(&self, o: &Self) -> bool {
        self.0 == o.0
    }
}
impl Eq for Prio {}
impl PartialOrd for Prio {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Prio {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.0.cmp(&self.0)
    }
}
struct Queue {
    heap: Mutex<(BinaryHeap<Prio>, bool)>,
    cv: Condvar,
}

pub struct World {
    pub gen: Gen,
    pub cols: FxHashMap<(i32, i32), Column>,
    pub store: Arc<Store>,
    q: Arc<Queue>,
    rx: Receiver<Done>,
    _tx: Sender<Done>,
    pub inflight: [usize; 4],
    order: Vec<(i32, i32)>,
    pub radius: i32,
    edits: Vec<(i32, i32, i32)>,
    pub meshes: Vec<(i32, i32, usize, MeshOut)>,
    pub far: Vec<(i32, i32, Vec<[f32; 4]>)>,
    far_req: rustc_hash::FxHashSet<(i32, i32)>,
    pub unloaded: Vec<(i32, i32)>,
    pub new_tints: Vec<(i32, i32)>,
    pub ready_radius: f32,
}
impl Drop for World {
    fn drop(&mut self) {
        let mut g = self.q.heap.lock().unwrap();
        g.0.clear();
        g.1 = true;
        self.q.cv.notify_all();
    }
}

impl World {
    pub fn new(seed: u32, store: Store, radius: i32) -> World {
        let q = Arc::new(Queue { heap: Mutex::new((BinaryHeap::new(), false)), cv: Condvar::new() });
        let (tx, rx) = channel();
        let gen = Gen { seed };
        let store = Arc::new(store);
        let n = std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(4).clamp(2, 12);
        for _ in 0..n {
            let (q, tx, store) = (q.clone(), tx.clone(), store.clone());
            std::thread::spawn(move || worker(q, tx, gen, store));
        }
        let mut w = World {
            gen, cols: FxHashMap::default(), store, q, rx, _tx: tx, inflight: [0; 4], order: vec![], radius: 0,
            edits: vec![], meshes: vec![], far: vec![], far_req: Default::default(), unloaded: vec![], new_tints: vec![],
            ready_radius: 0.0,
        };
        w.set_radius(radius);
        w
    }
    pub fn set_radius(&mut self, r: i32) {
        self.radius = r;
        let k = r + 3;
        self.order = (-k..=k).flat_map(|z| (-k..=k).map(move |x| (x, z))).filter(|(x, z)| x * x + z * z <= k * k).collect();
        self.order.sort_by_key(|(x, z)| x * x + z * z);
    }
    fn push(&mut self, k: usize, p: i64, j: Job) {
        self.inflight[k] += 1;
        self.q.heap.lock().unwrap().0.push(Prio(p, j));
        self.q.cv.notify_one();
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> State {
        if y < 0 {
            return SOCLE as u16;
        }
        if y >= H {
            return 0;
        }
        self.cols.get(&(x >> 5, z >> 5)).map_or(0, |c| c.blocks[(y >> 5) as usize].get(li(x, y, z)))
    }
    pub fn loaded(&self, x: i32, z: i32) -> bool {
        self.cols.get(&(x >> 5, z >> 5)).map_or(false, |c| c.stage == Stage::Lit)
    }
    pub fn light(&self, x: i32, y: i32, z: i32) -> u16 {
        if y >= H || y < 0 {
            return SKY;
        }
        self.cols.get(&(x >> 5, z >> 5)).map_or(SKY, |c| c.light[(y >> 5) as usize].get(li(x, y, z)))
    }
    /// Lumière de bloc la plus forte des trois canaux.
    pub fn block_light(&self, x: i32, y: i32, z: i32) -> u8 {
        let l = self.light(x, y, z);
        ((l >> 8 & 15).max(l >> 4 & 15).max(l & 15)) as u8
    }
    pub fn sky_light(&self, x: i32, y: i32, z: i32) -> u8 {
        (self.light(x, y, z) >> 12) as u8
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, s: State) {
        if !(0..H).contains(&y) {
            return;
        }
        let Some(c) = self.cols.get_mut(&(x >> 5, z >> 5)) else { return };
        let sec = &mut c.blocks[(y >> 5) as usize];
        if sec.get(li(x, y, z)) == s {
            return;
        }
        sec.set(li(x, y, z), s);
        c.modified = true;
        c.rev += 1;
        self.touch(x, y, z);
        self.edits.push((x, y, z));
    }
    /// Marque la section et ses voisines immédiates à remailler en priorité.
    fn touch(&mut self, x: i32, y: i32, z: i32) {
        for dz in -1..=1 {
            for dx in -1..=1 {
                let k = ((x + dx) >> 5, (z + dz) >> 5);
                if let Some(c) = self.cols.get_mut(&k) {
                    let mut m = 0;
                    for dy in -1..=1 {
                        let yy = (y + dy) >> 5;
                        if (0..NS as i32).contains(&yy) {
                            m |= 1 << yy;
                        }
                    }
                    c.dirty |= m;
                    c.urgent |= m;
                }
            }
        }
    }

    /// Recalcule la lumière autour des blocs modifiés pendant cette image.
    pub fn flush_edits(&mut self) {
        if self.edits.is_empty() {
            return;
        }
        let ed = std::mem::take(&mut self.edits);
        // regroupe les modifications proches
        let mut groups: Vec<([i32; 3], [i32; 3])> = vec![];
        for (x, y, z) in ed {
            let mut lo = y;
            let f = flat();
            while lo > 0 && !opaque(f, self.get(x, lo - 1, z)) {
                lo -= 1;
            }
            let (a, b) = ([x, lo, z], [x, y, z]);
            if let Some(g) = groups.iter_mut().find(|g| (0..3).step_by(2).all(|k| a[k] >= g.0[k] - 12 && b[k] <= g.1[k] + 12)) {
                for k in 0..3 {
                    g.0[k] = g.0[k].min(a[k]);
                    g.1[k] = g.1[k].max(b[k]);
                }
            } else {
                groups.push((a, b));
            }
        }
        for (a, b) in groups {
            self.relight([a[0] - 16, (a[1] - 16).max(0), a[2] - 16], [b[0] + 17, (b[1] + 17).min(H), b[2] + 17]);
        }
    }
    fn relight(&mut self, a: [i32; 3], b: [i32; 3]) {
        let (w, h, d) = ((b[0] - a[0]) as usize, (b[1] - a[1]) as usize, (b[2] - a[2]) as usize);
        let mut bx = LightBox { w, h, d, blocks: vec![0; w * h * d], light: vec![0; w * h * d] };
        for y in 0..h {
            for z in 0..d {
                for x in 0..w {
                    let (wx, wy, wz) = (a[0] + x as i32, a[1] + y as i32, a[2] + z as i32);
                    let i = (y * d + z) * w + x;
                    if let Some(c) = self.cols.get(&(wx >> 5, wz >> 5)).filter(|c| c.stage == Stage::Lit) {
                        let s = (wy >> 5) as usize;
                        bx.blocks[i] = c.blocks[s].get(li(wx, wy, wz));
                        bx.light[i] = c.light[s].get(li(wx, wy, wz));
                    } else {
                        bx.blocks[i] = SOCLE as u16;
                    }
                }
            }
        }
        let old = bx.light.clone();
        bx.compute(true, b[1] == H, a[1] == 0);
        for y in 0..h {
            for z in 0..d {
                for x in 0..w {
                    let i = (y * d + z) * w + x;
                    if bx.light[i] != old[i] {
                        let (wx, wy, wz) = (a[0] + x as i32, a[1] + y as i32, a[2] + z as i32);
                        if let Some(c) = self.cols.get_mut(&(wx >> 5, wz >> 5)).filter(|c| c.stage == Stage::Lit) {
                            c.light[(wy >> 5) as usize].set(li(wx, wy, wz), bx.light[i]);
                        } else {
                            continue;
                        }
                        self.touch(wx, wy, wz);
                    }
                }
            }
        }
    }

    fn neighbours(&self, x: i32, z: i32, f: impl Fn(&Column) -> bool) -> bool {
        (-1..=1).all(|dz| (-1..=1).all(|dx| self.cols.get(&(x + dx, z + dz)).map_or(false, &f)))
    }

    /// Fait avancer le chargement autour du joueur.
    pub fn stream(&mut self, px: f32, pz: f32) {
        while let Ok(d) = self.rx.try_recv() {
            match d {
                Done::Gen(x, z, blocks, tint, modified) => {
                    self.inflight[0] -= 1;
                    if let Some(c) = self.cols.get_mut(&(x, z)) {
                        c.blocks = blocks;
                        c.tint = tint;
                        c.modified = modified;
                        c.stage = Stage::Gen;
                        self.new_tints.push((x, z));
                    }
                }
                Done::Light(x, z, l, rev) => {
                    self.inflight[1] -= 1;
                    let cur = self.rev_sum(x, z);
                    if let Some(c) = self.cols.get_mut(&(x, z)) {
                        if cur == rev {
                            c.light = l;
                            c.stage = Stage::Lit;
                            c.dirty = 255;
                        } else {
                            c.stage = Stage::Gen;
                        }
                    }
                }
                Done::Mesh(x, z, s, m, req) => {
                    self.inflight[2] -= 1;
                    if let Some(c) = self.cols.get_mut(&(x, z)) {
                        if req > c.mesh_got[s] {
                            c.mesh_got[s] = req;
                            self.meshes.push((x, z, s, m));
                        }
                    }
                }
                Done::Far(x, z, v) => {
                    self.inflight[3] -= 1;
                    self.far.push((x, z, v));
                }
            }
        }
        let (cx, cz) = ((px as i32) >> 5, (pz as i32) >> 5);
        // déchargement
        let lim = self.radius + 5;
        let out: Vec<(i32, i32)> = self.cols.keys().copied().filter(|(x, z)| (x - cx).pow(2) + (z - cz).pow(2) > lim * lim).collect();
        for k in out {
            let c = &self.cols[&k];
            if c.stage == Stage::Wait || c.stage == Stage::Lighting {
                continue;
            }
            if c.modified {
                self.store.put(k.0, k.1, &c.blocks, &c.tint);
            }
            self.cols.remove(&k);
            self.unloaded.push(k);
        }
        let mut ready = f32::MAX;
        let order = std::mem::take(&mut self.order);
        for (n, &(dx, dz)) in order.iter().enumerate() {
            let (x, z) = (cx + dx, cz + dz);
            let dist = ((dx * dx + dz * dz) as f32).sqrt();
            let pr = n as i64 * 4;
            let stage = self.cols.get(&(x, z)).map(|c| c.stage);
            match stage {
                None => {
                    if self.inflight[0] < 24 {
                        self.cols.insert((x, z), Column {
                            blocks: std::array::from_fn(|_| Sec::Uni(0)), light: std::array::from_fn(|_| Sec::Uni(SKY)),
                            tint: vec![], stage: Stage::Wait, rev: 0, dirty: 0, urgent: 0, mesh_req: [0; NS], mesh_got: [0; NS], modified: false,
                        });
                        self.push(0, pr + 2, Job::Gen(x, z));
                    }
                }
                Some(Stage::Gen) if self.inflight[1] < 16 && self.neighbours(x, z, |c| c.stage != Stage::Wait) => {
                    let rev = self.rev_sum(x, z);
                    let b: Box<[Secs; 9]> = Box::new(std::array::from_fn(|i| self.cols[&(x + i as i32 % 3 - 1, z + i as i32 / 3 - 1)].blocks.clone()));
                    self.cols.get_mut(&(x, z)).unwrap().stage = Stage::Lighting;
                    self.push(1, pr + 1, Job::Light(x, z, b, rev));
                }
                Some(Stage::Lit) => {
                    let c = &self.cols[&(x, z)];
                    if c.dirty != 0 && dist <= self.radius as f32 && (self.inflight[2] < 48 || c.urgent != 0) && self.neighbours(x, z, |c| c.stage == Stage::Lit) {
                        for s in 0..NS {
                            if self.cols[&(x, z)].dirty >> s & 1 == 1 {
                                self.request_mesh(x, z, s, pr);
                            }
                        }
                    }
                }
                _ => {}
            }
            if dist <= self.radius as f32 && dist < ready {
                let ok = self.cols.get(&(x, z)).map_or(false, |c| c.stage == Stage::Lit && c.mesh_req.iter().zip(&c.mesh_got).all(|(a, b)| *b > 0 || *a == 0) && (c.dirty == 0 || c.mesh_got != [0; NS]));
                if !ok {
                    ready = dist;
                }
            }
        }
        self.order = order;
        self.ready_radius = if ready == f32::MAX { self.radius as f32 + 0.5 } else { ready };
    }
    fn rev_sum(&self, x: i32, z: i32) -> u32 {
        (0..9).map(|i| self.cols.get(&(x + i % 3 - 1, z + i / 3 - 1)).map_or(0, |c| c.rev)).sum()
    }
    fn request_mesh(&mut self, x: i32, z: i32, s: usize, pr: i64) {
        let inp = Box::new(mesh::Input {
            secs: std::array::from_fn(|i| {
                let (dx, dz, dy) = (i as i32 % 3 - 1, i as i32 / 3 % 3 - 1, i as i32 / 9 - 1);
                let c = &self.cols[&(x + dx, z + dz)];
                let y = s as i32 + dy;
                if y < 0 {
                    (Sec::Uni(SOCLE as u16), Sec::Uni(0))
                } else if y >= NS as i32 {
                    (Sec::Uni(0), Sec::Uni(SKY))
                } else {
                    (c.blocks[y as usize].clone(), c.light[y as usize].clone())
                }
            }),
            org: [x * CS, s as i32 * CS, z * CS],
        });
        let c = self.cols.get_mut(&(x, z)).unwrap();
        c.dirty &= !(1 << s);
        let urgent = c.urgent >> s & 1 == 1;
        c.urgent &= !(1 << s);
        c.mesh_req[s] += 1;
        let req = c.mesh_req[s];
        // section vide : inutile de passer par un ouvrier
        if let Sec::Uni(0) = inp.secs[13].0 {
            c.mesh_got[s] = req;
            self.meshes.push((x, z, s, MeshOut::default()));
            return;
        }
        self.push(2, if urgent { -1000 } else { pr }, Job::Mesh(x, z, s, inp, req));
    }
    pub fn busy(&self) -> bool {
        self.inflight.iter().any(|n| *n > 0)
    }
    /// Demande une tuile de terrain lointain (256 blocs).
    pub fn want_far(&mut self, x: i32, z: i32, prio: i64) {
        if self.inflight[3] < 6 && self.far_req.insert((x, z)) {
            self.push(3, 2000 + prio, Job::Far(x, z));
        }
    }
    pub fn forget_far(&mut self, k: (i32, i32)) {
        self.far_req.remove(&k);
    }
    pub fn save_all(&mut self) -> usize {
        let mut n = 0;
        for (k, c) in &mut self.cols {
            if c.modified && c.stage != Stage::Wait {
                self.store.put(k.0, k.1, &c.blocks, &c.tint);
                n += 1;
            }
        }
        self.store.flush();
        n
    }
}

fn worker(q: Arc<Queue>, tx: Sender<Done>, gen: Gen, store: Arc<Store>) {
    loop {
        let job = {
            let mut g = q.heap.lock().unwrap();
            loop {
                if g.1 {
                    return;
                }
                if let Some(Prio(_, j)) = g.0.pop() {
                    break j;
                }
                g = q.cv.wait(g).unwrap();
            }
        };
        let d = match job {
            Job::Gen(x, z) => match store.get(x, z) {
                Some((b, t)) => Done::Gen(x, z, b, t, true),
                None => {
                    let (b, t) = gen.column(x, z);
                    Done::Gen(x, z, secs(&b), t, false)
                }
            },
            Job::Light(x, z, b, rev) => Done::Light(x, z, light_column(&b), rev),
            Job::Mesh(x, z, s, i, r) => Done::Mesh(x, z, s, mesh::build(&i), r),
            Job::Far(x, z) => Done::Far(x, z, mesh::far_tile(&gen, x, z)),
        };
        if tx.send(d).is_err() {
            return;
        }
    }
}

/// Perte de lumière supplémentaire à la traversée.
#[inline(always)]
fn extra(s: State) -> u16 {
    match id(s) {
        FEUILLES_AUBIER..=FEUILLES_SAULE => 1,
        EAU | ALGUE | CORAIL => 1,
        _ => 0,
    }
}

pub struct LightBox {
    pub w: usize,
    pub h: usize,
    pub d: usize,
    pub blocks: Vec<u16>,
    pub light: Vec<u16>,
}
impl LightBox {
    /// `keep` : la coque extérieure garde sa lumière et sert de source.
    pub fn compute(&mut self, keep: bool, open_top: bool, closed_bottom: bool) {
        let (w, h, d) = (self.w, self.h, self.d);
        let f = flat();
        let n = w * h * d;
        let op: Vec<bool> = self.blocks.iter().map(|b| opaque(f, *b)).collect();
        let layer = w * d;
        let mut sky: Vec<u32> = vec![];
        let mut blk: Vec<u32> = vec![];
        for y in 0..h {
            for z in 0..d {
                for x in 0..w {
                    let i = (y * d + z) * w + x;
                    let shell = keep && (x == 0 || z == 0 || x == w - 1 || z == d - 1 || (y == 0 && !closed_bottom) || (y == h - 1 && !open_top));
                    if !shell {
                        self.light[i] = 0;
                    } else if self.light[i] & 0x0FFF != 0 {
                        blk.push(i as u32);
                    }
                    let e = emission(f, self.blocks[i]);
                    if e != [0; 3] {
                        let l = self.light[i];
                        let m = |s: u16, v: u8| (l >> s & 15).max(v as u16) << s;
                        self.light[i] = l & 0xF000 | m(8, e[0]) | m(4, e[1]) | m(0, e[2]);
                        blk.push(i as u32);
                    }
                }
            }
        }
        // ciel : descente directe
        for z in 0..d {
            for x in 0..w {
                let shell = keep && (x == 0 || z == 0 || x == w - 1 || z == d - 1);
                let mut l: u16 = if open_top { 15 } else { self.light[(h - 1) * layer + z * w + x] >> 12 };
                for y in (0..h).rev() {
                    let i = y * layer + z * w + x;
                    if shell || (keep && !open_top && y == h - 1) {
                        l = self.light[i] >> 12;
                        continue;
                    }
                    if op[i] {
                        break;
                    }
                    let e = extra(self.blocks[i]);
                    if l != 15 || e > 0 {
                        l = l.saturating_sub(1 + e);
                    }
                    if l == 0 {
                        break;
                    }
                    self.light[i] = self.light[i] & 0x0FFF | l << 12;
                }
            }
        }
        for y in 0..h {
            for z in 0..d {
                for x in 0..w {
                    let i = (y * d + z) * w + x;
                    let l = self.light[i] >> 12;
                    if l > 1 {
                        let less = |j: usize| !op[j] && (self.light[j] >> 12) + 1 < l;
                        if (x > 0 && less(i - 1)) || (x + 1 < w && less(i + 1)) || (z > 0 && less(i - w)) || (z + 1 < d && less(i + w)) || (y > 0 && less(i - layer)) || (y + 1 < h && less(i + layer)) {
                            sky.push(i as u32);
                        }
                    }
                }
            }
        }
        let inside = |i: usize| {
            let (y, z, x) = (i / layer, i / w % d, i % w);
            !keep || !(x == 0 || z == 0 || x == w - 1 || z == d - 1 || (y == 0 && !closed_bottom) || (y == h - 1 && !open_top))
        };
        let step = |i: usize, k: usize| -> Option<usize> {
            let (y, z, x) = (i / layer, i / w % d, i % w);
            match k {
                0 => (x + 1 < w).then(|| i + 1),
                1 => (x > 0).then(|| i.wrapping_sub(1)),
                2 => (y + 1 < h).then(|| i + layer),
                3 => (y > 0).then(|| i.wrapping_sub(layer)),
                4 => (z + 1 < d).then(|| i + w),
                _ => (z > 0).then(|| i.wrapping_sub(w)),
            }
        };
        let mut q = 0;
        while q < sky.len() {
            let i = sky[q] as usize;
            q += 1;
            let l = self.light[i] >> 12;
            if l <= 1 {
                continue;
            }
            for k in 0..6 {
                let Some(j) = step(i, k) else { continue };
                if op[j] {
                    continue;
                }
                let e = extra(self.blocks[j]);
                let nl = if k == 3 && l == 15 && e == 0 { 15 } else { l.saturating_sub(1 + e) };
                if nl > self.light[j] >> 12 && inside(j) {
                    self.light[j] = self.light[j] & 0x0FFF | nl << 12;
                    sky.push(j as u32);
                }
            }
        }
        let mut q = 0;
        while q < blk.len() {
            let i = blk[q] as usize;
            q += 1;
            let l = self.light[i];
            // un émetteur opaque rayonne quand même
            for k in 0..6 {
                let Some(j) = step(i, k) else { continue };
                if op[j] || !inside(j) {
                    continue;
                }
                let e = 1 + extra(self.blocks[j]);
                let t = crate::blocks::filtre(self.blocks[j]);
                let c = self.light[j];
                let m = |s: u16| ((l >> s & 15).saturating_sub(e + t[2 - (s >> 2) as usize])).max(c >> s & 15) << s;
                let v = c & 0xF000 | m(8) | m(4) | m(0);
                if v != c {
                    self.light[j] = v;
                    blk.push(j as u32);
                }
            }
        }
        debug_assert!(self.light.len() == n);
    }
}

/// Lumière exacte d'une colonne à partir d'elle-même et de ses huit voisines.
fn light_column(b: &[Secs; 9]) -> Secs {
    const W: usize = 64;
    let top = (0..NS).rev().find(|s| b.iter().any(|c| !matches!(c[*s], Sec::Uni(0)))).map_or(1, |s| s + 1);
    let h = top * 32;
    let mut bx = LightBox { w: W, h, d: W, blocks: vec![0; W * W * h], light: vec![0; W * W * h] };
    for s in 0..top {
        for z in 0..W {
            for (cx, x0, src, len) in [(0usize, 0usize, 16usize, 16usize), (1, 16, 0, 32), (2, 48, 0, 16)] {
                let gz = z + 16;
                let sec = &b[gz / 32 * 3 + cx][s];
                for y in 0..32 {
                    let o = ((s * 32 + y) * W + z) * W + x0;
                    let dst = &mut bx.blocks[o..o + len];
                    match sec {
                        Sec::Uni(v) => dst.fill(*v),
                        Sec::Dense(d) => {
                            let i = y * 1024 + (gz % 32) * 32 + src;
                            dst.copy_from_slice(&d[i..i + len]);
                        }
                    }
                }
            }
        }
    }
    bx.compute(false, true, true);
    std::array::from_fn(|s| {
        if s >= top {
            return Sec::Uni(SKY);
        }
        let mut v = Vec::with_capacity(SEC);
        for y in 0..32 {
            for z in 0..32 {
                let o = ((s * 32 + y) * W + z + 16) * W + 16;
                v.extend_from_slice(&bx.light[o..o + 32]);
            }
        }
        Sec::from(&v)
    })
}
#[allow(dead_code)]
pub const _V: usize = VOL;
