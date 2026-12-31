"""Shared harness for the noncommutative tests (``test_noncommutative*.py``).

Each case is a source string evaluated over SymPy and over bela in the
same namespace (noncommutative symbols ``A B C``, a hermitian ``X``, an
antihermitian ``Y``, commutative ``x y z``, functions ``F`` and the
noncommutative ``G``, wilds ``W`` and the noncommutative ``U V``). Results
compare by ``srepr`` and ``str``, recursively inside containers; an error
compares by its type and message.
"""

import hashlib
from pathlib import Path

import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions
from inequality_display import display_expected
from relational_display import assert_relational_display

NC_ADOPTIONS = {
    **load_adoptions("nc_derivative_adoptions.json"),
    **load_adoptions("nc_matrix_adoptions.json"),
    **load_adoptions("nc_simplification_adoptions.json"),
}


def namespace(m):
    d = {}
    exec(f"from {m.__name__} import *", d)  # noqa: S102
    d["A"], d["B"], d["C"] = m.symbols("A B C", commutative=False)
    d["X"] = m.Symbol("X", commutative=False, hermitian=True)
    d["Y"] = m.Symbol("Y", commutative=False, antihermitian=True)
    d["x"], d["y"], d["z"] = m.symbols("x y z")
    d["n"] = m.Symbol("n", integer=True)
    d["p"] = m.Symbol("p", positive=True)
    d["F"] = m.Function("F")
    d["G"] = m.Function("G", commutative=False)
    d["W"] = m.Wild("W")
    d["U"], d["V"] = m.symbols("U V", cls=m.Wild, commutative=False)
    d["S"] = m.S
    return d


NS = {sympy: namespace(sympy), sympy_bela: namespace(sympy_bela)}


def show(m, v):
    if isinstance(v, (list, tuple)):
        return type(v).__name__ + "(" + ", ".join(show(m, a) for a in v) + ")"
    if isinstance(v, dict):
        items = sorted(show(m, k) + ": " + show(m, w) for k, w in v.items())
        return "{" + ", ".join(items) + "}"
    if isinstance(v, (set, frozenset)):
        return "{" + ", ".join(sorted(show(m, a) for a in v)) + "}"
    if isinstance(v, m.Basic):
        return m.srepr(v) + " | " + str(v)
    return repr(v)


def run(m, case, *, reference=False):
    try:
        return show(m, eval(case, NS[m]))
    except Exception as e:  # noqa: BLE001
        prefix = "ERR " if reference else ""
        return f"{prefix}{type(e).__name__}: {e}"


def check(case, sympy_reference=None):
    if sympy_reference is None:
        expected = adopted_expected(NC_ADOPTIONS, case, run(sympy, case))
        assert_relational_display(
            run(sympy_bela, case), display_expected(__name__, expected)
        )
        return
    # This shared helper is outside the requesting module's source identity.
    key = [case, hashlib.sha256(Path(__file__).read_bytes()).hexdigest()]
    got = sympy_reference.measure("sympy_bela", key, lambda: run(sympy_bela, case))
    expected = sympy_reference.expected(key, lambda: run(sympy, case, reference=True))
    # Unexpected reference errors still compare by the original type/message,
    # but the ERR marker keeps them out of the persistent reference cache.
    expected = adopted_expected(NC_ADOPTIONS, case, expected.removeprefix("ERR "))
    assert_relational_display(got, display_expected(__name__, expected))


def check_unsupported(case):
    """bela doesn't port this and says so, rather than answer otherwise."""
    try:
        eval(case, NS[sympy_bela])
    except NotImplementedError:
        return
    raise AssertionError(f"{case} did not raise NotImplementedError")
