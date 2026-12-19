"""Wavefunctions, differential operators, the particle in a box and the 1D
harmonic oscillator (``physics.quantum.state.Wavefunction``,
``operator.DifferentialOperator``, ``piab``, ``sho1d``) match SymPy:
values, norms, derivatives, conjugates, application, commutators,
rewrites, representations and printed forms."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _q(m, name):
    return import_module(f"{m.__name__}.physics.quantum.{name}")


def _forms(m, e):
    return [
        type(e).__name__,
        str(e),
        m.srepr(e),
        m.latex(e),
        m.pretty(e, use_unicode=False),
        m.pretty(e, use_unicode=True),
    ]


def wavefunction(m):
    W = _q(m, "state").Wavefunction
    Dagger = _q(m, "dagger").Dagger
    x, y = m.symbols("x y", real=True)
    L = m.Symbol("L", positive=True)
    n = m.Symbol("n", integer=True, positive=True)
    f = W(x**2, (x, 0, 1), y)
    g = W(x**2 * y + y**2 * x, (x, 0, 1), (y, 0, 2))
    piab = W(m.sin(n * m.pi * x / L), (x, 0, L))
    out = _forms(m, f) + _forms(m, f**2) + _forms(m, x * f)
    out += [
        str(f.variables),
        str(sorted(f.limits.items(), key=str)),
        f.is_commutative,
        str(f.prob()),
        str(m.diff(f, x)),
        str(m.diff(g, x, y)),
        str(m.conjugate(f)),
        str(Dagger(g)),
        str(m.transpose(f)),
        str(g.norm),
        g.is_normalized,
        str(piab.normalize()),
        str(piab(L + 1)),
        str(piab(0.5, n=1, L=1)),
        str(f(-1.0, 3)),
        str(f(x + 1, 3)),
        str(W(x**2, "x").variables[0].func),
    ]
    try:
        W(x**2, x).normalize()
    except NotImplementedError as e:
        out.append(str(e))
    try:
        f(1)
    except NotImplementedError as e:
        out.append(str(e))
    return out


def differential_operator(m):
    op = _q(m, "operator")
    W = _q(m, "state").Wavefunction
    qapply = _q(m, "qapply").qapply
    x, r, th = m.symbols("x r th")
    f = m.Function("f")
    d = op.DifferentialOperator(m.Derivative(f(x), x, 2) / x, f(x))
    p = op.DifferentialOperator(
        m.Derivative(r * m.Derivative(f(r, th), r), r) / r
        + m.Derivative(f(r, th), th, 2) / r**2,
        f(r, th),
    )
    return [
        str(m.diff(d, x)),
        str(qapply(d * W(x**4, (x, 0, 1)))),
        str(qapply(p * W(r**2 * m.sin(th), r, (th, 0, m.pi)))),
        str(m.diff(p, th)),
    ]


def particle_in_a_box(m):
    pi = _q(m, "piab")
    qapply = _q(m, "qapply").qapply
    represent = _q(m, "represent").represent
    i, j, n = m.symbols("i j n")
    return (
        _forms(m, pi.PIABKet(n))
        + _forms(m, pi.PIABHamiltonian("H"))
        + [
            str(qapply(pi.PIABHamiltonian("H") * pi.PIABKet(n))),
            str(represent(pi.PIABKet(n))),
            str((pi.PIABBra(i) * pi.PIABKet(j)).doit()),
            str(pi.PIABBra(i).hilbert_space),
            pi.PIABKet.dual_class().__name__,
            str(pi.m * pi.L),
        ]
    )


def harmonic_oscillator(m):
    sho = _q(m, "sho1d")
    qapply = _q(m, "qapply").qapply
    represent = _q(m, "represent").represent
    Dagger = _q(m, "dagger").Dagger
    Comm = _q(m, "commutator").Commutator
    k = m.Symbol("k")
    ad, a, N, H = sho.ad, sho.a, sho.N, sho.H
    out = _forms(m, ad) + _forms(m, a * ad) + _forms(m, sho.SHOKet(k))
    out += [
        str(e)
        for e in (
            Dagger(ad),
            Dagger(a),
            Comm(ad, a).doit(),
            Comm(N, ad).doit(),
            Comm(a, N).doit(),
            Comm(H, N).doit(),
            qapply(ad * sho.SHOKet(k)),
            qapply(a * sho.SHOKet(0)),
            qapply(a * sho.SHOKet(2)),
            qapply(H * N * sho.SHOKet(k)),
            ad.rewrite("xp"),
            a.rewrite("xp"),
            N.rewrite("a"),
            N.rewrite("xp"),
            N.rewrite("H"),
            H.rewrite("a"),
            H.rewrite("xp"),
            H.rewrite("N"),
            represent(ad, basis=N, ndim=3),
            represent(H, basis=N, ndim=3),
            represent(sho.SHOBra(2), basis=N, ndim=3),
            (sho.SHOBra("b") * sho.SHOKet(k)).doit(),
            sho.SHOKet(k).hilbert_space,
            sho.SHOKet.dual_class(),
        )
    ]
    out.append(str(represent(a, basis=N, ndim=3, format="numpy").dtype))
    try:
        sho.RaisingOp("a", "b")
    except ValueError as e:
        out.append(str(e))
    try:
        represent(ad, basis=_q(m, "cartesian").X)
    except NotImplementedError as e:
        out.append(str(e))
    return out


def kinds_and_scalars(m):
    tp = _q(m, "tensorproduct")
    st = _q(m, "state")
    represent = _q(m, "represent").represent
    x, y = m.symbols("x y")
    k, b = st.Ket("k"), st.Bra("k")
    return [
        str(tp.TensorProduct(x * b * k, y * b * k).kind),
        str(tp.TensorProduct(x * k * b, k).kind),
        str(tp.TensorProduct(k, b).kind),
        repr(represent(1.0 + m.I, format="numpy")),
        repr(represent(m.Integer(2), format="numpy")),
        repr(represent(m.Rational(1, 2), format="scipy.sparse")),
        str(tp.matrix_tensor_product(m.Matrix([1, 2]), m.Matrix([[0, 1]]))),
    ]


def _accept_two(qubits):
    return qubits == qubits.func(2, nqubits=qubits.nqubits)


def keyed_equality(m):
    tr = _q(m, "trace").Tr
    op = _q(m, "operator").Operator
    gr = _q(m, "grover")
    A, B, C = op("A"), op("B"), op("C")
    t1, t2 = tr(A * B * C), tr(B * C * A)
    F = gr.OracleGateFunction
    v = gr.OracleGate(2, _accept_two)
    return [
        t1 == t2,
        hash(t1) == hash(t2),
        str(t2),
        tr(A * B * C) == tr(A * C * B),
        len({t1, t2, tr(C * A * B)}),
        str(t1 + t2),
        str(2 * t1 - t2),
        F(len) == F(len),
        F(len) == F(abs),
        F(len).function is len,
        F(abs).function is abs,
        v == gr.OracleGate(2, _accept_two),
        str(v),
        m.srepr(v),
        m.latex(v),
        str(gr.WGate(2)),
        v.targets,
        gr.WGate(3).targets,
        str(v.hilbert_space),
        str(gr.superposition_basis(2)),
        str(_q(m, "represent").represent(v, nqubits=2)),
        str(_q(m, "qapply").qapply(gr.WGate(2) * v * gr.superposition_basis(2))),
        str(gr.apply_grover(_accept_two, 2)),
    ]


def grover_errors(m):
    gr = _q(m, "grover")
    out = []
    for f in (
        lambda: gr.OracleGate(1),
        lambda: gr.OracleGate(m.Symbol("n"), len),
        lambda: gr.OracleGate(1, 5),
        lambda: gr.WGate(1, 2),
        lambda: gr.apply_grover(len, 0),
        lambda: _q(m, "qapply").qapply(gr.WGate(2) * _q(m, "qubit").IntQubit(1)),
    ):
        try:
            out.append(str(f()))
        except Exception as e:  # noqa: BLE001 - compare the error
            out.append(f"{type(e).__name__}: {e}")
    return out


def adjoint_naming(m):
    _q(m, "dagger")
    x = m.Symbol("x")
    y = m.Symbol("y", commutative=False)
    A = _q(m, "operator").Operator("A")
    out = [m.adjoint.__name__, repr(m.adjoint)]
    for e in (
        m.adjoint(x),
        m.adjoint(y),
        m.adjoint(A * y),
        m.adjoint(x, evaluate=False),
    ):
        out += [type(e).__name__, str(e), m.srepr(e), m.latex(e), e.func.__name__]
    out.append(str(m.adjoint(m.Matrix([[1, m.I]]))))
    return out


def representation_classes(m):
    g = _q(m, "gate")
    q = _q(m, "represent")
    op = _q(m, "operator")
    U = m.ImmutableMatrix([[0, 1], [1, 0]])

    class MOp(op.Operator):
        def _represent_default_basis(self, **options):
            return m.Matrix([[1, 2], [3, 4]])

    class IOp(op.Operator):
        def _represent_default_basis(self, **options):
            return m.ImmutableMatrix([[1, 2], [3, 4]])

    out = []
    for e in (
        g.UGate(0, U),
        g.X(0),
        g.UGate(0, U) * g.X(0),
        g.UGate(0, U) + g.X(0),
        g.UGate(0, U) ** 2,
        g.CGate(1, g.UGate(0, U)),
        MOp("A"),
        IOp("B"),
        MOp("A") * IOp("B"),
    ):
        r = (
            q.represent(e, nqubits=2)
            if g.Gate in type(e).__mro__ or not isinstance(e, op.Operator)
            else q.represent(e)
        )
        out.append([type(r).__name__, str(r)])
    return out


CASES = [
    representation_classes,
    adjoint_naming,
    keyed_equality,
    grover_errors,
    wavefunction,
    differential_operator,
    particle_in_a_box,
    harmonic_oscillator,
    kinds_and_scalars,
]


def outcome(case, m):
    try:
        return ["ok", case(m)]
    except Exception as error:  # noqa: BLE001 - compare the error
        return ["err", type(error).__name__, str(error)]


@pytest.mark.parametrize("case", CASES, ids=[c.__name__ for c in CASES])
def test_matches_sympy(case, sympy_reference):
    expected = sympy_reference.expected_value(
        ("quantum_wavefunction", case.__name__), lambda: outcome(case, sympy)
    )
    assert outcome(case, sympy_bela) == expected
