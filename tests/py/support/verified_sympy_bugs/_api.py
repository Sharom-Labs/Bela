from __future__ import annotations

import hashlib

from integral_answers import assert_correct

from . import (
    ARCH_CORRECTIONS,
    ATAN_MASTER_CORRECTIONS,
    BOOLEAN_INFINITY_CORRECTIONS,
    CABLE_CORRECTIONS,
    CHARPOLY_SORT_CORRECTIONS,
    CONTROL_SERIES_CORRECTIONS,
    CORRECTIONS,
    DECLINED,
    DROPPED_PIECE,
    DROPPED_PIECE_SREPR,
    FLOAT_SECANT_SOLVE_CORRECTIONS,
    FRAC_LIMIT_CORRECTIONS,
    MELLIN_STRIP_CRASHES,
    MINMAX_SOLVE_MASTER_CORRECTIONS,
    MSUBS_INTEGER_CORRECTIONS,
    PIECEWISE_PUNCTURED_CORRECTIONS,
    PREDECREMENT_CORRECTIONS,
    QR_FULL_SPAN_CORRECTIONS,
    QR_ROW_SUPPORT_CORRECTIONS,
    RECIPROCAL_TRIG_ZERO_CORRECTIONS,
    RELATIONAL_NONFINITE_MASTER_CORRECTIONS,
    SOLVE_NONFINITE_CORRECTIONS,
    SOLVESET_DOMAIN_CORRECTIONS,
    SYMSYS_CONSTANT_CORRECTIONS,
    XOR_ENDPOINT_CORRECTIONS,
)


def _digest(value) -> str:
    text = (
        value
        if isinstance(value, str)
        else repr(tuple(value) if isinstance(value, list) else value)
    )
    return hashlib.sha256(text.encode()).hexdigest()


def replaced(key: tuple, expected, actual, integral=None):
    """Expected outcome where verified bugs 8/27 decline SymPy's result: the
    reviewed bela outcome if `actual` is it, after checking that `expected`
    is still the reviewed SymPy outcome. Unlisted keys pass through. With
    `integral`, the integrand and its variable, another antiderivative is
    accepted once it is checked."""
    key = tuple(key)
    if key in MELLIN_STRIP_CRASHES:
        assert expected == "ERR AttributeError", (
            f"reviewed SymPy reference drifted: {key}"
        )
        result = MELLIN_STRIP_CRASHES[key]
        if integral is not None and actual != result:
            assert_correct(*integral, actual)
            return actual
        assert actual == result, f"reviewed native antiderivative drifted: {key}"
        return result
    entry = DECLINED.get(key)
    if entry is None:
        return expected
    sympy_digest, bela_digest = entry
    assert _digest(expected) == sympy_digest, f"reviewed SymPy reference drifted: {key}"
    if integral is not None and _digest(actual) != bela_digest:
        assert_correct(*integral, actual)
        return actual
    assert _digest(actual) == bela_digest, (
        f"bela outcome differs from the reviewed one: {key}"
    )
    return actual


def _kept_piece(text: str, keep: int):
    import sympy
    from sympy.functions.elementary.piecewise import ExprCondPair

    piecewise = eval(text, {**vars(sympy), "ExprCondPair": ExprCondPair})
    assert isinstance(piecewise, sympy.Piecewise) and len(piecewise.args) == 2
    assert piecewise.args[1].cond == sympy.true
    return sympy.srepr(piecewise.args[keep].expr)


def corrected_srepr(key: tuple, expected: str) -> str:
    """bela's expected `srepr` for a reference `srepr` string under `key`."""
    entry = DROPPED_PIECE_SREPR.get(tuple(key))
    if entry is None:
        return expected
    digest, keep = entry
    actual = hashlib.sha256(expected.encode()).hexdigest()
    assert actual == digest, f"reviewed SymPy reference drifted: {key}"
    return _kept_piece(expected, keep)


def corrected(key: tuple, expected):
    """bela's expected outcome for a reference `expected` under `key`."""
    generic = CORRECTIONS.get(tuple(key))
    if generic is not None:
        wrong, right = generic
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    master_minmax = MINMAX_SOLVE_MASTER_CORRECTIONS.get(tuple(key))
    if master_minmax is not None:
        old, adopted = master_minmax
        assert tuple(expected) == old, f"reviewed SymPy reference drifted: {key}"
        return adopted
    master_relational = RELATIONAL_NONFINITE_MASTER_CORRECTIONS.get(tuple(key))
    if master_relational is not None:
        old, adopted = master_relational
        assert tuple(expected) == old, f"reviewed SymPy reference drifted: {key}"
        return adopted
    boolean = BOOLEAN_INFINITY_CORRECTIONS.get(tuple(key))
    if boolean is not None:
        wrong, right = boolean
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    master_atan = ATAN_MASTER_CORRECTIONS.get(tuple(key))
    if master_atan is not None:
        old, adopted = master_atan
        assert tuple(expected) == old, f"reviewed SymPy reference drifted: {key}"
        return adopted
    punctured = PIECEWISE_PUNCTURED_CORRECTIONS.get(tuple(key))
    if punctured is not None:
        wrong, reviewed = punctured
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return reviewed
    fractional = FRAC_LIMIT_CORRECTIONS.get(tuple(key))
    if fractional is not None:
        wrong, right = fractional
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    domain = SOLVESET_DOMAIN_CORRECTIONS.get(tuple(key))
    if domain is not None:
        wrong, right = domain
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    float_secant = FLOAT_SECANT_SOLVE_CORRECTIONS.get(tuple(key))
    if float_secant is not None:
        wrong, right = float_secant
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    full_span = QR_FULL_SPAN_CORRECTIONS.get(tuple(key))
    if full_span is not None:
        wrong, right = full_span
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    substitution = MSUBS_INTEGER_CORRECTIONS.get(tuple(key))
    if substitution is not None:
        wrong, right = substitution
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    support = QR_ROW_SUPPORT_CORRECTIONS.get(tuple(key))
    if support is not None:
        wrong, right = support
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    predecrement = PREDECREMENT_CORRECTIONS.get(tuple(key))
    if predecrement is not None:
        wrong, right = predecrement
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    endpoint = XOR_ENDPOINT_CORRECTIONS.get(tuple(key))
    if endpoint is not None:
        wrong, right = endpoint
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    reciprocal = RECIPROCAL_TRIG_ZERO_CORRECTIONS.get(tuple(key))
    if reciprocal is not None:
        wrong, right = reciprocal
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    control = CONTROL_SERIES_CORRECTIONS.get(tuple(key))
    if control is not None:
        digest, right = control
        actual = hashlib.sha256(repr(tuple(expected)).encode()).hexdigest()
        assert actual == digest, f"reviewed SymPy reference drifted: {key}"
        return right
    correction = CHARPOLY_SORT_CORRECTIONS.get(tuple(key))
    if correction is None:
        correction = SYMSYS_CONSTANT_CORRECTIONS.get(
            tuple(key),
            CABLE_CORRECTIONS.get(tuple(key), ARCH_CORRECTIONS.get(tuple(key))),
        )
    if correction is not None:
        wrong, right = correction
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    if tuple(key) in SOLVE_NONFINITE_CORRECTIONS:
        wrong, right = SOLVE_NONFINITE_CORRECTIONS[tuple(key)]
        assert tuple(expected) == wrong, f"reviewed SymPy reference drifted: {key}"
        return right
    entry = DROPPED_PIECE.get(tuple(key))
    if entry is None:
        return expected
    digest, keep = entry
    actual = hashlib.sha256(repr(tuple(expected)).encode()).hexdigest()
    assert actual == digest, f"reviewed SymPy reference drifted: {key}"
    status, text = expected
    return status, _kept_piece(text, keep)


def corrected_weyl_matrix(rank, word, expected, normalize):
    """Bug 29: pin the wrong E reflection, then use its defining simple root."""
    if expected[0] != "ok":
        return expected
    import sympy as sp
    from sympy.liealgebras.weyl_group import WeylGroup

    group = WeylGroup(f"E{rank}")
    old = (
        sp.Matrix(
            [
                [3, 1, 1, 1, 1, 1, 1, -1],
                [1, 3, -1, -1, -1, -1, 1, -1],
                [1, -1, 3, -1, -1, -1, -1, 1],
                [1, -1, -1, 3, -1, -1, -1, 1],
                [1, -1, -1, -1, 3, -1, -1, 1],
                [1, -1, -1, -1, -1, 3, -1, 1],
                [1, -1, -1, -1, -1, -1, -3, 1],
                [1, -1, -1, -1, -1, -1, -1, 3],
            ]
        )
        / 4
    )
    assert group.matrix_form("r1") == old, (
        "upstream E reflection changed: review bug 29"
    )
    root = sp.Matrix([1, -1, -1, -1, -1, -1, -1, 1]) / 2
    fixed = sp.eye(8) - 2 * root * root.T / root.dot(root)
    old_product = sp.eye(8)
    fixed_product = sp.eye(8)
    for character in list(word)[1::3]:
        index = int(character)
        generator = group.matrix_form(f"r{index}")
        old_product *= generator
        fixed_product *= fixed if index == 1 else generator
    assert expected == ("ok", normalize(old_product)), "unreviewed E reference outcome"
    return ("ok", normalize(fixed_product))
