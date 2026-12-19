"""Replay reviewed, repository-trusted SymPy examples on either adapter API."""

import ast
import doctest


def translated(source, engine):
    if engine == "sympy":
        return source
    tree = ast.parse(source)
    for node in ast.walk(tree):
        if isinstance(node, ast.ImportFrom) and node.module:
            if node.module == "sympy" or node.module.startswith("sympy."):
                node.module = "sympy_bela.sympy" + node.module[5:]
        elif isinstance(node, ast.Import):
            for alias in node.names:
                if alias.name == "sympy" or alias.name.startswith("sympy."):
                    alias.name = "sympy_bela.sympy" + alias.name[5:]
                    alias.asname = alias.asname or (
                        "sympy" if alias.name == "sympy_bela.sympy" else None
                    )
    return ast.unparse(tree)


def oracle(row, engine):
    """Check the exact example, including printed output and failure status."""
    if engine == "sympy":
        import sympy

        if sympy.__version__ != "1.14.0":
            raise ValueError("need the pinned SymPy 1.14.0 oracle")
    examples = [doctest.Example(translated(s, engine) + "\n", "") for s in row["setup"]]
    examples.append(
        doctest.Example(translated(row["call"], engine) + "\n", row["expected"] + "\n")
    )
    test = doctest.DocTest(examples, {}, row["target"], None, 0, None)
    messages = []
    runner = doctest.DocTestRunner(optionflags=doctest.NORMALIZE_WHITESPACE)
    result = runner.run(test, out=messages.append)
    if result.failed or result.attempted != len(examples):
        raise ValueError(
            f"{engine} reference transcript mismatch:\n" + "".join(messages)
        )
