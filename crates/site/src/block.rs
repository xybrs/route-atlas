//! Builds the block: the browser code, its fonts, and the files of every mountain.

use crate::{Result, survey, write};
use atlas::{Entry, Index, Mountain};
use flate2::{Compression, write::GzEncoder};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::Write,
    path::Path,
    process::Command,
};

/// What the browser fetches for a mountain, apart from the text.
const PICTURES: [&str; 4] = ["terrain.png", "terrain-far.png", "photo.jpg", "photo-far.jpg"];

/// The block, as the pages need to know it.
pub struct Built {
    pub mountains: Vec<Mountain>,
    pub index: Index,
    /// Changes with every change to the code.
    pub version: String,
}

pub fn build(out: &Path) -> Result<Built> {
    // The data first. A mistake in there shows up at once that way, and not after minutes of compiling.
    let folder = Path::new("mountains");
    let read = |id: String| Ok(survey::mountain(folder, &id)?.0);
    let mountains = survey::order(folder)?.into_iter().map(read).collect::<Result<Vec<Mountain>>>()?;
    let block = out.join("block");
    compile(&block)?;

    let mut entries = Vec::new();
    for mountain in &mountains {
        let id = mountain.id.clone();
        let to = block.join("mountains").join(&id);
        let text = serde_json::to_string(mountain)?;
        write(&to.join("routes.json"), &text)?;
        let (mut bytes, mut version) = (text.len(), DefaultHasher::new());
        text.hash(&mut version);
        for name in PICTURES.iter().chain(&["model.webp"]) {
            let contents = fs::read(folder.join(&id).join(name)).map_err(|e| format!("{id}/{name}: {e}"))?;
            contents.hash(&mut version);
            if PICTURES.contains(name) {
                bytes += contents.len();
            }
            fs::write(to.join(name), contents)?;
        }
        entries.push(Entry {
            id,
            name: mountain.name.clone(),
            height: mountain.height,
            bytes: bytes as u32,
            version: short(version),
        });
    }
    let index = Index { mountains: entries };
    write(&block.join("index.json"), &serde_json::to_string(&index)?)?;

    fs::create_dir_all(block.join("fonts"))?;
    for font in fs::read_dir("assets/fonts")? {
        let font = font?.path();
        match font.extension().and_then(|e| e.to_str()) {
            Some("woff2") => fs::copy(&font, block.join("fonts").join(font.file_name().ok_or("a name")?))?,
            Some("css") => fs::copy(&font, block.join("fonts.css"))?,
            _ => 0,
        };
    }

    let mut version = DefaultHasher::new();
    for name in ["block.js", "block.packed", "index.json", "fonts.css"] {
        fs::read(block.join(name))?.hash(&mut version);
    }
    let version = short(version);
    let script = include_str!("../../block/route-atlas.js").replace("VERSION", &version);
    write(&block.join("route-atlas.js"), &script)?;
    Ok(Built { mountains, index, version })
}

fn short(hash: DefaultHasher) -> String {
    format!("{:08x}", hash.finish() as u32)
}

/// Compiles the interface to WebAssembly.
fn compile(out: &Path) -> Result<()> {
    let built = Command::new(env!("CARGO"))
        .args(["build", "-p", "block", "--lib", "--profile", "wasm"])
        .args(["--target", "wasm32-unknown-unknown", "--target-dir", "target/browser"])
        .status()?;
    if !built.success() {
        return Err("the browser build failed".into());
    }
    wasm_bindgen_cli_support::Bindgen::new()
        .input_path("target/browser/wasm32-unknown-unknown/wasm/block.wasm")
        .web(true)?
        .typescript(false)
        .remove_name_section(true)
        .remove_producers_section(true)
        .generate(out)?;
    // Not every host compresses WebAssembly on the way out, so this does it once and for all. An optimizer like wasm-opt
    // would make the code smaller on disk, but larger in this form, which is the one that travels.
    let code = out.join("block_bg.wasm");
    let mut packed = GzEncoder::new(Vec::new(), Compression::best());
    packed.write_all(&fs::read(&code)?)?;
    fs::write(out.join("block.packed"), packed.finish()?)?;
    fs::remove_file(code)?;
    Ok(())
}
