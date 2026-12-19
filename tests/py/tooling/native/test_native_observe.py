"""Default repr observation removes allocator addresses (not cross-runtime
values), not semantic string methods; custom reprs remain exact."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


from just.native._native_observe import default_object_repr, default_reprs_in_sequence


def test_nested_default_repr_ignores_only_allocator_addresses():
    class Item:
        def __str__(self):
            return "meaningful string"

    first, second = Item(), Item()
    expected = f"<{Item.__module__}.{Item.__qualname__} object>"
    assert default_object_repr(first) is None
    assert str(first) == "meaningful string"
    assert (
        default_reprs_in_sequence((first, [second, "text"]))
        == f"({expected}, [{expected}, 'text'])"
    )
    assert default_reprs_in_sequence((first,)) == f"({expected},)"
    assert default_reprs_in_sequence((second,)) == default_reprs_in_sequence((first,))


def test_custom_reprs_and_custom_containers_are_not_rewritten():
    class Item:
        def __repr__(self):
            return "custom"

    class Sequence(tuple):
        def __repr__(self):
            return "custom sequence"

    assert default_reprs_in_sequence((Item(), 2)) is None
    assert default_reprs_in_sequence(Sequence((object(),))) is None
    assert default_reprs_in_sequence([1, 2]) is None


def test_observation_does_not_probe_custom_reprs_unnecessarily():
    calls = []

    class Item:
        def __repr__(self):
            calls.append("repr")
            return "custom"

    assert default_reprs_in_sequence((Item(),)) is None
    assert not calls
    value = [object()]
    value.append(value)
    observed = default_reprs_in_sequence(value)
    assert observed == "[<builtins.object object>, [...]]"
    cycle = []
    cycle.append(cycle)
    assert default_reprs_in_sequence(cycle) is None


def test_default_repr_observation_keeps_qualified_identity():
    cls = type("Point", (), {"__module__": "sympy_bela.example"})
    assert default_object_repr(cls()) == "<sympy.example.Point object>"
    other = type("Point", (), {"__module__": "sympy_bela.other"})
    assert default_object_repr(other()) != default_object_repr(cls())


def test_custom_reprs_and_strings_are_never_normalized():
    class Custom:
        def __repr__(self):
            return "<a custom object at 0x123>"

    class Text:
        def __str__(self):
            return "custom text"

    assert default_object_repr(Custom()) is None
    assert default_object_repr(Text()) is None
    assert default_object_repr(1) is None
