"""Free-group construction uses one kernel without losing runtime identity."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela._sympy_bela as native
import sympy_bela.sympy as sympy_bela

ours = importlib.import_module("sympy_bela.sympy.combinatorics.free_groups")
reference = importlib.import_module("sympy.combinatorics.free_groups")


def outcome(function, value):
    try:
        return repr(function(value))
    except Exception as error:  # noqa: BLE001 - oracle compares exception outcomes
        return type(error).__name__, str(error)


@pytest.mark.parametrize("name", ["FreeGroup", "free_group", "xfree_group"])
@pytest.mark.parametrize(
    "value",
    [
        "",
        "x",
        "x,y",
        "x:3",
        [],
        ["x,y"],
        ["x", "x"],
        None,
        0,
        0.0,
        False,
        True,
        2,
        {"x": 1},
    ],
)
def test_live_reference(name, value):
    assert outcome(getattr(ours, name), value) == outcome(
        getattr(reference, name), value
    )


@pytest.mark.parametrize("name", ["FreeGroup", "free_group", "xfree_group"])
def test_signatures(name):
    assert str(inspect.signature(getattr(ours, name))) == str(
        inspect.signature(getattr(reference, name))
    )


def test_subclass_and_unrelated_constructor_prototype():
    for module in (ours, reference):

        class Derived(module.FreeGroup):
            pass

        group = Derived("native_fg_derived")
        assert type(group) is Derived
        assert group.dtype.group is group


def test_nested_word_and_identity_alphabets():
    for module in (ours, reference):
        group, x = module.free_group("native_fg_word_name")
        nested = module.FreeGroup(x)
        assert nested.symbols == (x,)
        assert module.FreeGroup(x**0).rank == 0
        assert group.rank == 1


def test_a_group_kept_under_a_colliding_hash_is_not_returned():
    # The group cache is keyed by a hash: a group on other symbols kept
    # under the same hash (a collision) must not be returned (T0718).
    cache = importlib.import_module("sympy_bela.combinatorics.free_groups")._free_group_cache
    names = "native_fg_collide_x native_fg_collide_y"
    group = ours.free_group(names)[0]
    other = ours.free_group("native_fg_collide_a")[0]
    cache[group._hash] = other
    try:
        again = ours.free_group(names)[0]
        assert again is not other
        assert again.symbols == group.symbols
    finally:
        cache.pop(group._hash, None)


def test_dynamic_element_type_metadata_matches_reference():
    for module in (ours, reference):
        group, word = module.free_group("native_fg_type_metadata")
        assert type(word) is group.dtype
        assert type(word).__module__ == "sympy.combinatorics.free_groups"
        assert type(word).__name__ == "FreeGroupElement"


def test_empty_immutable_matrix_is_a_false_alphabet_in_both_hosts():
    empty = sympy_bela.ImmutableMatrix([])
    expected = repr(reference.free_group(sympy.ImmutableMatrix([])))
    assert repr(ours.free_group(empty)) == expected
    assert repr(native._native_call_as_c("free_group", (empty,))) == expected


@pytest.mark.parametrize("exponent", [0, 1, -2, False, 0.0, 0.5, 2**63, "bad"])
def test_native_word_truth_uses_letter_count_and_index_rules(exponent):
    group = ours.FreeGroup("native_fg_raw_word")
    other = reference.FreeGroup("native_fg_raw_word")
    word = group.dtype(((group.symbols[0], exponent),))
    reference_word = other.dtype(((other.symbols[0], exponent),))
    expected = outcome(reference.free_group, reference_word)
    assert outcome(ours.free_group, word) == expected
    try:
        result = repr(native._native_call_as_c("free_group", (word,)))
    except native.NativeCallError as error:
        result = error.args  # C reports its exception class and message separately.
    assert result == expected


@pytest.mark.parametrize("name", ["free_group", "xfree_group"])
@pytest.mark.parametrize(
    "symbols",
    [
        "rank",
        "identity",
        "elements",
        "is_abelian",
        "__dict__",
        "__weakref__",
        "__class__",
        "_rank",
        "_hash",
        "generators",
        "dtype",
        "symbols",
        "dtype,identity",
        "dtype,_rank,is_abelian",
        "generators,dtype",
    ],
)
def test_runtime_symbol_aliases_match_in_both_hosts(name, symbols):
    expected = outcome(getattr(reference, name), symbols)
    assert outcome(getattr(ours, name), symbols) == expected
    try:
        result = repr(native._native_call_as_c(name, (symbols,)))
    except native.NativeCallError as error:
        result = error.args
    except Exception as error:  # noqa: BLE001 - repr itself may raise
        result = type(error).__name__, str(error)
    assert result == expected
