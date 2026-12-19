"""Behaviour bela shares with SymPy 1.14 in the polys, arrays and their
errors: results, types and exception messages (compared in full). SymPy's
outcomes come from the reference cache; bela always runs live.

Each case is ``(setup, call)``: ``exec(setup)``, then ``eval(call)``."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

SUBMODULES = [
    "polys.domains",
    "polys.polyclasses",
    "polys.polyerrors",
    "polys.polyoptions",
    "polys.densearith",
    "tensor.array",
]

CASES = [
    # `ZZ_I.from_QQ` is SymPy's `K1(a)`: a fraction is no Gaussian integer.
    ("", "ZZ_I.from_QQ(QQ(1, 2), QQ)"),
    ("", "ZZ_I.from_QQ(QQ(2), QQ)"),
    ("", "ZZ_I(QQ(1, 2))"),
    # `K.convert` of a `PythonMPQ` (no `DomainElement`): `K.from_sympy`.
    ("", "ZZ.convert(QQ(1, 2))"),
    ("", "RR.convert(QQ(1, 3))"),
    ("", "FF(5).convert(QQ(1, 2))"),
    # The conversions each domain class defines, as SymPy's.
    ("", "sorted(n for n in dir(type(QQ_I)) if n.startswith('from_'))"),
    ("", "sorted(n for n in dir(type(ZZ)) if n.startswith('from_'))"),
    ("", "sorted(n for n in dir(type(RR)) if n.startswith('from_'))"),
    ("", "sorted(n for n in dir(Domain) if n.startswith('from_'))"),
    # `DMP.lift` over a Gaussian domain: over `K.dom`.
    ("", "DMP([QQ_I(1, 2)], QQ_I).lift()"),
    ("", "DMP([QQ_I(1, 2), QQ_I(0, 1)], QQ_I).lift()"),
    ("", "DMP([ZZ_I(1, 2)], ZZ_I).lift()"),
    ("", "DMP([[QQ_I(1, 2)]], QQ_I).lift()"),
    ("", "DMP([QQ(1, 2)], QQ).lift()"),
    # `ExactQuotientFailed(f, g, dom)`, raised with SymPy's arguments.
    ("", "ZZ.exquo(ZZ(1), ZZ(3))"),
    ("", "ZZ_I.exquo(ZZ_I(1), ZZ_I(3))"),
    ("", "DMP([1, 2], ZZ).exquo(DMP([3], ZZ))"),
    ("", "DMP([1], ZZ).exquo_ground(3)"),
    ("", "DMP([[2], [1]], ZZ).exquo_ground(2)"),
    ("", "DMP([1, 2], ZZ).pexquo(DMP([2, 0], ZZ))"),
    ("", "dup_exquo_ground([1], 3, ZZ)"),
    ("", "dup_exquo([1, 2], [3], ZZ)"),
    ("", "dmp_exquo([[1], [2]], [[3]], 1, ZZ)"),
    ("", "Poly(x + 1).exquo(Poly(3*x))"),
    ("", "Poly(x + 1).pexquo(Poly(3*x))"),
    ("", "str(ExactQuotientFailed(QQ(1, 2), QQ(3), QQ))"),
    ("", "str(ExactQuotientFailed([QQ(1, 2)], [[QQ(1)]]))"),
    ("", "ExactQuotientFailed(1, 2).args"),
    ("", "str(ExactQuotientFailed(1, 2).new(x, y))"),
    ("", "ExactQuotientFailed(1)"),
    # `PolificationFailed(opt, origs, exprs, seq=False)`.
    ("", "str(PolificationFailed({}, 1, 2))"),
    ("", "PolificationFailed({}, 1, 2).args"),
    ("", "(PolificationFailed({}, 1, 2).origs, PolificationFailed({}, 1, 2).exprs)"),
    ("", "str(PolificationFailed({}, [1, x], [2, 3], True))"),
    ("", "PolificationFailed({}, [1, x], [2, 3], True).seq"),
    ("", "PolificationFailed({})"),
    ("", "Poly(1)"),
    # `factor_list` of an expression goes through `_generic_factor_list`:
    # each factor a `Poly` in its own generators.
    ("", "factor_list(1, polys=True)"),
    ("", "factor_list(2, polys=True)"),
    ("", "sqf_list(1, polys=True)"),
    ("", "factor_list(x*y + x, polys=True)"),
    ("", "factor_list(x*y + x, x, polys=True)"),
    ("", "factor_list(sin(x)*x + sin(x), polys=True)"),
    ("", "factor_list((x + 1)/(x - 1), polys=True, frac=True)"),
    ("", "factor_list((x + 1)/(x - 1), frac=True)"),
    ("", "factor_list((x + 1)/(x - 1))"),
    ("", "sqf_list(x*y + x, polys=True)"),
    # `Options.symbols` (and `numbered_symbols`) is a generator.
    ("", "type(Options((x,), {}).symbols).__name__"),
    ("", "next(Options((x,), {}).symbols)"),
    ("", "type(numbered_symbols()).__name__"),
    ("", "list(zip(range(3), numbered_symbols('y', start=3, exclude=[Symbol('y4')])))"),
    # Arrays made without values: a mutable one has shape `()` and no
    # valid index, an immutable one is rejected.
    ("", "MutableDenseNDimArray().shape"),
    ("", "(len(MutableDenseNDimArray()), MutableDenseNDimArray().rank())"),
    ("", "str(MutableDenseNDimArray())"),
    ("", "MutableDenseNDimArray().tolist()"),
    ("", "MutableDenseNDimArray() == MutableDenseNDimArray()"),
    ("", "MutableSparseNDimArray().shape"),
    ("", "list(MutableSparseNDimArray())"),
    ("", "ImmutableSparseNDimArray()"),
    ("", "ImmutableDenseNDimArray(None)"),
    ("", "ImmutableDenseNDimArray([], ())"),
    ("", "ImmutableDenseNDimArray([1, 2], ())"),
    ("", "ImmutableSparseNDimArray([5], ())"),
    ("", "Array([])[0,]"),
]


def namespace(M):
    ns = public(M)
    for path in SUBMODULES:
        ns.update(public(importlib.import_module(M.__name__ + "." + path)))
    ns.update({n: M.Symbol(n) for n in "xyz"})
    return ns


def run(M, setup, call):
    ns = namespace(M)
    try:
        exec(setup, ns)  # noqa: S102 - the case's setup
        v = eval(call, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return v if isinstance(v, str) else repr(v)


@pytest.mark.parametrize("setup,call", CASES)
def test_same_as_sympy(setup, call, sympy_reference):
    key = f"behaviour_diffs:{setup} ;; {call}"
    expected = expected_outcome(sympy_reference, key, lambda: run(sympy, setup, call))
    assert run(sympy_bela, setup, call) == expected
