"""User functions' numerical evaluation (their own ``_eval_evalf``, an
``implemented_function``'s ``_imp_``) and ``is_number`` against SymPy's."""

import importlib

from compat_imports import import_compat


def run(name):
    M = import_compat(name)
    L = importlib.import_module(name + ".utilities.lambdify")

    class ident(M.Function):
        def _eval_evalf(self, prec):
            return self.args[0].evalf(prec_to_dps(prec))

    def prec_to_dps(p):
        return max(1, int(round(int(p) / 3.3219280948873626) - 1))

    x = M.Symbol("x")
    f = L.implemented_function(M.Function("f"), lambda v: v + 1)
    g = M.Function("g")
    return [
        str(ident(M.Rational(2, 3)).evalf(10)),
        ident(M.Rational(2, 3)).is_number,
        ident(x).is_number,
        g(1).is_number,
        str(M.floor(ident(M.Rational(7, 2)))),
        str(M.ceiling(ident(M.Integer(0)))),
        str(f(2).evalf()),
        str(f(x).evalf()),
        str(g(2).evalf()),
    ]


def test_same_as_sympy():
    assert run("sympy_bela") == run("sympy")
