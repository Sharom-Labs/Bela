"""Reviewed native reference corrections: core. Pure-moved from the shared ledger."""

CORRECTIONS = {}

CORRECTIONS.update(
    {
        # Retain the already-adopted master #30344 NaN ordering contract.
        ("NaN.sort_key", "['nan']", "{}"): (
            "((1, 0, 'Number'), (0, ()), (), nan)",
            "((1, 0, 'Number'), (0, ()), (), -oo)",
            "docs/known-differences.md#adopted-master-corrections-sortable-nan-keys",
        ),
    }
)
