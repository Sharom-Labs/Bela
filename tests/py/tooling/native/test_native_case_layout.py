"""Mirrored case-file paths preserve logical case IDs and generated call order."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "just"))
layout = importlib.import_module("just.native._native_case_layout")
catalog = importlib.import_module("just.native._native_cases")


def test_explicit_case_paths_round_trip_without_renaming_logical_groups():
    assert len(set(layout.CASE_PATHS.values())) == len(layout.CASE_PATHS)
    for logical, physical in layout.CASE_PATHS.items():
        assert logical in catalog.GROUPS
        assert layout.case_path(logical) == physical
        assert layout.case_group(physical) == logical
    assert layout.case_path("polys/matrices") == "polys/matrices"
    assert layout.case_group("nested/matrix_cache9") == "nested/matrix_cache9"


def test_header_generator_uses_mirrored_path_but_keeps_function_identity():
    output = importlib.import_module("_capi_native_tests.output")
    generated = output.generated_outputs(
        [("MatrixCache.__init__", "    /* sentinel */")]
    )
    header = ROOT / "tests/c/native_ops/matrices/matrix_cache9.h"
    assert header in generated
    assert "test_native_matrix_cache9_0" in generated[header]
    assert '#include "native_ops/matrices/matrix_cache9.h"' in generated[output.OUT]
    assert "    test_native_matrix_cache9_0,\n" in generated[output.OUT]


def test_new_op_writer_resolves_existing_mirrored_case_sources():
    new_op = importlib.import_module("just.native.new_op")
    assert new_op.case_file("matrices/expressions", "matrix_function_codec") == (
        ROOT
        / "tests/corpora/native_cases/matrices/expressions/matrix_function_codec.py"
    )


def test_harvest_writer_resolves_mirrored_destination(tmp_path, monkeypatch):
    migrate = importlib.import_module("just.native.native_migrate")
    monkeypatch.setattr(layout, "group_for_module", lambda _name: "matrix_cache9")
    migrate.append_cases([("test_op", [1], {})], {"test_op": "test.home"}, tmp_path)
    assert (tmp_path / "matrices/matrix_cache9.py").is_file()
    assert not (tmp_path / "matrix_cache9.py").exists()
