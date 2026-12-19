//! Heurisch derivative caching over live native/runtime object state.
use crate::object::{attr, base, class::ClassSpec, dict, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

const MODULE: &str = "sympy.integrals.heurisch";
static CANCEL: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("cancel");
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.integrals.heurisch.DiffCache",
    name: "DiffCache",
    module: MODULE,
    properties: &[],
    methods: &[&INIT, &GET_DIFF],
};
crate::register_classes! { CLASS, }
crate::register_ops! { INIT, GET_DIFF, }

pub static INIT: Op = Op::method(
    "DiffCache.__init__",
    "sympy.integrals.heurisch.DiffCache.__init__",
    "DiffCache",
    &[pos("self", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    initialize,
)
.borrow_objects();
fn table(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(c, MODULE, "_bessel_table", Value::None)
}
fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(
        c,
        &this,
        "cache",
        Value::Shared(dict::new(dict::Flavor::Dict).object()),
    )?;
    attr::set(c, &this, "x", a.value(1))?;
    if !c.truthy(&table(c)?)? {
        let constructor = base::global_value(
            c,
            MODULE,
            "BesselTable",
            Value::ClassIdentity(super::coverage_d10_bessel::CLASS.identity()),
        )?;
        let created = base::construct(c, &constructor, vec![], vec![])?;
        c.host
            .store_module_value(MODULE, "_bessel_table", created)?;
    }
    Ok(Value::None)
}

pub static GET_DIFF: Op = Op::method(
    "DiffCache.get_diff",
    "sympy.integrals.heurisch.DiffCache.get_diff",
    "DiffCache",
    &[pos("self", Ty::Any), pos("f", Ty::Any)],
    Ty::Any,
    get_diff,
)
.borrow_objects();
fn get_diff(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let f = a.value(1);
    let cache = attr::get(c, &this, "cache")?;
    if !slot::contains(c, &cache, &f)? {
        let hasattr = base::global_value(c, MODULE, "hasattr", Value::Builtin("hasattr"))?;
        let has_func = if matches!(hasattr, Value::Builtin("hasattr")) {
            attr::has(c, &f, "func")?
        } else {
            let answer = base::construct(c, &hasattr, vec![f.clone(), Value::str("func")], vec![])?;
            c.truthy(&answer)?
        };
        let bessel = if has_func {
            let table = table(c)?;
            let answer = attr::call_lazy(c, &table, "has", || Ok(vec![attr::get(c, &f, "func")?]))?;
            c.truthy(&answer)?
        } else {
            false
        };
        if !bessel {
            let cancel = base::global_value(c, MODULE, "cancel", Value::Builtin("cancel"))?;
            let derivative =
                attr::call_lazy(c, &f, "diff", || Ok(vec![attr::get(c, &this, "x")?]))?;
            let result = if matches!(cancel, Value::Builtin("cancel")) {
                let op: &Op = &CANCEL;
                op.run(
                    c,
                    &crate::bind(op, vec![derivative], std::iter::empty::<(&str, Value)>())?,
                )?
            } else {
                base::construct(c, &cancel, vec![derivative], vec![])?
            };
            slot::set_item(c, &cache, f.clone(), result)?;
        } else {
            let args = attr::get(c, &f, "args")?;
            let args = super::coverage_d10_bessel::unpack_pair(c, &args)?;
            let (n, z) = (&args[0], &args[1]);
            let table = table(c)?;
            let derivatives = attr::call_lazy(c, &table, "diffs", || {
                Ok(vec![attr::get(c, &f, "func")?, n.clone(), z.clone()])
            })?;
            let derivatives = super::coverage_d10_bessel::unpack_pair(c, &derivatives)?;
            let dz = attr::call(c, &this, "get_diff", vec![z.clone()])?;
            let d0 = crate::raw_ops::binary(c, crate::Arith::Mul, &derivatives[0], &dz)?;
            slot::set_item(c, &cache, f.clone(), d0)?;
            let d1 = crate::raw_ops::binary(c, crate::Arith::Mul, &derivatives[1], &dz)?;
            let func = attr::get(c, &f, "func")?;
            let nm1 = crate::raw_ops::binary(c, crate::Arith::Sub, n, &Value::int(1))?;
            let adjacent = base::construct(c, &func, vec![nm1, z.clone()], vec![])?;
            slot::set_item(c, &cache, adjacent, d1)?;
        }
    }
    slot::get_item(c, &cache, &f)
}
