//! `islet search`: the packages a folder index or a registry holds, by name.

use crate::manifest::{self, Version};
use std::collections::BTreeMap;
use std::path::Path;

/// The newest release of every key in a folder index: `<root>/<name>[/vN]/<version>/`.
pub fn folder(root: &Path) -> Result<BTreeMap<String, Version>, String> {
    let dirs = |p: &Path| -> Result<Vec<String>, String> {
        let rd = std::fs::read_dir(p).map_err(|e| format!("{}: {e}", p.display()))?;
        Ok(rd
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect())
    };
    let mut out = BTreeMap::new();
    for name in dirs(root)? {
        for entry in dirs(&root.join(&name))? {
            match Version::parse(&entry) {
                Some(v) => newest(&mut out, name.clone(), v),
                // A second major: `json/v2/2.0.1`.
                None if manifest::is_dep_key(&format!("{name}/{entry}")) => {
                    for v in dirs(&root.join(&name).join(&entry))? {
                        if let Some(v) = Version::parse(&v) {
                            newest(&mut out, format!("{name}/{entry}"), v);
                        }
                    }
                }
                None => {}
            }
        }
    }
    Ok(out)
}

pub fn newest(into: &mut BTreeMap<String, Version>, key: String, v: Version) {
    match into.get(&key) {
        Some(old) if *old >= v => {}
        _ => {
            into.insert(key, v);
        }
    }
}
