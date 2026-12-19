"""Documentation-only native API additions for ``sympy.liealgebras``."""

PRIVATE_FUNCTIONS = {
    "sympy.liealgebras.root_system": ("RootSystem.__new__",),
    "sympy.liealgebras.weyl_group": ("WeylGroup.__new__",),
    "sympy.liealgebras.cartan_type": ("CartanType_generator.__call__",),
}
