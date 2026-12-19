"""Documentation-only native API additions for ``sympy.algebras``."""

PRIVATE_FUNCTIONS = {
    "sympy.algebras.quaternion": (
        "_check_norm",
        "_is_extrinsic",
        "Quaternion._generic_mul",
        "Quaternion._eval_conjugate",
    ),
}
