"""Reviewed native reference corrections: functions. Pure-moved from the shared ledger."""

CORRECTIONS = {}

CORRECTIONS.update(
    {
        # SymPy 1.14's `asech` derivative is wrong off the principal interval;
        # bela adopts SymPy master's form (as `diff(asech(x), x)` does).
        ("asech.fdiff", "['asech(x)']", "{}"): (
            "-1/(x*sqrt(1 - x**2))",
            "-sqrt(1/(x + 1))/(x*sqrt(1 - x))",
            "docs/known-differences.md#adopted-master-corrections-inverse-hyperbolic-derivatives",
        ),
    }
)

CORRECTIONS.update(
    {
        ("asech.fdiff", "['asech(x)', 1]", "{}"): (
            "-1/(x*sqrt(1 - x**2))",
            "-sqrt(1/(x + 1))/(x*sqrt(1 - x))",
            "docs/known-differences.md#adopted-master-corrections-inverse-hyperbolic-derivatives",
        ),
    }
)

CORRECTIONS.update(
    {
        # SymPy 1.14 gives lowergamma(a, 0) = 0 for every a. Near 0 it behaves
        # like x**a/a with poles at a = 0, -1, ..., so lowergamma(0, 0) is zoo.
        ("lowergamma.eval", "['lowergamma', '0', '0']", "{}"): (
            "0",
            "zoo",
            "docs/known-differences/constructors-give-wrong-values-at-exceptional-numbers.md",
        ),
    }
)
