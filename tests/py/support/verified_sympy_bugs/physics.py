"""Reviewed verified-bug data: physics. Pure-moved from the shared ledger."""

# Exact reviewed witnesses for Cable's distance, spelling and coordinate bugs.
# Neither key is a blanket exception: drift in the wrong reference fails closed.
CABLE_CORRECTIONS = {
    ("Cable.change_support", "point-label-vs-coordinate"): (
        ("TypeError", "'>=' not supported between instances of 'str' and 'Integer'"),
        ("ok", "{'A': [0, 10], 'C': [8, 10]}"),
    ),
    ("Cable.apply_length", "3-4-5", "length=4"): (
        ("ok", "4"),
        (
            "ValueError",
            "length should not be less than the distance between the supports",
        ),
    ),
    ("Cable.remove_loads", "distributed-w"): (
        ("KeyError", "'disrtibuted'"),
        ("ok", "{'distributed': {}, 'point_load': {}}"),
    ),
}

ARCH_CORRECTIONS = {
    ("Arch.remove_load", "shared-discontinuity", 0): (
        ("KeyError", "3"),
        ("ok", "None"),
    ),
    ("Arch.remove_load", "shared-discontinuity", -1): (
        ("KeyError", "2"),
        ("ok", "None"),
    ),
}

# Independently reviewed state-space cascade witnesses (SymPy bug 16).
CONTROL_SERIES_CORRECTIONS = {
    ("test_control_state_connections", "one"): (
        "8c0dae14c4d724dcac36e1e931f190c8c33439f66db88e8789f4e4ba1a53cb31",
        (
            "ok",
            "StateSpace(ImmutableDenseMatrix([[Integer(0), Integer(1)], [Integer(-2), Integer(-3)]]), ImmutableDenseMatrix([[Integer(0)], [Integer(1)]]), ImmutableDenseMatrix([[Integer(1), Integer(0)]]), ImmutableDenseMatrix([[Integer(0)]]))",
        ),
    ),
    ("test_control_state_connections", "three"): (
        "0b0d6ee559ad7f3db9c7f973fe8bf939421aa952c412f8be149feba596f4406b",
        (
            "ok",
            "StateSpace(ImmutableDenseMatrix([[Integer(0), Integer(1), Integer(0), Integer(0), Integer(0), Integer(0)], [Integer(-2), Integer(-3), Integer(0), Integer(0), Integer(0), Integer(0)], [Integer(1), Integer(0), Integer(1), Integer(0), Integer(0), Integer(0)], [Integer(0), Integer(0), Integer(0), Integer(1), Integer(0), Integer(0)], [Integer(0), Integer(0), Integer(0), Integer(0), Integer(0), Integer(1)], [Integer(1), Integer(0), Integer(0), Integer(1), Integer(-2), Integer(-3)]]), ImmutableDenseMatrix([[Integer(0)], [Integer(1)], [Integer(0)], [Integer(0)], [Integer(0)], [Integer(0)]]), ImmutableDenseMatrix([[Integer(0), Integer(0), Integer(0), Integer(0), Integer(1), Integer(0)]]), ImmutableDenseMatrix([[Integer(0)]]))",
        ),
    ),
}

# SymPy bug 18: an autonomous system need not mention the time symbol at all.
SYMSYS_CONSTANT_CORRECTIONS = {
    ("SymbolicSystem.constant_symbols", "explicit"): (
        ("KeyError", "t"),
        ("ok", ("a",)),
    ),
    ("SymbolicSystem.constant_symbols", "implicit"): (
        ("KeyError", "t"),
        ("ok", ("a",)),
    ),
    ("SymbolicSystem.constant_symbols", "empty"): (("KeyError", "t"), ("ok", ())),
}

MSUBS_INTEGER_CORRECTIONS = {
    ("mechanics.msubs.integer-denominator", name): (
        ("AttributeError", "'int' object has no attribute 'evalf'"),
        ("ok", "2"),
    )
    for name in ("msubs", "_smart_subs")
}

MSUBS_INTEGER_CORRECTIONS[("mechanics.msubs.integer-denominator", "zero-oracle")] = (
    (("AttributeError", "'int' object has no attribute 'evalf'"), []),
    (("Mul(zoo, Function('x')(Symbol('t')))", "zoo*x(t)"), []),
)
