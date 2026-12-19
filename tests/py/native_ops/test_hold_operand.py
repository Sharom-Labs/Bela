from sympy_bela.sympy import Symbol, UnevaluatedExpr, evaluate


def test_sympy_dialect_keeps_its_existing_hold_and_evaluation_controls():
    x = Symbol("x")
    assert (UnevaluatedExpr(x) + UnevaluatedExpr(x)).doit() == 2 * x
    with evaluate(False):
        assert (x + x).args == (x, x)
    assert x + x == 2 * x
