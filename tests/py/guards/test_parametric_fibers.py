"""Exact conditional fibers of parametric families (audits 18-20): every
audit-19 decline replayed against the unchanged exact fiber oracle, the
families audit 19 fixed, and the families audit 18 affected."""

from queue import Empty
from time import monotonic

import pytest
import sympy_bela.sympy as s

from just.fuzzing.audit18_hunt.run import compare, construct
from just.fuzzing.audit19_hunt.run import adapt, generate
from just.fuzzing.hunt_guard.replay import Worker

RECOVERED = {
    "rational_int",
    "log_int",
    "linear_set",
    "decay",
    "power_limit",
    "telescoping",
    "product",
}
RETAINED = {"geometric"}
# `solve` gives the generic root; its condition is there on request.
GENERIC = {"linear_list"}


@pytest.fixture(scope="module", params=("native", "dialect"))
def producer(request):
    worker = Worker("audit19", request.param, 30)

    def run(case):
        nonlocal worker
        try:
            return worker.replay({"case": case}, monotonic() + 20)
        except Empty:
            # The late answer would be taken for that of the next case.
            worker.close()
            worker = Worker("audit19", request.param, 30)
            return worker.replay({"case": case}, monotonic() + 60)

    try:
        yield request.param, run
    finally:
        worker.close()


@pytest.mark.parametrize(
    "case",
    [c for c in generate() if c["model"] in RECOVERED | RETAINED | GENERIC],
    ids=lambda c: f"{c['model']}-{c['h']}-{c['d']}",
)
def test_guarded_fibers(producer, case):
    _, run = producer
    observation = run(case)
    if case["model"] in GENERIC:
        assert observation["status"] == "correct-generic-only", observation
        wrong = [f for f in observation["failures"] if f["regular"]]
        assert not wrong, observation
        return
    expected = "correct-with-conditions" if case["model"] in RECOVERED else "declined"
    assert observation["status"] == expected, observation
    assert not observation.get("failures"), observation


# Audit-19 fixes not already replayed by test_guarded_fibers.
FIXED = {
    "exp_finite": "correct-with-conditions",
    "exp_infinite": "correct-with-conditions",
    "power": "correct-with-conditions",
    "trig": "correct-with-conditions",
}


@pytest.mark.parametrize(
    "case",
    [c for c in generate() if c["model"] in FIXED],
    ids=lambda c: f"{c['model']}-{c['h']}-{c['d']}",
)
def test_fixed_fibers(case):
    run, _ = adapt("native")
    report = run(case)
    assert report["status"] == FIXED[case["model"]], report
    assert not report.get("failures"), report


@pytest.mark.parametrize(
    "model", ["laplace", "moment", "finiteexp", "affine", "homogeneous", "solve"]
)
@pytest.mark.parametrize("offset", [0, 1, -2])
def test_fibers(model, offset):
    case = {"model": model, "offset": offset}
    a, call = construct(s, case)
    if model == "solve":
        coefficient = a + offset
        assert call() == [1 / coefficient]
    else:
        result = call()
        if model in {"affine", "homogeneous"}:
            x = s.Symbol("x")
            f = (a + offset) * x - int(model == "affine")
            assert result == s.ConditionSet(x, s.Eq(f, 0), s.S.Complexes)
        else:
            report = compare(s, case, a, result)
            assert report["status"] == "correct-with-conditions", report
