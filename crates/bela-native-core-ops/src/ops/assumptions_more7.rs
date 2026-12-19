//! Assumption helpers retain raw fact values (identity, not truth coercion).
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Lit, Ty, opt, pos, varkw},
};
use bela_core::{Error, Node, assume::Fact};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

fn none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}
fn sympify(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if none(c, value) {
        return Ok(Value::None);
    }
    if let Value::List(items) = value {
        return Ok(Value::List(
            items.iter().map(|v| sympify(c, v)).collect::<Result<_>>()?,
        ));
    }
    if matrix_owner::get(&(value)).is_some_and(|m| {
        matches!(
            m.1,
            matrix_owner::MatrixClass::MutableDense | matrix_owner::MatrixClass::MutableSparse
        )
    }) || matches!(value, Value::Shared(o) if o.typed::<bela_core::matrix_data::MatrixStorage>().is_some())
    {
        return Ok(value.clone());
    }
    c.host.sympify(c.core, value)
}
pub fn fact(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    let attribute = format!("is_{name}");
    if c.host.native_attributes(value, &[&attribute]) {
        // Mutable matrices are not Basic expressions. These class flags still
        // exist on MatrixBase even though its other assumption facts do not.
        if matrix_owner::get(&(value)).is_some()
            || matches!(value, Value::Shared(o) if o.typed::<bela_core::matrix_data::MatrixStorage>().is_some())
        {
            match name {
                "commutative" => return Ok(Value::Bool(false)),
                "Matrix" => return Ok(Value::Bool(true)),
                _ => {}
            }
        }
        if let Value::Expr(e) = value {
            if let Some(fact) = Fact::from_name(name) {
                return Ok(bela_core::assume::ask(e, fact).map_or(Value::None, Value::Bool));
            }
            if name == "number" {
                return Ok(Value::Bool(bela_core::assume::is_number(e)));
            }
            // Basic's type flags are ordinary attributes, not assumption facts.
            const FLAGS: &[&str] = &[
                "Atom",
                "Symbol",
                "symbol",
                "Indexed",
                "Dummy",
                "Wild",
                "Function",
                "Add",
                "Mul",
                "Pow",
                "Number",
                "Float",
                "Rational",
                "Integer",
                "NumberSymbol",
                "Order",
                "Derivative",
                "Piecewise",
                "Poly",
                "AlgebraicNumber",
                "Relational",
                "Equality",
                "Boolean",
                "Not",
                "Matrix",
                "Vector",
                "Point",
                "MatAdd",
                "MatMul",
            ];
            if FLAGS.contains(&name) {
                let mro = bela_printing::mro::mro(e);
                return Ok(Value::Bool(match name {
                    "symbol" => mro.contains(&"Symbol"),
                    "Atom" => mro.contains(&"Atom") || mro.contains(&"BooleanAtom"),
                    "Boolean" => mro.contains(&"BooleanAtom") || mro.contains(&"BooleanFunction"),
                    "Matrix" => mro.contains(&"MatrixBase") || mro.contains(&"MatrixExpr"),
                    _ => mro.contains(&name),
                }));
            }
        }
    }
    Ok(c.host
        .optional_attribute(value, &attribute)?
        .unwrap_or(Value::None))
}
fn failed(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expression = sympify(c, &a.value(0))?;
    let mut result = Vec::new();
    for (name, expected) in &a.varkw {
        let actual = fact(c, &expression, name)?;
        if !c.host.same_object(&actual, expected) {
            result.push((Value::str(name), actual));
        }
    }
    Ok(Value::Dict(result))
}
fn against(c: &Ctx<'_>, input: &Value) -> Result<Vec<(Value, Value)>> {
    let expression = sympify(c, input)?;
    if c.host
        .instance_of(&expression, &Value::Class("Symbol".into()))?
    {
        if c.host.native_attributes(&expression, &["assumptions0"]) {
            if let Value::Expr(e) = &expression {
                if let Node::Symbol(s) = e.node() {
                    let mut fields: Vec<_> = s
                        .assumptions()
                        .iter()
                        .map(|(f, v)| (f.name().to_string(), *v))
                        .collect();
                    if !s.custom_assumptions().is_empty() {
                        fields.extend(
                            s.custom_assumptions()
                                .iter()
                                .map(|(k, v)| (k.to_string(), *v)),
                        );
                        fields.sort();
                    }
                    return Ok(fields
                        .into_iter()
                        .map(|(k, v)| (Value::str(&k), Value::Bool(v)))
                        .collect());
                }
            }
        }
        let fields = c.host.borrow_attr(&expression, "assumptions0")?;
        return match c.items(&fields)? {
            Some(crate::context::Items::Mapping(items)) => Ok(items),
            _ => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'items'",
                c.host.type_name(&fields)
            ))
            .into()),
        };
    }
    let defaults = Value::FrozenSet(Fact::ALL.iter().map(|f| Value::str(f.name())).collect());
    let names = c
        .host
        .module_value("sympy.core.assumptions", "_assume_defined", defaults)?;
    let iterator = c.host.iterator(&names)?;
    let mut fields = Vec::new();
    while let Some(name) = c.host.next_object(&iterator)? {
        let text = c
            .string_value(&name)
            .ok_or_else(|| Error::Type("assumption names must be strings".into()))?;
        let value = fact(c, &expression, &text)?;
        if !none(c, &value) {
            fields.push((name, value));
        }
    }
    Ok(fields)
}
fn check(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Source sympifies expr before checking the mutually exclusive arguments.
    let expression = sympify(c, &a.value(0))?;
    let fields = if !none(c, &a.value(1)) {
        if !a.varkw.is_empty() {
            return Err(Error::InvalidArgument(
                "Expecting `against` or `assume`, not both.".into(),
            )
            .into());
        }
        against(c, &a.value(1))?
    } else {
        a.varkw
            .iter()
            .map(|(k, v)| (Value::str(k), v.clone()))
            .collect()
    };
    let mut known = true;
    for (name, expected) in fields {
        if none(c, &expected) {
            continue;
        }
        let name = c
            .string_value(&name)
            .ok_or_else(|| Error::Type("assumption names must be strings".into()))?;
        let actual = fact(c, &expression, &name)?;
        if none(c, &actual) {
            known = false;
        } else if c.truthy(&c.host.rich_compare("!=", &expected, &actual)?)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(if known {
        Value::Bool(true)
    } else {
        Value::None
    })
}
fn property(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut operand = a.value(0);
    // %s unwraps builtin tuples, including subclasses, without __iter__.
    if c.host.is_tuple(&operand)? {
        let fields = c.host.tuple_items(&operand)?;
        operand = match fields.len() {
            1 => fields[0].clone(),
            0 => return Err(Error::Type("not enough arguments for format string".into()).into()),
            _ => {
                return Err(Error::Type(
                    "not all arguments converted during string formatting".into(),
                )
                .into());
            }
        };
    }
    Ok(Value::str(&format!("is_{}", c.host.to_str(&operand)?)))
}
pub static FAILING: Op = Op::function(
    "failing_assumptions",
    "sympy.core.assumptions.failing_assumptions",
    &[pos("expr", Ty::Any), varkw("assumptions")],
    Ty::Any,
    failed,
)
.borrow_objects();
pub static CHECK: Op = Op::function(
    "check_assumptions",
    "sympy.core.assumptions.check_assumptions",
    &[
        pos("expr", Ty::Any),
        opt("against", Ty::Any, Lit::None),
        varkw("assume"),
    ],
    Ty::Any,
    check,
)
.borrow_objects();
pub static AS_PROPERTY: Op = Op::function(
    "as_property",
    "sympy.core.assumptions.as_property",
    &[pos("fact", Ty::Any)],
    Ty::Any,
    property,
)
.borrow_objects();
