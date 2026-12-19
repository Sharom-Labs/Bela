# /// script
# requires-python = ">=3.12"
# ///
"""Measure native or Pyodide operation time, with separate Pyodide cold load."""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
TARGET = HERE.parents[1] / "target"


def command(args: argparse.Namespace) -> list[str]:
    script = HERE / "wasm/bench.py"
    browser = args.browser
    runtime = args.runtime_dir
    if browser:
        if args.pyodide_dir:
            raise ValueError("--browser and --pyodide-dir are mutually exclusive")
        if runtime is None:
            raise ValueError(
                "--browser requires --runtime-dir with local Pyodide assets"
            )
        wheel = args.wheel
        if wheel is None:
            try:
                name = json.loads(
                    (TARGET / "wasm-demo/wheel.json").read_text(encoding="utf-8")
                )["wheel"]
                wheel = TARGET / "wasm-dist" / Path(name).name
            except (OSError, ValueError, TypeError, KeyError) as error:
                raise ValueError(
                    "run just wasm-wheel first, or pass --wheel explicitly"
                ) from error
        cmd = [
            "uv",
            "run",
            str(HERE / "wasm/browser.py"),
            str(wheel.resolve()),
            "--browser",
            browser,
        ]
        if runtime:
            cmd.extend(["--runtime-dir", str(runtime.resolve())])
    elif runtime:
        raise ValueError("--runtime-dir requires --browser")
    elif args.wheel:
        if not args.pyodide_dir:
            raise ValueError(
                "--wheel requires --pyodide-dir (the node_modules directory)"
            )
        wheel = args.wheel.resolve()
        if not wheel.is_file() or wheel.suffix != ".whl":
            raise ValueError(f"not a wheel file: {wheel}")
        modules = args.pyodide_dir.resolve()
        if not (modules / "pyodide/package.json").is_file():
            raise ValueError(f"Pyodide is not installed under {modules}")
        cmd = [
            sys.executable,
            str(HERE / "wasm/run_pyodide.py"),
            "--node",
            args.node,
            str(modules),
            str(wheel),
            str(script),
        ]
    else:
        if args.pyodide_dir:
            raise ValueError("--pyodide-dir requires --wheel")
        cmd = [sys.executable, str(script)]
    return [*cmd, "--reps", str(args.reps), *(["--smoke"] if args.smoke else [])]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--wheel", type=Path, help="existing, trusted Pyodide wheel (otherwise native)"
    )
    parser.add_argument(
        "--pyodide-dir", type=Path, help="node_modules containing the pyodide package"
    )
    parser.add_argument(
        "--browser",
        choices=["all", "chromium", "firefox", "safari"],
        help="benchmark in a fresh browser (defaults to the wheel from just wasm-wheel)",
    )
    parser.add_argument(
        "--runtime-dir", type=Path, help="local Pyodide assets for --browser"
    )
    parser.add_argument("--node", default="node", help="Node executable")
    parser.add_argument(
        "--reps", type=int, default=3, help="warm runs per operation, after a first run"
    )
    parser.add_argument(
        "--smoke",
        action="store_true",
        help="check results without timings (browser runs also check regressions and the demo)",
    )
    args = parser.parse_args(argv)
    if args.reps < 1:
        parser.error("--reps must be positive")
    try:
        cmd = command(args)
    except ValueError as error:
        parser.error(str(error))
    try:
        return subprocess.run(cmd, check=False, timeout=600).returncode
    except (OSError, subprocess.TimeoutExpired) as error:
        print(f"wasm-bench: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
