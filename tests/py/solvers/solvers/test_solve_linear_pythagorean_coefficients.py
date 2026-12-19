"""solve on linear systems whose coupling coefficients vanish only by
sin(u)**2 + cos(u)**2 = 1, as the cross terms of an orthogonal mass matrix
do in Euler-Lagrange equations."""

from hypothesis import given, strategies as st

import sympy_bela.sympy as s

t = s.Symbol("t")
a, b, k = s.symbols("a b k")
u = s.Function("u")(t)
ZERO = s.sin(u) ** 2 + s.cos(u) ** 2 - 1
POINT = {u: s.Float("0.7"), k: s.Float("1.3"), t: s.Float("0.4")}


def residuals(eqs, sol):
    return [abs(complex(e.subs(sol).subs(POINT).evalf(30))) for e in eqs]


small = st.integers(-3, 3)


@given(d1=small, d2=small, w1=small, w2=small, r1=small, r2=small)
def test_solution_satisfies_a_system_with_vanishing_couplings(d1, d2, w1, w2, r1, r2):
    # 0.5 keeps the coefficients in the EX domain, like the floats of the
    # Lagrangian that motivated this.
    p = 0.5 * k + d1 * s.sin(u) ** 2 + 2
    q = k**2 + d2 * s.cos(u) + 3
    eqs = [
        p * a + (w1 * k + 1) * ZERO * b - r1,
        (w2 + s.cos(u)) * ZERO * a + q * b - r2,
    ]
    sol = s.solve(eqs, [a, b])
    assert set(sol) == {a, b}
    assert max(residuals(eqs, sol)) < 1e-12


def test_unknown_with_only_vanishing_coefficients_is_free():
    # Every coefficient of a is zero modulo the identity: a is free.
    eqs = [0.5 * ZERO * a + b - 1, 2 * ZERO * a + 3 * b - 3]
    sol = s.solve(eqs, [a, b])
    assert set(sol) == {b}
    assert float(sol[b]) == 1.0


def test_equation_vanishing_modulo_the_identity_is_inconsistent():
    # The first equation is -1 = 0 modulo the identity.
    assert s.solve([0.5 * ZERO * a + k * ZERO * b - 1, a + b - 3], [a, b]) == []
    assert s.solve([ZERO * a / 2 + k * ZERO * b - 1, a + b - 3], [a, b]) == []


def test_equation_vanishing_modulo_the_identity_leaves_a_free_unknown():
    sol = s.solve([0.5 * ZERO * a + k * ZERO * b + ZERO, a + b - 3], [a, b])
    assert set(sol) == {a}
    assert s.expand(sol[a] - (3 - b)) == 0


def test_identically_zero_rows_do_not_constrain_other_equations():
    assert s.solve([s.sin(u) * ZERO, b], [a, b]) == {b: 0}
    assert s.solve([s.cos(u) * ZERO * b, a - 1], [a, b]) == {a: 1}
    assert s.solve([s.Eq(s.sin(u) * ZERO * b**2, 0), a**2 - 1], [a, b], dict=True) == [
        {a: -1}, {a: 1}
    ]
    # Here the first row is zero only where it is defined. b = 0 is a pole.
    assert s.solve([s.sin(1 / b) * ZERO, b], [a, b]) == []


def test_pivot_vanishing_only_after_elimination():
    # The determinant (1 - cos**2) - sin**2 is zero modulo the identity,
    # though no coefficient is.
    S, C = s.sin(u), s.cos(u)
    assert s.solve([(1 - C**2) * a + S**2 * b - 1, a + b - 3], [a, b]) == []
    sol = s.solve([(1 - C**2) * a + S**2 * b - 3 * S**2, a + b - 3], [a, b])
    assert set(sol) == {a}
    assert s.expand(sol[a] - (3 - b)) == 0
    # entries of degree one: s*s - (1 - c)*(1 + c) vanishes
    sol = s.solve([S * a + (1 - C) * b - S, (1 + C) * a + S * b - 1 - C], [a, b])
    assert set(sol) == {a}
    assert abs(complex((sol[a] - (1 - (1 - C) / S * b)).subs(b, 0.3).subs(POINT).evalf(30))) < 1e-12


coefficient = st.integers(-1, 1)


@given(
    entries=st.lists(coefficient, min_size=6, max_size=6),
    disguise=st.lists(st.integers(-2, 2), min_size=6, max_size=6),
    mix=st.integers(-1, 1),
)
def test_disguised_system_has_the_plain_solutions(entries, disguise, mix):
    # A system with rational coefficients, then each coefficient plus a
    # multiple of the identity and the rows mixed by a trigonometric
    # multiplier: the same solutions, inconsistent and rank-deficient
    # systems included.
    S, C = s.sin(u), s.cos(u)
    plain = [entries[0:3], entries[3:6]]
    # Constant and zero rows also matter: a contradiction stays a
    # contradiction, and an identity doesn't fix any unknown.
    rows = []
    for i, row in enumerate(plain):
        rows.append([e + disguise[3 * i + j] * (C if j % 2 else S) * ZERO for j, e in enumerate(row)])
    rows[1] = [x + mix * S * C * y for x, y in zip(rows[1], rows[0])]
    eqs = [r[0] * a + r[1] * b + r[2] for r in rows]
    want = s.solve([r[0] * a + r[1] * b + r[2] for r in plain], [a, b])
    got = s.solve(eqs, [a, b])
    if want == [] or want == {}:
        assert got == want
        return
    assert set(got) == set(want)
    free = {a: s.Rational(2, 7), b: s.Rational(-3, 5)}
    for x in want:
        free.pop(x)
    for x in want:
        diff = (got[x] - want[x]).subs(free).subs(POINT)
        assert abs(complex(diff.evalf(30))) < 1e-12


def test_euler_lagrange_cross_terms_decouple():
    # The relative kinetic energy of a spring pendulum in spherical
    # coordinates: its mass matrix is diagonal modulo sin**2 + cos**2 = 1.
    th, ph, r = (s.Function(n)(t) for n in ("theta", "phi", "r"))
    m, g = s.symbols("m g")
    x = r * s.sin(th) * s.cos(ph)
    y = r * s.sin(th) * s.sin(ph)
    z = -r * s.cos(th)
    lag = 0.5 * m * (x.diff(t) ** 2 + y.diff(t) ** 2 + z.diff(t) ** 2) - m * g * z
    qs = (th, ph, r)
    eqs = [lag.diff(q.diff(t)).diff(t) - lag.diff(q) for q in qs]
    unknowns = [q.diff(t, 2) for q in qs]
    sol = s.solve(eqs, unknowns)
    assert set(sol) == set(unknowns)
    point = {th: 0.3, ph: 1.1, r: 2.0, m: 1.5, g: 9.8}
    point.update({q.diff(t): v for q, v in zip(qs, (0.2, -0.4, 0.7))})
    for e in eqs:
        value = e.subs(sol).doit()
        derivatives = {q.diff(t): point[q.diff(t)] for q in qs}
        value = value.subs(derivatives).subs({k_: v for k_, v in point.items() if k_ not in derivatives})
        assert abs(complex(value.evalf(30))) < 1e-12


def test_coupled_kinematics_with_dyadic_masses_has_exact_residuals():
    # Three angular accelerations and six auxiliary Cartesian accelerations.
    # The loads couple the links; the kinematic equations have unit pivots.
    theta = s.symbols("theta:3", real=True)
    masses = s.symbols("m:3", real=True)
    omega = s.symbols("omega:3", real=True)
    x = s.symbols("x:3", real=True)
    y = s.symbols("y:3", real=True)
    sx, cx = [s.sin(t) for t in theta], [s.cos(t) for t in theta]
    half = s.Float("0.5")
    eqs = []
    for i in range(3):
        j = (i + 1) % 3
        eqs.extend([
            x[i] - cx[i] * omega[i] - (i + 1),
            y[i] - sx[i] * omega[i] + (i + 2),
            half * masses[i] * (cx[i] * x[i] + sx[i] * y[i])
            + sx[j] * x[j] + cx[j] * y[j] - 1,
        ])
    unknowns = omega + x + y
    sol = s.solve(eqs, unknowns, simplify=False, rational=False)
    assert set(sol) == set(unknowns)
    for angles in [(0, 0, 0), (s.pi / 2, 0, -s.pi / 2)]:
        point = dict(zip(theta + masses, (*angles, 3, 5, 7)))
        values = {k: v.subs(point) for k, v in sol.items()}
        for equation in eqs:
            rational_eq = equation.xreplace({half: s.Rational(1, 2)})
            assert rational_eq.subs(point).subs(values) == 0
