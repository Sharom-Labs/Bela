"""Numeric pole assumptions use fresh, seeded source references.

SymPy's contradictory beta-pole facts depend on history even after clearing
its expression cache. Isolate the oracle heap rather than accepting either
answer or freezing a warmed pytest worker's result.
"""

import importlib
import inspect
import json

import pristine_python
import pytest
import sympy_bela.sympy as sympy_bela
from reference_cache import source_digest
from reference_outcome import expected_outcome


def _run(M, offset, operation):
    importlib.import_module(M.__name__ + ".core.cache").clear_cache()
    importlib.import_module(M.__name__ + ".core.random").seed(0)
    x = M.Symbol("x")
    try:
        if operation == "original_solveset":
            k = M.Symbol("k", integer=True)
            f = (M.Rational(8, 3) - M.beta(M.Rational(1, 3), -2)) ** 3
            f -= M.sqrt(M.Rational(1, 3) - (6 + k + x))
            return M.srepr(M.solveset(f, x))
        e = offset - M.beta(-1, -1)
        if operation == "square_real":
            result = (e**2).is_extended_real
        elif operation == "equation":
            c = M.Symbol("c", complex=True)
            result = M.Eq(M.sqrt(c) - e**2, 0)
        elif operation == "compare":
            result = e < 0
        elif operation == "solveset":
            result = M.solveset(e**2 - M.sqrt(x), x)
        else:
            result = getattr(e, operation)
        return M.srepr(result)
    except Exception as error:  # noqa: BLE001
        return {"error": type(error).__name__, "args": list(error.args)}


# beta evaluates to oo at these poles. A rounded oo proves neither a sign nor
# a comparison, so these stay in terms of beta where SymPy decides or raises.
UNDECIDED = {
    (-1, "compare"),
    (-1, "solveset"),
    (0, "compare"),
    (0, "solveset"),
    (1, "compare"),
    (None, "original_solveset"),
}


@pytest.fixture(scope="module")
def source_process():
    process = pristine_python.PristinePython(seed="0")
    yield process
    process.close()


@pytest.mark.parametrize(
    "offset,operation",
    [
        pytest.param(offset, operation, id=f"{offset}-{operation}")
        for offset in [-1, 0, 1]
        for operation in [
            "is_extended_real",
            "is_real",
            "square_real",
            "equation",
            "compare",
            "solveset",
        ]
    ]
    + [pytest.param(None, "original_solveset", id="original-solveset")],
)
def test_infinite_beta_sign_probe(offset, operation, source_process, sympy_reference):
    if offset is not None and operation in {"is_extended_real", "is_real", "square_real"}:
        # A genuine pole does not establish a finite real value, even after
        # a real translation or squaring the held expression.
        assert _run(sympy_bela, offset, operation) == "None"
        return
    program = (
        "import importlib,json,sympy\n"
        + inspect.getsource(_run)
        + f"\nprint(json.dumps(_run(sympy, {offset!r}, {operation!r})))\n"
    )

    def reference():
        child = source_process.run(program, timeout=20)
        assert child.returncode == 0, child.stderr
        outcome = json.loads(child.stdout)
        return (
            "ERR " + json.dumps(outcome, sort_keys=True)
            if isinstance(outcome, dict)
            else outcome
        )

    expected = expected_outcome(
        sympy_reference,
        [source_digest(pristine_python), program],
        reference,
    )
    actual = _run(sympy_bela, offset, operation)
    if (offset, operation) in UNDECIDED:
        assert isinstance(actual, str) and "beta(" in actual
        return
    if isinstance(actual, dict):
        actual = "ERR " + json.dumps(actual, sort_keys=True)
    assert actual == expected
