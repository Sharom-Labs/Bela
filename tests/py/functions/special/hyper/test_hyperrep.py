"""The HyperRep classes of hyperexpand and their nonrep/nonrepsmall
rewrites, against SymPy."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_relational_display

REPS = [
    "HyperRep_atanh(z)",
    "HyperRep_power1(a, z)",
    "HyperRep_power2(a, z)",
    "HyperRep_log1(z)",
    "HyperRep_asin1(z)",
    "HyperRep_asin2(z)",
    "HyperRep_sqrts1(a, z)",
    "HyperRep_sqrts2(a, z)",
    "HyperRep_log2(z)",
    "HyperRep_cosasin(a, z)",
    "HyperRep_sinasin(a, z)",
]

CASES = [
    f"{r}.subs(z, exp_polar({k}*I*pi)*z).rewrite('{w}')"
    for r in REPS
    for k in (0, 1, 2, 3, -1, -2)
    for w in ("nonrep", "nonrepsmall")
] + [
    "HyperRep_power1(exp_polar(2*I*pi)*a, z).args",
]


def run(M, c):
    ns = public(M)
    hyp = import_module(M.__name__ + ".functions.special.hyper")
    for name in ["HyperRep"] + [r.split("(")[0] for r in REPS]:
        ns[name] = getattr(hyp, name)
    a, z = M.symbols("a z")
    ns.update(a=a, z=z)
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert_relational_display(run(sympy_bela, src), run(sympy, src))


@pytest.mark.parametrize("name", ["HyperRep", "HyperRep_power1", "HyperRep_power2"])
@pytest.mark.parametrize("polar", [False, True])
def test_eval_normalizes_only_the_prefix(name, polar):
    def run(library):
        x, z = library.symbols("x z")
        first = library.exp_polar(x) if polar else x
        hyp = import_module(library.__name__ + ".functions.special.hyper")
        return str(getattr(hyp, name).eval(first, z))

    assert run(sympy_bela) == run(sympy)
