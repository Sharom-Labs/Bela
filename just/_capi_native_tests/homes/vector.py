HOMES = {}
MODULE_OPS = {}

MODULE_OPS.update(
    {
        "vector.express": "vector.functions",
        "vector.is_solenoidal": "vector.functions",
        "vector.is_conservative": "vector.functions",
        "vector.scalar_potential": "vector.functions",
        "vector.laplacian": "vector.functions",
        "vector.scalar_potential_difference": "vector.functions",
        "vector.directional_derivative": "vector.functions",
        "vector.matrix_to_vector": "vector.functions",
        "vector.orthogonalize": "vector.functions",
        "vector.gradient": "vector.operators",
        "vector.divergence": "vector.operators",
        "vector.curl": "vector.operators",
        "vector.cross": "vector.vector",
        "vector.dot": "vector.vector",
    }
)

MODULE_OPS["vector.conic_coeff"] = "vector.implicitregion"
