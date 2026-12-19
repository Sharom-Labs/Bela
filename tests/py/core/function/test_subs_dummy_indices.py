"""Subs must preserve supplied dummy indices, independently of its equality key."""

import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

INDICES = [-(2**100), -(2**63), -2, -1, 0, 1, 2**63, 2**64 - 1, 2**100]


@pytest.mark.parametrize("index", INDICES)
@pytest.mark.parametrize("custom", [False, True])
def test_subs_dummy_indices(index, custom):
    def run(module):
        kwargs = {"below_fermi": True} if custom else {}
        d = module.Dummy("d", dummy_index=index, **kwargs)
        s = module.Subs(module.sin(d), d, 1)
        rebuilt = pickle.loads(pickle.dumps(d))
        return (
            d.dummy_index,
            module.srepr(d),
            module.srepr(s),
            s.variables[0] == d,
            rebuilt == d,
            module.srepr(rebuilt),
        )

    assert run(sympy_bela) == run(sympy), (index, custom)


def test_subs_dummy_equality_and_order():
    def run(module):
        ds = [module.Dummy("d", dummy_index=i) for i in INDICES]
        # Reversed input: the order must come from the sort key alone.
        ordered = sorted(reversed(ds), key=module.default_sort_key)  # noqa: C414
        # Semantically equal Subs retain their own visible argument forms.
        a = module.Subs(module.sin(ds[0]), ds[0], 1)
        b = module.Subs(module.sin(ds[-1]), ds[-1], 1)
        return (
            [d.dummy_index for d in ordered],
            module.srepr(module.Add(*ds)),
            a == b,
            hash(a) == hash(b),
            module.srepr(a),
            module.srepr(b),
            module.srepr(a + b),
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "argument",
    [
        "1",
        "2",
        "-1",
        "Rational(1,2)",
        'Float("1.25")',
        "x",
        "x+1",
        "exp(x)",
        "sin(x)",
        "x**2",
    ],
)
@pytest.mark.parametrize(
    "source", ["exp_polar(a)", "floor(a)", "fibonacci(a)", "F(a,a)", "rf(a,2)"]
)
def test_fdiff_uses_argument_hash(argument, source):
    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), F=module.Function("F"))
        try:
            ns["a"] = eval(argument, ns)
            result = eval(source, ns).fdiff()
            # No dummy-index normalization: these must be the host oracle's
            # exact signed hashes, including in the nested Subs arguments.
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__

    assert run(sympy_bela) == run(sympy), (argument, source)
