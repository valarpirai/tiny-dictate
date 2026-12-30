//! Downloads, checks and unpacks model files.

use crate::catalog::{CHECKSUMS, COMMIT, LANGUAGES, SIZES_MB};
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

const VAD: &str = "silero_vad.onnx.gz";
const PARA: &str = "tinypar.tpar.gz";
/** Largest download accepted, in bytes. */
const MAX_BYTES: u64 = 100 << 20;

/** The English pack, shipped inside the binary. It also covers Spanish, Italian and Portuguese. */
const BUILTIN: &str = "en-es-it-pt.tzf.gz";
const EMBEDDED: [(&str, &[u8]); 3] = [
    (BUILTIN, include_bytes!("../models/en-es-it-pt.tzf.gz")),
    (VAD, include_bytes!("../models/silero_vad.onnx.gz")),
    (PARA, include_bytes!("../models/tinypar.tpar.gz")),
];

/** One downloadable model and the languages it serves. */
#[derive(serde::Serialize)]
pub struct Pack {
    pub file: &'static str,
    /** Language code and name. */
    pub languages: Vec<(&'static str, &'static str)>,
    pub size_mb: u64,
    pub installed: bool,
    pub built_in: bool,
}

/** @param dir model folder @return every pack, built in and installed ones first */
pub fn packs(dir: &Path) -> Vec<Pack> {
    let mut packs: Vec<Pack> = SIZES_MB
        .iter()
        .map(|&(file, size_mb)| Pack {
            file,
            languages: LANGUAGES.iter().filter(|l| l.2 == file).map(|l| (l.0, l.1)).collect(),
            size_mb,
            installed: unpacked(dir, file).is_file(),
            built_in: file == BUILTIN,
        })
        .filter(|p| !p.languages.is_empty())
        .collect();
    packs.sort_by_key(|p| (!p.built_in, !p.installed, p.languages[0].1));
    packs
}

/** @param dir model folder @param file a pack file name; the built in pack cannot be deleted */
pub fn delete(dir: &Path, file: &str) -> Result<(), String> {
    if file == BUILTIN {
        return Err("the English model is built in".into());
    }
    if !SIZES_MB.iter().any(|s| s.0 == file) {
        return Err("unknown model".into());
    }
    std::fs::remove_file(unpacked(dir, file)).map_err(|e| e.to_string())
}

/** Unpacks whatever built in files are missing. @param dir model folder */
pub fn install_builtin(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for (file, gz) in EMBEDDED {
        let dest = unpacked(dir, file);
        if !dest.is_file() {
            let sha = CHECKSUMS.iter().find(|c| c.0 == file).ok_or("unknown model file")?.1;
            unpack(gz, sha, &dest)?;
        }
    }
    Ok(())
}

pub struct ModelPaths {
    pub asr: PathBuf,
    pub vad: PathBuf,
    pub para: PathBuf,
}

/** @param lang a language code @return the files it needs, or None for an unknown language */
fn files(lang: &str) -> Option<[&'static str; 3]> {
    LANGUAGES.iter().find(|l| l.0 == lang).map(|l| [l.2, VAD, PARA])
}

/** @param dir model folder @param file a catalog file name @return where the unpacked file lives */
fn unpacked(dir: &Path, file: &str) -> PathBuf {
    dir.join(file.trim_end_matches(".gz"))
}

/** @param dir model folder @param lang a language code @return the model paths if all are present */
pub fn ready(dir: &Path, lang: &str) -> Option<ModelPaths> {
    let [asr, vad, para] = files(lang)?.map(|f| unpacked(dir, f));
    [&asr, &vad, &para].iter().all(|p| p.is_file()).then_some(ModelPaths { asr, vad, para })
}

/**
 * Checks a gzipped file against its checksum, then writes it unpacked. Nothing is left behind on failure.
 * @param gz the downloaded bytes @param sha expected SHA-256 in hex @param dest final path
 */
fn unpack(gz: &[u8], sha: &str, dest: &Path) -> Result<(), String> {
    let got: String = Sha256::digest(gz).iter().map(|b| format!("{b:02x}")).collect();
    if got != sha {
        return Err("the download is damaged (checksum mismatch)".into());
    }
    let part = dest.with_extension("part");
    let write = || -> std::io::Result<()> {
        std::io::copy(&mut GzDecoder::new(gz), &mut std::fs::File::create(&part)?)?;
        std::fs::rename(&part, dest)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&part);
        format!("could not save the model: {e}")
    })
}

/**
 * Fetches whatever the language still lacks.
 * @param dir model folder @param lang a language code @param progress called with percent done
 */
pub fn download(dir: &Path, lang: &str, mut progress: impl FnMut(u32)) -> Result<(), String> {
    let needed = files(lang).ok_or("unknown language")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for file in needed {
        let dest = unpacked(dir, file);
        if dest.is_file() {
            continue;
        }
        let sha = CHECKSUMS.iter().find(|c| c.0 == file).ok_or("unknown model file")?.1;
        let url = format!("https://raw.githubusercontent.com/dkaraush/tinyasr/{COMMIT}/models/{file}");
        let failed = |e: String| format!("download failed: {e}");
        let response = ureq::get(&url).call().map_err(|e| failed(e.to_string()))?;
        let total = response.body().content_length().unwrap_or(0);
        let mut body = response.into_body().into_reader().take(MAX_BYTES);
        let (mut gz, mut chunk, mut last) = (Vec::new(), [0u8; 1 << 16], u32::MAX);
        loop {
            let n = body.read(&mut chunk).map_err(|e| failed(e.to_string()))?;
            if n == 0 {
                break;
            }
            gz.extend_from_slice(&chunk[..n]);
            let percent = (gz.len() as u64 * 100).checked_div(total).unwrap_or(0) as u32;
            if percent != last {
                last = percent;
                progress(percent.min(100));
            }
        }
        unpack(&gz, sha, &dest)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn gz(data: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), Default::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    #[test]
    fn a_damaged_or_partial_download_is_rejected_and_leaves_nothing() {
        let dir = std::env::temp_dir().join(format!("TinyDictate-models-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let good = gz(b"model");
        let sha: String = Sha256::digest(&good).iter().map(|b| format!("{b:02x}")).collect();
        let dest = dir.join("m.tzf");
        assert!(unpack(&good[..good.len() - 4], &sha, &dest).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        unpack(&good, &sha, &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"model");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_language_has_checksums() {
        for (code, _, _) in LANGUAGES {
            for f in files(code).unwrap() {
                assert!(CHECKSUMS.iter().any(|c| c.0 == f), "{f}");
            }
        }
    }

    #[test]
    fn english_is_built_in_and_cannot_be_deleted() {
        let dir = std::env::temp_dir().join(format!("TinyDictate-builtin-{}", std::process::id()));
        install_builtin(&dir).unwrap();
        assert!(ready(&dir, "en").is_some());
        assert!(delete(&dir, BUILTIN).is_err());
        assert!(delete(&dir, "../x").is_err());
        let all = packs(&dir);
        assert!(all[0].built_in && all[0].installed);
        assert!(!all[1].installed);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /** Loads each language against the real model files. Set TINYASR_MODELS to a folder of the .gz files. */
    #[test]
    #[ignore]
    fn every_language_exists_in_its_model() {
        let src = PathBuf::from(std::env::var("TINYASR_MODELS").unwrap());
        let dir = std::env::temp_dir().join(format!("TinyDictate-catalog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut bad = Vec::new();
        for (code, name, _) in LANGUAGES {
            for f in files(code).unwrap() {
                let sha = CHECKSUMS.iter().find(|c| c.0 == f).unwrap().1;
                if !unpacked(&dir, f).is_file() {
                    unpack(&std::fs::read(src.join(f)).unwrap(), sha, &unpacked(&dir, f)).unwrap();
                }
            }
            let models = crate::recognizer::load(&dir, code).unwrap();
            if let Err(e) = tinyasr::Session::new(&models, code, Default::default()).map(drop) {
                bad.push(format!("{name}: {e}"));
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
