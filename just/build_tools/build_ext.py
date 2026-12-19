# /// script
# requires-python = ">=3.12"
# ///
"""Rebuild the Python extension if its Rust sources changed (`just build-ext`).

`uv sync --check` first: it takes well under a second and tells whether the
environment (the editable extension, by pyproject's cache-keys, and every
locked dependency) is current. Only a stale environment waits for the
machine-wide build lock and CPU slots (just/slots.py) to run `uv sync`. An
up-to-date check used to wait for both like a real build: minutes on a busy
machine for a command that then did nothing. After a rebuild, superseded
incremental sessions are pruned (just/build_tools/prune_incremental.py).
"""

# Repository paths for directly executed tooling scripts.
import sys
from importlib.machinery import EXTENSION_SUFFIXES
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import os
import subprocess

ROOT = Path(__file__).resolve().parents[2]
# uv runs this script in its own environment; the project's is .venv.
ENV = {key: value for key, value in os.environ.items() if key != "VIRTUAL_ENV"}


def current() -> bool:
    check = subprocess.run(
        ["uv", "sync", "--check"], cwd=ROOT, env=ENV, capture_output=True, check=False
    )
    return check.returncode == 0


def main() -> int:
    synced = current()
    # uv checks the installed distribution metadata, which can survive an
    # accidentally removed editable binary. Check the local Maturin output,
    # without importing the extension or hashing it at each gate.
    package = ROOT / "python" / "sympy_bela"
    missing = not any(
        (package / f"_sympy_bela{suffix}").is_file() for suffix in EXTENSION_SUFFIXES
    )
    if synced and not missing:
        print("build-ext: extension up to date")
        return 0
    slots = [sys.executable, str(ROOT / "just" / "slots.py"), "--build", "--"]
    command = [*slots, "uv", "sync"]
    if missing:
        command.extend(["--reinstall-package", "sympy_bela"])
    code = subprocess.run(command, cwd=ROOT, env=ENV, check=False).returncode
    if code == 0 and ENV.get("BELA_DEFER_INCREMENTAL_PRUNE") != "1":
        prune = ROOT / "just" / "build_tools" / "prune_incremental.py"
        subprocess.run([sys.executable, str(prune)], cwd=ROOT, env=ENV, check=False)
    return code


if __name__ == "__main__":
    sys.exit(main())
