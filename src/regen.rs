//! `islet regen`: the only way a generator runs, and only for the project it is asked for. Nothing else, and no
//! dependency, ever runs one: a package ships what its generators wrote.
//!
//! A run is keyed by the tool, its arguments, the inputs and the output names. `islet.lock` pins the key and the
//! hash of every output, and the store keeps the outputs under the key, so the same inputs are not generated
//! twice. A tool that is not a file of the project is known by its name only: use `--force` after upgrading it.

use crate::blake3;
use crate::lock::Generated;
use crate::manifest::Generator;
use crate::store::{canonical_bytes, Store};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

fn io(p: &Path, e: std::io::Error) -> String {
    format!("{}: {e}", p.display())
}

/// `rel` below the project: relative, with no way out of it.
fn inside(project: &Path, rel: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel);
    let plain = p.components().all(|c| matches!(c, Component::Normal(_)));
    if !plain || rel.is_empty() {
        return Err(format!("`{rel}` must be a path inside the project"));
    }
    Ok(project.join(p))
}

fn file_hash(p: &Path) -> Result<String, String> {
    let bytes = fs::read(p).map_err(|e| io(p, e))?;
    Ok(blake3::to_hex(&blake3::hash(&canonical_bytes(bytes))))
}

fn key_of(project: &Path, g: &Generator) -> Result<String, String> {
    let mut text = format!("tool {:?}\nargs {:?}\n", g.tool, g.args);
    if let Ok(tool) = inside(project, &g.tool) {
        if tool.is_file() {
            text.push_str(&format!("tool-file {}\n", file_hash(&tool)?));
        }
    }
    for i in &g.inputs {
        text.push_str(&format!("in {i:?} {}\n", file_hash(&inside(project, i)?)?));
    }
    for o in &g.outputs {
        if o == "islet.yaml" || o == "islet.lock" {
            return Err(format!("`{o}` cannot be a generator's output"));
        }
        inside(project, o)?;
        text.push_str(&format!("out {o:?}\n"));
    }
    Ok(blake3::to_hex(&blake3::hash(text.as_bytes())))
}

fn hashes(project: &Path, g: &Generator) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for o in &g.outputs {
        out.push((o.clone(), file_hash(&inside(project, o)?)?));
    }
    out.sort();
    Ok(out)
}

/// A `.pel` tool runs with `pelago run`; a tool with a `/` is a program in the project; a bare name is found on
/// `PATH`.
fn run_tool(project: &Path, g: &Generator) -> Result<(), String> {
    let mut cmd = if g.tool.ends_with(".pel") {
        let mut c = Command::new(crate::update::pelago());
        c.arg("run").arg(inside(project, &g.tool)?);
        c
    } else if g.tool.contains('/') {
        let file = inside(project, &g.tool)?;
        Command::new(fs::canonicalize(&file).map_err(|e| io(&file, e))?)
    } else {
        Command::new(&g.tool)
    };
    let status = cmd
        .args(&g.args)
        .current_dir(project)
        .status()
        .map_err(|e| format!("cannot run `{}`: {e}", g.tool))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`{}` failed ({status})", g.tool))
    }
}

fn copy_outputs(from: &Path, project: &Path, g: &Generator) -> Result<(), String> {
    for o in &g.outputs {
        let src = from.join(o);
        let to = inside(project, o)?;
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
        }
        // Not `fs::copy`, which would carry over the store's read-only bit.
        let bytes = fs::read(&src).map_err(|e| io(&src, e))?;
        fs::write(&to, bytes).map_err(|e| io(&to, e))?;
    }
    Ok(())
}

/// Keep the outputs in the store and note which tree the key made.
fn remember(store: &Store, project: &Path, g: &Generator, key: &str) -> Result<(), String> {
    let stage = store
        .root()
        .join("tmp")
        .join(format!("gen.{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).map_err(|e| io(&stage, e))?;
    copy_outputs_between(project, &stage, g)?;
    let tree = store.put(&stage).map_err(|e| e.to_string())?;
    let _ = fs::remove_dir_all(&stage);
    let dir = store.root().join("gen");
    fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
    fs::write(dir.join(key), tree).map_err(|e| io(&dir, e))
}

fn copy_outputs_between(project: &Path, to: &Path, g: &Generator) -> Result<(), String> {
    for o in &g.outputs {
        let src = inside(project, o)?;
        let dest = to.join(o);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
        }
        let bytes = fs::read(&src).map_err(|e| io(&src, e))?;
        fs::write(&dest, bytes).map_err(|e| io(&dest, e))?;
    }
    Ok(())
}

/// Bring every output up to date. Returns what to pin in the lock, and a line about each generator.
pub fn regen(
    project: &Path,
    generators: &[Generator],
    pinned: &[Generated],
    store: &Store,
    force: bool,
) -> Result<(Vec<Generated>, Vec<String>), String> {
    let mut pins = Vec::new();
    let mut notes = Vec::new();
    for g in generators {
        let named = |e: String| format!("generate.{}: {e}", g.name);
        let key = key_of(project, g).map_err(named)?;
        let old = pinned.iter().find(|p| p.name == g.name);
        let current =
            old.is_some_and(|p| p.key == key && hashes(project, g).is_ok_and(|h| h == p.outputs));
        let cached = fs::read_to_string(store.root().join("gen").join(&key))
            .ok()
            .and_then(|tree| store.path_of(&tree).ok())
            .filter(|p| p.is_dir());
        let what = if current && !force {
            "up to date"
        } else if let (Some(from), false) = (&cached, force) {
            copy_outputs(from, project, g).map_err(named)?;
            "restored from the store"
        } else {
            run_tool(project, g).map_err(named)?;
            remember(store, project, g, &key).map_err(named)?;
            "generated"
        };
        notes.push(format!("{}: {what}", g.name));
        pins.push(Generated {
            name: g.name.clone(),
            key,
            outputs: hashes(project, g).map_err(named)?,
        });
    }
    Ok((pins, notes))
}

/// Without running anything: is every output what the lock pins, made from the inputs as they are now?
pub fn check(project: &Path, generators: &[Generator], pinned: &[Generated]) -> Result<(), String> {
    for g in generators {
        let named = |e: String| format!("generate.{}: {e}", g.name);
        let p = pinned
            .iter()
            .find(|p| p.name == g.name)
            .ok_or_else(|| named("not in islet.lock; run `islet regen`".into()))?;
        if p.key != key_of(project, g).map_err(named)? {
            return Err(named(
                "its inputs or settings changed; run `islet regen`".into(),
            ));
        }
        if p.outputs != hashes(project, g).map_err(named)? {
            return Err(named(
                "an output is not what was generated; run `islet regen`".into(),
            ));
        }
    }
    Ok(())
}
