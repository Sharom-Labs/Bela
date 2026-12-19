"""Continuous fuzz seed 106 case 200: an index summation whose summand is an
elementwise function of a product (#108)."""


def _outcome(m):
    i, j, k = m.symbols("i j k")
    A, B = m.MatrixSymbol("A", 3, 3), m.MatrixSymbol("B", 3, 3)
    try:
        m.MatrixExpr.from_index_summation(m.Sum(m.exp(A[i, j] * B[j, k]), (j, 0, 2)))
        error = None
    except IndexError as e:
        error = type(e).__name__
    product = m.MatrixExpr.from_index_summation(m.Sum(A[i, j] * B[j, k], (j, 0, 2)))
    return [error, str(product)]


def test_elementwise_summand_raises_the_reference_index_error(stored_sympy_reference):
    # SymPy's IndexError for an unsupported summand is a crash, reproduced
    # for now (follow-up in T0390).
    import sympy_bela.sympy as sympy_bela

    def reference():
        import sympy

        return _outcome(sympy)

    expected = stored_sympy_reference(
        "[exception class of from_index_summation(Sum(exp(A[i, j]*B[j, k]), (j, 0, 2))),"
        " str(from_index_summation(Sum(A[i, j]*B[j, k], (j, 0, 2))))]",
        {},
        reference,
    )
    assert expected == ["IndexError", "A*B"]
    assert _outcome(sympy_bela) == expected
