"""N4/N14 physical paths; frozen logical group identities do not change."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))

# prep-N4 / prep-N14
CATALOG_PATHS = {
    "arg_tracker20": "simplify/arg_tracker20/cases.py",
    "arg_tracker25": "simplify/arg_tracker25/cases.py",
    "array_comprehension13": "tensor/array_comprehension13/cases.py",
    "array_editor9": "tensor/array_editor9/cases.py",
    "array_expr5": "tensor/array_expr5/cases.py",
    "array_ops5": "tensor/array_ops5/cases.py",
    "array_to_indexed13": "tensor/array_to_indexed13/cases.py",
    "concrete": "concrete/concrete/cases.py",
    "concrete_finish4": "concrete/concrete_finish4/cases.py",
    "concrete_more4": "concrete/concrete_more4/cases.py",
    "count_more7": "functions/count_more7/cases.py",
    "edit_array_contraction9": "tensor/edit_array_contraction9/cases.py",
    "edit_array_math9": "tensor/edit_array_math9/cases.py",
    "epath9": "simplify/epath9/cases.py",
    "functions": "functions/functions/cases.py",
    "functions4": "functions/functions4/cases.py",
    "functions_more4": "functions/functions_more4/cases.py",
    "hyper_operator10": "functions/hyper_operator10/cases.py",
    "hyper_parameter_queries": "functions/hyper_parameter_queries/cases.py",
    "hyper_special": "functions/hyper_special/cases.py",
    "limit_change_index": "concrete/limit_change_index/cases.py",
    "limit_reordering": "concrete/limit_reordering/cases.py",
    "limit_reversal": "concrete/limit_reversal/cases.py",
    "sets_concrete4": "concrete/sets_concrete4/cases.py",
    "simplify": "simplify/simplify/cases.py",
    "simplify_scalar_helpers": "simplify/simplify_scalar_helpers/cases.py",
    "slim_te1_array_expr": "tensor/slim_te1_array_expr/cases.py",
    "slim_te1_array_storage": "tensor/slim_te1_array_storage/cases.py",
    "slim_te1_indexed": "tensor/slim_te1_indexed/cases.py",
    "sum_euler_maclaurin": "concrete/sum_euler_maclaurin/cases.py",
    "sum_product_pairs": "concrete/sum_product_pairs/cases.py",
    "tensor": "tensor/tensor/cases.py",
    "tensor5": "tensor/tensor5/cases.py",
    "tensor7": "tensor/tensor7/cases.py",
    "tensor_comm5": "tensor/tensor_comm5/cases.py",
    "tensor_explicit5": "tensor/tensor_explicit5/cases.py",
    "tensor_factories34": "tensor/tensor_factories34/cases.py",
    "tensor_head_legacy5": "tensor/tensor_head_legacy5/cases.py",
    "tensor_legacy5": "tensor/tensor_legacy5/cases.py",
    "tensor_methods5": "tensor/tensor_methods5/cases.py",
    "tensor_order9": "tensor/tensor_order9/cases.py",
    "tensor_rank19": "tensor/tensor_rank19/cases.py",
    "tensor_views": "tensor/tensor_views/cases.py",
    "tier1_counts": "functions/tier1_counts/cases.py",
    "tier1_hyper": "functions/tier1_hyper/cases.py",
}
