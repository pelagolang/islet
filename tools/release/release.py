#!/usr/bin/env python3
"""Release helper. Standard library only.

  nightly-version --date YYYYMMDD --sha SHA [--tags FILE]   next nightly version, from the stable tags
  package --binary B --target T --version V --out DIR       one archive (tar.gz, or zip on Windows)
  sums DIR [--all]                                          write DIR/SHA256SUMS; --all wants every target
  prune-nightlies --names FILE --keep N                     asset names to delete, oldest builds first
"""
import argparse
import hashlib
import os
import re
import sys
import tarfile
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
TARGETS = [f"{a}-{o}" for a in ("x86_64", "aarch64") for o in ("linux", "macos", "windows")]
STABLE = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")


def nightly_version(date, sha, tags):
    """0.1.0 before any stable release; afterwards the next minor of the newest stable tag."""
    stable = [tuple(map(int, m.groups())) for t in tags if (m := STABLE.match(t))]
    base = "0.1.0"
    if stable:
        major, minor, _ = max(stable)
        base = f"{major}.{minor + 1}.0"
    return f"{base}-nightly.{date}+{sha[:7]}"


def package(binary, target, version, out):
    os.makedirs(out, exist_ok=True)
    windows = "windows" in target
    top = f"islet-{version}-{target}"
    path = os.path.join(out, top + (".zip" if windows else ".tar.gz"))
    files = [(binary, "islet.exe" if windows else "islet")]
    files += [(os.path.join(ROOT, n), n) for n in ("LICENSE-MIT", "LICENSE-APACHE", "README.md")]
    if windows:
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
            for src, name in files:
                z.write(src, f"{top}/{name}")
    else:
        with tarfile.open(path, "w:gz") as t:
            for src, name in files:
                info = t.gettarinfo(src, f"{top}/{name}")
                info.uid = info.gid = 0
                info.uname = info.gname = ""
                if name == "islet":
                    info.mode = 0o755
                with open(src, "rb") as f:
                    t.addfile(info, f)
    return path


def write_sums(directory, every_target=False):
    names = sorted(n for n in os.listdir(directory) if n.endswith((".tar.gz", ".zip")))
    if not names:
        sys.exit(f"{directory}: no archives")
    if every_target:
        missing = [t for t in TARGETS if not any(n.endswith((f"-{t}.tar.gz", f"-{t}.zip")) for n in names)]
        if missing:
            sys.exit(f"{directory}: no archive for {', '.join(missing)}")
    with open(os.path.join(directory, "SHA256SUMS"), "w", encoding="utf-8", newline="\n") as f:
        for n in names:
            with open(os.path.join(directory, n), "rb") as a:
                f.write(f"{hashlib.sha256(a.read()).hexdigest()}  {n}\n")
    return names


def prune(names, keep):
    """The assets of every nightly build but the newest `keep`."""
    rx = re.compile(r"^islet-(.+-nightly\.(\d{8})\+[0-9a-f]+)-")
    versions = {m.group(1): m.group(2) for n in names if (m := rx.match(n))}
    ordered = sorted(versions, key=lambda v: (versions[v], v), reverse=True)
    drop = set(ordered[keep:])
    out = [n for n in names if (m := rx.match(n)) and m.group(1) in drop]
    out += [n for n in names for v in drop if n in (f"SHA256SUMS-{v}", f"SHA256SUMS-{v}.sig")]
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("nightly-version")
    a.add_argument("--date", required=True)
    a.add_argument("--sha", required=True)
    a.add_argument("--tags")
    a = sub.add_parser("package")
    for name in ("--binary", "--target", "--version", "--out"):
        a.add_argument(name, required=True)
    a = sub.add_parser("sums")
    a.add_argument("dir")
    a.add_argument("--all", action="store_true")
    a = sub.add_parser("prune-nightlies")
    a.add_argument("--names", required=True)
    a.add_argument("--keep", type=int, default=14)
    args = ap.parse_args()
    if args.cmd == "nightly-version":
        tags = open(args.tags).read().split() if args.tags else []
        print(nightly_version(args.date, args.sha, tags))
    elif args.cmd == "package":
        print(package(args.binary, args.target, args.version, args.out))
    elif args.cmd == "sums":
        print("\n".join(write_sums(args.dir, args.all)))
    else:
        print("\n".join(prune(open(args.names).read().split(), args.keep)))


if __name__ == "__main__":
    main()
