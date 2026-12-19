"""Use independent exact obligations on actual reference objects, not a CAS vote."""

from just.fuzzing import _fuzz_algebra_checks as alg
from just.fuzzing import _fuzz_interval_proofs as intervals
from just.fuzzing._fuzz_extended_checks import bad, good, rational, unknown


def reference_check(m, captures):
    if len(captures) != 1:
        return unknown("reference result unavailable")
    adapter, op, args, kw, result = captures[0]
    try:
        row = obligation(m, adapter, op, args, kw, result)
    except (AttributeError, TypeError, ValueError, NotImplementedError):
        return unknown("outside exact reference-check fragment")
    if row["kind"] == "refuted":
        return {
            **row,
            "counterexample": repr(row["counterexample"]),
            "result": repr(result),
        }
    return row


def obligation(m, adapter, op, args, kw, result):
    if not args or adapter != "python":
        return unknown("not a successful scalar or matrix result")
    e, *rest = args
    if op == "classify_ode" and not rest and not kw:
        return affine_ode_hints(m, e, result)
    if op == "nullspace" and not rest and not kw:
        return rounded_nullspace(m, e, result)
    if op == "NaN.sort_key" and e is m.nan and not rest and not kw:
        prefix = ((1, 0, "Number"), (0, ()), ())
        if result == (*prefix, -m.oo):
            return good()
        if result == (*prefix, m.nan):
            # A finite integer has the same leading fields; tuple
            # ordering reaches the NaN coefficient and raises.
            return bad(
                "nan-ordering-key-is-not-comparable",
                compare_to=0,
                failure="Invalid NaN comparison",
            )
    if (
        op in ("set_union", "set_intersect", "set_complement")
        and len(rest) == 1
        and not kw
    ):
        from just.fuzzing._fuzz_set_partition import check

        return check(m, op, e, rest[0], result)
    if op == "subs.affine_piecewise_endpoint" and len(rest) == 1 and not kw:
        # The raw descriptor is observed before any constructor can fold
        # Eq(x, x-k). At either signed infinity, subtracting k leaves x.
        actual = rational(result)
        return good() if actual == e else bad("affine-equality-at-infinity", expected=e)
    if op == "diff" and len(rest) == 1 and not kw and e.func == m.Pow:
        (x,) = rest
        base, exponent = e.args
        if (
            type(x) is m.Symbol
            and not x._assumptions_orig
            and type(base) is m.Symbol
            and base._assumptions_orig == {"commutative": False}
            and exponent == x
            and result in (m.Derivative(e, x), e * m.log(base))
        ):
            # With a fixed logarithm L of the constant operator, its
            # power is exp(x*L). L commutes with every term of that
            # series. A held derivative denotes the same germ as its
            # evaluation, without any rule for a varying operator base.
            return {**good(), "scope": "constant-operator-logarithm-germ"}
    if op == "diff" and len(rest) == 2 and not kw:
        if (proof := compound_mixed_partial(m, e, rest, result)) is not None:
            return proof
    if op == "CoordinateSymbol.chart_identity" and not rest and not kw:
        # Two distinct named charts cannot own the same coordinate object.
        expected = [False, True, True]
        return (
            good()
            if result == expected
            else bad("coordinate-chart-identity", expected=expected, returned=result)
        )
    if op == "Quaternion.log" and not rest and not kw:
        if type(e).__name__ == type(result).__name__ == "Quaternion":
            a, b, c, d = map(rational, e.args)
            if a > 0 and (b, c, d) == (0, 0, 0):
                expected = (
                    m.log(m.Rational(a.numerator, a.denominator)),
                    m.S.Zero,
                    m.S.Zero,
                    m.S.Zero,
                )
                if result.args == expected:
                    return good()
                if any(v == m.nan for v in result.args):
                    return bad(
                        "quaternion-log-positive-real-axis", expected=repr(expected)
                    )
        return unknown("not a positive scalar quaternion logarithm")
    if (
        op == "AlternatingGroup"
        and type(e) is int
        and 1 <= e <= 2
        and not rest
        and not kw
    ):
        if type(result).__name__ == "PermutationGroup":
            generators = tuple(tuple(g.array_form) for g in result.generators)
            if result.degree == e and all(g == tuple(range(e)) for g in generators):
                return good()
            return bad(
                "alternating-group-action",
                expected_degree=e,
                degree=result.degree,
                generators=generators,
            )
    if op == "bfs_identity_search" and rest == [1, 8] and not kw:
        if (
            type(e) is list
            and len(e) == 1
            and type(e[0]).__name__ == "TGate"
            and e[0].args == (0,)
        ):
            # diag(1, exp(i*pi/4)): its first scalar power is exactly 8.
            if type(result) is set and len(result) == 1:
                entry = next(iter(result))
                if type(entry).__name__ == "GateIdentity" and entry.args == (e[0],) * 8:
                    return good()
            if type(result) is set and not result:
                return bad("missing-t-circuit-identity", length=8)
    if op == "is_scalar_nonsparse_matrix" and rest == [1, False] and not kw:
        if (
            isinstance(e, (tuple, m.Tuple))
            and len(e) == 1
            and type(e[0]).__name__ == "UGate"
        ):
            sites, matrix = e[0].args
            if (
                tuple(sites) == (0,)
                and isinstance(matrix, m.MatrixBase)
                and matrix.shape == (2, 2)
            ):
                if all(rational(v) == 0 for v in matrix) and type(result) is bool:
                    return good() if result else bad("zero-circuit-is-scalar", scalar=0)
    if op == "matrix_to_density" and not rest and not kw:
        return density_projector(m, e, result)
    if op == "wigner_9j" and len(args) == 9 and set(kw) <= {"prec"}:
        return wigner_precision(args, kw.get("prec"), result)
    if op == "risch.laurent_series" and len(rest) == 4 and not kw:
        return laurent_double_poles(m, e, *rest, result)
    if op == "risch.recognize_log_derivative" and len(rest) == 2 and set(kw) <= {"z"}:
        d, tower = rest
        x, t = tower.x, tower.t
        if (
            type(x) is m.Symbol
            and type(t) is m.Symbol
            and x != t
            and len(tower.T) == len(tower.D) == 2
            and tuple(tower.T) == (x, t)
            and tower.D[0].as_expr() == 1
            and tower.D[1].as_expr() == 1 / x
            and e.gens == d.gens == (t,)
            and e.as_expr() == 1
            and d.as_expr() == t + 1
            and type(result) is bool
        ):
            # At t=-1 a rational logarithmic derivative has residue
            # multiplicity * D(t+1) = multiplicity/x. Residue 1
            # would require the integer multiplicity to equal x.
            return (
                bad("nonconstant-log-residue", required_multiplicity=str(x))
                if result
                else good()
            )
    if op == "DMP.sub_ground" and len(rest) == 1 and not kw:
        return dmp_sub_ground(e, rest[0], result)
    if op == "asech.fdiff" and (not rest or rest == [1]) and not kw:
        if e.func == m.asech and len(e.args) == 1:
            (x,) = e.args
            if isinstance(x, m.Symbol) and not x._assumptions_orig:
                principal = -m.sqrt(1 / (x + 1)) / (x * m.sqrt(1 - x))
                if result == principal:
                    # For acosh(1/x), the derivative squared is
                    # 1/(x**2*(1-x**2)), as is principal**2. Both are
                    # analytic and nonvanishing on each open half-plane;
                    # their ratio is a constant sign on each. The sign
                    # agrees by continuity from the real interval (0,1).
                    # On the other real intervals differentiate the
                    # principal values i*acos(1/x) (|x|>1) and
                    # acosh(-1/x)+i*pi (-1<x<0) along the real line;
                    # the split radicals select exactly these signs.
                    return {**good(), "scope": "principal-asech-derivative-germ"}
                # Along the real interval x < -1, asech(x) is i*acos(1/x).
                # Its real-direction derivative at -2 is i*sqrt(3)/6.
                at = m.Integer(-2)
                expected = m.I * m.sqrt(3) / 6
                if result.xreplace({x: at}) == -expected:
                    return bad(
                        "asech-derivative-branch-sign", at=-2, expected=str(expected)
                    )
        return unknown("no global derivative certificate")
    if op == "combine_kronecker" and not rest and not kw:
        if e.func == m.MatAdd and len(e.args) == 2:
            left, right = e.args
            if all(
                v.func == m.KroneckerProduct and len(v.args) == 2 for v in (left, right)
            ):
                a, b = left.args
                c, d = right.args
                if (
                    a == c
                    and len({a, b, d}) == 3
                    and all(
                        isinstance(v, m.MatrixSymbol) and v.shape == (2, 2)
                        for v in (a, b, d)
                    )
                ):
                    # Entrywise distributivity. At A=B=I, C=0, entry (0,0) is 1, not 2.
                    expected = m.KroneckerProduct(a, b + d)
                    if result == expected:
                        return good()
                    if result == 2 * expected:
                        return bad(
                            "kronecker-sum-double-counted",
                            entry=(0, 0),
                            expected=1,
                            returned=2,
                        )
    if op == "remove_identity_matrices" and not rest and not kw:
        return contracted_identity(m, e, result)
    if op == "get_rank" and not rest and not kw:
        if type(e).__name__ == "MatrixElement" and len(e.args) == 3:
            parent, row, col = e.args
            if (
                isinstance(parent, m.MatrixSymbol)
                and row.is_Integer
                and col.is_Integer
                and all(d.is_Integer for d in parent.shape)
                and 0 <= row < parent.shape[0]
                and 0 <= col < parent.shape[1]
            ):
                # Indexing both axes consumes both; no free axis remains.
                return (
                    good()
                    if rational(result) == 0
                    else bad("matrix-element-rank", expected=0)
                )
        return unknown("not a scalar entry of a bounded-shape matrix symbol")
    if op == "PermutationGroup.is_normal" and len(rest) == 1 and set(kw) <= {"strict"}:
        return group_normality(e, rest[0], kw.get("strict", True), result)
    if op == "WeylGroup.matrix_form" and len(rest) == 1 and not kw:
        return e_reflection_matrix(m, e, rest[0], result)
    if op == "WeylGroup.element_order" and len(rest) == 1 and not kw:
        return g2_order(e, rest[0], result)
    if op == "Quaternion.exp" and not rest and not kw:
        return rational_quaternion_exponential(m, e, result)
    if op == "Series.doit" and not rest and not kw:
        return state_space_series(e, result)
    if op == "assumptions" and not rest:
        if (
            kw.get("fact") == "held-zero-product"
            and e.func == m.Pow
            and e.base == -m.cos(m.GoldenRatio)
            and e.exp.is_Rational is True
            and isinstance(result, list)
            and len(result) == 3
        ):
            # pi/2 < GoldenRatio < pi, so the power base is strictly
            # positive and its rational power is finite; 0 times it is 0.
            if any(value is False for value in result):
                return bad("finite-zero-product", returned=repr(result))
            return (
                good()
                if all(value is True for value in result)
                else unknown("some facts not decided")
            )
        if (
            kw.get("fact") == "coth-asin-warmed"
            and e.func == m.asin
            and e.args[0].func == m.coth
            and rational(e.args[0].args[0]) > 0
        ):
            # coth(t) = 1 + 2/(exp(2*t) - 1) > 1 for t > 0.
            # The finite principal inverse sine is therefore not real.
            if result is True:
                return bad("asin-coth-realness", argument=repr(e.args[0].args[0]))
            return good() if result is False else unknown("realness not decided")
        return infinite_complex_sum(m, e, kw.get("fact"), result)
    if op == "series" and not kw and len(rest) == 3:
        if (proof := scaled_sinc_germ(m, e, *rest, result)) is not None:
            return proof
    if op == "Expr._eval_nseries" and not kw:
        return constant_sinc_hook(m, e, rest, result)
    if op == "Expr.nseries" and not kw:
        return constant_sinc_branch(m, e, rest, result)
    if op == "apart" and len(rest) == 1 and not kw:
        from just.fuzzing._fuzz_apart_infinity import check_affine_product

        if (proof := check_affine_product(m, e, rest[0], result)) is not None:
            return proof
    if op == "limit":
        # Legacy expression dispatch captures the direction positionally.
        if len(rest) == 3 and not kw:
            rest, kw = rest[:2], {"dir": rest[2]}
        return (
            piecewise_limit(m, e, rest, kw, result)
            or fractional_part_limit(m, e, rest, kw, result)
            or exponential_floor_limit(m, e, rest, kw, result)
            or oscillatory_falling_factorial_limit(m, e, rest, kw, result)
            or modular_acos_limit_at_one(m, e, rest, kw, result)
            or rational_base_limit_at_infinity(m, e, rest, kw, result)
            or parameter_base_limit_at_negative_infinity(m, e, rest, kw, result)
            or symbolic_power_limit_at_one(m, e, rest, kw, result)
            or zero_imaginary_slope_limit(m, e, rest, kw, result)
            or zero_asin_power_slope_limit(m, e, rest, kw, result)
            or imaginary_sinc_infinity(m, e, rest, kw, result)
            or unit_bessel_power_limit(m, e, rest, kw, result)
            or negative_minimum_log_power_limit(m, e, rest, kw, result)
            or integer_slope_tangent_infinity(m, e, rest, kw, result)
            or legendre_affine_limit(m, e, rest, kw, result)
            or logarithmic_integral_limit(m, e, rest, kw, result)
            or unknown("no finite germ proof")
        )
    if (
        op == "solve_univariate_inequality"
        and len(rest) == 1
        and kw == {"relational": False}
    ):
        return shifted_polynomial_region(m, e, rest[0], result)
    if op == "solveset" and len(rest) == 1 and set(kw) <= {"domain"}:
        from just.fuzzing._fuzz_cyclotomic_roots import scaled_degree_eight
        from just.fuzzing._fuzz_elementary_solve import (
            bessel_reciprocal_binomial,
            closed_cosine_quartic,
            degree_hundred_binomial,
            dyadic_binomial,
            integer_parameter_binomial,
            rational_parameter_cubic,
            reciprocal_acoth_roots,
            reciprocal_parameter_binomial,
            vanishing_product_coefficient,
        )

        proof = (
            vanishing_product_coefficient(m, e, rest[0], kw, result)
            or closed_cosine_quartic(m, e, rest[0], kw, result)
            or degree_hundred_binomial(m, e, rest[0], kw, result)
            or bessel_reciprocal_binomial(m, e, rest[0], kw, result)
            or dyadic_binomial(m, e, rest[0], kw, result)
            or reciprocal_parameter_binomial(m, e, rest[0], kw, result)
            or reciprocal_acoth_roots(m, e, rest[0], kw, result)
            or rational_parameter_cubic(m, e, rest[0], kw, result)
        )
        if proof is None:
            proof = integer_parameter_binomial(m, e, rest[0], kw, result)
        if proof is None:
            proof = scaled_degree_eight(m, e, rest[0], kw, result)
        if proof is None:
            proof = finite_plane_polynomial(m, e, rest[0], kw, result)
        if proof is None:
            proof = nonfinite_elementary_roots(m, e, rest[0], kw, result)
        if proof is not None:
            return proof
    if (
        op == "solveset"
        and len(rest) == 1
        and set(kw) <= {"domain"}
        and e.func in (m.sec, m.csc)
        and isinstance(rest[0], m.Symbol)
    ):
        # Wherever defined, the reciprocal of a finite sine/cosine
        # has nonzero numerator. Its poles are not solutions.
        if result == m.S.EmptySet:
            return good()
        if isinstance(result, m.FiniteSet) and result.args:
            return bad("reciprocal-trig-zero", returned=repr(result))
    if op == "MatrixBase.QRdecomposition" and not rest and not kw:
        if isinstance(e, m.MatrixBase) and any(
            v in (m.nan, m.zoo, m.oo, -m.oo) for v in e
        ):
            return {
                "kind": "outside-domain",
                "reason": "QR requires a matrix over finite real or complex scalars",
            }
        if isinstance(e, m.MatrixBase) and any(
            v.has(m.nan, m.zoo, m.oo, -m.oo) for v in e
        ):
            return unknown(
                "input contains nonfinite atoms outside the scalar QR domain"
            )
        if isinstance(result, (tuple, list, m.Tuple)) and len(result) == 2:
            q, r = result
            if isinstance(q, m.MatrixBase) and 0 < q.rows <= 8 and 0 < q.cols <= 8:
                rows = sum(
                    any(q[i, j] != m.S.Zero for j in range(q.cols))
                    for i in range(q.rows)
                )
                # Every column lies in the same coordinate subspace. Rank
                # cannot exceed its dimension, irrespective of assumptions.
                if rows < q.cols:
                    return bad("qr-orthonormality-rank", support=rows, columns=q.cols)
            if (proof := one_row_power_qr(m, e, q, r)) is not None:
                return proof
            return (
                closed_dyadic_qr_reconstruction(m, e, q, r)
                or affine_float_pivot_qr(m, e, q, r)
                or rank_one_affine_qr(m, e, q, r)
                or euler_gamma_pivot_qr(m, e, q, r)
                or pi_affine_pivot_qr(m, e, q, r)
                or complex_ratio_pivot_qr(m, e, q, r)
                or integer_affine_qr(m, e, q, r)
                or rational_qr(m, e, q, r)
            )
        return unknown("orthonormality or reconstruction not proved")
    if op == "simplify" and not rest and not kw:
        from just.fuzzing._fuzz_raw_boolean import shared_infinity_cut

        if (proof := shared_infinity_cut(m, e, result)) is not None:
            return proof
    if (
        op in ("simplify", "simplify_logic", "to_cnf")
        and not rest
        and not kw
        and isinstance(e, m.logic.boolalg.Boolean)
    ):
        from just.fuzzing._fuzz_boolean_partition import check, propositional
        from just.fuzzing._fuzz_raw_boolean import xor_threshold

        return (
            propositional(m, e, result)
            or xor_threshold(m, e, result)
            or check(m, e, result)
        )
    if op == "simplify" and not rest and not kw:
        if (verdict := cosh_interval_image(m, e, result)) is not None:
            return verdict
    if op == "simplify" and not rest and not kw and e.func in (m.ff, m.rf):
        if (verdict := factorial_infinite_specialization(m, e, result)) is not None:
            return verdict
    if op == "roots":
        from just.fuzzing._fuzz_algebraic_roots import check, rounded_sextic

        if (
            proof := check(m, e, rest, kw, result)
            or rounded_sextic(m, e, rest, kw, result)
        ) is not None:
            return proof
    if op in ("cancel", "together") and not rest and not kw:
        from just.fuzzing._fuzz_laurent_identity import check

        if (verdict := check(m, e, result)) is not None:
            return verdict
    if op in alg.OPS:
        return alg.check(m, op, e, rest, kw, result)
    if op in ("Poly.gcd", "Poly.resultant"):
        from just.fuzzing._fuzz_more_checks import poly_check

        return poly_check(m, op, e, rest, kw, result)
    if op.startswith("MatrixBase.") and not kw and not rest:
        from just.fuzzing._fuzz_extended_checks import matrix

        return matrix(m, op.split(".")[-1], e, result)
    if op in ("powsimp", "expand_log", "logcombine") and not kw and not rest:
        from just.fuzzing._fuzz_more_checks import _formal_log, _formal_powers

        a, b = (
            (_formal_powers(m, e), _formal_powers(m, result))
            if op == "powsimp"
            else (_formal_log(m, e, [128]), _formal_log(m, result, [128]))
        )
        return good() if a == b else unknown("forms not proved equal")
    if op in ("integrate", "manualintegrate") and len(rest) == 1 and not kw:
        if (
            proof := central_scale_noncommutative_primitive(m, e, rest[0], result)
        ) is not None:
            return proof
        if (proof := beta_shift_log_primitive(m, e, rest[0], result)) is not None:
            return proof
        if (proof := log_power_primitive(m, e, rest[0], result)) is not None:
            return proof
        from just.fuzzing._fuzz_affine_radical import check

        if (proof := check(m, e, rest[0], result)) is not None:
            return proof
        if (proof := meijer_sign_primitive(m, e, rest[0], result)) is not None:
            return proof
        if (proof := secant_primitive(m, op, e, rest[0], result)) is not None:
            return proof
    if op == "solve" and len(rest) == 1 and not kw:
        from just.fuzzing._fuzz_cyclotomic_roots import positive_scale_binomial
        from just.fuzzing._fuzz_elementary_solve import (
            affine_log_zero_scale,
            beta_power_zero_candidate,
            bessel_zero_scale_roots,
            cancellation_biquadratic,
            eta_cubic_rounding,
            integer_seventh_root_fiber,
            log_scaled_binomial,
            nested_sinh_exp_roots,
            parallel_min_roots,
            principal_three_halves_candidate_orbit,
            real_offset_quartic,
            real_scale_polygamma,
            reciprocal_square_root_roots,
            reciprocal_tanh_strip,
            singular_product_roots,
            tangent_scale_plateau,
        )

        if (
            proof := eta_cubic_rounding(m, e, rest[0], result)
            or positive_scale_binomial(m, e, rest[0], result)
            or reciprocal_square_root_roots(m, e, rest[0], result)
            or reciprocal_tanh_strip(m, e, rest[0], result)
            or tangent_scale_plateau(m, e, rest[0], result)
            or log_scaled_binomial(m, e, rest[0], result)
            or nested_sinh_exp_roots(m, e, rest[0], result)
            or bessel_zero_scale_roots(m, e, rest[0], result)
            or affine_log_zero_scale(m, e, rest[0], result)
            or principal_three_halves_candidate_orbit(m, e, rest[0], result)
            or integer_seventh_root_fiber(m, e, rest[0], result)
            or beta_power_zero_candidate(m, e, rest[0], result)
            or cancellation_biquadratic(m, e, rest[0], result)
            or singular_product_roots(m, e, rest[0], result)
            or parallel_min_roots(m, e, rest[0], result)
            or real_scale_polygamma(m, e, rest[0], result)
            or real_offset_quartic(m, e, rest[0], result)
            or logarithmic_zero_candidate(m, e, rest[0], result)
            or nonfinite_product_roots(m, e, rest[0], result)
            or secant_roots(m, e, rest[0], result)
            or max_branch_root(m, e, rest[0], result)
        ) is not None:
            return proof
    if (
        op == "solve"
        and len(rest) == 1
        and not kw
        and isinstance(result, (list, tuple))
        and e.has(m.Piecewise)
    ):
        return intervals.roots(m, e, rest[0], result) or unknown(
            "interval proof unavailable"
        )
    if op == "dsolve" and len(rest) == 1 and not kw and isinstance(result, m.Equality):
        AppliedUndef = m.core.function.AppliedUndef
        f = rest[0]
        if not isinstance(f, AppliedUndef) or f != result.lhs or len(f.args) != 1:
            return unknown("not explicit ODE family")
        (x,) = f.args
        d = f.diff(x)
        jet = m.Dummy("jet")
        remainder = e.xreplace({d: jet}) - jet
        if remainder.has(jet, m.Derivative, AppliedUndef) or not d in e.atoms(
            m.Derivative
        ):
            return unknown("not derivative-only first order")
        constants = result.rhs.free_symbols - e.free_symbols - {x}
        if len(constants) != 1:
            return unknown("unchecked arbitrary constant")
        c = next(iter(constants))
        if (
            not isinstance(c, m.Symbol)
            or c._assumptions_orig
            or c not in m.Add.make_args(result.rhs)
            or (result.rhs - c).has(c)
        ):
            return unknown("unchecked arbitrary constant")
        e, rest, result = -remainder, [x], result.rhs - c
        op = "integrate"
    if (
        op in ("integrate", "rubi_integrate")
        and len(rest) == 1
        and not kw
        and isinstance(result, m.Expr)
    ):
        if isinstance(rest[0], m.Symbol):
            x = rest[0]
            from just.fuzzing._fuzz_risch_float_power import check as held_risch_power
            from just.fuzzing._fuzz_risch_float_power import (
                check_shifted_rational_primitive,
                check_single_finite_piecewise_primitive,
            )

            if (proof := held_risch_power(m, e, x, result)) is not None:
                return proof
            if e.has(m.Piecewise) or result.has(m.Piecewise):
                return (
                    check_single_finite_piecewise_primitive(m, e, x, result)
                    or degenerate_exp_primitive(m, e, x, result)
                    or intervals.laurent_forcing_primitive(m, e, x, result)
                    or intervals.primitive(m, e, x, result)
                    or unknown("interval proof unavailable")
                )
            if (e.free_symbols | result.free_symbols) - {x}:
                pole = dropped_cotangent_pole(m, e, x, result)
                return (
                    pole
                    or check_shifted_rational_primitive(m, e, x, result)
                    or dyadic_affine_log_primitive(m, e, x, result)
                    or parametric_primitive(m, e, x, result)
                )
            p = intervals.polynomial(m, e, x)
            q = intervals.polynomial(m, result, x)
            from fractions import Fraction

            derivative = alg.trim(
                [i * v for i, v in enumerate(q) if i] or [Fraction(0)]
            )
            if p == derivative:
                return good()
            for x0 in range(max(len(p), len(derivative))):
                a, b = alg.evaluate(p, x0), alg.evaluate(derivative, x0)
                if a != b:
                    return bad(
                        "polynomial-derivative", at=x0, expected=str(a), returned=str(b)
                    )
        if isinstance(rest[0], (tuple, m.Tuple)) and len(rest[0]) == 3:
            x, a, b = rest[0]
            a, b = rational(a), rational(b)
            p = intervals.polynomial(m, e, x)
            expected = sum(v * (b**i - a**i) / i for i, v in enumerate(p, 1))
            actual = rational(result)
            return (
                good()
                if expected == actual
                else bad(
                    "definite-integral", expected=str(expected), returned=str(actual)
                )
            )
    return unknown("no portable exact proof for this result")


def compound_mixed_partial(m, expr, variables, result):
    if any(
        type(v) is not m.Symbol or v._assumptions_orig != {"positive": True}
        for v in variables
    ):
        return None
    x, z = variables
    if (
        x == z
        or expr.func != m.Function("h")
        or set(expr.args) != {m.sqrt(x), m.sqrt(z)}
    ):
        return None
    if not isinstance(result, m.Expr):
        return None
    subs = result.atoms(m.Subs)
    if len(subs) != 1:
        return None
    (bound,) = subs
    d = bound.expr
    if not (
        isinstance(d, m.Derivative)
        and d.expr.func == expr.func
        and len(d.expr.args) == 2
        and len(set(d.expr.args)) == 2
        and set(d.variable_count) == {(v, 1) for v in d.expr.args}
        and result == bound / (4 * m.sqrt(x) * m.sqrt(z))
    ):
        return None
    bindings = dict(zip(bound.variables, bound.point, strict=True))
    if len(bindings) == 2 and tuple(bindings.get(v) for v in d.expr.args) == expr.args:
        return good()
    leaked = result.free_symbols - {x, z}
    if len(bindings) == len(leaked) == 1 and all(
        bindings.get(v) == point or (v in leaked and v not in bindings)
        for v, point in zip(d.expr.args, expr.args, strict=True)
    ):
        # For h(u,v)=u**2*v**2, the input is x*z and the derivative
        # is one. At x=z=1 with the stray argument set to zero, the
        # returned formula is zero because h_uv is 4*u*v.
        return bad(
            "mixed-partial-free-placeholder",
            symbols=sorted(map(str, leaked)),
            x=1,
            z=1,
            placeholder=0,
            expected=1,
            returned=0,
        )
    return None


def scaled_sinc_germ(m, expr, x, point, order, result):
    if order != 6 or type(x) is not m.Symbol or expr.func != m.sinc:
        return None
    (argument,) = expr.args
    if point == 1 and argument == m.sqrt(x):
        # For g(x)=sin(sqrt(x))/sqrt(x), the chain rule gives
        # 4*x*g'' + 6*g' + g = 0. The analytic germ at 1 is uniquely
        # specified by g(1) and g'(1); compare its exact Taylor jet.
        sine, cosine = m.sin(1), m.cos(1)
        coeffs = [(m.S.One, m.S.Zero), (-m.S.Half, m.S.Half)]
        for n in range(4):
            coeffs.append(
                tuple(
                    -(a + (n + 1) * (4 * n + 6) * b) / (4 * (n + 2) * (n + 1))
                    for a, b in zip(coeffs[n], coeffs[n + 1], strict=True)
                )
            )
        h = x - 1
        jet = m.Add(
            *(h**n * (a * sine + b * cosine) for n, (a, b) in enumerate(coeffs))
        )
        if result in (jet + m.Order(h**6, (x, 1)), m.sin(argument) / argument):
            return {**good(), "scope": "requested-series-germ"}
        return None
    if point != 0:
        return None
    if argument == m.sqrt(x):
        from math import factorial

        # The odd sine powers cancel the principal square root; the
        # remaining series is an ordinary power series in x.
        polynomial = m.Add(
            *(m.Rational((-1) ** j, factorial(2 * j + 1)) * x**j for j in range(6))
        )
        if result in (polynomial + m.Order(x**6, x), m.sin(argument) / argument):
            return {**good(), "scope": "requested-series-germ"}
        return None
    scale, tail = argument.as_coeff_Mul()
    if tail != x or not scale.is_Integer or not 0 < abs(scale) <= 256:
        return None
    # Dividing the sine Taylor expansion by scale*x gives these three
    # coefficients. The exact quotient has the same punctured germ;
    # this does not certify that the producer honored the requested format.
    polynomial = 1 - scale**2 * x**2 / 6 + scale**4 * x**4 / 120
    if result in (polynomial + m.Order(x**6, x), m.sin(argument) / argument):
        return {**good(), "scope": "requested-series-germ"}
    return None


def constant_sinc_hook(m, expr, args, result):
    if len(args) != 3 or args[1] not in (0, 3) or args[2] is not None:
        return unknown("not a supported sinc hook order")
    x = args[0]
    if not isinstance(x, m.Symbol) or expr.func != m.sinc:
        return unknown("not a symbolic sinc coefficient")
    (phase,) = expr.args
    scale, y = phase.as_coeff_Mul()
    if not (
        isinstance(y, m.Symbol)
        and x != y
        and not y._assumptions_orig
        and scale.is_Integer
        and scale != 0
    ):
        return unknown("not an independent unrestricted sinc coefficient")
    if result == expr:
        return good()
    if result == m.sin(phase) / phase:
        return bad(
            "sinc-constant-domain", parameter="0", expected="1", returned="undefined"
        )
    if args[1] == 0 and result == m.Order(1, y):
        # The germs differ even at order zero: 1/x is bounded when y tends
        # to zero with fixed nonzero x, but not when x tends to zero.
        return bad(
            "sinc-series-variable", requested=str(x), expanded=str(y), witness="1/x"
        )
    if not result.has(x) and result.has(m.Order(y**3, y)):
        return bad("sinc-series-variable", requested=str(x), expanded=str(y))
    return unknown("unsupported sinc coefficient result")


def constant_sinc_branch(m, expr, args, result):
    if len(args) != 3 or args[1] not in (0, -1) or args[2] != 3:
        return unknown("not a supported third-order sinc jet")
    x = args[0]
    if not isinstance(x, m.Symbol) or expr.func != m.Piecewise or len(expr.args) != 2:
        return unknown("not the two-branch sinc witness")
    (coefficient, test), (fallback, default) = expr.args
    if (
        test not in (x, x > 0)
        or fallback != x
        or default != m.true
        or coefficient.func != m.sinc
        or len(coefficient.args) != 1
    ):
        return unknown("not the two-branch sinc witness")
    (y,) = coefficient.args
    if not isinstance(y, m.Symbol) or y == x or y._assumptions_orig:
        return unknown("zero specialization not established")
    if args[1] == -1:
        # The x>0 branch is inactive on a whole neighborhood of -1.
        # A change to that branch need not change the requested germ.
        if test == (x > 0) and (
            result == expr
            or result == x
            or (
                result.func == m.Piecewise
                and len(result.args) == 2
                and tuple(result.args[0])[1] == test
                and tuple(result.args[1]) == (x, m.true)
            )
        ):
            return {**good(), "scope": "requested-series-germ"}
        return unknown("inactive branch or fallback not established")
    if result == expr:
        return good()
    if result.func == m.Piecewise and len(result.args) == 2:
        (returned, condition), _ = result.args
        if condition == test and returned == m.sin(y) / y:
            return bad(
                "sinc-constant-domain",
                parameter="0",
                expected="1",
                returned="undefined",
            )
        if condition == test and returned.has(m.Order(y**3, y)) and not returned.has(x):
            return bad("sinc-series-variable", requested=str(x), expanded=str(y))
    return unknown("unsupported sinc coefficient result")


def shifted_polynomial_region(m, relation, x, got):
    """Exact positive regions for A*(x-c)^n + B*(x-c) + C."""
    from math import comb

    if (
        not isinstance(x, m.Symbol)
        or any(
            k not in ("commutative", "real") or v is not True
            for k, v in x._assumptions_orig.items()
        )
        or not isinstance(relation, m.StrictGreaterThan)
        or relation.rhs != 0
    ):
        return unknown("not an unrestricted strict positive region")
    coefficients = intervals.polynomial(m, relation.lhs, x)
    n = len(coefficients) - 1
    if not 3 <= n <= 32 or coefficients[-1] <= 0:
        return unknown("not a bounded positive-leading high degree polynomial")
    A = coefficients[-1]
    c = -coefficients[-2] / (n * A)
    shifted = [
        sum(coefficients[k] * comb(k, j) * c ** (k - j) for k in range(j, n + 1))
        for j in range(n + 1)
    ]
    C, B = shifted[:2]
    if any(shifted[2:-1]) or B <= 0 or C <= 0:
        return unknown("not a shifted three-term polynomial")
    if n % 2 == 0:
        # For |u| <= C/(2B) the constant dominates the linear term;
        # beyond that radius the even power dominates it instead.
        if A * (C / (2 * B)) ** (n - 1) >= B and got == m.S.Reals:
            return good()
        return unknown("even-degree region not certified")
    if isinstance(got, m.Interval) and got.end == m.oo and got.left_open:
        root = got.start
        if isinstance(root, m.CRootOf) and root.index == 0:
            poly, _ = root.args
            if len(poly.free_symbols) == 1:
                candidate = intervals.polynomial(m, poly, next(iter(poly.free_symbols)))
                if alg.scale(candidate, A / candidate[-1]) == coefficients:
                    # The input has exactly one real root and is increasing;
                    # CRootOf orders real roots before all nonreal ones.
                    return good()
        elif root.is_Rational is True and not alg.evaluate(
            coefficients, rational(root)
        ):
            return good()
    return unknown("odd-degree region endpoint not certified")


def finite_plane_polynomial(m, expr, x, kw, got):
    """Finiteness checks on the real or complex plane, not CAS predicates."""
    if not isinstance(x, m.Symbol) or kw.get("domain", m.S.Complexes) not in (
        m.S.Reals,
        m.S.Complexes,
    ):
        return None
    infinities = (m.oo, -m.oo, m.zoo, m.nan)
    if isinstance(got, m.FiniteSet) and any(value in infinities for value in got):
        return bad("nonfinite-candidate", returned=repr(got))

    fuel = 160

    def finite_polynomial(e):
        nonlocal fuel
        fuel -= 1
        if fuel < 0:
            return False
        if isinstance(e, m.Symbol):
            facts = e._assumptions_orig
            # Unspecified scalar parameters take finite complex values;
            # only admit assumptions that cannot widen that input domain.
            return all(
                value is True
                and key
                in (
                    "commutative",
                    "integer",
                    "rational",
                    "real",
                    "complex",
                    "finite",
                    "positive",
                    "negative",
                    "nonnegative",
                    "nonpositive",
                    "nonzero",
                )
                for key, value in facts.items()
            )
        if e.is_Rational is True or e.is_Float is True:
            return True
        if e.func in (m.Add, m.Mul):
            return all(finite_polynomial(a) for a in e.args)
        return (
            e.func == m.Pow
            and e.exp.is_Integer
            and 0 <= e.exp <= 32
            and finite_polynomial(e.base)
        )

    def parameter_scalar(e):
        # Admit only parameter expressions with ordinary pointwise scalar
        # arithmetic. A pole or undefined value cannot supply a defined root.
        nonlocal fuel
        fuel -= 1
        if fuel < 0 or x in e.free_symbols:
            return False
        if e in (m.EulerGamma, m.pi, m.E, m.I) or finite_polynomial(e):
            return True
        if e.func in (m.Add, m.Mul, m.Pow, m.sin, m.tan, m.asin, m.loggamma):
            return all(parameter_scalar(arg) for arg in e.args)
        return False

    def regular_rational_term(e):
        # Poles do not contribute solutions. Use only explicit polynomial
        # factors and their integer reciprocals, not rational cancellation.
        return all(
            finite_polynomial(factor)
            or parameter_scalar(factor)
            or (
                factor.func == m.Pow
                and factor.exp.is_Integer
                and -32 <= factor.exp < 0
                and finite_polynomial(factor.base)
            )
            for factor in m.Mul.make_args(e)
        )

    finite = []
    exceptional = 0
    for term in m.Add.make_args(expr):
        factors = m.Mul.make_args(term)
        regular = [factor for factor in factors if factor not in infinities]
        if len(regular) == len(factors) - 1 and all(
            finite_polynomial(factor) or parameter_scalar(factor) for factor in regular
        ):
            exceptional += 1
        else:
            finite.append(term)
    if exceptional != 1 or not all(regular_rational_term(term) for term in finite):
        return None
    # A literal nonfinite factor times a defined finite scalar cannot be
    # finite, including a zero multiplier (undefined). Other singular
    # terms cannot turn the undefined or infinite sum into a defined zero.
    if got == m.S.EmptySet:
        return good()
    if isinstance(got, m.Complement):
        candidates, excluded = got.args
        if (
            type(candidates) is not m.FiniteSet
            or len(candidates) != 1
            or excluded != m.FiniteSet(0)
        ):
            return None
        candidate = candidates.args[0]
        # A formal reciprocal root may specialize to zero, in which case
        # the complement really is empty. Refute only an actual nonfinite
        # member, not the unevaluated set constructor.
        for symbol in sorted(expr.free_symbols - {x}, key=lambda s: s.name):
            if type(symbol) is not m.Symbol or symbol._assumptions_orig:
                continue
            if m.zoo * symbol not in m.Add.make_args(expr):
                continue
            factors = m.Mul.make_args(candidate)
            reciprocals = [
                f
                for f in factors
                if f.func == m.Pow
                and f.exp == -1
                and m.zoo * symbol in m.Add.make_args(f.base)
            ]
            if (
                len(reciprocals) == 1
                and all(
                    parameter_scalar(t)
                    for t in m.Add.make_args(reciprocals[0].base)
                    if t != m.zoo * symbol
                )
                and candidate.xreplace({symbol: m.S.Zero}) is m.nan
            ):
                return bad(
                    "nonfinite-complement-member",
                    parameter=symbol.name,
                    value=0,
                    expected=[],
                    returned=["nan"],
                )
    if isinstance(got, m.FiniteSet) and got.args:
        return bad("nonfinite-polynomial-summand", returned=repr(got))
    return None


def nonfinite_elementary_roots(m, e, x, kw, got):
    if not isinstance(x, m.Symbol) or kw.get("domain", m.S.Complexes) not in (
        m.S.Reals,
        m.S.Complexes,
    ):
        return None
    terms = m.Add.make_args(e)
    nonfinite = (m.oo, -m.oo, m.zoo)
    if sum(term in nonfinite for term in terms) != 1:
        return None
    regular = [term for term in terms if term not in nonfinite]
    functions = [
        term
        for term in regular
        if term.func in (m.sin, m.cos, m.exp, m.tanh, m.cot)
        and term.args in ((x,), (2 * x,))
    ]
    if len(functions) != 1:
        return None
    for term in regular:
        if term == functions[0]:
            continue
        # Extra offset terms must be explicit finite scalars, not simply
        # expressions for which the producer reported a finiteness fact.
        if term.is_Rational is True:
            continue
        weight, symbol = term.as_coeff_Mul()
        if not (
            weight.is_Rational is True
            and isinstance(symbol, m.Symbol)
            and symbol != x
            and any(
                symbol._assumptions_orig.get(k) is True
                for k in ("finite", "real", "complex")
            )
        ):
            return None
    # sin/cos/exp are entire; tanh and cot are finite away from poles.
    # A pole is not another solution of a pointwise equation.
    if got == m.S.EmptySet:
        return good()
    sets = got.args if isinstance(got, m.Union) else (got,)
    for s in sets:
        if isinstance(s, m.FiniteSet) and s.args:
            return bad("elementary-function-infinite-target", returned=repr(s))
        if isinstance(s, m.ImageSet) and s.base_set == m.S.Integers:
            # Explicit integer witness in the returned image description.
            candidate = s.lamda(m.S.Zero)
            if functions[0].func == m.cot and candidate == m.S.Zero:
                return bad("cotangent-pole-not-a-root", image_at_zero="0")
            if candidate.has(m.oo, -m.oo, m.zoo, m.nan):
                return bad(
                    "elementary-function-infinite-target", image_at_zero=repr(candidate)
                )
    return unknown("returned set has no explicit nonempty witness")


def wigner_precision(args, digits, result):
    from fractions import Fraction
    from just.fuzzing._wigner_certificates import (
        dyadic,
        nearest_surd,
        nine_j_certificate,
    )

    if type(digits) is not int or not 1 <= digits <= 100:
        return unknown("not a bounded precision call")
    if any(type(j) not in (int, float) for j in args):
        return unknown("not literal angular momenta")
    spins = tuple(map(Fraction, args))
    if any(not 0 <= j <= 8 or j.denominator not in (1, 2) for j in spins):
        return unknown("outside bounded spin fragment")
    try:
        q, rad = nine_j_certificate(spins)
    except AssertionError:
        return unknown("unsupported recoupling square class")
    if not q:
        if result == 0:
            return good()
        if getattr(result, "is_Float", False):
            return bad("wigner-exact-zero", returned=str(dyadic(result)))
    # The two documented exact-to-numeric cases have a single-rounding
    # certificate. Do not extend the criterion to arbitrary evalf calls.
    if digits != 64 or spins not in (
        (1,) * 8 + (0,),
        (Fraction(1, 2), Fraction(1, 2), 0, Fraction(1, 2), Fraction(3, 2), 1, 0, 1, 1),
    ):
        return unknown("no case-specific rounding obligation")
    if not getattr(result, "is_Float", False) or result._prec != 216:
        return unknown("not a 216-bit result")
    expected, got = nearest_surd(q, rad, 216), dyadic(result)
    return (
        good()
        if got == expected
        else bad("wigner-single-rounding", expected=str(expected), returned=str(got))
    )


def meijer_sign_primitive(m, expr, x, got):
    if type(x) is not m.Symbol or x._assumptions_orig:
        return None
    for a0 in (m.S(3), m.Symbol("a") ** 2, m.Symbol("a") ** 3):
        root = m.sqrt(x**2 + a0)
        if expr != 1 / (x * root):
            continue
        c = m.sqrt(a0)
        log_form = m.log((root - c) / (root + c)) / (2 * c)
        expected = (
            log_form
            if a0 == 3
            else m.Piecewise((log_form, m.Ne(a0, 0)), (-1 / m.sqrt(x**2), True))
        )
        if got == expected:
            # Off the branch cuts, logarithmic differentiation gives
            # root' * 2*c/(root**2-c**2) = 2*c/(x*root).
            # At a0=0 the remaining primitive is locally homogeneous.
            return good()
        old_c = c if a0 == 3 else m.Symbol("a") ** (a0.exp / 2)
        u = root / old_c
        guard = m.Abs(root**2) > 3 if a0 == 3 else m.Abs((x**2 + a0) / a0) > 1
        if got == m.Piecewise(
            (-m.acoth(u) / old_c, guard), (-m.atanh(u) / old_c, True)
        ):
            # Specialize a=1 for the symbol cases. At u=(3+4*i)/5
            # the source integrand is analytic, but the pieces have
            # distinct limits across |u|=1: atanh(u)-acoth(u)=i*pi/2.
            return bad(
                "radical-primitive-jumps-at-unit-modulus",
                u="(3+4*I)/5",
                parameter=1,
                jump="I*pi/(2*sqrt(A))",
            )
    if expr == m.exp(x**3):
        q = m.Rational(1, 3)
        scale = m.gamma(q) / (9 * m.gamma(q + 1))
        z = -(x**3)
        if got == scale * x * z ** (-q) * m.lowergamma(q, z):
            # scale = 1/3 by gamma recurrence. The factor x*z**(-q)
            # is locally constant on each regular sector; the gamma
            # derivative then gives x*z'/3z = 1 times exp(-z).
            return good()
        if got == scale * m.exp(-m.I * m.pi * q) * m.lowergamma(
            q, x**3 * m.exp_polar(m.I * m.pi)
        ):
            # At x=i, principal Log(x³)=-i*pi/2 and the lifted gamma
            # argument has angle pi/2, not a cut. The derivative divided
            # by exp(x³) is x²/(x³)**(2/3) = exp(-2*i*pi/3).
            return bad(
                "meijer-gamma-cubic-sheet", at="I", derivative_ratio="-1/2-I*sqrt(3)/2"
            )
        return None
    params = expr.free_symbols - {x}
    if len(params) == 1:
        (a,) = params
        q = m.Rational
        v = a * a - x * x
        if type(a) is m.Symbol and not a._assumptions_orig and expr == v ** q(5, 2):
            s = m.sqrt(v)
            h = m.Piecewise(
                (-m.I * m.log(-2 * x + 2 * m.I * s), m.Ne(a * a, 0)),
                (x * m.log(x) / m.sqrt(-x * x), True),
            )
            p = 11 * a**4 * x / 16 - 13 * a * a * x**3 / 24 + x**5 / 6
            if got.has(h) and m.expand_mul(got - (5 * a**6 * h / 16 + s * p)) == 0:
                # For a != 0 the logarithm argument cannot vanish and
                # h'=1/s on its regular cells. Then v*p'-x*p+5*a^6/16=v^3.
                # For a=0 the h term vanishes and (s*x^5/6)'=s*x^4.
                return good()
            if got.func == m.Piecewise and len(got.args) == 2:
                active, default = got.args
                # Identify the exact inner branch before applying the
                # witness, where its square-root denominator is 1.
                numerator = (
                    11 * a**5 * x / 16
                    - 59 * a**3 * x**3 / 48
                    + 17 * a * x**5 / 24
                    - x**7 / (6 * a)
                )
                asin_term = 5 * a**6 * m.asin(x / a) / 16
                low = (1 - x * x / (a * a)) ** (-m.S.Half)
                if (
                    active.cond == (m.Abs(x * x / (a * a)) > 1)
                    and default.cond is m.true
                    and default.expr
                    == asin_term + m.Add(*(term * low for term in numerator.args))
                ):
                    # a=-1, x=0: asin term contributes -5/16 and the
                    # remaining linear term -11/16; the integrand is +1.
                    return bad(
                        "meijer-quintic-radical-negative-scale",
                        a=-1,
                        at=0,
                        derivative_difference=-2,
                    )
            return None
    if expr == m.asin(x) / x**2:
        common = -m.asin(x) / x
        v = m.Pow(x * x, -m.S.Half)
        if got == common - m.acosh(v):
            # v has positive real part on regular complex cells. Hence
            # sqrt(v-1)*sqrt(v+1) = sqrt(v*v-1) = v*sqrt(1-x*x).
            # For the second equality, the argument difference between
            # 1-x² and x² stays in (-pi,pi) off the cuts. Differentiating
            # -acosh(v) supplies the term canceled from common.
            return good()
        parts = [t for t in m.Add.make_args(got) if t.func == m.Piecewise]
        if len(parts) == 1 and got == common + parts[0] and len(parts[0].args) == 2:
            active, default = parts[0].args
            if (
                active.cond == (1 / m.Abs(x * x) > 1)
                and default.cond is m.true
                and default.expr == m.I * m.asin(1 / x)
            ):
                # At x=-2 the default applies. The corrective term
                # needs derivative +i/(2*sqrt(3)), but supplies its opposite.
                return bad(
                    "meijer-arcsine-primitive-negative-reciprocal",
                    at=-2,
                    derivative_difference="-I/sqrt(3)",
                )
        return None
    for u, degree, a, numerator, witness in (
        (x**5, 5, 2, x**4, "-2"),
        (x - m.I, 1, 1, m.S.One, "-2+I"),
    ):
        radicand = x * x - 2 * m.I * x - 2 if degree == 1 else x**10 - 2
        den = m.sqrt(radicand)
        if expr not in (numerator / den, numerator / m.sqrt(u * u - a)):
            continue
        expanded_arg = (2 * x - 2 * m.I if degree == 1 else 2 * x**5) + 2 * den
        if got == m.log(expanded_arg) / degree:
            # u+sqrt(u^2-a) cannot vanish, as a is nonzero. Its
            # logarithmic derivative is u'/sqrt(u^2-a) locally.
            return good()
        if got.func == m.Piecewise and len(got.args) == 2:
            active = got.args[0]
            if (
                active.cond == (m.Abs(u * u) > a)
                and active.expr == m.acosh(u / m.sqrt(a)) / degree
            ):
                # At the witness u<-sqrt(a). Principal acosh has
                # derivative -1/sqrt(u^2-a) along this real branch.
                return bad(
                    "meijer-acosh-negative-real-branch",
                    at=witness,
                    expected_derivative_sign="positive",
                    returned_derivative_sign="negative",
                )
        return None
    if expr == 1 / (x**3 * m.sqrt(x * x - 16)):

        def form(v):
            return v * m.sqrt(1 - 16 * v * v) / 32 - m.asin(4 * v) / 128

        v = m.Pow(x * x, -m.S.Half)
        if got == form(v):
            # Differentiating the two terms gives v^3/(x*sqrt(1-16*v²)).
            # x² and x²-16 lie in the same half-plane; their principal
            # arguments differ by at most pi, with no wrapping on
            # regular cells. The square root of their ratio is the
            # ratio of their principal square roots.
            return good()
        if got.func == m.Piecewise and len(got.args) == 2:
            active, default = got.args
            if (
                active.cond == (1 / m.Abs(x * x) > m.Rational(1, 16))
                and default.cond is m.true
                and default.expr == form(1 / x)
            ):
                # At x=-5 the default applies and 1/x=-v. The form
                # is odd in its argument on this real neighborhood.
                return bad(
                    "meijer-primitive-negative-reciprocal-branch",
                    at=-5,
                    expected_derivative="-1/375",
                    returned_derivative="1/375",
                )
        return None
    for k in (1, 2):
        if expr != m.log(x) / (k + x):
            continue
        if got == m.log(x) * m.log(1 + x / k) + m.polylog(2, -x / k):
            # Li2'(-x/k) cancels the derivative of log(x) in the product.
            return good()
        if got.func != m.Piecewise or len(got.args) != 4:
            return None
        magnitude = m.Abs(x + k)
        small, large = magnitude < 1, 1 / magnitude < 1
        polar = 2 * k - 1
        invlog = m.log(1 / (x + k))
        expected = (
            -m.log(k) * invlog - polar * m.I * m.pi * invlog - m.polylog(2, 1 + x / k)
        )
        if (
            tuple(b.cond for b in got.args[:3]) != (m.And(small, large), small, large)
            or got.args[2].expr != expected
        ):
            return None
        # At 1-I the large branch applies in a neighborhood. Here
        # Log(-x/k)=Log(x)-Log(k)+i*pi, so differentiation leaves
        # an extra (polar+1)*i*pi/(x+k), which is nonzero.
        return bad(
            "meijer-dilog-primitive-wrong-log-sheet",
            at="1-I",
            derivative_difference=f"{polar + 1}*I*pi/({k + 1}-I)",
        )
    if expr.free_symbols == {x}:
        for term in m.Mul.make_args(expr):
            if term.func != m.Pow or term.exp != -m.S.Half:
                continue
            try:
                offset = alg.add(intervals.polynomial(m, term.base, x), (0, 0, -1))
            except ValueError:
                continue
            if len(offset) != 1 or offset[0] <= 0:
                continue
            C = m.Rational(offset[0].numerator, offset[0].denominator)
            if expr != 1 / (x**3 * m.sqrt(x * x + C)):
                continue
            c = m.sqrt(C)
            u = m.sqrt(1 + x * x / C)
            if (
                got
                == (
                    -m.log(u - 1) / 4
                    + m.log(u + 1) / 4
                    - m.Rational(1, 4) / (u + 1)
                    - m.Rational(1, 4) / (u - 1)
                )
                / c**3
            ):
                # The bracket's derivative in u is 1/(u²-1)². With
                # u' = x/(C*u) this gives the original integrand.
                return good()
            if got == m.asinh(c / x) / (2 * c**3) - m.sqrt(1 + C / x**2) / (2 * C * x):
                # This primitive is odd on the real axis, so its
                # derivative at -c equals its derivative at +c,
                # +1/(sqrt(2)*c^4). The integrand is odd instead.
                return bad(
                    "meijer-cubic-reciprocal-radical-sign",
                    at=str(-c),
                    derivative_difference=str(m.sqrt(2) / C**2),
                )
            return None
    if expr.free_symbols == {x} and got.has(m.asinh):
        for term in m.Mul.make_args(expr):
            if term.func != m.Pow or term.exp != -m.S.Half:
                continue
            try:
                offset = alg.add(intervals.polynomial(m, term.base, x), (0, 0, -1))
            except ValueError:
                continue
            if len(offset) != 1 or offset[0] <= 0:
                continue
            c = m.sqrt(m.Rational(offset[0].numerator, offset[0].denominator))
            if expr == 1 / (x * term.base**m.S.Half) and got == -m.asinh(c / x) / c:
                # At x=-1 the derivative of -asinh(c/x)/c is positive,
                # whereas x*sqrt(x**2+c**2) is negative.
                return bad(
                    "meijer-primitive-negative-variable",
                    at=-1,
                    expected_derivative=str(-1 / m.sqrt(1 + c * c)),
                    returned_derivative=str(1 / m.sqrt(1 + c * c)),
                )
    params = expr.free_symbols - {x}
    if len(params) != 1:
        return None
    (a,) = params
    if type(a) is not m.Symbol or a._assumptions_orig:
        return None
    for integrand, generic, fallback, value in (
        (
            1 / m.sqrt(a * a - x**-2),
            x * m.sqrt(a * a - x**-2) / a**2,
            x / (2 * m.sqrt(-(x**-2))),
            "-I",
        ),
        (
            m.sqrt(x * x - a * a) / x**4,
            (x * x - a * a) ** m.Rational(3, 2) / (3 * a**2 * x**3),
            -m.sqrt(x * x) / (2 * x**3),
            "1",
        ),
    ):
        if expr != integrand:
            continue
        if got == m.Piecewise((generic, m.Ne(a * a, 0)), (fallback, True)):
            # The generic derivative follows by the principal-power chain
            # rule; at a=0 use the local homogeneity of the retained power.
            return good()
        if got == generic:
            return bad(
                "binomial-primitive-loses-zero-parameter",
                parameter=0,
                at=1,
                expected_derivative=value,
                returned="undefined primitive",
            )
    if got.func == m.Piecewise and len(got.args) == 2 and got.args[1].cond is m.true:
        active, default = got.args
        if (
            expr == 1 / m.sqrt(a * a - x**-2)
            and active.cond == (1 / m.Abs(a * a * x * x) > 1)
            and default.expr == x * m.sqrt(1 - 1 / (a * a * x * x)) / a
        ):
            # At a=-1,x=2 the active formula is minus the regular primitive.
            return bad(
                "meijer-primitive-negative-parameter",
                parameter=-1,
                at=2,
                expected_derivative="2/sqrt(3)",
                returned_derivative="-2/sqrt(3)",
            )
        if expr == m.sqrt(x * x - a * a) / x**4 and active.cond == (
            m.Abs(x * x / (a * a)) > 1
        ):
            v = m.sqrt(x * x / (a * a) - 1)
            if active.expr == v / (3 * a * x) - a * v / (3 * x**3):
                # At a=-1,x=2 the first branch is minus the regular primitive.
                return bad(
                    "meijer-primitive-negative-parameter",
                    parameter=-1,
                    at=2,
                    expected_derivative="sqrt(3)/16",
                    returned_derivative="-sqrt(3)/16",
                )
    root = m.sqrt(a * a - x * x)
    if expr == 1 / root and got.func == m.Piecewise and len(got.args) == 2:
        active, default = got.args
        if (
            active.cond == m.Ne(a * a, 0)
            and default.cond == m.true
            and active.expr == -m.I * m.log(-2 * x + 2 * m.I * root)
            and default.expr == x * m.log(x) / m.sqrt(-x * x)
        ):
            # For a != 0, w=-2*x+2*i*root cannot vanish (otherwise
            # root=-i*x would force a²=0), and w' = i*w/root. For a=0,
            # x/sqrt(-x²) is locally constant away from the cut and zero.
            # These are local primitives on their analytic branches.
            return good()
    if (
        expr == 1 / m.sqrt(a * a - x * x)
        and got.func == m.Piecewise
        and len(got.args) == 2
        and got.args[0].cond == (m.Abs(x * x / (a * a)) > 1)
        and got.args[1].cond == m.true
        and got.args[1].expr == m.asin(x / a)
    ):
        # At a=-1 the default is active throughout -1 < x < 1.
        # The derivative of asin(-x) at zero is -1; the integrand is +1.
        return bad(
            "meijer-primitive-negative-arcsine-scale",
            parameter=-1,
            at=0,
            expected_derivative=1,
            returned_derivative=-1,
        )
    if expr == x * (a + x) ** m.Rational(1, 3):
        q = m.Rational(1, 3)
        if got == m.Rational(3, 7) * (a + x) ** (7 * q) - m.Rational(3, 4) * a * (
            a + x
        ) ** (4 * q):
            return good()  # Differentiate on the regular principal branch.
        b = (1 + x / a) ** q
        if (
            got
            == -m.Rational(9, 28) * a ** (7 * q) * b
            + m.Rational(3, 28) * a ** (4 * q) * x * b
            + m.Rational(3, 7) * a**q * x * x * b
        ):
            # At a=-2,x=3 the two negative cube-root factors each
            # contribute exp(i*pi/3). Locally their product is
            # exp(2*i*pi/3)*(a+x)**(1/3), turning the derivative by
            # the same nonreal phase. The integrand is exactly 3.
            return bad(
                "meijer-primitive-cube-root-phase",
                parameter=-2,
                at=3,
                expected_derivative="3",
                returned_derivative="3*exp(2*I*pi/3)",
            )
    for k in (1, 2):
        if expr != k / (x * x + a * a) ** m.Rational(3, 2):
            continue
        generic = k * x / (a * a * m.sqrt(x * x + a * a))
        fallback = -k * x / (2 * (x * x) ** m.Rational(3, 2))
        if got == m.Piecewise((generic, m.Ne(a * a, 0)), (fallback, True)):
            # Differentiate on the regular principal-power branches.
            # The generic numerator simplifies to k*a**2; on the
            # zero-parameter fiber (x**2)**(-3/2) has local degree -3.
            return good()
        if got == generic:
            return bad(
                "binomial-primitive-loses-zero-parameter",
                parameter=0,
                at=1,
                expected_derivative=k,
                returned="undefined primitive",
            )
    for k in (1, 2):
        if expr == k / (x * x + a * a) ** m.Rational(3, 2) and got == k * x / (
            a**3 * m.sqrt(1 + x * x / a**2)
        ):
            # At a=-1 the germ at x=0 has derivative -k instead of k.
            return bad(
                "meijer-primitive-negative-parameter",
                parameter=-1,
                at=0,
                expected_derivative=k,
                returned_derivative=-k,
            )
    for power in (2, 3):
        c = a ** m.Rational(power, 2)
        if expr == 1 / (x * m.sqrt(a**power + x * x)) and got == -m.asinh(c / x) / c:
            # At a=1, x=-1 the ordinary real derivative of -asinh(1/x)
            # is +1/sqrt(2), whereas the integrand is -1/sqrt(2).
            return bad(
                "meijer-primitive-negative-variable",
                parameter=1,
                at=-1,
                expected_derivative="-1/sqrt(2)",
                returned_derivative="1/sqrt(2)",
            )
    return None


def secant_primitive(m, op, expr, x, got):
    if type(x) is not m.Symbol or x._assumptions_orig:
        return None
    for square in (m.Rational(9, 16), m.S.One, m.Integer(2)):
        c = m.sqrt(square)
        root = m.sqrt(x * x - square)
        if (
            op == "manualintegrate"
            and square == m.Rational(9, 16)
            and expr == m.sqrt(16 * x * x - 9) / x
        ):
            prefix, scale, outer = m.S.Zero, 4, 1
        elif op == "integrate" and expr == x * m.log(x) / root:
            prefix, scale, outer = root * m.log(x), 1, -1
        else:
            continue
        for piece in got.atoms(m.Piecewise):
            if len(piece.args) != 1 or got != prefix + outer * piece:
                continue
            body, cond = piece.args[0]
            angle = m.acos(c / x)
            forms = (
                (m.sqrt(16 * x * x - 9) - 3 * angle,)
                if scale == 4
                else (
                    root - c * angle,
                    c * (root / c - angle),
                )
            )
            if body not in forms:
                continue
            # On x>c the derivative of the arc term cancels c²/(x*root)
            # from the difference between x/root and root/x.
            if cond == (x > c):
                return good()
            if cond == ((x > -c) & (x < c)):
                # At x=-c/2 on the principal branches, the two derivatives
                # in canonical are i/sqrt(3) and 4*i/sqrt(3). The target
                # root/x is -3*i/sqrt(3), so the residual is 8*i/sqrt(3).
                return bad(
                    "secant-substitution-branch",
                    at=str(-c / 2),
                    residual=f"{8 * scale * outer}*I/sqrt(3)",
                )
    return None


def logarithmic_zero_candidate(m, expr, x, result):
    """Separate a pointwise domain error from the degenerate parameter fibers."""
    if (
        type(x) is m.Symbol
        and not x._assumptions_orig
        and isinstance(result, (list, tuple))
        and any(
            expr == (x - m.I) * m.Pow(zero, x, evaluate=False)
            for zero in (m.S.Zero, m.Float(0))
        )
    ):
        if m.I in result:
            # Along positive real radii t approaching zero, t**I has
            # unit modulus and no limit: 0**I is not a defined power.
            return bad("zero-base-power-undefined-at-imaginary-candidate", root="I")
        if not result:
            # 0**1 is zero and the other factor is finite.
            return bad("zero-base-power-missing-nonisolated-roots", missing=1)
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(result, (list, tuple))
    ):
        return None
    parameters = expr.free_symbols - {x}
    if len(parameters) != 2 or any(type(v) is not m.Symbol for v in parameters):
        return None
    for r, other in (tuple(parameters), tuple(reversed(tuple(parameters)))):
        if r._assumptions_orig != {"real": True}:
            continue
        if other._assumptions_orig == {"even": True} and expr == r * x * m.exp(
            other
        ) * m.log(x) / m.log(2):
            if (
                0 not in result
                and all(root.is_Rational for root in map(m.sympify, result))
                and 2 not in result
            ):
                return bad(
                    "scaled-log-omits-zero-scale-fiber",
                    at=2,
                    parameters={str(r): 0, str(other): 0},
                )
            if 0 not in result:
                return None
            # r=1, other=0 removes the parameter dependence. A limit
            # of x*log(x) can be zero; the input is undefined at zero.
            return bad(
                "zero-is-outside-scaled-log-domain",
                at=0,
                parameters={str(r): 1, str(other): 0},
            )
        if not other._assumptions_orig and any(
            expr == x * other * m.exp(r) / ((x + sign * m.S.Half) * m.log(x))
            for sign in (-1, 1)
        ):
            if (
                0 not in result
                and all(root.is_Rational for root in map(m.sympify, result))
                and 2 not in result
            ):
                return bad(
                    "reciprocal-log-omits-zero-scale-fiber",
                    at=2,
                    parameters={str(r): 0, str(other): 0},
                )
            if 0 not in result:
                return None
            # A reciprocal of the logarithm at x=0 does not enlarge
            # the source equation's domain, regardless of its germ.
            return bad(
                "zero-is-outside-reciprocal-log-domain",
                at=0,
                parameters={str(r): 0, str(other): 1},
            )
    return None


def nonfinite_product_roots(m, expr, x, got):
    if type(x) is not m.Symbol or not isinstance(got, (list, tuple)):
        return None
    if expr == 2 * x * x**m.I:
        # At each nonzero finite x the principal power is exp(I*Log(x)),
        # which is nonzero. At zero the power has no scalar value:
        # along the positive axis it oscillates with log(x).
        if not got:
            return good()
        if 0 in got:
            return bad("imaginary-power-undefined-zero", root=0, expected=[])
        return None
    # At every finite x, zoo-x is nonfinite, so neither multiplication
    # by a finite nonzero scalar nor 0*infinity yields a defined zero.
    if expr not in ((m.zoo - x) * x, (m.zoo - x) * m.tan(x)):
        parameters = expr.free_symbols - {x}
        if len(parameters) != 1:
            return None
        (r,) = parameters
        if type(r) is not m.Symbol or r._assumptions_orig != {"real": True}:
            return None
        # The historical Float(-2.5) is exactly dyadic: 1/(3-2.5)=2.
        # sin(1/3) is finite and strictly positive; zeros or poles
        # of tan do not turn complex infinity into a defined zero.
        if not any(
            expr
            == r * (m.zoo - m.Float(2) * x) * m.sin(m.Rational(1, 3)) * m.tan(x) ** n
            for n in (0, 2)
        ):
            return None
    if not got:
        return good()
    return bad("nonfinite-product-roots", returned=repr(got), expected=[])


def max_branch_root(m, expr, x, got):
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, (tuple, list))
    ):
        return None
    parameters = expr.free_symbols - {x}
    if len(parameters) != 1:
        return None
    (y,) = parameters
    if type(y) is not m.Symbol or y._assumptions_orig:
        return None
    threshold = -m.Rational(5, 6)
    for exponent in (m.S.Half, -m.S.Half):
        weight = y**exponent
        guarded = m.Piecewise((-weight, weight < -threshold), (m.nan, True))
        if expr == weight + m.Max(threshold, x) and list(got) == [guarded]:
            # At this fiber the whole half-line x <= -5/6 is a root set.
            return bad(
                "max-solve-omits-plateau",
                parameter=str((-threshold) ** (1 / exponent)),
                missing=-1,
            )
        if expr == weight + m.Max(threshold, x) and -weight in got:
            # y=1 gives x=-1, below the threshold. The residual is 1/6.
            return bad(
                "inactive-max-solve-branch", parameter=1, root=-1, residual="1/6"
            )
    return None


def secant_roots(m, expr, x, got):
    if (
        type(x) is not m.Symbol
        or x._assumptions_orig
        or not isinstance(got, (list, tuple))
    ):
        return None
    parameters = expr.free_symbols - {x}
    if len(parameters) != 1:
        return None
    (y,) = parameters
    if type(y) is not m.Symbol or y._assumptions_orig:
        return None
    coeff, tail = expr.as_coeff_Mul(rational=False)
    if not (
        getattr(coeff, "is_Float", False)
        and coeff != 0
        and tail == (x + y) * m.cos(x) * m.sec(x)
    ):
        return None
    # On its original domain sec(x)*cos(x)=1, so the only generic
    # candidate is -y. In particular at y=0 every nonzero dyadic is
    # away from the irrational cosine poles and gives a nonzero value.
    if list(got) == [-y]:
        return good()
    for value in got:
        if getattr(value, "is_Float", False) and value != 0:
            return bad(
                "secant-pole-adjacent-candidate", parameter=0, candidate=repr(value)
            )
    return None


def cosh_full_line_enclosure(m, desc, result):
    """Certify an enclosure, not equality with the exact range of cosh."""
    if desc != [
        "table",
        "simplify",
        0,
        [["$s", "E", "Symbol('x') * cosh(AccumBounds(-oo, oo))"]],
        {},
    ]:
        return None
    x = m.Symbol("x")
    if result == x * m.AccumBounds(0, m.oo):
        # The exact cosh image is [1,+oo] in the extended-real enclosure
        # convention. Scaling a superset by a fixed scalar still contains
        # the scaled image, even for a nonreal scalar. Do not absorb x.
        return {**good(), "scope": "permitted-accumulation-enclosure"}
    return None


def cosh_composed_enclosure(m, desc, result):
    carrier = ["fn", "cosh", ["fn", "tan", ["const", "oo"]]]
    x = m.Symbol("x")
    bounds = m.AccumBounds(0, m.oo)
    if desc == ["mul", ["sym", "x"], carrier]:
        if result == x * bounds:
            return {**good(), "scope": "permitted-accumulation-enclosure"}
        return None
    scale_desc = [
        "add",
        ["pow", ["sym", "m"], ["int", 2]],
        ["mul", ["const", "EulerGamma"], ["sym", "x"]],
    ]
    for numerator in (1, -1, 3):
        if desc != [
            "pow",
            ["mul", scale_desc, ["sym", "x"], carrier],
            ["rat", numerator, 2],
        ]:
            continue
        n = m.Symbol("m", integer=True, nonnegative=True)
        scale = x * (n**2 + m.EulerGamma * x)
        power = m.Rational(numerator, 2)
        if result == scale**power * bounds:
            # The real tangent accumulation set is the real line.
            # Its cosh image is contained in [1,oo]. Multiplication
            # by a positive real preserves the phase of a finite
            # complex scale; its powered magnitude is nonnegative.
            # This is an enclosure on the defined domain, not an
            # exact range or an assertion at singular fibers.
            return {**good(), "scope": "permitted-accumulation-enclosure"}
    return None


def cosh_interval_image(m, expr, got):
    full = m.AccumBounds(-m.oo, m.oo)
    clipped = m.AccumBounds(-1, 1)
    hyperbolic = m.cosh(full)
    # Do not infer exactness for a widened interval. Refute only the
    # unsound clipping, since cosh(2) > 1 by the even-power series.
    if hyperbolic.func != m.cosh or not expr.has(hyperbolic):
        return None
    x = m.Symbol("x")
    if expr == x * hyperbolic and got == x * clipped:
        return bad("clipped-cosh-image", x=1, interval_member=2, excluded="cosh(2)")
    n = m.Symbol("m", integer=True, nonnegative=True)
    scale = x * (n**2 + m.EulerGamma * x)
    # At x=1, m=0 the scale is strictly positive. For positive powers,
    # the real image of cosh(2) exceeds the clipped upper endpoint.
    # For the reciprocal square root it is smaller than the clipped
    # positive lower endpoint; negative inputs instead give imaginary values.
    for power in (m.S.Half, -m.S.Half, m.Rational(3, 2)):
        if (
            expr == scale**power * hyperbolic**power
            and got == scale**power * clipped**power
        ):
            return bad(
                "clipped-cosh-image",
                x=1,
                m=0,
                interval_member=2,
                excluded=f"(EulerGamma*cosh(2))**({power})",
            )
    return None


def factorial_infinite_specialization(m, expr, got):
    base, order = expr.args
    symbols = tuple(expr.free_symbols)
    if len(symbols) != 2 or any(type(p) is not m.Symbol for p in symbols):
        return None
    for n, p in (symbols, symbols[::-1]):
        if n._assumptions_orig != {"negative": True} or p._assumptions_orig != {
            "positive": True
        }:
            continue
        if order not in tuple(1 + p ** m.Rational(i, 2) for i in (-1, 1, 3)):
            continue
        for at in (-2, -3):
            # A monic factorial polynomial of degree 2 has a pole at
            # complex infinity. Use an admissible integer-order input,
            # without asking the factorial constructor to decide its value.
            if base.xreplace({n: m.Integer(at)}) != m.zoo:
                continue
            if got == expr:
                return good()
            if got in (m.S.One, m.nan):
                return bad(
                    "factorial-polynomial-at-infinity",
                    n=at,
                    p=1,
                    order=2,
                    expected="zoo",
                    returned=str(got),
                )
    return None


def contracted_identity(m, expr, got):
    if type(expr).__name__ != "ArrayContraction" or len(expr.args) != 2:
        return unknown("not a single identity contraction")
    product, axes = expr.args
    if (
        type(product).__name__ != "ArrayTensorProduct"
        or len(product.args) != 2
        or tuple(axes) != (1, 2)
    ):
        return unknown("not a single identity contraction")
    identity, x = product.args
    if (
        not isinstance(identity, m.Identity)
        or identity.shape != (2, 2)
        or type(x).__name__ != "ArraySymbol"
        or x.shape != (2, 2)
    ):
        return unknown("not the square rank-two fragment")
    if not isinstance(got, (tuple, list)) or len(got) != 2 or got[1] != []:
        return unknown("unexpected identity-removal carrier")
    value = got[0]
    # Summing delta[i,j] X[j,k] over j leaves X[i,k] in that order.
    if value == x:
        return good()
    if (
        type(value).__name__ == "PermuteDims"
        and len(value.args) == 2
        and value.args[0] == x
    ):
        if tuple(value.args[1].array_form) == (1, 0):
            return bad(
                "identity-contraction-transpose",
                entry=(0, 1),
                matrix=[[0, 1], [0, 0]],
                expected=1,
                returned=0,
            )
    return unknown("unsupported returned array form")


def laurent_double_poles(m, numerator, denominator, factor, order, tower, got):
    from fractions import Fraction as Q

    t = tower.t
    if (
        order != 2
        or len(tower.D) != 2
        or tower.D[0].as_expr() != 1
        or not isinstance(got, (list, tuple))
        or len(got) != 3
    ):
        return unknown("not the constant-speed double-pole fragment")
    speed = rational(tower.D[1].as_expr())
    if not speed:
        return unknown("zero Laurent coordinate speed")

    def coeff(p):
        if p.gens != (t,):
            raise ValueError("different Laurent coordinate")
        return intervals.polynomial(m, p.as_expr(), t)

    a, d, f = map(coeff, (numerator, denominator, factor))
    if f != (-1, 0, 1) or len(a) != 1:
        return unknown("not a constant over the two-pole denominator")
    f2 = alg.mul(f, f)
    regular, leftover = alg.divmod_poly(d, f2)
    if leftover != alg.ZERO or len(regular) != 2:
        return unknown("not a linear regular factor")
    if a == alg.ZERO:
        # The API assumes coprime a and d and a factor of the reduced
        # denominator. Zero has no actual poles at the requested roots.
        return {
            "kind": "outside-domain",
            "reason": "zero numerator is not coprime with the requested pole denominator",
        }
    p, q, jets = got
    p, q = coeff(p), coeff(q)
    if q == alg.ZERO:
        return unknown("zero denominator")
    expected = alg.ZERO
    values = []
    for r in (Q(-1), Q(1)):
        u = alg.evaluate(regular, r)
        if not u:
            return unknown("not a double pole")
        top = a[0] / (u * (2 * r) ** 2)
        residue = -top * (regular[1] / u + 1 / r)
        # The derivation coordinate is u=(t-r)/speed. The
        # double-pole and residue coefficients scale separately.
        top /= speed**2
        residue /= speed
        opposite = (r, Q(1))
        square = alg.mul(opposite, opposite)
        expected = alg.add(expected, alg.mul(square, (top - r * residue, residue)))
        values.append((r, top, residue))
    if alg.mul(p, f2) != alg.mul(expected, q):
        return bad(
            "laurent-principal-fraction", poles=[tuple(map(str, v)) for v in values]
        )
    if not isinstance(jets, (list, tuple)) or len(jets) != 2:
        return unknown("missing Laurent jet polynomials")
    h0, h1 = map(coeff, jets)
    if any(alg.evaluate(h0, r) != a or alg.evaluate(h1, r) != b for r, a, b in values):
        return bad("laurent-jet-evaluation", poles=[tuple(map(str, v)) for v in values])
    return good()


def dmp_sub_ground(inp, scalar, got):
    """Compare dense univariate integer coefficients, not the backend class."""

    def coefficients(poly):
        if poly.lev != 0 or not poly.dom.is_ZZ:
            raise ValueError("expected a univariate integer polynomial")
        values = poly.to_list()
        if len(values) > 64:
            raise ValueError("coefficient budget")
        # The domain has been checked; to_list may contain Python ints or
        # FLINT integer elements. No symbolic simplification is involved.
        values = [int(v) for v in values]
        return tuple(
            values[next((i for i, v in enumerate(values) if v), len(values)) :]
        )

    if type(scalar) is not int:
        return unknown("not an integer scalar")
    expected = list(coefficients(inp) or (0,))
    expected[-1] -= scalar
    if expected == [0]:
        expected = []
    actual = coefficients(got)
    return (
        good()
        if actual == tuple(expected)
        else bad("dense-subtract-constant", expected=expected, returned=actual)
    )


def density_projector(m, rho, result):
    from fractions import Fraction
    from math import isqrt

    if not isinstance(rho, m.MatrixBase) or rho.shape not in ((2, 2), (4, 4)):
        return unknown("not a bounded projector")
    n = rho.rows
    a = [[rational(rho[i, j]) for j in range(n)] for i in range(n)]
    # A real symmetric trace-one matrix whose square is a positive
    # multiple of itself is a physical density (its spectrum is 0 or c).
    if (
        any(a[i][j] != a[j][i] for i in range(n) for j in range(n))
        or sum(a[i][i] for i in range(n)) != 1
    ):
        return unknown("not a symmetric trace-one input")
    scale = sum(v * v for row in a for v in row)
    if not scale or any(
        sum(a[i][k] * a[k][j] for k in range(n)) != scale * a[i][j]
        for i in range(n)
        for j in range(n)
    ):
        return unknown("not a scaled projector")
    if type(result).__name__ != "Density" or len(result.args) > n:
        return unknown("unsupported density carrier")

    def amplitude(factors):
        r, rad = Fraction(1), Fraction(1)
        for term in factors:
            if term.func == m.Pow and term.exp == m.S.Half:
                base = rational(term.base)
                if base <= 0:
                    raise ValueError("not a positive real radical")
                rad *= base
            else:
                r *= rational(term)
        return r, rad

    out = [[Fraction(0) for _ in range(n)] for _ in range(n)]
    for state, weight in result.args:
        w = rational(weight)
        vec = [(Fraction(0), Fraction(1)) for _ in range(n)]
        used = set()
        for term in m.Add.make_args(state):
            factors = m.Mul.make_args(term)
            basis = [v for v in factors if type(v).__name__ == "Qubit"]
            if len(basis) != 1 or len(basis[0].args) != n.bit_length() - 1:
                return unknown("not a computational basis ket")
            bits = tuple(map(rational, basis[0].args))
            if any(b not in (0, 1) for b in bits):
                return unknown("invalid qubit label")
            index = sum(int(b) << i for i, b in enumerate(reversed(bits)))
            if index in used:
                return unknown("noncanonical sum of basis terms")
            used.add(index)
            vec[index] = amplitude([v for v in factors if v is not basis[0]])
        for i, (x, r) in enumerate(vec):
            for j, (y, s) in enumerate(vec):
                if not x or not y:
                    continue
                rad = r * s
                p, q = isqrt(rad.numerator), isqrt(rad.denominator)
                if (p * p, q * q) != (rad.numerator, rad.denominator):
                    return unknown("outer product outside the rational fragment")
                out[i][j] += w * x * y * Fraction(p, q)
    for i in range(n):
        for j in range(n):
            if out[i][j] != a[i][j]:
                return bad(
                    "density-outer-product",
                    row=i,
                    col=j,
                    expected=str(a[i][j]),
                    returned=str(out[i][j]),
                )
    return good()


def group_normality(subgroup, ambient, strict, result):
    if type(strict) is not bool or type(result) is not bool:
        return unknown("not a Boolean normality query")
    if any(type(g).__name__ != "PermutationGroup" for g in (subgroup, ambient)):
        return unknown("not explicit permutation groups")
    if subgroup.degree > ambient.degree:
        return unknown("candidate degree exceeds the ambient action")
    n = max(subgroup.degree, ambient.degree)
    if not 1 <= n <= 5:
        return unknown("group enumeration budget")
    identity = tuple(range(n))

    def compose(a, b):
        return tuple(a[j] for j in b)

    def elements(group):
        generators = []
        for gen in group.generators:
            array = tuple(gen.array_form)
            if len(array) > n or sorted(array) != list(range(len(array))):
                raise ValueError("invalid generator")
            generators.append(array + identity[len(array) :])
        seen = {identity}
        pending = [identity]
        while pending:
            a = pending.pop()
            for b in generators:
                c = compose(a, b)
                if c not in seen:
                    seen.add(c)
                    pending.append(c)
        return seen

    if strict and subgroup.degree != ambient.degree:
        expected, witness = False, "different degrees in strict mode"
    else:
        h, g = elements(subgroup), elements(ambient)
        missing = min(h - g, default=None)
        expected, witness = missing is None, missing
        if expected:
            for conjugator in sorted(g):
                inverse = tuple(conjugator.index(i) for i in identity)
                missing = next(
                    (
                        a
                        for a in sorted(h)
                        if compose(compose(conjugator, a), inverse) not in h
                    ),
                    None,
                )
                if missing is not None:
                    expected, witness = False, (conjugator, missing)
                    break
    return (
        good()
        if result == expected
        else bad("permutation-normality", expected=expected, witness=witness)
    )


def e_reflection_matrix(m, group, word, result):
    from fractions import Fraction

    cartan = getattr(group, "cartan_type", None)
    if getattr(cartan, "series", None) != "E" or cartan.rank() not in (6, 7, 8):
        return unknown("not an E-series Weyl group")
    if (
        not isinstance(word, str)
        or len(word) > 32
        or not isinstance(result, m.MatrixBase)
    ):
        return unknown("not a bounded first-reflection power")
    letters = word.split("*")
    if any(letter != "r1" for letter in letters):
        return unknown("not a first-reflection power")
    if result.shape != (8, 8):
        return bad("weyl-e-reflection-shape", expected=(8, 8), returned=result.shape)
    # alpha = signs / 2 has norm squared 2. The reflection is I - alpha alpha^T.
    signs = (1, -1, -1, -1, -1, -1, -1, 1)
    for i, a in enumerate(signs):
        for j, b in enumerate(signs):
            expected = Fraction(int(i == j))
            if len(letters) % 2:
                expected -= Fraction(a * b, 4)
            got = rational(result[i, j])
            if got != expected:
                return bad(
                    "weyl-e-reflection-entry",
                    word=word,
                    row=i,
                    col=j,
                    expected=str(expected),
                    returned=str(got),
                )
    return good()


def g2_order(group, word, result):
    cartan = getattr(group, "cartan_type", None)
    if getattr(cartan, "series", None) != "G" or cartan.rank() != 2:
        return unknown("not a G2 Weyl group")
    if not isinstance(word, str) or len(word) > 192:
        return unknown("not a bounded reflection word")
    letters = word.split("*")
    if any(letter not in ("r1", "r2") for letter in letters):
        return unknown("unsupported reflection word")
    # The two reflections on the hexagon are i -> -i and i -> 1-i.
    # Their product rotates by one step, so the action realizes the
    # faithful dihedral group with Coxeter exponent 6 for G2.
    from math import gcd

    shift, sign = 0, 1
    for letter in letters:
        shift += sign * (letter == "r2")
        sign = -sign
    expected = 2 if sign == -1 else 6 // gcd(shift, 6)
    if type(result) not in (int, float):
        return unknown("not a scalar order")
    return (
        good()
        if result == expected
        else bad("weyl-g2-order", word=word, expected=expected)
    )


def one_row_power_qr(m, a, q, r):
    if not all(isinstance(v, m.MatrixBase) for v in (a, q, r)) or (
        a.shape,
        q.shape,
        r.shape,
    ) != ((1, 2), (1, 1), (1, 2)):
        return None
    head, k = a[0, 0], a[0, 1]
    if (
        head.func != m.Pow
        or type(head.exp) is not m.Symbol
        or head.exp._assumptions_orig
    ):
        return None
    y = head.exp
    base = rational(head.base)
    if base >= 0 or not k.is_Rational:
        return None
    # For base=-b<0, the principal Log is log(b)+i*pi. Thus
    # |(-b)**y| = b**Re(y) * exp(-pi*Im(y)), strictly positive
    # at every finite complex y. Q=head/norm is unitary and QR=A.
    b = -head.base
    magnitude = b ** m.re(y) * m.exp(-m.pi * m.im(y))
    inverse_power = m.Pow(base.numerator, -y) * m.Pow(base.denominator, y)
    if (
        q[0, 0] == head / magnitude
        and r[0, 0] == magnitude
        and r[0, 1]
        in (
            k * magnitude / head,
            k * magnitude * inverse_power,
        )
    ):
        return good()
    return None


def closed_dyadic_qr_reconstruction(m, a, q, r):
    """Check a nonzero-pivot point near cancellation, without replaying QR."""
    if not all(isinstance(v, m.MatrixBase) for v in (a, q, r)):
        return None
    if (a.shape, q.shape, r.shape) != ((2, 3), (2, 2), (2, 3)):
        return None
    z = m.Symbol("z")
    if tuple(a) != (m.sqrt(3) / 2, z - m.Float("2.5"), m.exp(m.S.Half), -1, 5, 1):
        return None
    # In the exact chart, the first column is (a0, -1), and its
    # orthogonal complement is (1, a0). The determinant D controls the
    # phase of the second column. The norm h is |D|/sqrt(N), so the
    # following reconstruction formulas use only denominators nonzero
    # whenever D != 0. Expand only products of these exact coefficients.
    a0, c = m.sqrt(3) / 2, m.exp(m.S.Half)
    b = z - m.Rational(5, 2)
    determinant = b + 5 * a0
    n = m.Rational(7, 4)
    t = m.sqrt(n)
    v, w = (m.expand_mul(coefficient * determinant / n) for coefficient in (1, a0))
    h = m.sqrt(m.Abs(v) ** 2 + m.Abs(w) ** 2)
    if tuple(q) == (a0 / t, v / h, -1 / t, w / h) and tuple(r)[:5] == (
        t,
        t * m.expand_mul((a0 * b - 5) / n),
        t * m.expand_mul((a0 * c - 1) / n),
        0,
        h,
    ):
        conjugate = m.conjugate(determinant)
        denominator = m.expand_mul(4 * determinant * conjugate)
        numerator = m.expand_mul(4 * conjugate * (c + a0))
        if r[1, 2] == h * m.Add(
            *(term / denominator for term in m.Add.make_args(numerator))
        ):
            return {**good(), "scope": "generic-nonzero-pivot"}
    try:
        from flint import acb
        from just.referee._referee import Evaluator, Uncertified, precision
    except ImportError:
        return None
    with precision(192):
        # The leading determinant is exactly 10**-6 here, not zero.
        point = (5 - 5 * acb(3).sqrt()) / 2 + acb(10) ** -6
        ev = Evaluator({z: point}, analytic=False)
        try:
            residual = abs(
                ev(q[0, 0]) * ev(r[0, 2]) + ev(q[0, 1]) * ev(r[1, 2]) - ev(a[0, 2])
            )
        except (Uncertified, ArithmeticError, ValueError, TypeError):
            return None
        if residual > 1:
            return bad(
                "qr-closed-dyadic-reconstruction",
                z="(5-5*sqrt(3))/2+1/10**6",
                row=0,
                column=2,
                absolute_error_lower_bound=1,
            )
    return None


def affine_float_pivot_qr(m, a, q, r):
    """Check the two-row affine pivot on its generic, nonzero-pivot domain."""
    from just.fuzzing._wigner_certificates import dyadic

    if (a.shape, q.shape, r.shape) != ((2, 3), (2, 2), (2, 3)):
        return None
    lhs, mid, w, zero, pivot, rhs = tuple(a)
    if (lhs, mid, zero, rhs) not in ((1, 3, 0, 2), (1, 0, 0, 2)):
        return None
    constants = pivot.atoms(m.Float)
    if len(constants) != 1:
        return None
    (f,) = constants
    _, mantissa, exponent, _ = f._mpf_
    if abs(exponent) + int(mantissa).bit_length() > 512 or dyadic(f) != 20000014336:
        return None
    params = {v.name: v for v in pivot.free_symbols if type(v) is m.Symbol}
    z = params.get("z")
    n = params.get("n")
    if z is None or z._assumptions_orig:
        return None
    if n is None:
        if set(params) != {"z"} or pivot != z + f or w != 0:
            return None
    elif (
        set(params) != {"z", "n"}
        or n._assumptions_orig != {"negative": True}
        or pivot != n + z + f
        or type(w) is not m.Symbol
        or w._assumptions_orig != {"nonzero": True}
    ):
        return None
    norm = m.Abs(pivot)
    if tuple(q) != (1, 0, 0, pivot / norm) or tuple(r)[:5] != (1, mid, w, 0, norm):
        return None
    if r[1, 2] == 2 * norm / pivot:
        return {**good(), "scope": "generic-nonzero-pivot"}
    rules = {}
    for value in r[1, 2].atoms(m.Float):
        _, mantissa, exponent, _ = value._mpf_
        if abs(exponent) + int(mantissa).bit_length() > 512:
            return None
        number = dyadic(value)
        rules[value] = m.Rational(number.numerator, number.denominator)
    if n is None:
        sample = {z: m.Integer(1 - 20000014336)}
    else:
        sample = {z: m.Integer(2 - 20000014336), n: -m.S.One}
    at = r[1, 2].xreplace(rules).xreplace(sample)
    if at.is_Rational and abs(at - 2) > 1:
        # At the selected point Q is the identity. This is a gross
        # reconstruction error, not a last-bit QR rounding difference.
        return bad(
            "qr-affine-pivot-reconstruction",
            at={str(k): str(v) for k, v in sample.items()},
            expected=2,
            returned=str(at),
        )
    return None


def rank_one_affine_qr(m, a, q, r):
    """Check the reduced factors on the generic nonzero-pivot chart."""
    if not all(isinstance(v, m.MatrixBase) for v in (a, q, r)) or (
        a.shape,
        q.shape,
        r.shape,
    ) != ((2, 2), (2, 1), (1, 2)):
        return None
    if a[0, 0] != 0 or a[0, 1] != 0:
        return None
    pivot, tail = a[1, 0], a[1, 1]
    if type(pivot) is not m.Add or len(pivot.args) != 2:
        return None
    if 1 in pivot.args and tail in (2, 4):
        (x,) = (term for term in pivot.args if term != 1)
        if type(x) is not m.Symbol or x._assumptions_orig:
            return None
        conjugate = m.conjugate(x)
        # D=(x+1)*(conjugate(x)+1)=Abs(x+1)**2. Both
        # columns lie in the span of the second basis vector, so the
        # chart x != -1 needs only one unit column.
        d = x * conjugate + x + conjugate + 1
        norm = m.Abs(pivot)
        if tuple(q) == (0, pivot / norm) and tuple(r) in (
            (norm, norm * (tail * conjugate / d + tail / d)),
            (norm, norm * tail / pivot),
        ):
            return {**good(), "scope": "generic-nonzero-qr-pivot"}
        return None
    params = pivot.args
    if not all(type(t) is m.Symbol for t in params):
        return None
    x, v = sorted(params, key=lambda t: bool(t._assumptions_orig))
    if x._assumptions_orig or v._assumptions_orig != {"real": True}:
        return None
    others = tail.free_symbols - {x}
    if len(others) != 1:
        return None
    (z,) = others
    if type(z) is not m.Symbol or z._assumptions_orig or z == v or tail != x / z:
        return None
    norm = m.Abs(pivot)
    if tuple(q) == (0, pivot / norm) and tuple(r) in (
        (norm, x * norm / (z * pivot)),
        (norm, x * norm / (z * x + z * v)),
    ):
        # On z != 0 and pivot != 0, conjugate(pivot)*pivot = norm**2.
        # Cancel the same pivot in the product, recovering both entries.
        return {**good(), "scope": "generic-nonzero-qr-pivot"}
    return None


def euler_gamma_pivot_qr(m, a, q, r):
    if not all(isinstance(v, m.MatrixBase) for v in (a, q, r)) or (
        a.shape,
        q.shape,
        r.shape,
    ) != ((2, 3), (2, 2), (2, 3)):
        return None
    x = a[1, 2]
    if type(x) is not m.Symbol or x._assumptions_orig:
        return None
    g = m.EulerGamma
    h = a[0, 0]
    if h not in (4, 5) or tuple(a) != (h, 5, 2, g**-2, 0, x):
        return None
    d = h * h + g**-4
    t = h * h * g * g + g**-2
    # t=g²*d; these are the projected residual coordinates of (5,0).
    u, v = 5 - 5 * h * h / d, -5 * h / t
    square = u * u + v * v
    b, c = m.sqrt(d), m.sqrt(square)
    if tuple(q) != (h / b, u / c, g**-2 / b, v / c):
        return None
    if tuple(r)[:5] != (b, 5 * h / b, b * (2 * h / d + x / t), 0, c):
        return None
    # The divisions are safe: g>0, d,t>0, and v is nonzero.
    # Q has orthonormal real columns by construction; the last entry
    # below is (2*u+x*v)/c with the positive denominators distributed.
    expanded = c * (
        10 / square
        - 10 * h * h / m.expand_mul(d * square)
        - 5 * h * x / m.expand_mul(t * square)
    )
    if r[1, 2] in ((2 * u + x * v) / c, expanded):
        return good()
    return None


def pi_affine_pivot_qr(m, a, q, r):
    """Check the historical pi column on its nonsingular chart."""
    if not all(isinstance(v, m.MatrixBase) for v in (a, q, r)) or (
        a.shape,
        q.shape,
        r.shape,
    ) != ((2, 3), (2, 2), (2, 3)):
        return None
    h, odd, last, slope, pi, zero = a
    if (h, pi, zero) != (3, m.pi, 0) or type(odd) is not m.Symbol:
        return None
    scale, real = slope.as_coeff_Mul()
    if (
        scale != 2
        or type(real) is not m.Symbol
        or real._assumptions_orig != {"real": True}
    ):
        return None
    if (
        odd._assumptions_orig != {"odd": True}
        or not last.is_Pow
        or last.exp not in (2, 3)
    ):
        return None
    if type(last.base) is not m.Symbol or last.base._assumptions_orig:
        return None
    d = 4 * real**2 + 9
    u = odd - 9 * odd / d - 6 * pi * real / d
    v = pi - 6 * odd * real / d - 4 * pi * real**2 / d
    sq = u**2 + v**2
    b, c = m.sqrt(d), r[1, 1]
    if c not in (m.sqrt(sq), m.sqrt((-u) ** 2 + (-v) ** 2)):
        return None
    if tuple(q) != (3 / b, u / c, 2 * real / b, v / c):
        return None
    if tuple(r)[:5] != (b, b * (3 * odd / d + 2 * pi * real / d), 3 * last / b, 0, c):
        return None
    # The real residual (u,v) is nonzero iff 3*pi-2*real*odd
    # is nonzero. On that chart it is orthogonal to (3,2*real).
    # The last entry is its unit projection of (last,0), with the
    # two terms of the projection subtraction having a common denominator.
    expanded = c * (
        odd * last / sq
        - 9 * odd * last / m.expand_mul(d * sq)
        - 6 * pi * real * last / m.expand_mul(d * sq)
    )
    if r[1, 2] in (u * last / c, expanded):
        return {**good(), "scope": "generic-nonzero-qr-pivot"}
    return None


def complex_ratio_pivot_qr(m, a, q, r):
    """Check Gram projections for the historical complex-ratio first column."""
    if not all(isinstance(v, m.MatrixBase) for v in (a, q, r)) or (
        a.shape,
        q.shape,
        r.shape,
    ) != ((2, 3), (2, 2), (2, 3)):
        return None
    ratio, second, last, five, zero, scale = a
    if (five, zero) != (5, 0) or second not in (m.Rational(1, 4), m.Rational(3, 4)):
        return None
    if type(last) is not m.Symbol or last._assumptions_orig != {"rational": True}:
        return None
    if scale not in (m.exp(100), m.exp(102)):
        return None
    x, z = ratio.as_numer_denom()
    if (
        any(type(v) is not m.Symbol or v._assumptions_orig for v in (x, z))
        or x == z
        or ratio != x / z
    ):
        return None
    cx, cz = m.conjugate(x), m.conjugate(z)
    xx, zz = x * cx, z * cz
    d, t = 4 * xx + 100 * zz, 4 * xx / z + 100 * cz
    k = 4 * second
    u, v = second - k * xx / d, -5 * k * cx / t
    b = m.sqrt(m.Abs(ratio) ** 2 + 25)
    c = m.sqrt((5 * k) ** 2 * m.Abs(cx / t) ** 2 + m.Abs(-u) ** 2)
    if tuple(q) != (ratio / b, u / c, 5 / b, v / c):
        return None
    if tuple(r)[:5] != (
        b,
        k * b * cx / t,
        b * (last * cx / (xx / z + 25 * cz) + 5 * scale / (xx / zz + 25)),
        0,
        c,
    ):
        return None
    # On z != 0, d=4*|x|²+100*|z|²>0 and t=d/z. The residual
    # (u,v) is orthogonal to the first column, and u=25*k*|z|²/d>0.
    # Thus all denominators below are nonzero. Read the final entry
    # as (u*last+conjugate(v)*scale)/c with distributed denominators.
    tt = 16 * xx**2 / zz + 800 * xx + 10000 * zz
    real_square = u**2 + (5 * k) ** 2 * xx / tt
    expanded_d = m.expand_mul(d * real_square)
    expanded_t = m.expand_mul(expanded_d / cz)
    common = -k * last * xx / expanded_d - 5 * k * x * scale / expanded_t
    if r[1, 2] in tuple(
        c * (entry + common)
        for entry in (
            second * last / real_square,
            k * last / m.expand_mul(4 * real_square),
        )
    ):
        return {**good(), "scope": "generic-nonzero-qr-pivot"}
    return None


def integer_affine_qr(m, a, q, r):
    """Check the historical affine QR pair, including all integer pivots."""
    from fractions import Fraction as Q

    if (a.shape, q.shape, r.shape) != ((2, 3), (2, 2), (2, 3)):
        return None
    symbols = a.free_symbols
    if len(symbols) != 1:
        return None
    (k,) = symbols
    if type(k) is not m.Symbol or k._assumptions_orig != {"integer": True}:
        return None
    if tuple(a) not in ((1, -1, 0, 3, 2 * k, 1), (1, -1, 1, 3, 2 * k, 1)):
        return None
    # Residual of column two after projection on (1,3) is (-3j,j),
    # j=(2k+3)/10. The only possible zero norm is k=-3/2, excluded.
    j = k / 5 + m.Rational(3, 10)
    v = -3 * k / 5 - m.Rational(9, 10)
    squared = j**2 + v**2
    norm = r[1, 1]
    if norm not in (m.sqrt(squared), m.sqrt(j**2 + (-v) ** 2)):
        return None
    root = m.sqrt(10)
    if tuple(q) != (root / 10, v / norm, 3 * root / 10, j / norm):
        return None
    if tuple(r)[:5] != (
        root,
        root * (3 * k / 5 - m.Rational(1, 10)),
        root * (a[0, 2] + 3) / 10,
        0,
        norm,
    ):
        return None
    factors = list(m.Mul.make_args(r[1, 2]))
    if norm not in factors:
        return None
    factors.remove(norm)
    try:
        num, den, excluded = alg.expression(m, m.Mul(*factors), k)
        s, _, _ = alg.expression(m, squared, k)
        target, _, _ = alg.expression(m, v * a[0, 2] + j, k)
        # No denominators were cancelled in the parser. Certify that
        # their only possible root is the excluded pivot as well.
        for pole in [den, *excluded]:
            if pole == alg.ZERO:
                return None
            while len(pole) > 1:
                pole, rem = alg.divide_linear(pole, -Q(3, 2))
                if rem:
                    return None
        if alg.mul(num, s) == alg.mul(den, target):
            return good()
    except (ValueError, TypeError, ArithmeticError):
        return None
    return None


def affine_ode_hints(m, expr, result):
    applied = expr.atoms(m.core.function.AppliedUndef)
    if len(applied) != 1:
        return unknown("not one scalar differential equation")
    (f,) = applied
    if len(f.args) != 1 or type(f.args[0]) is not m.Symbol:
        return unknown("not one scalar ODE variable")
    (x,) = f.args
    if not any(expr == f.diff(x, 2) + 3 * f.diff(x) + a * f - 4 for a in (1, 2, 3)):
        return unknown("not the affine constant-coefficient ODE fragment")
    common = (
        "nth_linear_constant_coeff_undetermined_coefficients",
        "nth_linear_constant_coeff_variation_of_parameters",
        "nth_linear_constant_coeff_variation_of_parameters_Integral",
    )
    # A constant shift 4/a plus the two distinct characteristic modes
    # spans the full solution family. The common hints cover it. Track
    # the extra factorable route as an exact hint-list variation, not
    # a claim that the returned tuples are the same or every hint works.
    if result in (common, ("factorable", *common)):
        return {**good(), "scope": "affine-ode-hint-variation"}
    return unknown("different ODE hint coverage")


def rounded_nullspace(m, matrix, result):
    from just.fuzzing._wigner_certificates import dyadic, surd_ulp

    if not isinstance(matrix, m.MatrixBase) or matrix.shape != (2, 2):
        return unknown("not a two-by-two nullspace")
    a, b, c, d = matrix
    if not a.is_Integer or not a or type(b) is not m.Float or c != 0 or d != 0:
        return unknown("not a rank-one integer/dyadic row")
    if not isinstance(result, (list, tuple)) or len(result) != 1:
        return unknown("not a single normalized null vector")
    (v,) = result
    if not isinstance(v, m.MatrixBase) or v.shape != (2, 1) or v[1, 0] != 1:
        return unknown("not a normalized null vector")
    u = v[0, 0]
    if type(u) is not m.Float or u._prec != b._prec or not 2 <= b._prec <= 256:
        return unknown("not a null vector at the input precision")
    if abs(u._mpf_[2]) > 4096 or abs(b._mpf_[2]) > 4096:
        return unknown("null vector exponent budget")
    exact = -dyadic(b) / rational(a)
    if not exact:
        return unknown("zero coefficient outside this rounding check")
    spacing = surd_ulp(exact, 1, b._prec)
    actual = dyadic(u)
    # The exact nullspace is spanned by (-b/a, 1). Accept either
    # adjacent representable value of -b/a, not arbitrary tolerances.
    if (actual / spacing).denominator == 1 and abs(actual - exact) < spacing:
        return {**good(), "scope": "faithful-nullspace-rounding"}
    return unknown("nullspace coefficient is not faithfully rounded")


def rational_qr(m, a, q, r):
    if not all(
        isinstance(mat, m.MatrixBase) and 0 <= mat.rows <= 8 and 0 <= mat.cols <= 8
        for mat in (a, q, r)
    ):
        return unknown("not a bounded matrix factorization")
    # Conversion admits only exact rationals; no evaluated matrix products
    # or assumptions about the returned factors are needed.
    a0, q0, r0 = ([rational(v) for v in mat] for mat in (a, q, r))
    n, p = a.shape
    k = q.cols
    if q.rows != n or r.shape != (k, p):
        return bad("qr-shape", input=a.shape, q=q.shape, r=r.shape)
    for i in range(k):
        for j in range(i):
            if j < p and r0[i * p + j]:
                return bad("qr-triangular", row=i, column=j)
        for j in range(i, k):
            if sum(q0[t * k + i] * q0[t * k + j] for t in range(n)) != (i == j):
                return bad("qr-gram", row=i, column=j)
    for i in range(n):
        for j in range(p):
            if sum(q0[i * k + t] * r0[t * p + j] for t in range(k)) != a0[i * p + j]:
                return bad("qr-reconstruction", row=i, column=j)
    return good()


def rational_quaternion_exponential(m, expr, got):
    if type(expr).__name__ != "Quaternion" or type(got).__name__ != "Quaternion":
        return unknown("not a quaternion result")
    if len(set(expr.args)) == 4 and all(
        isinstance(t, m.Symbol) and not t._assumptions_orig for t in expr.args
    ):
        a, *v = expr.args
        radius = m.sqrt(sum(t**2 for t in v))
        scalar = m.exp(a)
        expected = (scalar * m.cos(radius), *(t * scalar * m.sinc(radius) for t in v))
        if got.args == expected:
            return good()
        # The zero vector is allowed. Use direct substitution into the
        # returned formula, not into the input followed by another exp call.
        at_zero = {t: m.S.Zero for t in v}
        if any(t.xreplace(at_zero) == m.nan for t in got.args[1:]):
            return bad("symbolic-quaternion-exponential-hole", vector=(0, 0, 0))
        return unknown("unsupported symbolic quaternion exponential")
    a, b, c, d = map(rational, expr.args)
    norm = b * b + c * c + d * d
    radius = m.sqrt(m.Rational(norm.numerator, norm.denominator))
    scalar = m.exp(m.Rational(a.numerator, a.denominator))
    # Split q=a+v, with v*v=-norm. Even and odd powers give cosine
    # and the entire sinc coefficient, respectively.
    if not norm:
        if got.args == (scalar, m.S.Zero, m.S.Zero, m.S.Zero):
            return good()
        if any(value == m.nan for value in got.args):
            return bad(
                "scalar-quaternion-exponential",
                returned=repr(got),
                expected=repr(scalar),
            )
        return unknown("scalar quaternion output not identified")
    expected = (
        scalar * m.cos(radius),
        *(value * scalar * m.sin(radius) / radius for value in expr.args[1:]),
    )
    actual = tuple(
        value.xreplace({m.sinc(radius): m.sin(radius) / radius}) for value in got.args
    )
    return (
        good()
        if actual == expected
        else unknown("nonzero quaternion components not identified")
    )


def state_space_series(expression, got):
    """Compare exact SISO transfer functions via independent determinants."""
    from math import prod

    from just.fuzzing._fuzz_extended_checks import eliminate

    def prepare(system):
        a, b, c, d = (getattr(system, key) for key in "ABCD")
        n = a.rows
        if not (
            1 <= n <= 8
            and a.shape == (n, n)
            and b.shape == (n, 1)
            and c.shape == (1, n)
            and d.shape == (1, 1)
        ):
            raise ValueError("not a bounded SISO realization")
        block = [[rational(a[i, j]) for j in range(n)] for i in range(n)]
        return (
            n,
            block,
            [rational(b[i, 0]) for i in range(n)],
            [rational(c[0, i]) for i in range(n)],
            rational(d[0, 0]),
        )

    def transfer(system, at):
        n, a, b, c, d = system
        matrix = [[at * (i == j) - a[i][j] for j in range(n)] for i in range(n)]
        _, denom = eliminate(matrix)
        if not denom:
            raise ZeroDivisionError
        _, numer = eliminate(
            [row + [v] for row, v in zip(matrix, b, strict=True)]
            + [[-v for v in c] + [d]]
        )
        return numer / denom

    inputs = expression.args
    if type(expression).__name__ != "Series" or not 1 <= len(inputs) <= 8:
        return unknown("not a bounded state-space series")
    if any(type(system).__name__ != "StateSpace" for system in (*inputs, got)):
        return unknown("not all state-space realizations")
    stages = [prepare(system) for system in inputs]
    candidate = prepare(got)
    degree = sum(stage[0] for stage in stages) + candidate[0]
    # Cross-multiplication has degree at most degree, and at most degree
    # probe points are poles of the displayed realizations.
    count = 0
    for at in range(2 * degree + 1):
        try:
            expected = prod(transfer(stage, at) for stage in stages)
            actual = transfer(candidate, at)
        except ZeroDivisionError:
            continue
        if expected != actual:
            return bad(
                "state-space-series-transfer",
                probe=at,
                expected=str(expected),
                returned=str(actual),
            )
        count += 1
        if count > degree:
            return good()
    return unknown("not enough regular exact transfer probes")


def infinite_complex_sum(m, expr, fact, result):
    if fact not in ("is_extended_positive", "is_extended_negative", "is_extended_real"):
        return unknown("not a sign or realness query")
    terms = m.Add.make_args(expr)
    if len(terms) != 2 or sum(v in (m.oo, -m.oo) for v in terms) != 1:
        return unknown("not a real infinity plus one term")
    term = next(v for v in terms if v not in (m.oo, -m.oo))
    negative_roots = 0
    for factor in m.Mul.make_args(term):
        if factor.is_Rational and rational(factor):
            continue
        if factor.func != m.Pow or factor.exp not in (
            m.Rational(1, 2),
            m.Rational(-1, 2),
        ):
            return unknown("outside a rational multiple of square roots")
        base = factor.base
        if base.is_Rational and rational(base) > 0:
            continue
        if (
            isinstance(base, m.Symbol)
            and base._assumptions_orig.get("negative") is True
        ):
            negative_roots += 1
        else:
            return unknown("square-root domain not proved")
    if negative_roots != 1:
        return unknown("nonzero imaginary component not proved")
    if result is True:
        return bad(
            "infinite-complex-sum-real-sign", fact=fact, imaginary_term=repr(term)
        )
    return good() if result is False else unknown("assumption was not decided")


def degenerate_exp_primitive(m, expr, x, result):
    """Check both branches of the primitive of x*exp(a+shift+b*x)."""
    parameters = expr.free_symbols - {x}
    if len(parameters) != 2 or result.func != m.Piecewise or len(result.args) != 2:
        return None
    if any(type(p) is not m.Symbol or p._assumptions_orig for p in parameters):
        return None
    (generic, condition), (special, default) = result.args
    if default != m.true:
        return None
    for a, b in (tuple(parameters), tuple(reversed(tuple(parameters)))):
        for shift in (0, 1):
            phase = a + shift + b * x
            if expr != x * m.exp(phase):
                continue
            if condition not in (m.Ne(b, 0), m.Ne(b**2, 0)):
                return None
            # Verify both parameter regions by the product rule. The
            # constant exponential on b=0 is exp(a+shift), not one.
            if generic != (b * x - 1) * m.exp(phase) / b**2:
                return None
            if special in (
                x**2 * m.exp(a + shift) / 2,
                x**2 * m.exp(a) * m.exp(m.Integer(shift)) / 2,
            ):
                return good()
            if special == x**2 / 2:
                return bad(
                    "degenerate-exponential-primitive",
                    a=1,
                    b=0,
                    x=1,
                    expected_derivative=f"exp({1 + shift})",
                    returned_derivative="1",
                )
    return None


def dropped_cotangent_pole(m, expr, x, result):
    """A polynomial cannot be a primitive of the documented simple pole."""
    terms = m.Add.make_args(expr)
    regular = [term for term in terms if term.is_Rational is True]
    if len(terms) != 2 or len(regular) != 1:
        return None
    pole = next(term for term in terms if term not in regular)
    factors = m.Mul.make_args(pole)
    if len(factors) != 2:
        return None
    cot = next((factor for factor in factors if factor.func == m.cot), None)
    if cot is None:
        return None
    (parameter,) = cot.args
    if not isinstance(parameter, m.Symbol) or parameter == x:
        return None
    if parameter._assumptions_orig != {"positive": True}:
        return None
    reciprocal = next(factor for factor in factors if factor != cot)
    if reciprocal.func != m.Pow or reciprocal.exp != -1:
        return None
    try:
        denominator = intervals.polynomial(m, reciprocal.base, x)
    except ValueError:
        return None
    if len(denominator) != 2 or denominator[1] != 1:
        return None
    if result == regular[0] * x + cot * m.log(reciprocal.base):
        # On a defined local log germ the chain rule yields exactly
        # 1/(x-center). Both the logarithm and cot retain their poles.
        return {**good(), "scope": "local-simple-pole-primitive"}
    try:
        candidate = intervals.polynomial(m, result, x)
    except ValueError:
        return None
    derivative = alg.trim(
        [k * v for k, v in enumerate(candidate) if k] or list(alg.ZERO)
    )
    # Use p = pi/4, then cot(p) = 1. Find an interior point
    # where the residual is nonzero.
    # After multiplying by x - center, the residual is a nonzero
    # polynomial (its value at the center is 1), with at most this
    # many roots. This makes the finite search exhaustive.
    center = -denominator[0]
    for offset in range(1, len(derivative) + 2):
        x0 = center + offset
        expected = rational(regular[0]) + denominator[1] / offset
        returned = alg.evaluate(derivative, x0)
        if expected != returned:
            return bad(
                "dropped-simple-pole",
                at=str(x0),
                parameter="pi/4",
                expected=str(expected),
                returned=str(returned),
            )
    return None


def dyadic_affine_log_primitive(m, inp, x, got):
    """Check a polynomial plus a simple pole without rounding its coefficients."""
    from just.fuzzing._wigner_certificates import dyadic

    if not isinstance(got, m.Expr) or not inp.is_Add or x._assumptions_orig:
        return None
    others = inp.free_symbols - {x}
    if len(others) != 2 or any(
        type(v) is not m.Symbol or v._assumptions_orig for v in others
    ):
        return None
    # Do not let rebuilding eliminate a singular inverse, zero times
    # a log, or cancellation between several distinct log domains.
    terms = list(m.Add.make_args(got))
    log_terms = [t for t in terms if t.has(m.log)]
    if len(log_terms) != 1:
        return None
    factors = m.Mul.make_args(log_terms[0])
    logs = [f for f in factors if f.func == m.log]
    if len(logs) != 1 or any(f != logs[0] and not f.is_number for f in factors):
        return None
    if got.has(m.nan, m.oo, -m.oo, m.zoo) or any(
        not p.exp.is_Integer or p.exp < 0 for p in got.atoms(m.Pow)
    ):
        return None
    den_shift = m.Rational(7, 3)
    for z in others:
        y = next(iter(others - {z}))
        affine = x + z + den_shift
        for n in (4, 2):
            a = m.Rational(1, n)
            term = inp - x**3 - 10 - a / affine
            coeff, tail = term.as_coeff_Mul()
            if tail != y or not coeff.is_Float:
                continue
            # Decode stored binary coefficients, not decimal renderings.
            # Only the explicit positive log scale n*3 is admitted; its
            # derivative gives 1/affine without changing the pole or cut.
            rules = {}
            for f in got.atoms(m.Float) | {coeff}:
                _, mantissa, exponent, _ = f._mpf_
                if abs(exponent) > 512 or int(mantissa).bit_length() > 512:
                    return None
                q = dyadic(f)
                rules[f] = m.Rational(q.numerator, q.denominator)
            expected = (
                x**4 / 4
                + x * (10 + rules[coeff] * y)
                + a * m.log(3 * n * x + 3 * n * z + 7 * n)
            )
            if got.xreplace(rules) == expected:
                return good()
    return None


def parametric_primitive(m, inp, x, got):
    """Prove a polynomial derivative identity in x with one formal parameter.

    Each summand must factor into a total polynomial in x and a monomial
    in the parameter. Degree slices are checked independently; disagreement
    is conservative here because a witness must obey the parameter facts.
    """
    parameters = (inp.free_symbols | got.free_symbols) - {x}
    if len(parameters) != 1:
        return unknown("not one formal polynomial parameter")
    (parameter,) = parameters
    if not isinstance(parameter, m.Symbol) or parameter.is_commutative is not True:
        return unknown("not a commutative scalar parameter")

    def coefficients(expr):
        out = {}
        terms = m.Add.make_args(expr)
        if len(terms) > 65:
            raise ValueError("too many polynomial summands")
        for term in terms:
            degree = 0
            factors = []
            for v in m.Mul.make_args(term):
                if v == parameter:
                    degree += 1
                elif (
                    v.func == m.Pow
                    and v.base == parameter
                    and v.exp.is_Integer
                    and 0 <= v.exp <= 32
                ):
                    degree += int(v.exp)
                elif v.has(parameter):
                    raise ValueError("non-monomial parameter factor")
                else:
                    factors.append(v)
            if degree > 32:
                raise ValueError("parameter degree budget")
            # Parse factors independently to retain domain exclusions.
            poly = alg.ONE
            for factor in factors:
                poly = alg.mul(poly, intervals.polynomial(m, factor, x))
            out[degree] = alg.add(out.get(degree, alg.ZERO), poly)
        return out

    lhs, rhs = coefficients(inp), coefficients(got)
    for degree in lhs.keys() | rhs.keys():
        derivative = alg.trim(
            [i * v for i, v in enumerate(rhs.get(degree, alg.ZERO)) if i]
            or list(alg.ZERO)
        )
        if lhs.get(degree, alg.ZERO) != derivative:
            return unknown("parametric polynomial derivative not identified")
    return good()


def zero_imaginary_slope_limit(m, expr, rest, kw, result):
    if len(rest) != 2 or rest[1] not in (m.oo, -m.oo) or set(kw) - {"dir"}:
        return None
    x, _ = rest
    if type(x) is not m.Symbol or x._assumptions_orig or expr.func != m.Pow:
        return None
    base, exponent = expr.args
    params = exponent.free_symbols - {x}
    if len(params) != 2 or any(
        type(v) is not m.Symbol or v._assumptions_orig for v in params
    ):
        return None
    y, z = sorted(params, key=str)
    if exponent != m.I * x * y * z:
        return None
    witness = {str(y): 0, str(z): 1}
    if base != -2:
        symbols = base.free_symbols
        if len(symbols) != 1:
            return None
        (r,) = symbols
        if (
            type(r) is not m.Symbol
            or r in {x, y, z}
            or r._assumptions_orig != {"real": True}
            or base != -2 - r
        ):
            return None
        witness[str(r)] = 0
    sign = m.sign(y * z * m.log(base))
    if result in (m.exp(m.I * m.oo * sign), m.exp(-m.I * m.oo * sign)):
        # The chosen finite nonzero base is raised to zero for every x.
        # The returned expression instead contains infinity times zero.
        return bad(
            "imaginary-power-limit-loses-zero-slope",
            parameters=witness,
            expected="1",
            returned="nan",
        )
    return None


def zero_asin_power_slope_limit(m, expr, rest, kw, result):
    if len(rest) != 2 or rest[1] not in (-m.oo, m.oo) or set(kw) - {"dir"}:
        return None
    x, _ = rest
    if type(x) is not m.Symbol or x._assumptions_orig or expr.func != m.Pow:
        return None
    base, exponent = expr.args
    params = exponent.free_symbols - {x}
    if base != m.asin(m.pi) or len(params) != 1:
        return None
    (r,) = params
    if (
        type(r) is not m.Symbol
        or r._assumptions_orig != {"real": True}
        or exponent not in (2 * r * x, 3 * r * x)
    ):
        return None
    # asin(pi) is finite and nonzero. With r=0 the exponent is zero
    # identically, whereas either signed infinity times sign(0) is NaN.
    direction = m.sign(r * m.log(base))
    if result in (m.exp(m.oo * direction), m.exp(-m.oo * direction)):
        return bad(
            "complex-power-limit-loses-zero-slope", r=0, expected="1", returned="nan"
        )
    return None


def negative_minimum_log_power_limit(m, expr, rest, kw, result):
    if len(rest) != 2 or rest[1] != 0 or kw != {"dir": "+-"} or expr.func != m.Pow:
        return None
    x, _ = rest
    if type(x) is not m.Symbol or x._assumptions_orig:
        return None
    z, r = m.Symbol("z"), m.Symbol("r", real=True)
    a, b = m.tan(z), m.cos(m.GoldenRatio)
    minimum = m.Min(a, b)
    if expr.base != minimum or expr.exp not in (m.log(x) + r + 4, m.log(x) + r + 6):
        return None
    # On the ordered domain, min(a,b)=(a+b-|a-b|)/2. Also
    # pi/2 < phi < pi (use pi<22/7 and phi>8/5), so the base is
    # strictly negative. On either side Log(x)=ln(|x|)+constant.
    # Thus the exponent of exp has ray -Log(base), with only
    # a bounded offset. Its real part gives zero or complex infinity;
    # when |base|=1 the phase oscillates and the formula gives NaN.
    expanded = (a + b - m.Abs(a - b)) / 2
    if result in (m.exp(-m.oo * m.sign(m.log(v))) for v in (minimum, expanded)):
        return {**good(), "scope": "requested-limit-germ"}
    return None


def unit_bessel_power_limit(m, expr, rest, kw, result):
    if (
        len(rest) != 2
        or rest[1] != 0
        or kw.get("dir", "+") != "+"
        or expr.func != m.Pow
    ):
        return None
    x, _ = rest
    base, exponent = expr.args
    y = m.Symbol("y")
    if exponent not in (m.bessely(y, x) / x, 3 * m.bessely(y, x) / x):
        return None
    k, z, r = m.Symbol("k", integer=True), m.Symbol("z"), m.Symbol("r", real=True)
    p = m.Symbol("p", positive=True)
    if base == p:
        sample = {p: m.S.One, y: m.S.Zero}
    elif base == (k - r) * m.Max(k, z):
        sample = {k: m.S.One, r: m.S.Zero, z: m.S.Zero, y: m.S.Zero}
    else:
        return None
    if result.func != m.exp or result.has(x) or not result.has(m.oo):
        return None
    # At the witness the base is exactly 1 and the order-zero Bessel
    # exponent is finite at every x>0, regardless of its singularity at 0.
    if result.xreplace(sample) == m.nan:
        return bad(
            "unit-base-singular-bessel-exponent",
            parameters={str(a): int(b) for a, b in sample.items()},
            expected="1",
            returned="nan",
        )
    return None


def imaginary_sinc_infinity(m, expr, rest, kw, result):
    if len(rest) != 2 or rest[1] not in (-m.oo, m.oo) or set(kw) - {"dir"}:
        return None
    x, _ = rest
    if type(x) is not m.Symbol or x._assumptions_orig:
        return None
    terms = m.Add.make_args(expr)
    for scale in (m.S.One, m.Integer(2), m.Integer(3), m.EulerGamma):
        carrier = m.sinc(m.I * scale * x)
        if carrier in terms:
            break
    else:
        return None
    offsets = tuple(a for a in terms if a != carrier)
    for term in offsets:
        coeff, monomial = term.as_coeff_Mul()
        if not coeff.is_Rational or (
            monomial != 1
            and any(
                type(f) is not m.Symbol or f == x or f.is_commutative is not True
                for f in m.Mul.make_args(monomial)
            )
        ):
            return None
    # For t=scale*x real, sinc(i*t)=sinh(t)/t. This is
    # even and grows without bound as |t| increases. A polynomial
    # offset independent of x is finite for every finite assignment.
    if result == m.oo:
        return good()
    if result == m.Add(*offsets, m.sinc(m.I * m.oo, evaluate=False)):
        return bad("imaginary-sinc-infinity", expected="oo", returned="sinc(I*oo)")
    free = result.free_symbols - expr.free_symbols
    if len(free) == 1:
        (w,) = free
        if (
            isinstance(w, m.Dummy)
            and w.is_positive is True
            and result == m.Add(*offsets, m.sinc(m.I * scale / w))
        ):
            return bad("imaginary-sinc-infinity", expected="oo", returned="free dummy")
    return None


def integer_slope_tangent_infinity(m, expr, rest, kw, result):
    if len(rest) != 2 or rest[1] not in (-m.oo, m.oo) or set(kw) - {"dir"}:
        return None
    x, _ = rest
    if type(x) is not m.Symbol or x._assumptions_orig:
        return None
    terms = m.Add.make_args(expr)
    varying = [a for a in terms if a.has(x)]
    if len(varying) != 1 or varying[0].func != m.tan:
        return None
    arg = varying[0].args[0]
    symbols = arg.free_symbols - {x}
    if len(symbols) != 1:
        return None
    (k,) = symbols
    if (
        type(k) is not m.Symbol
        or k._assumptions_orig != {"integer": True}
        or arg != k * x
    ):
        return None
    offset = m.Add(*(a for a in terms if not a.has(x)))
    sample = {k: m.S.One}
    for q in offset.free_symbols - {k}:
        if type(q) is not m.Symbol or q._assumptions_orig != {"rational": True}:
            return None
        sample[q] = m.S.Zero
    value = offset.xreplace(sample)
    if not (value.is_Rational or value.is_zero is True) or not result.has(
        m.tan(m.zoo * k)
    ):
        return None
    # At k=1 the tan term takes 0 and 1 (e.g. on sequences x=n*pi
    # and x=n*pi+pi/4), so no offset independent of x can make it
    # converge. At k=0 the original germ is constant.
    return bad(
        "integer-slope-tangent-does-not-converge",
        parameters={str(v): int(n) for v, n in sample.items()},
        expected="no limit",
        returned="tangent of complex infinity",
    )


def legendre_affine_limit(m, expr, rest, kw, result):
    if len(rest) != 2 or rest[1] != 1 or kw != {"dir": "+-"}:
        return None
    x, _ = rest
    if type(x) is not m.Symbol or x._assumptions_orig:
        return None
    params = expr.free_symbols - {x}
    by_facts = {
        tuple(v._assumptions_orig.items()): v for v in params if type(v) is m.Symbol
    }
    if len(params) != 3 or set(by_facts) != {
        (("even", True),),
        (("real", True),),
        (("integer", True),),
    }:
        return None
    e, r, k = (by_facts[((name, True),)] for name in ("even", "real", "integer"))
    degree = m.sin(m.Max(1, r))
    arg = x + 3 * e / 2
    scale = m.factorial(m.sqrt(2))
    for n in (5, 7):
        if expr != scale * m.legendre(degree, arg) * m.log(-k / n) / x:
            continue
        for maximum in (m.Max(1, r), (1 + r + m.Abs(1 - r)) / 2):
            constant = m.gamma(1 + m.sqrt(2)) * m.legendre(
                m.sin(maximum), 1 + 3 * e / 2
            )
            if result in (
                constant * (m.log(-k) - m.log(n)),
                constant * m.log(-k) - constant * m.log(n),
            ):
                # k=0 is outside the logarithm domain. Positive scaling
                # by 1/n does not change its principal argument. Because
                # e is even the center 1+3e/2 cannot be -1; P is regular
                # at +1 and continuous on each remaining real branch.
                return {**good(), "scope": "requested-limit-germ"}
    return None


def logarithmic_integral_limit(m, expr, rest, kw, got):
    if len(rest) != 2 or rest[1] != m.oo or set(kw) - {"dir"}:
        return None
    x, _ = rest
    if type(x) is not m.Symbol or x._assumptions_orig:
        return None
    log_x = m.log(x)
    ratio = log_x * m.li(x) / x
    # Integrate li'(t) = 1/log(t) by parts starting at 2. Three
    # iterations give x/L + x/L² + 2x/L³ plus a constant and
    # 6*integral_2^x dt/log(t)^4. Splitting at sqrt(x) bounds
    # this last integral by O(sqrt(x) + x/L^4).
    if expr == log_x * (ratio - 1):
        expected = 1
    elif expr == log_x**2 * (ratio - 1 - 1 / log_x):
        expected = 2
    else:
        offset = expr - ratio
        if offset not in (0, -1, -2):
            return None
        expected = 1 + int(offset)
    if got == expected:
        return good()
    if got in (m.oo, -m.oo) or getattr(got, "is_Rational", False):
        return bad("logarithmic-integral-tail", expected=expected, returned=str(got))
    return None


def central_scale_noncommutative_primitive(m, expr, x, result):
    """Verify local primitives in the one-generator algebra with central x."""
    from just.fuzzing._fuzz_gen import build

    y, a, n = (build(["sym", name], m) for name in ("y", "A", "n"))
    base = x * y * a
    if x != build(["sym", "x"], m):
        return None
    exponent = next((q for q in (n, 3 * n) if expr == base**q), None)
    if exponent is None:
        return None
    n = exponent
    generic = m.Ne(n, -1)
    native = m.Piecewise(
        (
            m.Piecewise((base ** (n + 1) / (n + 1), generic), (m.log(base), True))
            / (y * a),
            m.Ne(y, 0),
        ),
        (m.zoo * x, True),
    )
    reference = m.Piecewise(
        (x * base**n / (n + 1), generic), (m.log(x) / (y * a), True)
    )
    if result in (native, reference):
        # A is fixed and commutes with the argument of the power;
        # the local chain rule uses d(x*y*A)/dx = y*A. On the
        # logarithmic branch each log has derivative 1/x before
        # multiplication by the outside inverse scale. At y=0 there
        # is no germ of the negative-power integrand to certify.
        return {
            **good(),
            "scope": "defined-local-germs-central-variable-invertible-scale",
        }
    return None


def beta_shift_log_primitive(m, expr, x, result):
    """Compare primitives on every finite real-axis beta-extension fiber."""
    from just.fuzzing._fuzz_gen import build

    if x != build(["sym", "x"], m):
        return None
    shift = m.beta(build(["sym", "r"], m), -m.oo)
    if expr != m.log(x - shift):
        return None
    if result in ((x - shift) * expr - x, x * expr - x - shift * expr, x * expr - x):
        # If B(r,t) has a finite limit as real t tends to -infinity,
        # it is zero. Nonpositive integer r has poles for generic t.
        # Otherwise take t=-n-d with d chosen to avoid zeros of both
        # sine factors. Reflection gives
        #   B(r,t)=Gamma(r)*sin(pi*(r+t))/sin(pi*t)
        #          *Gamma(1-r-t)/Gamma(1-t).
        # The sine ratio is a fixed nonzero constant on this sequence,
        # and the gamma ratio is asymptotic to n**(-r). Thus r<0
        # rules out a finite limit, and r>0 forces any finite limit to
        # be zero. No existence claim for nonintegral r is needed.
        # On these defined fibers, each primitive is x*log(x)-x.
        return {**good(), "scope": "finite-real-beta-extension-primitive"}
    return None


def log_power_primitive(m, e, x, result):
    from just.fuzzing._fuzz_laurent_identity import check as same

    if type(x) is not m.Symbol or x._assumptions_orig or not isinstance(result, m.Expr):
        return None
    lx, lp = m.log(x), m.log(x**x)
    weight = next((n for n in (0, 1) if e == x**n * lp), None)
    if weight is None:
        return None
    n = weight
    l, p = m.symbols("_hunt_log _hunt_logpow")
    if result.free_symbols - {x} or x in (l, p):
        return None
    # On a regular branch cell, L'=1/x and P'=L+1. Compare
    # polynomial coefficients after substituting independent atoms.
    a = m.Rational(1, n + 1)
    b = m.Rational(1, n + 2)
    expected = a * x ** (n + 1) * p - a * b * x ** (n + 2) * (l + 1 - b)
    wrong = b * x ** (n + 2) * (l - b)
    observed = result.xreplace({lx: l, lp: p})
    if same(m, expected, observed) is not None:
        return good()
    if same(m, wrong, observed) is not None:
        # At x=4i, Im(x Log(x))=4 log(4) lies in (4,6), since
        # integrating 1/t on [1,2] gives 1/2 < log(2) < 3/4.
        # This lies strictly between pi and 2*pi, away from all cuts.
        # The purported derivative minus the integrand is 2*pi*i*x**n.
        return bad(
            "log-power-branch-antiderivative",
            x="4*I",
            difference=("2*I*pi", "-8*pi")[n],
        )
    return None


def oscillatory_falling_factorial_limit(m, expr, rest, kw, result):
    if (
        len(rest) != 2
        or rest[1] != m.oo
        or set(kw) - {"dir"}
        or kw.get("dir", "-") not in ("+", "-", "+-")
    ):
        return None
    x = rest[0]
    if type(x) is not m.Symbol or x._assumptions_orig or expr.func != m.Pow:
        return None
    p, exponent = expr.args
    if (
        type(p) is not m.Symbol
        or p._assumptions_orig != {"positive": True}
        or exponent.func != m.sinc
    ):
        return None
    params = exponent.free_symbols - {x}
    if len(params) != 2 or any(type(s) is not m.Symbol for s in params):
        return None
    r = next((s for s in params if s._assumptions_orig == {"real": True}), None)
    if r is None:
        return None
    (n,) = params - {r}
    if n._assumptions_orig != {"negative": True}:
        return None
    for degree in range(21):
        for j in (1, 2):
            if exponent != m.sinc(m.ff(degree, x) + x + n + 1 / r**j):
                continue
            if result in tuple(m.Limit(expr, x, m.oo, dir=d) for d in ("+", "-", "+-")):
                return good()
            # Specialize p=2,r=1,n=-2. At integers x>degree the
            # factorial is zero, giving a subsequential limit of 1.
            # At x=degree+1/2+m, odd m, 1/Gamma(1/2-m) is
            # negative and grows in magnitude by successive factors
            # m-1/2, eventually dwarfing x. Between those half-integers
            # and neighboring integers, the sinc argument has zeros
            # by continuity; on that subsequence the output is 2.
            witness = {"base": 2, "r": 1, "n": -2, "cluster_values": [1, 2]}
            if result == 1:
                return bad("falling-factorial-loses-oscillatory-excursions", **witness)
            dummies = result.free_symbols - expr.free_symbols
            if len(dummies) == 1:
                (w,) = dummies
                if (
                    type(w) is m.Dummy
                    and w.is_positive is True
                    and result
                    in tuple(
                        m.exp(m.log(p) * m.sinc(m.Mul(1 / w, r**-j, term)))
                        for term in (
                            w * n * r**j + w * r**j + w,
                            w * n * r**j + r**j + w,
                        )
                    )
                ):
                    return bad(
                        "falling-factorial-limit-leaks-auxiliary-variable", **witness
                    )
    return None


def modular_acos_limit_at_one(m, expr, rest, kw, result):
    if (
        len(rest) != 2
        or rest[1] != 1
        or set(kw) - {"dir"}
        or kw.get("dir", "+") not in ("+", "-", "+-")
    ):
        return None
    x = rest[0]
    if type(x) is not m.Symbol or x._assumptions_orig not in ({}, {"real": True}):
        return None
    params = expr.free_symbols - {x}
    if len(params) != 2 or any(type(s) is not m.Symbol for s in params):
        return None
    k = next((s for s in params if s._assumptions_orig == {"integer": True}), None)
    if k is None:
        return None
    (y,) = params - {k}
    num = m.acos(m.Mod(-m.S.Half, x))
    for offset in range(1, 33):
        if expr != num / (k**x * (y - offset)):
            continue
        # In (3/4, 5/4) the modulus quotient has floor -1. Thus the
        # numerator tends to acos(1/2) = pi/3. For nonzero k the fixed
        # principal logarithm makes k**x continuous at 1, even for k<0.
        # At y=offset the denominator is identically zero.
        if result in (
            m.pi / (3 * k * (y - offset)),
            m.pi / (3 * k * y - 3 * k * offset),
        ):
            return {**good(), "scope": "requested-limit-germ"}
    return None


def rational_base_limit_at_infinity(m, expr, rest, kw, result):
    if (
        len(rest) != 2
        or set(kw) - {"dir"}
        or kw.get("dir", "+") not in ("+", "-", "+-")
    ):
        return None
    x, point = rest
    if type(x) is not m.Symbol or x._assumptions_orig not in ({}, {"real": True}):
        return None
    if point not in (m.oo, -m.oo) or expr.func != m.Pow:
        return None
    base_expr, exponent = expr.args
    outer = 1
    if base_expr.func == m.Pow and exponent.is_Integer and 0 < abs(int(exponent)) <= 32:
        # A positive rational base stays positive on the real path, so
        # the real growth rate is multiplied by the outer integer power.
        outer = int(exponent)
        base_expr, exponent = base_expr.args
    if not base_expr.is_Rational:
        return None
    base = rational(base_expr)
    if base <= 0 or base == 1:
        return None
    offset, linear = exponent.as_independent(x, as_Add=True)
    if not offset.is_Rational:
        return None
    slope, tail = linear.as_coeff_Mul()
    if tail != x or not slope.is_Rational or not slope:
        return None
    grows = (base > 1) == (outer * slope > 0 if point == m.oo else outer * slope < 0)
    expected = m.oo if grows else m.S.Zero
    if result == expected:
        return good()
    if result in (m.oo, -m.oo, m.S.Zero) or getattr(result, "is_Rational", False):
        return bad(
            "rational-exponential-at-infinity",
            expected=str(expected),
            returned=str(result),
        )
    return None


def parameter_base_limit_at_negative_infinity(m, expr, rest, kw, result):
    if (
        len(rest) != 2
        or rest[1] != -m.oo
        or set(kw) - {"dir"}
        or kw.get("dir", "+") not in ("+", "-", "+-")
        or expr.func != m.Pow
    ):
        return None
    x, at = rest
    if type(x) is not m.Symbol or x._assumptions_orig not in ({}, {"real": True}):
        return None
    base, exponent = expr.args
    offset, varying = exponent.as_independent(x, as_Add=True)
    slope, variable = varying.as_coeff_Mul()
    if offset == 0:
        # An even integer parameter may be zero. At e=0 and r=1 the
        # remaining base is 1/2+cos(1/3)>1 by cos(t)>=1-t**2/2.
        even = [
            v
            for v in base.free_symbols
            if type(v) is m.Symbol and v._assumptions_orig == {"even": True}
        ]
        real = [
            v
            for v in exponent.free_symbols - {x}
            if type(v) is m.Symbol and v._assumptions_orig == {"real": True}
        ]
        if len(even) == len(real) == 1:
            e, r = even[0], real[0]
            if exponent == x / r and any(
                base == e ** m.Rational(n, 4) + m.S.Half + m.cos(m.Rational(1, 3))
                for n in (3, 5)
            ):
                if result == m.exp(-m.oo * m.sign(m.log(base) / r)):
                    # For e>=0 the real base exceeds 1. For e<=-2
                    # the absolute imaginary part alone is at least
                    # 2**(3/4)/sqrt(2)>1 for either exponent. At
                    # every r!=0 the exponent follows the ray
                    # -Log(base)/r, and exp in that direction has
                    # modulus tending to 0 or infinity. r=0 is
                    # outside the source equation's domain.
                    return {**good(), "scope": "requested-limit-germ"}
                if result == m.exp(m.oo * m.sign(m.log(base) / r)):
                    return bad(
                        "parameter-base-negative-infinity-sign",
                        assignment={e.name: 0, r.name: 1},
                        expected="0",
                        returned="oo",
                    )
                return None
    if variable != x or not slope.is_Rational or slope <= 0 or x in base.free_symbols:
        return None
    if (
        type(base) is m.Symbol
        and base._assumptions_orig in ({}, {"integer": True}, {"rational": True})
        and offset.is_Rational
    ):
        unit, other, expected, returned = {base.name: "1"}, {base.name: "2"}, "0", "oo"
    else:
        symbols = base.free_symbols
        if len(symbols) != 1:
            return None
        (z,) = symbols
        if type(z) is not m.Symbol or z._assumptions_orig:
            return None
        if len(offset.free_symbols) != 1:
            return None
        (k,) = offset.free_symbols
        if (
            type(k) is not m.Symbol
            or k._assumptions_orig != {"integer": True}
            or k == z
            or offset != m.log(k) - k
        ):
            return None
        c = next((i for i in range(2, 17) if base == 1 / (i * z) ** 2), None)
        if c is None:
            return None
        unit, other, expected, returned = (
            {z.name: f"1/{c}", k.name: "1"},
            {z.name: "1", k.name: "1"},
            "oo",
            "0",
        )
    held = m.Limit(expr, x, at, dir=kw.get("dir", "+"))
    if result == held:
        return good()
    sign = m.sign(m.log(base))
    if result == m.exp(m.oo * sign):
        # For these positive rational specialized bases, x -> -oo and
        # slope>0 make the exponent tend to -oo. The returned sign is reversed.
        return bad(
            "parameter-base-negative-infinity-sign",
            assignment=other,
            expected=expected,
            returned=returned,
        )
    if result == m.exp(-m.oo * sign):
        # At base=1 the germ is 1, but the returned product is oo*0.
        return bad(
            "unit-base-infinite-exponent", assignment=unit, expected="1", returned="nan"
        )
    return None


def symbolic_power_limit_at_one(m, e, rest, kw, got):
    if (
        len(rest) != 2
        or set(kw) - {"dir"}
        or kw.get("dir", "+") not in ("+", "-", "+-")
    ):
        return None
    x, a = rest
    if any(type(v) is not m.Symbol or v._assumptions_orig for v in (x, a)) or x == a:
        return None
    numerator = x**a - a**x
    if e == numerator / (x - a) and got in (
        a**a * (1 - m.log(a)),
        a**a - a**a * m.log(a),
    ):
        # At a nonzero center, the two powers have the same constant
        # term and slopes a**a and a**a*log(a), respectively. On the
        # negative real cut use the principal boundary value along the
        # horizontal line, which has the same derivative 1/a.
        return {**good(), "scope": "nonzero-center-symbolic-limit"}
    direction = kw.get("dir", "+")
    if e == numerator / (x**x - a**a) and got.func == m.Piecewise:
        pole = {"+": m.oo, "-": -m.oo, "+-": m.zoo}[direction]
        zero = -m.oo if direction == "+" else m.nan
        if tuple(map(tuple, got.args)) == (
            (pole, m.Eq(a, m.exp(-1))),
            (zero, m.Eq(a, 0)),
            ((1 - m.log(a)) / (1 + m.log(a)), m.true),
        ):
            # At an ordinary center both first-order coefficients give
            # the quotient. At zero from the right the numerator is one
            # and x**x - 1 ~ x*log(x); do not assert a left zero germ.
            return {**good(), "scope": "requested-limit-germ"}
    if (
        direction in ("+", "-")
        and e == numerator / (x**x - a**a)
        and got == (1 - m.log(a)) / (1 + m.log(a))
    ):
        # At a=e**(-1), the numerator has slope 2*a**a. For the
        # denominator f(x)=exp(x*log(x)), f'(a)=0 and f''(a)=a**a/a.
        # The quotient is asymptotic to 4*a/(x-a), not directionless zoo.
        return bad(
            "symbolic-power-quotient-misses-stationary-center",
            parameter="exp(-1)",
            direction=direction,
            expected="oo" if direction == "+" else "-oo",
            returned="zoo",
        )
    mismatch = a**a - m.exp(a * m.log(a))
    wrong = (e == numerator / (x**x - a**a) and got == -1) or (
        e == numerator / (x - a)
        and got in (m.oo * m.sign(mismatch), m.oo * m.sign(-mismatch))
    )
    if not wrong:
        return None
    # At a=1 the numerator is x-1. The derivative of x**x at 1 is 1,
    # so each denominator has the same first-order germ on either side.
    return bad(
        "symbolic-power-leading-term",
        parameter=1,
        expected=1,
        returned=str(got.xreplace({a: m.S.One})),
    )


def exponential_floor_limit(m, e, rest, kw, got):
    if (
        len(rest) != 2
        or rest[1] != 1
        or set(kw) - {"dir"}
        or kw.get("dir", "+") not in ("+", "-", "+-")
    ):
        return None
    x, _ = rest
    if type(x) is not m.Symbol:
        return None
    params = e.free_symbols - {x}
    if len(params) == 1:
        (r,) = params
        if (
            type(r) is m.Symbol
            and r._assumptions_orig == {"real": True}
            and any(e == m.frac(m.E * x**n / r) for n in range(2, 9))
            and got == m.E / r
        ):
            # At r=2 the argument stays strictly between 1 and 2,
            # since 2 < E < 3. The dropped floor is exactly 1.
            return bad("fractional-part-exponential-floor", r=2, difference="1")
    k = [
        p
        for p in params
        if type(p) is m.Symbol and p._assumptions_orig == {"integer": True}
    ]
    r = [
        p
        for p in params
        if type(p) is m.Symbol and p._assumptions_orig == {"real": True}
    ]
    if len(params) != 2 or len(k) != 1 or len(r) != 1:
        return None
    k, r = k[0], r[0]
    scale, body = e.as_coeff_Mul()
    if not scale.is_Integer or not 0 < int(scale) <= 128:
        return None
    for power in (-1, 1):
        if body != r**power * m.frac(m.E * x**2 / r) / k**x:
            continue
        if got == scale * r**power * m.frac(m.E / r) / k:
            direction = kw.get("dir", "+")
            if direction in ("-", "+-"):
                # At k=1, r=E the frac argument is x². The right
                # germ is 0 and the left germ is 1, unlike its point value.
                return bad(
                    "fractional-part-point-value-at-jump",
                    k=1,
                    r="E",
                    expected="nonexistent"
                    if direction == "+-"
                    else str(scale * m.E**power),
                    returned="0",
                )
        if got != scale * r ** (power - 1) * m.E / k:
            continue
        # At k=1, r=2, the fractional part has floor 1 on both germs:
        # 2 < e < 3 by the exponential series. The omitted floor gives
        # the exact positive residual scale * 2**power.
        return bad(
            "fractional-part-exponential-floor",
            k=1,
            r=2,
            omitted_floor=1,
            difference=str(rational(scale) * rational(2) ** power),
        )
    return None


def fractional_part_limit(m, e, rest, kw, got):
    """Refute omission of the floor in k**x * frac(x/r)."""
    if (
        len(rest) != 2
        or set(kw) - {"dir"}
        or kw.get("dir", "+") not in ("+", "-", "+-")
    ):
        return None
    x, at = rest
    if not isinstance(x, m.Symbol) or not at.is_Integer or not 1 <= int(at) <= 32:
        return None
    factors = m.Mul.make_args(e)
    if len(factors) != 2 or set(type(v) for v in factors) != {m.Pow, m.frac}:
        return None
    power = next(v for v in factors if v.func == m.Pow)
    fraction = next(v for v in factors if v.func == m.frac)
    k = power.base
    if (
        not isinstance(k, m.Symbol)
        or k._assumptions_orig != {"integer": True}
        or power.exp != x
    ):
        return None
    free = fraction.free_symbols - {x}
    if len(free) != 1:
        return None
    r = next(iter(free))
    if (
        not isinstance(r, m.Symbol)
        or r in (x, k)
        or r._assumptions_orig != {"real": True}
    ):
        return None
    if fraction.args != (x / r,) or got != k**at * at / r:
        return None
    # At the admissible point k=1 and r=2*a/3, a/r=3/2. Both
    # sides stay within (1,2) sufficiently near a, so term minus floor
    # tends to 1/2, not the 3/2 returned by the missing-floor formula.
    return bad(
        "fractional-part-floor-at-limit",
        k=1,
        r=str(rational(at) * 2 / 3),
        expected="1/2",
        returned="3/2",
    )


def piecewise_limit(m, e, rest, kw, got):
    """Exact germ on each requested side of a rational threshold."""
    if len(rest) != 2 or not e.has(m.Piecewise) or set(kw) - {"dir"}:
        return None
    x, a = rest
    a = rational(a)
    direction = kw.get("dir", "+")
    if direction not in ("+", "-", "+-"):
        return None
    # For each fixed parameter value, the finitely many isolated
    # equality points can all be avoided in a small deleted neighborhood.
    rules = {}
    for piece in e.atoms(m.Piecewise):
        for _, condition in piece.args:
            if isinstance(condition, (m.Equality, m.Unequality)):
                lhs, rhs = condition.lhs, condition.rhs
                if rhs == x:
                    lhs, rhs = rhs, lhs
                if lhs != x:
                    return None
                if not (
                    type(rhs) is m.Symbol
                    and rhs != x
                    and all(
                        key in ("commutative", "real", "finite") and value is True
                        for key, value in rhs._assumptions_orig.items()
                    )
                ):
                    rational(rhs)
                rules[condition] = (
                    m.false if isinstance(condition, m.Equality) else m.true
                )
    e = e.xreplace(rules) if rules else e
    if not e.has(m.Piecewise):
        expected = alg.evaluate(intervals.polynomial(m, e, x), a)
        probes = []
    else:
        cuts, _, select = intervals.partition(m, x, e)
        left = max((p for p in cuts if p < a), default=a - 1)
        right = min((p for p in cuts if p > a), default=a + 1)
        probes = (
            [(a + right) / 2]
            if direction == "+"
            else [(a + left) / 2]
            if direction == "-"
            else [(a + left) / 2, (a + right) / 2]
        )
    if probes:
        values = {
            alg.evaluate(intervals.polynomial(m, select(e, probe), x), a)
            for probe in probes
        }
        if len(values) != 1:
            return None
        expected = values.pop()
    try:
        actual = rational(got)
    except ValueError:
        return None
    return (
        good()
        if actual == expected
        else bad(
            "piecewise-one-sided-limit",
            point=str(a),
            direction=direction,
            expected=str(expected),
            returned=str(actual),
        )
    )
