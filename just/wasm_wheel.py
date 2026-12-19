# /// script
# requires-python = ">=3.12"
# ///
"""Build a Pyodide wheel with a preinstalled toolchain, without downloads."""

import json
import os
import shlex
import shutil
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

import slots
from benchmarks.wasm.demo_site import stage_demo

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from just.artifact_privacy import (
    remapped_environment,
    strip_maturin_sbom,
    verify_artifact,
)
from just.release_build import prepare_source, run

PYODIDE = "314.0.8"
TARGET = "wasm32-unknown-emscripten"
WHEEL_TAG = "-pyemscripten_2026_0_wasm32.whl"


def toolchain():
    """Return the build environment, or explain why it is unavailable."""
    for tool in ("pyodide", "maturin", "emcc", "cargo", "rustc"):
        if not shutil.which(tool):
            return None, f"{tool} is not on PATH"
    xbuild = Path(os.environ.get("PYODIDE_XBUILDENV_PATH", ROOT / "target/wasm-tools"))
    installed = xbuild / "xbuildenv"
    if not (installed / ".installed").is_file() or installed.resolve().name != PYODIDE:
        return None, f"select preinstalled Pyodide {PYODIDE} in {xbuild}"
    pyodide_root = installed.resolve() / "xbuildenv/pyodide-root"
    if not pyodide_root.is_dir():
        return None, f"incomplete cross-build environment: {pyodide_root}"
    rustlib = subprocess.check_output(
        ["rustc", "--print", "target-libdir", "--target", TARGET], text=True
    ).strip()
    if not any(Path(rustlib).glob("libstd-*.rlib")):
        return None, f"the Rust {TARGET} standard library is not installed"
    # pyodide-build's compiler wrappers use `/usr/bin/env python3`. uv's
    # script interpreter may differ from the Pyodide CLI's build venv.
    path = os.pathsep.join(
        (str(Path(shutil.which("pyodide")).parent), os.environ["PATH"])
    )
    return os.environ | {
        "PATH": path,
        "PYODIDE_XBUILDENV_PATH": str(xbuild.resolve()),
        # Setting the root directly prevents pyodide-build from reinstalling
        # the xbuildenv on a build-host Python version mismatch.
        "PYODIDE_ROOT": str(pyodide_root),
        "PIP_NO_INDEX": "1",
        "PYODIDE_SKIP_EMSCRIPTEN_INSTALL": "1",
        "CARGO_NET_OFFLINE": "true",
    }, None


def clock_overlay(work, env):
    # Use Cargo's existing, locked copy. A path override keeps the exact same
    # manifest and dependency graph and is only passed to this wheel build.
    metadata = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--offline", "--locked", "--format-version", "1"],
            cwd=ROOT,
            env=env,
        )
    )
    (quanta,) = (p for p in metadata["packages"] if p["name"] == "quanta")
    if quanta["version"] != "0.12.6" or quanta["license"] != "MIT":
        raise ValueError(
            "review the Emscripten clock overlay for this version of quanta"
        )
    source = Path(quanta["manifest_path"]).parent
    destination = work / "quanta"
    shutil.copytree(source, destination)
    module = destination / "src/clocks/monotonic"
    shutil.copyfile(ROOT / "just/wasm_quanta_clock.rs", module / "emscripten.rs")
    with (module / "mod.rs").open("a", encoding="utf-8") as file:
        file.write("""
#[cfg(target_os = "emscripten")]
mod emscripten;
#[cfg(target_os = "emscripten")]
pub use self::emscripten::Monotonic;
""")
    config = work / "cargo.toml"
    config.write_text(
        f"paths = [{json.dumps(destination.as_posix(), ensure_ascii=False)}]\n",
        encoding="utf-8",
    )
    return config


def main():
    env, missing = toolchain()
    if missing:
        raise SystemExit(f"Pyodide wheel: {missing}")
    dst = ROOT / "target/wasm-dist"
    dst.mkdir(parents=True, exist_ok=True)
    revision = run("git", "rev-parse", "HEAD", capture=True).strip()
    env.setdefault(
        "SOURCE_DATE_EPOCH",
        run("git", "log", "-1", "--format=%ct", capture=True).strip(),
    )
    with TemporaryDirectory(dir=dst) as tmp:
        work = Path(tmp)
        _, tree = prepare_source(shutil.which("maturin"), work, env, revision)
        env = remapped_environment(env, ROOT, work)
        config = clock_overlay(work, env)
        env["MATURIN_PEP517_ARGS"] = shlex.join(
            [
                "--profile",
                "wasm",
                "--offline",
                "--config",
                str(config),
            ]
        )
        with slots.build_allot(2, "bela Pyodide wheel") as (jobs, _):
            subprocess.run(
                ["pyodide", "build", "--no-isolation", "--outdir", tmp],
                cwd=tree,
                env=slots.environment(jobs, env),
                check=True,
            )
        (wheel,) = work.glob(f"sympy_bela-*{WHEEL_TAG}")
        strip_maturin_sbom(wheel)
        verify_artifact(wheel)
        final = dst / wheel.name
        wheel.replace(final)
        stage_demo(final, ROOT / "target/wasm-demo")
    print(final)


if __name__ == "__main__":
    main()
