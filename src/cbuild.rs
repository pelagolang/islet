//! Building the C files a package lists under `c.sources`.
//!
//! Each package that lists any becomes one shared library in `deps/lib`, named after the package (`json/v2` is
//! `json-v2`), so its code writes `@link("json-v2")` and the program is built with `--lib-path=deps/lib`.
//! Only the C compiler runs, with arguments `islet` chooses: a package cannot add flags or run a script.
//! The compiler is `CC`, or else `cc` (`gcc` on Windows).

use std::path::{Component, Path};
use std::process::Command;

use crate::manifest::parse_manifest;

/// The file the Pelago compiler looks for when source says `@link("<name>")`.
fn file_name(name: &str, os: &str) -> String {
    match os {
        "windows" => format!("{name}.dll"),
        "macos" => format!("lib{name}.dylib"),
        _ => format!("lib{name}.so"),
    }
}

fn inside(p: &str) -> bool {
    Path::new(p)
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

/// Build the library for the package in `dir`, into `out`. `false` if it lists no C sources.
pub fn build(dir: &Path, out: &Path, target: &str) -> Result<bool, String> {
    let file = dir.join("islet.yaml");
    let Ok(src) = std::fs::read_to_string(&file) else {
        return Ok(false);
    };
    let m = parse_manifest(&file.display().to_string(), &src).map_err(|d| d.to_string())?;
    if m.c_sources.is_empty() {
        return Ok(false);
    }
    let package = m.package.name.as_str();
    let name = package.replace('/', "-");
    if target != std::env::consts::OS {
        return Err(format!(
            "{package}: its C sources can only be built for this machine ({}), not for {target}",
            std::env::consts::OS
        ));
    }
    if let Some(bad) = m
        .c_sources
        .iter()
        .find(|s| !inside(s) || s.starts_with('-'))
    {
        return Err(format!(
            "{package}: `{bad}` is not a file inside the package"
        ));
    }
    if let Some(bad) = m.c_system.iter().find(|s| {
        !s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_+-.".contains(&b))
    }) {
        return Err(format!("{package}: `{bad}` is not a library name"));
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let out = std::fs::canonicalize(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let lib = file_name(&name, target);
    let windows = target == "windows";
    let cc = std::env::var("CC").unwrap_or_else(|_| if windows { "gcc" } else { "cc" }.to_string());
    let mut cmd = Command::new(&cc);
    cmd.current_dir(dir).arg("-O2");
    match target {
        "macos" => {
            cmd.arg("-dynamiclib")
                .arg(format!("-Wl,-install_name,@rpath/{lib}"));
        }
        "windows" => {
            cmd.arg("-shared");
        }
        _ => {
            cmd.args(["-shared", "-fPIC"]);
        }
    }
    // Windows paths from `canonicalize` start with `\\?\`, which C compilers do not take.
    let dest = out.join(&lib).display().to_string();
    cmd.arg("-o")
        .arg(dest.strip_prefix(r"\\?\").unwrap_or(&dest));
    cmd.args(&m.c_sources);
    cmd.args(m.c_system.iter().map(|l| format!("-l{l}")));
    let done = cmd.output().map_err(|e| {
        format!("{package}: cannot run the C compiler `{cc}` ({e}); install one or set CC")
    })?;
    if !done.status.success() {
        return Err(format!(
            "{package}: `{cc}` failed:\n{}",
            String::from_utf8_lossy(&done.stderr).trim_end()
        ));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(tag: &str, c: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("islet-cbuild-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("islet.yaml"),
            format!("format: 1\npackage:\n  name: twice\n  version: 0.1.0\n{c}"),
        )
        .unwrap();
        std::fs::write(d.join("t.c"), "int twice(int n) { return 2 * n; }\n").unwrap();
        d
    }

    #[test]
    fn a_package_without_c_sources_builds_nothing() {
        let d = package("none", "");
        assert_eq!(build(&d, &d.join("lib"), std::env::consts::OS), Ok(false));
        assert!(!d.join("lib").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_source_outside_the_package_is_refused() {
        let d = package("out", "c:\n  sources:\n    - ../t.c\n");
        let e = build(&d, &d.join("lib"), std::env::consts::OS).unwrap_err();
        assert!(e.contains("inside the package"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn c_sources_become_a_shared_library() {
        let d = package("so", "c:\n  sources:\n    - t.c\n");
        let os = std::env::consts::OS;
        assert_eq!(build(&d, &d.join("lib"), os), Ok(true));
        assert!(d.join("lib").join(file_name("twice", os)).is_file());
        let _ = std::fs::remove_dir_all(&d);
    }
}
