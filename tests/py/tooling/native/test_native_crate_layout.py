"""N0 routing and composition contracts; no extension imports or builds needed."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib

import pytest

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "just"))
layout = importlib.import_module("just.native._native_layout")
new_op = importlib.import_module("just.native.new_op")
migrate = importlib.import_module("just.native.native_split_migrate")

DESTINATIONS = {
    "algebras",
    "assumptions",
    "concrete",
    "diffgeom",
    "geometry",
    "integrals",
    "logic",
    "matrices",
    "ntheory",
    "polys",
    "printing",
    "simplify",
    "solvers",
    "special",
    "stats",
    "tensor",
    "utilities",
    "vector",
}


@pytest.mark.parametrize(
    ("public", "owner"),
    [(name, name) for name in sorted(DESTINATIONS - {"special"})]
    + [
        ("functions.special.gamma_functions.gamma", "special"),
        ("physics.quantum.operator.Operator", "physics"),
        ("quantum.operator.Operator", "physics"),
        ("physics.units.Quantity", "physics"),
        ("simplify.cse_main.cse", "codegen"),
        ("integrals.intpoly.polytope_integrate", "geometry"),
        ("polys.matrices.domainmatrix.DomainMatrix", "polys"),
        ("polys.galoistools.gf_gcd", "finite-field"),
        ("combinatorics", "discrete"),
        ("sets", "discrete"),
        ("core", "core-ops"),
        ("holonomic", "holonomic"),
        ("series", "calculus"),
        ("calculus", "calculus"),
        ("ode", "solvers"),
        ("plotting", "plotting"),
        ("sympy_bela.ext.verified", "integrals"),
        ("unowned_future_area", "misc"),
        ("printing_extra", "misc"),
    ],
)
def test_destination_routes(public, owner):
    assert (
        layout.route("sympy." + public, layout.load_layout()).name
        == "bela-native-" + owner
    )


@pytest.mark.parametrize(
    "fault",
    [
        "duplicate_crate",
        "duplicate_prefix",
        "two_fallbacks",
        "no_fallback",
        "base_route",
    ],
)
def test_invalid_layouts_do_not_use_entry_order(fault):
    crates = [
        layout.OpCrate("bela-native-base", role="base"),
        layout.OpCrate("bela-native-printing", ["printing"]),
        layout.OpCrate("bela-native-misc", ["*"]),
    ]
    if fault == "duplicate_crate":
        crates.append(layout.OpCrate("bela-native-printing", ["other"]))
    elif fault == "duplicate_prefix":
        crates.append(layout.OpCrate("bela-native-extra", ["printing"]))
    elif fault == "two_fallbacks":
        crates.append(layout.OpCrate("bela-native-extra", ["*"]))
    elif fault == "no_fallback":
        crates.pop()
    else:
        crates[0].modules = ["polys"]
    with pytest.raises(ValueError):
        layout.validate_layout(crates)


@pytest.fixture
def tree(tmp_path, monkeypatch):
    crates = [
        ("bela-native-base", 'role = "base"'),
        ("bela-native-codegen", 'modules = ["codegen"]'),
        ("bela-native-printing", 'modules = ["printing"]'),
        ("bela-native-misc", 'modules = ["*"]'),
    ]
    facade = tmp_path / "crates/bela-native"
    facade.mkdir(parents=True)
    (facade / "op_crates.toml").write_text(
        "\n".join(f'[[crate]]\nname = "{name}"\n{policy}\n' for name, policy in crates)
    )
    for name, _ in crates:
        ops = tmp_path / "crates" / name / "src/ops"
        ops.mkdir(parents=True)
        (ops / "mod.rs").write_text("")
    monkeypatch.setattr(new_op, "ROOT", tmp_path)
    monkeypatch.setattr(migrate, "ROOT", tmp_path)
    monkeypatch.setattr(layout, "CRATES", tmp_path / "crates")
    return tmp_path


def test_existing_modules_stay_put_but_new_modules_use_destination(tree):
    old = tree / "crates/bela-native-codegen/src/ops/existing_printer.rs"
    old.write_text("")
    assert new_op.module_file("", "existing_printer", "sympy.printing") == old
    target = tree / "crates/bela-native-printing/src/ops/n8_new_printer.rs"
    assert new_op.module_file("", "n8_new_printer", "sympy.printing") == target
    assert not target.exists()
    with pytest.raises(ValueError, match="already belongs"):
        new_op.module_file(
            "", "existing_printer", "sympy.printing", "bela-native-printing"
        )


def test_old_base_namespace_does_not_override_new_destination(tree):
    old = tree / "crates/bela-native-base/src/ops/printing"
    old.mkdir()
    (old / "mod.rs").write_text("")
    existing = old / "existing.rs"
    existing.write_text("")
    assert new_op.module_file("printing", "existing", "sympy.printing") == existing
    with pytest.raises(ValueError, match="undiscovered --area"):
        new_op.module_file("printing", "n8_new", "sympy.printing")


def test_duplicate_names_and_reserved_names_fail_closed(tree):
    first = tree / "crates/bela-native-codegen/src/ops/shared.rs"
    first.write_text("// native-module: skip\n")
    second = tree / "crates/bela-native-printing/src/ops/shared"
    second.mkdir()
    (second / "mod.rs").write_text("")
    with pytest.raises(ValueError, match="name collision"):
        new_op.module_file("", "shared", "sympy.printing")
    (second / "mod.rs").unlink()
    for name in ("mod", "registry", "__bela_modules"):
        with pytest.raises(ValueError, match="reserved"):
            new_op.module_file("", name, "sympy.printing")


def test_implementation_override_is_explicit_and_never_base(tree):
    target = new_op.module_file("", "n9_cse", "sympy.simplify", "bela-native-codegen")
    assert target == tree / "crates/bela-native-codegen/src/ops/n9_cse.rs"
    with pytest.raises(ValueError, match="unknown area"):
        new_op.module_file("", "new", "sympy.core", "bela-native-base")


def test_file_parent_namespace_is_discoverable_and_public(tree):
    ops = tree / "crates/bela-native-printing/src/ops"
    parent = ops / "family.rs"
    parent.write_text("// existing namespace\n")
    rust = new_op.module_file("family", "n8_child", "sympy.printing")
    assert rust == ops / "family/n8_child.rs"
    assert new_op.declare_module(rust, "family", "n8_child") is not None
    assert "pub mod n8_child;" in parent.read_text()
    assert new_op.declare_module(rust, "family", "n8_child") is None


def test_legacy_migration_never_promotes_by_list_position(tree):
    source = tree / "crates/bela-native/src/ops"
    source.mkdir(parents=True)
    (source / "n8_new.rs").write_text(
        'Op::function("x", "sympy.printing.test", &[], x);'
    )
    crates = layout.load_layout(tree)
    assert migrate.destination("ops/n8_new.rs", crates, {}) == (
        "crates/bela-native-printing/src/ops/n8_new.rs"
    )
    (source / "n8_new.rs").write_text(
        'Op::function("x", "sympy.printing.test", &[], x);\nuse crate::ops::codegen_helper;'
    )
    with pytest.raises(ValueError, match="split the helper seam"):
        migrate.destination(
            "ops/n8_new.rs", crates, {"codegen_helper": "bela-native-codegen"}
        )
