"""Manual solving of a symbolic affine chain, without expanding its residuals."""

import sympy_bela.sympy as s


def test_manual_affine_chain_satisfies_every_original_equation():
    # A two-ended chain needs substitutions from both sides. Verifying the
    # composed answers by expanding them duplicates the nested coefficients.
    xs = s.symbols("x:18")
    a, b, c = s.symbols("a b c")
    eqs = [a * xs[0] + xs[1] - c]
    eqs.extend(b * x + a * y + z - c for x, y, z in zip(xs, xs[1:], xs[2:]))
    eqs.append(b * xs[-2] + a * xs[-1] - 1)
    answers = s.solve(eqs, xs, manual=True, simplify=False, rational=False, dict=True)
    assert len(answers) == 1
    assert set(answers[0]) == set(xs)
    for point in ({a: 4, b: 2, c: 3}, {a: 6, b: 3, c: -1}):
        values = {x: answer.subs(point) for x, answer in answers[0].items()}
        assert all(eq.subs(point).subs(values) == 0 for eq in eqs)
