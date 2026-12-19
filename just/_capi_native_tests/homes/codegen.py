HOMES = dict.fromkeys(
    (
        "Type",
        "Variable",
        "CodeBlock",
        "Node",
        "FunctionDefinition",
        "FunctionPrototype",
    ),
    "codegen.ast",
)
MODULE_OPS = dict.fromkeys(
    (
        "codegen.fnodes." + name
        for name in (
            "array",
            "dimension",
            "size",
            "bind_C",
            "allocated",
            "lbound",
            "ubound",
            "shape",
            "reshape",
        )
    ),
    "codegen.fnodes",
)

HOMES.update(
    dict.fromkeys(
        ("exp2", "log1p", "log2", "log10", "hypot", "isnan", "isinf"),
        "codegen.cfunctions",
    )
)
