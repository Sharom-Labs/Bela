"""Code-block CSE, symbol filtering, dependencies and validation."""

from _native_case_types import ST, E, T


def assign(lhs, rhs):
    return ST("codegen.ast.Assignment", E(lhs), E(rhs))


BLOCK = ST(
    "codegen.ast.CodeBlock",
    assign("x", "1"),
    assign("y", "sin(x)+1"),
    assign("z", "sin(x)-1"),
)
CLASH = ST(
    "codegen.ast.CodeBlock",
    assign("x0", "1"),
    assign("y", "sin(x)+1"),
    assign("z", "sin(x)-1"),
)
CASES = [
    ("CodeBlock.cse", [BLOCK], {}),
    ("CodeBlock.cse", [CLASH], {}),
    ("CodeBlock.cse", [BLOCK], {"symbols": [E("t"), E("u")]}),
    ("CodeBlock.cse", [BLOCK], {"symbols": [E("x"), E("t"), E("u")]}),
    ("CodeBlock.cse", [BLOCK], {"order": T("none")}),
    ("CodeBlock.cse", [ST("codegen.ast.CodeBlock")], {}),
    (
        "CodeBlock.cse",
        [ST("codegen.ast.CodeBlock", assign("x", "1"), assign("x", "2"))],
        {},
    ),
    ("CodeBlock.cse", [ST("codegen.ast.CodeBlock", E("x"))], {}),
]
