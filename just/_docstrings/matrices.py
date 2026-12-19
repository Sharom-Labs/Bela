"""Documentation-only native API additions for ``sympy.matrices``."""

DOC_ALIASES = {
    "sympy_bela._runtime.mat_capture_key_layout": "sympy.matrices.matrixbase.MatrixBase._new"
}

PRIVATE_FUNCTIONS = {
    "sympy.matrices.normalforms": ("_to_domain",),
    "sympy.matrices.utilities": (
        "dotprodsimp.__wrapped__",
        "_get_intermediate_simp_bool",
    ),
    "sympy.utilities.exceptions": (
        "contextlib._GeneratorContextManager.__enter__",
        "contextlib._GeneratorContextManager.__exit__",
        "contextlib._GeneratorContextManager._recreate_cm",
    ),
    # Documentation homes of the source-local matrix refinement lambdas.
    "sympy.matrices.matrixbase": (
        "MatrixBase.refine",
        "MatrixBase._eval_iter_items",
        "MatrixBase._new",
    ),
    "sympy.matrices.common": ("MatrixOperations.refine",),
}
