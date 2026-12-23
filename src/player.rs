//! Déplacements à la première personne : pas fixe, collisions par boîtes, marches, nage, échelles.
use crate::blocks::*;
use crate::world::World;
use glam::{DVec3, IVec3, Vec3};

pub const EYE: f64 = 1.62;
pub const HALF: f64 = 0.3;
pub const DT: f32 = 1.0 / 120.0;

/// Source de lumière portée : elle compose ou défait la matière de phase.
#[derive(Clone, Copy, Default)]
pub struct Glow {
    pub pos: DVec3,
    pub r: f32,
}
/// Un bloc de phase est-il matériel ici et maintenant ? (même formule que le nuanceur)
pub fn phase_solid(w: &World, s: State, x: i32, y: i32, z: i32, g: &Glow) -> bool {
    let mut l = w.block_light(x, y, z) as f32;
    if g.r > 0.1 {
        let d = (DVec3::new(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5) - g.pos).length() as f32;
        l = l.max(13.0 * (1.0 - d / g.r) + 1.5);
    }
    (l >= 4.8) == (id(s) == VOILE)
}

#[derive(Clone, Copy)]
pub struct Aabb {
    pub a: DVec3,
    pub b: DVec3,
}
impl Aabb {
    pub fn feet(p: DVec3, half: f64, h: f64) -> Aabb {
        Aabb { a: DVec3::new(p.x - half, p.y, p.z - half), b: DVec3::new(p.x + half, p.y + h, p.z + half) }
    }
    pub fn hits(&self, o: &Aabb) -> bool {
        self.a.x < o.b.x && self.b.x > o.a.x && self.a.y < o.b.y && self.b.y > o.a.y && self.a.z < o.b.z && self.b.z > o.a.z
    }
    pub fn grow(&self, d: DVec3) -> Aabb {
        Aabb { a: self.a + d.min(DVec3::ZERO), b: self.b + d.max(DVec3::ZERO) }
    }
    pub fn shift(&self, d: DVec3) -> Aabb {
        Aabb { a: self.a + d, b: self.b + d }
    }
}
/// Obstacles touchant la zone.
pub fn obstacles(w: &World, q: &Aabb, g: &Glow, out: &mut Vec<Aabb>) {
    let lo = q.a.floor().as_ivec3();
    let hi = q.b.floor().as_ivec3();
    let mut bx = vec![];
    // une rangée de plus en dessous : aucune forme ne dépasse de son cube, inutile d'aller plus loin
    for y in lo.y..=hi.y {
        for z in lo.z..=hi.z {
            for x in lo.x..=hi.x {
                let s = w.get(x, y, z);
                if s == 0 {
                    continue;
                }
                let d = def(s);
                if !d.solid || (d.kind == Kind::Phase && !phase_solid(w, s, x, y, z, g)) {
                    continue;
                }
                boxes(s, true, &mut bx);
                let o = DVec3::new(x as f64, y as f64, z as f64);
                for b in &bx {
                    let e = Aabb { a: o + DVec3::new(b[0] as f64, b[1] as f64, b[2] as f64), b: o + DVec3::new(b[3] as f64, b[4] as f64, b[5] as f64) };
                    if e.hits(q) {
                        out.push(e);
                    }
                }
            }
        }
    }
}
fn clip(axis: usize, m: &Aabb, d: f64, obs: &[Aabb]) -> f64 {
    let mut d = d;
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    const E: f64 = 1e-7;
    for o in obs {
        if m.a[u] >= o.b[u] - E || m.b[u] <= o.a[u] + E || m.a[v] >= o.b[v] - E || m.b[v] <= o.a[v] + E {
            continue;
        }
        if d > 0.0 && m.b[axis] <= o.a[axis] + E {
            d = d.min(o.a[axis] - m.b[axis]).max(0.0);
        } else if d < 0.0 && m.a[axis] >= o.b[axis] - E {
            d = d.max(o.b[axis] - m.a[axis]).min(0.0);
        }
    }
    d
}
pub struct Moved {
    pub d: DVec3,
    pub hit: [bool; 3],
    pub stepped: f64,
}
/// Déplace une boîte avec glissement et montée de marche.
pub fn sweep(w: &World, extra: &[Aabb], b: Aabb, d: DVec3, step: f64, g: &Glow) -> Moved {
    let mut obs = vec![];
    obstacles(w, &b.grow(d + DVec3::new(0.0, if step > 0.0 { step } else { 0.0 }, 0.0)).grow(DVec3::new(0.0, -0.01, 0.0)), g, &mut obs);
    obs.extend_from_slice(extra);
    let run = |b: Aabb, d: DVec3| {
        let y = clip(1, &b, d.y, &obs);
        let b1 = b.shift(DVec3::new(0.0, y, 0.0));
        let first = if d.x.abs() > d.z.abs() { 0 } else { 2 };
        let mut o = DVec3::new(0.0, y, 0.0);
        let mut c = b1;
        for ax in [first, 2 - first] {
            let v = clip(ax, &c, d[ax], &obs);
            let mut s = DVec3::ZERO;
            s[ax] = v;
            c = c.shift(s);
            o[ax] = v;
        }
        (o, c)
    };
    let (mut o, _) = run(b, d);
    let mut stepped = 0.0;
    let blocked = (o.x - d.x).abs() > 1e-6 || (o.z - d.z).abs() > 1e-6;
    if step > 0.0 && blocked {
        let up = clip(1, &b, step, &obs);
        let (h, c) = run(b.shift(DVec3::new(0.0, up, 0.0)), DVec3::new(d.x, 0.0, d.z));
        let down = clip(1, &c, -up, &obs);
        if h.x * h.x + h.z * h.z > o.x * o.x + o.z * o.z + 1e-9 && up + down > 1e-4 {
            stepped = up + down;
            o = DVec3::new(h.x, up + down, h.z);
        }
    }
    let hit = [(o.x - d.x).abs() > 1e-6, (o.y - d.y).abs() > 1e-6 && stepped == 0.0, (o.z - d.z).abs() > 1e-6];
    Moved { d: o, hit, stepped }
}

#[derive(Default, Clone, Copy)]
pub struct Wish {
    pub fwd: f32,
    pub side: f32,
    pub jump: bool,
    pub jump_edge: bool,
    pub sneak: bool,
    pub sprint: bool,
}
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Ev {
    #[default]
    None,
    Step,
    Jump,
    Land(f32),
    Splash(f32),
}
pub struct Player {
    pub pos: DVec3,
    pub prev: DVec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub ground: bool,
    pub water: bool,
    pub eye_water: bool,
    pub ladder: bool,
    /// rayon d'azur : vitesse imposée et place visée
    pub porte: Option<(Vec3, DVec3)>,
    pub fly: bool,
    pub can_fly: bool,
    pub sprint: bool,
    pub sneak: f32,
    pub height: f64,
    pub bob: f32,
    pub bob_amt: f32,
    pub dip: f32,
    pub smooth_y: f32,
    pub tilt: f32,
    pub peak: f64,
    coyote: f32,
    jump_buf: f32,
    stride: f32,
    pub events: Vec<Ev>,
    pub speed_k: f32,
}
impl Player {
    pub fn new(p: DVec3) -> Player {
        Player {
            pos: p, prev: p, vel: Vec3::ZERO, yaw: 0.0, pitch: 0.0, ground: false, water: false, eye_water: false, ladder: false, porte: None, fly: false, can_fly: false,
            sprint: false, sneak: 0.0, height: 1.8, bob: 0.0, bob_amt: 0.0, dip: 0.0, smooth_y: 0.0, tilt: 0.0, peak: p.y, coyote: 0.0, jump_buf: 0.0,
            stride: 0.0, events: vec![], speed_k: 1.0,
        }
    }
    pub fn aabb(&self) -> Aabb {
        Aabb::feet(self.pos, HALF, self.height)
    }
    pub fn eye(&self, a: f64) -> DVec3 {
        self.prev.lerp(self.pos, a) + DVec3::new(0.0, EYE - 0.28 * self.sneak as f64 + self.smooth_y as f64 + self.dip as f64, 0.0)
    }
    pub fn dir(&self) -> Vec3 {
        Vec3::new(-self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), -self.yaw.cos() * self.pitch.cos())
    }
    /// 0:-Z 1:+X 2:+Z 3:-X
    pub fn facing(&self) -> u8 {
        let d = self.dir();
        if d.x.abs() > d.z.abs() { if d.x > 0.0 { 1 } else { 3 } } else if d.z > 0.0 { 2 } else { 0 }
    }

    /// Avance d'un pas fixe. `extra` : obstacles mobiles (aéronefs), `carry` : vitesse du support.
    pub fn step(&mut self, w: &World, k: &Wish, g: &Glow, extra: &[Aabb], carry: DVec3) {
        self.prev = self.pos;
        let dt = DT;
        let at = |y: f64| w.get(self.pos.x.floor() as i32, (self.pos.y + y).floor() as i32, self.pos.z.floor() as i32);
        let soak = |s: State, y: f64| {
            wet(s) && {
                let up = wet(at(y + 1.0));
                up || id(s) != EAU || ((self.pos.y + y).fract() < 0.88 - 0.1 * (meta(s) & 7) as f64)
            }
        };
        let was = self.water;
        self.water = soak(at(0.35), 0.35);
        self.eye_water = soak(at(EYE), EYE);
        if self.water && !was && self.vel.y < -3.0 {
            self.events.push(Ev::Splash(-self.vel.y));
        }
        self.ladder = id(at(0.2)) == ECHELLE || id(at(1.0)) == ECHELLE;
        if self.fly {
            self.water = false;
        }
        let (s, c) = self.yaw.sin_cos();
        let mut dir = Vec3::new(-s * k.fwd + c * k.side, 0.0, -c * k.fwd - s * k.side);
        if dir.length_squared() > 1.0 {
            dir = dir.normalize();
        }
        let moving = dir.length_squared() > 0.01;
        self.sprint = k.sprint && k.fwd > 0.1 && !k.sneak && moving;
        self.sneak += ((k.sneak && !self.fly) as u8 as f32 - self.sneak) * (dt * 14.0).min(1.0);
        let mut sp = if self.sprint { 6.6 } else { 4.6 };
        if k.sneak && self.ground {
            sp = 1.7;
        }
        sp *= self.speed_k;
        if self.fly {
            sp = if self.sprint { 26.0 } else { 11.0 };
            let vy = (k.jump as i32 - k.sneak as i32) as f32 * sp * 0.75;
            let t = Vec3::new(dir.x * sp, vy, dir.z * sp);
            self.vel += (t - self.vel) * (dt * 9.0).min(1.0);
            self.peak = self.pos.y;
        } else if let Some((d, c)) = self.porte.filter(|p| !k.sneak || p.0.y > 0.5) {
            // porté par la lumière : on avance dans le rayon, un pas de côté suffit pour en sortir
            let e = (c - self.pos).as_vec3();
            let e = e - d * e.dot(d);
            let w = dir - d * dir.dot(d);
            // accroupi dans un puits de lumière, on redescend doucement
            let t = d * (if k.sneak { -4.0 } else { 9.0 + 3.0 * dir.dot(d) }) + e.clamp_length_max(0.6) * 7.0 + w * 6.0;
            self.vel += (t - self.vel) * (dt * 10.0).min(1.0);
            self.ground = false;
            self.peak = self.pos.y;
        } else if self.water {
            sp = if self.sprint { 5.2 } else { 3.1 };
            let look = self.dir();
            let mut t = dir * sp;
            if self.sprint && self.eye_water {
                t.y = look.y * sp;
            }
            self.vel.x += (t.x - self.vel.x) * dt * 5.0;
            self.vel.z += (t.z - self.vel.z) * dt * 5.0;
            let vy = if k.jump { 3.6 } else if k.sneak { -3.2 } else if t.y != 0.0 { t.y } else { -0.9 };
            self.vel.y += (vy - self.vel.y) * dt * 4.5;
            self.peak = self.pos.y;
        } else {
            let acc = if self.ground { 14.0 } else { 3.2 };
            let t = dir * sp;
            self.vel.x += (t.x - self.vel.x) * (dt * acc).min(1.0);
            self.vel.z += (t.z - self.vel.z) * (dt * acc).min(1.0);
            self.vel.y = (self.vel.y - 27.0 * dt).max(-58.0);
            if self.ladder {
                self.peak = self.pos.y;
                self.vel.y = self.vel.y.max(if k.sneak { 0.0 } else { -2.6 });
                if k.jump || (k.fwd > 0.1 && self.touching_wall(w, g)) {
                    self.vel.y = 3.0;
                }
            }
        }
        // saut : mémoire de la touche + délai de grâce au bord
        self.coyote = if self.ground { 0.10 } else { self.coyote - dt };
        self.jump_buf = if k.jump_edge { 0.13 } else { self.jump_buf - dt };
        if !self.fly && !self.water && (self.jump_buf > 0.0 || (k.jump && self.ground)) && self.coyote > 0.0 {
            self.vel.y = 8.45;
            if self.sprint {
                self.vel.x += dir.x * 0.9;
                self.vel.z += dir.z * 0.9;
            }
            self.coyote = 0.0;
            self.jump_buf = 0.0;
            self.ground = false;
            self.events.push(Ev::Jump);
        }
        // sortie de l'eau : petit élan contre la berge
        if self.water && k.jump && moving && self.touching_wall(w, g) && !wet(at(1.2)) {
            self.vel.y = self.vel.y.max(6.4);
        }

        let mut d = self.vel.as_dvec3() * dt as f64;
        d += carry;
        // accroupi : ne tombe pas du bord
        if k.sneak && self.ground && !self.fly {
            let probe = |dx: f64, dz: f64| {
                let mut o = vec![];
                let b = self.aabb().shift(DVec3::new(dx, -0.62, dz));
                obstacles(w, &b, g, &mut o);
                !o.is_empty() || extra.iter().any(|e| e.hits(&b))
            };
            while d.x != 0.0 && !probe(d.x, 0.0) {
                d.x = if d.x.abs() < 0.02 { 0.0 } else { d.x * 0.5 };
            }
            while d.z != 0.0 && !probe(d.x, d.z) {
                d.z = if d.z.abs() < 0.02 { 0.0 } else { d.z * 0.5 };
            }
        }
        let was_ground = self.ground;
        let step = if (self.ground || self.water) && !self.fly { 0.56 } else { 0.0 };
        let m = sweep(w, extra, self.aabb(), d, step, g);
        self.pos += m.d;
        if m.stepped > 0.0 {
            self.smooth_y -= m.stepped as f32;
        }
        let vy = self.vel.y;
        if m.hit[0] {
            self.vel.x = 0.0;
        }
        if m.hit[2] {
            self.vel.z = 0.0;
        }
        self.ground = (m.hit[1] && d.y < 0.0) || m.stepped > 0.0;
        if m.hit[1] {
            self.vel.y = 0.0;
        }
        // descente de marche : reste collé au sol
        if was_ground && !self.ground && vy <= 0.0 && !self.water && !self.fly {
            let r = sweep(w, extra, self.aabb(), DVec3::new(0.0, -0.56, 0.0), 0.0, g);
            if r.hit[1] && r.d.y < -0.001 {
                self.pos += r.d;
                self.smooth_y -= r.d.y as f32;
                self.ground = true;
                self.vel.y = 0.0;
            }
        }
        self.peak = self.peak.max(self.pos.y);
        if self.ground {
            let fall = (self.peak - self.pos.y) as f32;
            if fall > 0.7 && !was_ground {
                self.events.push(Ev::Land(fall));
                self.dip -= (fall * 0.05).min(0.32);
            }
            self.peak = self.pos.y;
            if self.fly && k.sneak {
                self.fly = false;
            }
        }
        self.smooth_y -= self.smooth_y * (dt * 16.0).min(1.0);
        self.dip -= self.dip * (dt * 9.0).min(1.0);
        let hs = Vec3::new(self.vel.x, 0.0, self.vel.z).length();
        let amt = if self.ground && !self.fly { (hs / 5.0).min(1.3) } else { 0.0 };
        self.bob_amt += (amt - self.bob_amt) * dt * 9.0;
        if self.ground {
            self.bob += hs * dt * 1.55;
            self.stride += hs * dt;
            if self.stride > if self.sprint { 2.5 } else { 2.05 } {
                self.stride = 0.0;
                self.events.push(Ev::Step);
            }
        }
        self.tilt += (-k.side * hs * 0.0022 - self.tilt) * dt * 8.0;
    }
    fn touching_wall(&self, w: &World, g: &Glow) -> bool {
        let mut o = vec![];
        let mut b = self.aabb();
        b.a -= DVec3::new(0.06, -0.1, 0.06);
        b.b += DVec3::new(0.06, -0.6, 0.06);
        obstacles(w, &b, g, &mut o);
        !o.is_empty()
    }
}

pub struct Hit {
    pub pos: IVec3,
    pub n: IVec3,
    pub t: f32,
    pub at: Vec3,
    pub s: State,
    pub b: Box6,
}
/// Lancer de rayon au plus juste : parcourt les cellules puis teste les vraies boîtes.
pub fn raycast(o: DVec3, d: Vec3, max: f32, liquid: bool, get: &dyn Fn(i32, i32, i32) -> State, solid: &dyn Fn(State, i32, i32, i32) -> bool) -> Option<Hit> {
    let mut p = o.floor().as_ivec3();
    let dd = d.as_dvec3();
    let st = IVec3::new(if d.x > 0.0 { 1 } else { -1 }, if d.y > 0.0 { 1 } else { -1 }, if d.z > 0.0 { 1 } else { -1 });
    let inv = DVec3::new(1.0 / dd.x, 1.0 / dd.y, 1.0 / dd.z);
    let mut tm = DVec3::ZERO;
    for i in 0..3 {
        let edge = p[i] as f64 + if st[i] > 0 { 1.0 } else { 0.0 };
        tm[i] = if dd[i].abs() < 1e-9 { f64::MAX } else { (edge - o[i]) * inv[i] };
    }
    let mut bx = vec![];
    loop {
        let s = get(p.x, p.y, p.z);
        if s != 0 && solid(s, p.x, p.y, p.z) {
            if id(s) == EAU {
                bx.clear();
                if liquid && meta(s) == 0 {
                    bx.push([0.0, 0.0, 0.0, 1.0, 0.875, 1.0]);
                }
            } else {
                boxes(s, false, &mut bx);
            }
            let mut best: Option<Hit> = None;
            for b in &bx {
                let (mut t0, mut t1, mut n) = (f64::MIN, f64::MAX, IVec3::ZERO);
                let mut ok = true;
                for i in 0..3 {
                    let (lo, hi) = (p[i] as f64 + b[i] as f64, p[i] as f64 + b[i + 3] as f64);
                    if dd[i].abs() < 1e-9 {
                        ok &= o[i] >= lo && o[i] <= hi;
                        continue;
                    }
                    let (mut a, mut c) = ((lo - o[i]) * inv[i], (hi - o[i]) * inv[i]);
                    if a > c {
                        std::mem::swap(&mut a, &mut c);
                    }
                    if a > t0 {
                        t0 = a;
                        n = IVec3::ZERO;
                        n[i] = -st[i];
                    }
                    t1 = t1.min(c);
                }
                if ok && t0 <= t1 && t1 > 0.0 && t0 < max as f64 && t0 > -0.5 && best.as_ref().map_or(true, |h| (t0 as f32) < h.t) {
                    let at = (o + dd * t0 - p.as_dvec3()).as_vec3();
                    best = Some(Hit { pos: p, n, t: t0 as f32, at, s, b: *b });
                }
            }
            if best.is_some() {
                return best;
            }
        }
        let i = if tm.x < tm.y { if tm.x < tm.z { 0 } else { 2 } } else if tm.y < tm.z { 1 } else { 2 };
        if tm[i] > max as f64 {
            return None;
        }
        p[i] += st[i];
        tm[i] += inv[i].abs();
    }
}
