"""TransferFunction's factories and methods and the SISO interconnections
computed by the engine (physics::control), compared with live SymPy: the
results, the integer literals among poles and zeros, the errors and their
order."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome

CASES = [
    "G.poles()",
    "[type(p).__name__ for p in G.poles()]",
    "G.zeros()",
    "Q.poles()",
    "TF((s - 1)*(s + 1)*(s**2 + 1), (s + 2)*(s - 1)*(s**5 + s + 3), s).poles()",
    "TF((s - 1)*(s + 1)*(s**2 + 1), (s + 2)*(s - 1)*(s**5 + s + 3), s).zeros()",
    "TF(0, s + 1, s).zeros()",
    "TF(0, s + 1, s).is_proper",
    "(G.dc_gain(), H.dc_gain(), TF(1, s, s).dc_gain(), TF(s, s + 1, s).dc_gain())",
    "(G.is_stable(), TF(1, s - 1, s).is_stable(), H.is_stable(), Q.is_stable())",
    "(G.is_proper, G.is_strictly_proper, G.is_biproper, TF(s**2, s + 1, s).is_proper)",
    "(type(G.is_proper).__name__, type(G.is_biproper).__name__)",
    "(TF(a*s, s, s).is_proper, TF(exp(s), s, s).is_proper)",
    "(G.eval_frequency(I), G.eval_frequency(2), H.eval_frequency(a))",
    "(G**2, G**-1, G**0, G**S(3))",
    "G**Rational(1, 2)",
    "(-G, -H, G.expand(), G.to_expr(), H.to_expr(), TF(1, s, s).to_expr())",
    "(TF(1.5, s + 2.0, s)**2, -TF(2.0, s, s))",
    "TF((s + 1)*(s - 1), (s - 1)*(s + 2), s).simplify()",
    "TF.from_rational_expression((s + 1)/(s**2 + 2*s + 5))",
    "TF.from_rational_expression((s + 1)/(s**2 + 2*s + 5), s)",
    "TF.from_rational_expression(a/(s + p), s)",
    "TF.from_rational_expression(zoo*s/(s + 1), s)",
    "TF.from_rational_expression(s/0, s)",
    "TF.from_coeff_lists([1, 2], [1, 3, 2], s)",
    "TF.from_coeff_lists([1.5, a], [2, 0.5, 1], s)",
    "TF.from_coeff_lists([1], [0], s)",
    "TF.from_coeff_lists([1], [], s)",
    "TF.from_zpk([-1], [-2, -3], 5, s)",
    "TF.from_zpk([], [a], 2.5, s)",
    "TF.from_zpk([1, 2], [3], k, s)",
    "(Series(G, H).doit(), Parallel(G, H).doit(), Series(G, H, G).doit())",
    "(Feedback(G, H).doit(), Feedback(G, H).doit(cancel=True), Feedback(G).doit(expand=True))",
    "Feedback(G, H, 1).doit()",
    "Feedback(Series(G, H), H).doit()",
    "Series(Feedback(G, H), G).doit()",
    "Parallel(Feedback(G, H), G).to_expr()",
    "(Series(G, H).to_expr(), Parallel(G, H).to_expr(), Feedback(G, H).to_expr())",
    "(-Series(G, H), -Parallel(G, H), -Feedback(G, H), -Feedback(Series(G, H), G))",
    "(Feedback(G, H).den, Feedback(G, H, 1).den, Feedback(Series(G, H), G).den)",
    "(Feedback(G, H).sensitivity, Feedback(G, H, 1).sensitivity)",
    "(Series(G, H).is_proper, Feedback(G, H).is_biproper)",
    "Feedback(G, TF(1, s + 2, s), 1).to_expr()",
]


def run(M, src):
    lti = importlib.import_module(M.__name__ + ".physics.control.lti")
    TF, Series, Parallel, Feedback = (
        lti.TransferFunction,
        lti.Series,
        lti.Parallel,
        lti.Feedback,
    )
    s, a, p, k = M.symbols("s a p k")
    I, S, Rational, exp, zoo = M.I, M.S, M.Rational, M.exp, M.zoo
    G = TF(s + 1, s**2 + 3 * s + 2, s)
    H = TF(1, s + a, s)
    Q = TF(1, s**5 + s + 3, s)
    try:
        return M.srepr(eval(src, locals()))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}".replace("sympy_bela", "sympy")


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
