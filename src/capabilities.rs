//! What a package can reach: `pelago capabilities <dir>` reads its source, and the manifest adds its C inputs.
//! It is always computed from the files here, never taken from what a publisher says.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use crate::{manifest, update};

/// Each capability with where it was first seen.
pub type Found = BTreeMap<String, String>;

/// Those that mean the package can do anything.
const ANYTHING: [&str; 3] = ["unsafe", "c", "syscall"];

pub fn of(dir: &Path) -> Result<Found, String> {
    let out = Command::new(update::pelago())
        .arg("capabilities")
        .arg(dir)
        .output()
        .map_err(|e| format!("cannot run pelago (set PELAGO to its path): {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "`pelago capabilities {}` failed (it needs a pelago that has the command): {}",
            dir.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    // `name<TAB>file:line<TAB>what`
    let mut found = Found::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let mut parts = line.split('\t');
        let (Some(name), Some(at), Some(what)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("`pelago capabilities` printed `{line}`"));
        };
        found.insert(name.to_string(), format!("{at} uses {what}"));
    }
    let file = dir.join("islet.yaml");
    if let Ok(src) = std::fs::read_to_string(&file) {
        let m = manifest::parse_manifest(&file.display().to_string(), &src)
            .map_err(|d| d.to_string())?;
        if !m.c_sources.is_empty() || !m.c_system.is_empty() {
            found
                .entry("c".to_string())
                .or_insert_with(|| "islet.yaml lists C inputs".to_string());
        }
    }
    Ok(found)
}

/// `net, files   can do anything (c)`, or `nothing`.
pub fn line(found: &Found) -> String {
    if found.is_empty() {
        return "nothing".to_string();
    }
    let names: Vec<&str> = found.keys().map(String::as_str).collect();
    let anything: Vec<&str> = ANYTHING
        .into_iter()
        .filter(|n| found.contains_key(*n))
        .collect();
    let mut out = names.join(", ");
    if !anything.is_empty() {
        out.push_str(&format!("   can do anything ({})", anything.join(", ")));
    }
    out
}

/// What `new` reaches and `old` did not, one line each.
pub fn added(old: &Found, new: &Found) -> Vec<String> {
    new.iter()
        .filter(|(n, _)| !old.contains_key(*n))
        .map(|(n, at)| format!("new capability: {n}    ({at})"))
        .collect()
}
