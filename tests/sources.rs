//! Renamed packages, git sources and per-target dependencies, through the `islet` command.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn package(dir: &Path, name: &str, version: &str, deps: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(
        dir.join("islet.yaml"),
        format!("format: 1\npackage:\n  name: {name}\n  version: {version}\n{deps}"),
    )
    .unwrap();
    fs::write(dir.join("a.pel"), "pub fn f() {}\n").unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

fn islet(base: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_islet"))
        .args(args)
        .env("ISLET_STORE", base.join("store"))
        .env("ISLET_INDEX", base.join("idx"))
        .current_dir(base)
        .output()
        .unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.success(), String::from_utf8_lossy(&text).into())
}

fn file_url(p: &Path) -> String {
    let p = p.display().to_string().replace('\\', "/");
    format!("file:///{}", p.trim_start_matches('/'))
}

fn scratch(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("islet-src-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    base
}

#[test]
fn renamed_git_and_target_dependencies_lock_and_install() {
    let base = scratch("all");
    package(&base.join("idx/json/1.0.0"), "json", "1.0.0", "");
    package(&base.join("idx/epoll/1.0.0"), "epoll", "1.0.0", "");
    let repo = base.join("repo");
    // The git package itself renames and limits a dependency.
    package(
        &repo,
        "tool",
        "0.3.0",
        "dependencies:\n  j:\n    package: json\n    version: 1.0.0\n",
    );
    git(&repo, &["init", "--quiet"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "--quiet", "-m", "one"]);
    git(&repo, &["tag", "v0.3.0"]);
    let url = file_url(&repo);
    package(
        &base.join("app"),
        "app",
        "0.1.0",
        &format!(
            "dependencies:\n  fast-json:\n    package: json\n    version: 1.0.0\n  tool:\n    version: 0.3.0\n    git: \"{url}\"\n  epoll:\n    version: 1.0.0\n    target: linux\n"
        ),
    );

    let (ok, out) = islet(&base, &["lock", "app"]);
    assert!(ok, "{out}");
    let lock = fs::read_to_string(base.join("app/islet.lock")).unwrap();
    assert!(lock.contains("      package: json\n"), "{lock}");
    assert!(lock.contains(&format!("    git: \"{url}\"\n")), "{lock}");
    assert!(lock.contains("      target: linux\n"), "{lock}");
    assert!(lock.contains("    as:\n      json@1.0.0: j\n"), "{lock}");
    let (ok, out) = islet(&base, &["check", "app/islet.lock"]);
    assert!(ok, "{out}");

    let (ok, out) = islet(&base, &["install", "app", "--target", "windows"]);
    assert!(ok, "{out}");
    let map = fs::read_to_string(base.join("app/deps/map.yaml")).unwrap();
    assert!(map.contains("      fast-json: json@1.0.0\n"), "{map}");
    assert!(map.contains("      j: json@1.0.0\n"), "{map}");
    assert!(!map.contains("epoll: epoll"), "{map}");
    assert!(base.join("app/deps/tool@0.3.0/a.pel").is_file());
    assert!(!base.join("app/deps/epoll@1.0.0").exists());

    // The store has the git package now, so the repository is no longer needed.
    fs::rename(&repo, base.join("gone")).unwrap();
    let (ok, out) = islet(&base, &["install", "app", "--target", "linux"]);
    assert!(ok, "{out}");
    let map = fs::read_to_string(base.join("app/deps/map.yaml")).unwrap();
    assert!(map.contains("      epoll: epoll@1.0.0\n"), "{map}");
    assert!(base.join("app/deps/epoll@1.0.0/a.pel").is_file());
}

#[test]
fn one_package_from_two_places_is_refused() {
    let base = scratch("two");
    package(&base.join("idx/json/1.0.0"), "json", "1.0.0", "");
    package(
        &base.join("app"),
        "app",
        "0.1.0",
        "dependencies:\n  json: 1.0.0\n  other:\n    package: json\n    version: 1.0.0\n    git: \"file:///nowhere\"\n",
    );
    let (ok, out) = islet(&base, &["lock", "app"]);
    assert!(!ok && out.contains("two places"), "{out}");
}
