"""Guard and SBOM regressions; probes never make a real network request."""

import importlib.util
import os
import subprocess
import sys
import tomllib
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[4]
SCRIPTS = ROOT / "just" / "offline"


def load(name):
    spec = importlib.util.spec_from_file_location(name, SCRIPTS / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.mark.parametrize(
    "attempt",
    [
        "socket.socket().connect(('127.0.0.1', 0))",
        "socket.socket().connect_ex(('127.0.0.1', 0))",
        "socket.getaddrinfo('localhost', 0)",
        "socket.socket(type=socket.SOCK_DGRAM).sendto(b'test', ('127.0.0.1', 0))",
    ],
)
def test_guard_stops_attempt_even_if_caught(attempt, tmp_path):
    marker = tmp_path / "blocked"
    code = f"import socket\ntry:\n    {attempt}\nexcept BaseException:\n    pass\n"
    result = subprocess.run(
        [sys.executable, "-c", code],
        check=False,
        capture_output=True,
        env=dict(
            os.environ, PYTHONPATH=str(SCRIPTS), BELA_OFFLINE_GUARD_MARKER=str(marker)
        ),
    )
    assert result.returncode == 86
    assert b"OFFLINE GUARD: blocked" in result.stderr
    assert marker.read_bytes() == b""


def test_rust_policy_checks_aliased_transitive_build_dependencies_not_dev():
    def node(package, *edges):
        return {
            "id": package,
            "deps": [
                {"pkg": dest, "name": "alias", "dep_kinds": [{"kind": kind}]}
                for dest, kind in edges
            ],
        }

    ids = ["product", "support", "ureq", "reqwest", "bela-workloads"]
    graph = {
        "packages": [{"id": p, "name": p} for p in ids],
        "workspace_members": ["product", "bela-workloads"],
        "resolve": {
            "nodes": [
                node("product", ("support", None), ("reqwest", "dev")),
                node("support", ("ureq", "build")),
                node("ureq"),
                node("reqwest"),
                node("bela-workloads", ("reqwest", None)),
            ]
        },
    }
    assert list(load("check").rust_denied_paths(graph)) == [
        "product -> support -> ureq"
    ]


def test_sbom_contains_every_locked_package_and_is_deterministic():
    sbom = load("sbom")
    doc = sbom.inventory(ROOT)
    assert doc == sbom.inventory(ROOT)
    assert doc["bomFormat"] == "CycloneDX"
    assert len({c["bom-ref"] for c in doc["components"]}) == len(doc["components"])
    for filename in ("Cargo.lock", "uv.lock"):
        with (ROOT / filename).open("rb") as source:
            entries = tomllib.load(source)["package"]
        components = [
            c
            for c in doc["components"]
            if sbom.property_("file", filename) in c["properties"]
        ]
        assert sorted((c["name"], c.get("version", "")) for c in components) == sorted(
            (p["name"], p.get("version", "")) for p in entries
        )


@pytest.mark.parametrize("require", [False, True])
def test_unavailable_kernel_warns_or_fails_closed(require, monkeypatch, capsys):
    check = load("check")
    monkeypatch.setattr(check, "rust_check", lambda env: None)
    monkeypatch.setattr(check.kernel, "launcher", lambda env: ([], "test unavailable"))
    args = ["offline-check", "--python", sys.executable]
    if require:
        args.append("--require-kernel")
    monkeypatch.setattr(sys, "argv", args)
    calls = []

    def run(command, **kwargs):
        calls.append(command)
        assert kwargs["env"]["PYTHONPATH"] == str(SCRIPTS)
        return subprocess.CompletedProcess(command, 0)

    monkeypatch.setattr(check.subprocess, "run", run)
    if require:
        with pytest.raises(SystemExit, match="Python-only guard"):
            check.main()
        assert not calls
    else:
        assert check.main() == 0
        assert [call[0] for call in calls] == [str(Path(sys.executable).absolute())]
        assert (
            "WARNING: OFFLINE GUARD: no kernel network sandbox"
            in capsys.readouterr().err
        )


def test_linux_launcher_tries_bwrap_when_unshare_is_unavailable(monkeypatch):
    kernel = load("kernel")
    monkeypatch.setattr(kernel.sys, "platform", "linux")
    monkeypatch.setattr(kernel.shutil, "which", lambda name: name)
    calls = []

    def run(cmd, **kwargs):
        calls.append(cmd)
        if cmd[0] == "unshare":
            return subprocess.CompletedProcess(cmd, 1, "", "operation not permitted")
        return subprocess.CompletedProcess(cmd, 0, "sandbox ready\n", "")

    monkeypatch.setattr(kernel.subprocess, "run", run)
    prefix, backend = kernel.launcher({})
    assert calls[0][:3] == ["unshare", "-rn", "--"]
    assert prefix == ["bwrap", "--unshare-net", "--bind", "/", "/", "--"]
    assert backend == "bwrap"
