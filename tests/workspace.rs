//! `islet run` and `islet affected`, through the command. A small program built here stands in for the compiler.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn command(base: &Path, program: &str, args: &[&str], env: &[(&str, &str)]) -> (bool, String) {
    let out = Command::new(program)
        .args(args)
        .env("ISLET_STORE", base.join("store"))
        .env(
            "PELAGO",
            base.join(format!("pelago{}", std::env::consts::EXE_SUFFIX)),
        )
        .envs(env.iter().copied())
        .current_dir(base)
        .output()
        .unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.success(), String::from_utf8_lossy(&text).into())
}

fn islet(base: &Path, args: &[&str]) -> (bool, String) {
    command(base, env!("CARGO_BIN_EXE_islet"), args, &[])
}

const STAND_IN: &str = r#"
use std::path::Path;
fn broken(dir: &Path) -> bool {
    std::fs::read_dir(dir).unwrap().flatten().any(|e| {
        let p = e.path();
        if p.is_dir() {
            broken(&p)
        } else {
            std::fs::read_to_string(p).unwrap_or_default().contains("broken")
        }
    })
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args[0].as_str() {
        "--version" => println!("v1"),
        "api" => print!("{}", std::fs::read_to_string(Path::new(&args[1]).join("api.pel")).unwrap()),
        _ => {
            let mut failed = false;
            for m in &args[1..] {
                let bad = broken(Path::new(m));
                failed |= bad;
                println!("checked {m}: {}", if bad { "failed" } else { "ok" });
            }
            std::process::exit(failed as i32);
        }
    }
}
"#;

/// `apps/tool` uses `libs/core`. The stand-in's interface of a member is its `api.pel`, and checking a member
/// that holds the word `broken` fails.
fn workspace(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("islet-ws-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    write(&base.join("pelago.rs"), STAND_IN);
    let built = Command::new("rustc")
        .arg("-o")
        .arg(base.join(format!("pelago{}", std::env::consts::EXE_SUFFIX)))
        .arg(base.join("pelago.rs"))
        .status()
        .unwrap();
    assert!(built.success());
    write(
        &base.join("ws/monorepo.yaml"),
        "format: 1\nworkspace:\n  members:\n    - libs/core\n    - apps/tool\ncache:\n  remote: file://../shared\n",
    );
    for (dir, name, deps) in [
        ("libs/core", "core", ""),
        ("apps/tool", "tool", "dependencies:\n  core: 0.1.0\n"),
    ] {
        write(
            &base.join("ws").join(dir).join("islet.yaml"),
            &format!("format: 1\npackage:\n  name: {name}\n  version: 0.1.0\n{deps}"),
        );
        write(&base.join("ws").join(dir).join("api.pel"), "one\n");
        write(&base.join("ws").join(dir).join("body.pel"), "one\n");
    }
    let (ok, out) = islet(&base, &["lock", "ws"]);
    assert!(ok, "{out}");
    base
}

#[test]
fn a_body_change_leaves_the_dependents_check_cached() {
    let base = workspace("run");
    let (ok, out) = islet(&base, &["run", "check", "ws"]);
    assert!(ok && out.matches("(ran)").count() == 2, "{out}");
    let (ok, out) = islet(&base, &["run", "check", "ws"]);
    assert!(ok && out.matches("(cached)").count() == 2, "{out}");
    write(&base.join("ws/libs/core/body.pel"), "two\n");
    let (_, out) = islet(&base, &["run", "check", "ws"]);
    assert!(out.contains("check libs/core: ok (ran)"), "{out}");
    assert!(out.contains("check apps/tool: ok (cached)"), "{out}");
    write(&base.join("ws/libs/core/api.pel"), "two\n");
    let (_, out) = islet(&base, &["run", "check", "ws"]);
    assert!(out.contains("check apps/tool: ok (ran)"), "{out}");
    // A failure is reported and not cached.
    write(&base.join("ws/apps/tool/body.pel"), "broken\n");
    for _ in 0..2 {
        let (ok, out) = islet(&base, &["run", "check", "ws"]);
        assert!(!ok && out.contains("check apps/tool: failed"), "{out}");
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_change_in_a_hidden_folder_runs_the_tasks_again_but_not_in_a_tool_folder() {
    let base = workspace("hidden");
    let data = base.join("ws/libs/core/.library/data.txt");
    write(&data, "one\n");
    let run = || islet(&base, &["run", "check", "ws"]).1;
    run();
    write(&data, "two\n");
    let out = run();
    assert!(out.contains("check libs/core: ok (ran)"), "{out}");
    // What an editor or a tool writes is not the member's source.
    write(&base.join("ws/libs/core/.vscode/settings.json"), "{}\n");
    let out = run();
    assert!(out.matches("(cached)").count() == 2, "{out}");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_shared_cache_is_believed_only_when_a_trusted_key_signed_it() {
    let base = workspace("shared");
    let (ok, out) = command(&base, env!("CARGO_BIN_EXE_islet"), &["key", "gen"], &[]);
    assert!(ok, "{out}");
    let at = out.find("key:").unwrap();
    let id = out[at..at + 68].to_string();
    let run = |env: &[(&str, &str)]| {
        command(
            &base,
            env!("CARGO_BIN_EXE_islet"),
            &["run", "check", "ws"],
            env,
        )
        .1
    };
    let out = run(&[("ISLET_CACHE_KEY", &id)]);
    assert!(out.matches("(ran)").count() == 2, "{out}");
    let forget = || fs::remove_dir_all(base.join("store/tasks")).unwrap();
    forget();
    let out = run(&[]);
    assert!(out.matches("(ran)").count() == 2, "{out}");
    forget();
    let out = run(&[("ISLET_CACHE_TRUST", &id)]);
    assert!(out.matches("(from the shared cache)").count() == 2, "{out}");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn affected_names_what_a_change_reaches() {
    let base = workspace("affected");
    let ws = base.join("ws");
    for args in [
        &["init", "-q"][..],
        &["add", "."],
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            "x",
        ],
    ] {
        let (ok, out) = command(&ws, "git", args, &[]);
        assert!(ok, "{out}");
    }
    let affected = || islet(&base, &["affected", "ws", "--base", "HEAD"]).1;
    assert_eq!(affected(), "");
    // A checkout with other line endings is no change.
    write(&ws.join("libs/core/api.pel"), "one\r\n");
    assert_eq!(affected(), "");
    write(&ws.join("libs/core/body.pel"), "two\n");
    assert_eq!(
        affected(),
        "check libs/core\ntest apps/tool\ntest libs/core\n"
    );
    write(&ws.join("libs/core/api.pel"), "two\n");
    assert!(affected().contains("check apps/tool\n"));
    let _ = fs::remove_dir_all(&base);
}
