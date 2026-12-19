"""Documentation-only native API additions for ``sympy.stats``."""

DOC_EXTRAS = {
    "sympy.stats.stochastic_process_types": {"MarkovProcess", "CountingProcess"},
}

RETURNED_CLASSES = {
    "sympy.stats.matrix_distributions": ("SampleMatrixNumpy",),
}

INHERITED_MEMBERS = {
    "sympy.stats.matrix_distributions.SampleMatrixNumpy": ("_sample_numpy",),
}

PRIVATE_FUNCTIONS = {
    "sympy.stats.matrix_distributions": ("SampleMatrixNumpy._sample_numpy",),
}
