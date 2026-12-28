//! A small local web server for looking at the built site.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::{fs, io, process::Command, time::Duration};

/// Serves `root` to this machine only, and opens it in the browser.
pub fn serve(root: &Path) -> io::Result<()> {
    // Any free port will do if the usual one is taken.
    let listener = TcpListener::bind("127.0.0.1:3000").or_else(|_| TcpListener::bind("127.0.0.1:0"))?;
    let url = format!("http://{}", listener.local_addr()?);
    println!("The atlas is at {url}. Press Ctrl+C to stop.");
    open(&url);
    for stream in listener.incoming().flatten() {
        let root = root.to_path_buf();
        // A browser that hangs up early is no reason to stop.
        std::thread::spawn(move || answer(stream, &root));
    }
    Ok(())
}

fn open(url: &str) {
    let (program, args): (_, &[&str]) = match std::env::consts::OS {
        "macos" => ("open", &[]),
        "windows" => ("cmd", &["/C", "start"]),
        _ => ("xdg-open", &[]),
    };
    if Command::new(program).args(args).arg(url).spawn().is_err() {
        println!("Open that address in your browser.");
    }
}

fn answer(mut stream: TcpStream, root: &Path) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    let mut header = String::new();
    while reader.read_line(&mut header)? > 2 {
        header.clear();
    }

    let address = request.split_whitespace().nth(1).unwrap_or("/");
    let path = address.split(['?', '#']).next().unwrap_or("/");
    let found = file(root, path);
    if let Some(file) = &found
        && file.is_dir()
        && !path.ends_with('/')
    {
        // The links on a page only work from an address that ends in a slash.
        return write!(
            stream,
            "HTTP/1.1 301 Moved\r\nLocation: {path}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
    }
    let file = found.map(|f| if f.is_dir() { f.join("index.html") } else { f });
    let (status, kind, body) = match file.and_then(|f| Some((kind(&f), fs::read(f).ok()?))) {
        Some((kind, body)) => ("200 OK", kind, body),
        None => ("404 Not Found", "text/plain", b"There's no page here.".to_vec()),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(&body)
}

/// The file at an address, if the address stays inside the site.
fn file(root: &Path, address: &str) -> Option<PathBuf> {
    let relative = Path::new(address.trim_start_matches('/'));
    let inside = relative.components().all(|c| matches!(c, Component::Normal(_)));
    let path = root.join(relative);
    (inside && path.exists()).then_some(path)
}

fn kind(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css",
        Some("js") => "text/javascript",
        Some("wasm") => "application/wasm",
        Some("json") => "application/json",
        Some("jpg") => "image/jpeg",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_cannot_leave_the_site() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(file(root, "/").is_some());
        assert!(file(root, "/src/main.rs").is_some());
        assert!(file(root, "/../site/Cargo.toml").is_none());
        assert!(file(root, "//etc/passwd").is_none());
    }
}
