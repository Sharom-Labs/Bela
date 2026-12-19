"""Symbolic matrix power entries retain their exact Jordan-based spelling."""

from importlib import import_module

import sympy_bela.sympy as sympy_bela


def test_symbolic_power_entries_match_across_repeated_access_and_cache_clear(
    stored_sympy_reference,
):
    def snapshot(engine):
        clear_cache = import_module(f"{engine.__name__}.core.cache").clear_cache
        a = engine.MatrixSymbol("A", 2, 2)
        b = engine.MatrixSymbol("B", 2, 2)
        n, m = engine.symbols("n m")
        values = []
        for clear in (True, False, True):
            if clear:
                clear_cache()
            # Exercise different cells, exponents and bases between repeated
            # requests. A cache hit must use the same matrix as a cold request.
            outputs = ((a**n)[0, 0], (a**n)[1, 0], (a**m)[0, 0], (b**n)[0, 0])
            values.append(
                [[type(x).__name__, str(x), engine.srepr(x)] for x in outputs]
            )
        return values

    def refresh():
        import sympy

        rounds = snapshot(sympy)
        assert rounds == [rounds[0]] * 3
        return rounds[0]

    expected = stored_sympy_reference(
        "Read type, str, and srepr of sympy (a**n)[0, 0], (a**n)[1, 0], "
        "(a**m)[0, 0], and (b**n)[0, 0] in order, clearing core.cache before rounds 1 and 3; "
        "store one round after checking that all three match",
        {
            "a": "MatrixSymbol('A', 2, 2)",
            "b": "MatrixSymbol('B', 2, 2)",
            "exponents": "symbols('n m')",
        },
        refresh,
    )
    assert snapshot(sympy_bela) == [expected] * 3
