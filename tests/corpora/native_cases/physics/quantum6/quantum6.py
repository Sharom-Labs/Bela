"""Symbolic quantum shapes with genuine checked quantum receivers."""

from _native_case_types import ST, C, E, T


def Q(name, *args):
    return ST("quantum." + name, *(T(x) if type(x) is str else x for x in args))


def mul(*args):
    return ST("expr.Mul", *args)


DENSITY = Q("Density", (Q("Ket", 0), E("1/2")), (Q("Ket", 1), E("1/2")))
X = Q("XKet", "x")
OP = Q("XOp", "x")
A = Q("Operator", "A")
B = Q("Operator", "B")
C_OP = Q("Operator", "C")
CASES = [
    ("cg_simp", [ST("expr.Add", *(Q("CG", 1, m, 0, 0, 1, m) for m in (-1, 0, 1)))], {}),
    ("qsimplify_pauli", [mul(Q("SigmaX"), Q("SigmaY"))], {}),
    ("gate_sort", [mul(Q("ZGate", 1), Q("XGate", 0))], {}),
    ("gate_simp", [mul(Q("PhaseGate", 0), Q("PhaseGate", 0))], {}),
    ("superposition_basis", [2], {}),
    ("grover_iteration", [Q("Qubit", "00"), Q("ZGate", 0)], {}),
    ("normal_order", [mul(Q("BosonOp", "a"), Q("BosonOp", "a", 0))], {}),
    ("normal_ordered_form", [mul(Q("BosonOp", "a"), Q("BosonOp", "a", 0))], {}),
    ("operators_to_state", [OP], {}),
    ("state_to_operators", [X], {}),
    ("rep_innerproduct", [X], {"basis": Q("PxKet", "p")}),
    ("rep_expectation", [OP], {"basis": Q("PxKet", "p")}),
    ("integrate_result", [X, E("x")], {}),
    ("get_basis", [OP], {}),
    ("get_basis", [OP], {"basis": C("XKet")}),
    ("enumerate_states", [X, 1, 3], {}),
    ("enumerate_states", [X, [4, 5, 10]], {}),
    ("CPHASE", [0, 1], {}),
    ("_postprocess_state_mul", [mul(Q("Ket", "a"), Q("Bra", "b"))], {}),
    ("_postprocess_state_pow", [E("x**2")], {}),
    ("Density.apply_op", [DENSITY, A], {}),
    ("Density.doit", [DENSITY], {}),
    ("Density.states", [DENSITY], {}),
    ("Density.probs", [DENSITY], {}),
    ("Wavefunction.normalize", [Q("Wavefunction", 2, (E("x"), 0, 1))], {}),
    ("Wavefunction.prob", [Q("Wavefunction", E("x"), E("x"))], {}),
    ("Tr.doit", [Q("Tr", Q("OuterProduct", Q("JzKet", 1, 1), Q("JzBra", 1, 1)))], {}),
    ("Tr.permute", [Q("Tr", mul(A, B, C_OP)), 1], {}),
    ("WignerD.doit", [Q("WignerD", 1, 1, 1, 0, E("pi/2"), 0)], {}),
    ("Wigner9j.doit", [Q("Wigner9j", 1, 1, 0, 1, 1, 0, 0, 0, 0)], {}),
    ("InnerProduct.doit", [Q("InnerProduct", Q("QubitBra", "0"), Q("Qubit", "0"))], {}),
    ("Operator.inverse", [A], {}),
    ("QFT.decompose", [Q("QFT", 0, 3)], {}),
    ("IQFT.decompose", [Q("IQFT", 0, 3)], {}),
    ("CGate.decompose", [Q("CGate", (0,), Q("ZGate", 1))], {}),
    ("SwapGate.decompose", [Q("SwapGate", 0, 1)], {}),
    ("RkGate.get_target_matrix", [Q("RkGate", 0, 4)], {}),
    ("RkGate.get_target_matrix", [Q("RkGate", 0, 4)], {"format": T("invalid")}),
    ("J2Op.matrix_element", [Q("J2Op", "J2"), 1, 1, 1, 1], {}),
    ("JzOp.matrix_element", [Q("JzOp", "Jz"), 1, 1, 1, 1], {}),
    ("Rotation.D", [C("Rotation"), 1, 1, 1, 0, E("pi/2"), 0], {}),
    ("Rotation.d", [C("Rotation"), 1, 1, 1, E("pi/2")], {}),
]

CASES += [
    ("ComplexSpace.eval", [C("ComplexSpace"), E("3")], {}),
    ("ComplexSpace.eval", [C("ComplexSpace"), 3], {}),
    (
        "DirectSumHilbertSpace.eval",
        [
            C("DirectSumHilbertSpace"),
            [
                Q("DirectSumHilbertSpace", Q("ComplexSpace", 2), Q("ComplexSpace", 3)),
                Q("FockSpace"),
            ],
        ],
        {},
    ),
    (
        "TensorProductHilbertSpace.eval",
        [C("TensorProductHilbertSpace"), [Q("ComplexSpace", 3), Q("ComplexSpace", 3)]],
        {},
    ),
    (
        "TensorPowerHilbertSpace.eval",
        [C("TensorPowerHilbertSpace"), [Q("ComplexSpace", 3), 2]],
        {},
    ),
    ("TensorPowerHilbertSpace.eval", [C("TensorPowerHilbertSpace"), [3, 1]], {}),
]
CASES += [
    ("TensorProductHilbertSpace.eval", [C("TensorProductHilbertSpace"), []], {}),
    (
        "TensorProductHilbertSpace.eval",
        [C("TensorProductHilbertSpace"), [Q("ComplexSpace", 3)]],
        {},
    ),
    ("DirectSumHilbertSpace.eval", [C("DirectSumHilbertSpace"), []], {}),
    ("TensorPowerHilbertSpace.eval", [C("TensorPowerHilbertSpace"), []], {}),
]
