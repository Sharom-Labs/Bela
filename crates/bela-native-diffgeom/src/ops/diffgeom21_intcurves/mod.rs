//! Source integral-curve composition over recursive fields and Rust calculus.
use super::{diffgeom21_model as model, diffgeom21_orders as orders};
use crate::bind::Args;
use crate::object::{attr, base, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Arith, Ctx, Result, Value};
use bela_core::{Error, Integer};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

static DIFF: crate::operation_ref::OperationRef = crate::operation_ref::OperationRef::new("diff");
pub static INTCURVE_SERIES: Op = Op::function(
    "intcurve_series",
    "sympy.diffgeom.diffgeom.intcurve_series",
    &[
        pos("vector_field", Ty::Any),
        pos("param", Ty::Any),
        pos("start_point", Ty::Any),
        opt("n", Ty::Any, Lit::Int(6)),
        opt("coord_sys", Ty::Any, Lit::None),
        opt("coeffs", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    intcurve_series,
)
.borrow_objects();
pub static INTCURVE_DIFFEQU: Op = Op::function(
    "intcurve_diffequ",
    "sympy.diffgeom.diffgeom.intcurve_diffequ",
    &[
        pos("vector_field", Ty::Any),
        pos("param", Ty::Any),
        pos("start_point", Ty::Any),
        opt("coord_sys", Ty::Any, Lit::None),
    ],
    Ty::Any,
    intcurve_diffequ,
)
.borrow_objects();

/// PRIVATE_FUNCTIONS: source vector validation before deferred arguments.
fn check(c: &Ctx<'_>, vector: &Value) -> Result<()> {
    let order = orders::call(c, true, vec![vector.clone()])?;
    if c.truthy(&c.host.rich_compare("!=", &order, &Value::int(1))?)?
        || c.truthy(&orders::call(c, false, vec![vector.clone()])?)?
    {
        return Err(
            Error::InvalidArgument("The supplied field was not a vector field.".into()).into(),
        );
    }
    Ok(())
}
/// PRIVATE_FUNCTIONS: dispatch a caller's rcall or the shared native default.
fn rcall(c: &Ctx<'_>, value: Value, arguments: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        attr::call(c, &value, "rcall", arguments)
    } else {
        c.host.call_operation(
            c,
            &super::recursive_call::BASIC_RCALL,
            std::iter::once(value).chain(arguments).collect(),
        )
    }
}
/// PRIVATE_FUNCTIONS: live Matrix binding, native mutable dense construction.
fn matrix(c: &Ctx<'_>, contents: Value) -> Result<Value> {
    base::call_global(
        c,
        model::MODULE,
        "Matrix",
        vec![contents],
        vec![],
        |c, args| {
            Ok(matrix_owner::values::from_arc(std::sync::Arc::new((
                model::matrix_input(c, &args[0])?,
                matrix_owner::MatrixClass::MutableDense,
            ))))
        },
    )
}
/// PRIVATE_FUNCTIONS: actual scalar power protocol, without parsing strings.
fn power(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    if let Some(value) = c.host.binary_object("**", left, right)? {
        return Ok(value);
    }
    if matches!(
        left,
        Value::None | Value::Str(_) | Value::List(_) | Value::Tuple(_) | Value::Dict(_)
    ) {
        return Err(Error::Type(format!(
            "unsupported operand type(s) for ** or pow(): '{}' and '{}'",
            c.host.type_name(left),
            c.host.type_name(right)
        ))
        .into());
    }
    Ok(Value::Expr(
        c.core
            .pow(&model::node(c, left)?, &model::node(c, right)?)?,
    ))
}
fn intcurve_series(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vector = a.value(0);
    check(c, &vector)?;
    let start = a.value(2);
    let system = if c.truthy(&a.value(4))? {
        a.value(4)
    } else {
        attr::get(c, &start, "_coord_sys")?
    };
    let functions = attr::call(c, &system, "coord_functions", vec![])?;
    let mut rows = Vec::new();
    for function in iter::items(c, &functions)? {
        // range(n) is constructed independently for each coordinate function.
        let end = c.host.index_integer(&a.value(3))?;
        let mut i = Integer::from(0);
        let mut terms = Vec::new();
        while i < end {
            c.host.check_runtime_signals()?;
            let exponent = Value::Int(i.clone());
            let parameter_power = power(c, &a.value(1), &exponent)?;
            // Source's reduce starts afresh for every Taylor coefficient.
            let mut iterated = function.clone();
            let mut j = Integer::from(0);
            while j < i {
                iterated = rcall(c, vector.clone(), vec![iterated])?;
                j = j.add(&Integer::from(1));
            }
            let evaluated = rcall(c, iterated, vec![start.clone()])?;
            let numerator = crate::raw_ops::binary(c, Arith::Mul, &parameter_power, &evaluated)?;
            let denominator = base::call_global(
                c,
                model::MODULE,
                "factorial",
                vec![exponent],
                vec![],
                |c, args| {
                    Ok(Value::Expr(c.core.func(
                        bela_core::Func::Factorial,
                        &[model::node(c, &args[0])?],
                    )?))
                },
            )?;
            terms.push(c.host.div(c.core, &numerator, &denominator)?);
            i = i.add(&Integer::from(1));
        }
        rows.push(terms);
    }
    if c.truthy(&a.value(5))? {
        let length = rows.iter().map(Vec::len).min().unwrap_or(0);
        let mut result = Vec::new();
        for index in 0..length {
            result.push(matrix(
                c,
                Value::Tuple(rows.iter().map(|row| row[index].clone()).collect()),
            )?);
        }
        Ok(Value::List(result))
    } else {
        let mut sums = Vec::new();
        for row in rows {
            let mut sum = Value::int(0);
            for term in row {
                sum = crate::raw_ops::binary(c, Arith::Add, &sum, &term)?;
            }
            sums.push(sum);
        }
        matrix(c, Value::List(sums))
    }
}
/// PRIVATE_FUNCTIONS: capture simplify before evaluating its source argument.
fn simplify_capture(c: &Ctx<'_>) -> Result<Option<Value>> {
    if c.host.exports_containers() {
        Ok(Some(c.host.module_value(
            model::MODULE,
            "simplify",
            Value::None,
        )?))
    } else {
        Ok(None)
    }
}
/// PRIVATE_FUNCTIONS: call the captured binding or native Rust simplification.
fn simplify(c: &Ctx<'_>, function: Option<Value>, value: Value) -> Result<Value> {
    if let Some(function) = function {
        bela_core::ext::simplify::for_engine(|| c.host.call_object(&function, vec![value]))
    } else {
        Ok(Value::Expr(
            c.core
                .simplify(&model::node(c, &value)?, Default::default())?,
        ))
    }
}
fn intcurve_diffequ(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vector = a.value(0);
    check(c, &vector)?;
    let start = a.value(2);
    let system = if c.truthy(&a.value(3))? {
        a.value(3)
    } else {
        attr::get(c, &start, "_coord_sys")?
    };
    let dimension = attr::get(c, &attr::get(c, &start, "_coord_sys")?, "dim")?;
    let end = c.host.index_integer(&dimension)?;
    let mut gammas = Vec::new();
    let mut i = Integer::from(0);
    while i < end {
        c.host.check_runtime_signals()?;
        let function = base::call_global(
            c,
            model::MODULE,
            "Function",
            vec![Value::str(&format!("f_{i}"))],
            vec![],
            |c, args| {
                let name = c.host.to_str(&args[0])?;
                Ok(Value::Function(bela_core::raw::FunctionRef::Head(
                    bela_core::function::FunctionHead::undefined(&name, &[])?,
                )))
            },
        )?;
        gammas.push(c.host.call_object(&function, vec![a.value(1)])?);
        i = i.add(&Integer::from(1));
    }
    let arbitrary = model::construct(c, "Point", vec![system.clone(), Value::List(gammas)])?;
    let functions = attr::call(c, &system, "coord_functions", vec![])?;
    let mut equations = Vec::new();
    for function in iter::items(c, &functions)? {
        let simplifier = simplify_capture(c)?;
        let differentiator = if c.host.exports_containers() {
            Some(c.host.module_value(model::MODULE, "diff", Value::None)?)
        } else {
            None
        };
        let at_point = rcall(c, function.clone(), vec![arbitrary.clone()])?;
        let derivative = if let Some(differentiator) = differentiator {
            c.host
                .call_object(&differentiator, vec![at_point, a.value(1)])?
        } else {
            c.host
                .call_operation(c, &DIFF, vec![at_point, a.value(1)])?
        };
        let differentiated = rcall(c, vector.clone(), vec![function])?;
        let along_curve = rcall(c, differentiated, vec![arbitrary.clone()])?;
        let equation = crate::raw_ops::binary(c, Arith::Sub, &derivative, &along_curve)?;
        equations.push(simplify(c, simplifier, equation)?);
    }
    let mut initial = Vec::new();
    // The original coordinate-functions iterable is reused, not reconstructed.
    for function in iter::items(c, &functions)? {
        let simplifier = simplify_capture(c)?;
        let at_point = rcall(c, function.clone(), vec![arbitrary.clone()])?;
        let zero = if c.host.exports_containers() {
            attr::call(c, &at_point, "subs", vec![a.value(1), Value::int(0)])?
        } else {
            c.host.call_operation(
                c,
                &super::basic::SUBS,
                vec![at_point, a.value(1), Value::int(0)],
            )?
        };
        let at_start = rcall(c, function, vec![start.clone()])?;
        let condition = crate::raw_ops::binary(c, Arith::Sub, &zero, &at_start)?;
        initial.push(simplify(c, simplifier, condition)?);
    }
    Ok(Value::Tuple(vec![
        Value::List(equations),
        Value::List(initial),
    ]))
}
crate::register_ops! { INTCURVE_SERIES, INTCURVE_DIFFEQU }
