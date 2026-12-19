HOMES = {}
MODULE_OPS = {}

HOMES.update(
    {
        "TensorSymmetry": "tensor.tensor",
        "convert_matrix_to_array": "tensor.array.expressions.from_matrix_to_array",
        "convert_array_to_matrix": "tensor.array.expressions.from_array_to_matrix",
        "identify_removable_identity_matrices": "tensor.array.expressions.from_array_to_matrix",
        "identify_hadamard_products": "tensor.array.expressions.from_array_to_matrix",
        "remove_identity_matrices": "tensor.array.expressions.from_array_to_matrix",
        "convert_array_to_indexed": "tensor.array.expressions.from_array_to_indexed",
        "convert_indexed_to_array": "tensor.array.expressions.from_indexed_to_array",
        "nest_permutation": "tensor.array.expressions.array_expressions",
        "canon_bp": "tensor.tensor",
        "components_canon_args": "tensor.tensor",
        "tensorsymmetry": "tensor.tensor",
        "tensorhead": "tensor.tensor",
        "get_coeff": "tensor.tensor",
        "riemann_cyclic": "tensor.tensor",
        "riemann_cyclic_replace": "tensor.tensor",
        "get_indices": "tensor.tensor",
        "get_free_indices": "tensor.tensor",
        "get_dummy_indices": "tensor.tensor",
        "contract_metric": "tensor.tensor",
        "tensor_mul": "tensor.tensor",
        "index_methods.get_indices": "tensor.index_methods",
        "tensorcontraction": "tensor.array.arrayop",
        "tensordiagonal": "tensor.array.arrayop",
        "derive_by_array": "tensor.array.arrayop",
        "permutedims": "tensor.array.arrayop",
    }
)

MODULE_OPS.update({"index_methods.get_indices": "tensor.index_methods"})
