"""Documentation-only native API additions for ``sympy.core``."""

DOC_EXTRAS = {
    "sympy.core.evalf": {"EvalfMixin"},
}

INHERITED_MEMBERS = {
    "sympy.core.containers.OrderedSet": ("remove",),
    "sympy.core.evalf.EvalfMixin": ("_evalf",),
    "sympy.core.facts.FactKB": ("_tell",),
}

NATIVE_MACRO_MODULES = {
    "sympy.core.function",
}

PRIVATE_FUNCTIONS = {
    "sympy.core.sorting": ("_nodes",),
}
