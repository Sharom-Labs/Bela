"""The real-world runner's confinement and classification.

The sandbox tests execute a probe under the same profile as untrusted
notebooks: network calls and writes outside the per-item temp dir must fail,
and a runaway item must be killed at its time or memory limit.
"""

import json
import shutil
import sys
import time
from pathlib import Path
from types import SimpleNamespace

import pytest

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

from just.realworld import _compare, _heavy, _programs, _sandbox, _sources
from just.realworld import _run as _runner

needs_sandbox = pytest.mark.skipif(
    _sandbox.available() is None, reason="no sandbox-exec or bwrap on this machine"
)


@pytest.fixture(scope="module")
def interp():
    # The self-test also proves sympy and sympy_bela still import in the box, so
    # it needs an interpreter that has both: this one, or the real-world env.
    import importlib.util

    from just.realworld import _env

    if importlib.util.find_spec("sympy_bela") and importlib.util.find_spec("sympy"):
        return _sandbox.Interpreter.probe(Path(sys.executable))
    if _env.python().exists():
        return _sandbox.Interpreter.probe(_env.python())
    pytest.skip("no interpreter with sympy and sympy_bela (just realworld env)")


@pytest.mark.slow
@needs_sandbox
def test_network_and_writes_outside_the_box_fail(interp):
    results = _sandbox.selftest(interp)  # raises on any escape
    for probe in ("network_tcp", "network_udp", "network_dns", "write_outside_box", "write_home"):
        assert results[probe].startswith("denied"), (probe, results)


def _run(interp, code, **limits):
    with _sandbox.Box() as box:
        Path(box, "item.py").write_text(code, encoding="utf-8")
        return _sandbox.launch(interp, box, ["item.py"], **limits)


@pytest.mark.slow
@needs_sandbox
def test_runaway_item_is_killed_at_its_timeout(interp):
    started = time.monotonic()
    got = _run(interp, "while True:\n    pass\n", timeout=1.5, memory_bytes=4 << 30)
    assert got.status == "timeout"
    assert time.monotonic() - started < 15


@pytest.mark.slow
@pytest.mark.skipif(sys.platform != "darwin", reason="footprint polling is the macOS limit")
@needs_sandbox
def test_memory_hog_is_killed_at_its_limit(interp):
    code = "import time\nb = bytearray(1536 << 20)\nb[::4096] = b'x' * len(b[::4096])\ntime.sleep(30)\n"
    got = _run(interp, code, timeout=60, memory_bytes=512 << 20)
    assert got.status == "memory"


@pytest.mark.slow
@pytest.mark.skipif(sys.platform != "darwin", reason="requires retired-instruction counters")
@needs_sandbox
@pytest.mark.parametrize("engine", ["sympy", "sympy_bela"])
def test_module_import_statements_are_not_cas_work(interp, tmp_path, engine):
    runner = _runner.Runner(
        SimpleNamespace(timeout=30, keep_boxes=False, memory_gb=4),
        interp, {}, tmp_path, tmp_path, None, print,
    )
    imports = (
        "from __future__ import annotations\n"
        "from sympy import *\n"
        "if True:\n    import sympy as s\n    from sympy import Integer as integer\n"
        "try:\n    from sympy import a_name_that_does_not_exist\nexcept ImportError:\n    pass\n"
    )
    item = {"cells": [imports, "assert integer(1) == S.One == s.S.One"], "numpy": False}
    run = runner.process(item, engine)
    cells = [event for event in run["events"] if event["event"] == "cell"]
    assert run["returncode"] == 0 and len(cells) == 2, run
    assert all(not cell["error"] for cell in cells)
    metrics = _runner.metrics(run)
    assert 0 < metrics["cas"]["instructions"] < 1_000_000, metrics


def test_notebook_magics_become_plain_python():
    code, _ = _programs.transform("%matplotlib inline\nx = 1\n!pip install foo\n%time y = x + 1\nfiles = !ls")
    assert code.splitlines() == ["pass", "x = 1", "pass", "y = x + 1", "files = []"]
    assert _programs.transform("%%latex\n$x$")[0] is None
    assert _programs.transform("%%timeit\nz = 2")[0].strip() == "z = 2"


def test_python2_notebooks_are_unrunnable_and_bad_cells_are_dropped():
    assert _programs.build(["import sympy", "print 'hi'"]) == {"skip": "Python 2"}
    built = _programs.build(["import sympy", "x = (", "y = 1"])
    assert built["cells"] == ["import sympy", "y = 1"] and built["dropped_cells"] == 1


def test_stackoverflow_doctest_blocks_keep_only_the_code():
    block = "&gt;&gt;&gt; from sympy import *\n&gt;&gt;&gt; x = Symbol('x')\n&gt;&gt;&gt; x + x\n2*x"
    assert _sources.snippet(block) == "from sympy import *\nx = Symbol('x')\nx + x"


def test_a_killed_cell_is_heavy_with_the_rest_of_the_limit(tmp_path):
    def run(engine, status, walls, running, done):
        return {"id": "i", "source": "stack", "engine": engine, "repeat": 0, "attempt": 0,
                "status": status, "completed": done, "timeout_s": 60, "running_cell": running,
                "cell_wall_ns": walls, "cell_instructions": [1] * len(walls),
                "startup": {"wall_ns": 0}, "program": {"wall_ns": sum(walls) if done else None,
                                                     "instructions": 1 if done else None}}
    runs = [run("sympy", "timeout", [10**9], 1, False), run("sympy_bela", "exited", [10**9, 2 * 10**9], None, True)]
    heavy = _heavy.build(runs, {"i": {"cells": ["a = 1", "solve(eq)"]}}, tmp_path)
    cell = next(e for e in heavy if e["cell"] == 1)
    assert cell["sympy_killed"] and cell["sympy_s"] == 59 and cell["calls"] == ["solve"]


def _run_record(*cells, done=True):
    events = [{"event": "cell", "index": i, **c} for i, c in enumerate(cells)]
    return {"status": "exited", "returncode": 0, "events": events + ([{"event": "done"}] if done else [])}


def _cell(values=(), error=None, stdout=""):
    return {"stdout": stdout, "values": [{"repr": v} for v in values], "displays": [], "error": error}


def test_first_unproven_divergence_decides_the_class():
    ref = _run_record(_cell(["x + 1"]), _cell(["2"]))
    assert _compare.classify(ref, ref, ref, {})["class"] == "identical"
    printed = _run_record(_cell(["1 + x"]), _cell(["2"]))
    assert _compare.classify(ref, printed, ref, {"0:values:0": "exact"})["class"] == "equivalent"
    assert _compare.classify(ref, printed, ref, {"0:values:0": "unknown"})["class"] == "different"
    broken = _run_record(_cell(["x + 1"]), _cell(error={"type": "TypeError", "message": "m", "line": 1}))
    assert _compare.classify(ref, broken, ref, {})["class"] == "bela-error"
    killed = {"status": "timeout", "returncode": -9, "events": ref["events"][:1]}
    assert _compare.classify(ref, killed, ref, {})["class"] == "bela-error"
    both = {"status": "timeout", "returncode": -9, "events": ref["events"][:2]}
    assert _compare.classify(both, both, both, {})["class"] == "both-fail"


@pytest.mark.parametrize(
    ("kind", "message", "same_error"),
    [
        ("AttributeError", "module 'sympy_bela.stats' has no attribute 'distribution'", True),
        ("AttributeError", "module 'sympy_bela.sympy.stats' has no attribute 'distribution'", True),
        ("AttributeError", "module 'sympy_bela.stats' has no attribute 'density'", False),
        ("TypeError", "expected an expression", False),
    ],
)
def test_both_raising_is_not_a_wrong_answer(kind, message, same_error):
    ref_error = {"type": "AttributeError", "message": "module 'sympy.stats' has no attribute 'distribution'"}
    cand_error = {"type": kind, "message": message}
    ref = _run_record(_cell(error=ref_error))
    cand = _run_record(_cell(error=cand_error))
    got = _compare.classify(ref, cand, ref, {})
    assert got["class"] == "both-fail"
    assert got["detail"] == {"sympy": ref_error, "sympy_bela": cand_error, "same_error": same_error}


def test_an_already_matching_error_does_not_hide_a_later_wrong_output():
    failure = _cell(error={"type": "AttributeError", "message": "missing attribute"})
    ref = _run_record(failure, _cell(["1"]))
    cand = _run_record(failure, _cell(["2"]))
    assert _compare.classify(ref, ref, ref, {})["class"] == "both-fail"
    got = _compare.classify(ref, cand, ref, {})
    assert (got["class"], got["cell"]) == ("different", 1)


@pytest.mark.parametrize(("printed", "expected"), [("", "no-output"), ("24\n", "different")])
def test_session_banner_is_not_a_printed_answer(printed, expected):
    ref_banner = (
        "Python console for SymPy 1.14.0 (Python 3.14.3-64-bit) (ground types: flint)\n"
        "\nThese commands were executed:\n>>> from sympy import *\n\n"
        "Documentation can be found at https://docs.sympy.org/1.14.0/\n\n"
    )
    cand_banner = (
        "IPython console for SymPy 0.1.0 (Python 3.14.3-64-bit) (ground types: python)\n"
        "\nThese commands were executed:\n>>> from sympy_bela.sympy import *\n\n"
        "Documentation can be found at https://docs.sympy.org/0.1.0/\n\n"
    )
    ref = _run_record(_cell(stdout=ref_banner + ("42\n" if printed else ">>> ")))
    cand = _run_record(_cell(stdout=cand_banner + (printed or ">>> ")))
    assert _compare.classify(ref, cand, ref, {})["class"] == expected


@pytest.mark.parametrize(
    ("left", "right", "expected"),
    [
        ("SymPy version: 1.14.0\n", "bela version: 0.1.0\n", "no-output"),
        ("1.14\n", "0.1\n", "different"),
    ],
)
def test_only_labeled_version_text_is_metadata(left, right, expected):
    ref = _run_record(_cell(stdout=left))
    cand = _run_record(_cell(stdout=right))
    assert _compare.classify(ref, cand, ref, {})["class"] == expected


def test_cells_that_differ_between_sympy_runs_are_not_differences():
    ref = _run_record(_cell(["0.123"]), _cell(["2"]))
    ref2 = _run_record(_cell(["0.456"]), _cell(["2"]))
    cand = _run_record(_cell(["0.789"]), _cell(["2"]))
    got = _compare.classify(ref, cand, ref2, {})
    assert got["class"] == "identical" and got["nondeterministic_cells"] == 1


def test_missing_third_party_module_skips_only_a_mostly_broken_item():
    err = {"type": "ModuleNotFoundError", "message": "No module named 'pandas'", "line": 1, "module": "pandas"}
    ref = _run_record(_cell(error=err))
    got = _compare.classify(ref, ref, ref, {})
    assert got["class"] == "skipped" and got["reason"] == "missing dependency: pandas"
    mostly_fine = _run_record(_cell(error=err), _cell(["1"]), _cell(["2"]))
    got = _compare.classify(mostly_fine, mostly_fine, mostly_fine, {})
    assert got["class"] == "identical" and got["partial"] == ["missing dependency: pandas"]


def test_old_assign_only_reference_is_not_evidence_of_agreement():
    ref = _run_record(_cell())
    cand = _run_record({**_cell(), "bound": {"answer": {"repr": "Integer(3)"}}})
    got = _compare.classify(ref, cand, None, {})
    assert got["class"] == "no-output" and got["compared_values"] == 0


@pytest.mark.slow
@needs_sandbox
def test_assign_only_program_compares_results_and_rebindings(interp):
    # An imported singleton and a local inside a function are not outputs.
    # Compare two runs with the same answer and one with a planted wrong one.
    def run(answer):
        cells = [
            "from sympy import Integer, pi\ndef f():\n    hidden = Integer(99)",
            "answer = [Integer(3)]",
            f"answer = [Integer({answer})]",
        ]
        with _sandbox.Box() as box:
            program = {"cells": cells, "cas_attribution": False}
            Path(box, "program.json").write_text(json.dumps(program), encoding="utf-8")
            for source in ("just/realworld/_child.py", "just/benchmarks/speed_counters.py"):
                shutil.copy2(ROOT / source, box)
            got = _sandbox.launch(interp, box, ["_child.py", "sympy_bela", "program.json", "{}"], timeout=8, memory_bytes=4 << 30)
        return {"status": got.status, "returncode": got.returncode, "events": got.events}

    ref, same, wrong = run(3), run(3), run(4)
    agreed = _compare.classify(ref, same, None, {})
    assert agreed["class"] == "identical" and agreed["compared_values"] == 2
    assert _compare.pending_pairs(ref, wrong, None) == [("2:bound:answer", "[3]", "[4]")]
    got = _compare.classify(ref, wrong, None, {"2:bound:answer": "refuted"})
    assert got["class"] == "different" and got["refuted"]


def test_truncated_prefix_is_not_equivalence_evidence():
    left = _run_record({**_cell(), "bound": {"answer": {"repr": "[1, 2,", "repr_sha256": "a"}}})
    right = _run_record({**_cell(), "bound": {"answer": {"repr": "[1, 2,", "repr_sha256": "b"}}})
    assert _compare.pending_pairs(left, right, None) == []
    assert _compare.classify(left, right, None, {})["class"] == "different"


@pytest.mark.parametrize("error_name, expected", [("TypeError", "unverified-error"), ("NameError", "corpus-error")])
def test_error_after_reference_stopped_does_not_erase_completed_cells(error_name, expected):
    prefix = _cell(["1"])
    ref = {**_run_record(prefix, done=False), "status": "timeout"}
    cand = _run_record(prefix, _cell(["2"]), _cell(error={"type": error_name, "message": "bad operand"}))
    verdict = _compare.classify(ref, cand, None, {})
    assert (verdict["class"], verdict["cell"]) == (expected, 2)
    assert verdict["sympy_completed_cells"] == [0]
    assert verdict["bela_completed_cells"] == [0, 1]


def test_post_drops_quoted_output_but_keeps_bound_bare_expressions():
    prefix = ["import sympy as s\nx = s.Symbol('x')", "s.gamma(x)"]
    quoted = "gamma(x)*hyper((1,), (2,), -x)"
    assert _programs.build(prefix + [quoted], post=True)["cells"] == prefix
    assert _programs.build(prefix + [quoted])["cells"] == prefix + [quoted]  # real notebook cell
    star = ["from sympy import *", "gamma(x)", "x = Symbol('x')"]
    assert _programs.build(star, post=True)["cells"] == star
