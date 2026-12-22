//! `islet update`: move requirements to newer releases of the same major, when the package's public interface
//! only grew. The interface comes from the compiler (`pelago api <dir>`), one declaration per line: a line that
//! is gone or different means code using the old release may not build with the new one.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

/// The compiler to run: `PELAGO` if set, otherwise `pelago` on `PATH`.
pub fn pelago() -> OsString {
    std::env::var_os("PELAGO").unwrap_or_else(|| "pelago".into())
}

fn api(dir: &Path) -> Result<BTreeSet<String>, String> {
    let out = Command::new(pelago())
        .arg("api")
        .arg(dir)
        .output()
        .map_err(|e| format!("cannot run pelago (set PELAGO to its path): {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "`pelago api {}` failed: {}",
            dir.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect())
}

pub struct Difference {
    /// Declarations of the old release that the new one does not have as written.
    pub gone: Vec<String>,
    pub added: usize,
}

pub fn compare(old: &Path, new: &Path) -> Result<Difference, String> {
    let (a, b) = (api(old)?, api(new)?);
    Ok(Difference {
        gone: a.difference(&b).cloned().collect(),
        added: b.difference(&a).count(),
    })
}
