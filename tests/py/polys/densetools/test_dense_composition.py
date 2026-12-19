"""dup_compose / dmp_compose observe raw ranks and preserve lazy source returns."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    ("[[1],[1],[]]", "[[1],[-1]]", 3),
    ("[[1],[1]]", "[[1]]", 3),
    ("[[1],[1]]", "[[1]]", 2),
    ("[[1]]", "99", 1),
    ("[[1]]", "99", 2),
    ("[[]]", "99", 1),
    ("[[]]", "99", 2),
    ("[]", "[]", 1),
    ("[]", "[]", 2),
    ("[[[]]]", "None", 2),
    ("[[[0]]]", "None", 2),
    ("[[[1]]]", "None", 2),
    ("[[[1]],[[1]]]", "[[1]]", 2),
    ("[[1],[2]]", "[[1],[-1]]", 1),
    ("[[1,0],[2,3]]", "[[1],[1,0]]", 1),
    ("[[True,2],[3]]", "[[1],[-1]]", 1),
    ("[[K(1),K(0)],[K(2),K(3)]]", "[[K(1)],[K(1),K(0)]]", 1),
    ("((1,),)", "None", 1),
    ("((1,),(2,))", "((1,),(-1,))", 1),
    ("[1,2,3]", "[1,-1]", 0),
    ("[True,2,3]", "[1,-1]", 0),
    ("[K(1),K(2),K(3)]", "[K(1),K(-1)]", 0),
    ("[[1]]", "[2]", 0),
    ("[[1],[2]]", "[2]", 0),
    ("[[1],[2]]", "[3]", 0),
    ("[1]", "None", 0),
    ("[]", "None", 0),
    ("[]", "[1,2]", 0),
    ("(1,2)", "(1,2)", 0),
    ("(1,)", "(1,2)", 0),
    ("[0]", "[]", 0),
    ("[1,2]", "[]", 0),
    ("[1,2]", "[0]", 0),
    ("[1,2]", "[2]", 0),
    ("0", "[1,2]", 0),
    ("0", "[]", 0),
    ("1", "[]", 0),
    ("None", "[1,2]", 0),
    ("[[1],[1],[]]", "[[1],[-1]]", -2),
    ("[[]]", "None", -2),
    ("[]", "[]", -2),
    ("[[1]]", "99", -2),
]


def normalize(value):
    if isinstance(value, (list, tuple)):
        return type(value).__name__, [normalize(item) for item in value]
    return type(value).__name__, repr(value)


def observe(module, domain, f, g, level, operation):
    k = getattr(module, domain)
    tools = importlib.import_module(module.__name__ + ".polys.densetools")
    args = (eval(f, {"K": k}), eval(g, {"K": k}))
    try:
        result = (
            tools.dup_compose(*args, k)
            if operation == "dup"
            else tools.dmp_compose(*args, level, k)
        )
        return "ok", normalize(result)
    except Exception as error:  # noqa: BLE001 - differential exception protocol
        return type(error).__name__, str(error)


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize(("f", "g", "level"), CASES)
def test_raw_multivariate_composition(domain, f, g, level):
    assert observe(sympy_bela, domain, f, g, level, "dmp") == observe(
        sympy, domain, f, g, level, "dmp"
    )


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize(("f", "g", "level"), [case for case in CASES if case[2] == 0])
def test_raw_univariate_composition(domain, f, g, level):
    assert observe(sympy_bela, domain, f, g, level, "dup") == observe(
        sympy, domain, f, g, level, "dup"
    )
