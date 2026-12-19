HOMES = {}
MODULE_OPS = {"qasm.get_indices": "physics.quantum.qasm"}

HOMES.update(
    {
        "TransferFunction": "physics.control.lti",
        "StateSpace": "physics.control.lti",
        "Feedback": "physics.control.lti",
        "Series": "physics.control.lti",
        "Parallel": "physics.control.lti",
        "MIMOParallel": "physics.control.lti",
        "MIMOSeries": "physics.control.lti",
        "MIMOFeedback": "physics.control.lti",
        "System": "physics.mechanics.system",
        "SymbolicSystem": "physics.mechanics.system",
        "BodyBase": "physics.mechanics.body_base",
        "Particle": "physics.mechanics.particle",
        "RigidBody": "physics.mechanics.rigidbody",
        "ZerothOrderActivation": "physics.biomechanics.activation",
        "FiberForceLengthActiveDeGroote2016": "physics.biomechanics.curve",
        "FiberForceLengthPassiveDeGroote2016": "physics.biomechanics.curve",
        "FiberForceLengthPassiveInverseDeGroote2016": "physics.biomechanics.curve",
        "FiberForceVelocityDeGroote2016": "physics.biomechanics.curve",
        "FiberForceVelocityInverseDeGroote2016": "physics.biomechanics.curve",
        "TendonForceLengthDeGroote2016": "physics.biomechanics.curve",
        "TendonForceLengthInverseDeGroote2016": "physics.biomechanics.curve",
        "qapply": "physics.quantum.qapply",
        "random_insert": "physics.quantum.circuitutils",
        "random_reduce": "physics.quantum.circuitutils",
        "GateIdentity": "physics.quantum.identitysearch",
        "couple": "physics.quantum.spin",
        "uncouple": "physics.quantum.spin",
    }
)

HOMES["KanesMethod"] = "physics.mechanics.kane"
HOMES["WrappingSphere"] = "physics.mechanics.wrapping_geometry"
HOMES["WrappingCylinder"] = "physics.mechanics.wrapping_geometry"
HOMES["_directional_atan"] = "physics.mechanics.wrapping_geometry"
HOMES["dynamicsymbols"] = "physics.vector"

MODULE_OPS.update(
    {
        "matrix_rep": "physics.secondquant",
        "matrix_tensor_product": "physics.quantum.matrixutils",
        "matrix_to_density": "physics.quantum.qubit",
        "is_reducible": "physics.quantum.identitysearch",
        "random_identity_search": "physics.quantum.identitysearch",
        "is_scalar_nonsparse_matrix": "physics.quantum.identitysearch",
        "find_dynamicsymbols": "physics.mechanics.functions",
        "deviation": "physics.optics.utils",
    }
)

HOMES.update(
    {
        "AntiCommutator": "physics.quantum.anticommutator",
        "BosonCoherentBra": "physics.quantum.boson",
        "BosonCoherentKet": "physics.quantum.boson",
        "BosonFockBra": "physics.quantum.boson",
        "BosonFockKet": "physics.quantum.boson",
        "BosonOp": "physics.quantum.boson",
        "Bra": "physics.quantum.state",
        "BraBase": "physics.quantum.state",
        "CG": "physics.quantum.cg",
        "CGate": "physics.quantum.gate",
        "Commutator": "physics.quantum.commutator",
        "FermionFockBra": "physics.quantum.fermion",
        "FermionFockKet": "physics.quantum.fermion",
        "FermionOp": "physics.quantum.fermion",
        "Gate": "physics.quantum.gate",
        "HadamardGate": "physics.quantum.gate",
        "IdentityGate": "physics.quantum.gate",
        "IdentityOperator": "physics.quantum.operator",
        "InnerProduct": "physics.quantum.innerproduct",
        "IntQubit": "physics.quantum.qubit",
        "IntQubitBra": "physics.quantum.qubit",
        "JxBra": "physics.quantum.spin",
        "JxBraCoupled": "physics.quantum.spin",
        "JxKet": "physics.quantum.spin",
        "JxKetCoupled": "physics.quantum.spin",
        "JyBra": "physics.quantum.spin",
        "JyBraCoupled": "physics.quantum.spin",
        "JyKet": "physics.quantum.spin",
        "JyKetCoupled": "physics.quantum.spin",
        "JzBra": "physics.quantum.spin",
        "JzBraCoupled": "physics.quantum.spin",
        "JzKet": "physics.quantum.spin",
        "JzKetCoupled": "physics.quantum.spin",
        "Ket": "physics.quantum.state",
        "KetBase": "physics.quantum.state",
        "Operator": "physics.quantum.operator",
        "OrthogonalBra": "physics.quantum.state",
        "OrthogonalKet": "physics.quantum.state",
        "PIABBra": "physics.quantum.piab",
        "PIABKet": "physics.quantum.piab",
        "PhaseGate": "physics.quantum.gate",
        "PositionBra3D": "physics.quantum.cartesian",
        "PositionKet3D": "physics.quantum.cartesian",
        "PositionState3D": "physics.quantum.cartesian",
        "PxBra": "physics.quantum.cartesian",
        "PxKet": "physics.quantum.cartesian",
        "PxOp": "physics.quantum.cartesian",
        "Qubit": "physics.quantum.qubit",
        "QubitBra": "physics.quantum.qubit",
        "RkGate": "physics.quantum.qft",
        "SHOBra": "physics.quantum.sho1d",
        "SHOKet": "physics.quantum.sho1d",
        "SigmaOpBase": "physics.quantum.pauli",
        "SigmaZBra": "physics.quantum.pauli",
        "SigmaZKet": "physics.quantum.pauli",
        "SwapGate": "physics.quantum.gate",
        "TGate": "physics.quantum.gate",
        "TensorProduct": "physics.quantum.tensorproduct",
        "TimeDepBra": "physics.quantum.state",
        "TimeDepKet": "physics.quantum.state",
        "TimeDepState": "physics.quantum.state",
        "UGate": "physics.quantum.gate",
        "Wigner3j": "physics.quantum.cg",
        "Wigner6j": "physics.quantum.cg",
        "Wigner9j": "physics.quantum.cg",
        "WignerD": "physics.quantum.spin",
        "XBra": "physics.quantum.cartesian",
        "XGate": "physics.quantum.gate",
        "XKet": "physics.quantum.cartesian",
        "XOp": "physics.quantum.cartesian",
        "YGate": "physics.quantum.gate",
        "YOp": "physics.quantum.cartesian",
        "ZGate": "physics.quantum.gate",
        "ZOp": "physics.quantum.cartesian",
        "QExpr": "physics.quantum.qexpr",
    }
)

HOMES.update(dict.fromkeys(("m_values", "J2Op", "JzOp"), "physics.quantum.spin"))

HOMES.update(
    dict.fromkeys(
        (
            "extract_type_tens",
            "simplify_gamma_expression",
            "simplify_gpgp",
            "gamma_trace",
            "kahane_simplify",
        ),
        "physics.hep.gamma_matrices",
    )
)

HOMES["coherent_state"] = "physics.qho_1d"

MODULE_OPS.update(
    {
        "physics.hydrogen.R_nl": "physics.hydrogen",
        "physics.hydrogen.Psi_nlm": "physics.hydrogen",
        "physics.hydrogen.E_nl": "physics.hydrogen",
        "physics.hydrogen.E_nl_dirac": "physics.hydrogen",
        "physics.sho.R_nl": "physics.sho",
        "physics.sho.E_nl": "physics.sho",
    }
)

HOMES.update(
    dict.fromkeys(
        (
            "wigner_3j",
            "clebsch_gordan",
            "racah",
            "wigner_6j",
            "wigner_9j",
            "gaunt",
            "real_gaunt",
            "wigner_d_small",
            "wigner_d",
        ),
        "physics.wigner",
    )
)

HOMES.update(dict.fromkeys(("wavefunction", "energy"), "physics.pring"))

HOMES.update(
    dict.fromkeys(("msigma", "mgamma", "pat_matrix", "mdft"), "physics.matrices")
)

HOMES.update(
    dict.fromkeys(
        (
            "jones_vector",
            "stokes_vector",
            "jones_2_stokes",
            "linear_polarizer",
            "phase_retarder",
            "half_wave_retarder",
            "quarter_wave_retarder",
            "transmissive_filter",
            "reflective_filter",
            "polarizing_beam_splitter",
            "mueller_matrix",
        ),
        "physics.optics.polarization",
    )
)

HOMES.update(
    dict.fromkeys(
        (
            "gain_margin",
            "phase_margin",
            "gbt",
            "bilinear",
            "forward_diff",
            "backward_diff",
        ),
        "physics.control.lti",
    )
)

HOMES.update(
    dict.fromkeys(
        ("nyquist_plot_expr", "nichols_plot_expr"), "physics.control.control_plots"
    )
)

HOMES.update(
    dict.fromkeys(
        (
            "waist2rayleigh",
            "rayleigh2waist",
            "geometric_conj_ab",
            "geometric_conj_af",
            "gaussian_conj",
            "conjugate_gauss_beams",
        ),
        "physics.optics.gaussopt",
    )
)

HOMES.update(
    dict.fromkeys(
        (
            "mirror_formula",
            "lens_formula",
            "hyperfocal_distance",
            "transverse_magnification",
            "brewster_angle",
            "critical_angle",
            "refraction_angle",
            "fresnel_coefficients",
            "lens_makers_formula",
        ),
        "physics.optics.utils",
    )
)

MODULE_OPS.update(
    dict.fromkeys(
        ("apply_operators", "contraction", "evaluate_deltas"), "physics.secondquant"
    )
)

HOMES.update(
    {
        "Wigner9j": "physics.quantum.cg",
        "CGate": "physics.quantum.gate",
        "SwapGate": "physics.quantum.gate",
        "Density": "physics.quantum.density",
        "Wavefunction": "physics.quantum.state",
        "Tr": "physics.quantum.trace",
        "WignerD": "physics.quantum.spin",
        "J2Op": "physics.quantum.spin",
        "JzOp": "physics.quantum.spin",
        "Rotation": "physics.quantum.spin",
        "InnerProduct": "physics.quantum.innerproduct",
        "Operator": "physics.quantum.operator",
        "QFT": "physics.quantum.qft",
        "IQFT": "physics.quantum.qft",
        "RkGate": "physics.quantum.qft",
        **dict.fromkeys(
            (
                "ComplexSpace",
                "DirectSumHilbertSpace",
                "TensorProductHilbertSpace",
                "TensorPowerHilbertSpace",
                "FockSpace",
            ),
            "physics.quantum.hilbert",
        ),
    }
)

MODULE_OPS.update(
    {
        "cg_simp": "physics.quantum.cg",
        "qsimplify_pauli": "physics.quantum.pauli",
        "gate_sort": "physics.quantum.gate",
        "kmp_table": "physics.quantum.circuitutils",
        "gate_simp": "physics.quantum.gate",
        "CPHASE": "physics.quantum.gate",
        "superposition_basis": "physics.quantum.grover",
        "grover_iteration": "physics.quantum.grover",
        "normal_order": "physics.quantum.operatorordering",
        "normal_ordered_form": "physics.quantum.operatorordering",
        "operators_to_state": "physics.quantum.operatorset",
        "state_to_operators": "physics.quantum.operatorset",
        "rep_innerproduct": "physics.quantum.represent",
        "rep_expectation": "physics.quantum.represent",
        "integrate_result": "physics.quantum.represent",
        "get_basis": "physics.quantum.represent",
        "enumerate_states": "physics.quantum.represent",
        "_postprocess_state_mul": "physics.quantum.transforms",
        "_postprocess_state_pow": "physics.quantum.transforms",
    }
)

HOMES.update(
    {
        **dict.fromkeys(("SigmaX", "SigmaY", "SigmaZ"), "physics.quantum.pauli"),
        **dict.fromkeys(("XKet", "PxKet", "XOp"), "physics.quantum.cartesian"),
        **dict.fromkeys(("Qubit", "QubitBra"), "physics.quantum.qubit"),
        **dict.fromkeys(("Ket", "Bra"), "physics.quantum.state"),
        "OuterProduct": "physics.quantum.operator",
        **dict.fromkeys(("JzKet", "JzBra"), "physics.quantum.spin"),
        **dict.fromkeys(
            ("XGate", "ZGate", "HadamardGate", "PhaseGate"), "physics.quantum.gate"
        ),
    }
)

MODULE_OPS.update(
    {
        "psi_n": "physics.qho_1d",
        "E_n": "physics.qho_1d",
        "evaluate_pauli_product": "physics.paulialgebra",
        "dot_rot_grad_Ynm": "physics.wigner",
    }
)

HOMES.update(
    {
        name: "physics.mechanics.functions"
        for name in (
            "msubs",
            "_crawl",
            "_sub_func",
            "_tan_repl_func",
            "_fraction_decomp",
            "_smart_subs",
        )
    }
)
