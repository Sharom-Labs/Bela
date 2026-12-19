"""``sympy.polys.subresultants_qq_zz`` against SymPy's."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from module_namespace import public
from sympy_bela.sympy.polys.subresultants_qq_zz import (
    modified_subresultants_pg,
    subresultants_pg,
)

P8 = "x**8 + x**6 - 3*x**4 - 3*x**3 + 8*x**2 + 2*x - 5"
Q6 = "3*x**6 + 5*x**4 - 4*x**2 - 9*x + 21"
P3, Q2 = "x**3 - 7*x + 7", "3*x**2 - 7"
P5, Q4 = "-9*x**5 - 5*x**3 - 9", "-45*x**4 - 15*x**2"
GAP = "x**5 + 2*x**3 + 1", "x**2 - 2"  # degrees differing by more than one
COMMON = "(x - 1)*(x**3 + 2*x + 5)", "(x - 1)*(x**2 + 3)"  # a common factor

PAIRS = [(P8, Q6), (P3, Q2), (P5, Q4), GAP, COMMON, ("2*x**2 + 3", "x - 4")]

FUNCS = [
    "subresultants_sylv",
    "modified_subresultants_sylv",
    "subresultants_bezout",
    "modified_subresultants_bezout",
    "sturm_pg",
    "sturm_q",
    "sturm_amv",
    "euclid_pg",
    "euclid_q",
    "euclid_amv",
    "modified_subresultants_pg",
    "subresultants_pg",
    "subresultants_amv_q",
    "subresultants_amv",
    "modified_subresultants_amv",
    "subresultants_rem",
    "subresultants_vv",
    "subresultants_vv_2",
    "res",
    "res_q",
    "res_z",
    "rem_z",
    "quo_z",
]

CASES = [f"{f}({p}, {q}, x)" for f in FUNCS for p, q in PAIRS]
CASES += [f"sylvester({p}, {q}, x, {m})" for p, q in PAIRS for m in (1, 2)] + [
    f"bezout({p}, {q}, x, '{m}')" for p, q in PAIRS for m in ("bz", "prs")
]
CASES += [
    "sylvester(x**3 - 7, 0, x)",
    "sylvester(0, x**3 - 7, x, 2)",
    "sylvester(3, 7, x)",
    "sylvester(3, 0, x, 2)",
    "sylvester(0, 0, x)",
    "bezout(3, x, x)",
    "backward_eye(4)",
    "res(3, 5, x)",
    "res_q(3, 5, x)",
    "res_z(3, 5, x)",
    "res(0, x, x)",
    "subresultants_amv(0, x**2, x)",
    "sturm_pg(3, 5, x)",
    "euclid_q(x**3 + 1, 2, x)",
    f"sturm_pg({P5}, {Q4}, x, 1)",
    f"sturm_amv({P5}, {Q4}, x, 1)",
    f"sturm_pg(-({P5}), {Q4}, x)",
    f"quo_z({P8}, -(3*x**6 + 5*y**4 - 4*x**2 - 9*x + 21), x)",
    f"rem_z({P8}, -({Q6}), x)",
    f"sign_seq(sturm_q({P3}, {Q2}, x), x)",
    "compute_sign(-3, 4), compute_sign(-3, 3), compute_sign(5, 2)",
    "process_matrix_output([x**3, x**2, x**2 - 1, 0, x, 3], x)",
    "rotate_r([1, 2, 3, 4], 1), rotate_l([1, 2, 3, 4], 1)",
]


def run(name, src):
    M = import_compat(name)
    sr = importlib.import_module(name + ".polys.subresultants_qq_zz")
    ns = public(sr)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


# PR #30331: terminate at a zero remainder, before degree/LC creates NaN.
# Exact master outputs preserve the original factorized input expressions.
COMMON_FACTOR_ADOPTIONS = {
    "modified_subresultants_pg((x - 1)*(x**3 + 2*x + 5), (x - 1)*(x**2 + 3), x)": "[(x - 1)*(x**3 + 2*x + 5), (x - 1)*(x**2 + 3), x**2 - 6*x + 5, 28 - 28*x]",
    "subresultants_pg((x - 1)*(x**3 + 2*x + 5), (x - 1)*(x**2 + 3), x)": "[(x - 1)*(x**3 + 2*x + 5), (x - 1)*(x**2 + 3), -x**2 + 6*x - 5, 28*x - 28]",
}


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    expected = run("sympy", src)
    if src in COMMON_FACTOR_ADOPTIONS:
        assert expected == ("error", "TypeError")
        expected = COMMON_FACTOR_ADOPTIONS[src]
    assert run("sympy_bela", src) == expected


AMV_CASES = [
    ("x", "0"),
    ("0", "x"),
    ("0", "0"),
    ("0", "Integer(0)"),
    ("Integer(0)", "0"),
    ("2", "3"),
    ("1000", "2000"),
    ("1", "x"),
    ("x", "1"),
    ("x*x+1", "x+1"),
    ("x+1", "x*x+1"),
]


def amv_run(module, first, second):
    function = importlib.import_module(
        module.__name__ + ".polys.subresultants_qq_zz"
    ).subresultants_amv
    x = module.Symbol("x")
    scope = {"x": x, "Integer": module.Integer}
    result = function(eval(first, scope), eval(second, scope), x)
    return [(str(value), type(value).__name__) for value in result]


@pytest.mark.parametrize(("first", "second"), AMV_CASES)
def test_amv_preserves_input_kinds(first, second):
    assert amv_run(sympy_bela, first, second) == amv_run(sympy, first, second)


# #30331: stop before taking the degree/LC of a zero remainder.
@pytest.mark.parametrize(
    ("p", "q"),
    [
        ("4*x**3 + 3*x**2 + x + 2", "x + 1"),
        ("4*x**3 + 3*x**2 + x + 2", "2*x + 2"),
        ("x**3 - x", "x**2 - x"),
        ("x**4 - 1", "x**2 - 1"),
    ],
)
def test_first_remainder_is_zero(p, q):
    x = sympy_bela.symbols("x")
    ns = {"x": x}
    p, q = eval(p, ns), eval(q, ns)
    assert subresultants_pg(p, q, x) == [p, q]
    assert modified_subresultants_pg(p, q, x) == [p, q]


def test_later_remainder_is_zero():
    x = sympy_bela.symbols("x")
    p = x**3 + 2 * x**2 + x + 2
    q = x**2 + 3 * x + 2
    # Modified and standard PG sequences deliberately differ in their sign
    # correction.
    assert subresultants_pg(p, q, x) == [p, q, 2 * x + 4]
    assert modified_subresultants_pg(p, q, x) == [p, q, -2 * x - 4]
