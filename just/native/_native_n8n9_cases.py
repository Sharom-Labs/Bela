"""N8/N9 physical paths; frozen logical group identities do not change."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))

# prep-N8 / prep-N9
CATALOG_PATHS = {
    "codegen/codegen_algorithms_tier2": "codegen/codegen_algorithms_tier2/cases.py",
    "codegen/codegen_approx_query_tier2": "codegen/codegen_approx_query_tier2/cases.py",
    "codegen/codegen_ast_tier2": "codegen/codegen_ast_tier2/cases.py",
    "codegen/codegen_augassign_tier2": "codegen/codegen_augassign_tier2/cases.py",
    "codegen/codegen_cnodes_tier2": "codegen/codegen_cnodes_tier2/cases.py",
    "codegen/codegen_cse_tier2": "codegen/codegen_cse_tier2/cases.py",
    "codegen/codegen_cutils_tier2": "codegen/codegen_cutils_tier2/cases.py",
    "codegen/codegen_expand_pow_tier2": "codegen/codegen_expand_pow_tier2/cases.py",
    "codegen/codegen_expm1_tier2": "codegen/codegen_expm1_tier2/cases.py",
    "codegen/codegen_fnodes_tier2": "codegen/codegen_fnodes_tier2/cases.py",
    "codegen/codegen_futils_tier2": "codegen/codegen_futils_tier2/cases.py",
    "codegen/codegen_hypot_tier2": "codegen/codegen_hypot_tier2/cases.py",
    "codegen/codegen_pyutils_tier2": "codegen/codegen_pyutils_tier2/cases.py",
    "codegen/codegen_values_tier2": "codegen/codegen_values_tier2/cases.py",
    "codegen/raw_eval8": "codegen/raw_eval8/cases.py",
    "codegen_fdiff6": "codegen/codegen_fdiff6/cases.py",
    "codegen_scalar8": "codegen/codegen_scalar8/cases.py",
    "geometry": "geometry/geometry/cases.py",
    "geometry5": "geometry/geometry5/cases.py",
    "geometry_polygon_spin_tier2": "geometry/geometry_polygon_spin_tier2/cases.py",
    "geometry_random5": "geometry/geometry_random5/cases.py",
    "geometry_regular_tier2": "geometry/geometry_regular_tier2/cases.py",
    "multiset_component10": "utilities/multiset_component10/cases.py",
    "multiset_family10": "utilities/multiset_family10/cases.py",
    "multiset_traverser10": "utilities/multiset_traverser10/cases.py",
    "orienter_object9": "vector/orienter_object9/cases.py",
    "printing": "printing/printing/cases.py",
    "printing_escape6": "printing/printing_escape6/cases.py",
    "printing_macros6": "printing/printing_macros6/cases.py",
    "printing_metadata_tier3": "printing/printing_metadata_tier3/cases.py",
    "printing_output6": "printing/printing_output6/cases.py",
    "printing_python_tier3": "printing/printing_python_tier3/cases.py",
    "printing_smtlib_tier3": "printing/printing_smtlib_tier3/cases.py",
    "printing_tensor_tier3": "printing/printing_tensor_tier3/cases.py",
    "slim_pr2_latex": "printing/slim_pr2_latex/cases.py",
    "slim_pr2_symbology": "printing/slim_pr2_symbology/cases.py",
    "tree_layout8": "printing/tree_layout8/cases.py",
    "utilities": "utilities/utilities_misc/cases.py",
    "utilities_iterables": "utilities/iterables/cases.py",
    "vector/vector_coeff_tier2": "vector/vector_coeff_tier2/cases.py",
    "vector/vector_diff_tier2": "vector/vector_diff_tier2/cases.py",
    "vector/vector_doit_tier2": "vector/vector_doit_tier2/cases.py",
    "vector/vector_dot_tier2": "vector/vector_dot_tier2/cases.py",
    "vector/vector_evalf_tier2": "vector/vector_evalf_tier2/cases.py",
    "vector/vector_maps_tier2": "vector/vector_maps_tier2/cases.py",
    "vector/vector_tier2": "vector/vector_tier2/cases.py",
    "vector5": "vector/vector5/cases.py",
    "vector8": "vector/vector8/cases.py",
}
