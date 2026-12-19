"""Reviewed shared Python/C API cases, grouped by API ownership.

The catalog lives in ``tests/corpora/native_cases/``. Each Python module with a
CASES list supplies one logical group. A package's ``__init__`` retains its
original group name when a flat module is promoted to a package. Importing this module requires no SymPy or bela.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from importlib import import_module

from _native_cases_data import CASE_DIR

from just.native._native_case_layout import case_group
from just.native._native_case_order import PREFIX_ORDER

# prep-N6/N10: physical paths do not define execution order.
from just.native._native_case_paths import historical_group, relocated_group


def load_groups(root=CASE_DIR, package="_native_cases_data"):
    groups = {}
    for path in sorted(
        root.rglob("*.py"),
        key=lambda path: (
            Path(
                historical_group(
                    case_group(path.relative_to(root).with_suffix("").as_posix())
                )
                + ".py"
            ).parts
        ),
    ):
        parts = path.relative_to(root).with_suffix("").parts
        if path.name == "__init__.py":
            parts = parts[:-1]
        if not parts:
            continue
        module = import_module(package + "." + ".".join(parts))
        if hasattr(module, "CASES"):
            groups[case_group("/".join(parts))] = module.CASES
        elif path.name != "__init__.py":
            raise AttributeError(f"{module.__name__} has no CASES list")
    return groups


GROUPS = load_groups()


def ordered_cases(groups: dict[str, list]) -> list:
    """Preserve the pre-split execution order; append newly added cases last."""
    offsets = dict.fromkeys(groups, 0)
    cases = []
    for group, count in PREFIX_ORDER:
        group = case_group(relocated_group(group))
        start = offsets[group]
        stop = start + count
        if stop > len(groups[group]):
            raise ValueError(
                f"{group}: historical cases removed; review the execution schedule"
            )
        cases.extend(groups[group][start:stop])
        offsets[group] = stop
    for group, entries in groups.items():
        cases.extend(entries[offsets[group] :])
    return cases


CASES = ordered_cases(GROUPS)

# Seed cases still declared in gen_capi_native_tests.py rather than the catalog.
OP_GROUPS = {
    **dict.fromkeys(
        (
            "sympify",
            "clear_cache",
            "Expr.as_leading_term",
            "Expr.expand",
            "Expr.leadterm",
            "Expr.series",
            "expand",
            "expand_complex",
            "expand_func",
            "expand_log",
            "expand_mul",
            "expand_multinomial",
            "expand_power_base",
            "expand_power_exp",
            "expand_trig",
        ),
        "core",
    ),
    # prep-N12: seed cases share the relocated series catalog.
    **dict.fromkeys(("gruntz", "limit", "series"), "series/series"),
    **dict.fromkeys(
        ("MatrixBase.det", "MatrixBase.rank", "MatrixBase.rref"), "matrices/explicit"
    ),
}
OP_GROUPS = {op: relocated_group(group) for op, group in OP_GROUPS.items()}

for _group, _cases in GROUPS.items():
    for _op, _, _ in _cases:
        if _op in OP_GROUPS and OP_GROUPS[_op] != _group:
            raise ValueError(f"{_op} has cases in multiple API groups")
        OP_GROUPS[_op] = _group


def group_for(op: str) -> str:
    """Owning API group, shared by the catalog and generated C layout."""
    return OP_GROUPS[op]
