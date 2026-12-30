//! Loads the tinyasr models for a language.

use std::path::Path;
use tinyasr::Models;

/** Threads tinyasr may use. */
const THREADS: usize = 4;

/** @param dir model folder @param lang a language code @return the loaded models */
pub fn load(dir: &Path, lang: &str) -> Result<Models, String> {
    crate::models::install_builtin(dir)?;
    let p = crate::models::ready(dir, lang).ok_or("the model is not downloaded")?;
    let damaged = |e| {
        for f in [&p.asr, &p.vad, &p.para] {
            let _ = std::fs::remove_file(f);
        }
        format!("the model is damaged and was removed, download it again ({e})")
    };
    let mut models = Models::load_file(&p.asr, &p.vad).map_err(damaged)?;
    models.set_para_file(Some(p.para.as_path())).map_err(damaged)?;
    models.set_threads(THREADS);
    Ok(models)
}

#[cfg(test)]
mod tests {
    use crate::transcript::Transcript;

    /** Speaks a sentence with the system voice and recognizes it. Downloads the English model. */
    #[test]
    #[ignore]
    fn recognizes_speech_from_the_system_voice() {
        let dir = std::env::temp_dir().join("TinyDictate-e2e");
        std::fs::create_dir_all(&dir).unwrap();
        crate::models::download(&dir, "en", |_| {}).unwrap();
        let wav = dir.join("say.wav");
        let ok = std::process::Command::new("say")
            .args(["--file-format=WAVE", "--data-format=LEI16@16000", "-o"])
            .arg(&wav)
            .arg("The quick brown fox jumps over the lazy dog.")
            .status()
            .unwrap()
            .success();
        assert!(ok);
        let bytes = std::fs::read(&wav).unwrap();
        let data = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
        let pcm: Vec<f32> =
            bytes[data..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();

        let models = super::load(&dir, "en").unwrap();
        let mut session = tinyasr::Session::new(&models, "en", Default::default()).unwrap();
        let mut t = Transcript::default();
        for chunk in pcm.chunks(1600) {
            session.push(chunk).into_iter().for_each(|e| t.apply(e));
        }
        session.finish().into_iter().for_each(|e| t.apply(e));
        let text = t.text().to_lowercase();
        println!("recognized: {text}");
        assert!(text.contains("quick brown") && text.contains("lazy dog"), "{text}");
    }
}
