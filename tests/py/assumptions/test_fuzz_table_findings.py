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
    # Composite predicates are decomposed without the known facts too.
    ("satask", [E("Q.integer(S.Half)")], {"use_known_facts": False}),
    ("satask", [E("Q.nonzero(S.Half)")], {"use_known_facts": False}),
    ("satask", [E("Q.real(x)"), E("Q.positive(x)")], {"use_known_facts": False}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs):
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)


@pytest.mark.parametrize(
    "src",
    [
        # refine_im expands im(...) into an expression containing it again:
        # SymPy recurses until RecursionError.
        "refine_im(im(besseli(x, -1)), Q.real(x))",
        "refine(im((-1)**x*besseli(x, 1)), Q.real(x))",
    ],
)
def test_refine_cycle_ends(src):
    from sympy_bela.sympy.assumptions.refine import refine_im

    ns = vars(sympy_bela) | {"refine_im": refine_im, "x": sympy_bela.Symbol("x")}
    refined = eval(src, ns)  # The two fixed regression inputs above.
    value = eval(src.split("(", 1)[1].rsplit(", Q", 1)[0], ns)
    point = {ns["x"]: sympy_bela.Rational(3, 2)}
    assert abs(sympy_bela.N(refined.subs(point) - value.subs(point))) < 1e-12


def test_refine_cycle_ends_after_a_user_handler_is_registered():
    class Marked(sympy_bela.Predicate):
        name = "marked"

    Marked.register(sympy_bela.Symbol)(lambda expr, assumptions: None)
    x, y = sympy_bela.symbols("x y")
    e = sympy_bela.im(x**y)
    assert sympy_bela.refine(e, sympy_bela.Q.real(x) & sympy_bela.Q.positive(y)) == e


@pytest.mark.parametrize(
    "op,args",
    [
        # refine_Pow reads expr.base and expr.exp: exp(x) has both (was an
        # IndexError), other classes raise AttributeError.
        ("refine_Pow", ["E ** x", "Q.even(x)"]),
        ("refine_Pow", ["exp(2*x)", "Q.real(x)"]),
        ("refine_Pow", ["1", "0"]),
        ("refine_Pow", ["-I", "Q.even(x)"]),
        # `y, x = expr.args` (was an IndexError).
        ("refine_atan2", ["I", "0"]),
        ("refine_atan2", ["x + y + z", "Q.positive(x)"]),
        # args[0] in SymPy's order.
        ("refine_sign", ["E / sign(x)", "Q.positive(x)"]),
        # MatrixElement(matrix, j, i) checks the swapped indices.
        (
            "refine_matrixelement",
            [
                "MatrixElement(MatrixSymbol('X', 3, 3), 3, 0)",
                "Q.symmetric(MatrixSymbol('X', 3, 3))",
            ],
        ),
        (
            "refine_matrixelement",
            [
                "MatrixElement(MatrixSymbol('X', 3, 3), 2, nan)",
                "Q.symmetric(MatrixSymbol('X', 3, 3))",
            ],
        ),
        (
            "refine_matrixelement",
            [
                "MatrixElement(MatrixSymbol('X', 3, 3), 2, 0)",
                "Q.symmetric(MatrixSymbol('X', 3, 3))",
            ],
        ),
    ],
)
def test_pass8_refine_handlers(op, args):
    argv = [E(a) for a in args]
    assert call(sympy_bela, op, argv, {}) == call(sympy, op, argv, {})


@pytest.mark.parametrize(
    "pred",
    [
        "extended_real",
        "extended_nonnegative",
        "extended_nonpositive",
        "extended_negative",
    ],
)
def test_pass9_abs_extended_facts(pred):
    # |z| is extended-nonnegative for every z (|oo| = oo): SymPy 1.14's
    # True for Q.extended_real(Abs(x)) (was None), with the finite-norm
    # policy (docs/notes/assumptions-27492.md) unchanged.
    def outcome(lib):
        x = lib.Symbol("x")
        return lib.ask(getattr(lib.Q, pred)(lib.Abs(x)))

    assert outcome(sympy_bela) == outcome(sympy)
