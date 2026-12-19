"""Scaffolding is additive and retains legacy installation coordinates on adoption."""

import runpy
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[5]
scaffold = runpy.run_path(str(ROOT / "just/native/new_schema_op.py"))["scaffold"]


@pytest.fixture
def layout(tmp_path):
    owner = tmp_path / "crates/bela-native/op_crates.toml"
    owner.parent.mkdir(parents=True)
    owner.write_text('[[crate]]\nname = "bela-native-utilities"\n', encoding="utf-8")
    shard = tmp_path / "crates/bela-operation-schema/src/infrastructure_rows.rs"
    shard.parent.mkdir(parents=True)
    shard.write_text(
        "collect! {\n"
        '    ("utilities::GROUP_0", 98, "ordinal", "sympy.utilities.misc.ordinal"),\n'
        '    ("zebra", 0, "zebra", "sympy.utilities.misc.zebra"),\n'
        "}\n",
        encoding="utf-8",
    )
    return tmp_path, shard


def test_new_registration_in_install_order(layout):
    root, shard = layout
    args = (root, "test_helper", "sympy.utilities.misc.test_helper")
    options = {"owner": "bela-native-utilities", "shard": "infrastructure"}
    registration, rust, python, rows = scaffold(*args, **options)
    assert rows == shard
    assert registration.name == "contrib_test_helper.rs"
    assert "crate::register_ops! { OP }" in registration.read_text(encoding="utf-8")
    assert "fn test_test_helper()" in rust.read_text(encoding="utf-8")
    assert "def test_test_helper()" in python.read_text(encoding="utf-8")
    current = rows.read_text(encoding="utf-8")
    assert current.splitlines()[2] == (
        '    ("contrib_test_helper", 0, "test_helper", "sympy.utilities.misc.test_helper"; '
        '"test_helper", Pending, Unverified),'
    )
    with pytest.raises(ValueError, match="already registered"):
        scaffold(*args, **options)
    assert rows.read_text(encoding="utf-8") == current


def test_adoption_keeps_the_existing_op(layout):
    root, shard = layout
    rust, python, rows = scaffold(
        root, "ordinal", "sympy.utilities.misc.ordinal", adopt=True
    )
    assert rows == shard
    assert rust.name == "ordinal.rs"
    assert python.name == "test_ordinal.py"
    assert rows.read_text(encoding="utf-8").splitlines()[1] == (
        '    ("utilities::GROUP_0", 98, "ordinal", "sympy.utilities.misc.ordinal"; '
        '"ordinal", Pending, Unverified),'
    )
    assert not list(root.glob("crates/*/src/ops/*.rs"))


def test_adoption_preserves_classified_conditions(layout):
    root, shard = layout
    qualified = "sympy.utilities.misc.ordinal"
    prefix = f'    ("utilities::GROUP_0", 98, "ordinal", "{qualified}"'
    existing = 'Classified("Exact integer; non-integers raise ValueError."), Unverified),'
    text = shard.read_text(encoding="utf-8").replace(
        prefix + "),", f"{prefix}; {existing}"
    )
    shard.write_text(text, encoding="utf-8")

    rust, python, _ = scaffold(root, "ordinal", qualified, adopt=True)

    current = text.replace(f"{prefix}; {existing}", f'{prefix}; "ordinal", {existing}')
    assert shard.read_text(encoding="utf-8") == current
    assert rust.is_file() and python.is_file()
    with pytest.raises(ValueError, match="not-yet-adopted"):
        scaffold(root, "ordinal", qualified, adopt=True)
    assert shard.read_text(encoding="utf-8") == current
