//! Objets, inventaire et recettes.
use crate::blocks::{self as b, Tool};
use serde::{Deserialize, Serialize};

macro_rules! items { ($($n:ident = $v:expr),* $(,)?) => { $(pub const $n: u16 = $v;)* } }
items! {
    BATON=256, HOUILLE=257, CUIVRE_BRUT=258, L_CUIVRE=259, FER_BRUT=260, L_FER=261, ECLAT=262, FIBRE=263,
    BAIES=264, VIANDE=265, GIGOT=266, ENCRE=267, GRAINES=268, EPI=269, PAIN=270, SOUPE=271, POISSON=272, POISSON_C=273,
    LUEUR=274, DARD=275, CELESTE=276, FANAL=280, GRAND_FANAL=281, MANTEAU_F=282, MANTEAU_C=283, MANTEAU_R=284, LANCE=285, TRUELLE=286, BARQUE=287, OUTILS=300,
}
pub const TIERS: [&str; 5] = ["en bois", "en pierre", "en cuivre", "en fer", "en luminite"];
pub fn tool_id(tier: u16, kind: u16) -> u16 {
    OUTILS + tier * 4 + kind
}
/// (catégorie, palier 1..5)
pub fn tool(i: u16) -> Option<(Tool, u8)> {
    (OUTILS..OUTILS + 20).contains(&i).then(|| ([Tool::Pick, Tool::Axe, Tool::Shovel, Tool::Sword][((i - OUTILS) % 4) as usize], ((i - OUTILS) / 4 + 1) as u8))
}
pub fn name(i: u16) -> String {
    if i < 256 {
        return b::def(i).name.into();
    }
    if let Some((k, t)) = tool(i) {
        let n = match k { Tool::Pick => "Pioche", Tool::Axe => "Hache", Tool::Shovel => "Pelle", _ => "Épée" };
        return format!("{n} {}", TIERS[t as usize - 1]);
    }
    match i {
        BATON => "Bâton", HOUILLE => "Houille", CUIVRE_BRUT => "Cuivre brut", L_CUIVRE => "Lingot de cuivre", FER_BRUT => "Fer brut",
        L_FER => "Lingot de fer", ECLAT => "Éclat de luminite", FIBRE => "Fibre", BAIES => "Baies", VIANDE => "Viande crue", GIGOT => "Viande grillée",
        ENCRE => "Goutte d'encre", GRAINES => "Graines", EPI => "Épi d'or", PAIN => "Pain", SOUPE => "Soupe de lampignons", POISSON => "Poisson cru",
        POISSON_C => "Poisson grillé", LUEUR => "Lueur en bocal", DARD => "Dard de lueur", CELESTE => "Lanterne céleste", LANCE => "Lance-lueur", TRUELLE => "Truelle du bâtisseur", BARQUE => "Barque", FANAL => "Fanal", GRAND_FANAL => "Grand fanal",
        MANTEAU_F => "Manteau de fibre", MANTEAU_C => "Manteau clouté de cuivre", MANTEAU_R => "Manteau maillé de fer", _ => "?",
    }.into()
}
pub fn max_stack(i: u16) -> u16 {
    if tool(i).is_some() || (FANAL..=BARQUE).contains(&i) || i == SOUPE || i == b::COEUR_AUBE as u16 { 1 } else { 64 }
}
pub fn durability(i: u16) -> u16 {
    tool(i).map_or(0, |t| [60, 140, 260, 520, 1400][t.1 as usize - 1])
}
/// (faim, santé)
pub fn food(i: u16) -> Option<(f32, f32)> {
    Some(match i {
        BAIES => (2.0, 0.0), VIANDE => (2.5, 0.0), GIGOT => (7.0, 1.0), POISSON => (2.0, 0.0), POISSON_C => (5.0, 1.0), PAIN => (6.0, 0.5),
        SOUPE => (8.0, 4.0), x if x == b::CHAMPI_PETIT as u16 => (1.5, 0.0), _ => return None,
    })
}
pub fn attack(i: u16) -> f32 {
    match tool(i) {
        Some((Tool::Sword, t)) => 3.5 + t as f32 * 1.5,
        Some((Tool::Axe, t)) => 2.5 + t as f32,
        Some((_, t)) => 1.5 + t as f32 * 0.5,
        _ => 1.0,
    }
}
/// Réduction de dégâts des manteaux.
pub fn armor(i: u16) -> f32 {
    match i { MANTEAU_F => 0.15, MANTEAU_C => 0.32, MANTEAU_R => 0.5, _ => 0.0 }
}
/// Temps de combustion en secondes.
pub fn fuel(i: u16) -> f32 {
    match i {
        HOUILLE => 80.0, x if x == b::MAGMA as u16 => 240.0, BATON => 5.0, ECLAT => 160.0,
        x if (b::TRONC_AUBIER as u16..=b::TRONC_SAULE as u16).contains(&x) => 18.0,
        x if (b::PL_AUBIER as u16..=b::PL_SAULE as u16).contains(&x) => 12.0,
        _ => 0.0,
    }
}
pub fn smelt(i: u16) -> Option<u16> {
    Some(match i {
        CUIVRE_BRUT => L_CUIVRE, FER_BRUT => L_FER, VIANDE => GIGOT, POISSON => POISSON_C,
        x if x == b::SABLE as u16 => b::VERRE as u16,
        x if x == b::MOELLON as u16 => b::ROCHE as u16,
        x if x == b::ARGILE as u16 => b::BRIQUE as u16,
        x if (b::TRONC_AUBIER as u16..=b::TRONC_SAULE as u16).contains(&x) => HOUILLE,
        _ => return None,
    })
}

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Stack {
    pub id: u16,
    pub n: u16,
    /// usure
    #[serde(default)]
    pub d: u16,
}
impl Stack {
    pub fn new(id: u16, n: u16) -> Stack {
        Stack { id, n, d: 0 }
    }
    pub fn empty(&self) -> bool {
        self.n == 0
    }
    pub fn take(&mut self, k: u16) -> Stack {
        let k = k.min(self.n);
        self.n -= k;
        let r = Stack { n: k, ..*self };
        if self.n == 0 {
            *self = Stack::default();
        }
        r
    }
    pub fn fits(&self, o: &Stack) -> bool {
        self.id == o.id && self.d == 0 && o.d == 0 && max_stack(self.id) > 1
    }
}
/// Range une pile ; renvoie ce qui n'a pas trouvé de place.
pub fn give(inv: &mut [Stack], mut s: Stack) -> Stack {
    let m = max_stack(s.id);
    for q in inv.iter_mut().filter(|q| !q.empty()) {
        if s.n > 0 && q.fits(&s) {
            let k = (m - q.n.min(m)).min(s.n);
            q.n += k;
            s.n -= k;
        }
    }
    for q in inv.iter_mut().filter(|q| q.empty()) {
        if s.n > 0 {
            *q = s.take(m);
        }
    }
    s
}
/// Y a-t-il de la place pour au moins une unité ?
pub fn room(inv: &[Stack], s: &Stack) -> bool {
    inv.iter().any(|q| q.empty() || (q.fits(s) && q.n < max_stack(s.id)))
}
pub fn count(inv: &[Stack], f: &dyn Fn(u16) -> bool) -> u32 {
    inv.iter().filter(|s| !s.empty() && f(s.id)).map(|s| s.n as u32).sum()
}

/// Ingrédient : objet précis ou famille.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ing {
    I(u16),
    Bois,
    Tronc,
    Pierre,
    Laine,
}
impl Ing {
    pub fn ok(&self, i: u16) -> bool {
        match self {
            Ing::I(k) => *k == i,
            Ing::Bois => (b::PL_AUBIER as u16..=b::PL_SAULE as u16).contains(&i),
            Ing::Tronc => (b::TRONC_AUBIER as u16..=b::TRONC_SAULE as u16).contains(&i),
            Ing::Pierre => i == b::MOELLON as u16 || i == b::ROCHE as u16 || i == b::ARDOISE as u16,
            Ing::Laine => (b::LAINE as u16..=b::LAINE_BLEUE as u16).contains(&i),
        }
    }
    pub fn name(&self) -> String {
        match self {
            Ing::I(k) => name(*k),
            Ing::Bois => "Planches".into(),
            Ing::Tronc => "Tronc".into(),
            Ing::Pierre => "Moellon ou roche".into(),
            Ing::Laine => "Laine".into(),
        }
    }
    pub fn icon(&self) -> u16 {
        match self {
            Ing::I(k) => *k,
            Ing::Bois => b::PL_AUBIER as u16,
            Ing::Tronc => b::TRONC_AUBIER as u16,
            Ing::Pierre => b::MOELLON as u16,
            Ing::Laine => b::LAINE as u16,
        }
    }
}
pub struct Recipe {
    pub out: Stack,
    pub ing: Vec<(Ing, u16)>,
    /// demande un établi à proximité
    pub bench: bool,
    pub cat: u8,
}
pub const CATS: [&str; 4] = ["Outils", "Construction", "Lumière", "Vie"];

pub fn recipes() -> &'static [Recipe] {
    static R: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        use Ing::*;
        let mut v = vec![];
        let mut r = |out: u16, n: u16, bench: bool, cat: u8, ing: &[(Ing, u16)]| v.push(Recipe { out: Stack::new(out, n), ing: ing.to_vec(), bench, cat });
        for k in 0..4 {
            r((b::PL_AUBIER + k) as u16, 4, false, 1, &[(I((b::TRONC_AUBIER + k) as u16), 1)]);
        }
        r(BATON, 4, false, 0, &[(Bois, 2)]);
        r(b::ETABLI as u16, 1, false, 0, &[(Bois, 4)]);
        for (t, m) in [(0, Bois), (1, Pierre), (2, I(L_CUIVRE)), (3, I(L_FER)), (4, I(ECLAT))] {
            for (k, n) in [(0, 3), (1, 3), (2, 1), (3, 2)] {
                r(tool_id(t, k), 1, t > 0, 0, &[(m, n), (BATON_I, if k == 3 { 1 } else { 2 })]);
            }
        }
        r(b::FOURNEAU as u16, 1, true, 0, &[(Pierre, 8)]);
        r(b::COFFRE as u16, 1, true, 0, &[(Bois, 8)]);
        r(b::TORCHE as u16, 4, false, 2, &[(I(HOUILLE), 1), (BATON_I, 1)]);
        r(FANAL, 1, true, 2, &[(I(L_CUIVRE), 3), (I(b::VERRE as u16), 1), (I(HOUILLE), 1)]);
        r(GRAND_FANAL, 1, true, 2, &[(I(FANAL), 1), (I(ECLAT), 4), (I(L_FER), 2)]);
        r(b::LANTERNE as u16, 2, true, 2, &[(I(L_CUIVRE), 1), (I(b::VERRE as u16), 1), (I(b::TORCHE as u16), 1)]);
        r(TRUELLE, 1, true, 0, &[(I(L_CUIVRE), 2), (BATON_I, 1)]);
        r(BARQUE, 1, true, 0, &[(Bois, 10), (BATON_I, 4), (I(b::TORCHE as u16), 1)]);
        r(b::EVENT as u16, 1, true, 3, &[(I(L_CUIVRE), 3), (I(b::VERRE as u16), 2), (I(ECLAT), 1)]);
        r(b::LENTILLE as u16, 2, true, 2, &[(I(L_CUIVRE), 2), (I(b::VERRE as u16), 3)]);
        r(b::CARILLON as u16, 2, true, 2, &[(Bois, 2), (I(L_CUIVRE), 1)]);
        r(b::EQUERRE as u16, 1, true, 0, &[(Bois, 4), (I(L_CUIVRE), 1)]);
        r(b::MIROIR as u16, 2, true, 2, &[(I(L_CUIVRE), 1), (I(L_FER), 1), (I(b::VERRE as u16), 2)]);
        for (v, f) in [(b::VITRAIL_R, b::FLEUR_A), (b::VITRAIL_V, b::FOUGERE), (b::VITRAIL_A, b::FLEUR_B)] {
            r(v as u16, 4, true, 2, &[(I(b::VERRE as u16), 4), (I(f as u16), 1)]);
        }
        r(b::VEILLEUSE as u16, 1, true, 2, &[(I(b::LANTERNE as u16), 1), (I(ENCRE), 1)]);
        r(LANCE, 1, true, 0, &[(I(L_CUIVRE), 3), (I(ECLAT), 1), (I(FIBRE), 4), (BATON_I, 2)]);
        r(CELESTE, 2, false, 2, &[(I(b::TORCHE as u16), 1), (I(FIBRE), 2), (BATON_I, 1)]);
        r(DARD, 8, false, 0, &[(I(ECLAT), 1), (BATON_I, 2)]);
        r(b::BLOC_LUMINITE as u16, 1, false, 2, &[(I(ECLAT), 4)]);
        r(b::VOILE as u16, 4, true, 2, &[(I(ECLAT), 1), (I(b::VERRE as u16), 4)]);
        r(b::OMBRE as u16, 4, true, 2, &[(I(ENCRE), 2), (I(b::VERRE as u16), 4)]);
        r(b::COEUR as u16, 1, true, 2, &[(I(ECLAT), 4), (I(L_CUIVRE), 4), (I(ENCRE), 2)]);
        r(b::BRIQUE_ROCHE as u16, 4, true, 1, &[(I(b::ROCHE as u16), 4)]);
        r(b::CHAUME as u16, 2, false, 1, &[(I(FIBRE), 4)]);
        r(b::TUILE_CUIVRE as u16, 4, true, 1, &[(I(L_CUIVRE), 1), (I(b::ARGILE as u16), 2)]);
        r(b::PORTE as u16, 1, true, 1, &[(Bois, 6)]);
        r(b::ECHELLE as u16, 4, false, 1, &[(BATON_I, 6)]);
        r(b::BRIQUE_ANC as u16, 4, true, 1, &[(I(b::ARDOISE as u16), 4), (I(L_CUIVRE), 1)]);
        r(b::GRAVEE as u16, 2, true, 1, &[(I(b::BRIQUE_ANC as u16), 2), (I(L_CUIVRE), 1)]);
        r(b::COUCHE as u16, 1, false, 3, &[(I(FIBRE), 8), (Bois, 3)]);
        r(b::LAINE as u16, 1, false, 3, &[(I(FIBRE), 4)]);
        r(b::LAINE_ROUGE as u16, 2, false, 3, &[(I(b::LAINE as u16), 2), (I(b::FLEUR_A as u16), 1)]);
        r(b::LAINE_BLEUE as u16, 2, false, 3, &[(I(b::LAINE as u16), 2), (I(b::FLEUR_B as u16), 1)]);
        r(PAIN, 1, false, 3, &[(I(EPI), 3)]);
        r(SOUPE, 1, false, 3, &[(I(b::CHAMPI_PETIT as u16), 3), (I(BAIES), 2)]);
        r(MANTEAU_F, 1, true, 3, &[(I(FIBRE), 16)]);
        r(MANTEAU_C, 1, true, 3, &[(I(MANTEAU_F), 1), (I(L_CUIVRE), 6)]);
        r(MANTEAU_R, 1, true, 3, &[(I(MANTEAU_C), 1), (I(L_FER), 8)]);
        v
    })
}
const BATON_I: Ing = Ing::I(BATON);
pub fn can_craft(inv: &[Stack], r: &Recipe) -> bool {
    r.ing.iter().all(|(k, n)| count(inv, &|i| k.ok(i)) >= *n as u32)
}
pub fn craft(inv: &mut [Stack], r: &Recipe) -> Stack {
    for (k, n) in &r.ing {
        let mut left = *n;
        for s in inv.iter_mut() {
            if left > 0 && !s.empty() && k.ok(s.id) {
                left -= s.take(left).n;
            }
        }
    }
    r.out
}

/// Retire `n` objets répondant au critère.
pub fn take(inv: &mut [Stack], f: &dyn Fn(u16) -> bool, n: u32) {
    let mut left = n as u16;
    for s in inv.iter_mut() {
        if left > 0 && !s.empty() && f(s.id) {
            left -= s.take(left).n;
        }
    }
}
/// Regroupe et trie un inventaire.
pub fn sort(inv: &mut [Stack]) {
    let mut v: Vec<Stack> = inv.iter_mut().map(std::mem::take).filter(|s| !s.empty()).collect();
    v.sort_by_key(|s| (if s.id >= OUTILS { 0 } else if s.id >= FANAL { 1 } else if s.id >= 256 { 2 } else { 3 }, s.id));
    for s in v {
        let left = give(inv, s);
        debug_assert!(left.empty());
    }
}
/// Butin d'un bloc cassé en survie.
pub fn drops(s: b::State, tier: u8, right_tool: bool, rnd: &mut dyn FnMut() -> f32) -> Vec<Stack> {
    let i = b::id(s);
    let d = b::def(s);
    let one = |x: u16| vec![Stack::new(x, 1)];
    if d.tier > 0 && (!right_tool || tier < d.tier) {
        return vec![];
    }
    match i {
        b::ROCHE | b::ARDOISE => if i == b::ROCHE { one(b::MOELLON as u16) } else { one(i as u16) },
        b::HERBE | b::LABOUR => one(b::TERRE as u16),
        b::MIN_HOUILLE => vec![Stack::new(HOUILLE, 1 + (rnd() * 2.0) as u16)],
        b::MIN_CUIVRE => vec![Stack::new(CUIVRE_BRUT, 1 + (rnd() * 2.0) as u16)],
        b::MIN_FER => one(FER_BRUT),
        b::MIN_LUMINITE => vec![Stack::new(ECLAT, 1 + (rnd() * 3.0) as u16)],
        b::CRISTAL => if rnd() < 0.35 { one(ECLAT) } else { one(i as u16) },
        b::HERBES | b::FOUGERE | b::BUISSON_SEC => {
            let r = rnd();
            if r < 0.45 { one(FIBRE) } else if r < 0.58 && i == b::HERBES { one(GRAINES) } else { vec![] }
        }
        b::ROSEAU | b::ALGUE => vec![Stack::new(FIBRE, 1 + (rnd() * 2.0) as u16)],
        b::BUISSON => vec![Stack::new(BAIES, if b::meta(s) & 1 == 1 { 2 + (rnd() * 2.0) as u16 } else { 1 })],
        b::FEUILLES_AUBIER..=b::FEUILLES_SAULE => {
            let r = rnd();
            if r < 0.055 { one(b::POUSSE_AUBIER as u16 + (i - b::FEUILLES_AUBIER) as u16) } else if r < 0.13 { one(BATON) } else if r < 0.18 { one(FIBRE) } else if r < 0.21 { one(BAIES) } else { vec![] }
        }
        b::BLE => if b::meta(s) & 3 == 3 { vec![Stack::new(EPI, 1 + (rnd() * 2.0) as u16), Stack::new(GRAINES, 1 + (rnd() * 2.0) as u16)] } else { one(GRAINES) },
        b::PORTE => if b::meta(s) & 1 == 0 { one(i as u16) } else { vec![] },
        b::LIANE => if rnd() < 0.3 { one(LUEUR) } else { one(i as u16) },
        b::EAU | b::BRAISE | b::SOCLE | b::FOYER | b::AIR | b::RAYON => vec![],
        _ => one(i as u16),
    }
}

// --- dessins 16x16 des objets : une lettre par couleur
fn art(i: u16) -> Option<(&'static str, Vec<(char, u32)>)> {
    const PICK: &str = ".....oooooo.....|....ohhhhmmoo...|.....ooommmmdo..|........oobmmdo.|........obBommdo|.......obBo.ommo|......obBo..ommo|.....obBo...omdo|....obBo....odo.|...obBo......o..|..obBo..........|.obBo...........|.oBo............|..o.............|................|................";
    const AXE: &str = "................|......ooo.oo.....|.....ohhmobo....|....ohhmmmBbo...|....ohmmmbBmdo..|....ohmmbBmmdo..|.....oobBommdo..|......obBo.odo..|.....obBo...o...|....obBo........|...obBo.........|..obBo..........|.obBo...........|.oBo............|..o.............|................";
    const SHOV: &str = "..........oooo..|.........ohhmmo.|........ohhmmmdo|........ohmmmmdo|........ommmmdo.|........obmmdo..|.......obBooo...|......obBo......|.....obBo.......|....obBo........|...obBo.........|..obBo..........|.obBo...........|.oBo............|..o.............|................";
    const SWORD: &str = ".............ooo|............ohmo|...........ohmdo|..........ohmdo.|.........ohmdo..|........ohmdo...|.......ohmdo....|......ohmdo.....|..oo.ohmdo......|..ogohmdo.......|...oggdo........|...oggo.........|..obBogo........|.obBo.oo........|.oBo............|..o.............";
    if let Some((k, t)) = tool(i) {
        let a = match k { Tool::Pick => PICK, Tool::Axe => AXE, Tool::Shovel => SHOV, _ => SWORD };
        let p: [u32; 3] = [[0xe4c083, 0xc99b5b, 0x9c7240], [0xb4bbc2, 0x8a929c, 0x646c78], [0xffc08a, 0xe08a4c, 0xa85a2c], [0xf6fafc, 0xc6d0d8, 0x8b98a6], [0xfff8d0, 0xffd76a, 0xe8a030]][t as usize - 1];
        return Some((a, vec![('h', p[0]), ('m', p[1]), ('d', p[2]), ('b', 0x9a7046), ('B', 0x6d4c30), ('g', 0xe0b566), ('o', 0x1d1a26)]));
    }
    let r: (&str, &[(char, u32)]) = match i {
        BATON => ("................|............oo..|...........obbo.|..........obBo..|.........obBo...|........obBo....|.......obBo.....|......obBo......|.....obBo.......|....obBo........|...obBo.........|..obBo..........|.obBo...........|.oBo............|..o.............|................", &[('b', 0xb58752), ('B', 0x7d5838)]),
        HOUILLE => ("................|................|......oooo......|....oodhhdoo....|...odddhhdddo...|...oddddddddoo..|..oddhhdddhhddo.|..odhhhdddhhddo.|..oddhdddddddddo|..odddddhhddddo.|...odddhhhdddo..|...oodddddddoo..|.....ooddddo....|.......oooo.....|................|................", &[('d', 0x2b2b38), ('h', 0x5a5a6e)]),
        CUIVRE_BRUT | FER_BRUT => ("................|................|.....ooooo......|....ohhmmmoo....|...ohhmmmmmdo...|...ohmmmdmmddo..|..ohmmdmmmmhmdo.|..ommmmmmmhhmdo.|..ommhmmdmmmmdo.|..odmmmddmmmddo.|...odmmmmmmddo..|....oddmmdddo...|.....ooddooo....|.......oo.......|................|................", if i == CUIVRE_BRUT { &[('h', 0xffb27a), ('m', 0xd07a42), ('d', 0x8d4a2a)] } else { &[('h', 0xf0dfd4), ('m', 0xc3a596), ('d', 0x876b60)] }),
        L_CUIVRE | L_FER => ("................|................|................|................|.......oooooo...|.....oohhhhhmo..|...oohhhhhhmmdo.|..ohhhhhhhmmddo.|..ommmmmmmmdddo.|..ommmmmmmmddo..|..odmmmmmmddo...|...oooooooooo...|................|................|................|................", if i == L_CUIVRE { &[('h', 0xffc08a), ('m', 0xe08a4c), ('d', 0xa85a2c)] } else { &[('h', 0xf6fafc), ('m', 0xc6d0d8), ('d', 0x8b98a6)] }),
        ECLAT => ("................|........oo......|.......ohho.....|......ohhmo.....|......ohhmdo....|.....ohhhmdo....|.....ohhmmdo....|....ohhhmmdo.o..|....ohhmmmdooho.|.o..ohhmmddohmo.|oho.ohmmmddohmdo|ohmoohmmddohmmdo|ohmdoommddommddo|.ommdoddddoddoo.|..oooooooooooo..|................", &[('h', 0xfffbe0), ('m', 0xffd76a), ('d', 0xe89a30)]),
        FIBRE => ("................|...o........o...|..ohom..o..oho..|..ohmo.oho.ohmo.|...ohmoohmoohmo.|...ohmohhmohmo..|....ohmhmohhmo..|....ohhhmohmo...|.....ohmhhmo....|....orrrrrro....|....oRRRRRRo....|.....ohmhmo.....|....ohmohhmo....|...ohmo.ohmo....|...oo....oo.....|................", &[('h', 0xf0e2b0), ('m', 0xc2ab68), ('r', 0xc95e59), ('R', 0x8c2f35)]),
        BAIES => ("................|.........oo.....|........oggo....|...ooo.ogGo.....|..oggGoogo......|...oGGgogooo....|....ooogohhmo...|..ooo.oohhmmmo..|.ohhmo.ohmmmdo..|ohhmmmoommmddo..|ohmmmdoodmddo...|ommmddo.oooo....|.odddohhmo......|..oooohmmdo.....|.....odmdo......|......ooo.......", &[('h', 0xffa090), ('m', 0xdb3e48), ('d', 0x8f2234), ('g', 0x6cae58), ('G', 0x3e7a3c)]),
        VIANDE | GIGOT => ("................|......ooooo.....|....oohhhmmoo...|...ohhhmmmmmmo..|..ohhmmfmmmmmdo.|..ohmmffmmmmmdo.|..ommmfmmmmmddo.|..ommmmmmmmddo..|...ommmmmdddo...|....oommddoo....|....owoooo......|...owwo.........|.oowwo..........|.owwwo..........|..owwo..........|...oo...........", if i == VIANDE { &[('h', 0xf79a92), ('m', 0xd95f63), ('d', 0x9e3346), ('f', 0xffd9cc), ('w', 0xf2e8d8)] } else { &[('h', 0xd99255), ('m', 0xa9602f), ('d', 0x6e3a20), ('f', 0xf0bb7a), ('w', 0xf2e8d8)] }),
        ENCRE => ("................|.......oo.......|.......oo.......|......ohdo......|......ohdo......|.....ohhddo.....|....ohhdddo.....|....ohddddDo....|...ohhddddDDo...|...ohddddddDo...|...ohdpdddDDo...|...odppddpDDo...|...odddddDDDo...|....odddDDDo....|.....oooooo.....|................", &[('h', 0x8c7ad8), ('d', 0x3b2d6b), ('D', 0x221844), ('p', 0xc4b6ff)]),
        GRAINES => ("................|................|....oo..........|...ohmo...oo....|...ommo..ohmo...|....oo...ommo...|..........oo....|......oo........|.....ohmo...oo..|.....ommo..ohmo.|......oo...ommo.|..oo........oo..|.ohmo...oo......|.ommo..ohmo.....|..oo...ommo.....|........oo......", &[('h', 0xf0dc98), ('m', 0xb99a4c)]),
        EPI => ("...........oo...|..........ohho..|........oohmho..|.......ohhmmo...|......ohmmhho...|.....oohmhmmo...|....ohhmmmho....|....ohmmhmmo....|....ohmmmho.....|.....oomoo......|......oso.......|.....oso........|....oso.........|...oso..........|..oso...........|..oo............", &[('h', 0xffe08c), ('m', 0xd9a441), ('s', 0xb8923f)]),
        PAIN => ("................|................|................|........oooo....|.....ooohhhmoo..|...oohhhchhmmmo.|..ohhchhhchmmmdo|.ohhhhchhhmmmmdo|.ohchhhhmmmmmddo|.ommhhmmmmmmddo.|.odmmmmmmmdddo..|..ooddddddooo...|....oooooo......|................|................|................", &[('h', 0xf0bd6e), ('m', 0xcf8d43), ('d', 0x94592a), ('c', 0xffe4a8)]),
        SOUPE => ("................|................|......w...w.....|.....w...w......|......w...w.....|................|..oooooooooooo..|.osstsssptssspo.|.obsspsstssssBo.|.obbbbbbbbbbBBo.|..obbbbbbbbBBo..|..obbbbbbbBBBo..|...obbbbbBBBo...|....ooBBBBoo....|.....oooooo.....|................", &[('s', 0x2f8f8c), ('t', 0x9ff5df), ('p', 0xdb3e48), ('b', 0xb07a4a), ('B', 0x7a4e2e), ('w', 0xd8e2ea)]),
        POISSON | POISSON_C => ("................|................|................|......oooo......|....oohhhhoo..o.|...ohhhhhmmmooho|..ohehhhmmmmmhmo|.ohhhhhmmmmmmmo.|.ommmhmmmmdmmmo.|..odmmmmdddoodmo|...odddddoo..oo.|....ooooo.......|................|................|................|................", if i == POISSON { &[('h', 0xbfe6ea), ('m', 0x6fb3c4), ('d', 0x3f7d96), ('e', 0x14202c)] } else { &[('h', 0xe8b878), ('m', 0xb97c42), ('d', 0x7a4a28), ('e', 0x14202c)] }),
        LUEUR => ("................|.....oooooo.....|.....obbbbo.....|......oooo......|.....oggggo.....|....oggggggo....|...oggghhgggo...|...ogghwwhggo...|...ogghwwhggo...|...oggghhgggo...|...oggggggggo...|...oggggggggo...|....oooooooo....|................|................|................", &[('b', 0xb58752), ('g', 0x9adfd0), ('h', 0xfff0a0), ('w', 0xffffff)]),
        DARD => ("................|............www.|...........wyyw.|..........wyyyw.|..........wyyw..|.........obww...|........obBo....|.......obBo.....|......obBo......|.....obBo.......|....obBo........|..rrbBo.........|..rRBo..........|.rRrr...........|.rr.............|................", &[('w', 0xfff6d0), ('y', 0xffc65a), ('b', 0xb58752), ('B', 0x7d5838), ('r', 0x63d2c0), ('R', 0x2f8f8c)]),
        CELESTE => ("................|......oooo......|....oorrrroo....|....orrrrrro....|...orrmmmmrro...|...ormmmmmmro...|...obbbbbbbbo...|...ommhhhhmmo...|...ommhhhhmmo...|....omhwwhmo....|....omhwwhmo....|....ohwwwwho....|.....oBBBBo.....|......owwo......|.......oo.......|................", &[('r', 0xd86a34), ('m', 0xf09a48), ('h', 0xffc878), ('w', 0xfff2c0), ('b', 0x9a6a3e), ('B', 0x6d4c30)]),
        LANCE => ("................|...oo...........|..oggo..........|..oGggo.....ww..|...oGggo...wyyw.|....oGggoobwyyw.|.....oGggbbbww..|......obbBbbo...|......obBobggo..|.....obBo.oGggo.|....obBo...oGggo|...obBo.....oGgo|..obBo.......ooo|.obBo...........|.obo............|..o.............", &[('g', 0xffc08a), ('G', 0xb8663a), ('b', 0xb58752), ('B', 0x6d4c30), ('w', 0xfff6d0), ('y', 0xffc65a)]),
        BARQUE => ("................|..oo............|.oyyo...........|.oyyo.........o.|..oo.........obo|..obo.......obbo|..obbo....oobbo.|.otttoooootttto.|.ottttttttttttoo|..obBbbBbbBbbBo.|..oBbbBbbBbbBoo.|...obbBbbBbboo..|....oooooooo....|................|................|................", &[('b', 0x9a7046), ('B', 0x6d4c30), ('t', 0x4aa79a), ('y', 0xffd27a)]),
        TRUELLE => ("................|............ooo.|...........ohhmo|..........ohhhmo|.........ohhhhmo|........ohhhhhmo|.......ohhhhhmdo|......ohhhhhmdo.|.....ohhmmmmdo..|......oooomdo...|.......obooo....|......obBo......|....oobBo.......|...obBoo........|..obBBo.........|...ooo..........", &[('h', 0xffc08a), ('m', 0xe08a4c), ('d', 0xa85a2c), ('b', 0xb58752), ('B', 0x6d4c30)]),
        FANAL | GRAND_FANAL => ("......oooo......|.....ob..bo.....|.....ob..bo.....|....obbbbbbo....|...obbbbbbBBo...|...oooooooooo...|...obhhhhhhBo...|...obhwwwwhBo...|...obhwwwwhBo...|...obhwwwwhBo...|...obhhwwhhBo...|...obhhhhhhBo...|...oooooooooo...|..obbbbbbbBBBo..|..oooooooooooo..|................", if i == FANAL { &[('b', 0xe0b566), ('B', 0x9a6d36), ('h', 0xffb84a), ('w', 0xfff3c9)] } else { &[('b', 0xd6e2ea), ('B', 0x8b98a6), ('h', 0xffd76a), ('w', 0xffffff)] }),
        MANTEAU_F | MANTEAU_C | MANTEAU_R => ("................|....ooo..ooo....|..oohhhoohhmoo..|.ohhhmmhhmmmmdo.|.ohhhmmmmmmmmdo.|.ohmohmsmmmmomo.|.ohoohmmmsmmoodo|.oo.ohmsmmmmo.oo|....ohmmmsmdo...|....ohmsmmmdo...|....ohmmmsmdo...|....ohmsmmmdo...|...ohhmmmsmddo..|...ohhmmmmmddo..|...oooooooooo...|................", match i {
            MANTEAU_F => &[('h', 0xe9dcb4), ('m', 0xc2ab68), ('d', 0x8a7440), ('s', 0xc2ab68)],
            MANTEAU_C => &[('h', 0x4f86a0), ('m', 0x346a7a), ('d', 0x204654), ('s', 0xf0a868)],
            _ => &[('h', 0xc6d0d8), ('m', 0x7d8a98), ('d', 0x4b5764), ('s', 0xf6fafc)],
        }),
        _ => return None,
    };
    let mut p = r.1.to_vec();
    p.push(('o', 0x1d1a26));
    Some((r.0, p))
}
/// Pixel d'un objet dessiné (grille 16x16).
pub fn pixel(i: u16) -> Option<impl Fn(i32, i32) -> Option<[u8; 3]>> {
    let (a, p) = art(i)?;
    let rows: Vec<Vec<char>> = a.split('|').map(|r| r.chars().collect()).collect();
    Some(move |x: i32, y: i32| {
        let c = *rows.get(y as usize)?.get(x as usize)?;
        let v = p.iter().find(|q| q.0 == c)?.1;
        Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
    })
}
/// Rayon du catalogue créatif : construction, lumière, nature, objets.
pub fn rayon(i: u16) -> usize {
    use b::*;
    if i >= 256 { return 3; }
    let k = i as u8;
    if matches!(k, MIN_LUMINITE | BLOC_LUMINITE | VERRE | VITRAIL_R..=VITRAIL_A | TORCHE | LANTERNE | VOILE | OMBRE | CRISTAL | LENTILLE | VEILLEUSE | MIROIR | CARILLON | COEUR | COEUR_AUBE | MAGMA | AMETHE) { return 1; }
    let d = def(i);
    if matches!(k, ROCHE..=FEUILLES_SAULE | CHAMPI_PIED..=MIN_FER | MOUSSE | CORAIL_ROSE..=EVENT) || matches!(d.kind, Kind::Cross | Kind::Leaves | Kind::Crop) { 2 } else { 0 }
}
pub fn all() -> Vec<u16> {
    let mut v: Vec<u16> = (1..=b::CARILLON as u16).filter(|i| ![b::RAYON, b::EAU, b::BLE, b::LABOUR, b::SOCLE, b::FOYER, b::BRAISE].contains(&(*i as u8))).collect();
    v.extend(BATON..=CELESTE);
    v.extend(FANAL..=BARQUE);
    v.extend(OUTILS..OUTILS + 20);
    v
}
