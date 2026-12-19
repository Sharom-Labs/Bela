# /// script
# requires-python = ">=3.12"
# ///
"""Run a small offline regression slice; requires an existing built venv."""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GUARD = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

from just import slots
from just.offline import kernel
from just.runtime.workspace_tmp import workspace_tempdir

DEV_ROOTS = {"bela-workloads"}
DENIED = re.compile(
    r"^(?:reqwest|hyper|ureq|curl|isahc|attohttpc|surf|hreq|ureq-proto|"
    r"socket2|mio|quinn|hickory|trust-dns|tungstenite|websocket|"
    r"libssh2|ssh2|sentry|opentelemetry|rusoto|aws-sdk|tonic|git2|"
    r"rustls|native-tls|openssl|winhttp|wasi-sockets)(?:$|[-_])"
)
DIRECT_NET = re.compile(
    r"\b(?:std\s*::\s*net|TcpStream|TcpListener|UdpSocket|ToSocketAddrs)\b"
)


def rust_denied_paths(metadata):
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {p["id"]: p for p in metadata["resolve"]["nodes"]}
    for root in sorted(metadata["workspace_members"]):
        if packages[root]["name"] in DEV_ROOTS:
            continue
        pending = [(root, (packages[root]["name"],))]
        visited = set()
        while pending:
            package, path = pending.pop()
            if package in visited:
                continue
            visited.add(package)
            if DENIED.match(packages[package]["name"].lower()):
                yield " -> ".join(path)
            for dep in nodes[package]["deps"]:
                if any(k["kind"] != "dev" for k in dep["dep_kinds"]):
                    pending.append((dep["pkg"], (*path, packages[dep["pkg"]]["name"])))


def rust_check(env):
    # Include optional features and platform-specific edges: do not filter to
    # the host target. Resolve aliases to actual package names.
    metadata = json.loads(
        subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--offline",
                "--locked",
                "--all-features",
                "--format-version",
                "1",
            ],
            cwd=ROOT,
            env=env,
        )
    )
    violations = list(rust_denied_paths(metadata))
    for crate in sorted((ROOT / "crates").iterdir()):
        if crate.name in DEV_ROOTS:
            continue
        for source in sorted((crate / "src").rglob("*.rs")):
            for line_no, line in enumerate(
                source.read_text(encoding="utf-8").splitlines(), 1
            ):
                if not line.lstrip().startswith("//") and DIRECT_NET.search(line):
                    violations.append(
                        f"{source.relative_to(ROOT)}:{line_no}: direct Rust IP socket API"
                    )
    if violations:
        raise SystemExit(
            "OFFLINE GUARD: Rust network surface:\n" + "\n".join(violations)
        )
    print("OFFLINE GUARD: Rust non-dev dependency and source checks passed", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--pytest", nargs="+", metavar="PATH", help="replace the default pytest targets"
    )
    parser.add_argument(
        "--rust-check-only", action="store_true", help="run only the Rust static checks"
    )
    parser.add_argument(
        "--python",
        type=Path,
        help="interpreter with pytest and the built bela package",
    )
    parser.add_argument(
        "--require-kernel",
        action="store_true",
        help="fail instead of falling back to the Python guard",
    )
    args = parser.parse_args()
    if args.require_kernel and args.rust_check_only:
        parser.error("--require-kernel needs a test slice")
    build_env = dict(os.environ, UV_OFFLINE="1", CARGO_NET_OFFLINE="true")
    with slots.allot(1, "offline-check: static guard"):
        rust_check(build_env)
    if args.rust_check_only:
        return 0
    python = args.python or (
        ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    )
    python = python.absolute()
    if not python.is_file():
        parser.error(
            "build/install the project and pytest in .venv from local artifacts first"
        )
    env = build_env.copy()
    env.pop("BELA_OFFLINE_GUARD_ACTIVE", None)
    env.update(
        PYTHONPATH=str(GUARD),
        PYTHONHASHSEED="0",
        PYTEST_DISABLE_PLUGIN_AUTOLOAD="1",
        MPLBACKEND="Agg",
    )
    targets = args.pytest or [
        "tests/py/core/numbers/test_number_helpers.py",
        "tests/py/ext/test_certified_eval.py",
    ]
    # Check inside the same process before importing pytest or bela.
    pytest_entry = (
        "import os, sys; "
        "sys.exit('OFFLINE GUARD: did not load') if os.environ.get('BELA_OFFLINE_GUARD_ACTIVE') != '1' else None; "
        "import pytest; sys.exit(pytest.main(sys.argv[1:]))"
    )
    prefix, backend = kernel.launcher(env)
    if not prefix:
        message = f"OFFLINE GUARD: no kernel network sandbox ({backend}); Python-only guard (native code and non-Python children are not isolated)"
        if args.require_kernel:
            raise SystemExit(message)
        print(f"WARNING: {message}", file=sys.stderr, flush=True)
    with (
        slots.allot(1, "offline-check: run tests") as jobs,
        workspace_tempdir("bela-offline-") as tmp,
    ):
        env = slots.environment(jobs, env)
        if prefix:
            kernel.prove(prefix, backend, tmp, env)
        marker = Path(tmp) / "blocked"
        env["BELA_OFFLINE_GUARD_MARKER"] = str(marker)
        result = subprocess.run(
            [*prefix, str(python), "-c", pytest_entry, "-q", *targets],
            check=False,
            cwd=ROOT,
            env=env,
        )
        if marker.exists():
            print("OFFLINE GUARD: a test process attempted networking", file=sys.stderr)
            return 86
        return result.returncode


if __name__ == "__main__":
    sys.exit(main())
