//! Provides the files of the embedding model when the `bundled-model` feature is on.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(embedding_model)");
    println!("cargo::rerun-if-changed=build.rs");
    #[cfg(feature = "bundled-model")]
    bundled_model::provide();
}

#[cfg(feature = "bundled-model")]
mod bundled_model {
    use std::fmt::Write;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::{env, fs};

    use sha2::{Digest, Sha256};

    /// Xenova/multilingual-e5-small at a fixed commit, so that every build bundles the same bytes.
    const BASE_URL: &str = "https://huggingface.co/Xenova/multilingual-e5-small/resolve/761b726dd34fb83930e26aab4e9ac3899aa1fa78";
    /// The gitignored folder a developer can put the files into, to build offline.
    const LOCAL_DIR: &str = "../../models/multilingual-e5-small";

    struct ModelFile {
        name: &'static str,
        remote_path: &'static str,
        sha256: &'static str,
    }

    const MODEL_FILES: [ModelFile; 2] = [
        ModelFile {
            name: "model.onnx",
            remote_path: "onnx/model_quantized.onnx",
            sha256: "f80102d3f2a1229f387d3c81909990d8945513e347b0eab049f7de3c6f98c193",
        },
        ModelFile {
            name: "tokenizer.json",
            remote_path: "tokenizer.json",
            sha256: "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39",
        },
    ];

    /// Sets the `embedding_model` cfg and the paths of the verified files. Does nothing on Intel
    /// Macs, for which `ort` offers no prebuilt ONNX Runtime.
    pub(super) fn provide() {
        let target = env::var("TARGET").expect("cargo sets TARGET");
        if target == "x86_64-apple-darwin" {
            println!("cargo::warning=no ONNX Runtime for {target}: building without embeddings");
            return;
        }
        for (file, variable) in MODEL_FILES
            .iter()
            .zip(["EMBEDDING_MODEL", "EMBEDDING_TOKENIZER"])
        {
            println!("cargo::rustc-env={variable}={}", locate(file).display());
        }
        println!("cargo::rustc-cfg=embedding_model");
        if target.ends_with("apple-darwin") {
            link_clang_runtime();
        }
    }

    /// ONNX Runtime calls `__isPlatformVersionAtLeast`. The Rust standard library has that function
    /// too, but link-time optimisation drops it, so release builds take it from clang's runtime.
    fn link_clang_runtime() {
        let output = Command::new("clang")
            .arg("--print-runtime-dir")
            .output()
            .expect("clang is installed with the Xcode command line tools");
        let directory = String::from_utf8(output.stdout).expect("the clang path is UTF-8");
        println!("cargo::rustc-link-search=native={}", directory.trim());
        println!("cargo::rustc-link-lib=static:-bundle=clang_rt.osx");
    }

    /// The path of the verified file: the local copy if there is one, else a download.
    fn locate(file: &ModelFile) -> PathBuf {
        let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
        let local = Path::new(&manifest_dir).join(LOCAL_DIR).join(file.name);
        if local.exists() {
            println!("cargo::rerun-if-changed={}", local.display());
            verify(
                file,
                &fs::read(&local).expect("the local model file is readable"),
            );
            return local;
        }
        let out_dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
        let downloaded = Path::new(&out_dir).join(file.name);
        let bytes = download(file);
        verify(file, &bytes);
        fs::write(&downloaded, bytes).expect("OUT_DIR is writable");
        downloaded
    }

    fn download(file: &ModelFile) -> Vec<u8> {
        let url = format!("{BASE_URL}/{}", file.remote_path);
        ureq::get(&url)
            .call()
            .and_then(|mut response| {
                response
                    .body_mut()
                    .with_config()
                    .limit(1 << 30)
                    .read_to_vec()
            })
            .unwrap_or_else(|error| panic!("cannot download {url}: {error}"))
    }

    fn verify(file: &ModelFile, bytes: &[u8]) {
        let mut digest = String::new();
        for byte in Sha256::digest(bytes) {
            write!(digest, "{byte:02x}").expect("a string accepts every write");
        }
        assert_eq!(digest, file.sha256, "{} is not the pinned file", file.name);
    }
}
