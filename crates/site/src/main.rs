//! Builds the site into `dist/`: the block that other pages can hold, and pages of its own that hold it.
//!
//!     cargo site            everything, for hosting
//!     cargo site serve      the same, then opens it in your browser

#![recursion_limit = "512"]

mod block;
mod page;
mod serve;
mod survey;

use std::{error::Error, fs, path::Path, process::ExitCode};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    match build() {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn build() -> Result<()> {
    let local = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("serve") => true,
        Some(other) => return Err(format!("there's no task called {other}; try `serve`").into()),
    };
    let out = Path::new("dist");
    if out.exists() {
        fs::remove_dir_all(out)?;
    }
    fs::create_dir_all(out)?;
    let built = block::build(out)?;
    page::write_all(out, &built)?;
    fs::copy("assets/cover.jpg", out.join("cover.jpg"))?;
    println!("Built {} mountains into {}", built.mountains.len(), out.display());
    if local {
        serve::serve(out)?;
    }
    Ok(())
}

fn write(path: &Path, text: &str) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or("a path with a folder")?)?;
    Ok(fs::write(path, text)?)
}
