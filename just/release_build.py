# /// script
# requires-python = ">=3.12"
# dependencies = ["maturin==1.15.0"]
# ///
"""Build local bela release artifacts without uploading anything."""

import argparse
import gzip
import hashlib
import io
import os
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from just import slots
from just.artifact_privacy import (
    remapped_environment,
    strip_maturin_sbom,
    verify_artifact,
)
from just.release_smoke import NATIVE_MODULES

PACKAGE = Path("python/sympy_bela")
STAMP = PACKAGE / "_source_commit"


def run(*args, env=None, capture=False, cwd=ROOT):
    print("+", *args, flush=True)
    return subprocess.run(
        args,
        cwd=cwd,
        env=env,
        check=True,
        text=True,
        stdout=subprocess.PIPE if capture else None,
    ).stdout


def python_for(minor, target):
    request = f"3.{minor}"
    if target.endswith("-apple-darwin"):
        arch = "aarch64" if target.startswith("aarch64-") else "x86_64"
        request = f"cpython-{request}-macos-{arch}-none"
    return run("uv", "python", "find", "--no-project", request, capture=True).strip()


def build(args, env, *, cwd=ROOT):
    with slots.build_allot(1, "bela release artifact") as (jobs, _):
        run(*args, env=slots.environment(jobs, env), cwd=cwd)


def stamp_sdist(source, destination, revision, epoch, *, dialect_only=False):
    """Stamp the source archive; reject native Python modules in release inputs."""
    with tarfile.open(source, "r:gz") as old:
        members = old.getmembers()
        roots = {PurePosixPath(member.name).parts[0] for member in members}
        if len(roots) != 1:
            raise ValueError("expected a single source distribution root")
        root = roots.pop()
        name = f"{root}/{STAMP.as_posix()}"
        initializer = f"{root}/{PACKAGE.as_posix()}/__init__.py"
        names = {member.name for member in members}
        if name in names:
            raise ValueError("source distribution already has a revision stamp")
        if dialect_only and initializer not in names:
            raise ValueError("source distribution is missing the Python package")
        if dialect_only:
            for module in NATIVE_MODULES:
                path = f"{root}/{PACKAGE.as_posix()}/{module}"
                if any(
                    member in (path, f"{path}.py", f"{path}.pyi")
                    or member.startswith(f"{path}/")
                    for member in names
                ):
                    raise ValueError(
                        f"release source contains native Python module {module}"
                    )
        with (
            destination.open("wb") as output,
            gzip.GzipFile(
                filename="", fileobj=output, mode="wb", mtime=epoch
            ) as compressed,
            tarfile.open(fileobj=compressed, mode="w|") as new,
        ):
            for member in members:
                payload = old.extractfile(member) if member.isfile() else None
                new.addfile(member, payload)
                if payload is not None:
                    payload.close()
            data = (revision + "\n").encode("ascii")
            stamp = tarfile.TarInfo(name)
            stamp.size = len(data)
            stamp.mtime = epoch
            new.addfile(stamp, io.BytesIO(data))


def check_wheel(wheel, interpreter, env):
    """Install into a clean environment and test the artifact, not the checkout."""
    with tempfile.TemporaryDirectory(prefix="bela-wheel-check-") as scratch:
        scratch = Path(scratch)
        venv = scratch / "venv"
        python = venv / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
        with slots.allot(1, "bela release wheel smoke"):
            run(
                "uv",
                "venv",
                "--offline",
                "--python",
                interpreter,
                str(venv),
                env=env,
                cwd=scratch,
            )
            run(
                "uv",
                "pip",
                "install",
                "--offline",
                "--python",
                str(python),
                str(wheel.resolve()),
                env=env,
                cwd=scratch,
            )
            run(
                str(python),
                "-I",
                str(ROOT / "just/release_smoke.py"),
                env=env,
                cwd=scratch,
            )


def verify_sdist(maturin, tree, scratch, env, host):
    """Build and smoke-test a wheel using only the published sources, as an
    installer does: optimized, for the machine at hand."""
    out = scratch / "wheel"
    build(
        [
            maturin,
            "build",
            "--release",
            "--target",
            host,
            "--interpreter",
            sys.executable,
            "--out",
            str(out),
        ],
        env,
        cwd=tree,
    )
    [wheel] = out.glob("*.whl")
    strip_maturin_sbom(wheel)
    verify_artifact(wheel)
    check_wheel(wheel, sys.executable, env)


def prepare_source(maturin, scratch, env, revision):
    """Build the source distribution from the audited export, not the checkout."""
    exported = scratch / "export"
    exporter = ROOT / "just/release/export_tree.py"
    if exporter.is_file():
        run(sys.executable, str(exporter), str(exported), "--ref", revision)
    elif (ROOT / ".bela-export").is_file():
        # The public repository is itself initialized from an audited export.
        # Use only committed sources here as well (Windows release CI).
        archive_path = scratch / "source.tar"
        run("git", "archive", "--format=tar", "-o", str(archive_path), revision)
        with tarfile.open(archive_path) as archive:
            archive.extractall(exported, filter="data")
    else:
        raise ValueError(
            "release builds require the repository export tool or a public source tree"
        )
    build([maturin, "sdist", "--out", str(scratch)], env, cwd=exported)
    [source] = scratch.glob("*.tar.gz")
    stamped = scratch / "dialect" / source.name
    stamped.parent.mkdir()
    stamp_sdist(
        source, stamped, revision, int(env["SOURCE_DATE_EPOCH"]), dialect_only=True
    )
    verify_artifact(stamped)
    extracted = scratch / "source"
    with tarfile.open(stamped, "r:gz") as archive:
        archive.extractall(extracted, filter="data")
    [tree] = extracted.iterdir()
    return stamped, tree


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--target",
        action="append",
        help="Rust target (default both macOS targets, or host elsewhere)",
    )
    parser.add_argument("--abi", choices=["all", "cp311", "abi3"], default="all")
    parser.add_argument("--no-sdist", action="store_true")
    parser.add_argument("--sdist-only", action="store_true")
    options = parser.parse_args()
    maturin = shutil.which("maturin")
    if not maturin:
        parser.error("maturin not on PATH; run this script with uv")
    host = next(
        line.removeprefix("host: ")
        for line in run("rustc", "-vV", capture=True).splitlines()
        if line.startswith("host: ")
    )
    targets = options.target or (
        ["aarch64-apple-darwin", "x86_64-apple-darwin"]
        if platform.system() == "Darwin"
        else [host]
    )
    env = os.environ.copy()
    env.setdefault(
        "SOURCE_DATE_EPOCH",
        run("git", "log", "-1", "--format=%ct", capture=True).strip(),
    )
    out = ROOT / "dist"
    out.mkdir(exist_ok=True)
    revision = run("git", "rev-parse", "HEAD", capture=True).strip()
    env.setdefault("CARGO_NET_OFFLINE", "true")
    staging = ROOT / "target"
    staging.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="bela-release-", dir=staging) as scratch:
        scratch = Path(scratch)
        stamped, tree = prepare_source(maturin, scratch, env, revision)
        env = remapped_environment(env, ROOT, scratch)
        # Source archives prune unused members; use the packaged lockfile as
        # the resolution seed and let Cargo remove those entries offline.
        env["CARGO_TARGET_DIR"] = str(scratch / "target")
        if not options.no_sdist:
            verify_sdist(maturin, tree, scratch, env, host)
            stamped.replace(out / stamped.name)
        if not options.sdist_only:
            for target in dict.fromkeys(targets):
                for abi, minor in (("cp311", 11), ("abi3", 12)):
                    if options.abi not in ("all", abi):
                        continue
                    interpreter = python_for(minor, target)
                    features = (
                        []
                        if abi == "abi3"
                        else ["--no-default-features", "--features=mimalloc"]
                    )
                    wheel_env = env.copy()
                    if target.endswith("-apple-darwin"):
                        wheel_env.setdefault("MACOSX_DEPLOYMENT_TARGET", "11.0")
                    build(
                        [
                            maturin,
                            "build",
                            "--release",
                            "--strip",
                            "--target",
                            target,
                            "--interpreter",
                            interpreter,
                            "--out",
                            str(scratch),
                            *features,
                        ],
                        wheel_env,
                        cwd=tree,
                    )
                    [wheel] = scratch.glob("*.whl")
                    strip_maturin_sbom(wheel)
                    verify_artifact(wheel)
                    check_wheel(wheel, interpreter, env)
                    wheel.replace(out / wheel.name)
    for artifact in sorted(out.iterdir()):
        if artifact.name.endswith((".whl", ".tar.gz")):
            verify_artifact(artifact)
            with artifact.open("rb") as stream:
                sha = hashlib.file_digest(stream, "sha256").hexdigest()
            print(
                f"{sha}  {artifact.name}  {artifact.stat().st_size} bytes", flush=True
            )


if __name__ == "__main__":
    main()
