# /// script
# requires-python = ">=3.12"
# ///
"""Run cargo-udeps with the same nightly Cargo and rustc in all subprocesses."""

import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import slots


def nightly(tool: str) -> Path:
    return Path(
        subprocess.check_output(
            ["rustup", "which", "--toolchain", "nightly", tool], text=True
        ).strip()
    )


def main(args: list[str]) -> int:
    cargo, rustc = nightly("cargo"), nightly("rustc")
    # `rustup run` selects a toolchain for rustup proxies, but cargo-udeps
    # spawns plain `cargo`/`rustc`, which can resolve to a system install.
    env = {
        **os.environ,
        "RUSTUP_TOOLCHAIN": "nightly",
        "PATH": str(cargo.parent) + os.pathsep + os.environ.get("PATH", ""),
        "CARGO": str(cargo),
        "RUSTC": str(rustc),
    }
    with slots.build_allot(3, "cargo udeps") as (grant, _):
        return subprocess.run(
            [
                str(cargo),
                "udeps",
                "--target-dir",
                str(Path("target/udeps").resolve()),
                *(args or ["--workspace", "--all-targets"]),
            ],
            env=slots.environment(grant, env),
            check=False,
        ).returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
