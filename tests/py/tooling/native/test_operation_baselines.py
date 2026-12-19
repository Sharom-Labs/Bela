"""Registration pins survive independent additions and reject ABI drift."""

import hashlib

import pytest

from just.native import operation_baselines
from just.native.operation_baselines import registration_pins, sync


def pins(groups):
    # The manifest is sorted by binding coordinates; installation order is a
    # separate field, which need not follow the order the JSON arrives in.
    rows = [
        {
            "group": group,
            "slot": slot,
            "name": name,
            "legacy_registration": f"sympy_bela.{name}",
            "install_order": index,
        }
        for index, (group, slot, name) in enumerate(groups)
    ]
    return registration_pins(
        "other", sorted(rows, key=lambda r: (r["group"], r["slot"]))
    )


BASE = [
    ("z::GROUP_0", 0, "first"),
    ("a::GROUP_0", 7, "second"),
    ("alpha", 0, "third"),
    ("omega", 0, "fourth"),
]


def test_independent_adjacent_additions_merge_without_regenerating(tmp_path):
    left = ("beta", 0, "left")
    right = ("delta", 0, "right")
    original = pins(BASE)
    branch_a = pins([*BASE[:-1], left, BASE[-1]])
    branch_b = pins([*BASE[:-1], right, BASE[-1]])
    assert all(original[key] == branch_a[key] == branch_b[key] for key in original)
    assert len(branch_a.keys() & branch_b.keys()) == len(original)
    sync(branch_a | branch_b, tmp_path, check=False)
    sync(pins([*BASE[:-1], left, right, BASE[-1]]), tmp_path, check=True)


@pytest.mark.parametrize(
    "change", ["renamed", "dropped", "legacy order", "auto order", "slot order"]
)
def test_registration_guard_rejects_drift(tmp_path, change):
    base = [*BASE[:-1], ("alpha", 3, "fifth"), BASE[-1]]
    sync(pins(base), tmp_path, check=False)
    modified = base.copy()
    if change == "renamed":
        modified[0] = (*base[0][:2], "renamed")
    elif change == "dropped":
        modified.pop(2)
    else:
        i, j = {"legacy order": (0, 1), "auto order": (3, 4), "slot order": (2, 3)}[
            change
        ]
        modified[i], modified[j] = modified[j], modified[i]
    with pytest.raises(
        ValueError,
        match="stale operation baselines|invalid registration installation order",
    ):
        sync(pins(modified), tmp_path, check=True)


def test_retired_registration_guards_are_preserved_but_cannot_be_revived(
    tmp_path, monkeypatch
):
    name = "registrations/other/groups/alpha.jsonl"
    history = pins(BASE)[name]
    path = tmp_path / name
    path.parent.mkdir(parents=True)
    path.write_bytes(history)
    monkeypatch.setattr(
        operation_baselines,
        "RETIRED_GROUPS",
        {name: hashlib.sha256(history).hexdigest()},
    )
    active = pins([group for group in BASE if group[0] != "alpha"])
    assert (
        operation_baselines.preserve_retired_groups(active.copy(), tmp_path)[name]
        == history
    )
    with pytest.raises(ValueError, match="retired adapter group is registered"):
        operation_baselines.preserve_retired_groups(pins(BASE), tmp_path)
    path.write_bytes(b"changed")
    with pytest.raises(ValueError, match="historical adapter guard changed"):
        operation_baselines.preserve_retired_groups(active.copy(), tmp_path)
