use std::path::{Component, Path, PathBuf};

use anyhow::{Result, anyhow, bail};
use tiny_http::{Header, Response, Server};

use crate::run::workspace_root;

pub fn mime_type(path: &Path) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("wasm") => "application/wasm",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("json") => "application/json",
        Some("css") => "text/css",
        _ => "application/octet-stream",
    }
}

pub fn resolve(root: &Path, url: &str) -> Option<PathBuf> {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_start_matches('/');
    if path.is_empty() {
        return Some(root.join("index.html"));
    }
    let relative = Path::new(path);
    if !relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return None;
    }
    Some(root.join(relative))
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("en-tête ASCII")
}

pub fn serve(port: u16) -> Result<()> {
    let root = workspace_root().join("target").join("web-dist");
    if !root.join("index.html").is_file() {
        bail!(
            "{} est vide : lancez d'abord cargo xtask web",
            root.display()
        );
    }
    let server = Server::http(("127.0.0.1", port))
        .map_err(|err| anyhow!("port {port} indisponible : {err}"))?;
    println!("Serveur : http://127.0.0.1:{port}/ (Ctrl+C pour arrêter)");
    for request in server.incoming_requests() {
        let found = resolve(&root, request.url())
            .filter(|path| path.is_file())
            .and_then(|path| std::fs::read(&path).ok().map(|bytes| (path, bytes)));
        let response = match found {
            Some((path, bytes)) => Response::from_data(bytes)
                .with_header(header("Content-Type", mime_type(&path)))
                .with_header(header("Cache-Control", "no-store")),
            None => Response::from_data(b"introuvable".to_vec()).with_status_code(404),
        };
        if let Err(err) = request.respond(response) {
            eprintln!("réponse interrompue : {err}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_types_match_web_files() {
        assert_eq!(
            mime_type(Path::new("index.html")),
            "text/html; charset=utf-8"
        );
        assert_eq!(mime_type(Path::new("sandfight.js")), "text/javascript");
        assert_eq!(mime_type(Path::new("sandfight.wasm")), "application/wasm");
        assert_eq!(mime_type(Path::new("favicon.ico")), "image/x-icon");
        assert_eq!(mime_type(Path::new("notes")), "application/octet-stream");
    }

    #[test]
    fn root_maps_to_index() {
        let root = Path::new("dist");
        assert_eq!(resolve(root, "/"), Some(root.join("index.html")));
        assert_eq!(resolve(root, "/?v=2"), Some(root.join("index.html")));
        assert_eq!(
            resolve(root, "/sandfight.wasm#x"),
            Some(root.join("sandfight.wasm"))
        );
    }

    #[test]
    fn parent_segments_are_rejected() {
        let root = Path::new("dist");
        assert_eq!(resolve(root, "/../Cargo.toml"), None);
        assert_eq!(resolve(root, "/a/../../b"), None);
        assert_eq!(resolve(root, "/./index.html"), None);
    }
}
