"""Documentation-only native API additions for ``sympy.physics``."""

DOC_EXTRAS = {
    "sympy.physics.units.dimensions": {"_QuantityMapper"},
}

INHERITED_MEMBERS = {
    "sympy.physics.continuum_mechanics.beam.Beam": (
        "_get_I",
        "_solve_for_ild_equations",
    ),
    "sympy.physics.continuum_mechanics.beam.Beam3D": (
        "_max_shear_force",
        "_max_bending_moment",
        "_max_deflection",
    ),
}

PRIVATE_FUNCTIONS = {
    "sympy.physics.vector.point": ("Point._pdict_list",),
    "sympy.physics.quantum.matrixutils": (
        "_sympy_tensor_product",
        "_numpy_tensor_product",
        "_scipy_sparse_tensor_product",
    ),
    "sympy.physics.quantum.qasm": ("flip_index", "get_index", "get_indices"),
    "sympy.physics.mechanics.functions": (
        "_crawl",
        "_sub_func",
        "_tan_repl_func",
        "_fraction_decomp",
        "_smart_subs",
        "_f_list_parser",
    ),
    "sympy.physics.mechanics.wrapping_geometry": ("_directional_atan",),
    "sympy.physics.control.lti": ("_to_TFM",),
    # Declaring documentation home of the lazy controlled-gate generator.
    "sympy.physics.quantum.gate": ("CGate.eval_controls",),
    "sympy.physics.units.unitsystem": (
        "UnitSystem.__init__",
        "UnitSystem.__str__",
        "UnitSystem.__repr__",
        "UnitSystem._collect_factor_and_dimension",
        "UnitSystem.get_units_non_prefixed",
    ),
    "sympy.physics.quantum.circuitplot": (
        "render_label",
        "CircuitPlot._create_grid",
        "CircuitPlot._create_figure",
        "CircuitPlot._plot_wires",
        "CircuitPlot._plot_measured_wires",
        "CircuitPlot._gates",
        "CircuitPlot._plot_gates",
        "CircuitPlot._measurements",
        "CircuitPlot._finish",
    ),
}
