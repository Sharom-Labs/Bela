"""Literal main compatibility expectations, checked against live SymPy."""

CORRECTIONS = {
    ("binary_partitions", "[0]", "{}"): (
        ("ValueError", "expected a positive input"),
        ("ValueError", "math domain error"),
        "docs/notes/combine1-behavior.md#zero-binary-partitions",
    ),
}
