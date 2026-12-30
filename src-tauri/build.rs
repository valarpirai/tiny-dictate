use std::path::Path;
use std::process::Command;

/** The pinned tinyasr commit, as in src/catalog.rs. */
const COMMIT: &str = "c2e03f26442ab2e4b9e14c3919a85eede2f86d84";

fn main() {
    // The models built into the binary are fetched once. Their checksums are checked when unpacked.
    std::fs::create_dir_all("models").expect("models folder");
    for file in ["en-es-it-pt.tzf.gz", "silero_vad.onnx.gz", "tinypar.tpar.gz"] {
        let dest = format!("models/{file}");
        println!("cargo:rerun-if-changed={dest}");
        if Path::new(&dest).is_file() {
            continue;
        }
        let url = format!("https://raw.githubusercontent.com/dkaraush/tinyasr/{COMMIT}/models/{file}");
        let part = format!("{dest}.part");
        let status = Command::new("curl").args(["-fsSL", "-o", &part, &url]).status().expect("run curl");
        assert!(status.success(), "could not download {url}");
        std::fs::rename(&part, &dest).expect("save model");
    }
    // Lets the bare binary carry the microphone usage text.
    let plist = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("Info.plist");
    println!("cargo:rerun-if-changed=Info.plist");
    println!("cargo:rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,{}", plist.display());
    tauri_build::build()
}
