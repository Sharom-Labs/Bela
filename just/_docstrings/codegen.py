"""Documentation homes of source-local codegen construction helpers."""

DOC_ALIASES = {
    "sympy_bela._runtime.codegen_new": "sympy.codegen.ast.Token",
    "sympy_bela._probes.expand_pow_query": "sympy.codegen.rewriting.create_expand_pow_optimization",
    "sympy_bela._probes.expand_pow_value": "sympy.codegen.rewriting.create_expand_pow_optimization",
}

PRIVATE_FUNCTIONS = {
    "sympy.codegen.ast": ("Token.__new__",),
    "sympy.codegen.rewriting": ("create_expand_pow_optimization",),
}
