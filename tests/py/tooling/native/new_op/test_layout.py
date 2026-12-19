"""Scaffold destinations follow package promotions without changing API keys."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[5]))
sys.path.insert(0, str(Path(__file__).resolve().parents[5] / "just"))


import importlib.util
from types import SimpleNamespace

import pytest

ROOT = Path(__file__).resolve().parents[5]
SPEC = importlib.util.spec_from_file_location(
    "layout_new_op", ROOT / "just/native/new_op.py"
)
new_op = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = new_op
SPEC.loader.exec_module(new_op)


@pytest.mark.parametrize(
    ("group", "modules", "directory"),
    [
        ("core", ["sympy.core.function"], "core/function"),
        (
            "polys",
            ["sympy.polys.domains.algebraicfield"],
            "polys/domains/algebraicfield",
        ),
        ("polys", ["sympy.polys.numberfields.modules"], "polys/numberfields"),
        ("physics", ["sympy.physics.quantum.gate"], "physics/quantum/gate"),
        ("polys", ["sympy.polys.polytools", "sympy.polys.rings"], "polys"),
    ],
)
def test_scaffold_mirrors_source_packages(group, modules, directory):
    specs = [SimpleNamespace(home_module=module) for module in modules]
    assert new_op.mirrored_test_path(group, "example", specs) == (
        ROOT / "tests/py" / directory / "test_native_example.py"
    )


def test_case_file_avoids_flat_group_shadow(tmp_path, monkeypatch):
    monkeypatch.setattr(new_op, "CASES_DIR", tmp_path)
    # physics/integrals are mirrored per family (prep-N5/N13); use an unmirrored group.
    assert (
        new_op.case_file("legacygroup", "new_family")
        == tmp_path / "legacygroup" / "new_family.py"
    )
    (tmp_path / "legacygroup.py").write_text("CASES = []\n")
    assert new_op.case_file("legacygroup", "new_family") == tmp_path / "new_family.py"
    assert (
        new_op.case_file("physics", "new_family")
        == tmp_path / "physics" / "new_family" / "new_family.py"
    )


def test_dunder_and_ordinary_methods_have_distinct_symbols():
    class Iterator:
        def __next__(self):
            pass

        def next(self):
            pass

    def resolve(name):
        return getattr(Iterator, name.rsplit(".", 1)[-1]), name, Iterator

    migrate = SimpleNamespace(resolve=resolve)
    specs = [
        new_op.resolve_op(new_op.OpSpec(f"example.Iterator.{name}"), migrate)
        for name in ("__next__", "next")
    ]
    assert specs[0].static != specs[1].static
