"""Literal reviewed upstream wants; reference outcomes and calls stay intact."""

import ast
import json
from pathlib import Path

DATA = json.loads(
    (
        Path(__file__).parents[2] / "solvers" / "data" / "solver_kernel_adoptions.json"
    ).read_text()
)


def _same_add_tree(left, right):
    class AddOrder(ast.NodeTransformer):
        def visit_Call(self, node):
            node = self.generic_visit(node)
            if isinstance(node.func, ast.Name) and node.func.id == "Add":
                node.args.sort(
                    key=lambda value: ast.dump(value, include_attributes=False)
                )
            return node

    return ast.dump(
        AddOrder().visit(ast.parse(left)), include_attributes=False
    ) == ast.dump(AddOrder().visit(ast.parse(right)), include_attributes=False)


def solver_kernel_expected(key, reference):
    row = next((row for row in DATA["rows"] if row["key"] == list(key)), None)
    if row is None:
        return reference
    assert reference == ast.literal_eval(row["reference"]), (key, reference)
    native, pin = ast.literal_eval(row["native"]), ast.literal_eval(row["pin"])
    if native != pin:
        assert row.get("equivalence_certificate")
        assert native[0] == pin[0] == "ok"
        assert _same_add_tree(native[1], pin[1])
    return native
