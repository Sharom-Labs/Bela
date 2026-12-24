//! Legacy matrix pivot/determinant callback policy shared by both adapters.
//! Raw callback objects distinguish identity, equality, truth and tuple membership.
use super::protocol::{exprs, flat, matrix_error, string};
use crate::object::slot;
use crate::op::{Lit, opt, pos};
use crate::{Ctx, NativeError, Op, Ty, Value};
use bela_core::matrix_data::{DetMethod, MatrixError, ZeroTest};
use bela_core::{Error, Expr};
use bela_matrix::prelude::*;
use bela_matrix::{EliminationPolicy, NativeElimination};

struct PolicyError(NativeError);
impl From<MatrixError> for PolicyError {
    fn from(error: MatrixError) -> Self {
        Self(matrix_error(error))
    }
}
struct Policy<'c, 'h> {
    c: &'c Ctx<'h>,
    zero: Option<Value>,
    simplify: Option<Value>,
    default_zero: ZeroTest,
}
impl EliminationPolicy for Policy<'_, '_> {
    type Value = Value;
    type Error = PolicyError;
    fn test(&mut self, x: &Expr) -> std::result::Result<Value, PolicyError> {
        if let Some(z) = &self.zero {
            return self
                .c
                .host
                .call_object(z, vec![Value::Expr(x.clone())])
                .map_err(PolicyError);
        }
        Ok(self
            .c
            .core
            .zero_test(self.default_zero, x)
            .map_or(Value::None, Value::Bool))
    }
    fn is_given(&self) -> bool {
        self.zero.is_some()
    }
    fn truth(&self, v: &Value) -> std::result::Result<bool, PolicyError> {
        self.c.truthy(v).map_err(PolicyError)
    }
    fn eq(&self, v: &Value, b: bool) -> std::result::Result<bool, PolicyError> {
        self.c.host.eq_bool(v, b).map_err(PolicyError)
    }
    fn unknown(&self, v: &Value) -> bool {
        self.c.host.same_object(v, &Value::None)
    }
    fn eq_none(&self, v: &Value) -> std::result::Result<bool, PolicyError> {
        self.c.host.eq_none(v).map_err(PolicyError)
    }
    fn known(&self, v: &Value) -> std::result::Result<bool, PolicyError> {
        slot::contains(
            self.c,
            &Value::Tuple(vec![Value::Bool(true), Value::Bool(false)]),
            v,
        )
        .map_err(PolicyError)
    }
    fn false_identity(&self, v: &Value) -> bool {
        self.c.host.same_object(v, &Value::Bool(false))
    }
    fn simplify_changed(&mut self, x: &Expr) -> std::result::Result<(Expr, bool), PolicyError> {
        if let Some(s) = &self.simplify {
            // Keep the actual exported operand alive across the call. An Expr
            // alone would re-materialize a wrapper during the identity check.
            let held = self
                .c
                .host
                .tuple_value(&Value::Tuple(vec![Value::Expr(x.clone())]))
                .map_err(PolicyError)?;
            let input = slot::get_item(self.c, &held, &Value::int(0)).map_err(PolicyError)?;
            let value = self
                .c
                .host
                .call_object(s, vec![input.clone()])
                .map_err(PolicyError)?;
            return Ok((
                self.c.convert(&value).map_err(PolicyError)?,
                !self.c.host.same_object(&value, &input),
            ));
        }
        let value = self.simplify(x)?;
        let changed = value != *x;
        Ok((value, changed))
    }
    fn simplify(&mut self, x: &Expr) -> std::result::Result<Expr, PolicyError> {
        if let Some(s) = &self.simplify {
            let value = self
                .c
                .host
                .call_object(s, vec![Value::Expr(x.clone())])
                .map_err(PolicyError)?;
            return self.c.convert(&value).map_err(PolicyError);
        }
        if let Some(value) = self.c.host.simplify_hook(x).map_err(PolicyError)? {
            return Ok(value);
        }
        self.c
            .core
            .matrix_pivot_simplify(x)
            .map_err(PolicyError::from)
    }
}
fn optional(c: &Ctx<'_>, value: Value) -> Option<Value> {
    (!c.host.same_object(&value, &Value::None)).then_some(value)
}
fn pivot_value(p: bela_matrix::Pivot) -> Value {
    Value::Tuple(vec![
        p.offset.map_or(Value::None, |i| Value::int_u64(i as u64)),
        p.value.map_or(Value::None, Value::Expr),
        Value::Bool(p.assumed),
        Value::List(
            p.newly_determined
                .into_iter()
                .map(|(i, e)| Value::Tuple(vec![Value::int_u64(i as u64), Value::Expr(e)]))
                .collect(),
        ),
    ])
}
pub static DET: Op = Op::function(
    "_slim_ma1_det_method",
    "sympy_bela._runtime._mat_det_method",
    &[
        pos("a", Ty::Any),
        pos("method_name", Ty::Str),
        pos("zero", Ty::Any),
        opt("simplify", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let simplify = optional(c, a.value(3));
        let has_simplify = simplify.is_some();
        let mut policy = Policy {
            c,
            zero: Some(a.value(2)),
            simplify,
            default_zero: ZeroTest::IsZero,
        };
        let name = string(c, &a.value(1))?;
        let method = DetMethod::from_name(&name).ok_or_else(|| {
            Error::InvalidArgument(format!("Determinant method '{name}' unrecognized"))
        })?;
        if method == DetMethod::Bareiss {
            policy.default_zero = ZeroTest::ExpandMul;
        }
        let result = c
            .core
            .matrix_det_method_with(&flat(c, &a.value(0))?, method, &mut policy, has_simplify)
            .map_err(|e| e.0)?;
        Ok(Value::Expr(result))
    },
)
.borrow_objects();
pub static VERIFY: Op = Op::function(
    "_slim_ma1_verify_invertible",
    "sympy_bela._runtime._mat_verify_invertible",
    &[pos("a", Ty::Any), pos("zero", Ty::Any)],
    Ty::Any,
    |c, a| {
        let matrix = flat(c, &a.value(0))?;
        let mut policy = Policy {
            c,
            zero: Some(a.value(1)),
            simplify: None,
            default_zero: ZeroTest::IsZero,
        };
        Ok(Value::Expr(
            c.core
                .verify_invertible_with(&matrix, &mut policy)
                .map_err(|e| e.0)?,
        ))
    },
)
.borrow_objects();
pub static PIVOT: Op = Op::function(
    "_slim_ma1_find_pivot",
    "sympy_bela._runtime._find_reasonable_pivot",
    &[pos("col", Ty::Any)],
    Ty::Any,
    |c, a| {
        let col = exprs(c, &a.value(0))?;
        let p = c
            .core
            .find_pivot_with(
                &col,
                &mut NativeElimination {
                    context: c.core,
                    zero: ZeroTest::IsZero,
                },
            )
            .map_err(matrix_error)?;
        Ok(pivot_value(p))
    },
)
.borrow_objects();
pub static NAIVE_PIVOT: Op = Op::function(
    "_slim_ma1_find_pivot_naive",
    "sympy_bela._runtime._find_reasonable_pivot_naive",
    &[
        pos("col", Ty::Any),
        pos("zero", Ty::Any),
        opt("simpfunc", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let col = exprs(c, &a.value(0))?;
        let simplify = optional(c, a.value(2));
        let use_simplify = simplify.is_some();
        let mut policy = Policy {
            c,
            zero: Some(a.value(1)),
            simplify,
            default_zero: ZeroTest::IsZero,
        };
        Ok(pivot_value(
            c.core
                .find_reasonable_pivot_naive_with(&col, &mut policy, use_simplify)
                .map_err(|e| e.0)?,
        ))
    },
)
.borrow_objects();
crate::register_ops! { DET, VERIFY, PIVOT, NAIVE_PIVOT }
