//! The web app is embedded from `rs/web/dist`, built by `npm run build`
//! in `rs/web`. Without it the server still builds and serves a page that
//! says so.

use std::fs;
use std::path::Path;

fn main() {
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    if !dist.join("index.html").exists() {
        fs::create_dir_all(&dist).expect("can create web/dist");
        fs::write(
            dist.join("index.html"),
            "<!doctype html><meta charset=utf-8><title>pwd</title>\
             <p>The web app is not built. Run <code>npm install</code> and \
             <code>npm run build</code> in <code>rs/web</code>, then rebuild pwd.</p>",
        )
        .expect("can write the placeholder page");
    }
}
