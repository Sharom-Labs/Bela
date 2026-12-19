"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_case_types import E

from just.capi.gen_capi_native_tests import call

CASES = [
    ("Range.__bool__", [E("Range(3)")], {}),
    ("Range.__bool__", [E("Range(0)")], {}),
    ("imageset", [E("Lambda((x, y), x + y)"), E("FiniteSet(1, 2)")], {}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs):
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)


@pytest.mark.parametrize(
    "op,arg",
    [
        # The named class's body reads `self.lamda` / `self.start` first:
        # AttributeError naming that attribute, in Python and C alike.
        ("ImageSet.doit", "sqrt(2)"),
        ("ImageSet.doit", "x"),
        ("Range.__bool__", "S(0)"),
        ("Range.__bool__", "x + 1"),
        # A Symbol lacks __bool__'s Range attributes (was a panic in C).
        ("Range.__bool__", "x"),
    ],
)
def test_pass8_set_methods_on_another_receiver(op, arg):
    def owner_call(lib):
        owner, method = op.split(".")
        x = lib.Symbol("x")
        receiver = eval(arg, vars(lib) | {"x": x})
        try:
            return repr(getattr(getattr(lib, owner), method)(receiver))
        except Exception as e:  # noqa: BLE001 - the exception type is the contract
            return type(e).__name__, str(e)

    assert owner_call(sympy_bela) == owner_call(sympy)


@pytest.mark.parametrize(
    "op,args",
    [
        # Complement.reduce: `B == S.UniversalSet or A.is_subset(B)`; a
        # non-set A lacks is_subset, is_subset rejects a non-set B.
        ("Complement.reduce", ["-1", "1"]),
        ("Complement.reduce", ["-1", "S.UniversalSet"]),
        ("Complement.reduce", ["Interval(0, 2)", "z"]),
        # SymmetricDifference.reduce: B._symmetric_difference(A).
        ("SymmetricDifference.reduce", ["FiniteSet(1, 2)", "E"]),
        ("SymmetricDifference.reduce", ["1", "FiniteSet(2, 3)"]),
        ("SymmetricDifference.reduce", ["1", "EmptySet"]),
        # Attributes only sets have.
        ("normalize_theta_set", ["E"]),
        ("ComplexRegion.from_real", ["K('ComplexRegion')", "0"]),
        (
            "Complement.as_relational",
            ["Complement(nan, FiniteSet(1), evaluate=False)", "x"],
        ),
        (
            "SymmetricDifference.as_relational",
            ["SymmetricDifference(nan, FiniteSet(1), evaluate=False)", "x"],
        ),
        (
            "Intersection.as_relational",
            ["Intersection(sqrt(2), FiniteSet(1, x), evaluate=False)", "x"],
        ),
    ],
)
def test_pass8_set_operations_on_non_sets(op, args):
    from _native_case_types import K

    def arg(a):
        return K(a[3:-2]) if a.startswith("K('") else E(a)

    argv = [arg(a) for a in args]
    assert call(sympy_bela, op, argv, {}) == call(sympy, op, argv, {})


def _p11_outcome(lib, src):
    x = lib.Symbol("x")
    try:
        r = eval(src, vars(lib) | {"x": x})
    except Exception as e:  # noqa: BLE001 - the exception type is the contract
        return type(e).__name__, str(e)
    return "ok", lib.srepr(r) if isinstance(r, lib.Basic) else repr(r)


@pytest.mark.parametrize(
    "src",
    [
        # A Python int or float variable: `x <= b` is the reflected
        # `b >= x` (`int.__le__` is NotImplemented).
        "Range(0, 5, 2*x).as_relational(1)",
        "Range(0, 5, 2*x).as_relational(1.5)",
        "Range(0, 10, 2).as_relational(3)",
        "Range(0, oo, 3).as_relational(2)",
        "Range(-oo, 0, 3).as_relational(-2)",
        "Range(2, 3).as_relational(7)",
        "Range(0, 5, 2*x).as_relational(x)",
    ],
)
def test_pass11_range_as_relational_of_a_python_number(src):
    assert _p11_outcome(sympy_bela, src) == _p11_outcome(sympy, src)
