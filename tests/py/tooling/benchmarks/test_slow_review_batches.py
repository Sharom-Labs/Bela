"""Fast-test batches retain completed measurements through worker restarts."""

import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "just/slow_review"))

import _test_batches


@pytest.mark.slow
@pytest.mark.parametrize("memory", [False, True])
def test_interruptions_restart_at_the_next_unmeasured_test(
    tmp_path, monkeypatch, memory
):
    if memory and sys.platform not in ("darwin", "linux"):
        pytest.skip("the worker sampler supports macOS and Linux")
    worker = tmp_path / "_test_batch_worker.py"
    trace = tmp_path / "executed.txt"
    worker.write_text(
        f"""\
import json, os, sys, time
from pathlib import Path
_, _, names, journal = sys.argv[1:]
with open(journal, 'a', encoding='utf-8', buffering=1) as stream:
    def emit(**event):
        print(json.dumps(event), file=stream, flush=True)
    emit(event='ready')
    for name in json.loads(Path(names).read_text()):
        with open({str(trace)!r}, 'a', encoding='utf-8') as executed:
            print(name, file=executed)
        if name == 'crash':
            os._exit(7)
        if name == 'hang':
            time.sleep(60)
        if name == 'memory':
            allocation = bytearray(b'x') * (96 << 20)
            time.sleep(60)
        emit(event='result', name=name, status='passed')
""",
        encoding="utf-8",
    )
    monkeypatch.setattr(_test_batches, "HERE", tmp_path)
    interruption = "memory" if memory else "hang"
    names = ["first", "crash", "second", interruption, "last"]
    got = list(
        _test_batches.measure(
            sys.executable,
            "sympy_bela",
            "test_example.py",
            names,
            timeout=3 if memory else 0.3,
            memory_bytes=64 << 20,
        )
    )
    assert [row["id"].split("::")[-1] for row in got] == names
    assert [row["status"] for row in got] == [
        "passed",
        "crash",
        "passed",
        "memory" if memory else "timeout",
        "passed",
    ]
    if memory:
        assert got[3]["kill_sample_bytes"] > got[3]["memory_limit_bytes"]
        assert "window_peak_growth_bytes" not in got[3]
    assert got[1]["returncode"] == 7
    assert trace.read_text(encoding="utf-8").splitlines() == names
