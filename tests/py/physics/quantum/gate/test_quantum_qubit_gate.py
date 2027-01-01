"""Qubits, gates, the quantum Fourier transform, density operators and Shor's
helpers (``physics.quantum.qubit``, ``gate``, ``qft``, ``density``,
``shor``) match SymPy: construction, application, representation,
measurement, commutation relations, simplification and printed forms."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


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


def qubit_construction(m):
    qb = _q(m, "qubit")
    out = []
    for e in (
        qb.Qubit("0101"),
        qb.Qubit(1, 0, 1),
        qb.QubitBra("11"),
        qb.IntQubit(5),
        qb.IntQubit(7, 4),
        qb.IntQubit(3, nqubits=3),
        qb.IntQubit(qb.Qubit("101")),
        qb.Qubit(qb.IntQubit(6)),
        qb.IntQubitBra(2),
        qb.Qubit("0101").flip(0, 3),
    ):
        out.append(_forms(m, e))
        out.append(str(e.hilbert_space))
    q = qb.Qubit("00110")
    out.append([str(q[i]) for i in range(5)] + [len(q), q.nqubits, str(q.dual)])
    out.append(str(qb.IntQubit(8).as_int()))
    return out


def qubit_errors(m):
    qb = _q(m, "qubit")
    out = []
    for f in (
        lambda: qb.Qubit(m.Symbol("x")),
        lambda: qb.IntQubit("5"),
        lambda: qb.IntQubit(5, "5"),
        lambda: qb.IntQubit(4, 1),
        lambda: qb.IntQubit(5, nqubits="5"),
        lambda: qb.IntQubit(5, 1, nqubits=2),
        lambda: qb.Qubit(0, nqubits=1),
    ):
        try:
            out.append(str(f()))
        except Exception as error:  # noqa: BLE001 - compare the error
            out.append([type(error).__name__, str(error)])
    return out


def gate_forms(m):
    g = _q(m, "gate")
    qft = _q(m, "qft")
    a, b, c, d = m.symbols("a b c d")
    gates = [
        g.H(0),
        g.X(1),
        g.Y(2),
        g.Z(0),
        g.S(1),
        g.T(0),
        g.IdentityGate(3),
        g.CNOT(1, 0),
        g.SWAP(0, 2),
        g.CGate((1, 2), g.X(0)),
        g.CGateS((0,), g.Z(1)),
        g.UGate((0,), m.Matrix([[a, b], [c, d]])),
        qft.QFT(0, 3),
        qft.IQFT(1, 3),
        qft.RkGate(0, 4),
    ]
    out = []
    for e in gates:
        out.append(_forms(m, e))
        out.append([str(e.hilbert_space), str(e.min_qubits), str(e.nqubits)])
    return out


def gate_apply(m):
    g = _q(m, "gate")
    qb = _q(m, "qubit")
    qa = _q(m, "qapply").qapply
    a, b, c, d = m.symbols("a b c d")
    u = g.UGate((0,), m.Matrix([[a, b], [c, d]]))
    exprs = [
        g.H(0) * qb.Qubit("1"),
        g.H(0) * g.H(1) * (qb.Qubit("00") + qb.Qubit("11")) / m.sqrt(2),
        g.CNOT(1, 0) * qb.Qubit("10"),
        g.CGate((3, 0), g.X(1)) * qb.Qubit("1001"),
        g.CGate(0, g.Z(1)) * qb.Qubit("11"),
        g.SWAP(1, 3) * qb.Qubit("0010"),
        u * qb.Qubit("1"),
        g.CGate(1, u) * qb.Qubit("10"),
        g.Y(0) * g.T(1) * qb.IntQubit(3, 2),
        _q(m, "qft").QFT(0, 2) * qb.Qubit("01"),
    ]
    return [m.srepr(qa(e)) for e in exprs]


def gate_represent(m):
    g = _q(m, "gate")
    qb = _q(m, "qubit")
    rep = _q(m, "represent").represent
    qft = _q(m, "qft")
    exprs = [
        (g.H(0), 1),
        (g.H(0) * qb.Qubit("00"), 2),
        (g.CNOT(1, 0), 2),
        (g.CGate((1, 2), g.X(0)), 3),
        (g.SWAP(2, 0), 3),
        (g.CGate(1, g.Y(0)).decompose(), 2),
        (g.T(0) * qb.Qubit("01"), 2),
        (qft.QFT(0, 2), 2),
        (qft.RkGate(0, m.Symbol("k")), 1),
    ]
    return [m.srepr(rep(e, nqubits=n)) for e, n in exprs] + [
        m.srepr(rep(qb.Qubit("110"))),
        m.srepr(rep(qb.QubitBra("01"))),
    ]


def gate_algebra(m):
    g = _q(m, "gate")
    quantum = _q(m, "commutator"), _q(m, "anticommutator")
    Comm, Anti = quantum[0].Commutator, quantum[1].AntiCommutator
    Dagger = _q(m, "dagger").Dagger
    out = []
    for g1 in (g.IdentityGate, g.X, g.Y, g.Z, g.H, g.T, g.S):
        for g2 in (g.IdentityGate, g.X, g.Y, g.Z, g.H, g.T, g.S):
            out.append(m.srepr(Comm(g1(0), g2(0)).doit()))
            out.append(m.srepr(Anti(g1(0), g2(0)).doit()))
    out.append(m.srepr(Comm(g.CNOT(0, 1), g.Z(0)).doit()))
    out.append(m.srepr(Comm(g.CNOT(0, 1), g.X(0)).doit()))
    cz = g.CGate(0, g.Z(1))
    cs = g.CGate(0, g.S(1))
    out += [
        m.srepr(e)
        for e in (
            Dagger(cz),
            Dagger(cs),
            cz**2,
            cz**3,
            cs**2,
            cs.inverse(),
            g.CNOT(0, 1) * g.CNOT(0, 1),
            Dagger(g.SWAP(0, 1)),
            Dagger(_q(m, "qft").QFT(0, 2)),
            g.CGate(1, g.Z(0)).decompose(),
            g.SWAP(1, 0).decompose(),
            _q(m, "qft").QFT(0, 3).decompose(),
            _q(m, "qft").IQFT(0, 3).decompose(),
        )
    ]
    return out


def gate_sort_simp(m):
    g = _q(m, "gate")
    X, Y, Z, H, S, T, CNOT = g.X, g.Y, g.Z, g.H, g.S, g.T, g.CNOT
    exprs = [
        g.gate_sort(X(2) * X(1) * X(0)),
        g.gate_sort(Z(0) * X(0)),
        g.gate_sort(Y(0) * H(0)),
        g.gate_sort(T(0) * S(0) * Z(1) * CNOT(0, 1)),
        g.gate_sort(X(1) * CNOT(0, 1) + S(2) ** 3 * T(1)),
        g.gate_simp(H(0) * X(1) * CNOT(0, 1) * X(0) * Z(3) * S(4) ** 3),
        g.gate_simp(T(0) ** 5 * S(1) ** 2),
        g.gate_simp(S(0) ** 3 + T(2) ** 2),
    ]
    return [m.srepr(e) for e in exprs]


def measurement(m):
    qb = _q(m, "qubit")
    g = _q(m, "gate")
    qa = _q(m, "qapply").qapply
    a, b = m.symbols("a b")
    state = qa(g.H(0) * g.H(1) * qb.Qubit("00"))
    s2 = qb.Qubit("1111") + qb.Qubit("1101") + qb.Qubit("1011") + qb.Qubit("1000")
    return [
        str(qb.measure_all(state)),
        str(qb.measure_partial(state, (0,))),
        str(qb.measure_partial(s2, (0, 1, 3))),
        str(qb.measure_all(a * qb.Qubit("110") + b * qb.Qubit("111"), normalize=False)),
        str(
            qb.measure_partial(
                a * qb.Qubit("110") + b * qb.Qubit("111"), (0,), normalize=False
            )
        ),
        m.srepr(qb.matrix_to_qubit(m.Matrix([0, 1, 1, 0]) / m.sqrt(2))),
        m.srepr(qb.matrix_to_qubit(m.Matrix([[1, 0, 0, 2]]))),
        m.srepr(qb.qubit_to_matrix(qb.Qubit("10") + 2 * qb.Qubit("01"))),
        m.srepr(qb.matrix_to_density(m.Matrix([[0, 0], [0, 1]]))),
        m.srepr(qb.matrix_to_density(m.Matrix([[1, 0], [0, 1]]) / 2)),
    ]


def density(m):
    den = _q(m, "density")
    qb = _q(m, "qubit")
    st = _q(m, "state")
    Tr = _q(m, "trace").Tr
    A, B = m.symbols("A B", commutative=False)
    d = den.Density(
        [qb.Qubit("10110"), m.Rational(3, 5)], [qb.Qubit("01010"), m.Rational(2, 5)]
    )
    k = den.Density([st.Ket(0), m.S.Half], [st.Ket(1), m.S.Half])
    out = _forms(m, k) + _forms(m, d)
    out += [
        m.srepr(e)
        for e in (
            d.doit(),
            Tr(d).doit(),
            Tr(d, 0).doit(),
            Tr(d, [2, 1, 3]).doit(),
            den.Density([(A + B) * st.Ket(0), 1]).doit(),
            k.states(),
            k.probs(),
            k.get_state(1),
            k.get_prob(0),
            k.apply_op(A),
            den.entropy(
                den.Density([qb.Qubit("0"), m.S.Half], [qb.Qubit("1"), m.S.Half])
            ),
        )
    ]
    return out


def qasm(m):
    qs = _q(m, "qasm")
    progs = [
        ("qubit q0", "qubit q1", "h q0", "cnot q0,q1"),
        (
            "qubit q_0",
            "qubit q_1",
            "qubit q_2",
            "h  q_1",
            "cnot q_1,q_2",
            "measure q_1",
            "c-x q_1,q_2",
            "c-z q_0,q_2",
            "toffoli q_2,q_1,q_0",
            "swap q_0,q_1 # comment",
        ),
        ("def Q,0,Q", "qubit q0", "Q q0"),
        ("def CQ,1,'Q'", "qubit q0", "qubit q1", "CQ q0,q1"),
    ]
    out = []
    for p in progs:
        c = qs.Qasm(*p).get_circuit()
        out.append([str(c), m.latex(c)])
    out.append(
        [
            qs.fullsplit("G q0,q1,  q3"),
            qs.fixcommand("C-X"),
            qs.trim("a #b"),
            list(qs.nonblank(["a", "  ", "b # c", ""])),
            qs.get_index("q1", ["q0", "q1", "q2"]),
        ]
    )
    return out


def qapply_density(m):
    den = _q(m, "density")
    spin = _q(m, "spin")
    qa = _q(m, "qapply").qapply
    mo = spin.JzKet(1, -1)
    po = spin.JzKet(1, 1)
    d = den.Density([spin.Jz * mo, 0.5], [spin.Jz * po, 0.5])
    return m.srepr(qa(d))


def pauli(m):
    pa = _q(m, "pauli")
    qm = _q(m, "qapply")
    rep = _q(m, "represent").represent
    Comm = _q(m, "commutator").Commutator
    Anti = _q(m, "anticommutator").AntiCommutator
    Dagger = _q(m, "dagger").Dagger
    kinds = (pa.SigmaX, pa.SigmaY, pa.SigmaZ, pa.SigmaMinus, pa.SigmaPlus)
    out = []
    for k in kinds:
        out.append(_forms(m, k()) + _forms(m, k(1)) + [k().use_name, k(1).use_name])
        out.append([m.srepr(Dagger(k(2))), m.srepr(k(1) ** 3), m.srepr(rep(k()))])
    for a in kinds:
        for b in kinds:
            out.append(
                [
                    m.srepr(Comm(a(), b()).doit()),
                    m.srepr(Anti(a(), b()).doit()),
                    m.srepr(Comm(a(1), b(2)).doit()),
                    m.srepr(pa.qsimplify_pauli(a(1) * b(1) * a(2))),
                ]
            )
    up, down = pa.SigmaZKet(0), pa.SigmaZKet(1)
    for k in kinds:
        out.append([m.srepr(qm.qapply(k() * up)), m.srepr(qm.qapply(k() * down))])
    out.append(
        _forms(m, up)
        + _forms(m, pa.SigmaZBra(1))
        + [m.srepr((pa.SigmaZBra(0) * up).doit())]
    )
    out.append(
        m.srepr(
            pa.qsimplify_pauli(
                m.exp(pa.SigmaX() * pa.SigmaX())
                + pa.SigmaY() * pa.SigmaZ() * m.Symbol("x")
            )
        )
    )
    return out


def identities(m):
    ids = _q(m, "identitysearch")
    cu = _q(m, "circuitutils")
    g = _q(m, "gate")
    x, y, z, h = g.X(0), g.Y(0), g.Z(0), g.H(0)
    cnot = g.CNOT(1, 0)
    i0, i1 = m.symbols("i0 i1")
    found = ids.bfs_identity_search([x, y, z, h], 1, max_depth=3)
    out = [
        sorted(str(i) for i in found),
        sorted(m.srepr(i) for i in found),
        sorted(str(r) for r in ids.generate_gate_rules((x, y, z))),
        sorted(str(r) for r in ids.generate_gate_rules(x * y * h, return_as_muls=True)),
        sorted(
            str(r) for r in ids.generate_equivalent_ids((x, y, z), return_as_muls=True)
        ),
        sorted(str(r) for r in ids.generate_equivalent_ids(m.Integer(2))),
        [
            str(ids.ll_op((x, y, z), ())),
            str(ids.rr_op((x,), (y, z))),
            str(ids.lr_op((), (x,))),
        ],
        [
            ids.is_scalar_nonsparse_matrix((x, y, z), 1, False),
            ids.is_reducible((x, y, y), 1, 1, 3),
        ],
        [ids.is_degenerate(found, (y, x)), ids.is_degenerate(found, (x, h))],
        [str(c) for c in cu.flatten_ids(found)],
        cu.kmp_table((x, y, y, x, z)),
        [
            cu.find_subcircuit(x * z * y * h * z * y, z * y, start=2),
            cu.find_subcircuit((x,), (x, y)),
        ],
        str(cu.replace_subcircuit((x, z, y, h, x), z * y, replace=(cnot, h), pos=1)),
        str(
            cu.convert_to_symbolic_indices((g.X(1), cnot, g.CGate((0,), g.Z(1)), h))[:3]
        ),
        str(cu.convert_to_real_indices(g.X(i0) * g.CNOT(i1, i0), {i0: 1, i1: 0})),
        str(cu.random_insert((x, y), [(h, h), (z,)], seed=[1, 0])),
        str(cu.random_reduce((x, y, z, h, h), list(found), seed=[0, 1, 2, 3, 4, 5, 6])),
    ]
    return out


def bosons(m):
    bo = _q(m, "boson")
    fe = _q(m, "fermion")
    oo = _q(m, "operatorordering")
    qa = _q(m, "qapply").qapply
    Dagger = _q(m, "dagger").Dagger
    Comm = _q(m, "commutator").Commutator
    a, b = bo.BosonOp("a"), bo.BosonOp("b")
    c, d = fe.FermionOp("c"), fe.FermionOp("d")
    ad, bd, cd, dd = Dagger(a), Dagger(b), Dagger(c), Dagger(d)
    out = _forms(m, a) + _forms(m, ad) + _forms(m, bo.BosonFockKet(2))
    out += [
        m.srepr(e)
        for e in (
            Comm(a, ad).doit(),
            Comm(a, bd).doit(),
            Comm(a, b).doit(independent=True),
            bo.BosonOp("a", False),
            (bo.BosonFockBra(1) * bo.BosonFockKet(1)).doit(),
            (
                bo.BosonCoherentBra(m.Symbol("x")) * bo.BosonCoherentKet(m.Symbol("y"))
            ).doit(),
            qa(bo.BosonFockBra(3) * ad**3 * bo.BosonFockKet(0)),
            qa(a * bo.BosonCoherentKet(m.Symbol("z"))),
            qa(a * bo.BosonFockKet(m.Symbol("n"))),
            oo.normal_order(a * ad * b * bd + c * cd**2),
            oo.normal_ordered_form(a**3 * ad + c**3 * cd),
            oo.normal_ordered_form(a * bd * c * dd),
            oo.normal_ordered_form(b * a * d * c, True),
        )
    ]
    return out


CASES = [
    bosons,
    identities,
    pauli,
    qasm,
    qapply_density,
    qubit_construction,
    qubit_errors,
    gate_forms,
    gate_apply,
    gate_represent,
    gate_algebra,
    gate_sort_simp,
    measurement,
    density,
]


def outcome(case, m):
    try:
        return ["ok", case(m)]
    except Exception as error:  # noqa: BLE001 - compare the error
        return ["err", type(error).__name__, str(error)]


@pytest.mark.parametrize("case", CASES, ids=[c.__name__ for c in CASES])
def test_matches_sympy(case, sympy_reference):
    expected = sympy_reference.expected_value(
        ("quantum_qubit_gate", case.__name__), lambda: outcome(case, sympy)
    )
    assert outcome(case, sympy_bela) == expected


def test_ugate_target_matrix_ignores_format():
    matrix = sympy_bela.Matrix([[0, 1], [1, 0]])
    gate = import_module("sympy_bela.sympy.physics.quantum.gate").UGate((0,), matrix)
    assert gate.get_target_matrix() == matrix
    assert gate.get_target_matrix("numpy") is gate.get_target_matrix()
    assert gate.get_target_matrix(object()) is gate.get_target_matrix()


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_rk_gate_subclass_k_and_format_errors(library):
    lib = import_compat(library)
    gates = import_module(library + ".physics.quantum.qft")

    class CustomGate(gates.RkGate):
        @property
        def k(self):
            return lib.Integer(5)

    assert (
        CustomGate(0, 4).get_target_matrix() == gates.RkGate(0, 5).get_target_matrix()
    )
    for fmt in (None, False, 2):
        with pytest.raises(NotImplementedError) as error:
            gates.RkGate(0, 4).get_target_matrix(fmt)
        assert str(error.value) == f"Invalid format for the R_k gate: {fmt!r}"


def test_partial_measurement_keeps_distinct_bit_patterns():
    qb = _q(sympy_bela, "qubit")
    left, right = qb.Qubit("011"), qb.Qubit("100")
    state = (left + right) / sympy_bela.sqrt(2)
    for bits in ((0, 1, 2), (2, 1, 0)):
        assert dict(qb.measure_partial(state, bits)) == {
            left: sympy_bela.S.Half,
            right: sympy_bela.S.Half,
        }
