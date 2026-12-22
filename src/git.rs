//! Git sources: a dependency with `git: <address>` comes from that repository's tag `v<version>` (or
//! `<version>`), not from an index. The files are kept below the store; the tree hash in `islet.lock` is what
//! makes a tag that was moved fail loudly. Islet runs the system's `git`.

use crate::manifest::Version;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The transports `git` may use. This keeps out the ones that run a command named in the address.
const PROTOCOLS: &str = "https:ssh:git:file";

fn git(dir: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new("git")
        // The files must be the committed bytes, whatever this machine's configuration says.
        .args(["-c", "core.autocrlf=false", "-c", "core.eol=lf"])
        .args(args)
        .current_dir(dir)
        .env("GIT_ALLOW_PROTOCOL", PROTOCOLS)
        // Inherited from a git hook, these would point git at another repository.
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// The folder holding the files of `url` at `version`, fetching them the first time.
pub fn fetch(store_root: &Path, url: &str, version: &Version) -> Result<PathBuf, String> {
    let io = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let name = crate::blake3::to_hex(&crate::blake3::hash(url.as_bytes()));
    let dest = store_root.join("git").join(name).join(version.to_string());
    if dest.is_dir() {
        return Ok(dest);
    }
    let stage = store_root
        .join("tmp")
        .join(format!("git.{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).map_err(|e| io(&stage, e))?;
    git(&stage, &["init", "--quiet"])?;
    let tags = [
        format!("refs/tags/v{version}"),
        format!("refs/tags/{version}"),
    ];
    let mut why = String::new();
    let found = tags.iter().any(|tag| {
        git(
            &stage,
            &["fetch", "--quiet", "--depth", "1", "--", url, tag],
        )
        .map_err(|e| why = e)
        .is_ok()
    });
    if !found {
        let _ = fs::remove_dir_all(&stage);
        return Err(format!(
            "{url}: cannot fetch the tag v{version} or {version}: {why}"
        ));
    }
    git(&stage, &["checkout", "--quiet", "FETCH_HEAD"])?;
    let meta = stage.join(".git");
    remove_writable(&meta).map_err(|e| io(&meta, e))?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
    }
    match fs::rename(&stage, &dest) {
        Ok(()) => Ok(dest),
        Err(_) if dest.is_dir() => {
            let _ = fs::remove_dir_all(&stage);
            Ok(dest)
        }
        Err(e) => Err(io(&dest, e)),
    }
}

/// Git marks its object files read-only, which Windows will not delete.
fn remove_writable(dir: &Path) -> std::io::Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            remove_writable(&e.path())?;
        } else {
            let mut p = e.metadata()?.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            p.set_readonly(false);
            fs::set_permissions(e.path(), p)?;
            fs::remove_file(e.path())?;
        }
    }
    fs::remove_dir(dir)
}
