//! The monorepo commands against the real compiler, on each system CI runs. Set `ISLET_REAL_PELAGO` to its path;
//! without it there is nothing to run against and the test does nothing.

use std::fs;
use std::path::Path;
use std::process::Command;

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

#[test]
fn a_workspace_checks_tests_builds_and_runs() {
    let Some(compiler) = std::env::var_os("ISLET_REAL_PELAGO") else {
        return;
    };
    let base = std::env::temp_dir().join(format!("islet-real-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    write(
        &base.join("ws/monorepo.yaml"),
        "format: 1\nworkspace:\n  members:\n    - libs/core\n    - apps/tool\n",
    );
    write(
        &base.join("ws/libs/core/islet.yaml"),
        "format: 1\npackage:\n  name: core\n  version: 0.1.0\n",
    );
    write(
        &base.join("ws/libs/core/core.pel"),
        "pub fn two() -> int {\n    return 2\n}\n",
    );
    write(
        &base.join("ws/apps/tool/islet.yaml"),
        "format: 1\npackage:\n  name: tool\n  version: 0.1.0\ndependencies:\n  core: 0.1.0\n",
    );
    write(
        &base.join("ws/apps/tool/main.pel"),
        "import core.core\n\nfn main() {\n    print(core.two())\n}\n",
    );
    write(
        &base.join("ws/apps/tool/tests/one.pel"),
        "fn main() {\n    assert(true)\n}\n",
    );
    let run = |program: &std::ffi::OsStr, args: &[&str]| {
        let out = Command::new(program)
            .args(args)
            .current_dir(base.join("ws"))
            .env("ISLET_STORE", base.join("store"))
            .env("PELAGO", &compiler)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
        assert!(out.status.success(), "{args:?}: {text}");
        text
    };
    let islet = |args: &[&str]| run(env!("CARGO_BIN_EXE_islet").as_ref(), args);
    islet(&["lock", "."]);
    islet(&["install", "."]);
    assert_eq!(islet(&["run", "check", "."]).matches("(cached)").count(), 2);
    assert!(islet(&["run", "check", ".", "--force"]).contains("check libs/core: ok (ran)"));
    assert!(islet(&["run", "test", "."]).contains("test apps/tool: ok (ran)"));
    assert!(islet(&["run", "build", "."]).contains("build apps/tool: ok (ran)"));
    assert!(islet(&["run", "build", "."]).contains("build apps/tool: ok (cached)"));
    let built = base
        .join("ws/.islet/out")
        .join(format!("apps-tool{}", std::env::consts::EXE_SUFFIX));
    assert_eq!(run(built.as_os_str(), &[]).trim(), "2");
    let git = |args: &[&str]| run("git".as_ref(), args);
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
        "commit",
        "-qm",
        "x",
    ]);
    write(
        &base.join("ws/libs/core/core.pel"),
        "pub fn two() -> int {\n    return 1 + 1\n}\n",
    );
    let affected = islet(&["affected", ".", "--base", "HEAD"]);
    assert!(affected.contains("test apps/tool"), "{affected}");
    assert!(!affected.contains("check apps/tool"), "{affected}");
    let _ = fs::remove_dir_all(&base);
}
