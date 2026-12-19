"""Reviewed native reference corrections: physics. Pure-moved from the shared ledger."""

CORRECTIONS = {
    ("Particle.__init__", "[None, 1]", "{}"): (
        ("TypeError", "super() takes at most 2 arguments (3 given)"),
        (
            "TypeError",
            "super(type, obj): obj (instance of NoneType) is not an instance or subtype of type (Particle).",
        ),
        "docs/known-differences/particle-super-none-cold-call.md",
    ),
}

CORRECTIONS.update(
    {
        # A raw Python integer is a valid substitution value, not an evalf receiver.
        ("_smart_subs", "['x/y', {'x': 6, 'y': 3}]", "{}"): (
            ("AttributeError", "'int' object has no attribute 'evalf'"),
            "2",
            "docs/known-differences/mechanics-smart-substitution-with-python-integer-values.md",
        ),
    }
)

CORRECTIONS.update(
    {
        ("msubs", "['x/y', {'x': 6, 'y': 3}]", "{'smart': True}"): (
            ("AttributeError", "'int' object has no attribute 'evalf'"),
            "2",
            "docs/known-differences/mechanics-smart-substitution-with-python-integer-values.md",
        ),
    }
)

CORRECTIONS.update(
    {
        ("wigner_9j", "[1, 1, 1, 1, 1, 1, 1, 1, 0]", "{'prec': 64}"): (
            "0.05555555555555555555555555555555555555555555555555555555555555555",
            "0.05555555555555555555555555555555555555555555555555555555555555556",
            "docs/known-differences.md#wigner-9j-round-the-exact-recoupling-sum-once-27974",
        ),
    }
)

CORRECTIONS.update(
    {
        ("wigner_9j", "[1, 1, 1, 1, 1, 1, 1, 1, 1]", "{'prec': 15}"): (
            "1.73472347597681e-17",
            "0",
            "docs/known-differences.md#wigner-9j-round-the-exact-recoupling-sum-once-27974",
        ),
    }
)
