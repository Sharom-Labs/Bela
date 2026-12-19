"""The benchmark wheel build must not seize a merge gate's build permit."""

from pathlib import Path
from types import SimpleNamespace

from just import slots
from just.realworld import _env
from just.runtime import _slots_build


def test_checkout_wheel_keeps_gate_permit_free_with_inherited_priority(
    tmp_path, monkeypatch
):
    for key in ("BELA_SLOTS", "BELA_SLOTS_LOCAL", _slots_build.HELD):
        monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("BELA_BUILD_PRIORITY", "1")
    monkeypatch.setenv("BELA_SLOTS_PRIORITY", "1")
    monkeypatch.setenv("BELA_WAIT_LOG", "")
    monkeypatch.setattr(slots, "DIR", tmp_path / "cpu")
    monkeypatch.setattr(slots, "TOTAL", 4)
    monkeypatch.setattr(slots, "_memory_low", lambda: False)
    monkeypatch.setattr(_slots_build, "DIR", tmp_path / "build")
    monkeypatch.setattr(_env, "_clean_commit", lambda: "benchmark commit")

    def subprocess_run(command, **kwargs):
        if command[:2] == ["uv", "build"]:
            assert not slots.priority_pending()
            # Compete as a separate priority build, with the benchmark live.
            with monkeypatch.context() as gate:
                gate.setenv("BELA_BUILD_PRIORITY", "1")
                gate.setenv("BELA_SLOTS_PRIORITY", "1")
                gate.delenv(_slots_build.HELD)
                gate.delenv("BELA_SLOTS")

                with slots.build_lock("real merge gate"):
                    assert slots.priority_pending()
            path = Path(command[command.index("--out-dir") + 1])
            (path / "benchmark.whl").write_bytes(b"test wheel")
        elif command[:2] == ["uv", "venv"]:
            Path(command[-1]).mkdir(parents=True)
        return SimpleNamespace(stdout="")

    monkeypatch.setattr(_env, "subprocess", SimpleNamespace(run=subprocess_run))
    assert _env.create(env=tmp_path / "env")["source_commit"] == "benchmark commit"
