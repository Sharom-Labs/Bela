//! Shared runtime bridge for codegen's optimization traversal.
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, NativeError, Result, Value};
use bela_codegen::optimization::{self, Protocol};

static ASK: crate::operation_ref::OperationRef = crate::operation_ref::OperationRef::new("ask");
struct Runtime<'a, 'b>(&'a Ctx<'b>);
impl Protocol for Runtime<'_, '_> {
    type Object = Value;
    type Error = NativeError;
    fn priority(&self, optimization: &Value) -> Result<Value> {
        attr::get(self.0, optimization, "priority")
    }
    fn less(&self, a: &Value, b: &Value) -> Result<bool> {
        self.0.host.truthy(&self.0.host.rich_compare("<", a, b)?)
    }
    fn apply(&self, optimization: &Value, expression: &Value) -> Result<Value> {
        self.0
            .host
            .call_object(optimization, vec![expression.clone()])
    }
    fn without_cost(&self, optimization: &Value) -> Result<bool> {
        let cost = attr::get(self.0, optimization, "cost_function")?;
        Ok(cost.is_none() || self.0.host.same_object(&cost, &Value::None))
    }
    fn cheapest(&self, optimization: &Value, old: &Value, new: Value) -> Result<Value> {
        attr::call(self.0, optimization, "cheapest", vec![old.clone(), new])
    }
}

pub static OPTIMIZE: Op = Op::function(
    "_slim_vc1_codegen_optimize",
    "sympy_bela._runtime._slim_vc1_codegen_optimize",
    &[pos("expr", Ty::Any), pos("optimizations", Ty::Any)],
    Ty::Any,
    |c, a| {
        let iterator = iter::of(c, &a.value(1))?;
        let values = std::iter::from_fn(|| c.host.next_item(&iterator).transpose());
        optimization::optimize(&Runtime(c), a.value(0), values)
    },
)
.borrow_objects();

pub static MATINV_QUERY: Op = Op::function(
    "_slim_vc1_matinv_query",
    "sympy_bela._runtime._slim_vc1_matinv_query",
    &[pos("expr", Ty::Any)],
    Ty::Truthy,
    |c, a| {
        let Ok(expression) = c.convert(&a.value(0)) else {
            return Ok(Value::Bool(false));
        };
        let Some(argument) = optimization::inverse_vector_argument(&expression) else {
            return Ok(Value::Bool(false));
        };
        let answer = if c.host.exports_containers() {
            let predicates = base::global_value(c, "sympy.assumptions", "Q", Value::None)?;
            let fullrank = attr::get(c, &predicates, "fullrank")?;
            let proposition = c
                .host
                .call_object(&fullrank, vec![Value::Expr(argument.clone())])?;
            let ask = base::global_value(c, "sympy.assumptions", "ask", Value::Builtin("ask"))?;
            c.host.call_object(&ask, vec![proposition])?
        } else {
            let predicate = c.core.predicate(bela_core::predicate::Pred::FullRank);
            let proposition = c.core.applied(&predicate, &[argument.clone()]);
            let args = crate::bind(
                &ASK,
                vec![Value::Expr(proposition)],
                Vec::<(String, Value)>::new(),
            )?;
            ASK.run(c, &args)?
        };
        Ok(Value::Bool(c.host.truthy(&answer)?))
    },
)
.borrow_objects();

pub static MATINV_VALUE: Op = Op::function(
    "_slim_vc1_matinv_value",
    "sympy_bela._runtime._slim_vc1_matinv_value",
    &[pos("expr", Ty::Any)],
    Ty::Expr,
    |c, a| {
        Ok(Value::Expr(optimization::matrix_solve(
            c.core,
            &c.convert(&a.value(0))?,
        )))
    },
)
.borrow_objects();

crate::register_ops! { OPTIMIZE, MATINV_QUERY, MATINV_VALUE }
