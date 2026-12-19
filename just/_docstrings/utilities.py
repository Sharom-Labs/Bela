"""Documentation-only native API additions for ``sympy.utilities``."""

PRIVATE_FUNCTIONS = {
    "sympy.utilities.lambdify": ("_recursive_to_string",),
    "sympy.utilities.enumerative": (
        "MultisetPartitionTraverser._initialize_enumeration",
    ),
}
