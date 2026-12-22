//! `islet install`: make a project ready to build from its `islet.lock`.
//!
//! For each locked package it puts the package's tree into the store (checking it against the hash in the lock),
//! links it into `deps/` as `deps/<key>@<version>`, and writes `deps/map.yaml`, the file `pelago build` reads to
//! find source. `deps/` is a cache of the lock: it holds nothing that the lock and
//! the store cannot recreate, and it has its own `.gitignore`.

use crate::git;
use crate::lock::{Lock, Locked, Source};
use crate::resolve::DirIndex;
use crate::store::Store;
use crate::trust;
use crate::yaml;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Report {
    pub stored: usize,
    pub linked: usize,
}

fn pkg_id(p: &Locked) -> String {
    format!("{}@{}", p.name, p.version)
}

/// The packages a build for `target` reaches from the members, as `name@version`.
pub fn wanted(lock: &Lock, target: &str) -> BTreeSet<String> {
    let by_id: BTreeMap<String, &Locked> = lock.packages.iter().map(|p| (pkg_id(p), p)).collect();
    let fits = |t: &Option<&String>| t.is_none_or(|t| t == target);
    let mut todo: Vec<String> = Vec::new();
    for m in &lock.members {
        for d in &m.deps {
            if let Source::Version {
                version,
                package,
                target: t,
                ..
            } = &d.source
            {
                if fits(&t.as_ref()) {
                    todo.push(format!("{}@{version}", package.as_ref().unwrap_or(&d.key)));
                }
            }
        }
    }
    let mut out = BTreeSet::new();
    while let Some(id) = todo.pop() {
        if let Some(p) = by_id.get(&id) {
            if out.insert(id) {
                todo.extend(
                    p.dependencies
                        .iter()
                        .filter(|n| fits(&p.targets.get(*n)))
                        .cloned(),
                );
            }
        }
    }
    out
}

/// The text of `deps/map.yaml` for a build for `target`: one import scope per package and per member, sorted.
/// Every locked package is listed, so the compiler can tell the map matches the lock; an import meant for
/// another target is left out.
pub fn map_text(lock: &Lock, target: &str) -> String {
    let fits = |t: Option<&String>| t.is_none_or(|t| t == target);
    let mut out = String::from(
        "# deps/map.yaml: written by islet, read by pelago, do not edit.\nformat: 1\n",
    );
    if !lock.packages.is_empty() {
        out.push_str("\npackages:\n");
        let mut ps: Vec<&Locked> = lock.packages.iter().collect();
        ps.sort_by_key(|p| pkg_id(p));
        for p in ps {
            let id = pkg_id(p);
            out.push_str(&format!(
                "  {}:\n    dir: {}\n",
                yaml::string(&id),
                yaml::string(&id)
            ));
            let mut ns: Vec<(&str, &str)> = p
                .dependencies
                .iter()
                .filter(|n| fits(p.targets.get(*n)))
                .map(|n| {
                    let own = n.rsplit_once('@').map_or(n.as_str(), |x| x.0);
                    (p.aliases.get(n).map_or(own, String::as_str), n.as_str())
                })
                .collect();
            if !ns.is_empty() {
                out.push_str("    imports:\n");
                ns.sort();
                for (key, id) in ns {
                    out.push_str(&format!(
                        "      {}: {}\n",
                        yaml::string(key),
                        yaml::string(id)
                    ));
                }
            }
        }
    }
    if !lock.members.is_empty() {
        out.push_str("\nmembers:\n");
        let mut ms: Vec<_> = lock.members.iter().collect();
        ms.sort_by(|a, b| a.path.cmp(&b.path));
        for m in ms {
            let mut ds: Vec<_> = m
                .deps
                .iter()
                .filter(|d| match &d.source {
                    Source::Version { target: t, .. } => fits(t.as_ref()),
                    Source::Path(_) => true,
                })
                .collect();
            if ds.is_empty() {
                out.push_str(&format!("  {}: {{}}\n", yaml::string(&m.path)));
                continue;
            }
            out.push_str(&format!("  {}:\n    imports:\n", yaml::string(&m.path)));
            ds.sort_by(|a, b| a.key.cmp(&b.key));
            for d in ds {
                let target = match &d.source {
                    Source::Path(p) => format!("member:{p}"),
                    Source::Version {
                        version, package, ..
                    } => format!("{}@{version}", package.as_ref().unwrap_or(&d.key)),
                };
                out.push_str(&format!(
                    "      {}: {}\n",
                    yaml::string(&d.key),
                    yaml::string(&target)
                ));
            }
        }
    }
    out
}

/// Does `dest` lead to `target`? Compared after resolving, because a Windows junction reads back with a
/// different spelling (`\\?\` prefix) than the path it was made from.
fn is_link_to(dest: &Path, target: &Path) -> bool {
    fs::symlink_metadata(dest)
        .map(|m| m.file_type().is_symlink() || fs::read_link(dest).is_ok())
        .unwrap_or(false)
        && fs::canonicalize(dest).map(|d| d == target).unwrap_or(false)
}

/// A pinned package needs a valid signature by its signer: bring the index's signatures into the store, then
/// require one. After this the store alone proves it, so a later `install` works offline.
fn check_signer(p: &Locked, id: &str, idx: &DirIndex, store: &Store) -> Result<(), String> {
    let Some(signer) = &p.signer else {
        return Ok(());
    };
    let own = trust::store_sigs(store.root(), &p.hash);
    for s in trust::valid_sigs(
        &[idx.sigs_dir(&p.name, &p.version)],
        &p.name,
        &p.version,
        &p.hash,
    ) {
        let f = own.join(trust::sig_file_name(&s.signer()));
        if !f.exists() {
            fs::create_dir_all(&own).map_err(|e| format!("{}: {e}", own.display()))?;
            fs::write(&f, s.to_text()).map_err(|e| format!("{}: {e}", f.display()))?;
        }
    }
    if trust::valid_sigs(&[own], &p.name, &p.version, &p.hash)
        .iter()
        .any(|s| &s.signer() == signer)
    {
        Ok(())
    } else {
        Err(format!(
            "{id}: the lock pins {signer}, but no valid signature by it was found (in the store or in {})",
            idx.root.display()
        ))
    }
}

/// Remove a link. Only ever a link here, never a real folder with contents.
fn unlink(dest: &Path) -> Result<(), String> {
    fs::remove_file(dest)
        .or_else(|_| fs::remove_dir(dest))
        .map_err(|e| format!("{}: {e}", dest.display()))
}

/// Put every locked package in the store, link it under `deps/`, and write the map.
pub fn install(
    project: &Path,
    lock: &Lock,
    idx: &DirIndex,
    store: &Store,
    target: &str,
) -> Result<Report, String> {
    let deps = project.join("deps");
    let mut report = Report {
        stored: 0,
        linked: 0,
    };
    let want = wanted(lock, target);
    for p in &lock.packages {
        let id = pkg_id(p);
        let dest: PathBuf = deps.join(&id);
        if !want.contains(&id) {
            // Left by an install for another target.
            if fs::symlink_metadata(&dest).is_ok_and(|m| m.file_type().is_symlink())
                || fs::read_link(&dest).is_ok()
            {
                unlink(&dest)?;
            }
            continue;
        }
        // A tree already in the store needs nothing from where it came from.
        if !(p.git.is_some() && store.contains(&p.hash)) {
            let (src, from) = match &p.git {
                Some(url) => (git::fetch(store.root(), url, &p.version)?, url.clone()),
                None => (
                    idx.dir_of(&p.name, &p.version),
                    idx.root.display().to_string(),
                ),
            };
            if !src.is_dir() {
                return Err(format!("{id}: not found in {from}"));
            }
            let had = store.contains(&p.hash);
            let got = store.put(&src).map_err(|e| format!("{id}: {e}"))?;
            if got != p.hash {
                return Err(format!(
                    "{id}: the files from {from} hash to {got}, but islet.lock says {}",
                    p.hash
                ));
            }
            if !had {
                report.stored += 1;
            }
        }
        check_signer(p, &id, idx, store)?;
        let tree = fs::canonicalize(store.path_of(&p.hash).map_err(|e| e.to_string())?)
            .map_err(|e| format!("{id}: {e}"))?;
        if is_link_to(&dest, &tree) {
            continue;
        }
        if fs::symlink_metadata(&dest).is_ok() {
            unlink(&dest)?;
        }
        store
            .link(&p.hash, &dest)
            .map_err(|e| format!("{id}: {e}"))?;
        report.linked += 1;
    }
    fs::create_dir_all(&deps).map_err(|e| format!("{}: {e}", deps.display()))?;
    let ig = deps.join(".gitignore");
    fs::write(&ig, "*\n").map_err(|e| format!("{}: {e}", ig.display()))?;
    let map = deps.join("map.yaml");
    fs::write(&map, map_text(lock, target)).map_err(|e| format!("{}: {e}", map.display()))?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lock::parse_lock;

    #[test]
    fn the_map_for_the_example_lock_reads_back_and_matches_the_proposal() {
        let l = parse_lock("x", include_str!("../examples/islet.lock")).unwrap();
        let t = map_text(&l, "linux");
        assert!(yaml::parse(&t).is_ok(), "{t}");
        assert!(t.contains("  json/v2@2.0.1:\n    dir: json/v2@2.0.1\n    imports:\n      units: units@0.2.4\n"), "{t}");
        assert!(t.contains("      core: member:libs/core\n"), "{t}");
    }

    #[test]
    fn install_stores_links_and_writes_the_map_and_is_idempotent() {
        let base = std::env::temp_dir().join(format!("islet-install-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let put = |rel: &str, name: &str, ver: &str, deps: &str| {
            let d = base.join("idx").join(rel);
            fs::create_dir_all(&d).unwrap();
            fs::write(
                d.join("islet.yaml"),
                format!("format: 1\npackage:\n  name: {name}\n  version: {ver}\n{deps}"),
            )
            .unwrap();
            fs::write(d.join("a.pel"), "fn f() {\r\n}\r\n").unwrap();
        };
        put(
            "json/1.5.0",
            "json",
            "1.5.0",
            "dependencies:\n  units: 0.2.4\n",
        );
        put("units/0.2.4", "units", "0.2.4", "");
        let proj = base.join("proj");
        fs::create_dir_all(&proj).unwrap();
        fs::write(
            proj.join("islet.yaml"),
            "format: 1\npackage:\n  name: app\n  version: 0.1.0\ndependencies:\n  json: 1.5.0\n",
        )
        .unwrap();
        let idx = DirIndex {
            root: base.join("idx"),
        };
        let m = crate::manifest::parse_manifest(
            "t",
            &fs::read_to_string(proj.join("islet.yaml")).unwrap(),
        )
        .unwrap();
        let empty = crate::manifest::Monorepo {
            members: vec![],
            exclude: vec![],
            dependencies: vec![],
            exceptions: vec![],
            remote_cache: None,
        };
        let lock = crate::resolve::resolve_workspace(
            &[crate::resolve::MemberSrc {
                path: ".".into(),
                manifest: m,
            }],
            &empty,
            &idx,
        )
        .unwrap();
        let store = Store::at(base.join("store"));
        let r = install(&proj, &lock, &idx, &store, "linux").unwrap();
        assert_eq!((r.stored, r.linked), (2, 2));
        assert!(proj.join("deps/json@1.5.0/a.pel").is_file());
        assert_eq!(
            fs::read(proj.join("deps/json@1.5.0/a.pel")).unwrap(),
            b"fn f() {\n}\n"
        );
        assert!(fs::read_to_string(proj.join("deps/map.yaml"))
            .unwrap()
            .contains("units: units@0.2.4"));
        assert_eq!(
            fs::read_to_string(proj.join("deps/.gitignore")).unwrap(),
            "*\n"
        );
        let again = install(&proj, &lock, &idx, &store, "linux").unwrap();
        assert_eq!((again.stored, again.linked), (0, 0));
        // A package that changed since it was locked is refused.
        fs::write(base.join("idx/units/0.2.4/a.pel"), "changed").unwrap();
        let e = install(&proj, &lock, &idx, &store, "linux").unwrap_err();
        assert!(e.contains("islet.lock says"), "{e}");
    }

    /// A pinned package installs only when a valid signature by its signer can be found; the index's signature
    /// is copied into the store, so the next install needs nothing from the index.
    #[test]
    fn a_pinned_signer_must_have_signed() {
        use crate::sign;
        let base =
            std::env::temp_dir().join(format!("islet-install-signed-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let dir = base.join("idx/units/0.2.4");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("islet.yaml"),
            "format: 1\npackage:\n  name: units\n  version: 0.2.4\n",
        )
        .unwrap();
        let tree = crate::store::tree_hash(&dir).unwrap();
        let idx = DirIndex {
            root: base.join("idx"),
        };
        let secret = sign::generate().unwrap();
        let signer = sign::key_id(&sign::public_of(&secret));
        let lock = Lock {
            packages: vec![Locked {
                name: "units".into(),
                version: crate::manifest::Version::parse("0.2.4").unwrap(),
                hash: tree.clone(),
                signer: Some(signer.clone()),
                git: None,
                dependencies: vec![],
                aliases: Default::default(),
                targets: Default::default(),
            }],
            members: vec![crate::lock::Member {
                path: ".".into(),
                deps: vec![crate::lock::MemberDep {
                    key: "units".into(),
                    source: Source::Version {
                        version: crate::manifest::Version::parse("0.2.4").unwrap(),
                        package: None,
                        from_monorepo: false,
                        target: None,
                        exception: false,
                    },
                }],
            }],
            ..Lock::default()
        };
        let store = Store::at(base.join("store"));
        let proj = base.join("proj");
        fs::create_dir_all(&proj).unwrap();
        let e = install(&proj, &lock, &idx, &store, "linux").unwrap_err();
        assert!(e.contains("no valid signature"), "{e}");
        // A signature by some other key does not satisfy the pin.
        let other = sign::Sig::make(&sign::generate().unwrap(), "units", "0.2.4", &tree).unwrap();
        let sigs = idx.sigs_dir("units", &crate::manifest::Version::parse("0.2.4").unwrap());
        fs::create_dir_all(&sigs).unwrap();
        fs::write(
            sigs.join(trust::sig_file_name(&other.signer())),
            other.to_text(),
        )
        .unwrap();
        assert!(install(&proj, &lock, &idx, &store, "linux").is_err());
        // The pinned key's does.
        let good = sign::Sig::make(&secret, "units", "0.2.4", &tree).unwrap();
        fs::write(sigs.join(trust::sig_file_name(&signer)), good.to_text()).unwrap();
        install(&proj, &lock, &idx, &store, "linux").unwrap();
        // Now the store alone proves it: the index's signatures can go.
        fs::remove_dir_all(&sigs).unwrap();
        install(&proj, &lock, &idx, &store, "linux").unwrap();
    }
}
