"""A certified order representative can prove equalities, not emit fake points."""

from fractions import Fraction as Q


def test_set_pi_order_representative():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import check

    def atan_sum(reciprocal, terms):
        return sum(
            Q((-1) ** j, (2 * j + 1) * reciprocal ** (2 * j + 1)) for j in range(terms)
        )

    # Machin's pi = 16 atan(1/5) - 4 atan(1/239). Even truncations
    # are lower bounds, odd ones upper bounds.
    lower = 16 * atan_sum(5, 6) - 4 * atan_sum(239, 3)
    upper = 16 * atan_sum(5, 7) - 4 * atan_sum(239, 2)
    assert Q(314159, 100000) < lower < upper < Q(3927, 1250)
    p = m.Symbol("p", real=True)
    a, b = m.Interval(0, m.pi), m.Interval(p, m.oo)
    expected = m.Intersection(a, b, evaluate=False)
    assert check(m, "set_intersect", a, b, expected)["kind"] == "proven-by-exact-check"
    assert check(m, "set_intersect", a, b, m.S.EmptySet)["kind"] == "unknown"
    close = m.Interval(0, m.Rational(3141591, 1000000))
    assert check(m, "set_intersect", a, close, close)["kind"] == "unknown"


def test_integer_endpoint_cells_exclude_infeasible_fixed_gaps():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import check

    n = m.Symbol("n", even=True)
    a, b = m.FiniteSet(n), m.Interval.open(0, m.Float("0.5"))
    assert (
        check(m, "set_intersect", a, b, m.S.EmptySet)["kind"] == "proven-by-exact-check"
    )
    a, b = m.FiniteSet(n), m.Interval(-1, 1)
    proof = check(m, "set_intersect", a, b, m.S.EmptySet)
    assert proof["kind"] == "refuted" and proof["counterexample"]["point"] == "0"
    expected = m.Intersection(a, b, evaluate=False)
    assert check(m, "set_intersect", a, b, expected)["kind"] == "proven-by-exact-check"


def test_raw_order_cells_check_nested_set_algebra_before_construction():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import raw_check

    whole = ["interval", ["int", 0], ["int", 2], False, False]
    middle = ["finiteset", ["int", 1]]
    left = ["setop", "SymmetricDifference", whole, middle]
    right = ["finiteset", ["int", 2]]
    correct = m.Union(m.Interval.Ropen(0, 1), m.Interval.open(1, 2))
    assert (
        raw_check(m, "set_complement", left, right, correct)["kind"]
        == "proven-by-exact-check"
    )
    proof = raw_check(m, "set_complement", left, right, m.Interval.Ropen(0, 2))
    assert proof["kind"] == "refuted" and proof["counterexample"]["point"] == "1"


def test_discrete_set_checks_use_feasible_constant_cells():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import raw_check

    naturals = ["sconst", "Naturals"]
    nonnegative = ["sconst", "Naturals0"]
    point = ["finiteset", ["int", 0]]
    assert (
        raw_check(m, "set_union", naturals, point, m.S.Naturals0)["kind"]
        == "proven-by-exact-check"
    )
    assert (
        raw_check(m, "set_complement", nonnegative, naturals, m.FiniteSet(0))["kind"]
        == "proven-by-exact-check"
    )
    interval = ["interval", ["rat", 1, 4], ["rat", 3, 4], True, True]
    integers = ["sconst", "Integers"]
    assert (
        raw_check(m, "set_intersect", integers, interval, m.S.EmptySet)["kind"]
        == "proven-by-exact-check"
    )
    interval[2] = ["rat", 5, 4]
    proof = raw_check(m, "set_intersect", integers, interval, m.S.EmptySet)
    assert proof["kind"] == "refuted" and proof["counterexample"]["point"] == "1"


def test_unknown_finite_set_points_keep_real_and_nonreal_cells_separate():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import raw_check

    points = ["finiteset", ["sym", "x"]]
    reals = ["sconst", "Reals"]
    x = m.Symbol("x")
    correct = m.Complement(m.FiniteSet(x), m.S.Reals, evaluate=False)
    assert (
        raw_check(m, "set_complement", points, reals, correct)["kind"]
        == "proven-by-exact-check"
    )
    wrong = raw_check(m, "set_complement", points, reals, m.S.EmptySet)
    assert wrong["kind"] == "refuted" and wrong["counterexample"]["point"] == "1*I"
    extended = ["finiteset", ["const", "oo"]]
    assert (
        raw_check(m, "set_intersect", extended, ["sconst", "Complexes"], m.S.EmptySet)[
            "kind"
        ]
        == "proven-by-exact-check"
    )


def test_set_unit_ranges_keep_the_stop_open():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import raw_check

    integers = ["sconst", "Integers"]
    interval = ["interval", ["int", -1], ["int", 4], False, True]
    assert (
        raw_check(m, "set_intersect", integers, interval, m.Range(-1, 4))["kind"]
        == "proven-by-exact-check"
    )
    assert (
        raw_check(m, "set_intersect", integers, interval, m.Range(-1, 5))[
            "counterexample"
        ]["point"]
        == "4"
    )
    assert (
        raw_check(m, "set_intersect", integers, interval, m.Range(-1, 4, 2))["kind"]
        == "unknown"
    )


def test_symbolic_interval_cannot_add_integers_inside_a_fixed_fractional_gap():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import check

    t = m.Symbol("t", real=True)
    gap = m.Interval.open(-1, -m.Rational(5, 6))
    restricted = m.Intersection(gap, m.Interval(t, m.oo), evaluate=False)
    assert (
        check(m, "set_intersect", restricted, m.S.Integers, m.S.EmptySet)["kind"]
        == "proven-by-exact-check"
    )


def test_euler_gamma_endpoint_is_in_the_positive_unit_gap():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import raw_check

    gamma = ["finiteset", ["const", "EulerGamma"]]
    unit = ["interval", ["int", 0], ["int", 1], True, True]
    assert (
        raw_check(m, "set_intersect", gamma, unit, m.FiniteSet(m.EulerGamma))["kind"]
        == "proven-by-exact-check"
    )
    assert (
        raw_check(m, "set_intersect", gamma, ["sconst", "Integers"], m.S.EmptySet)[
            "kind"
        ]
        == "proven-by-exact-check"
    )
    unit[2] = ["rat", 1, 2]
    assert raw_check(m, "set_intersect", gamma, unit, m.S.EmptySet)["kind"] == "unknown"


def test_input_interval_declares_real_endpoint_without_restricting_other_sets():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import raw_check

    x = m.Symbol("x")
    interval = ["interval", ["int", 0], ["sym", "x"], False, False]
    empty = ["sconst", "EmptySet"]
    assert (
        raw_check(m, "set_union", interval, empty, m.Interval(0, x))["kind"]
        == "proven-by-exact-check"
    )
    points = ["finiteset", ["sym", "x"]]
    assert (
        raw_check(m, "set_union", points, empty, m.Interval(0, x))["kind"] == "unknown"
    )


def test_outer_odd_cell_can_supply_a_concrete_alias_witness():
    import sympy as m

    from just.fuzzing._fuzz_set_partition import raw_check

    o = m.Symbol("o", odd=True)
    left = ["finiteset", ["sym", "o"], ["sym", "p"]]
    window = ["interval", ["int", -1], ["int", 5], False, False]
    right = ["setop", "Union", ["finiteset", ["sym", "p"]], window]
    wrong = m.Complement(m.FiniteSet(o), m.Interval(-1, 5), evaluate=False)
    proof = raw_check(m, "set_complement", left, right, wrong)
    assert proof["kind"] == "refuted"
    proof = proof["counterexample"]
    assert proof["parameters"] == {"o": "7", "p": "7"}
    assert proof["point"] == "7"
