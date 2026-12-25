"""A real-world checkout build records its origin and is offline by default."""

import hashlib
from pathlib import Path
from types import SimpleNamespace

import pytest

from just import slots
from just.realworld import _env


@pytest.mark.parametrize("allow_internet", [False, True])
def test_checkout_wheel_records_provenance(tmp_path, monkeypatch, allow_internet):
    monkeypatch.setattr(slots, "TOTAL", 4)
    monkeypatch.setattr(_env, "_clean_commit", lambda: "benchmark commit")
    monkeypatch.delenv("CARGO_NET_OFFLINE", raising=False)
    commands = []

    def subprocess_run(command, **kwargs):
        commands.append(command[:3])
        if command[:3] != ["uv", "pip", "freeze"]:
            assert ("--offline" in command) is not allow_internet
        if command[:2] == ["uv", "build"]:
            env = kwargs["env"]
            assert env["CARGO_BUILD_JOBS"] == "2"
            assert (env.get("CARGO_NET_OFFLINE") == "true") is not allow_internet
            path = Path(command[command.index("--out-dir") + 1])
            (path / "benchmark.whl").write_bytes(b"test wheel")
        elif command[:2] == ["uv", "venv"]:
            Path(command[-1]).mkdir(parents=True)
        return SimpleNamespace(stdout="sympy-bela==0.1.0\n")

    monkeypatch.setattr(_env, "subprocess", SimpleNamespace(run=subprocess_run))
    env = tmp_path / "env"
    metadata = _env.create(env=env, allow_internet=allow_internet)
    assert _env.record(_env.python(env)) == metadata
    assert metadata["source_commit"] == "benchmark commit"
    assert metadata["wheel_sha256"] == hashlib.sha256(b"test wheel").hexdigest()
    assert metadata["packages"] == ["sympy-bela==0.1.0"]
    assert commands == [
        ["uv", "build", "--wheel"],
        ["uv", "venv", "--clear"],
        ["uv", "pip", "install"],
        ["uv", "pip", "freeze"],
    ]
