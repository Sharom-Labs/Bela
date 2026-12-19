"""Physical case paths; historical group names remain execution-order keys."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


# prep-N6/N10
MOVED_GROUPS = {
    "combinatorics": "discrete/combinatorics/core/cases",
    "combinatorics_coset": "discrete/combinatorics/coset/cases",
    "combinatorics_rewriting": "discrete/combinatorics/rewriting/cases",
    "combinatorics_selection": "discrete/combinatorics/selection/cases",
    "diffgeom/diffgeom21_base_covar": "diffgeom/diffgeom21_base_covar/cases",
    "diffgeom/diffgeom21_basis": "diffgeom/diffgeom21_basis/cases",
    "diffgeom/diffgeom21_commutator": "diffgeom/diffgeom21_commutator/cases",
    "diffgeom/diffgeom21_coords": "diffgeom/diffgeom21_coords/cases",
    "diffgeom/diffgeom21_covar": "diffgeom/diffgeom21_covar/cases",
    "diffgeom/diffgeom21_dummyfy": "diffgeom/diffgeom21_dummyfy/cases",
    "diffgeom/diffgeom21_find_coords": "diffgeom/diffgeom21_find_coords/cases",
    "diffgeom/diffgeom21_intcurves": "diffgeom/diffgeom21_intcurves/cases",
    "diffgeom/diffgeom21_jacobians": "diffgeom/diffgeom21_jacobians/cases",
    "diffgeom/diffgeom21_legacy": "diffgeom/diffgeom21_legacy/cases",
    "diffgeom/diffgeom21_legacy_helpers": "diffgeom/diffgeom21_legacy_helpers/cases",
    "diffgeom/diffgeom21_lie_derivative": "diffgeom/diffgeom21_lie_derivative/cases",
    "diffgeom/diffgeom21_metric": "diffgeom/diffgeom21_metric/cases",
    "diffgeom/diffgeom21_orders": "diffgeom/diffgeom21_orders/cases",
    "diffgeom/diffgeom21_points": "diffgeom/diffgeom21_points/cases",
    "diffgeom/diffgeom21_tensor_call": "diffgeom/diffgeom21_tensor_call/cases",
    "diffgeom/diffgeom21_tensor_ctor": "diffgeom/diffgeom21_tensor_ctor/cases",
    "diffgeom/diffgeom21_transform": "diffgeom/diffgeom21_transform/cases",
    "diffgeom/diffgeom21_vector_call": "diffgeom/diffgeom21_vector_call/cases",
    "diffgeom/diffgeom21_vectors": "diffgeom/diffgeom21_vectors/cases",
    "diffgeom/diffgeom21_wedge_call": "diffgeom/diffgeom21_wedge_call/cases",
    "quaternion_add": "algebras/quaternion_add/cases",
    "quaternion_arc": "algebras/quaternion_arc/cases",
    "quaternion_axis": "algebras/quaternion_axis/cases",
    "quaternion_axis_angle": "algebras/quaternion_axis_angle/cases",
    "quaternion_axis_projection": "algebras/quaternion_axis_projection/cases",
    "quaternion_euler": "algebras/quaternion_euler/cases",
    "quaternion_euler_projection": "algebras/quaternion_euler_projection/cases",
    "quaternion_exp18": "algebras/quaternion_exp18/cases",
    "quaternion_log19": "algebras/quaternion_log19/cases",
    "quaternion_more15": "algebras/quaternion_more15/cases",
    "quaternion_mul": "algebras/quaternion_mul/cases",
    "quaternion_normalize": "algebras/quaternion_normalize/cases",
    "quaternion_power": "algebras/quaternion_power/cases",
    "quaternion_rotation": "algebras/quaternion_rotation/cases",
    "quaternion_vectors": "algebras/quaternion_vectors/cases",
    "quaternion_wrappers11": "algebras/quaternion_wrappers11/cases",
    "slim_cb1_numbers": "discrete/slim_cb1_numbers/cases",
    "slim_cb1_tensor_can": "discrete/slim_cb1_tensor_can/cases",
    "algebras": "algebras/core/cases",
}

# Combine: include the other lanes' historical physical-path aliases.
from just.native._native_case_order import RELOCATED_GROUPS

MOVED_GROUPS.update({old: new for new, old in RELOCATED_GROUPS.items()})

# Combine N8/N9 physical paths into the same historical ownership map.
from just.native._native_n8n9_cases import CATALOG_PATHS

MOVED_GROUPS.update(
    {old: path.removesuffix(".py") for old, path in CATALOG_PATHS.items()}
)

# Combine N5/N13 physical locations without changing historical identities.
import json

MOVED_GROUPS.update(
    json.loads(
        (
            Path(__file__).resolve().parents[2]
            / "just/native/_native_case_locations.json"
        ).read_text(encoding="utf-8")
    )
)

# Combine N4/N14 paths into the same historical map.
from just.native._native_n4n14_cases import CATALOG_PATHS as N4_PATHS

MOVED_GROUPS.update({old: path.removesuffix(".py") for old, path in N4_PATHS.items()})

# N3 uses the same frozen historical mapping as all other moves.
from just.native._native_case_layout import GROUP_RELOCATIONS

MOVED_GROUPS.update(GROUP_RELOCATIONS)

HISTORICAL_GROUPS = {new: old for old, new in MOVED_GROUPS.items()}


def relocated_group(group: str) -> str:
    return MOVED_GROUPS.get(group, group)


def historical_group(group: str) -> str:
    return HISTORICAL_GROUPS.get(group, group)


# Compatibility spellings for the mirrored scaffolding/generators.
LOCATIONS = MOVED_GROUPS
physical_group = relocated_group


def logical_group(path: Path, directory: Path) -> str:
    return historical_group(path.relative_to(directory).with_suffix("").as_posix())
