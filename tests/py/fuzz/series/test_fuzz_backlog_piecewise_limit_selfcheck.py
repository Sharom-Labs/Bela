"""Punctured-neighbourhood conditions are not their value at the point."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import ast
import json

import pytest
import sympy_bela.sympy as R
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_ops import outcome
from just.fuzzing._fuzz_self_check import run
from just.referee._referee import acb, arb, precision

CASES = json.loads(
    (Path(__file__).parent / "data" / "piecewise_limit_selfcheck.json").read_text()
)


def with_reviewed_leading_term(sympy, monkeypatch, compute):
    from sympy.core.cache import clear_cache

    clear_cache()
    try:
        with monkeypatch.context() as patch:
            patch.setattr(
                sympy.Piecewise,
                "_eval_as_leading_term",
                reviewed_reference_leading_term,
            )
            return compute()
    finally:
        clear_cache()


def stored_fuzz_outcome(stored, case, *, monkeypatch=None):
    inputs = {key: case[key] for key in ("kind", "op", "arg", "desc")}
    call = "outcome(case, sympy)"
    if monkeypatch is not None:
        call += " with the reviewed punctured Piecewise leading-term rule"

    def refresh():
        import sympy

        if monkeypatch is not None:
            return with_reviewed_leading_term(
                sympy, monkeypatch, lambda: outcome(inputs, sympy)
            )
        return outcome(inputs, sympy)

    return stored(call, inputs, refresh)


def example(lib, kind):
    x = lib.Symbol("x")
    r = lib.Symbol("r", real=True)
    if kind == "linear-hole":
        condition, first, last, expected = lib.Ne(r, x), 1, 0, 1
    elif kind == "isolated-equality":
        condition, first, last, expected = lib.Eq(x, 0), 1, 2, 2
    elif kind == "quadratic-hole":
        condition, first, last, expected = lib.Ne(x**2, r), x + 3, 0, 3
    elif kind == "analytic-hole":
        condition, first, last, expected = lib.Ne(lib.exp(x), r), 1, 0, 1
    elif kind == "fixed-analytic-hole":
        condition, first, last, expected = lib.Ne(lib.exp(x), 1), 1, 0, 1
    elif kind == "nonzero-factor":
        p = lib.Symbol("p", positive=True)
        condition, first, last, expected = lib.Ne(p * x, 0), 1, 0, 1
    elif kind == "complex-hole":
        c = lib.Symbol("c", complex=True)
        condition, first, last, expected = lib.Ne(x**2, c), 1, 0, 1
    else:
        raise AssertionError(kind)
    return x, lib.Piecewise((first, condition), (last, True)), lib.Integer(expected)


@pytest.mark.parametrize(
    "kind",
    [
        "linear-hole",
        "isolated-equality",
        "quadratic-hole",
        "analytic-hole",
        "fixed-analytic-hole",
        "nonzero-factor",
        "complex-hole",
    ],
)
@pytest.mark.parametrize("direction", ["+", "-", "+-"])
def test_isolated_equality_sets_do_not_choose_a_limit_branch(kind, direction):
    x, expression, expected = example(R, kind)
    assert R.limit(expression, x, 0, dir=direction) == expected


@pytest.mark.parametrize(
    "kind",
    [
        "linear-hole",
        "isolated-equality",
        "quadratic-hole",
        "analytic-hole",
        "fixed-analytic-hole",
        "nonzero-factor",
        "complex-hole",
    ],
)
def test_leading_term_uses_a_punctured_germ(kind):
    x, expression, expected = example(R, kind)
    assert expression.as_leading_term(x) == expected


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_original_minimized_and_shared_wrong_certificates(row, stored_sympy_reference):
    raw = stored_fuzz_outcome(stored_sympy_reference, row["case"])
    assert raw == row["sympy"]
    native = outcome(row["case"], R)
    check = run(row["case"], {"sympy": raw, "sympy_bela": native}, budget=3)
    assert check["sympy"]["status"] == "wrong"
    if row["id"] == "linear-hole":
        assert native == ["ok", "Integer(1)"]
        assert check["sympy_bela"]["status"] == "passed"
    else:
        # The original Hurwitz-zeta predicate remains unsupported, not a
        # claimed symbolic answer or a successful mathematical certificate.
        assert native == ["err", "NotImplementedError"]
        assert check["sympy_bela"]["status"] == "unknown"


@pytest.mark.parametrize("unequal", [False, True])
def test_laurent_germs_use_sparse_integer_exponents(unequal):
    x = R.Symbol("x")
    r = R.Symbol("r", real=True)
    condition = R.Ne(1 / x**2, r) if unequal else R.Eq(1 / x**2, r)
    expression = R.Piecewise((1, condition), (2, True))
    expected = R.Integer(1 if unequal else 2)
    assert expression.as_leading_term(x) == expected
    for direction in ("+", "-", "+-"):
        assert R.limit(expression, x, 0, dir=direction) == expected


def test_finite_nonzero_limit_point_uses_the_same_germ_proof():
    x = R.Symbol("x")
    r = R.Symbol("r", real=True)
    expression = R.Piecewise((x + 3, R.Ne(r, x)), (0, True))
    for direction in ("+", "-", "+-"):
        assert R.limit(expression, x, 7, dir=direction) == 10


@pytest.mark.parametrize("identity", [False, True])
def test_raw_products_cannot_invent_sparse_exponents(identity):
    x = R.Symbol("x")
    raw_square = R.Mul(x, x, evaluate=False)
    right = x**2 if identity else x
    condition = R.Ne(raw_square, right, evaluate=False)
    expression = R.Piecewise((1, condition), (2, True))
    try:
        leading = expression.as_leading_term(x)
    except NotImplementedError:
        # A raw noncanonical representation may conservatively be undecided;
        # it must never supply an incorrect polynomial nonidentity proof.
        return
    assert leading == (2 if identity else 1)


@pytest.mark.parametrize("direction, expected", [(0, 2), (1, 2), (-1, 2), (R.I, 1)])
def test_projection_conditions_follow_the_requested_ray(direction, expected):
    x = R.Symbol("x")
    expression = R.Piecewise((1, R.Ne(R.im(x), 0)), (2, True))
    assert expression.as_leading_term(x, cdir=direction) == expected


def test_noncommutative_variable_is_not_cast_to_a_real_ray():
    x, y = R.symbols("x y", commutative=False)
    condition = R.Eq(x * y - y * x, 0, evaluate=False)
    expression = R.Piecewise((1, condition), (2, True))
    assert expression.func == R.Piecewise
    try:
        leading = expression.as_leading_term(x)
    except NotImplementedError:
        return
    # Keeping the exact conditional expression is also conservative; no
    # scalar truth may be invented by projecting a noncommutative variable.
    assert leading == expression


def test_parameter_only_conditions_remain_piecewise():
    x = R.Symbol("x")
    r = R.Symbol("r", real=True)
    expression = R.Piecewise((x**2 + x**3, R.Eq(r, 0)), (1 + x, True))
    expected = R.Piecewise((x**2, R.Eq(r, 0)), (1, True))
    assert expression.as_leading_term(x) == expected


def test_selected_branch_receives_the_original_direction():
    x = R.Symbol("x")
    r = R.Symbol("r", real=True)
    expression = R.Piecewise((R.floor(x), R.Ne(r, x)), (2, True))
    assert expression.as_leading_term(x, cdir=-1) == -1


def test_zero_base_power_reference_series_is_independently_disproved():
    with precision(384):
        # H(z)=psi(z+1)+EulerGamma. At r=0 and every positive x the
        # Piecewise argument is1, not0. These exact constants are separated.
        harmonic_e = (arb(1).exp() + 1).digamma() + arb.const_euler()
        correct = (1 - harmonic_e).cos()
        claimed = harmonic_e.cos()
        assert not correct.overlaps(claimed)
    x = R.Symbol("x")
    r = R.Symbol("r", real=True)
    expression = R.cos(R.Piecewise((0, R.Ne(0, r**x)), (1, True)) - R.harmonic(R.E))
    assert expression.subs({r: 0, x: R.Rational(1, 65536)}) == R.cos(
        1 - R.harmonic(R.E)
    )


def test_parameter_only_branch_cannot_supply_a_false_finite_limit(
    stored_sympy_reference,
):
    # Use SymPy only to read the archived expression for the independent Arb proof.
    import sympy as S

    from just.referee._referee import Evaluator

    row = json.loads(
        (Path(__file__).parent / "data/piecewise_unsafe_default.json").read_text()
    )
    assert row["sympy_before"] == ["err", "NotImplementedError"]
    assert row["native_before"][0] == "ok"
    small_reference = tuple(
        stored_fuzz_outcome(stored_sympy_reference, row["small_control"])
    )
    assert small_reference == tuple(row["small_sympy_before"])
    assert corrected(
        ("limit.piecewise-punctured", "parameter-only-infinite"), small_reference
    ) == tuple(row["reviewed"])
    assert tuple(outcome(row["small_control"], R)) == tuple(row["reviewed"])
    assert stored_fuzz_outcome(stored_sympy_reference, row["case"]) == row["reviewed"]
    assert outcome(row["case"], R) == row["reviewed"]
    x = R.Symbol("x")
    r = R.Symbol("r", real=True)
    control = R.Piecewise((x, R.Eq(r, 1)), (0, True))
    assert R.limit(control.subs(r, 1), x, R.oo) == R.oo
    assert R.limit(control.subs(r, 0), x, R.oo) == 0
    # Exact specialization r=z=1,k=y=0 makes the original numerator
    # x+11/4 for every positive x. Arb certifies -8<D=Ai(5)-8<-7.
    # Hence its true limit is -infinity, not the former finite2/(3D).
    with precision(384):
        denominator = arb(5).airy_ai() - 8
        assert arb(-8) < denominator < arb(-7)
        old = S.sympify(row["native_before"][1], locals=vars(S))
        old = old.subs(
            {
                S.Symbol("r", real=True): 1,
                S.Symbol("k", integer=True): 0,
                S.Symbol("y"): 0,
            }
        )
        claimed = Evaluator({})(old)
        assert claimed.is_finite()
        assert (claimed - acb(2 / (3 * denominator))).contains(0)
        assert arb(-1) < claimed.real < arb(0)


def test_large_sparse_degree_does_not_allocate_a_dense_polynomial():
    x = R.Symbol("x")
    r = R.Symbol("r", real=True)
    expression = R.Piecewise((1, R.Ne(x**1000000000, r)), (0, True))
    assert expression.as_leading_term(x) == 1


def test_an_unknown_coefficient_is_not_assumed_nonzero():
    x = R.Symbol("x")
    r = R.Symbol("r", real=True)
    expression = R.Piecewise((1, R.Ne(r * x, 0)), (0, True))
    # It is 0 if r=0 and 1 otherwise: unconditional 1 is unsound.
    with pytest.raises(NotImplementedError):
        expression.as_leading_term(x)


def test_oscillatory_zeros_are_not_isolated_by_a_polynomial_proof():
    x = R.Symbol("x")
    expression = R.Piecewise((1, R.Ne(R.sin(1 / x), 0)), (0, True))
    with pytest.raises(NotImplementedError):
        expression.as_leading_term(x)


def test_independent_parameter_condition_is_not_discarded_by_limit():
    x, r = R.symbols("x r", real=True)
    expression = R.Piecewise((1, R.Ne(r, 0)), (0, True))
    assert R.limit(expression, x, 0) == expression


def reviewed_reference_leading_term(self, x, logx, cdir):
    """A reference-only algorithm audit, never a native-value replacement."""
    import sympy as S

    if all(x not in condition.free_symbols for _, condition in self.args):
        return S.Piecewise(
            *[
                (branch.as_leading_term(x, logx=logx, cdir=cdir), condition)
                for branch, condition in self.args
            ]
        )
    for branch, condition in self.args:
        if isinstance(condition, (S.Equality, S.Unequality)):
            unequal = isinstance(condition, S.Unequality)
            difference = condition.lhs - condition.rhs
            truth = None
            numerator, denominator = difference.as_numer_denom()
            try:
                np, dp = S.Poly(numerator, x), S.Poly(denominator, x)
                nc, dc = np.all_coeffs(), dp.all_coeffs()
                if all(c.is_finite is True for c in nc + dc) and any(
                    c.is_zero is False for c in dc
                ):
                    if any(c.is_zero is False for c in nc):
                        truth = unequal
                    elif all(c.is_zero is True for c in nc):
                        truth = not unequal
            except S.PolynomialError:
                pass
            if truth is None:
                value = difference.subs(x, 0)
                if value.is_finite is True and difference.is_meromorphic(x, 0) is True:
                    derivative = difference.diff(x).subs(x, 0)
                    if value.is_zero is False or (
                        derivative.is_finite is True and derivative.is_zero is False
                    ):
                        truth = unequal
            if truth is None:
                raise NotImplementedError("Unknown punctured equality germ")
        else:
            truth = condition is S.true or condition.subs(x, 0) is S.true
        if truth:
            return branch.as_leading_term(x)
    raise NotImplementedError("No certified leading branch")


def test_parameter_only_mod_coefficient_reference_audit(
    monkeypatch, stored_sympy_reference
):
    # Read the archived answer for the live Arb proof below, not as an oracle.
    import sympy as S
    from module_namespace import public
    from sympy.functions.elementary.piecewise import ExprCondPair

    from just.referee._referee import Evaluator

    def run_mod(module, expression):
        namespace = public(module)
        namespace.update(
            x=module.Symbol("x"),
            y=module.Symbol("y"),
            p=module.Symbol("p", positive=True),
            k=module.Symbol("k", integer=True),
            r=module.Symbol("r", real=True),
        )
        return module.srepr(eval(expression, namespace))

    row = json.loads(
        (Path(__file__).parent / "data/piecewise_mod_series.json").read_text()
    )
    source = row["expression"]
    call = "sympy.srepr(eval(source, sympy exports with the given symbols))"
    inputs = {
        "source": source,
        "symbols": {
            "x": {},
            "y": {},
            "p": {"positive": True},
            "k": {"integer": True},
            "r": {"real": True},
        },
    }
    raw = stored_sympy_reference(call, inputs, lambda: ["ok", run_mod(S, source)])
    reviewed = stored_sympy_reference(
        call + " with the reviewed punctured Piecewise leading-term rule",
        inputs,
        lambda: with_reviewed_leading_term(
            S, monkeypatch, lambda: ["ok", run_mod(S, source)]
        ),
    )
    assert raw == row["sympy"]
    assert reviewed == row["reviewed"]
    assert ["ok", run_mod(R, source)] == reviewed
    # Independent interior witness: x=1, y=k=2, r=p=2. Both nested Mod
    # quotients are strictly between consecutive integers, so no boundary or
    # branch convention is involved. eta(2)=pi**2/12.
    with precision(384):
        eta = arb.pi() ** 2 / 12
        small = -2 / (3 * arb.pi())
        divisor = small - arb(2).acosh() * (small / arb(2).acosh()).floor()
        numerator = 2 * eta - 21
        true_value = numerator - divisor * (numerator / divisor).floor()
        replacements = {
            S.Symbol("x"): 1,
            S.Symbol("y"): 2,
            S.Symbol("k", integer=True): 2,
            S.Symbol("r", real=True): 2,
            S.Symbol("p", positive=True): 2,
        }
        # We want the archived polynomial part at the proof point, not a
        # new series computation. Remove its one top-level Order term before
        # parsing: constructing Order itself takes a symbolic leading limit.
        polynomial = ast.parse(raw[1], mode="eval").body
        assert (
            isinstance(polynomial, ast.Call)
            and isinstance(polynomial.func, ast.Name)
            and polynomial.func.id == "Add"
        )
        orders = [
            term
            for term in polynomial.args
            if isinstance(term, ast.Call)
            and isinstance(term.func, ast.Name)
            and term.func.id == "Order"
        ]
        assert len(orders) == 1
        polynomial.args.remove(orders[0])
        # The pinned srepr is already a tree of constructor calls. Rebuild
        # it directly rather than round-tripping it through the text parser.
        claimed = eval(
            compile(ast.Expression(polynomial), "<archived series>", "eval"),
            {**vars(S), "ExprCondPair": ExprCondPair, "__builtins__": {}},
        )
        claimed_ball = Evaluator(
            {key: acb(value) for key, value in replacements.items()}
        )(claimed)
        assert not claimed_ball.overlaps(acb(true_value))
        assert (claimed_ball - acb(true_value) + acb(eta)).contains(0)
    key = ("series.piecewise-punctured", "parameter-only-mod-series")
    assert corrected(key, tuple(row["sympy"])) == tuple(row["reviewed"])
    with pytest.raises(AssertionError):
        corrected(key, ("ok", "reference drift"))


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_scoped_reference_algorithm_and_explicit_reviewed_outcomes(
    row, monkeypatch, stored_sympy_reference
):
    case = row["case"]
    raw = tuple(stored_fuzz_outcome(stored_sympy_reference, case))
    assert raw == tuple(row["sympy"])
    expected = corrected(("limit.piecewise-punctured", row["id"]), raw)
    reviewed = stored_fuzz_outcome(
        stored_sympy_reference, case, monkeypatch=monkeypatch
    )
    assert tuple(reviewed) == expected
    assert tuple(outcome(case, R)) == expected
