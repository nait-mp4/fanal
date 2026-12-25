//! Sauvegarde : un dossier par monde, colonnes modifiées compressées, état en JSON.
use crate::world::{Sec, Secs, NS, SEC};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Fichiers de région de 16x16 colonnes ; tout est gardé compressé en mémoire puis écrit d'un bloc.
type Region = HashMap<(i32, i32), Vec<u8>>;
pub struct Store {
    dir: Option<PathBuf>,
    regions: Mutex<HashMap<(i32, i32), (Region, bool)>>,
}
const MAGIC: &[u8; 8] = b"FANALRG1";

impl Store {
    pub fn new(dir: Option<PathBuf>) -> Store {
        if let Some(d) = &dir {
            let _ = std::fs::create_dir_all(d.join("regions"));
        }
        Store { dir, regions: Mutex::new(HashMap::new()) }
    }
    fn path(&self, r: (i32, i32)) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join("regions").join(format!("r.{}.{}.fnl", r.0, r.1)))
    }
    fn read(p: &Path) -> Option<Region> {
        let d = std::fs::read(p).ok()?;
        if d.get(..8)? != MAGIC {
            return None;
        }
        let i32_at = |o: usize| Some(i32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?));
        let mut m = Region::new();
        let mut o = 8;
        while o < d.len() {
            let (x, z, n) = (i32_at(o)?, i32_at(o + 4)?, i32_at(o + 8)? as usize);
            m.insert((x, z), d.get(o + 12..o + 12 + n)?.to_vec());
            o += 12 + n;
        }
        Some(m)
    }
    pub fn get(&self, x: i32, z: i32) -> Option<(Secs, Vec<[u8; 4]>)> {
        let r = (x >> 4, z >> 4);
        let data = {
            let mut g = self.regions.lock().unwrap();
            let e = g.entry(r).or_insert_with(|| (self.path(r).and_then(|p| Self::read(&p)).unwrap_or_default(), false));
            e.0.get(&(x, z))?.clone()
        };
        let mut raw = vec![];
        ZlibDecoder::new(&data[..]).read_to_end(&mut raw).ok()?;
        let mut o = 0;
        let mut u16s = |n: usize| -> Option<Vec<u16>> {
            let s = raw.get(o..o + n * 2)?;
            o += n * 2;
            Some(s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect())
        };
        let mut v = vec![];
        for _ in 0..NS {
            let k = u16s(2)?;
            v.push(if k[0] == 0 { Sec::Uni(k[1]) } else { Sec::Dense(Arc::new(u16s(SEC)?)) });
        }
        let t = u16s(128)?;
        let tint = t.chunks_exact(2).map(|c| { let (a, b) = (c[0].to_le_bytes(), c[1].to_le_bytes()); [a[0], a[1], b[0], b[1]] }).collect();
        Some((v.try_into().ok()?, tint))
    }
    pub fn put(&self, x: i32, z: i32, b: &Secs, tint: &[[u8; 4]]) {
        let mut e = ZlibEncoder::new(vec![], Compression::fast());
        for s in b {
            match s {
                Sec::Uni(v) => { let _ = e.write_all(&[0, 0, *v as u8, (*v >> 8) as u8]); }
                Sec::Dense(d) => {
                    let _ = e.write_all(&[1, 0, 0, 0]);
                    let _ = e.write_all(bytemuck::cast_slice(d));
                }
            }
        }
        let _ = e.write_all(bytemuck::cast_slice(tint));
        let data = e.finish().unwrap_or_default();
        let r = (x >> 4, z >> 4);
        let mut g = self.regions.lock().unwrap();
        let en = g.entry(r).or_insert_with(|| (self.path(r).and_then(|p| Self::read(&p)).unwrap_or_default(), false));
        en.0.insert((x, z), data);
        en.1 = true;
    }
    /// Écrit les régions modifiées, par fichier temporaire puis renommage.
    pub fn flush(&self) {
        let mut g = self.regions.lock().unwrap();
        for (r, (m, dirty)) in g.iter_mut() {
            if !*dirty {
                continue;
            }
            let Some(p) = self.path(*r) else { continue };
            let mut out = MAGIC.to_vec();
            for ((x, z), d) in m.iter() {
                out.extend_from_slice(&x.to_le_bytes());
                out.extend_from_slice(&z.to_le_bytes());
                out.extend_from_slice(&(d.len() as i32).to_le_bytes());
                out.extend_from_slice(d);
            }
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, &out).and_then(|_| std::fs::rename(&tmp, &p)).is_ok() {
                *dirty = false;
            }
        }
    }
}

/// Dossier des mondes : à côté de l'exécutable, pour que chaque version reste autonome.
/// Sous macOS, l'intérieur d'une application ne s'écrit pas : Application Support.
pub fn root() -> PathBuf {
    if let Ok(p) = std::env::var("FANAL_MONDES") {
        return p.into();
    }
    if cfg!(target_os = "macos") {
        if let Ok(h) = std::env::var("HOME") { return PathBuf::from(h).join("Library/Application Support/FANAL"); }
    }
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("mondes"))).unwrap_or_else(|| "mondes".into())
}
