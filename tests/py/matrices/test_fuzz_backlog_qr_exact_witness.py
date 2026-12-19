"""Exact nonidentity witnesses must not stall QR or accept a zero norm."""

import sympy
import sympy_bela.sympy as sympy_bela


def test_rank_deficient_rational_columns_keep_the_zero_norm_proof():
    def outcome(module):
        x = module.Symbol("x")
        q, r = module.Matrix([[x, x], [1, 1]]).QRdecomposition()
        assert q.cols == 1
        return module.srepr(q), module.srepr(r)

    assert outcome(sympy_bela) == outcome(sympy)


def test_qr_does_not_square_and_round_a_one_coordinate_float_pivot():
    s = sympy_bela
    z = s.Symbol("z")
    c = s.Float("2.0e+10", 5)
    q, r = s.Matrix([[1, 0, 0], [0, z + c, 2]]).QRdecomposition()

    def exact(f):
        sign, mantissa, exponent, _ = f._mpf_
        return (-1 if sign else 1) * s.Integer(mantissa) * s.Integer(2) ** exponent

    z_value = 1 - exact(c)
    rules = {f: exact(f) for f in q.atoms(s.Float) | r.atoms(s.Float)}
    # Substituting into the stored exact dyadics avoids rounding the
    # parameter assignment itself. The specialized pivot is exactly 1.
    q, r = (m.xreplace(rules).xreplace({z: z_value}) for m in (q, r))
    assert q == s.eye(2)
    assert r == s.Matrix([[1, 0, 0], [0, 1, 2]])
