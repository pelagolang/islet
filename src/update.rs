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

/// What `new` marks `@deprecated` that `old` did not, as `name since version: message`. Both lists come from
/// `pelago api --deprecated <dir>`.
pub fn deprecated(old: &Path, new: &Path) -> Result<Vec<String>, String> {
    let list = |dir: &Path| -> Result<Vec<String>, String> {
        let out = Command::new(pelago())
            .args(["api", "--deprecated"])
            .arg(dir)
            .output()
            .map_err(|e| format!("cannot run pelago (set PELAGO to its path): {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect())
    };
    let name = |line: &str| line.split('\t').next().unwrap_or("").to_string();
    let before: BTreeSet<String> = list(old)?.iter().map(|l| name(l)).collect();
    Ok(list(new)?
        .iter()
        .filter(|l| !before.contains(&name(l)))
        .map(|l| {
            let mut parts = l.splitn(3, '\t');
            let mut shown = parts.next().unwrap_or("").to_string();
            if let Some(v) = parts.next().filter(|v| !v.is_empty()) {
                shown.push_str(&format!(" since {v}"));
            }
            if let Some(why) = parts.next().filter(|w| !w.is_empty()) {
                shown.push_str(&format!(": {why}"));
            }
            shown
        })
        .collect())
}
