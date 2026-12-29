//! `islet update` and `islet regen`, through the command. A shell script stands in for the compiler.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn script(p: &Path, body: &str) {
    write(p, &format!("#!/bin/sh\n{body}\n"));
    fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
}

fn scratch(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("islet-ur-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    base
}

fn islet(base: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_islet"))
        .args(args)
        .env("ISLET_STORE", base.join("store"))
        .env("ISLET_INDEX", base.join("idx"))
        .env("PELAGO", base.join("pelago"))
        .current_dir(base)
        .output()
        .unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.success(), String::from_utf8_lossy(&text).into())
}

#[test]
fn update_takes_a_grown_interface_and_holds_a_changed_one() {
    let base = scratch("update");
    // The stand-in prints the package's `api` or `capabilities` file.
    script(
        &base.join("pelago"),
        "if [ \"$2\" = --deprecated ]; then cat \"$3/deprecated\" 2>/dev/null; exit 0; fi; cat \"$2/$1\"",
    );
    for (name, version, api) in [
        ("grows", "1.0.0", "a\n"),
        ("grows", "1.1.0", "a\nb\n"),
        ("breaks", "1.0.0", "a\n"),
        ("breaks", "1.2.0", "z\n"),
    ] {
        let dir = base.join(format!("idx/{name}/{version}"));
        write(&dir.join("api"), api);
        let reach = if version == "1.1.0" {
            "files\tm.pel:3\tstd.fs\n"
        } else {
            ""
        };
        write(&dir.join("capabilities"), reach);
        if version == "1.1.0" {
            write(&dir.join("deprecated"), "m.old\t1.1.0\tuse `new`\n");
        }
    }
    let manifest = "format: 1\npackage:\n  name: app\n  version: 0.1.0\ndependencies:\n  breaks: 1.0.0\n  g:\n    package: grows\n    version: 1.0.0  # keep this comment\n";
    write(&base.join("app/islet.yaml"), manifest);
    let (ok, out) = islet(&base, &["update", "app", "--dry-run"]);
    assert!(ok && out.contains("held back"), "{out}");
    assert!(
        out.contains("now deprecated: m.old since 1.1.0: use `new`"),
        "{out}"
    );
    assert!(
        out.contains("new capability: files    (m.pel:3 uses std.fs)"),
        "{out}"
    );
    assert_eq!(
        fs::read_to_string(base.join("app/islet.yaml")).unwrap(),
        manifest
    );
    let (ok, out) = islet(&base, &["update", "app"]);
    assert!(ok, "{out}");
    let after = fs::read_to_string(base.join("app/islet.yaml")).unwrap();
    assert_eq!(
        after,
        manifest.replace("1.0.0  # keep", "1.1.0  # keep"),
        "{out}"
    );
    let (ok, out) = islet(&base, &["update", "app", "breaks", "--breaking"]);
    assert!(ok, "{out}");
    assert!(fs::read_to_string(base.join("app/islet.yaml"))
        .unwrap()
        .contains("breaks: 1.2.0"));
}

#[test]
fn regen_runs_once_pins_and_checks() {
    let base = scratch("regen");
    let app = base.join("app");
    write(
        &app.join("islet.yaml"),
        "format: 1\npackage:\n  name: app\n  version: 0.1.0\ngenerate:\n  table:\n    tool: tools/gen.sh\n    inputs:\n      - in.txt\n    outputs:\n      - src/out.pel\n",
    );
    script(
        &app.join("tools/gen.sh"),
        "mkdir -p src && cp in.txt src/out.pel && echo x >> runs",
    );
    write(&app.join("in.txt"), "one\n");
    let runs = || {
        fs::read_to_string(app.join("runs"))
            .unwrap()
            .lines()
            .count()
    };

    assert!(!islet(&base, &["regen", "app", "--check"]).0);
    let (ok, out) = islet(&base, &["regen", "app"]);
    assert!(ok && out.contains("table: generated"), "{out}");
    let (ok, out) = islet(&base, &["regen", "app"]);
    assert!(ok && out.contains("up to date"), "{out}");
    assert!(islet(&base, &["regen", "app", "--check"]).0);
    assert!(islet(&base, &["check", "app/islet.lock"]).0);
    // `lock` keeps what `regen` pinned.
    assert!(islet(&base, &["lock", "app"]).0);
    assert!(islet(&base, &["regen", "app", "--check"]).0);

    fs::remove_file(app.join("src/out.pel")).unwrap();
    let (ok, out) = islet(&base, &["regen", "app"]);
    assert!(ok && out.contains("restored"), "{out}");
    assert_eq!(runs(), 1);

    write(&app.join("in.txt"), "two\n");
    let (ok, out) = islet(&base, &["regen", "app", "--check"]);
    assert!(!ok && out.contains("changed"), "{out}");
    assert!(islet(&base, &["regen", "app"]).0);
    assert_eq!(runs(), 2);
}

#[test]
fn publish_search_and_audit_against_a_folder_registry() {
    let base = scratch("registry");
    let run = |args: &[&str]| {
        let (ok, out) = islet(&base, args);
        assert!(ok, "{args:?}: {out}");
        out
    };
    std::env::set_var("ISLET_KEY_BACKEND", "file");
    let key = || run(&["key", "gen"]).lines().next().unwrap().to_string();
    let (publisher, log) = (key(), key());
    write(
        &base.join("units/islet.yaml"),
        "format: 1\npackage:\n  name: units\n  version: 1.0.0\n",
    );
    write(
        &base.join("app/islet.yaml"),
        "format: 1\npackage:\n  name: app\n  version: 0.1.0\ndependencies:\n  units: 1.0.0\n",
    );
    run(&[
        "registry",
        "init",
        "reg",
        "--origin",
        "test",
        "--log-key",
        &log,
    ]);
    run(&[
        "publish",
        "units",
        "--registry",
        "reg",
        "--key",
        &publisher,
        "--log-key",
        &log,
    ]);
    run(&["registry", "add", "reg", "--log-key", &log]);
    assert_eq!(
        run(&["search", "uni", "--registry", "reg"]),
        "units 1.0.0\n"
    );
    run(&["lock", "app", "--registry", "reg"]);
    run(&["audit", "app", "--registry", "reg"]);
    run(&[
        "registry",
        "yank",
        "reg",
        "units@1.0.0",
        "--key",
        &publisher,
        "--log-key",
        &log,
    ]);
    let (ok, out) = islet(&base, &["audit", "app", "--registry", "reg"]);
    assert!(!ok && out.contains("yanked"), "{out}");
}

#[test]
fn capabilities_lists_each_installed_package_and_its_c_inputs() {
    let base = scratch("capabilities");
    script(
        &base.join("pelago"),
        "if [ \"$2\" = --deprecated ]; then cat \"$3/deprecated\" 2>/dev/null; exit 0; fi; cat \"$2/$1\"",
    );
    let dir = base.join("idx/web/1.0.0");
    write(
        &dir.join("islet.yaml"),
        "format: 1\npackage:\n  name: web\n  version: 1.0.0\nc:\n  system:\n    - m\n",
    );
    write(&dir.join("capabilities"), "net\tc.pel:1\tstd.net.tcp\n");
    write(
        &base.join("app/islet.yaml"),
        "format: 1\npackage:\n  name: app\n  version: 0.1.0\ndependencies:\n  web: 1.0.0\n",
    );
    let (ok, out) = islet(&base, &["lock", "app"]);
    assert!(ok, "{out}");
    let (ok, out) = islet(&base, &["capabilities", "app"]);
    assert!(!ok && out.contains("not installed"), "{out}");
    let (ok, out) = islet(&base, &["install", "app", "--no-check"]);
    assert!(ok, "{out}");
    let (ok, out) = islet(&base, &["capabilities", "app"]);
    assert!(
        ok && out.contains("web 1.0.0   c, net   can do anything (c)"),
        "{out}"
    );
}
