"""``Arch`` against SymPy: loads, members, supports, solves, force queries
and binding errors, plus the corrected shared-discontinuity removal."""

import importlib
import inspect
from types import SimpleNamespace

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from verified_sympy_bugs import corrected


def module(root):
    return importlib.import_module(root + ".physics.continuum_mechanics.arch")


def make(root):
    return module(root).Arch((0, 0), (10, 0), crown_x=5, crown_y=5)


def state(obj):
    fields = (
        "_loads_applied",
        "_distributed_loads",
        "_conc_loads",
        "_moment_x",
        "_moment_y",
        "_load_x",
        "_load_y",
    )
    return tuple(
        str(
            {
                key: value.expand() if hasattr(value, "expand") else value
                for key, value in getattr(obj, field).items()
            }
        )
        for field in fields
    )


@pytest.mark.parametrize(
    "args,kw",
    [
        ((0, "C", 3, -10), {"end": 5}),
        ((-1, "C", 2, 15), {"angle": 45}),
        ((-1, "C", 2, 15), {"angle": 90}),
        ((0, "C", 3, -10), {}),
        ((0, "C", 3, -10), {"end": 2}),
        ((-1, "C", 2, 15), {}),
        ((0, "A", 3, -10), {"end": 5}),
        ((2, "C", 3, -10), {}),
        ((True, "C", 3, -10), {}),
    ],
)
def test_apply_load(args, kw):
    results = []
    for root in ("sympy", "sympy_bela"):
        obj = make(root)
        try:
            outcome = ("ok", str(obj.apply_load(*args, **kw)))
        except (ValueError, TypeError, KeyError) as exc:
            outcome = (type(exc).__name__, str(exc))
        results.append((outcome, state(obj)))
    assert results[0] == results[1]


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("kind", [0, -1])
def test_same_start_loads_and_duplicate_label(root, kind):
    obj = make(root)
    kw = {"end": 5} if kind == 0 else {"angle": 90}
    obj.apply_load(kind, "C", 3, 10, **kw)
    obj.apply_load(kind, "D", 3, 20, **kw)
    with pytest.raises(ValueError, match="already exists"):
        obj.apply_load(kind, "C", 3, 20, **kw)
    assert obj._load_y[3].subs({"x": 5}) == 60 if kind == 0 else obj._load_y[3] == 30


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
def test_trig_error_does_not_install_partial_point(root, monkeypatch):
    mod = module(root)
    obj = make(root)

    def broken(value):
        raise RuntimeError("trig sentinel")

    monkeypatch.setattr(mod, "sin", broken)
    with pytest.raises(RuntimeError, match="trig sentinel"):
        obj.apply_load(-1, "P", 2, 7, angle=45)
    assert not obj._conc_loads and not obj._loads_applied
    assert not obj._points_disc_x and not obj._points_disc_y


@pytest.mark.parametrize("kind", [0, -1])
def test_remove_load(kind, capsys):
    results = []
    for root in ("sympy", "sympy_bela"):
        obj = make(root)
        if kind == 0:
            obj.apply_load(0, "C", 3, -10, end=5)
        else:
            obj.apply_load(-1, "C", 2, 15, angle=45)
        assert obj.remove_load("C") is None
        results.append((state(obj), capsys.readouterr().out))
    assert results[0] == results[1]


@pytest.mark.parametrize("kind", [0, -1])
def test_verified_shared_discontinuity_bug(kind, capsys):
    results = []
    for root in ("sympy", "sympy_bela"):
        obj = make(root)
        if kind == 0:
            obj.apply_load(0, "C", 3, -10, end=5)
            obj.apply_load(0, "D", 3, -2, end=6)
        else:
            obj.apply_load(-1, "C", 2, 15, angle=90)
            obj.apply_load(-1, "D", 2, 10, angle=90)
        obj.remove_load("C")
        capsys.readouterr()
        start = 3 if kind == 0 else 2
        if root == "sympy_bela":
            assert start in obj._points_disc_y
        try:
            outcome = ("ok", str(obj.remove_load("D")))
        except (KeyError, ValueError) as exc:
            outcome = (type(exc).__name__, str(exc))
        results.append(outcome)
        capsys.readouterr()
        if root == "sympy_bela":
            assert obj._distributed_loads == obj._conc_loads == obj._loads_applied == {}
            assert start not in obj._points_disc_y
            assert (
                obj._load_y[start].simplify() == 0
                and obj._moment_y[start].simplify() == 0
            )
    assert results[1] == corrected(
        ("Arch.remove_load", "shared-discontinuity", kind), results[0]
    )


@pytest.mark.parametrize("first", ["distributed", "concentrated"])
def test_shared_mixed_load_discontinuity(first):
    # Corrected lifetime applies across both load families, not just within one.
    obj = make("sympy_bela")
    obj.apply_load(0, "distributed", 1, 2, end=3)
    obj.apply_load(-1, "concentrated", 1, 5, angle=90)
    obj.remove_load(first)
    assert obj._points_disc_y == {1}
    assert obj._points_disc_x == ({1} if first == "distributed" else set())
    obj.remove_load("concentrated" if first == "distributed" else "distributed")
    assert obj._points_disc_x == obj._points_disc_y == set()
    assert obj._load_y[1].expand() == obj._moment_y[1].expand() == 0


@pytest.mark.parametrize("y", [0, 1, 4, 5, -1, 6])
def test_add_member(y):
    results = []
    for root in ("sympy", "sympy_bela"):
        obj = make(root)
        try:
            result = ("ok", str(obj.add_member(y)), str(obj._member))
        except (ValueError, TypeError) as exc:
            result = (type(exc).__name__, str(exc))
        results.append(result)
    assert results[0] == results[1]


def solved(lib, symbolic, roller):
    Arch = module(lib.__name__).Arch
    magnitude = lib.Symbol("t") if symbolic else -10
    arch = Arch((0, 0), (10, 0), crown_x=5, crown_y=5)
    if roller:
        arch.change_support_type(left_support="roller")
        arch.add_member(2)
    arch.apply_load(0, "C", start=3, end=5, mag=magnitude)
    reactions = arch.reaction_force
    result = arch.solve()
    assert result is None
    assert reactions is arch.reaction_force
    values = tuple(
        str(reactions[lib.Symbol(key)]) for key in ("R_A_x", "R_A_y", "R_B_x", "R_B_y")
    )
    forces = tuple(
        str(lib.simplify(method(4)))
        for method in (arch.bending_moment_at, arch.axial_force_at, arch.shear_force_at)
    )
    arch.remove_load("C")
    arch.solve()
    unloaded = tuple(str(value) for value in reactions.values())
    return values, forces, unloaded


@pytest.mark.parametrize("symbolic", [False, True])
@pytest.mark.parametrize("roller", [False, True])
def test_loaded_arch(symbolic, roller):
    assert solved(sympy_bela, symbolic, roller) == solved(sympy, symbolic, roller)


def test_missing_tie_member_keeps_partial_functions(capsys):
    answers = []
    for lib in (sympy, sympy_bela):
        arch = make(lib.__name__)
        arch.change_support_type(left_support="roller")
        assert arch.solve() is None
        message = capsys.readouterr().out
        answers.append((message, str(arch._moment_x_func), str(arch._load_y_func)))
    assert answers[0] == answers[1]


@pytest.mark.parametrize(
    "name,args",
    [
        ("change_support_position", ()),
        ("change_support_position", ((-2, 0), (12, 0))),
        ("change_support_position", ((-1, 0),)),
        ("change_crown_position", (5, 6)),
        ("change_crown_position", ()),
        ("change_crown_position", (None, 4)),
    ],
)
def test_support_and_crown_positions(name, args):
    results = []
    for root in ("sympy", "sympy_bela"):
        obj = make(root)
        try:
            outcome = ("ok", str(getattr(obj, name)(*args)))
        except (ValueError, KeyError, TypeError) as exc:
            outcome = (type(exc).__name__, str(exc))
        results.append(
            (
                outcome,
                str(
                    (
                        obj._left_support,
                        obj._right_support,
                        obj._crown_x,
                        obj._crown_y,
                        obj._shape_eqn,
                    )
                ),
            )
        )
    assert results[0] == results[1]


def outcome(fn):
    try:
        return "ok", str(fn())
    except (TypeError, AttributeError, ValueError) as exc:
        return type(exc).__name__, str(exc).replace("sympy_bela.", "sympy.")


@pytest.mark.parametrize(
    "left,right",
    [
        (None, None),
        (0, []),
        ("roller", "hinge"),
        ("hinge", "roller"),
        ("bad", "roller"),
        ("roller", "bad"),
    ],
)
def test_support_type_changes(left, right):
    results = []
    for root in ("sympy", "sympy_bela"):
        arch = module(root).Arch((0, 0), (10, 0), crown_x=5, crown_y=3)
        result = outcome(lambda arch=arch: arch.change_support_type(left, right))
        results.append((result, dict(arch.supports)))
    assert results[0] == results[1]


FORCES = ("shear_force_at", "bending_moment_at", "axial_force_at")


@pytest.mark.parametrize(
    "method,field,variable",
    tuple(
        zip(
            FORCES,
            ("_shear_force", "_bending_moment", "_axial_force"),
            ("x", "x0", "x"),
        )
    ),
)
def test_force_queries_take_directional_limits(method, field, variable):
    results = []
    for root in ("sympy", "sympy_bela"):
        x = import_compat(root).Symbol(variable)
        obj = SimpleNamespace(**{field: (x**2 - 1) / (x - 1)})
        fn = getattr(module(root).Arch, method)
        results.append(
            (str(fn(obj, 2)), str(fn(obj, 1, dir="+")), str(fn(obj, 1, dir="-")))
        )
    assert results[0] == results[1] == ("3", "2", "2")


def test_force_queries_before_solve():
    results = []
    for root in ("sympy", "sympy_bela"):
        arch = module(root).Arch((0, 0), (10, 0), crown_x=5, crown_y=3)
        results.append(tuple(str(getattr(arch, m)()) for m in FORCES))
    assert results[0] == results[1]


@pytest.mark.parametrize("method", [*FORCES, "change_support_type"])
def test_signatures(method):
    actual = getattr(module("sympy_bela").Arch, method)
    expected = getattr(module("sympy").Arch, method)
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))


BINDING = [
    ("apply_load", [], {}),
    ("apply_load", [None], {}),
    ("apply_load", [None, 0, "P", 1, 2], {}),
    ("apply_load", [None, 0, "P", 1, 2, None, None, 3], {}),
    ("apply_load", [None], {"bad": 1}),
    ("remove_load", [], {}),
    ("remove_load", [None], {}),
    ("remove_load", [None, "x"], {}),
    ("remove_load", [None, "x", 1], {}),
    ("remove_load", [None], {"bad": 1}),
    ("add_member", [], {}),
    ("add_member", [None], {}),
    ("add_member", [None, 1], {}),
    ("add_member", [None, 1, 2], {}),
    ("add_member", [None], {"bad": 1}),
]
BINDING += [
    (name, args, kw)
    for name in ("change_support_position", "change_crown_position")
    for args, kw in [
        ([], {}),
        ([None], {}),
        ([None, 1, 2, 3], {}),
        ([None], {"bad": 1}),
    ]
]
BINDING += [
    (name, args, kw)
    for name in FORCES
    for args, kw in [([], {}), ([None], {}), ([42], {}), ([None], {"unexpected": 1})]
]


@pytest.mark.parametrize("name,args,kw", BINDING)
def test_binding_errors(name, args, kw):
    results = [
        outcome(lambda root=root: getattr(module(root).Arch, name)(*args, **kw))
        for root in ("sympy", "sympy_bela")
    ]
    assert results[0] == results[1]
