# /// script
# requires-python = ">=3.12"
# ///
"""Run the workspace Rust lints with the reviewed lint toolchain."""

import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RUST = "1.99.0"
CLIPPY = "0.1.99"


def check_version(command, expected):
    version = subprocess.check_output([command, "--version"], text=True).strip()
    print(version, flush=True)
    if version.split()[:2] != expected.split():
        raise SystemExit(
            f"Workspace lint requires {expected}; put the reviewed Rust {RUST} "
            "toolchain first on PATH (or use `just lint-rust-target` to investigate a new version)."
        )


def main():
    check_version("rustc", f"rustc {RUST}")
    check_version("cargo-clippy", f"clippy {CLIPPY}")
    subprocess.run(["cargo", "shear"], cwd=ROOT, check=True)
    return subprocess.call(
        [
            "uv",
            "run",
            "just/slots.py",
            "--build",
            "--",
            "cargo",
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        cwd=ROOT,
    )


if __name__ == "__main__":
    raise SystemExit(main())
