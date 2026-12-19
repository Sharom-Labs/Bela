"""Build a dedicated real-world environment from a clean checkout."""

from __future__ import annotations

import hashlib
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ENV = ROOT / "target/realworld/env"
PYTHON = "3.14"
MAX_BEHIND = 20
PACKAGES = [
    "sympy==1.14.0",
    "mpmath",
    "python-flint",
    "numpy",
    "scipy",
    "matplotlib",
    "pandas",
    "seaborn",
    "ipython",
    "ipywidgets",
    "tqdm",
    "control",
    "astropy",
    "dill",
    "lmfit",
]


def python(env: Path = ENV) -> Path:
    return env / ("Scripts/python.exe" if os.name == "nt" else "bin/python")


def record(interpreter: Path) -> dict:
    path = interpreter.parent.parent / "realworld-env.json"
    return json.loads(path.read_text(encoding="utf-8")) if path.is_file() else {}


def require_checkout(interpreter: Path) -> dict:
    metadata = record(interpreter)
    if not interpreter.is_file() or metadata.get("source") != "checkout" or not metadata.get("source_commit"):
        raise SystemExit("Build the checkout environment first: just realworld env")
    return metadata


def _git(*args):
    return subprocess.run(
        ["git", *args], cwd=ROOT, capture_output=True, text=True, check=False,
    )


def _clean_commit():
    head = _git("rev-parse", "--verify", "HEAD")
    status = _git("status", "--porcelain", "--untracked-files=normal")
    if head.returncode or status.returncode or status.stdout:
        raise SystemExit("Build real-world benchmarks from a clean Git checkout; commit your changes first.")
    return head.stdout.strip()


def provenance(commits) -> list[dict]:
    """Calculate age at report time, against local main, not the run's HEAD."""
    builds = []
    for commit in sorted(set(commits), key=lambda value: value or ""):
        behind = None
        if commit and re.fullmatch(r"[a-f0-9]{40}|[a-f0-9]{64}", commit):
            result = _git("rev-list", "--count", f"{commit}..refs/heads/main")
            if not result.returncode:
                behind = int(result.stdout)
        builds.append({"commit": commit, "behind_main": behind,
                       "stale": behind is not None and behind > MAX_BEHIND})
    return builds


def build_lines(builds: list[dict]) -> list[str]:
    lines = []
    for build in builds:
        commit, behind = build["commit"], build["behind_main"]
        if build["stale"]:
            lines.append(f"> **WARNING: Stale bela build `{commit}` — {behind} commits behind local `main`.** "
                         "Rebuild with `just realworld env` and measure again before citing speed results.")
        elif commit:
            age = "distance to local `main` unavailable" if behind is None else f"{behind} commits behind local `main`"
            lines.append(f"bela build `{commit}` ({age}).")
        else:
            lines.append("bela build commit not recorded (legacy or external environment); staleness unknown.")
    return lines


def create(*, allow_internet=False, env: Path = ENV) -> dict:
    from just import slots

    offline = [] if allow_internet else ["--offline"]
    env.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="wheel-", dir=env.parent) as scratch:
        with slots.lane_build_allot(2, "realworld checkout wheel") as (jobs, permit):
            commit = _clean_commit()
            build_env = slots.environment(jobs)
            build_env["CARGO_TARGET_DIR"] = str(ROOT / "target")
            if not allow_internet:
                build_env["CARGO_NET_OFFLINE"] = "true"
            subprocess.run(
                ["uv", "build", "--wheel", "--python", PYTHON, "--managed-python",
                 "--out-dir", scratch, *offline],
                cwd=ROOT, check=True, env=build_env,
            )
            if _clean_commit() != commit:
                raise SystemExit("The checkout changed during the build; run `just realworld env` again.")
            permit.release()
            [wheel] = Path(scratch).glob("*.whl")
            subprocess.run(
                ["uv", "venv", "--clear", "--python", PYTHON, "--python-preference", "only-managed", *offline, str(env)],
                check=True,
            )
            subprocess.run(
                ["uv", "pip", "install", *offline, "--python", str(python(env)), str(wheel), *PACKAGES],
                check=True,
            )
            frozen = subprocess.run(
                ["uv", "pip", "freeze", "--python", str(python(env))],
                check=True, capture_output=True, text=True,
            ).stdout.splitlines()
        metadata = {
            "wheel": wheel.name,
            "wheel_sha256": hashlib.sha256(wheel.read_bytes()).hexdigest(),
            "source": "checkout",
            "source_commit": commit,
            "packages": frozen,
        }
        (env / "realworld-env.json").write_text(json.dumps(metadata, indent=1) + "\n", encoding="utf-8")
    return metadata
