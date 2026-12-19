"""The elementary functions' `_eval_rewrite_as_<target>` methods: the same
methods as SymPy's classes, giving SymPy's results when called directly."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

MODULES = ("trigonometric", "hyperbolic", "exponential")


def classes(M):
    out = {}
    for mod in MODULES:
        m = getattr(M.functions.elementary, mod)
        for name in dir(m):
            c = getattr(m, name)
            if (
                isinstance(c, type)
                and issubclass(c, M.Function)
                and c.__module__.endswith(mod)
                and not name[0].isupper()
            ):
                out[name] = c
    return out


def methods(cls):
    return sorted(m for m in dir(cls) if m.startswith("_eval_rewrite_as_"))


CASES = [
    (name, method)
    for name, cls in sorted(classes(sympy).items())
    if name in classes(sympy_bela)
    for method in methods(cls)
]


def run(M, name, method):
    cls = classes(M)[name]
    xs = M.symbols("x y")[: 2 if name == "atan2" else 1]
    try:
        return M.srepr(getattr(cls(*xs, evaluate=False), method)(*xs))
    except Exception as e:  # noqa: BLE001 - compare the error
        return type(e).__name__


@pytest.mark.parametrize("name", sorted(set(classes(sympy)) & set(classes(sympy_bela))))
def test_same_methods(name):
    assert methods(classes(sympy_bela)[name]) == methods(classes(sympy)[name])


@pytest.mark.parametrize(("name", "method"), CASES)
def test_same_result(name, method, sympy_reference):
    case = ["eval_rewrite_methods", name, method]
    if (name, method) == ("asinh", "_eval_rewrite_as_atanh"):
        # The principal half-angle rewrite also works at ±I and on the cut.
        def principal_half_angle():
            x = sympy.Symbol("x")
            return sympy.srepr(2 * sympy.atanh(x / (1 + sympy.sqrt(1 + x**2))))

        expected = sympy_reference.expected_value(
            [*case, "principal"], principal_half_angle
        )
    else:
        expected = sympy_reference.expected_value(
            case, lambda: run(sympy, name, method)
        )
    assert run(sympy_bela, name, method) == expected
