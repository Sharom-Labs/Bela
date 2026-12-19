"""Documentation-only native API additions for ``sympy.tensor``."""

RETURNED_CLASSES = {
    "sympy.tensor.tensor": ("_IndexStructure",),
}

INHERITED_MEMBERS = {
    "sympy.tensor.tensor._IndexStructure": ("_free_dum_from_indices",),
}

PRIVATE_FUNCTIONS = {
    "sympy.tensor.array.expressions.array_expressions": (
        "_EditArrayContraction.__init__",
        "_EditArrayContraction.insert_after",
        "_EditArrayContraction.get_new_contraction_index",
        "_EditArrayContraction.refresh_indices",
        "_EditArrayContraction.merge_scalars",
        "_EditArrayContraction.to_array_contraction",
        "_EditArrayContraction.get_contraction_indices",
        "_EditArrayContraction.get_mapping_for_index",
        "_EditArrayContraction.get_contraction_indices_to_ind_rel_pos",
        "_EditArrayContraction.count_args_with_index",
        "_EditArrayContraction.get_args_with_index",
        "_EditArrayContraction.track_permutation_start",
        "_EditArrayContraction.track_permutation_merge",
        "_EditArrayContraction.get_absolute_free_range",
        "_EditArrayContraction.get_absolute_range",
        "ArrayContraction._push_indices_down",
        "_array_contraction",
        "_array_tensor_product",
        "_array_diagonal",
        "_permute_dims",
    ),
    "sympy.tensor.array.expressions.from_array_to_matrix": ("_a2m_tensor_product",),
    "sympy.tensor.array.expressions.utils": (
        "_apply_permutation_to_list",
        "_get_mapping_from_subranks",
        "_build_push_indices_down_func_transformation",
        "_apply_recursively_over_nested_lists",
    ),
    "sympy.tensor.tensor": (
        "_IndexStructure.__init__",
        "_IndexStructure.get_indices",
        "_IndexStructure.get_free_indices",
        "_IndexStructure.__str__",
        "_IndexStructure.__repr__",
        "_IndexStructure._get_sorted_free_indices_for_canon",
        "_IndexStructure._get_sorted_dum_indices_for_canon",
        "_IndexStructure._get_lexicographically_sorted_index_types",
        "_IndexStructure._get_lexicographically_sorted_indices",
        "_IndexStructure.perm2tensor",
        "_IndexStructure.indices_canon_args",
        "_IndexStructure.from_indices",
        "_IndexStructure.from_components_free_dum",
        "_IndexStructure._free_dum_from_indices",
        "_IndexStructure.generate_indices_from_free_dum_index_types",
        "_IndexStructure._get_generator_for_dummy_indices",
        "_IndexStructure._replace_dummy_names",
    ),
}
