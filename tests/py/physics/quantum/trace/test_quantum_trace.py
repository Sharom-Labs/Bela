"""The trace ``Tr`` (``physics.quantum.trace``) matches SymPy: construction,
indices, ``doit`` through ``_eval_trace``, ``permute`` and printed forms."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _ns(m):
    q = importlib.import_module(m.__name__ + ".physics.quantum")
    tr = importlib.import_module(m.__name__ + ".physics.quantum.trace").Tr
    spin = importlib.import_module(m.__name__ + ".physics.quantum.spin")
    return q, tr, spin


def _forms(m, e):
    return (
        type(e).__name__,
        str(e),
        m.srepr(e),
        m.latex(e),
        m.pretty(e, use_unicode=False),
        m.pretty(e, use_unicode=True),
    )


CASES = {
    "linear": lambda m, q, Tr, s, A, B: Tr(A + B) + Tr(m.Symbol("a") * A * B * 3),
    "scalars": lambda m, q, Tr, s, A, B: (
        Tr(m.Symbol("a") ** 2),
        Tr(7),
        Tr(m.Symbol("y")),
    ),
    "pow": lambda m, q, Tr, s, A, B: Tr(A ** m.Symbol("a")),
    "indices": lambda m, q, Tr, s, A, B: (Tr(A, 0), Tr(A, [0, 1]), Tr(A + B, (1, 2))),
    "matrix": lambda m, q, Tr, s, A, B: Tr(m.Matrix([[1, 2], [3, m.Symbol("x")]])),
    "outer": lambda m, q, Tr, s, A, B: Tr(
        q.OuterProduct(s.JzKet(1, 1), s.JzBra(1, 1))
    ).doit(),
    "tensor": lambda m, q, Tr, s, A, B: (
        Tr(q.TensorProduct(A, B)).doit(),
        Tr(q.TensorProduct(A, B), [1]).doit(),
    ),
    "permute": lambda m, q, Tr, s, A, B: (
        Tr(A * B * m.Symbol("C", commutative=False)).permute(1),
        Tr((A + B) * B * B * A).permute(-3),
    ),
    "unevaluated_doit": lambda m, q, Tr, s, A, B: Tr(A * B).doit(),
}


@pytest.mark.parametrize("case", sorted(CASES))
def test_trace_matches_sympy(case):
    def run(m):
        q, tr, s = _ns(m)
        A, B = m.symbols("A B", commutative=False)
        e = CASES[case](m, q, tr, s, A, B)
        if isinstance(e, tuple):
            return [_forms(m, x) for x in e]
        return _forms(m, e)

    assert run(sympy_bela) == run(sympy)


def test_trace_errors_and_foreign_objects():
    def run(m):
        _, tr, _ = _ns(m)
        A = m.Symbol("A", commutative=False)

        class Foo:
            def trace(self):
                return 1

        out = [tr(Foo())]
        for f in (lambda: tr(), lambda: tr(A, 1, 2)):
            try:
                f()
                out.append(None)
            except ValueError as e:
                out.append(str(e))
        return out

    assert run(sympy_bela) == run(sympy)
