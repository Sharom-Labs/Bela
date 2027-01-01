"""Empty solve results must not hide exceptions until the next operation."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from support.adoptions.solver_kernel_adoptions import solver_kernel_expected

WITHOUT_A_VALUE = {
    "chebyshevt(nan,p)",
    "fresnelc(z/0)",
    "besseli(-oo,y)",
    "besselj(r,nan)",
}


@pytest.mark.parametrize(
    "source",
    [
        "chebyshevt(nan,p)",
        "besselk(E,-oo)",
        "fresnelc(z/0)",
        "p+lowergamma(0,log(r))",
        "atan2(0,zoo)",
        "besseli(-oo,y)",
        "besselj(r,nan)",
        "besselk(Integer(18446744073709551617),k)",
        "zoo**x+laguerre(nan,x)",
        "bessely(Integer(18446744073709551617),p)",
        'ff(tan(1),e*Float("-2.5",5))',
        '1/lowergamma(Float("-0.0",30),x)',
        "Integer(1)",
        "x-x",
        "x**2-1",
    ],
)
@pytest.mark.parametrize("flags", ["", "dict=True", "set=True"])
def test_empty_output_errors(source, flags, sympy_reference):
    if source == "p+lowergamma(0,log(r))":
        # SymPy raises a ValueError when it evaluates the function at its pole.
        ns = {name: sympy_bela.Symbol(name) for name in "xpr"}
        f = ns["p"] + sympy_bela.lowergamma(0, sympy_bela.log(ns["r"]))
        solutions = eval(f"solve(f, x, {flags})", {**public(sympy_bela), **ns, "f": f})
        assert solutions == (([ns["x"]], set()) if flags == "set=True" else [])
        return

    def run(module):
        if module is sympy:
            from sympy.core.cache import clear_cache
        else:
            from sympy_bela.sympy.core.cache import clear_cache
        clear_cache()
        ns = public(module)
        ns.update(
            x=module.Symbol("x"),
            p=module.Symbol("p", positive=True),
            z=module.Symbol("z"),
            y=module.Symbol("y"),
            r=module.Symbol("r", real=True),
            k=module.Symbol("k", integer=True),
            e=module.Symbol("e", even=True),
        )
        try:
            ns["f"] = eval(source, ns)
            outcome = "ok", str(eval(f"solve(f,x,{flags})", ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            outcome = "err", type(error).__name__
        # A returned/raised outcome must not leave an error on the next API.
        following = module.srepr(module.factor_terms(ns["x"]))
        return outcome, following

    expected = sympy_reference.expected_value(
        (
            "test_empty_output_errors",
            source,
            flags,
        ),
        lambda: run(sympy),
    )
    expected = solver_kernel_expected(("empty", source, flags), expected)
    if source in WITHOUT_A_VALUE:
        # SymPy raises. There is no value, so x solves nothing.
        assert expected[0][0] == "err"
        nothing = "([x], set())" if flags == "set=True" else "[]"
        expected = ("ok", nothing), expected[1]
    assert run(sympy_bela) == expected, (source, flags)


def test_solve_does_not_claim_that_a_held_integral_has_no_root():
    import sympy_bela.sympy as s

    x, a, t = s.symbols("x a t")
    held = s.Integral(a + 2, (x, 0, 3))
    # An empty list would deny the root a = -2, and x = 0 below.
    assert s.solve(held.doit(), a) == [-2]
    for equation, unknown in (
        (held, a),
        (s.Integral(s.exp(s.cos(t) + t**3), (t, 0, x)), x),
    ):
        with pytest.raises(NotImplementedError):
            s.solve(equation, unknown)
