//! Maxima's thin expression adapters, scaffolded with `just new-op --class`.
use crate::object::{attr, base, class::ClassSpec};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
pub const MODULE: &str = "sympy.parsing.maxima";

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.parsing.maxima.MaximaHelpers",
    name: "MaximaHelpers",
    module: MODULE,
    properties: &[],
    methods: &[&EXPAND, &FLOAT, &TRIGEXPAND, &SUM, &PRODUCT, &CSC, &SEC],
};
crate::register_classes! { CLASS, }
crate::register_ops! { EXPAND, FLOAT, TRIGEXPAND, SUM, PRODUCT, CSC, SEC, }

// These are ordinary functions in the source class, NOT staticmethods.
// Unbound receivers are deliberately unrestricted: source calls their slots.
macro_rules! unary {
    ($id:ident, $name:literal, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("MaximaHelpers.", $name),
            concat!("sympy.parsing.maxima.MaximaHelpers.", $name),
            "MaximaHelpers",
            &[pos("expr", Ty::Any)],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
unary!(EXPAND, "maxima_expand", |c, a| attr::call(
    c,
    &a.value(0),
    "expand",
    vec![]
));
unary!(FLOAT, "maxima_float", |c, a| attr::call(
    c,
    &a.value(0),
    "evalf",
    vec![]
));
unary!(TRIGEXPAND, "maxima_trigexpand", |c, a| attr::call_kw(
    c,
    &a.value(0),
    "expand",
    vec![],
    vec![("trig".into(), Value::Bool(true))]
));
unary!(CSC, "maxima_csc", |c, a| reciprocal(c, "sin", a.value(0)));
unary!(SEC, "maxima_sec", |c, a| reciprocal(c, "cos", a.value(0)));
pub fn reciprocal(c: &Ctx<'_>, function: &'static str, expr: Value) -> Result<Value> {
    let canonical = Value::Class(function.into());
    let callee = base::global_value(c, MODULE, function, canonical.clone())?;
    // The intrinsic sin/cos evaluators first read arg.is_Number. None is
    // sympified to itself, not rejected by strict expression conversion.
    // Preserve that scalar error here, but never prevalidate a rebound helper.
    if c.host.same_object(&expr, &Value::None) && c.host.same_object(&callee, &canonical) {
        attr::get(c, &expr, "is_Number")?;
    }
    let result = if c.host.exports_containers() {
        c.host.call_kw_preserving(&callee, vec![expr], vec![])?
    } else {
        c.call_value(&callee, vec![expr])?
    };
    if let Some(value) = c.host.binary_operator("/", &Value::int(1), &result)? {
        return Ok(value);
    }
    Ok(Value::Expr(
        c.core.div(&c.core.one(), &c.sympify_expr(&result)?)?,
    ))
}
macro_rules! limits {
    ($id:ident, $name:literal, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("MaximaHelpers.", $name),
            concat!("sympy.parsing.maxima.MaximaHelpers.", $name),
            "MaximaHelpers",
            &[
                pos("a1", Ty::Any),
                pos("a2", Ty::Any),
                pos("a3", Ty::Any),
                pos("a4", Ty::Any),
            ],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
pub fn arguments(a: &Args) -> Vec<Value> {
    vec![
        a.value(0),
        Value::Tuple(vec![a.value(1), a.value(2), a.value(3)]),
    ]
}
limits!(SUM, "maxima_sum", |c, a| {
    let sum = base::call_global(c, MODULE, "Sum", arguments(a), vec![], |c, args| {
        let body = c.sympify_expr(&args[0])?;
        let limit = c.sympify_expr(&args[1])?;
        Ok(Value::Expr(c.core.limits_new(
            bela_core::Compound::Sum,
            &body,
            &[limit],
            1,
        )?))
    })?;
    attr::call(c, &sum, "doit", vec![])
});
limits!(PRODUCT, "maxima_product", |c, a| {
    base::call_helper(c, MODULE, "product", arguments(a), |c, args| {
        let op = &super::concrete::PRODUCT;
        op.run(c, &crate::bind::<String>(op, args, vec![])?)
    })
});
