//! `islet self update`: find the newest release on a channel, check it, replace this binary.
//!
//! The steps: read the release list from GitHub (through the system `curl`, so Islet needs no
//! HTTP library), pick the newest build of this platform on the channel, download the archive and its
//! `SHA256SUMS`, check the hash and the Ed25519 signature of the sums, unpack, run the new binary once
//! to see it reports the version expected, and only then swap it in. Any failure leaves the old
//! binary in place.

pub mod json;
pub mod select;
pub mod sha2;

use crate::sign;
use select::{Candidate, Channel, Release, Version};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The public key release signatures are checked with: the one the install scripts carry (they hold it
/// as PEM; a test keeps the two the same). Pelago releases are signed with it too.
pub const RELEASE_KEYS: &[[u8; 32]] = &[[
    0x65, 0x09, 0x72, 0xe3, 0xf5, 0x40, 0xd7, 0x2a, 0xa1, 0x99, 0x20, 0x5a, 0x6b, 0x18, 0xc6, 0xea,
    0x2f, 0xed, 0xe3, 0xc7, 0x2b, 0x0b, 0x71, 0x1d, 0xf5, 0x07, 0xc5, 0x60, 0xf1, 0x5b, 0x5d, 0x01,
]];

/// The platform name used in archive names, for example `x86_64-linux`.
pub fn target() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Trust {
    Signed,
    Unsigned,
}

/// Checks the downloaded archive against `SHA256SUMS`, and the sums against their signature.
pub fn verify_download(
    archive_name: &str,
    archive: &[u8],
    sums: &str,
    sig: Option<&[u8]>,
    keys: &[[u8; 32]],
    allow_unsigned: bool,
) -> Result<Trust, String> {
    let expected = sums
        .lines()
        .filter_map(|l| l.split_once("  "))
        .find(|(_, name)| name.trim() == archive_name)
        .map(|(h, _)| h.trim().to_ascii_lowercase())
        .ok_or_else(|| format!("{archive_name} is not listed in the checksum file"))?;
    let actual = sha2::hex(&sha2::sha256(archive));
    if expected != actual {
        return Err(format!(
            "checksum mismatch for {archive_name}: expected {expected}, got {actual}"
        ));
    }
    match sig {
        Some(sig) => {
            let sig: [u8; 64] = sig
                .try_into()
                .map_err(|_| "the signature file is not 64 bytes".to_string())?;
            if keys
                .iter()
                .any(|k| sign::verify_bytes(k, sums.as_bytes(), &sig))
            {
                Ok(Trust::Signed)
            } else {
                Err("the signature on the checksum file is not valid for any release key".into())
            }
        }
        None if allow_unsigned => Ok(Trust::Unsigned),
        None => Err(
            "this release has no signature; pass --allow-unsigned to go on with the checksum only"
                .into(),
        ),
    }
}

fn api_base() -> String {
    std::env::var("ISLET_UPDATE_API")
        .unwrap_or_else(|_| "https://api.github.com/repos/pelagolang/islet".into())
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--retry", "2", "-A", "islet-self-update"])
        .args(args)
        .output()
        .map_err(|e| format!("cannot run curl ({e}); install curl to use self update"))?;
    if !out.status.success() {
        return Err(format!(
            "download failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out.stdout)
}

fn fetch_json(url: &str) -> Result<json::Json, String> {
    let body = curl(&["-H", "Accept: application/vnd.github+json", url])?;
    json::parse(&String::from_utf8_lossy(&body))
}

/// The release list, with the long asset list of the rolling nightly release read in full.
fn fetch_releases(nightly: bool) -> Result<Vec<Release>, String> {
    let list = fetch_json(&format!("{}/releases?per_page=100", api_base()))?;
    let mut releases = select::parse_releases(&list);
    if nightly {
        for r in releases.iter_mut().filter(|r| r.tag == "nightly") {
            let Some(url) = r.assets_url.clone() else {
                continue;
            };
            let mut all = Vec::new();
            for page in 1..=10 {
                let sep = if url.contains('?') { '&' } else { '?' };
                let chunk = fetch_json(&format!("{url}{sep}per_page=100&page={page}"))?;
                let n = chunk.arr().len();
                for a in chunk.arr() {
                    if let (Some(name), Some(u)) = (
                        a.get("name").and_then(json::Json::str),
                        a.get("browser_download_url").and_then(json::Json::str),
                    ) {
                        all.push(select::Asset {
                            name: name.to_string(),
                            url: u.to_string(),
                        });
                    }
                }
                if n < 100 {
                    break;
                }
            }
            if !all.is_empty() {
                r.assets = all;
            }
        }
    }
    Ok(releases)
}

fn download(url: &str, to: &Path) -> Result<(), String> {
    curl(&["-o", &to.to_string_lossy(), url]).map(|_| ())
}

fn channel_file(exe: &Path) -> PathBuf {
    exe.with_file_name("islet.channel")
}

fn saved_channel(exe: &Path) -> Option<Channel> {
    Channel::parse(std::fs::read_to_string(channel_file(exe)).ok()?.trim())
}

/// Swaps `new_bin` in for `exe`. On Unix a rename is atomic; on Windows the running file cannot be
/// replaced, so it is renamed aside (and removed on the next update).
fn install(new_bin: &Path, exe: &Path) -> Result<(), String> {
    let dir = exe.parent().ok_or("the binary has no folder")?;
    let name = exe
        .file_name()
        .ok_or("the binary has no name")?
        .to_string_lossy()
        .into_owned();
    let staged = dir.join(format!(".{name}.new"));
    std::fs::copy(new_bin, &staged)
        .map_err(|e| format!("cannot write next to {}: {e}", exe.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
        std::fs::rename(&staged, exe).map_err(|e| {
            let _ = std::fs::remove_file(&staged);
            format!("cannot replace {}: {e}", exe.display())
        })
    }
    #[cfg(not(unix))]
    {
        let old = old_path(exe);
        let _ = std::fs::remove_file(&old);
        std::fs::rename(exe, &old)
            .map_err(|e| format!("cannot move {} aside: {e}", exe.display()))?;
        std::fs::rename(&staged, exe).map_err(|e| {
            let _ = std::fs::rename(&old, exe);
            format!("cannot put the new binary in place: {e}")
        })
    }
}

#[cfg(not(unix))]
fn old_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".old");
    PathBuf::from(s)
}

struct Options {
    channel: Option<Channel>,
    check: bool,
    version: Option<String>,
    allow_unsigned: bool,
}

fn parse_options(args: &[&str]) -> Result<Options, String> {
    let mut o = Options {
        channel: None,
        check: false,
        version: None,
        allow_unsigned: false,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match *a {
            "--check" => o.check = true,
            "--allow-unsigned" => o.allow_unsigned = true,
            "--channel" => {
                let v = it
                    .next()
                    .ok_or("--channel needs stable, beta, rc or nightly")?;
                o.channel =
                    Some(Channel::parse(v).ok_or_else(|| {
                        format!("unknown channel `{v}` (stable, beta, rc, nightly)")
                    })?);
            }
            "--version" => {
                o.version = Some(it.next().ok_or("--version needs a version")?.to_string())
            }
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    Ok(o)
}

/// `islet self update <args>`, for the running build that reports `current_version`.
pub fn update(current_version: &str, args: &[&str]) -> Result<(), String> {
    let o = parse_options(args)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    #[cfg(not(unix))]
    let _ = std::fs::remove_file(old_path(&exe));
    let channel = o
        .channel
        .or_else(|| saved_channel(&exe))
        .or_else(|| Version::parse(current_version).map(|v| v.channel()))
        .unwrap_or(Channel::Stable);
    let target = target();
    println!(
        "islet {} on {target}, channel {}",
        current_version,
        channel.name()
    );
    let releases = fetch_releases(channel == Channel::Nightly || o.version.is_some())?;
    let cand: Candidate = select::pick(&releases, channel, &target, o.version.as_deref())
        .ok_or_else(|| match &o.version {
            Some(v) => format!("no release {v} for {target}"),
            None if channel == Channel::Nightly => format!("no nightly build for {target} yet"),
            None => format!(
                "no {} release for {target} yet (nightly builds: `islet self update --channel nightly`)",
                channel.name()
            ),
        })?;
    let current = Version::parse(current_version);
    let newer = match (&current, Version::parse(&cand.version)) {
        (Some(c), Some(n)) => n > *c,
        _ => cand.version != current_version,
    };
    if !newer && o.version.is_none() {
        println!("already up to date ({})", current_version);
        return Ok(());
    }
    if o.check {
        println!(
            "update available: {} (run `islet self update` to install it)",
            cand.version
        );
        return Ok(());
    }
    println!("installing {}", cand.version);
    let work = std::env::temp_dir().join(format!("islet-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result = (|| {
        let archive_path = work.join(&cand.archive.name);
        download(&cand.archive.url, &archive_path)?;
        let sums = String::from_utf8_lossy(&curl(&[&cand.sums.url])?).into_owned();
        let sig = match &cand.sig {
            Some(s) => Some(curl(&[&s.url])?),
            None => None,
        };
        let bytes = std::fs::read(&archive_path).map_err(|e| e.to_string())?;
        let trust = verify_download(
            &cand.archive.name,
            &bytes,
            &sums,
            sig.as_deref(),
            RELEASE_KEYS,
            o.allow_unsigned,
        )?;
        println!(
            "checksum ok{}",
            if trust == Trust::Signed {
                ", signature ok"
            } else {
                " (not signed: --allow-unsigned)"
            }
        );
        let status = Command::new("tar")
            .arg(if cand.archive.name.ends_with(".zip") {
                "-xf"
            } else {
                "-xzf"
            })
            .arg(&archive_path)
            .arg("-C")
            .arg(&work)
            .status()
            .map_err(|e| format!("cannot run tar: {e}"))?;
        if !status.success() {
            return Err("cannot unpack the archive".to_string());
        }
        let exe_name = if cfg!(windows) { "islet.exe" } else { "islet" };
        let new_bin = work
            .join(format!("islet-{}-{target}", cand.version))
            .join(exe_name);
        let out = Command::new(&new_bin)
            .arg("--version")
            .output()
            .map_err(|e| format!("the new binary does not run: {e}"))?;
        let said = String::from_utf8_lossy(&out.stdout);
        if !said.starts_with(&format!("islet {}", cand.version)) {
            return Err(format!(
                "the new binary reports `{}`, expected {}",
                said.trim(),
                cand.version
            ));
        }
        install(&new_bin, &exe)?;
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&work);
    result?;
    if o.channel.is_some() || saved_channel(&exe).is_some() {
        let _ = std::fs::write(channel_file(&exe), format!("{}\n", channel.name()));
    }
    println!("updated to {}", cand.version);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARCHIVE: &[u8] = b"pretend archive bytes";

    fn sums() -> String {
        format!(
            "{}  islet-0.1.0-x86_64-linux.tar.gz\n",
            sha2::hex(&sha2::sha256(ARCHIVE))
        )
    }

    #[test]
    fn a_wrong_hash_is_refused() {
        let e = verify_download(
            "islet-0.1.0-x86_64-linux.tar.gz",
            b"other",
            &sums(),
            None,
            &[],
            true,
        )
        .unwrap_err();
        assert!(e.contains("checksum mismatch"), "{e}");
        let e = verify_download("missing.tar.gz", ARCHIVE, &sums(), None, &[], true).unwrap_err();
        assert!(e.contains("not listed"), "{e}");
    }

    #[test]
    fn unsigned_needs_the_flag() {
        let n = "islet-0.1.0-x86_64-linux.tar.gz";
        assert!(verify_download(n, ARCHIVE, &sums(), None, &[], false).is_err());
        assert_eq!(
            verify_download(n, ARCHIVE, &sums(), None, &[], true),
            Ok(Trust::Unsigned)
        );
        // A signature with no key to check it is not trusted either, unless allowed.
        assert!(
            verify_download(n, ARCHIVE, &sums(), Some(&[0u8; 64]), RELEASE_KEYS, false).is_err()
        );
    }

    #[test]
    fn a_good_signature_is_trusted_and_a_bad_one_is_not() {
        let name = "islet-0.1.0-x86_64-linux.tar.gz";
        let (key, sig) = sign::sign_bytes(&[7u8; 32], sums().as_bytes());
        let check = |sig: &[u8], key: [u8; 32]| {
            verify_download(name, ARCHIVE, &sums(), Some(sig), &[key], false)
        };
        assert_eq!(check(&sig, key), Ok(Trust::Signed));
        let other = sign::public_of(&[8u8; 32]);
        assert!(check(&sig, other).unwrap_err().contains("not valid"));
        assert!(check(&sig[1..], key).unwrap_err().contains("64 bytes"));
    }

    #[test]
    fn options_parse() {
        let o = parse_options(&["--channel", "nightly", "--check"]).unwrap();
        assert_eq!(o.channel, Some(Channel::Nightly));
        assert!(o.check);
        assert!(parse_options(&["--channel", "dev"]).is_err());
        assert!(parse_options(&["--nope"]).is_err());
    }

    #[test]
    fn the_embedded_key_is_the_one_the_install_script_carries() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tools/install/install.sh");
        let script = std::fs::read_to_string(path).unwrap();
        let b64 = script
            .lines()
            .skip_while(|l| !l.contains("BEGIN PUBLIC KEY"))
            .nth(1)
            .unwrap();
        let mut bits = 0u32;
        let mut n = 0;
        let mut out = Vec::new();
        for c in b64.bytes().filter(|&c| c != b'=') {
            let v = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
                .iter()
                .position(|&x| x == c)
                .unwrap() as u32;
            bits = (bits << 6) | v;
            n += 6;
            if n >= 8 {
                n -= 8;
                out.push((bits >> n) as u8);
                bits &= (1 << n) - 1;
            }
        }
        assert_eq!(out.len(), 44);
        assert_eq!(&out[12..], &RELEASE_KEYS[0][..]);
    }
}
