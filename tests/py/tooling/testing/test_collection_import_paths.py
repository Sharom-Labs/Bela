from just.testing.pytest_import_paths import compact_checkout_paths


def test_compaction_preserves_import_precedence_and_other_entries():
    paths = ["", "/repo/just", "/vendor", "/repo", "/vendor", "/repo/just", "/repo"]
    compact_checkout_paths(paths, {"/repo", "/repo/just"})
    assert paths == ["", "/repo/just", "/vendor", "/repo", "/vendor"]
