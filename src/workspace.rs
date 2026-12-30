//! Monorepo tasks: `islet run` (check, test or build every member, skipping what is already known to pass) and
//! `islet affected` (which members a change reaches).
//!
//! Every member has two hashes. The source hash covers its files. The API hash covers only what other code can
//! see, as `pelago api` prints it. `check` is keyed by the member's own source and the API of the members it
//! uses, so changing a function body does not check the dependents again. `test` and `build` run the code, so
//! they are keyed by the source of everything the member uses. Both also cover the locked packages, the compiler
//! and the system. Only successes are kept.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::lock::{parse_lock, Lock, Source};
use crate::registry::{fetch_for, Fetch};
use crate::update::pelago;
use crate::{blake3, sign, store};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Task {
    Check,
    Test,
    Build,
}

impl Task {
    pub fn parse(s: &str) -> Option<Task> {
        match s {
            "check" => Some(Task::Check),
            "test" => Some(Task::Test),
            "build" => Some(Task::Build),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Task::Check => "check",
            Task::Test => "test",
            Task::Build => "build",
        }
    }
}

/// `canonicalize` without the `\\?\` prefix Windows gives it, which git and C compilers do not take.
fn absolute(path: &Path) -> Result<PathBuf, String> {
    let full = fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = full.to_string_lossy();
    Ok(match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => full,
    })
}

fn digest(parts: &[String]) -> String {
    blake3::to_hex(&blake3::hash(parts.join("\n").as_bytes()))
}

struct Workspace {
    root: PathBuf,
    lock: Lock,
    source: BTreeMap<String, String>,
    api: BTreeMap<String, String>,
}

/// Folders that version control, editors and Islet itself write into. Every other hidden folder counts: a
/// program may embed files from one.
const TOOL_FOLDERS: [&str; 8] = [
    ".git", ".hg", ".svn", ".jj", ".islet", ".idea", ".vscode", ".zed",
];

/// Every file of a member, except what is not its source: tool folders, installed packages, links, and the
/// folders of other members.
fn files(dir: &Path, others: &[PathBuf], out: &mut Vec<PathBuf>) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", dir.display());
    for e in fs::read_dir(dir).map_err(err)? {
        let e = e.map_err(err)?;
        let (path, kind) = (e.path(), e.file_type().map_err(err)?);
        let name = e.file_name().to_string_lossy().into_owned();
        if kind.is_dir() {
            let installed = name == "deps" && path.join("map.yaml").is_file();
            if !(TOOL_FOLDERS.contains(&name.as_str())
                || name == "node_modules"
                || installed
                || others.contains(&path))
            {
                files(&path, others, out)?;
            }
        } else if kind.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

impl Workspace {
    fn open(root: &Path) -> Result<Workspace, String> {
        let file = root.join("islet.lock");
        let shown = file.display().to_string();
        let src = fs::read_to_string(&file)
            .map_err(|e| format!("{shown}: {e}; run `islet lock {}` first", root.display()))?;
        let lock = parse_lock(&shown, &src).map_err(|d| d.to_string())?;
        Ok(Workspace {
            root: root.to_path_buf(),
            lock,
            source: BTreeMap::new(),
            api: BTreeMap::new(),
        })
    }

    fn members(&self) -> Vec<String> {
        self.lock.members.iter().map(|m| m.path.clone()).collect()
    }

    fn dir(&self, member: &str) -> PathBuf {
        if member == "." {
            self.root.clone()
        } else {
            self.root.join(member)
        }
    }

    fn source_hash(&mut self, member: &str) -> Result<String, String> {
        if let Some(h) = self.source.get(member) {
            return Ok(h.clone());
        }
        let dir = self.dir(member);
        let others: Vec<PathBuf> = self
            .members()
            .iter()
            .filter(|m| m.as_str() != member && *m != ".")
            .map(|m| self.root.join(m))
            .collect();
        let mut all = Vec::new();
        files(&dir, &others, &mut all)?;
        let mut lines = Vec::new();
        for f in all {
            let bytes = fs::read(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            let rel = f.strip_prefix(&dir).unwrap_or(&f);
            let rel: Vec<_> = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect();
            lines.push(format!(
                "{} {}",
                rel.join("/"),
                blake3::to_hex(&blake3::hash(&store::canonical_bytes(bytes)))
            ));
        }
        lines.sort();
        let h = digest(&lines);
        self.source.insert(member.to_string(), h.clone());
        Ok(h)
    }

    fn api_hash(&mut self, member: &str) -> Result<String, String> {
        if let Some(h) = self.api.get(member) {
            return Ok(h.clone());
        }
        let out = Command::new(pelago())
            .arg("api")
            .arg(self.dir(member))
            .output()
            .map_err(|e| format!("cannot run pelago (set PELAGO to its path): {e}"))?;
        // Code that does not parse has no interface to compare: fall back to all of it.
        let h = if out.status.success() {
            // Line endings differ between checkouts on Windows; the interface does not.
            digest(&[String::from_utf8_lossy(&store::canonical_bytes(out.stdout)).into_owned()])
        } else {
            self.source_hash(member)?
        };
        self.api.insert(member.to_string(), h.clone());
        Ok(h)
    }

    /// The members `member` uses, directly or not, and the locked packages it and they use.
    fn closure(&self, member: &str) -> (BTreeSet<String>, BTreeSet<String>) {
        let (mut members, mut packages) = (BTreeSet::new(), BTreeSet::new());
        let mut todo = vec![member.to_string()];
        let mut ids = Vec::new();
        while let Some(path) = todo.pop() {
            let Some(m) = self.lock.members.iter().find(|m| m.path == path) else {
                continue;
            };
            for d in &m.deps {
                match &d.source {
                    Source::Path(p) => {
                        if p != member && members.insert(p.clone()) {
                            todo.push(p.clone());
                        }
                    }
                    Source::Version {
                        version, package, ..
                    } => ids.push(format!("{}@{version}", package.as_ref().unwrap_or(&d.key))),
                }
            }
        }
        while let Some(id) = ids.pop() {
            let found = self
                .lock
                .packages
                .iter()
                .find(|p| format!("{}@{}", p.name, p.version) == id);
            if let Some(p) = found {
                if packages.insert(format!("{id} {}", p.hash)) {
                    ids.extend(p.dependencies.iter().cloned());
                }
            }
        }
        (members, packages)
    }

    fn key(&mut self, task: Task, member: &str, compiler: &str) -> Result<String, String> {
        let (members, packages) = self.closure(member);
        let mut parts = vec![
            "islet-task-v1".to_string(),
            task.name().to_string(),
            std::env::consts::OS.to_string(),
            std::env::consts::ARCH.to_string(),
            compiler.to_string(),
            member.to_string(),
            self.source_hash(member)?,
        ];
        if let Ok(shared) = fs::read(self.root.join("pelago.yaml")) {
            parts.push(blake3::to_hex(&blake3::hash(&store::canonical_bytes(
                shared,
            ))));
        }
        for m in members {
            let h = match task {
                Task::Check => self.api_hash(&m)?,
                Task::Test | Task::Build => self.source_hash(&m)?,
            };
            parts.push(format!("{m} {h}"));
        }
        parts.extend(packages);
        Ok(digest(&parts))
    }

    /// Whether a task means anything for a member.
    fn applies(&self, task: Task, member: &str) -> bool {
        let dir = self.dir(member);
        match task {
            Task::Check => true,
            Task::Test => dir.join("tests").is_dir(),
            Task::Build => fs::read_dir(&dir).is_ok_and(|d| {
                d.flatten().any(|e| {
                    e.path().extension().is_some_and(|x| x == "pel")
                        && fs::read_to_string(e.path()).is_ok_and(|s| {
                            s.lines()
                                .any(|l| l.starts_with("fn main(") || l.starts_with("pub fn main("))
                        })
                })
            }),
        }
    }
}

fn compiler_version() -> Result<String, String> {
    let out = Command::new(pelago())
        .args(["--version", "--verbose"])
        .output()
        .map_err(|e| format!("cannot run pelago (set PELAGO to its path): {e}"))?;
    if !out.status.success() {
        return Err("`pelago --version` failed".to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

// ---- the cache ----------------------------------------------------------------------------------------------

/// A shared cache named by `cache.remote` in monorepo.yaml. An entry is used only if a key the user trusts
/// (`ISLET_CACHE_TRUST`, comma separated) signed it, and written only with `ISLET_CACHE_KEY` set, to a folder.
pub struct Remote {
    fetch: Box<dyn Fetch>,
    folder: Option<PathBuf>,
    trusted: Vec<String>,
    secret: Option<[u8; 32]>,
}

impl Remote {
    pub fn open(location: &str, secret: Option<[u8; 32]>) -> Result<Remote, String> {
        let place = location.strip_prefix("file://").unwrap_or(location);
        let web = place.starts_with("http://") || place.starts_with("https://");
        if !web && place.contains("://") {
            return Err(format!(
                "`{location}`: a shared cache is a file://, http:// or https:// address"
            ));
        }
        let mut trusted: Vec<String> = std::env::var("ISLET_CACHE_TRUST")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if let Some(s) = &secret {
            trusted.push(sign::key_id(&sign::public_of(s)));
        }
        Ok(Remote {
            fetch: fetch_for(place)?,
            folder: (!web).then(|| PathBuf::from(place)),
            trusted,
            secret,
        })
    }

    fn statement(key: &str, log: &[u8], artifact: Option<&[u8]>) -> String {
        format!(
            "islet-cache-v1\n{key}\n{}\n{}\n",
            blake3::to_hex(&blake3::hash(log)),
            artifact.map_or("none".to_string(), |a| blake3::to_hex(&blake3::hash(a)))
        )
    }

    fn get(&self, key: &str) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
        if self.trusted.is_empty() {
            return None;
        }
        let entry = String::from_utf8(self.fetch.get(&format!("{key}.entry")).ok()?).ok()?;
        let mut lines = entry.lines();
        let public: [u8; 32] = sign::unhex(lines.next()?)?.try_into().ok()?;
        let signature: [u8; 64] = sign::unhex(lines.next()?)?.try_into().ok()?;
        let has_artifact = lines.next()? == "artifact";
        if !self.trusted.contains(&sign::key_id(&public)) {
            return None;
        }
        let log = self.fetch.get(&format!("{key}.log")).ok()?;
        let artifact = if has_artifact {
            Some(self.fetch.get(&format!("{key}.bin")).ok()?)
        } else {
            None
        };
        let statement = Remote::statement(key, &log, artifact.as_deref());
        sign::verify_bytes(&public, statement.as_bytes(), &signature).then_some((log, artifact))
    }

    fn put(&self, key: &str, log: &[u8], artifact: Option<&[u8]>) -> Result<(), String> {
        let (Some(dir), Some(secret)) = (&self.folder, &self.secret) else {
            return Ok(());
        };
        let (public, signature) =
            sign::sign_bytes(secret, Remote::statement(key, log, artifact).as_bytes());
        let write = |name: String, bytes: &[u8]| {
            let path = dir.join(name);
            fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
        };
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        write(format!("{key}.log"), log)?;
        if let Some(a) = artifact {
            write(format!("{key}.bin"), a)?;
        }
        // Last, so a reader never finds an entry without its files.
        write(
            format!("{key}.entry"),
            format!(
                "{}\n{}\n{}\n",
                sign::hex(&public),
                sign::hex(&signature),
                if artifact.is_some() {
                    "artifact"
                } else {
                    "log"
                }
            )
            .as_bytes(),
        )
    }
}

/// The local cache, in the store: `tasks/<key>/log` and, for a build, `tasks/<key>/artifact`.
struct Local(PathBuf);

impl Local {
    fn get(&self, key: &str) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
        let dir = self.0.join(key);
        let log = fs::read(dir.join("log")).ok()?;
        Some((log, fs::read(dir.join("artifact")).ok()))
    }

    fn put(&self, key: &str, log: &[u8], artifact: Option<&[u8]>) -> Result<(), String> {
        let dir = self.0.join(key);
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let write = |name: &str, bytes: &[u8]| {
            fs::write(dir.join(name), bytes).map_err(|e| format!("{}: {e}", dir.display()))
        };
        if let Some(a) = artifact {
            write("artifact", a)?;
        }
        write("log", log)
    }
}

// ---- running ------------------------------------------------------------------------------------------------

/// Put a built program, and the C libraries it may load, under `.islet/out/`.
fn place(root: &Path, member: &str, program: &[u8]) -> Result<PathBuf, String> {
    let name = if member == "." {
        "root".to_string()
    } else {
        member.replace('/', "-")
    };
    let out = root.join(".islet").join("out");
    let err = |e: std::io::Error| format!("{}: {e}", out.display());
    fs::create_dir_all(&out).map_err(err)?;
    fs::write(root.join(".islet").join(".gitignore"), "*\n").map_err(err)?;
    let path = out.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    fs::write(&path, program).map_err(err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).map_err(err)?;
    }
    if let Ok(libs) = fs::read_dir(root.join("deps").join("lib")) {
        // A static library is already inside the program.
        for lib in libs.flatten() {
            if lib.path().extension().is_some_and(|e| e == "a") {
                continue;
            }
            fs::copy(lib.path(), out.join(lib.file_name())).map_err(err)?;
        }
    }
    Ok(path)
}

type Built = Result<(Vec<u8>, Option<Vec<u8>>), String>;

fn start(cmd: &mut Command) -> Result<std::process::Output, String> {
    cmd.output()
        .map_err(|e| format!("cannot run pelago (set PELAGO to its path): {e}"))
}

/// The files of the member and what it uses that the compiler does not read as code. A test may read them, so
/// a pass the compiler remembers is only good while they are the same.
fn data_salt(ws: &Workspace, member: &str) -> Result<String, String> {
    let (members, packages) = ws.closure(member);
    let mut parts: Vec<String> = packages.into_iter().collect();
    for m in members.iter().map(String::as_str).chain([member]) {
        let dir = ws.dir(m);
        let mut all = Vec::new();
        files(&dir, &[], &mut all)?;
        all.sort();
        for f in all
            .iter()
            .filter(|f| f.extension().is_none_or(|x| x != "pel"))
        {
            let bytes = fs::read(f).map_err(|e| format!("{}: {e}", f.display()))?;
            parts.push(format!(
                "{} {}",
                f.strip_prefix(&ws.root).unwrap_or(f).display(),
                blake3::to_hex(&blake3::hash(&bytes))
            ));
        }
    }
    Ok(digest(&parts))
}

/// `test` or `build` one member. `passes` is where the compiler remembers the tests that passed.
fn compile(
    ws: &Workspace,
    task: Task,
    member: &str,
    scratch: &Path,
    passes: Option<&Path>,
) -> Result<Built, String> {
    let mut cmd = Command::new(pelago());
    cmd.current_dir(&ws.root).arg(task.name());
    let program = scratch.join("program");
    if task == Task::Build {
        let libs = ws.root.join("deps").join("lib");
        if libs.is_dir() {
            cmd.arg(format!("--lib-path={}", absolute(&libs)?.display()));
        }
        cmd.arg("-o").arg(&program);
    } else if let Some(passes) = passes {
        cmd.arg("--cache").arg(passes);
        cmd.arg("--cache-salt").arg(data_salt(ws, member)?);
    }
    let done = start(cmd.arg(member))?;
    let log = [done.stdout, done.stderr].concat();
    if !done.status.success() {
        return Ok(Err(String::from_utf8_lossy(&log).trim_end().to_string()));
    }
    let artifact = if task == Task::Build {
        Some(fs::read(&program).map_err(|e| format!("{}: {e}", program.display()))?)
    } else {
        None
    };
    Ok(Ok((log, artifact)))
}

/// Check several members with one run of the compiler, which then reads what they share once. Its report ends
/// each member with `checked <path>: ok` or `failed` (a single member is told by the exit status alone).
fn check_together(ws: &Workspace, members: &[&str]) -> Result<Vec<Built>, String> {
    if members.is_empty() {
        return Ok(Vec::new());
    }
    let done = start(
        Command::new(pelago())
            .current_dir(&ws.root)
            .arg("check")
            .args(members),
    )?;
    let log = [done.stdout, done.stderr].concat();
    let text = String::from_utf8_lossy(&log).into_owned();
    let results: Vec<Built> = members
        .iter()
        .map(|m| {
            let ok = if members.len() == 1 {
                done.status.success()
            } else {
                text.lines().any(|l| l == format!("checked {m}: ok"))
            };
            if ok {
                Ok((format!("checked {m}: ok\n").into_bytes(), None))
            } else {
                Err(String::new())
            }
        })
        .collect();
    if results.iter().any(Result::is_err) {
        println!("{}", text.trim_end());
    }
    Ok(results)
}

/// Run `task` for every member it applies to (or those named). Returns the members that failed.
pub fn run(
    root: &Path,
    task: Task,
    only: &[&str],
    force: bool,
    store_root: &Path,
    remote: Option<&Remote>,
) -> Result<Vec<String>, String> {
    let root = absolute(root)?;
    let mut ws = Workspace::open(&root)?;
    let members = ws.members();
    if let Some(bad) = only.iter().find(|o| !members.iter().any(|m| m == *o)) {
        return Err(format!("`{bad}` is not a member in islet.lock"));
    }
    let compiler = compiler_version()?;
    let local = Local(store_root.join("tasks"));
    let scratch = store_root
        .join("tasks")
        .join(format!("tmp-{}", std::process::id()));
    fs::create_dir_all(&scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    let passes = absolute(&scratch)?.with_file_name("tests");
    let mut wanted = Vec::new();
    for member in members {
        if !(only.is_empty() || only.contains(&member.as_str())) || !ws.applies(task, &member) {
            continue;
        }
        let key = ws.key(task, &member, &compiler)?;
        let known = if force {
            None
        } else {
            local.get(&key).map(|e| (e, "cached")).or_else(|| {
                let e = remote?.get(&key)?;
                // A failure to keep a copy only costs another download.
                let _ = local.put(&key, &e.0, e.1.as_deref());
                Some((e, "from the shared cache"))
            })
        };
        wanted.push((member, key, known));
    }
    let unknown: Vec<&str> = wanted
        .iter()
        .filter(|w| w.2.is_none())
        .map(|w| w.0.as_str())
        .collect();
    let mut checked = match task {
        Task::Check => check_together(&ws, &unknown)?,
        _ => Vec::new(),
    }
    .into_iter();
    let mut failed = Vec::new();
    for (member, key, known) in wanted {
        let (artifact, how) = match known {
            Some(((_, artifact), how)) => (artifact, how),
            None => {
                let built = match task {
                    Task::Check => checked.next().ok_or("a member was not checked")?,
                    _ => compile(&ws, task, &member, &scratch, (!force).then_some(&passes))?,
                };
                match built {
                    Ok((log, artifact)) => {
                        local.put(&key, &log, artifact.as_deref())?;
                        if let Some(r) = remote {
                            r.put(&key, &log, artifact.as_deref())?;
                        }
                        (artifact, "ran")
                    }
                    Err(e) => {
                        println!("{} {member}: failed", task.name());
                        if !e.is_empty() {
                            println!("{e}");
                        }
                        failed.push(member);
                        continue;
                    }
                }
            }
        };
        match artifact {
            Some(a) => {
                let path = place(&root, &member, &a)?;
                println!("{} {member}: ok ({how}) -> {}", task.name(), path.display());
            }
            None => println!("{} {member}: ok ({how})", task.name()),
        }
    }
    let _ = fs::remove_dir_all(&scratch);
    Ok(failed)
}

// ---- what a change reaches ----------------------------------------------------------------------------------

fn git(dir: &Path, args: &[&str], env: Option<&Path>) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(dir).args(args);
    if let Some(index) = env {
        cmd.env("GIT_INDEX_FILE", index);
    }
    let out = cmd.output().map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Write the workspace folder as it was at `rev` into `to`, without touching the repository's own index.
fn checkout(root: &Path, rev: &str, to: &Path) -> Result<(), String> {
    if rev.starts_with('-') {
        return Err(format!("`{rev}` is not a git revision"));
    }
    let git_dir = git(root, &["rev-parse", "--absolute-git-dir"], None)?;
    let prefix = git(root, &["rev-parse", "--show-prefix"], None)?;
    let tree = match prefix.trim_end_matches('/') {
        "" => format!("{rev}^{{tree}}"),
        p => format!("{rev}:{p}"),
    };
    let files = to.join("files");
    fs::create_dir_all(&files).map_err(|e| format!("{}: {e}", files.display()))?;
    let index = to.join("index");
    let git_dir = format!("--git-dir={git_dir}");
    let work = format!("--work-tree={}", files.display());
    git(&files, &[&git_dir, &work, "read-tree", &tree], Some(&index))?;
    git(
        &files,
        &[&git_dir, &work, "checkout-index", "-a", "-f"],
        Some(&index),
    )?;
    Ok(())
}

/// The members whose `check` and whose `test`/`build` results a change since `rev` can alter.
pub fn affected(root: &Path, rev: &str) -> Result<(Vec<String>, Vec<String>), String> {
    let root = absolute(root)?;
    let scratch = std::env::temp_dir().join(format!("islet-affected-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    let result = (|| {
        checkout(&root, rev, &scratch)?;
        let compiler = compiler_version()?;
        let mut now = Workspace::open(&root)?;
        // Without a lock at `rev` there is nothing to compare with: everything is affected.
        let mut before = Workspace::open(&scratch.join("files")).ok();
        let (mut check, mut test) = (Vec::new(), Vec::new());
        for member in now.members() {
            let old = before.as_mut().filter(|b| b.members().contains(&member));
            let (was_check, was_test) = match old {
                Some(b) => (
                    Some(b.key(Task::Check, &member, &compiler)?),
                    Some(b.key(Task::Test, &member, &compiler)?),
                ),
                None => (None, None),
            };
            if was_check != Some(now.key(Task::Check, &member, &compiler)?) {
                check.push(member.clone());
            }
            if was_test != Some(now.key(Task::Test, &member, &compiler)?) {
                test.push(member);
            }
        }
        Ok((check, test))
    })();
    let _ = fs::remove_dir_all(&scratch);
    result
}
