"""expr.rewrite(...) against SymPy: every class bela has, for every
target it defines an ``_eval_rewrite_as_<target>`` for, on a few argument
shapes, plus the pattern, ``deep`` and hint forms of ``Basic.rewrite``."""

import importlib
import re
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from case_batches import case_batches, run_cases
from core_adoption_expectations import adopted_expected, load_adoptions
from module_namespace import public
from rewritten_values import assert_same_values, is_rewrite_on_the_plane

AIRY_ADOPTIONS = load_adoptions("airy_rewrite_adoptions.json")

# Targets naming classes or functions bela doesn't have.
MISSING = {
    "Integral",
    "hyper",
    "Nor",
    "Nand",
    "bernoulli",
    "lerchphi",
    "polylog",
}
# (class, target) pairs whose SymPy rule needs what bela lacks:
# subfactorial as factorials sums a hypergeometric term (lowergamma).
SKIP_PAIRS = {("subfactorial", "factorial")}
# Classes whose bela constructor already differs from SymPy's (they
# evaluate to polygamma), so their rewrites aren't comparable.
SKIP_CLASSES = {"digamma", "trigamma", "Eq", "rf", "ff"}

UNARY = ["x", "r", "x + 1", "2*x", "Rational(1, 3)", "2", "-x", "I*x"]
# Extra shapes for the rules that look at the argument.
EXTRA = {
    "Pow": ["log(x)"],
    "pow": ["pi/5", "3*pi/10", "pi/12", "pi/7", "pi/15", "pi/17"],
    "sqrt": ["pi/5", "3*pi/10", "pi/12", "pi/7", "pi/15", "pi/17", "I*pi/3"],
}
BINARY = {
    "atan2": ["y, x", "r, s", "1, x", "x, 2", "-1, -1"],
    "Heaviside": ["x", "r", "r, 0", "r, 1", "x - 1, y", "r, h"],
    "DiracDelta": ["x", "x, 1", "r"],
    "Max": ["x, y", "r, s", "x, y, z", "r, 2"],
    "Min": ["x, y", "r, s", "x, y, z", "r, 2"],
    "Mod": ["x, y", "x, 3"],
    "beta": ["x, y", "2, x"],
    "binomial": ["x, k", "n, 3", "x, y", "n, k"],
    "RisingFactorial": ["x, k", "n, 3", "x, y", "k, n"],
    "FallingFactorial": ["x, k", "n, 3", "x, y", "k, n"],
    "polygamma": ["2, x", "n, x", "y, x", "0, x"],
    "zeta": ["x", "x, y"],
    "Xor": ["a, b", "a, b, c", "a, b, c, d"],
    "And": ["a, b"],
    "Or": ["a, b"],
    "ITE": ["a, b, c", "a, x > 0, c"],
    "Piecewise": ["(x, x > 0), (1, True)", "(x, y > 0), (y, y < -1), (z, True)"],
    "Equality": ["x, y", "x, 0", "0, x", "x + 1, 1", "x, x"],
    "Pow": ["x, 2", "x, y", "2, x", "E, x", "E, I*pi/3", "E, x*log(y)", "0, x"],
}


def _classes():
    out = []
    for name in sorted(dir(sympy_bela)):
        cls = getattr(sympy, name, None)
        if not isinstance(cls, type) or not issubclass(cls, sympy.Basic):
            continue
        if name in SKIP_CLASSES:
            continue
        targets = sorted(
            {m[17:] for m in dir(cls) if m.startswith("_eval_rewrite_as_")} - MISSING
        )
        targets = [t for t in targets if (name, t) not in SKIP_PAIRS]
        if targets:
            out.append((name, targets))
    return out


def _target(t):
    """The target as rewrite's argument: the object when both libraries
    have it, else its name."""
    if t == "pow":
        return "pow"
    if hasattr(sympy_bela, t) and hasattr(sympy, t):
        return t
    return repr(t)


def _cases():
    cases = []
    for name, targets in _classes():
        for t in targets:
            shapes = BINARY.get(name) or UNARY + EXTRA.get(t, [])
            for a in shapes:
                cases.append(f"{name}({a}).rewrite({_target(t)})")
    for c in ["Exp1", "GoldenRatio", "TribonacciConstant"]:
        for t in ["sin", "cos", "sqrt"]:
            cases.append(f"S.{c}.rewrite({t})")
    return cases


CASES = _cases()
CASES += [
    # pattern forms
    "(sin(x) + cos(x)).rewrite(sin, exp)",
    "(sin(x) + cos(x)).rewrite([sin, cos], exp)",
    "(sin(x) + cos(x)).rewrite((sin,), exp)",
    "(sin(x) + tan(x)).rewrite(cos, exp)",
    "(sin(x) + cos(x)).rewrite(tan, exp)",
    "sin(cos(x)).rewrite(cos, exp)",
    "sin(cos(x)).rewrite(sin, exp)",
    "(sin(x)*exp(x)).rewrite(TrigonometricFunction, exp)",
    "(floor(x) + ceiling(x)).rewrite(floor, frac)",
    "Mod(x, 2).rewrite(Mod, floor)",
    # deep
    "sin(cos(x)).rewrite(exp, deep=False)",
    "sin(sin(x)).rewrite(cos, deep=False)",
    "(sin(x) + cos(x)).rewrite(exp, deep=False)",
    "Abs(Abs(x)).rewrite(sign, deep=False)",
    # hints
    "rf(x, k).rewrite(gamma, piecewise=False)",
    "ff(x, k).rewrite(gamma, piecewise=False)",
    "rf(x, k).rewrite(gamma, piecewise=True)",
    "(rf(x, k) + sin(x)).rewrite(gamma, piecewise=False)",
    # target forms
    "sin(x).rewrite('cos')",
    "Abs(x).rewrite(abs)",
    "Abs(x).rewrite(Abs)",
    "sin(x).rewrite()",
    "sin(x).rewrite(Symbol)",
    "sin(x).rewrite(x)",
    "x.rewrite(cos)",
    "Integer(2).rewrite(cos)",
    # nested and composite
    "(sin(x)**2 + cos(x)**2).rewrite(tan)",
    "sec(sin(x)).rewrite(exp)",
    "csch(sinh(x)).rewrite(exp)",
    "tan(x).rewrite(sec)",
    "cot(x).rewrite(csc)",
    "(cos(pi/34)*tan(pi/34) - sin(pi/34)).rewrite(pow)",
    "tan(pi/19).rewrite(pow)",
    "cot(pi/19).rewrite(sqrt)",
    "tan(pi*Rational(2, 5), evaluate=False).rewrite(sqrt)",
    "cot(pi*Rational(2, 5), evaluate=False).rewrite(sqrt)",
    "cos(pi*Rational(-15, 2)/11, evaluate=False).rewrite(sqrt)",
    "cos(pi/3/17).rewrite(sqrt)",
    "sin(pi/51).rewrite(sqrt)",
    "cos(pi/24).rewrite(sqrt)",
    "cos(5*pi/24).rewrite(sqrt)",
    "sin(7*pi/40).rewrite(sqrt)",
    "sec(pi/5).rewrite(sqrt)",
    "csc(pi/5).rewrite(pow)",
    "exp(x*log(y)).rewrite(Pow)",
    "exp(2*log(y)*x).rewrite(Pow)",
    "exp(I*pi/4).rewrite(sqrt)",
    "Piecewise((sin(x), x > 0), (cos(x), True)).rewrite(exp)",
    "Max(x, y).rewrite(Heaviside)",
    "Xor(a, b).rewrite(Or)",
    "arg(x + I*y).rewrite(atan2)",
    "sign(r).rewrite(Heaviside)",
    "Heaviside(r).rewrite(sign)",
    "re(x).rewrite(im)",
    "sin(sin(x)).rewrite(cot)",
    "cos(cos(x)).rewrite(cot)",
    "Piecewise((sin(x), Eq(Mod(x, pi), 0)), (2, True)).rewrite(ITE)",
    "im(x).rewrite(re)",
]

NS_EXTRA = {
    "r": {"real": True},
    "s": {"real": True},
    "n": {"integer": True, "positive": True},
    "k": {"integer": True},
}


def _namespace(M):
    ns = public(M, "__")
    ns.update({k: M.Symbol(k) for k in "xyzwabcdh"})
    ns.update({k: M.Symbol(k, **v) for k, v in NS_EXTRA.items()})
    trig = importlib.import_module(f"{M.__name__}.functions.elementary.trigonometric")
    ns["TrigonometricFunction"] = trig.TrigonometricFunction
    return ns


def run(M, c):
    ns = _namespace(M)
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            # dummies are numbered differently
            return re.sub(r"dummy_index=\d+", "dummy_index=?", M.srepr(eval(c, ns)))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


# PR #30590 (plus the imaginary-acoth zero guard): explicitly construct the
# reviewed forms rather than letting 1.14 erase possibly-zero arguments.
MASTER_EXPECTATIONS = {
    "acos(-x).rewrite(acot)": "pi/2 - 2*acot((1 + sqrt(1 - x**2))/(-x), evaluate=False)",
    "acot(-x).rewrite(log)": "acot(-x, evaluate=False).rewrite(log)",
    "acot(-x).rewrite('tractable')": "acot(-x, evaluate=False).rewrite('tractable')",
    "acoth(-x).rewrite(asinh)": "acoth(-x, evaluate=False).rewrite(asinh)",
    "acoth(I*x).rewrite(asinh)": "acoth(I*x, evaluate=False).rewrite(asinh)",
    "acoth(I*x).rewrite(atanh)": "acoth(I*x, evaluate=False).rewrite(atanh)",
}
# asinh-rewrite-to-atanh-changes-the-imaginary-cut.md
for _argument in ("x", "x + 1", "2*x", "-x"):
    _z = f"({_argument})"
    MASTER_EXPECTATIONS[f"asinh({_argument}).rewrite(atanh)"] = (
        f"2*atanh({_z}/(1 + sqrt(1 + {_z}**2)))"
    )

# PR #30353: the exact master formulae for the existing eight argument shapes.
for _argument in UNARY:
    _z = f"({_argument})"
    MASTER_EXPECTATIONS[f"erfi({_argument}).rewrite(expint)"] = (
        f"-sqrt(-{_z}**2)/{_z} - {_z}*expint(S.Half, -{_z}**2)/sqrt(pi)"
    )
    for _target_name in ["Shi", "Chi"]:
        MASTER_EXPECTATIONS[f"li({_argument}).rewrite({_target_name})"] = (
            f"Chi(log({_z})) + Shi(log({_z})) - log(1/log({_z}))/2 - log(log({_z}))/2"
        )


# See ei-to-li-rewrite-can-change-logarithm-sheet.md: the principal log is
# only an inverse of exp in the open strip tested by each condition.
for _argument, _guard in {
    "x": "Abs(im(x)) < pi",
    "x + 1": "Abs(im(x)) < pi",
    "2*x": "Abs(im(x)) < pi/2",
    "-x": "Abs(im(x)) < pi",
    "I*x": "Abs(re(x)) < pi",
}.items():
    MASTER_EXPECTATIONS[f"Ei({_argument}).rewrite(li)"] = (
        f"Piecewise((li(exp({_argument})), {_guard}), (Ei({_argument}), True))"
    )


@pytest.fixture(scope="module")
def rewrite_references(stored_reference_store, request):
    oracle_cases = {
        case: case if case in AIRY_ADOPTIONS else MASTER_EXPECTATIONS.get(case, case)
        for case in CASES
    }
    answers = stored_reference_store.expected(
        "Evaluate the reference expressions for SymPy rewrite comparisons",
        {"reference_expressions": oracle_cases},
        lambda: [run(sympy, src) for src in sorted(set(oracle_cases.values()))],
        test=request.node.nodeid,
    )
    by_source = dict(zip(sorted(set(oracle_cases.values())), answers, strict=True))
    return {case: by_source[src] for case, src in oracle_cases.items()}


@pytest.mark.parametrize("batch", case_batches(CASES))
def test_rewrite(batch, rewrite_references):
    run_cases(batch, lambda case: _test_rewrite(case, rewrite_references))


def _test_rewrite(case, rewrite_references):
    expected = rewrite_references[case]
    if case in AIRY_ADOPTIONS:
        expected = adopted_expected(AIRY_ADOPTIONS, case, expected)
    got = run(sympy_bela, case)
    if got != expected and is_rewrite_on_the_plane(case):
        assert_same_values(case, _namespace(sympy_bela))
        return
    assert got == expected
