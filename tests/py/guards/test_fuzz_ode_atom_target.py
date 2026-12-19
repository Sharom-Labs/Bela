"""Continuous fuzz seed 144, case 290: an atom has no derivative variable."""

import pytest


def _outcome(m, problem, minimal):
    x = m.Symbol("x")
    f = m.Function("f")(x)
    p = problem(f.diff(x) - f, f, x)
    try:
        if minimal:
            p.get_linear_coefficients(x, m.S.Zero, 1)
        else:
            p.get_linear_coefficients(f.diff(x) + m.sin(f), m.pi, 1)
        error = None
    except IndexError as err:
        error = str(err)
    coefficients = p.get_linear_coefficients(f.diff(x) - f, f, 1)
    return [error, sorted([int(k), str(v)] for k, v in coefficients.items())]


@pytest.mark.parametrize("minimal", [False, True], ids=["original", "minimized"])
def test_atom_target_raises_the_pinned_index_error(minimal, stored_sympy_reference):
    # SymPy's IndexError here is a crash, reproduced for now (follow-up in
    # T0390).
    import sympy_bela.sympy as sr
    from sympy_bela.sympy.solvers.ode.single import SingleODEProblem

    def reference():
        import sympy as sp
        from sympy.solvers.ode.single import SingleODEProblem

        return _outcome(sp, SingleODEProblem, minimal)

    expected = stored_sympy_reference(
        "[IndexError message of SingleODEProblem(f(x).diff(x) - f(x), f(x), x)"
        ".get_linear_coefficients(minimal ? (x, 0, 1) : (f(x).diff(x) + sin(f(x)), pi, 1)),"
        " sorted(get_linear_coefficients(f(x).diff(x) - f(x), f(x), 1).items())]",
        {"minimal": minimal},
        reference,
    )
    assert expected == ["tuple index out of range", [[-1, "0"], [0, "-1"], [1, "1"]]]
    assert _outcome(sr, SingleODEProblem, minimal) == expected
