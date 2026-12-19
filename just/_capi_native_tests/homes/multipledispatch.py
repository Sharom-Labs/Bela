HOMES = {}
MODULE_OPS = {}

HOMES.update(
    dict.fromkeys(
        ("expand_tuples", "reverse_dict", "groupby"), "multipledispatch.utils"
    )
)
