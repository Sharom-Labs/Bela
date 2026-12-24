//! Construction with SymPy's automatic evaluation.
//!
//! Each constructor reproduces what the SymPy expression would evaluate to:
//! [`Context::add`] is `Add(*args)`, [`Context::mul`] is `Mul(*args)`,
//! [`Context::pow`] is `Pow(b, e)`, [`Context::neg`] is `-e`, [`Context::sub`]
//! is `a - b` and [`Context::div`] is `a / b`. The rules are ported from
//! SymPy 1.14 (`sympy/core/add.py`, `mul.py`, `power.py`, `numbers.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause. Each ported function
//! names its SymPy original.
//!
//! The public methods check that every argument belongs to this context.
//! The internal `*_` methods assume it.

#[path = "construction/atomic_construction.rs"]
mod atomic_construction;
#[path = "arithmetic/checked_ops.rs"]
mod checked_ops;
#[path = "construction/decomposition.rs"]
mod decomposition;
#[path = "concrete_support/process_limits.rs"]
mod process_limits;
#[path = "construction/raw_construction.rs"]
mod raw_construction;
#[path = "construction/rebuilding.rs"]
mod rebuilding;
#[path = "arithmetic/scalar_arithmetic.rs"]
mod scalar_arithmetic;

#[path = "arithmetic/add.rs"]
mod add;
#[path = "construction/assoc_memo.rs"]
mod assoc_memo;
#[path = "construction/assoc_signature.rs"]
mod assoc_signature;
#[path = "construction/ctor_memo.rs"]
mod ctor_memo;
pub use assoc_signature::{AssocSignature, AssocSignatureKey};
#[path = "evalf/all_close.rs"]
mod all_close;

#[path = "state/invalidation.rs"]
mod invalidation;
pub(crate) use invalidation::clear_thread_memos;
pub use invalidation::{clear_memos, memo_epoch};
#[path = "state/evaluation_channels.rs"]
mod evaluation_channels;
pub(crate) use evaluation_channels::{
    clear_pending_errors, defer_missing_owner, errors_pending, scoped_state_at_default,
    take_algorithm_error, take_missing_hook_error,
};
pub use evaluation_channels::{
    defer_error, deferred_error_pending, divide_raises, set_divide_raises, take_deferred_error,
    take_pending_error,
};
#[path = "state/construction_support.rs"]
mod construction_support;
pub(crate) use construction_support::{OrderedMap, same_form};
use construction_support::{keep_unchanged, mul_leading_number};
#[cfg(test)]
#[path = "state/evaluation_tests.rs"]
mod numeric_error_tests;
#[cfg(test)]
#[path = "state/construction_tests.rs"]
mod tests;

#[path = "arithmetic/as_independent.rs"]
mod as_independent;
#[path = "subs/binder/mod.rs"]
pub mod binder;
#[path = "traversal/bottom_up.rs"]
mod bottom_up;
#[path = "subs/bound.rs"]
pub mod bound;
#[path = "simplify/clear_coefficients.rs"]
mod clear_coefficients;
#[path = "evalf/comp.rs"]
mod comp;
#[path = "assumptions/compare.rs"]
pub mod compare;
#[path = "assumptions/inequality_types.rs"]
pub mod inequality_types;
#[path = "assumptions/set_eval.rs"]
mod set_eval;
#[path = "assumptions/set_support.rs"]
pub mod set_support;
pub use compare::is_comparable;
#[path = "complex/mod.rs"]
pub mod complex;
#[path = "concrete_support/concrete.rs"]
pub mod concrete;
#[path = "concrete_support/concrete_doit.rs"]
pub mod concrete_doit;
#[path = "traversal/count_ops.rs"]
mod count_ops;
#[path = "simplify/decompogen.rs"]
pub mod decompogen;
#[path = "functions/special/delta_expand.rs"]
pub mod delta_expand;
#[path = "arithmetic/denoms.rs"]
mod denoms;
mod derivative;
pub use derivative::ARGUMENT_INDEX_ERROR;
#[path = "derivative/derivative_subs.rs"]
mod derivative_subs;
#[path = "traversal/expression_traversal.rs"]
pub mod expression_traversal;
#[path = "simplify/factor_support.rs"]
pub mod factor_support;
#[path = "functions/elementary/function_shape.rs"]
pub mod function_shape;
#[path = "subs/has_free.rs"]
mod has_free;
#[path = "arithmetic/linear_coefficients.rs"]
pub mod linear_coefficients;
#[path = "functions/elementary/logarithm_expansion.rs"]
mod logarithm_expansion;
#[path = "arithmetic/rational_support.rs"]
pub mod rational_support;
#[path = "simplify/simplification.rs"]
mod simplification;
#[path = "simplify/vanishing.rs"]
mod vanishing;
#[path = "simplify/simplification_options.rs"]
pub mod simplification_options;
pub use simplification_options::{Constant, EqualsValue};
#[path = "arithmetic/coeff_decomposition.rs"]
pub mod coeff_decomposition;
#[cfg(test)]
#[path = "construction/error_boundaries.rs"]
mod error_boundaries;
#[path = "evalf/mod.rs"]
pub mod evalf;
#[path = "functions/elementary/exp.rs"]
pub mod exp;
#[path = "expand/mod.rs"]
pub mod expand;
#[path = "expand/expand_distribute.rs"]
mod expand_distribute;
#[path = "expand/expand_func.rs"]
mod expand_func;
#[path = "expand/expand_trig.rs"]
mod expand_trig;
#[path = "arithmetic/expr_coeff.rs"]
mod expr_coeff;
#[path = "arithmetic/expr_factors.rs"]
pub mod expr_factors;
#[path = "construction/expr_support.rs"]
pub mod expr_support;
#[path = "simplify/exprtools_api.rs"]
mod exprtools_api;
#[path = "simplify/factors.rs"]
pub mod factors;
#[path = "subs/freeargs.rs"]
pub mod freeargs;
#[path = "functions/elementary/func/mod.rs"]
pub mod func;
#[path = "functions/elementary/func_util.rs"]
pub mod func_util;
#[path = "memo/mod.rs"]
pub mod memo;
#[path = "matching/replacement_api.rs"]
pub mod replacement;
#[path = "arithmetic/special_constants.rs"]
pub mod special_constants;
pub use func::round_half_even;
#[path = "series/asymptotic.rs"]
pub mod asymptotic;
#[path = "construction/dict_support.rs"]
pub mod dict_support;
#[path = "arithmetic/exact_coefficients.rs"]
pub mod exact_coefficients;
#[path = "functions/special/exact_sequences.rs"]
pub mod exact_sequences;
#[path = "series/expr_series_support.rs"]
pub mod expr_series_support;
#[path = "functions/special/factorial_support.rs"]
pub mod factorial_support;
#[path = "concrete_support/gosper.rs"]
mod gosper;
#[path = "traversal/graph.rs"]
pub mod graph;
#[path = "functions/special/hyper_node/mod.rs"]
pub mod hyper_node;
#[path = "simplify/hyperexpand_entry.rs"]
mod hyperexpand_entry;
#[path = "integers/mod.rs"]
mod integers;
#[path = "concrete_support/integral_support.rs"]
pub mod integral_support;
#[path = "functions/special/kronecker.rs"]
pub mod kronecker;
#[path = "functions/elementary/log_base.rs"]
mod log_base;
#[path = "logic/mod.rs"]
pub mod logic;
#[path = "matching/mod.rs"]
pub mod matching;
#[path = "expand/mexpand.rs"]
mod mexpand;
#[path = "functions/elementary/minmax.rs"]
mod minmax;
#[path = "functions/elementary/miscellaneous.rs"]
mod miscellaneous;
#[path = "arithmetic/mul.rs"]
mod mul;
#[path = "arithmetic/normal.rs"]
mod normal;
#[path = "arithmetic/nthroot.rs"]
mod nthroot;
#[path = "arithmetic/num.rs"]
pub mod num;
#[path = "arithmetic/num_foreign.rs"]
mod num_foreign;
#[path = "arithmetic/numeric_construction.rs"]
pub mod numeric_construction;
#[path = "functions/elementary/piecewise.rs"]
pub mod piecewise;
#[path = "functions/elementary/piecewise_fold.rs"]
pub mod piecewise_fold;
#[path = "functions/elementary/polar.rs"]
pub mod polar;
#[path = "simplify/polarify.rs"]
mod polarify;
#[path = "assumptions/polynomial_services.rs"]
mod polynomial_services;
#[path = "arithmetic/pow/mod.rs"]
pub mod pow;
#[path = "simplify/power_denesting.rs"]
pub mod power_denesting;
#[path = "arithmetic/power_options.rs"]
pub mod power_options;
#[path = "assumptions/predicates.rs"]
pub mod predicates;
#[path = "construction/python_ops.rs"]
mod python_ops;
#[path = "arithmetic/round.rs"]
mod round;
#[path = "concrete_support/sequence_support.rs"]
pub mod sequence_support;
#[path = "series/mod.rs"]
pub mod series;
#[path = "simplify/simp.rs"]
mod simp;
#[path = "simplify/simplify_settings.rs"]
pub mod simplify_settings;
pub(crate) use crate::ext::codegen_functions::fact as codegen_fact;
#[path = "functions/special/special_hook.rs"]
pub mod special_hook;
#[path = "simplify/sqrtdenest.rs"]
pub mod sqrtdenest;
#[path = "subs/mod.rs"]
mod subs;
pub use subs::{IntegerSubstitution, Placeholders};
#[path = "subs/subs_eq.rs"]
mod subs_eq;
#[path = "concrete_support/summation_support.rs"]
pub mod summation_support;
#[path = "construction/symbol_names.rs"]
pub mod symbol_names;
#[path = "construction/unevaluated_expr.rs"]
mod unevaluated_expr;
#[path = "subs/xreplace_pairs.rs"]
mod xreplace_pairs;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::{Integer, Number};
use crate::order::sympy_args;
use num::Coeff;
