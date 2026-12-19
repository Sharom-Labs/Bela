"""Compose extracted kernel owners in workspace test processes only.

Cargo does not propagate cfg(test) to dependencies. A test command selects
an explicit core feature and its harness environment opts into the fixture.
Do not change production cargo build/check/run invocations or their features.
"""

from __future__ import annotations

import os
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FEATURE = "bela-core/test-owners"
ENABLE = "BELA_TEST_OWNERS"
VALUE_FLAGS = {
    "--package",
    "-p",
    "--exclude",
    "--features",
    "-F",
    "--target",
    "--manifest-path",
    "--config",
}
PLAIN_FLAGS = {
    "--workspace",
    "--all",
    "--all-features",
    "--no-default-features",
    "--locked",
    "--offline",
    "--frozen",
}


def _selection(flags):
    """Only the options that change the resolved packages/features."""
    args = iter(flags)
    for arg in args:
        if arg.partition("=")[0] in VALUE_FLAGS:
            yield arg
            if "=" not in arg:
                value = next(args, None)
                if value is not None:
                    yield value
        elif (
            arg in PLAIN_FLAGS
            or arg.startswith(("-p", "-F"))
            and not arg.startswith("--")
        ):
            yield arg


def configure(command, env=None, cwd=None):
    """Return the actual Cargo test command and child environment."""
    cmd = list(command)
    if not cmd or Path(cmd[0]).stem != "cargo":
        return command, env
    i = 1 + (len(cmd) > 1 and cmd[1].startswith("+"))
    if cmd[i : i + 1] == ["test"]:
        args_at = i + 1
    elif cmd[i : i + 2] == ["nextest", "run"]:
        args_at = i + 2
    else:
        return command, env
    env = dict(os.environ if env is None else env)
    if env.get(ENABLE) == "0" or not (
        Path.cwd() if cwd is None else Path(cwd)
    ).resolve().is_relative_to(ROOT):
        return command, env
    manifest = ROOT / "crates/bela-core/Cargo.toml"
    if not manifest.is_file() or "test-owners" not in tomllib.loads(
        manifest.read_text(encoding="utf-8")
    ).get("features", {}):
        return command, env
    end = cmd.index("--", args_at) if "--" in cmd[args_at:] else len(cmd)
    flags = list(_selection(cmd[args_at:end]))
    if not any(
        FEATURE in flag.split(",") or flag.endswith(f"={FEATURE}") for flag in flags
    ):
        # Cargo rejects even a qualified feature when the selected crates
        # do not depend on its owner (for example bela-par alone). Ask
        # Cargo rather than maintain a second dependency graph here.
        tree = subprocess.run(
            [
                *cmd[:i],
                "tree",
                *flags,
                "--edges",
                "normal,dev,build",
                "--prefix",
                "none",
                "--format",
                "{p}",
            ],
            cwd=cwd,
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        if tree.returncode:
            raise RuntimeError(f"could not resolve Rust test owners:\n{tree.stderr}")
        if not any(
            line.split()[:1] == ["bela-core"] for line in tree.stdout.splitlines()
        ):
            return command, env
        cmd[args_at:args_at] = ["--features", FEATURE]
    env[ENABLE] = "1"
    return cmd, env
