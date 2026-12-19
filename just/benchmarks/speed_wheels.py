# /// script
# requires-python = ">=3.12"
# ///
"""Build feature-matched release wheels sequentially, using the lane target."""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_PYTHON = (
    ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
)


def capture(command):
    return subprocess.check_output(command, cwd=ROOT, text=True, timeout=15).strip()


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def linkage(ext):
    if sys.platform == "darwin" and (tool := shutil.which("otool")):
        text = capture([tool, "-L", str(ext)])
    elif sys.platform.startswith("linux") and (tool := shutil.which("readelf")):
        text = capture([tool, "-d", str(ext)])
    elif sys.platform == "win32" and (tool := shutil.which("dumpbin")):
        text = capture([tool, "/DEPENDENTS", str(ext)])
    else:
        raise RuntimeError("cannot verify compiled FLINT linkage on this platform")
    return [line.strip() for line in text.splitlines()[1:] if "flint" in line.lower()]


def unpack(wheel, root):
    sha = digest(wheel)
    target = root / sha[:24]
    target.mkdir(parents=True, exist_ok=True)
    with ZipFile(wheel) as archive:
        # No installation hook or import is run during unpacking. The archive
        # content is pinned by the manifest before an interpreter is started.
        archive.extractall(target)
    # An unpacked historical wheel still has the pre-rename basename.
    prefixes = ("_bela.", "_sympy_bela.", "_sympy_bela.")  # rename-bela: keep legacy key
    extensions = [
        p
        for p in target.rglob("*")
        if p.name.startswith(prefixes)
        and p.suffix in {".so", ".pyd", ".dylib"}
    ]
    if len(extensions) != 1:
        raise ValueError(
            f"expected one release extension in {wheel}, found {extensions}"
        )
    return target, extensions[0], sha


def verify(directory, variant):
    info = json.loads((directory / variant / "build.json").read_text(encoding="utf-8"))
    wheel = directory / variant / info["wheel"]
    if digest(wheel) != info["sha256"] or info["profile"] != "release":
        raise ValueError(f"wrong archive or profile for {variant}")
    root, ext, _ = unpack(wheel, directory / "unpacked")
    linked = linkage(ext)
    if bool(linked) != (variant == "flint") or info["flint"] != bool(linked):
        raise ValueError(f"compiled FLINT does not match {variant}: {linked}")
    return info | {"root": str(root), "extension": str(ext), "linked_flint": linked}


def build(args):
    checkout = capture(["git", "rev-parse", "HEAD"])
    if capture(["git", "status", "--porcelain", "--untracked-files=no"]):
        raise RuntimeError(
            "commit source changes before building release comparison wheels"
        )
    rust = capture(["rustc", "-Vv"])
    for variant in ("rust", "flint"):
        folder = args.output / variant
        folder.mkdir(parents=True, exist_ok=True)
        # Wheels share a basename; keep the variants separate. The release
        # Cargo target stays the workspace target, not a cloned build tree.
        with tempfile.TemporaryDirectory(prefix="wheel-", dir=folder) as temp:
            cmd = [
                "uv",
                "run",
                "--no-sync",
                "just/slots.py",
                "--build",
                "-n",
                str(args.slots),
                "--",
                str(args.maturin),
                "build",
                "--release",
                "--locked",
                "--offline",
                "--interpreter",
                str(args.python),
                "--out",
                temp,
            ]
            if variant == "flint":
                cmd += ["--features", "flint"]
            log = folder / "build.log"
            with log.open("w", encoding="utf-8") as stream:
                result = subprocess.run(
                    cmd,
                    cwd=ROOT,
                    stdout=stream,
                    stderr=subprocess.STDOUT,
                    timeout=args.build_timeout,
                    check=False,
                )
            if result.returncode:
                raise RuntimeError(
                    f"{variant} build returned {result.returncode}; see {log}"
                )
            if checkout != capture(["git", "rev-parse", "HEAD"]):
                raise RuntimeError("checkout changed during the timed wheel build")
            [artifact] = list(Path(temp).glob("*.whl"))
            destination = folder / artifact.name
            shutil.move(artifact, destination)
        _, ext, sha = unpack(destination, args.output / "unpacked")
        linked = linkage(ext)
        use_flint = variant == "flint"
        if bool(linked) != use_flint:
            raise RuntimeError(f"{variant} archive has unexpected linkage: {linked}")
        info = {
            "wheel": destination.name,
            "sha256": sha,
            "git_sha": checkout,
            "profile": "release",
            "flint": use_flint,
            "flint_version": capture(["pkg-config", "--modversion", "flint"])
            if use_flint
            else None,
            "rustc": rust,
            "build_python": capture([str(args.python), "-VV"]),
            "command": cmd,
        }
        (folder / "build.json").write_text(
            json.dumps(info, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        print(f"{variant}: {destination}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--maturin", type=Path, required=True, help="absolute maturin executable"
    )
    parser.add_argument("--python", type=Path, default=DEFAULT_PYTHON)
    parser.add_argument(
        "--output", type=Path, default=ROOT / "target/release-speed/wheels"
    )
    parser.add_argument("--slots", type=int, default=2)
    parser.add_argument("--build-timeout", type=int, default=5400)
    args = parser.parse_args()
    if not args.maturin.is_absolute() or not os.access(args.maturin, os.X_OK):
        parser.error("--maturin needs an absolute executable path")
    build(args)


if __name__ == "__main__":
    main()
