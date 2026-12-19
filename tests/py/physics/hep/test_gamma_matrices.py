"""Gamma matrix simplification (Kahane's algorithm) and traces match
SymPy. (`GammaMatrix`'s `comm=None` argument is a symbol here, so printed
forms rather than `srepr` are compared.)"""

import ast
import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _env(m):
    gm = importlib.import_module(m.__name__ + ".physics.hep.gamma_matrices")
    tt = importlib.import_module(m.__name__ + ".tensor.tensor")
    idx = tt.tensor_indices("i0:6", gm.LorentzIndex)
    p, q = tt.tensor_heads("p, q", [gm.LorentzIndex])
    return gm, tt, gm.GammaMatrix, idx, p, q


CASES = {
    "kahane_four": lambda gm, G, i, p, q: gm.kahane_simplify(
        G(i[0]) * G(i[1]) * G(i[2]) * G(-i[0])
    ),
    "kahane_lead": lambda gm, G, i, p, q: gm.kahane_simplify(
        G(i[4]) * G(i[0]) * G(i[1]) * G(-i[0]) * G(i[2])
    ),
    "kahane_nested": lambda gm, G, i, p, q: gm.kahane_simplify(
        G(i[0]) * G(i[1]) * G(-i[1]) * G(-i[0])
    ),
    "kahane_sum": lambda gm, G, i, p, q: gm.kahane_simplify(
        G(i[0]) * G(-i[0]) * G(i[1]) + G(i[2]) * G(i[1]) * G(-i[2])
    ),
    "simplify_mixed": lambda gm, G, i, p, q: gm.simplify_gamma_expression(
        p(i[3]) * G(i[0]) * G(i[1]) * G(-i[0])
    ),
    "single_line": lambda gm, G, i, p, q: gm._simplify_single_line(
        G(i[0]) * p(-i[0]) * G(i[1]) * G(-i[1])
    ),
    "trace_six": lambda gm, G, i, p, q: gm.gamma_trace(
        G(i[0]) * G(i[1]) * G(i[2]) * G(i[3]) * G(i[4]) * G(i[5])
    ),
    "trace_momenta": lambda gm, G, i, p, q: gm.gamma_trace(
        p(i[0])
        * G(-i[0])
        * q(i[1])
        * G(-i[1])
        * p(i[2])
        * G(-i[2])
        * q(i[3])
        * G(-i[3])
    ),
    "trace_sum": lambda gm, G, i, p, q: gm.gamma_trace(
        G(i[0]) * G(i[1]) + 3 * G(i[1]) * G(i[0])
    ),
    "gpgp": lambda gm, G, i, p, q: gm.simplify_gpgp(
        G(i[0]) * p(-i[0]) * G(i[1]) * p(-i[1]) * G(i[2])
    ),
    "gpgp_unsorted": lambda gm, G, i, p, q: gm.simplify_gpgp(
        G(i[0]) * p(-i[0]) * q(i[1]) * G(-i[1]), False
    ),
    "extract": lambda gm, G, i, p, q: gm.extract_type_tens(
        2 * p(i[0]) * G(-i[0]) * G(i[1]), G
    ),
    "extract_error": lambda gm, G, i, p, q: gm.extract_type_tens(G(i[0]) + p(i[0]), G),
    "kahane_coeff_error": lambda gm, G, i, p, q: gm.kahane_simplify(
        2 * G(i[0]) * G(-i[0])
    ),
}


def _outcome(m, case):
    gm, tt, G, idx, p, q = _env(m)
    try:
        r = CASES[case](gm, G, idx, p, q)
    except Exception as e:  # noqa: BLE001 - every error is compared
        return "ERR", type(e).__name__
    vals = r if isinstance(r, tuple) else (r,)
    out = []
    for v in vals:
        c = tt.canon_bp(v) if isinstance(v, tt.TensExpr) else v
        out.append((type(v).__name__, str(c)))
    return out


@pytest.mark.parametrize("case", sorted(CASES))
def test_gamma_matrices_match_sympy(case, stored_sympy_reference):
    actual = _outcome(sympy_bela, case)
    if case == "trace_six":
        expected = ast.literal_eval(
            stored_sympy_reference(
                "gamma_trace: canonical tensor form and type",
                {"product": "G(i0)*G(i1)*G(i2)*G(i3)*G(i4)*G(i5)"},
                lambda: repr(_outcome(sympy, case)),
            )
        )
    else:
        expected = _outcome(sympy, case)
    assert actual == expected


def test_matrix_times_tensor_defers_to_tensor():
    def run(m):
        _gm, _tt, _g, idx, p, _q = _env(m)
        e = m.eye(2) * p(idx[0])
        f = p(idx[0]) * m.eye(2)
        return type(e).__name__, str(e), type(f).__name__, str(f)

    assert run(sympy_bela) == run(sympy)
