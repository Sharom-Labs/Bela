# /// script
# requires-python = ">=3.12"
# ///
"""Sync the development environment under the build lock (`just setup`)."""

import os
import subprocess
import sys
from pathlib import Path

JUST = Path(__file__).resolve().parents[1]


def apple_silicon():
    if sys.platform != "darwin":
        return False
    # platform.machine() sees x86_64 in a translated process. Query hardware.
    probe = subprocess.run(
        ["/usr/sbin/sysctl", "-n", "hw.optional.arm64"],
        capture_output=True,
        text=True,
        check=False,
    )
    return probe.stdout.strip() == "1"


def sync_command():
    command = ["uv", "sync"]
    if not apple_silicon():
        return command
    request = os.environ.get("UV_PYTHON")
    tail = [request] if request else []
    try:
        try:
            python = subprocess.check_output(
                ["uv", "python", "find", "--resolve-links", *tail],
                text=True,
                stderr=subprocess.DEVNULL,
            ).strip()
        except subprocess.CalledProcessError:
            # uv before 0.9.x has no --resolve-links; resolve the path here.
            python = os.path.realpath(
                subprocess.check_output(["uv", "python", "find", *tail], text=True).strip()
            )
        machine, major, minor = subprocess.check_output(
            [
                python,
                "-I",
                "-c",
                "import platform, sys; print(platform.machine(), *sys.version_info[:2])",
            ],
            text=True,
        ).split()
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        raise ValueError(
            f"could not identify the Python selected by uv ({exc})"
        ) from exc
    if machine != "arm64" or (int(major), int(minor)) < (3, 12):
        raise ValueError(f"uv selected {python} ({machine}, Python {major}.{minor})")
    # Make sync use the interpreter just checked, not a fresh uv search.
    return [*command, "--python", python]


def main():
    try:
        command = sync_command()
    except ValueError as exc:
        print(
            f"just setup: {exc}. Apple Silicon needs native ARM64 Python 3.12+; "
            "install/select it with uv and run UV_PYTHON=/absolute/path/to/python3 just setup.",
            file=sys.stderr,
        )
        return 1
    return subprocess.call(
        [sys.executable, str(JUST / "slots.py"), "--build", "--", *command]
    )


if __name__ == "__main__":
    raise SystemExit(main())
