HOMES = {}
MODULE_OPS = {}

HOMES.update(
    dict.fromkeys(
        ("ordinal", "as_int", "func_name", "translate", "strlines", "rawlines"),
        "utilities.misc",
    )
)

HOMES["get_mod_func"] = "utilities.source"

HOMES["add_mathml_headers"] = "utilities.mathml"

HOMES.update(
    dict.fromkeys(
        (
            "multiset",
            "common_prefix",
            "common_suffix",
            "rotate_left",
            "rotate_right",
            "least_rotation",
            "minlex",
            "roundrobin",
            "iproduct",
            "filter_symbols",
            "ibin",
            "multiset_permutations",
            "multiset_combinations",
            "permute_signs",
            "signed_permutations",
            "generate_bell",
            "generate_involutions",
            "necklaces",
            "bracelets",
            "generate_oriented_forest",
            "partitions",
            "binary_partitions",
            "multiset_partitions",
            "sequence_partitions",
            "sequence_partitions_empty",
            "generate_derangements",
        ),
        "utilities.iterables",
    )
)

MODULE_OPS.update(
    {
        # Also exists in combinatorics.enumerative with a different signature.
        "_partition": "utilities.iterables",
        "misc.replace": "utilities.misc",
        "iterables.is_palindromic": "utilities.iterables",
        "iterables.reshape": "utilities.iterables",
        "iterables.strongly_connected_components": "utilities.iterables",
        "iterables.connected_components": "utilities.iterables",
    }
)
