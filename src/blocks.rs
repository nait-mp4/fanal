//! Registre des blocs. Un état de bloc tient sur 16 bits :
//! bits 0-7 identifiant, bits 8-15 métadonnées.
//! Pour les blocs sculptables : forme (3 bits) | orientation (2 bits) | retourné (1 bit).
use std::sync::OnceLock;

pub type State = u16;
#[inline(always)]
pub fn id(s: State) -> u8 {
    s as u8
}
#[inline(always)]
pub fn meta(s: State) -> u8 {
    (s >> 8) as u8
}
#[inline(always)]
pub fn state(id: u8, meta: u8) -> State {
    id as u16 | (meta as u16) << 8
}

macro_rules! ids { ($($n:ident = $v:expr),* $(,)?) => { $(pub const $n: u8 = $v;)* } }
ids! {
    AIR=0, ROCHE=1, TERRE=2, HERBE=3, SABLE=4, EAU=5, GRES=6, GRAVIER=7, NEIGE=8, GLACE=9, ARGILE=10,
    ARDOISE=11, CRAIE=12, TRONC_AUBIER=13, TRONC_CUIVRE=14, TRONC_PIN=15, TRONC_SAULE=16,
    FEUILLES_AUBIER=17, FEUILLES_CUIVRE=18, FEUILLES_PIN=19, FEUILLES_SAULE=20,
    PL_AUBIER=21, PL_CUIVRE=22, PL_PIN=23, PL_SAULE=24, CHAMPI_PIED=25, CHAMPI_CHAPEAU=26,
    MIN_HOUILLE=27, MIN_CUIVRE=28, MIN_FER=29, MIN_LUMINITE=30, MOELLON=31, BRIQUE_ROCHE=32, BRIQUE=33,
    VERRE=34, CHAUME=35, LAINE=36, LAINE_ROUGE=37, LAINE_BLEUE=38, TUILE_CUIVRE=39, BLOC_LUMINITE=40,
    ETABLI=41, FOURNEAU=42, COFFRE=43, COUCHE=44, TORCHE=45, LANTERNE=46, PORTE=47, ECHELLE=48,
    VOILE=49, OMBRE=50, HERBES=51, FLEUR_A=52, FLEUR_B=53, FLEUR_C=54, BUISSON=55, ROSEAU=56,
    CHAMPI_PETIT=57, ALGUE=58, CORAIL=59, BUISSON_SEC=60, AIGUILLON=61, FOUGERE=62, BRIQUE_ANC=63,
    CRISTAL=64, LABOUR=65, BLE=66, COEUR=67, SOCLE=68, FOYER=69, GRAVEE=70,
    POUSSE_AUBIER=71, POUSSE_CUIVRE=72, POUSSE_PIN=73, POUSSE_SAULE=74, BRAISE=75, COEUR_AUBE=76,
    LIANE=77, MOUSSE=78, MAGMA=79, AMETHE=80, STALACTITE=81, STALAGMITE=82,
    LENTILLE=83, VEILLEUSE=84, RAYON=85,
    CORAIL_ROSE=86, CORAIL_OR=87, CORAIL_AZUR=88, EVENT=89,
    MIROIR=90, VITRAIL_R=91, VITRAIL_V=92, VITRAIL_A=93, EQUERRE=94, CARILLON=95,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Air,
    Cube,
    Leaves,
    Water,
    Cross,
    Torch,
    Lamp,
    Door,
    Ladder,
    Bed,
    Chest,
    Glass,
    Phase,
    Crop,
    /// plaque polie en diagonale
    Mirror,
    /// tube pendu dans un cadre
    Chime,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    None,
    Pick,
    Axe,
    Shovel,
    Sword,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Snd {
    Stone,
    Dirt,
    Grass,
    Sand,
    Wood,
    Leaf,
    Glass,
    Snow,
    Wool,
    Water,
    Magic,
}

#[derive(Clone)]
pub struct Block {
    pub name: &'static str,
    /// +X -X +Y -Y +Z -Z
    pub tex: [u16; 6],
    pub kind: Kind,
    /// cube plein qui bloque la lumière et cache ses voisins
    pub opaque: bool,
    pub solid: bool,
    pub light: [u8; 3],
    pub hard: f32,
    pub tool: Tool,
    pub tier: u8,
    pub snd: Snd,
    pub sculpt: bool,
    pub tint: bool,
}

pub mod tx {
    macro_rules! t { ($($n:ident = $v:expr),* $(,)?) => { $(pub const $n: u16 = $v;)* } }
    t! {
        ROCHE=0, TERRE=1, HERBE_H=2, HERBE_C=3, SABLE=4, EAU=5, GRES_C=6, GRES_H=7, GRAVIER=8, NEIGE=9,
        GLACE=10, ARGILE=11, ARDOISE=12, CRAIE=13, TRONC_C=14, TRONC_B=18, FEUILLES=22, TOUFFE=26,
        PLANCHES=30, CHAMPI_PIED=34, CHAMPI_CHAPEAU=35, HOUILLE=36, CUIVRE=37, FER=38, LUMINITE=39,
        MOELLON=40, BRIQUE_ROCHE=41, BRIQUE=42, VERRE=43, CHAUME=44, LAINE=45, LAINE_R=46, LAINE_B=47,
        TUILE=48, BLOC_LUM=49, ETABLI_H=50, ETABLI_C=51, FOUR_F=52, FOUR_C=53, FOUR_ON=54, COFFRE_H=55,
        COFFRE_F=56, COFFRE_C=57, COUCHE_H=58, COUCHE_C=59, TORCHE=60, LANT_ON=61, LANT_OFF=62,
        PORTE_B=63, PORTE_H=64, ECHELLE=65, VOILE=66, OMBRE=67, HERBES=68, FLEUR_A=69, FLEUR_B=70,
        FLEUR_C=71, BUISSON=72, BUISSON_B=73, ROSEAU=74, CHAMPI_P=75, ALGUE=76, CORAIL=77, SEC=78,
        AIG_C=79, AIG_H=80, FOUGERE=81, BRIQUE_ANC=82, CRISTAL=83, LABOUR=84, BLE=85, COEUR=89, SOCLE=90,
        FEU=91, METAL=92, FISSURE=93, FOYER_H=101, FOYER_C=102, FOYER_ON=103, GRAVEE=104, POUSSE=105, BRAISE=109, AUBE=110, LIANE=111, MOUSSE_H=112, MOUSSE_C=113, MAGMA=114, AMETHE=115, STALAC=116, STALAG=117, LENT_F=118, LENT_ON=119, LENT_DOS=120, LENT_C=121, VEIL_ON=122, VEIL_OFF=123, CORAIL_R=124, CORAIL_O=125, CORAIL_A=126, EVENT_H=127, EVENT_C=128, VITRAIL_R=129, VITRAIL_V=130, VITRAIL_A=131, MIROIR=132, EQ_X=133, EQ_Z=134, EQ_XZ=135, EQ_C=136, CARILLON=137, COUNT=138,
    }
}

static TABLE: OnceLock<Vec<Block>> = OnceLock::new();
pub fn table() -> &'static [Block] {
    TABLE.get_or_init(build)
}
#[inline(always)]
pub fn def(s: State) -> &'static Block {
    &table()[(s & 255) as usize]
}

/// Tables plates pour les boucles chaudes.
pub struct Flat {
    pub opaque: [bool; 256],
    pub emit: [[u8; 3]; 256],
}
static FLAT: OnceLock<Flat> = OnceLock::new();
pub fn flat() -> &'static Flat {
    FLAT.get_or_init(|| {
        let mut f = Flat { opaque: [false; 256], emit: [[0; 3]; 256] };
        for (i, b) in table().iter().enumerate() {
            f.opaque[i] = b.opaque;
            f.emit[i] = b.light;
        }
        f
    })
}
/// Opaque en tenant compte de la forme sculptée.
#[inline(always)]
pub fn opaque(f: &Flat, s: State) -> bool {
    f.opaque[(s & 255) as usize] && (s >> 8) & 7 == 0
}
#[inline(always)]
pub fn emission(f: &Flat, s: State) -> [u8; 3] {
    let i = id(s);
    // une lanterne éteinte ou un fourneau froid n'éclairent pas
    if (i == LANTERNE && meta(s) & 1 == 1) || (i == FOURNEAU && meta(s) & 8 == 0) || (i == COEUR && meta(s) & 1 == 0) || (i == FOYER && meta(s) & 1 == 0) || (i == VEILLEUSE && meta(s) & 1 == 0) {
        return [0; 3];
    }
    if i == RAYON { return LUEURS[(meta(s) & 3) as usize]; }
    f.emit[i as usize]
}

/// Lumière d'un rayon : clair, rouge, vert, azur.
pub const LUEURS: [[u8; 3]; 4] = [[13, 12, 9], [15, 4, 2], [5, 14, 4], [3, 10, 15]];
/// Ce qu'un vitrail retient de la lumière qui le traverse.
#[inline(always)]
pub fn filtre(s: State) -> [u16; 3] {
    match id(s) {
        VITRAIL_R => [0, 9, 9],
        VITRAIL_V => [9, 0, 7],
        VITRAIL_A => [10, 3, 0],
        _ => [0; 3],
    }
}

fn build() -> Vec<Block> {
    let air = Block {
        name: "Air", tex: [0; 6], kind: Kind::Air, opaque: false, solid: false, light: [0; 3], hard: 0.0,
        tool: Tool::None, tier: 0, snd: Snd::Stone, sculpt: false, tint: false,
    };
    let mut v = vec![air.clone(); 256];
    let all = |t: u16| [t; 6];
    let col = |side: u16, top: u16| [side, side, top, top, side, side];
    let cube = |name, tex, hard, tool, tier, snd| Block {
        name, tex, kind: Kind::Cube, opaque: true, solid: true, hard, tool, tier, snd, ..air.clone()
    };
    use Snd::*;
    use Tool::*;
    let mut set = |i: u8, b: Block| v[i as usize] = b;
    set(ROCHE, cube("Roche", all(tx::ROCHE), 1.5, Pick, 1, Stone));
    set(ARDOISE, cube("Ardoise", all(tx::ARDOISE), 2.2, Pick, 1, Stone));
    set(CRAIE, cube("Craie", all(tx::CRAIE), 1.2, Pick, 1, Stone));
    set(GRES, cube("Grès", col(tx::GRES_C, tx::GRES_H), 1.2, Pick, 1, Stone));
    set(TERRE, cube("Terre", all(tx::TERRE), 0.55, Shovel, 0, Dirt));
    set(HERBE, Block { tint: true, ..cube("Herbe", [tx::HERBE_C, tx::HERBE_C, tx::HERBE_H, tx::TERRE, tx::HERBE_C, tx::HERBE_C], 0.6, Shovel, 0, Grass) });
    set(SABLE, cube("Sable", all(tx::SABLE), 0.5, Shovel, 0, Sand));
    set(GRAVIER, cube("Gravier", all(tx::GRAVIER), 0.6, Shovel, 0, Sand));
    set(NEIGE, cube("Neige", all(tx::NEIGE), 0.35, Shovel, 0, Snow));
    set(ARGILE, cube("Argile", all(tx::ARGILE), 0.6, Shovel, 0, Dirt));
    set(GLACE, Block { opaque: false, kind: Kind::Glass, ..cube("Glace", all(tx::GLACE), 0.5, Pick, 0, Glass) });
    set(EAU, Block { name: "Eau", tex: all(tx::EAU), kind: Kind::Water, snd: Water, ..air.clone() });
    for (k, (n_t, n_f, n_p)) in [
        ("Tronc d'aubier", "Feuilles d'aubier", "Planches d'aubier"),
        ("Tronc cuivré", "Feuilles cuivrées", "Planches cuivrées"),
        ("Tronc de pin bleu", "Aiguilles de pin bleu", "Planches de pin bleu"),
        ("Tronc de saule blanc", "Feuilles de saule", "Planches de saule"),
    ].into_iter().enumerate() {
        let k16 = k as u16;
        let k = k as u8;
        set(TRONC_AUBIER + k, cube(n_t, col(tx::TRONC_C + k16, tx::TRONC_B + k16), 1.6, Axe, 0, Wood));
        set(FEUILLES_AUBIER + k, Block { kind: Kind::Leaves, opaque: false, ..cube(n_f, all(tx::FEUILLES + k16), 0.25, None, 0, Leaf) });
        set(PL_AUBIER + k, Block { sculpt: true, ..cube(n_p, all(tx::PLANCHES + k16), 1.4, Axe, 0, Wood) });
    }
    set(CHAMPI_PIED, cube("Pied de lampignon", all(tx::CHAMPI_PIED), 0.7, Axe, 0, Wool));
    set(CHAMPI_CHAPEAU, Block { light: [2, 9, 8], ..cube("Chapeau de lampignon", all(tx::CHAMPI_CHAPEAU), 0.6, Axe, 0, Wool) });
    set(MIN_HOUILLE, cube("Filon de houille", all(tx::HOUILLE), 1.8, Pick, 1, Stone));
    set(MIN_CUIVRE, cube("Filon de cuivre", all(tx::CUIVRE), 2.2, Pick, 2, Stone));
    set(MIN_FER, cube("Filon de fer", all(tx::FER), 2.6, Pick, 2, Stone));
    set(MIN_LUMINITE, Block { light: [9, 7, 3], ..cube("Filon de luminite", all(tx::LUMINITE), 3.0, Pick, 3, Stone) });
    let sc = |b: Block| Block { sculpt: true, ..b };
    set(MOELLON, sc(cube("Moellon", all(tx::MOELLON), 1.6, Pick, 1, Stone)));
    set(BRIQUE_ROCHE, sc(cube("Pierre taillée", all(tx::BRIQUE_ROCHE), 1.8, Pick, 1, Stone)));
    set(BRIQUE, sc(cube("Briques", all(tx::BRIQUE), 1.8, Pick, 1, Stone)));
    set(VERRE, Block { opaque: false, kind: Kind::Glass, sculpt: true, ..cube("Verre", all(tx::VERRE), 0.3, None, 0, Glass) });
    set(CHAUME, sc(cube("Chaume", all(tx::CHAUME), 0.4, None, 0, Grass)));
    set(LAINE, sc(cube("Laine écrue", all(tx::LAINE), 0.5, None, 0, Wool)));
    set(LAINE_ROUGE, sc(cube("Laine garance", all(tx::LAINE_R), 0.5, None, 0, Wool)));
    set(LAINE_BLEUE, sc(cube("Laine pastel", all(tx::LAINE_B), 0.5, None, 0, Wool)));
    set(TUILE_CUIVRE, sc(cube("Tuiles de cuivre", all(tx::TUILE), 1.6, Pick, 1, Stone)));
    set(BLOC_LUMINITE, Block { light: [15, 13, 8], ..cube("Bloc de luminite", all(tx::BLOC_LUM), 1.5, Pick, 1, Glass) });
    set(ETABLI, cube("Établi", [tx::ETABLI_C, tx::ETABLI_C, tx::ETABLI_H, tx::PLANCHES, tx::ETABLI_C, tx::ETABLI_C], 1.4, Axe, 0, Wood));
    // la face avant du fourneau est choisie par l'orientation (voir face_tex)
    set(FOURNEAU, Block { light: [13, 8, 3], ..cube("Fourneau", all(tx::FOUR_C), 2.0, Pick, 1, Stone) });
    set(COFFRE, Block { kind: Kind::Chest, opaque: false, ..cube("Coffre", col(tx::COFFRE_C, tx::COFFRE_H), 1.4, Axe, 0, Wood) });
    set(COUCHE, Block { kind: Kind::Bed, opaque: false, ..cube("Couche de voyage", col(tx::COUCHE_C, tx::COUCHE_H), 0.4, None, 0, Wool) });
    set(TORCHE, Block { name: "Torche", tex: all(tx::TORCHE), kind: Kind::Torch, light: [14, 10, 5], hard: 0.05, snd: Wood, ..air.clone() });
    set(LANTERNE, Block { kind: Kind::Lamp, opaque: false, light: [15, 12, 7], ..cube("Lanterne", col(tx::LANT_ON, tx::METAL), 0.4, None, 0, Glass) });
    set(PORTE, Block { kind: Kind::Door, opaque: false, ..cube("Porte", all(tx::PORTE_B), 1.2, Axe, 0, Wood) });
    set(ECHELLE, Block { name: "Échelle", tex: all(tx::ECHELLE), kind: Kind::Ladder, hard: 0.4, tool: Axe, snd: Wood, ..air.clone() });
    set(VOILE, Block { kind: Kind::Phase, opaque: false, ..cube("Pierre de veille", all(tx::VOILE), 1.0, Pick, 0, Magic) });
    set(OMBRE, Block { kind: Kind::Phase, opaque: false, ..cube("Pierre d'ombre", all(tx::OMBRE), 1.0, Pick, 0, Magic) });
    let cross = |name, t: u16| Block { name, tex: all(t), kind: Kind::Cross, hard: 0.03, snd: Leaf, ..air.clone() };
    set(HERBES, Block { tint: true, ..cross("Herbes hautes", tx::HERBES) });
    set(FOUGERE, Block { tint: true, ..cross("Fougère", tx::FOUGERE) });
    set(FLEUR_A, cross("Soucière", tx::FLEUR_A));
    set(FLEUR_B, cross("Clochelune", tx::FLEUR_B));
    set(FLEUR_C, cross("Bruyère", tx::FLEUR_C));
    set(BUISSON, cross("Buisson à baies", tx::BUISSON));
    set(ROSEAU, cross("Roseau", tx::ROSEAU));
    set(CHAMPI_PETIT, Block { light: [1, 6, 5], ..cross("Lampignon", tx::CHAMPI_P) });
    set(ALGUE, cross("Algue", tx::ALGUE));
    set(CORAIL, Block { light: [4, 1, 3], ..cross("Corail braise", tx::CORAIL) });
    set(BUISSON_SEC, cross("Broussaille", tx::SEC));
    set(AIGUILLON, cube("Aiguillon", col(tx::AIG_C, tx::AIG_H), 0.6, Axe, 0, Wood));
    set(BRIQUE_ANC, sc(cube("Pierre des Veilleurs", all(tx::BRIQUE_ANC), 2.4, Pick, 1, Stone)));
    set(CRISTAL, Block { light: [7, 4, 11], kind: Kind::Cross, tex: all(tx::CRISTAL), hard: 0.5, tool: Pick, snd: Glass, name: "Cristal d'améthe", ..air.clone() });
    set(LABOUR, cube("Terre labourée", [tx::TERRE, tx::TERRE, tx::LABOUR, tx::TERRE, tx::TERRE, tx::TERRE], 0.55, Shovel, 0, Dirt));
    set(BLE, Block { kind: Kind::Crop, ..cross("Blé d'or", tx::BLE) });
    set(COEUR, Block { light: [8, 12, 15], ..cube("Cœur d'aéronef", all(tx::COEUR), 1.5, Pick, 0, Magic) });
    set(SOCLE, cube("Socle", all(tx::SOCLE), -1.0, Pick, 9, Stone));
    set(FOYER, Block { light: [15, 13, 9], ..cube("Foyer de phare", col(tx::FOYER_C, tx::FOYER_H), -1.0, Pick, 9, Glass) });
    set(GRAVEE, sc(cube("Pierre gravée", all(tx::GRAVEE), 2.4, Pick, 1, Stone)));
    for (k, n) in ["Pousse d'aubier", "Pousse de cuivrier", "Pousse de pin bleu", "Pousse de saule rose"].into_iter().enumerate() {
        set(POUSSE_AUBIER + k as u8, cross(n, tx::POUSSE + k as u16));
    }
    set(BRAISE, Block { light: [14, 12, 7], ..cross("Braise de lueur", tx::BRAISE) });
    set(COEUR_AUBE, Block { light: [15, 13, 10], ..cube("Cœur d'aube", all(tx::AUBE), 1.0, None, 0, Magic) });
    set(LIANE, Block { light: [9, 7, 3], ..cross("Liane luisante", tx::LIANE) });
    set(MOUSSE, cube("Mousse des profondeurs", [tx::MOUSSE_C, tx::MOUSSE_C, tx::MOUSSE_H, tx::ARDOISE, tx::MOUSSE_C, tx::MOUSSE_C], 0.8, None, 0, Grass));
    set(MAGMA, Block { light: [13, 5, 1], ..cube("Roche ardente", all(tx::MAGMA), 1.6, Pick, 1, Stone) });
    set(AMETHE, Block { light: [1, 1, 3], ..cube("Améthe", all(tx::AMETHE), 1.2, Pick, 1, Glass) });
    set(STALACTITE, Block { snd: Stone, ..cross("Stalactite", tx::STALAC) });
    set(STALAGMITE, Block { snd: Stone, ..cross("Stalagmite", tx::STALAG) });
    set(LENTILLE, cube("Lentille", all(tx::LENT_C), 1.0, Pick, 0, Glass));
    set(VEILLEUSE, Block { light: [9, 13, 15], ..cube("Veilleuse", all(tx::VEIL_ON), 0.8, Pick, 0, Glass) });
    for (k, (n, l)) in [("Corail rose", [5, 2, 4]), ("Corail d'or", [5, 4, 1]), ("Corail d'azur", [1, 4, 5])].into_iter().enumerate() {
        set(CORAIL_ROSE + k as u8, Block { light: l, ..cube(n, all(tx::CORAIL_R + k as u16), 0.7, Pick, 0, Stone) });
    }
    set(EVENT, Block { light: [3, 9, 9], ..cube("Évent", col(tx::EVENT_C, tx::EVENT_H), 1.2, Pick, 0, Glass) });
    for (k, n) in ["Vitrail garance", "Vitrail mousse", "Vitrail azur"].into_iter().enumerate() {
        set(VITRAIL_R + k as u8, Block { opaque: false, kind: Kind::Glass, sculpt: true, ..cube(n, all(tx::VITRAIL_R + k as u16), 0.3, None, 0, Glass) });
    }
    set(EQUERRE, cube("Équerre du bâtisseur", [tx::EQ_C, tx::EQ_C, tx::EQ_X, tx::PLANCHES, tx::EQ_C, tx::EQ_C], 1.0, Axe, 0, Wood));
    set(CARILLON, Block { opaque: false, solid: false, kind: Kind::Chime, ..cube("Carillon", all(tx::CARILLON), 0.4, None, 0, Glass) });
    set(MIROIR, Block { opaque: false, solid: false, kind: Kind::Mirror, ..cube("Miroir", all(tx::MIROIR), 0.4, None, 0, Glass) });
    set(RAYON, Block { name: "Rayon", light: [13, 12, 9], ..air.clone() });
    v
}

/// Texture d'une face en tenant compte de l'orientation.
#[inline]
pub fn face_tex(s: State, face: usize) -> u16 {
    let d = def(s);
    match id(s) {
        FOURNEAU if face == FRONT[(meta(s) >> 4 & 3) as usize] => if meta(s) & 8 != 0 { tx::FOUR_ON } else { tx::FOUR_F },
        LENTILLE => {
            let k = (meta(s) >> 4 & 7) as usize;
            if face == k { if meta(s) & 8 != 0 { tx::LENT_ON } else { tx::LENT_F } } else if face == k ^ 1 { tx::LENT_DOS } else { tx::LENT_C }
        }
        VEILLEUSE if meta(s) & 1 == 0 => tx::VEIL_OFF,
        EQUERRE if face == 2 => tx::EQ_X + (meta(s) >> 4 & 3).min(2) as u16,
        FOYER if meta(s) & 1 == 1 && face != 2 && face != 3 => tx::FOYER_ON,
        _ => d.tex[face],
    }
}
/// Orientation 0..3 -> face regardant le joueur (0:+Z 1:-X 2:-Z 3:+X).
pub const FRONT: [usize; 4] = [4, 1, 5, 0];

pub const SHAPES: [&str; 8] = ["Cube", "Dalle", "Escalier", "Pente", "Pilier", "Panneau", "Poutre", "Quart"];
#[inline]
pub fn shape(s: State) -> (u8, u8, bool) {
    let m = meta(s);
    (m & 7, m >> 3 & 3, m >> 5 & 1 == 1)
}
pub fn shape_meta(shape: u8, rot: u8, flip: bool) -> u8 {
    shape | (rot & 3) << 3 | (flip as u8) << 5
}

pub type Box6 = [f32; 6];
/// Tourne une boîte autour de l'axe vertical du bloc (0..3 quarts de tour).
pub fn rot_box(b: Box6, r: u8) -> Box6 {
    let mut b = b;
    for _ in 0..r & 3 {
        // (x, z) -> (1 - z, x)
        b = [1.0 - b[5], b[1], b[0], 1.0 - b[2], b[4], b[3]];
    }
    b
}
fn flip_box(b: Box6) -> Box6 {
    [b[0], 1.0 - b[4], b[2], b[3], 1.0 - b[1], b[5]]
}
/// Boîtes d'une forme sculptée ; `fine` = false donne l'approximation de collision des pentes.
pub fn shape_boxes(s: State, out: &mut Vec<Box6>) {
    let (sh, r, f) = shape(s);
    let base: &[Box6] = match sh {
        1 => &[[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]],
        2 => &[[0.0, 0.0, 0.0, 1.0, 0.5, 1.0], [0.0, 0.5, 0.0, 1.0, 1.0, 0.5]],
        3 => &[
            [0.0, 0.0, 0.0, 1.0, 0.25, 1.0],
            [0.0, 0.25, 0.0, 1.0, 0.5, 0.75],
            [0.0, 0.5, 0.0, 1.0, 0.75, 0.5],
            [0.0, 0.75, 0.0, 1.0, 1.0, 0.25],
        ],
        4 => &[[0.25, 0.0, 0.25, 0.75, 1.0, 0.75]],
        5 => &[[0.0, 0.0, 0.0, 1.0, 1.0, 0.1875]],
        6 => &[[0.0, 0.0, 0.3125, 1.0, 0.375, 0.6875]],
        7 => &[[0.0, 0.0, 0.0, 1.0, 0.5, 0.5]],
        _ => &[[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]],
    };
    for b in base {
        let b = rot_box(*b, r);
        out.push(if f { flip_box(b) } else { b });
    }
}

/// Boîtes de sélection et de collision d'un état de bloc.
pub fn boxes(s: State, collision: bool, out: &mut Vec<Box6>) {
    out.clear();
    let d = def(s);
    let r = meta(s) >> 4 & 3;
    match d.kind {
        Kind::Air | Kind::Water => {}
        Kind::Cross | Kind::Crop => {
            if !collision {
                out.push([0.15, 0.0, 0.15, 0.85, 0.8, 0.85]);
            }
        }
        Kind::Mirror | Kind::Chime => if !collision { out.push([0.1, 0.1, 0.1, 0.9, 0.9, 0.9]); }
        Kind::Torch => {
            if !collision {
                out.push(match meta(s) & 7 {
                    0 => [0.4, 0.0, 0.4, 0.6, 0.65, 0.6],
                    m => rot_box([0.38, 0.2, 0.0, 0.62, 0.85, 0.35], m - 1),
                });
            }
        }
        Kind::Lamp => out.push(if meta(s) & 2 != 0 { [0.25, 0.35, 0.25, 0.75, 1.0, 0.75] } else { [0.25, 0.0, 0.25, 0.75, 0.65, 0.75] }),
        Kind::Ladder => out.push(rot_box([0.0, 0.0, 0.0, 1.0, 1.0, 0.12], r)),
        Kind::Door => out.push(door_box(s)),
        Kind::Bed => out.push([0.03, 0.0, 0.03, 0.97, 0.4, 0.97]),
        Kind::Chest => out.push([0.06, 0.0, 0.06, 0.94, 0.88, 0.94]),
        _ if d.sculpt => shape_boxes(s, out),
        _ => out.push([0.0, 0.0, 0.0, 1.0, 1.0, 1.0]),
    }
}
/// Porte : bits 0 = moitié haute, 1 = ouverte, 4-5 = orientation.
pub fn door_box(s: State) -> Box6 {
    let r = meta(s) >> 4 & 3;
    let open = meta(s) & 2 != 0;
    rot_box([0.0, 0.0, 0.0, 1.0, 1.0, 0.1875], if open { r + 1 } else { r })
}
/// Case baignée : l'eau, et ce qui y pousse.
pub fn wet(s: State) -> bool {
    matches!(id(s), EAU | ALGUE | CORAIL)
}
pub fn replaceable(s: State) -> bool {
    matches!(id(s), AIR | EAU | HERBES | FOUGERE | BUISSON_SEC | ALGUE | BRAISE | RAYON)
}
