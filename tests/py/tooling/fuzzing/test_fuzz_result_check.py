"""The native result checks see the original operands and returned values."""

import sys
from collections import Counter
from pathlib import Path
from types import SimpleNamespace

import pytest

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(ROOT), str(ROOT / "just")]

from just.fuzzing import fuzz
from just.fuzzing._fuzz_result_check import OPS
from just.verification import checker_gate
from just.verification.checker_mutations import CHECKERS


def test_agreeing_wrong_result_is_shrunk_independently(monkeypatch):
    before = {
        "desc": ["add", ["sym", "x"], ["int", 4]],
        "kind": "expr",
        "op": "factor",
        "arg": None,
    }
    wrong = {
        "kind": "refuted",
        "obligation": "factor-reconstruction",
        "adapter": "python",
    }
    run = {
        "case": before,
        "sympy": ["ok", "same"],
        "sympy_bela": ["ok", "same"],
        "result_check": wrong,
    }

    class Stub:
        def run(self, cid, case, sides):
            assert sides == ("sympy_bela",)
            return {"sympy_bela": ["ok", "same"], "result_check": wrong}

    monkeypatch.setattr(
        fuzz,
        "parallel",
        lambda items, fn, *a, **kw: [fn(Stub(), item) for item in items],
    )
    [finding] = fuzz.minimize_refutations(
        [run], 1, SimpleNamespace(no_minimize=False, minimize_tries=20, timeout=1)
    )
    assert finding["minimal"]["desc"] != before["desc"]
    assert finding["shrink_tries"] > 0
    assert finding["flags"] == ["result-check"]


@pytest.mark.parametrize(
    "failure",
    [
        pytest.param(None, id="all-positive"),
        pytest.param("reviewed", id="refuted"),
        pytest.param("audit", id="wrongly-verified-mutant"),
    ],
)
def test_gate_fails_on_refutation_even_with_positive_coverage(monkeypatch, failure):
    def run(self, i, case, sides):
        kind = (
            "refuted" if failure == "reviewed" and i == 0 else "proven-by-exact-check"
        )
        return {"sympy_bela": ["ok", "got"], "result_check": {"kind": kind}}

    def audit(_engine, count):
        # Model the verdicts returned by the independent checker. The real
        # mutation workload is covered in test_checker_soundness_mutations.
        mutations = {
            op: {
                name: Counter(refuted=count)
                for name in ("off-by-one", "sign-flip", "missing-term", "wrong-domain")
            }
            for op in CHECKERS
        }
        controls = {op: Counter({"proven-by-exact-check": count}) for op in CHECKERS}
        if failure == "audit":
            mutations["solve"]["off-by-one"] = Counter({"wrongly-verified": count})
        return mutations, controls, {}

    def cases(per_operation):
        # Keep positive coverage for every operation even after a refutation.
        # The producer-output test in test_fuzz_checked_grammar runs the real table.
        for op in sorted(OPS):
            for i in range(per_operation):
                yield {"op": "@" + op, "index": i}

    monkeypatch.setattr(checker_gate, "cases", cases)
    monkeypatch.setattr(checker_gate.Driver, "run", run)
    monkeypatch.setattr(checker_gate, "audit", audit)
    assert checker_gate.main(["--per-operation", "2"]) == int(failure is not None)
