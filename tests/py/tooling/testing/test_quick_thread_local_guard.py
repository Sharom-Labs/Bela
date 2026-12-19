"""test-quick runs the thread-local registry guard for any Rust change."""

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
spec = importlib.util.spec_from_file_location(
    "test_quick", ROOT / "just" / "testing" / "test_quick.py"
)
test_quick = importlib.util.module_from_spec(spec)
spec.loader.exec_module(test_quick)


def test_rust_or_registry_changes_trigger_the_guard_and_others_do_not():
    needs = test_quick.needs_thread_local_guard
    assert needs({"crates/bela-polys/src/integer_backend/mod.rs"})
    assert needs({"tests/thread_locals.txt"})
    assert not needs({"python/sympy_bela/ext/_sympy_alias.py", "docs/progress.md"})
    assert not needs(set())
