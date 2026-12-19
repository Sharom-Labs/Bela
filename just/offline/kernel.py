"""Select a kernel network restriction and verify it with a native client."""

import os
import shlex
import shutil
import socket
import subprocess
import sys
from pathlib import Path

PROFILE = "(version 1) (allow default) (deny network*)"


def candidates(platform):
    if platform == "darwin":
        yield "sandbox-exec", ["-p", PROFILE]
    elif platform == "linux":
        yield "unshare", ["-rn", "--"]
        yield "bwrap", ["--unshare-net", "--bind", "/", "/", "--"]


def launcher(env):
    diagnostics = []
    for name, args in candidates(sys.platform):
        binary = shutil.which(name)
        if not binary:
            diagnostics.append(f"{name} not installed")
            continue
        prefix = [binary, *args]
        try:
            check = subprocess.run(
                [*prefix, sys.executable, "-I", "-S", "-c", "print('sandbox ready')"],
                env=env,
                capture_output=True,
                text=True,
                timeout=10,
                check=False,
                encoding="utf-8",
            )
        except (OSError, subprocess.TimeoutExpired) as error:
            diagnostics.append(f"{name}: {error}")
            continue
        if check.returncode == 0 and check.stdout.strip() == "sandbox ready":
            return prefix, name
        diagnostics.append(
            f"{name}: {check.stderr.strip() or 'could not start a child'}"
        )
    return [], "; ".join(diagnostics) or f"unsupported platform ({sys.platform})"


def prove(prefix, name, scratch, env):
    scratch = Path(scratch)
    binary = scratch / "network-probe"
    compiler = shlex.split(os.environ.get("CC") or "cc")
    source = Path(__file__).with_name("network_probe.c")
    try:
        subprocess.run(
            [*compiler, "-std=c11", str(source), "-o", str(binary)],
            env=env,
            check=True,
            timeout=30,
        )
        # The positive control connects to our own loopback listener. The
        # sandboxes see no inherited listener; the parent keeps it open for
        # both runs so 'connection refused' is meaningful under Linux netns.
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            listener.listen()
            cmd = [str(binary), str(listener.getsockname()[1])]
            subprocess.run(cmd, env=env, check=True, timeout=5)
            result = subprocess.run(
                [
                    *prefix,
                    sys.executable,
                    "-I",
                    "-S",
                    "-c",
                    "import subprocess, sys; sys.exit(subprocess.call(sys.argv[1:]))",
                    *cmd,
                ],
                env=env,
                capture_output=True,
                text=True,
                timeout=5,
                check=False,
                encoding="utf-8",
            )
    except (OSError, subprocess.CalledProcessError, subprocess.TimeoutExpired) as error:
        raise SystemExit(f"OFFLINE GUARD: could not verify {name}: {error}") from error
    if result.returncode != 86 or not result.stderr.startswith(
        "native probe denied at "
    ):
        raise SystemExit(
            f"OFFLINE GUARD: {name} did not demonstrate network denial "
            f"(native probe exit {result.returncode}): {result.stderr.strip()}"
        )
    print(f"OFFLINE GUARD: {name}: {result.stderr.strip()}", flush=True)
