import ast
import gzip
import json
from contextlib import nullcontext

import pytest
import stored_reference
from stored_reference import StoredReferenceError, StoredReferences, call_key

from just.reference.stored_reference_audit import LiveCalls


@pytest.fixture
def store(tmp_path):
    return StoredReferences(tmp_path / "entries", "cached", tmp_path / "refresh")


@pytest.mark.parametrize("mode", ["cached", "live"])
def test_missing_fails_and_never_runs_sympy(store, mode):
    store.mode = mode

    def unexpected():
        pytest.fail("ordinary tests must not compute the reference")

    with pytest.raises(
        StoredReferenceError,
        match=r"Missing .*reference[\s\S]*--reference-mode=refresh.*test_my_case",
    ):
        store.expected(
            "sympy.expand(x)", {"x": 1}, unexpected, test="test_my_case.py::test_it"
        )
    assert not store.directory.exists()


def test_call_key_canonicalizes_inputs_only():
    first = call_key(
        "sympy.Matrix(rows, cols, values).rref()",
        {"rows": 1, "cols": 2, "values": (0, 1)},
    )
    same = call_key(
        "sympy.Matrix(rows, cols, values).rref()",
        {"values": [0, 1], "cols": 2, "rows": 1},
    )
    distinct = call_key(
        "sympy.Matrix(rows, cols, values).nullspace()", same[1]["inputs"]
    )
    assert first == same
    assert first[0] != distinct[0]


@pytest.mark.parametrize("compressed", [False, True])
def test_refresh_writes_once_per_run_and_is_reusable(store, monkeypatch, compressed):
    if compressed:
        monkeypatch.setattr(stored_reference, "MAX_PLAIN_BYTES", 0)
    monkeypatch.setenv("PYTHONHASHSEED", "0")
    monkeypatch.setattr(stored_reference, "fresh_sympy", lambda seed: nullcontext())
    store.mode = "refresh"
    calls = []

    def compute():
        calls.append(None)
        return {"pivots": [0], "result": [[1, 0]]}

    args = ("sympy.Matrix(rows).rref()", {"rows": [[2, 0]]}, compute)
    answer = store.expected(*args, test="one.py::test_one")
    # A second worker in the same pytest invocation sees the refresh marker.
    other = StoredReferences(store.directory, "refresh", store.refresh_dir)
    assert other.expected(*args, test="two.py::test_two") == answer
    assert len(calls) == 1
    (entry,) = store.directory.glob("*/*.json.gz" if compressed else "*/*.json")
    written = entry.read_bytes()
    raw = gzip.decompress(written) if compressed else written
    metadata = json.loads(raw)["reference"]
    assert raw.endswith(b"\n") and b"\r" not in raw
    assert metadata.keys() == {"sympy", "mpmath", "hash_seed", "python", "platform"}
    assert metadata["hash_seed"] == 0
    other.mode = "cached"
    monkeypatch.setenv("PYTHONHASHSEED", "random")
    assert other.expected(*args[:2], test="test_moved.py::test_moved") == answer
    assert entry.read_bytes() == written
    other.versions["sympy"] = "999.9"
    with pytest.raises(StoredReferenceError, match="expected SymPy 999[.]9"):
        other.expected(*args[:2], test="test_moved.py::test_moved")
    entry.write_bytes(written[:5])
    with pytest.raises(StoredReferenceError, match="Invalid stored SymPy reference"):
        other.expected(*args[:2], compute, test="test_moved.py::test_moved")
    assert len(calls) == 1


def test_example_has_committed_answer(stored_sympy_reference):
    def refresh():
        import sympy

        return int(sympy.igcd(12, 18))

    assert stored_sympy_reference("sympy.igcd(a, b)", {"a": 12, "b": 18}, refresh) == 6


def test_audit_finds_direct_wrapped_and_dynamic_oracles():
    tree = ast.parse(
        "import sympy as s\n"
        "from sympy import Matrix as M\n"
        "s.Symbol('x')\n"
        "check(s, case)\n"
        "M([[1]])\n"
        "importlib.import_module('sympy.logic')\n"
        "stored_sympy_reference('gcd(a,b)', {'a': 2, 'b': 4}, lambda: s.gcd(2,4))\n"
        "stored_sympy_reference('Symbol(x)', {'x': s.Symbol('x')})\n"
    )
    assert LiveCalls(tree).lines == {3, 4, 5, 6, 8}


def test_audit_scopes_function_imports_and_skips_named_callbacks():
    tree = ast.parse(
        "def refresh():\n"
        "    import sympy\n"
        "    return sympy.igcd(12, 18)\n"
        "stored_sympy_reference('igcd(a, b)', {'a': 12, 'b': 18}, refresh)\n"
        "def helper():\n"
        "    from sympy import Poly\n"
        "    return Poly(x)\n"
        "Poly(y)\n"
    )
    assert LiveCalls(tree).lines == {7}
