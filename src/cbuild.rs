//! Building the C files a package lists under `c.sources`.
//!
//! Each package that lists any becomes one library in `deps/lib`, named after the package (`json/v2` is
//! `json-v2`), so its code writes `@link("json-v2")` and the program is built with `--lib-path=deps/lib`.
//! It is a static library, which the Pelago compiler links into the program, so the program ships as one file.
//! A package that names system libraries (`c.system`) needs the system's linker for them and becomes a shared
//! library instead, as does every package when `ISLET_C_SHARED` is set (for C that the Pelago compiler cannot
//! link yet: thread-local storage, constructors).
//! Only the C compiler and the archiver run, with arguments `islet` chooses: a package cannot add flags or run
//! a script. The compiler is `CC`, or else `cc` (`gcc` on Windows); the archiver is `AR`, or else `ar`.

use std::path::{Component, Path};
use std::process::Command;

use crate::manifest::parse_manifest;

/// The file the Pelago compiler looks for when source says `@link("<name>")`.
fn file_name(name: &str, os: &str, shared: bool) -> String {
    if !shared {
        return format!("lib{name}.a");
    }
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
    let shared = !m.c_system.is_empty() || std::env::var_os("ISLET_C_SHARED").is_some();
    // The compiler takes a shared library over a static one, so one left from an earlier build must go.
    let _ = std::fs::remove_file(out.join(file_name(&name, target, !shared)));
    let lib = file_name(&name, target, shared);
    let windows = target == "windows";
    let cc = std::env::var("CC").unwrap_or_else(|_| if windows { "gcc" } else { "cc" }.to_string());
    if !shared {
        return archive(package, dir, &out, &lib, &cc, &m.c_sources, windows).map(|()| true);
    }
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
    cmd.arg("-o").arg(plain(&out.join(&lib)));
    cmd.args(&m.c_sources);
    cmd.args(m.c_system.iter().map(|l| format!("-l{l}")));
    run(package, &cc, cmd)?;
    Ok(true)
}

/// Windows paths from `canonicalize` start with `\\?\`, which C compilers do not take.
fn plain(p: &Path) -> String {
    let s = p.display().to_string();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

fn run(package: &str, tool: &str, mut cmd: Command) -> Result<(), String> {
    let done = cmd.output().map_err(|e| {
        format!("{package}: cannot run `{tool}` ({e}); install it or set CC and AR")
    })?;
    if !done.status.success() {
        return Err(format!(
            "{package}: `{tool}` failed:\n{}",
            String::from_utf8_lossy(&done.stderr).trim_end()
        ));
    }
    Ok(())
}

/// Compiles each source to an object, one section per function so that the program takes only what it uses,
/// and archives them as `out/lib`.
fn archive(
    package: &str,
    dir: &Path,
    out: &Path,
    lib: &str,
    cc: &str,
    sources: &[String],
    windows: bool,
) -> Result<(), String> {
    let objects = out.join(format!(".{lib}.obj"));
    let _ = std::fs::remove_dir_all(&objects);
    std::fs::create_dir_all(&objects).map_err(|e| format!("{}: {e}", objects.display()))?;
    let done = (|| {
        let mut made = Vec::new();
        for (i, source) in sources.iter().enumerate() {
            let object = plain(&objects.join(format!("{i}.o")));
            let mut cmd = Command::new(cc);
            cmd.current_dir(dir)
                .args(["-O2", "-ffunction-sections", "-fdata-sections"]);
            if !windows {
                cmd.arg("-fPIC");
            }
            cmd.arg("-c").arg(source).arg("-o").arg(&object);
            run(package, cc, cmd)?;
            made.push(object);
        }
        let ar = std::env::var("AR").unwrap_or_else(|_| "ar".to_string());
        let dest = out.join(lib);
        // `ar` adds to an archive that is there.
        let _ = std::fs::remove_file(&dest);
        let mut cmd = Command::new(&ar);
        cmd.arg("rcs").arg(plain(&dest)).args(&made);
        run(package, &ar, cmd)
    })();
    let _ = std::fs::remove_dir_all(&objects);
    done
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
    fn c_sources_become_a_static_library() {
        let d = package("a", "c:\n  sources:\n    - t.c\n");
        let os = std::env::consts::OS;
        // Twice: the second build replaces the archive and does not add to it.
        for _ in 0..2 {
            assert_eq!(build(&d, &d.join("lib"), os), Ok(true));
        }
        let lib = d.join("lib").join("libtwice.a");
        assert!(std::fs::read(lib).unwrap().starts_with(b"!<arch>"));
        assert_eq!(std::fs::read_dir(d.join("lib")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_package_with_system_libraries_becomes_a_shared_library() {
        let d = package("so", "c:\n  sources:\n    - t.c\n  system:\n    - m\n");
        let os = std::env::consts::OS;
        assert_eq!(build(&d, &d.join("lib"), os), Ok(true));
        assert!(d.join("lib").join(file_name("twice", os, true)).is_file());
        let _ = std::fs::remove_dir_all(&d);
    }
}
