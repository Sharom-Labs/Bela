use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! { VERIFY_NUMERICALLY, }

pub static VERIFY_NUMERICALLY: Op = Op::function(
    "verify_numerically",
    "sympy.core.random.verify_numerically",
    &[
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        opt("z", Ty::Any, Lit::None),
        opt("tol", Ty::Any, Lit::Float(1.0e-6)),
        opt("a", Ty::Any, Lit::Int(2)),
        opt("b", Ty::Any, Lit::Int(-1)),
        opt("c", Ty::Any, Lit::Int(3)),
        opt("d", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    verify_numerically,
)
.borrow_objects();

pub fn attribute(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(value) = crate::object::value::attribute(c, value, name)?
    {
        return Ok(value);
    }
    c.host.get_attr(value, name)
}

pub fn method(c: &Ctx<'_>, value: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    let result = if !c.host.exports_containers()
        && let Some(value) = crate::object::value::call(c, value, name, args.clone(), vec![])?
    {
        value
    } else {
        let method = attribute(c, value, name)?;
        c.host.call(&method, args)?
    };
    match result {
        Value::Expr(e) if !c.host.exports_containers() => Ok(Value::Expr(c.core.import(&e)?)),
        value => Ok(value),
    }
}

pub fn symbols(c: &Ctx<'_>, f: &Value, g: &Value, z: Value) -> Result<Value> {
    if z.is_none() || c.host.same_object(&z, &Value::None) {
        let f = attribute(c, f, "free_symbols")?;
        let g = attribute(c, g, "free_symbols")?;
        if let Some(value) = c.host.binary_operator("|", &f, &g)? {
            return Ok(value);
        }
        let state = crate::object::set::from_iterable(c, crate::object::set::Flavor::Set, &f)?;
        return crate::object::set::combine(c, &state, "union", &[g]);
    }
    if c.host.instance_of(&z, &Value::Class("Symbol".into()))? {
        return Ok(Value::List(vec![z]));
    }
    Ok(z)
}

pub fn verify_numerically(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = c.host.sympify(c.core, &a.value(0))?;
    let g = c.host.sympify(c.core, &a.value(1))?;
    let z = symbols(c, &f, &g, a.value(2))?;
    let it = c.host.iterator(&z)?;
    let mut values = Vec::new();
    while c.host.next_item(&it)?.is_some() {
        values.push(c.host.call_operation(
            c,
            &super::core_random4::COMPLEX,
            (4..8).map(|i| a.value(i)).collect(),
        )?);
    }
    let it = c.host.iterator(&z)?;
    let mut values = values.into_iter();
    let mut replacements = Vec::new();
    while let Some(symbol) = c.host.next_item(&it)? {
        let Some(value) = values.next() else { break };
        replacements.push(Value::Tuple(vec![symbol, value]));
    }
    let replacements = Value::List(replacements);
    let f = method(c, &f, "subs", vec![replacements.clone()])?;
    let f = method(c, &f, "n", vec![])?;
    let g = method(c, &g, "subs", vec![replacements])?;
    let g = method(c, &g, "n", vec![])?;
    c.host
        .call_operation(c, &super::core_helpers4::H13, vec![f, g, a.value(3)])
}
