//! A power-expansion optimization with portable lexical query/value functions.
use crate::object::{attr, base, callable};
use crate::op::{Lit, Op, Ty, kwonly, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Node};

pub static CREATE_EXPAND_POW_OPTIMIZATION: Op = Op::function(
    "create_expand_pow_optimization",
    "sympy.codegen.rewriting.create_expand_pow_optimization",
    &[
        pos("limit", Ty::Any),
        kwonly(
            "base_req",
            Ty::Any,
            Lit::Captured("sympy.codegen.rewriting", "_default_expand_pow_base_req"),
        ),
    ],
    Ty::Any,
    create,
)
.borrow_objects();

fn local(op: &'static Op, captures: Value, names: &'static [&'static str]) -> Value {
    callable::function(callable::Function {
        op,
        captures,
        capture_names: names,
        defaults: vec![],
        name: "<lambda>",
        qualname: "create_expand_pow_optimization.<locals>.<lambda>",
        module: "sympy.codegen.rewriting",
    })
}
fn create(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let query = local(
        &QUERY,
        Value::Tuple(vec![a.value(1), a.value(0)]),
        &["base_req", "limit"],
    );
    let value = local(&EXPAND, Value::Tuple(vec![]), &[]);
    let class = base::global_value(
        c,
        "sympy.codegen.rewriting",
        "ReplaceOptim",
        Value::ClassIdentity(super::codegen_optim::REPLACE_OPTIM.identity()),
    )?;
    base::construct(c, &class, vec![query, value], vec![])
}

// Each local function is a real shared callable with its own captured values;
// neither the receiver nor its query is replaced by an expression snapshot.
pub static QUERY: Op = Op::function(
    "_ExpandPow.query",
    "sympy_bela._probes.expand_pow_query",
    &[pos("_captures", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    query,
)
.borrow_objects();
fn absolute(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if let Some(expression) = value.to_expr() {
        return Ok(Value::Expr(
            c.core.func(bela_core::Func::Abs, &[expression])?,
        ));
    }
    c.host.call_function("builtins", "abs", vec![value], vec![])
}
fn query(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let captures = super::fact_kb9::unpack(c, &a.value(0), 2)?;
    let e = a.value(1);
    let pow = attr::get(c, &e, "is_Pow")?;
    if !c.host.truthy(&pow)? {
        return Ok(pow);
    }
    let base = attr::get(c, &e, "base")?;
    let requirement = if matches!(&captures[0], Value::Builtin("_default_expand_pow_base_req")) {
        // The source's lowercase alias is not an object-model attribute in
        // a runtime-free context; all Symbol variants share this core node.
        let expression: bela_core::Expr = c.convert(&base)?;
        Value::Bool(matches!(expression.node(), Node::Symbol(_)))
    } else {
        c.host
            .call_kw_preserving(&captures[0], vec![base], vec![])?
    };
    if !c.host.truthy(&requirement)? {
        return Ok(requirement);
    }
    let exponent = attr::get(c, &e, "exp")?;
    let integer = attr::get(c, &exponent, "is_Integer")?;
    if !c.host.truthy(&integer)? {
        return Ok(integer);
    }
    let magnitude = absolute(c, exponent)?;
    c.host.rich_compare("<=", &magnitude, &captures[1])
}

pub static EXPAND: Op = Op::function(
    "_ExpandPow.value",
    "sympy_bela._probes.expand_pow_value",
    &[pos("_captures", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    expand,
)
.borrow_objects();
fn expand(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let original = a.value(1);
    let exponent = attr::get(c, &original, "exp")?;
    let positive = c.host.rich_compare(">", &exponent, &Value::Int(0.into()))?;
    c.host.truthy(&positive)?;
    let p: bela_core::Expr = c.convert(&original)?;
    if let Node::Pow([_, power]) = p.node() {
        if !matches!(power.as_number(), Some(bela_core::Number::Integer(_))) {
            let magnitude = absolute(c, exponent)?;
            return Err(Error::Type(format!(
                "can't multiply sequence by non-int of type '{}'",
                c.host.type_name(&magnitude)
            ))
            .into());
        }
        return Ok(Value::Expr(
            bela_codegen::rewriting::expand_pow_value(c.core, &p)?,
        ));
    }
    Err(Error::Type("power expansion requires a power".into()).into())
}

crate::register_ops! { CREATE_EXPAND_POW_OPTIMIZATION, QUERY, EXPAND, }
