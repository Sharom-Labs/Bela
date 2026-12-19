#![allow(clippy::unnecessary_wraps)]
//! Shared-table operations of `sympy.printing.precedence` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_core::display::precedence as prec;
use bela_core::{Compound, Error, Node, Number};

/// `precedence(item)`
pub static PRECEDENCE: Op = Op::function(
    "precedence",
    "sympy.printing.precedence.precedence",
    &[pos("item", Ty::Any)],
    Ty::Any,
    precedence,
);

fn precedence(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    precedence_value(c, &a.value(0))
}

/// `precedence_traditional(item)`
pub static PRECEDENCE_TRADITIONAL: Op = Op::function(
    "precedence_traditional",
    "sympy.printing.precedence.precedence_traditional",
    &[pos("item", Ty::Any)],
    Ty::Any,
    precedence_traditional,
);

fn precedence_traditional(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    traditional_value(c, &a.value(0))
}

/// `precedence_Integer(item)`
pub static PRECEDENCE_INTEGER: Op = Op::function(
    "precedence_Integer",
    "sympy.printing.precedence.precedence_Integer",
    &[pos("item", Ty::Any)],
    Ty::Any,
    precedence_integer,
);

fn precedence_integer(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    signed_value(c, &a.value(0), false, "Atom")
}

/// `precedence_Mul(item)`
pub static PRECEDENCE_MUL: Op = Op::function(
    "precedence_Mul",
    "sympy.printing.precedence.precedence_Mul",
    &[pos("item", Ty::Any)],
    Ty::Any,
    precedence_mul,
);

fn precedence_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    mul_value(c, &a.value(0))
}

/// `precedence_Rational(item)`
pub static PRECEDENCE_RATIONAL: Op = Op::function(
    "precedence_Rational",
    "sympy.printing.precedence.precedence_Rational",
    &[pos("item", Ty::Any)],
    Ty::Any,
    precedence_rational,
);

fn precedence_rational(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    signed_value(c, &a.value(0), false, "Mul")
}

/// `precedence_Float(item)`
pub static PRECEDENCE_FLOAT: Op = Op::function(
    "precedence_Float",
    "sympy.printing.precedence.precedence_Float",
    &[pos("item", Ty::Any)],
    Ty::Any,
    precedence_float,
);

fn precedence_float(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    signed_value(c, &a.value(0), true, "Atom")
}

/// `precedence_PolyElement(item)`
pub static PRECEDENCE_POLYELEMENT: Op = Op::function(
    "precedence_PolyElement",
    "sympy.printing.precedence.precedence_PolyElement",
    &[pos("item", Ty::Any)],
    Ty::Any,
    precedence_polyelement,
);

fn precedence_polyelement(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    poly_value(c, &a.value(0))
}

/// `precedence_FracElement(item)`
pub static PRECEDENCE_FRACELEMENT: Op = Op::function(
    "precedence_FracElement",
    "sympy.printing.precedence.precedence_FracElement",
    &[pos("item", Ty::Any)],
    Ty::Any,
    precedence_fracelement,
);

fn precedence_fracelement(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    frac_value(c, &a.value(0))
}

/// `precedence_UnevaluatedExpr(item)`
pub static PRECEDENCE_UNEVALUATEDEXPR: Op = Op::function(
    "precedence_UnevaluatedExpr",
    "sympy.printing.precedence.precedence_UnevaluatedExpr",
    &[pos("item", Ty::Any)],
    Ty::Any,
    precedence_unevaluatedexpr,
);

fn precedence_unevaluatedexpr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    held_value(c, &a.value(0))
}

/// `split_super_sub(text)`
pub static SPLIT_SUPER_SUB: Op = Op::function(
    "split_super_sub",
    "sympy.printing.conventions.split_super_sub",
    &[pos("text", Ty::Any)],
    Ty::Any,
    split_super_sub,
)
.borrow_objects();

fn split_super_sub(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    if !c.host.truthy(&value)? {
        return Ok(Value::Tuple(vec![
            value,
            Value::List(vec![]),
            Value::List(vec![]),
        ]));
    }
    let text = if let Some(text) = c.string_value(&value) {
        text
    } else {
        c.host.len_object(&value)?;
        crate::object::attr::get(c, &value, "find")?;
        c.host.call_method_preserving(
            &value,
            "find",
            vec![Value::str("^"), Value::int(1)],
            vec![],
        )?;
        return Err(Error::Type("expected string or bytes-like object".into()).into());
    };
    let (name, supers, subs) = bela_printing::conventions::split_super_sub(&text);
    Ok(Value::Tuple(vec![
        Value::str(&name),
        Value::List(supers.iter().map(|text| Value::str(text)).collect()),
        Value::List(subs.iter().map(|text| Value::str(text)).collect()),
    ]))
}

/// `requires_partial(expr)`
pub static REQUIRES_PARTIAL: Op = Op::function(
    "requires_partial",
    "sympy.printing.conventions.requires_partial",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    requires_partial,
);

fn requires_partial(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    partial_value(c, &a.value(0)).map(Value::Bool)
}

crate::register_ops! {
    PRECEDENCE,
    PRECEDENCE_TRADITIONAL,
    PRECEDENCE_INTEGER,
    PRECEDENCE_MUL,
    PRECEDENCE_RATIONAL,
    PRECEDENCE_FLOAT,
    PRECEDENCE_POLYELEMENT,
    PRECEDENCE_FRACELEMENT,
    PRECEDENCE_UNEVALUATEDEXPR,
    SPLIT_SUPER_SUB,
    REQUIRES_PARTIAL,
}

// Mechanical expression-field projections. Runtime descriptors are consulted
// first; only engine-owned nodes have a native fallback.
fn owner(c: &Ctx<'_>, item: &Value) -> Result<Value> {
    if element_layout(c, item)?.is_some() {
        return Ok(item.clone());
    }
    let item = super::polys::sparse_element_general14::source_owner(c, item.clone())?;
    super::polys::fraction_views60::source_owner(c, item)
}
fn attr(c: &Ctx<'_>, item: &Value, name: &str) -> Result<Value> {
    let owned = owner(c, item)?;
    let missing = match crate::object::attr::get(c, &owned, name) {
        Ok(value) => return Ok(value),
        Err(error) if c.host.is_attribute_error(&error) => error,
        Err(error) => return Err(error),
    };
    // Native mathematical containers expose the free-symbol field of their
    // immutable expression snapshot, without changing the retained owner.
    if !c.host.exports_containers()
        && name == "free_symbols"
        && ((matrix_owner::get(item).is_some()
            || bela_native_tensor_support::ARRAY.get(item).is_some())
            || matches!(item, Value::Shared(object) if bela_native_matrix_support::storage::matrix(object)?.is_some()))
    {
        let expression = c.convert(item)?;
        return Ok(Value::Set(
            c.core
                .free_symbols(&expression)
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ));
    }
    // A runtime field has already run its real descriptor; never manufacture
    // a replacement for an AttributeError raised by that caller policy.
    if !c.host.exports_containers()
        && let Value::Expr(e) = item
    {
        match name {
            "args" => {
                return Ok(Value::Tuple(
                    bela_core::order::sympy_args(e)
                        .into_iter()
                        .map(Value::Expr)
                        .collect(),
                ));
            }
            "expr" if matches!(e.node(), Node::Compound(Compound::Derivative, _)) => {
                return Ok(Value::Expr(e.args()[0].clone()));
            }
            "free_symbols" => {
                return Ok(Value::Set(
                    c.core
                        .free_symbols(e)
                        .into_iter()
                        .map(Value::Expr)
                        .collect(),
                ));
            }
            "is_integer" => {
                return Ok(bela_core::assume::facts(e)
                    .integer()
                    .map_or(Value::None, Value::Bool));
            }
            "p" => match e.as_number() {
                Some(Number::Integer(n)) => return Ok(Value::Expr(c.core.integer(n.clone()))),
                Some(Number::Rational(n)) => {
                    return Ok(Value::Expr(c.core.integer(n.numer().clone())));
                }
                _ => (),
            },
            "precedence" => {
                let rank = match e.node() {
                    Node::Apply(head, _) => head.def().and_then(|def| def.precedence()),
                    Node::Opaque(head, _) => head.spec().precedence,
                    _ => None,
                };
                if let Some(rank) = rank {
                    return Ok(Value::int(rank as i64));
                }
            }
            _ => (),
        }
    }
    Err(missing)
}
fn optional(c: &Ctx<'_>, item: &Value, name: &str) -> Result<Option<Value>> {
    match attr(c, item, name) {
        Ok(v) => Ok(Some(v)),
        Err(error) if c.host.is_attribute_error(&error) => Ok(None),
        Err(e) => Err(e),
    }
}
fn table(c: &Ctx<'_>, name: &str) -> Result<Value> {
    c.host
        .module_value("sympy.printing.precedence", name, Value::None)
}
fn lookup(c: &Ctx<'_>, table: &str, key: &str, native: Option<u32>) -> Result<Option<Value>> {
    let mapping = self::table(c, table)?;
    if mapping.is_none() {
        return Ok(native.map(|v| Value::int(v as i64)));
    }
    let key = Value::str(key);
    if c.host.contains_object(&mapping, &key)? {
        c.host.item_object(c, &mapping, &key).map(Some)
    } else {
        Ok(None)
    }
}
fn rank(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let mapping = table(c, "PRECEDENCE")?;
    if !mapping.is_none() {
        return c.host.item_object(c, &mapping, &Value::str(name));
    }
    prec::named(name)
        .map(|rank| Value::int(rank as i64))
        .ok_or_else(|| Error::Key(name.into()).into())
}
fn mro(c: &Ctx<'_>, item: &Value) -> Result<Vec<String>> {
    if !c.host.exports_containers()
        && let Some(element) = element_layout(c, item)?
    {
        return c.host.type_mro_names(&Value::Elem(element));
    }
    c.host.type_mro_names(item)
}
pub(crate) fn precedence_value(c: &Ctx<'_>, item: &Value) -> Result<Value> {
    let owned = owner(c, item)?;
    let item = &owned;
    // hasattr followed by an ordinary read, including a descriptor's second call.
    if optional(c, item, "precedence")?.is_some() {
        return attr(c, item, "precedence");
    }
    if !c.host.is_type(item) {
        for name in mro(c, item)? {
            let functions = table(c, "PRECEDENCE_FUNCTIONS")?;
            if !functions.is_none() {
                let key = Value::str(&name);
                if c.host.contains_object(&functions, &key)? {
                    let function = c.host.item_object(c, &functions, &key)?;
                    return c
                        .host
                        .call_kw_preserving(&function, vec![item.clone()], vec![]);
                }
            } else if prec::PRECEDENCE_FUNCTIONS.contains(&name.as_str()) {
                return function_value(c, &name, item);
            }
            if let Some(value) = lookup(c, "PRECEDENCE_VALUES", &name, prec::by_class(&name))? {
                return Ok(value);
            }
        }
    }
    rank(c, "Atom")
}
fn traditional_value(c: &Ctx<'_>, item: &Value) -> Result<Value> {
    let owned = owner(c, item)?;
    let item = &owned;
    if c.host
        .instance_of(item, &Value::Class("UnevaluatedExpr".into()))?
    {
        let args = crate::context::readers::list(c, &attr(c, item, "args")?)?;
        return traditional_value(
            c,
            args.first()
                .ok_or_else(|| crate::context::readers::index_error("tuple index out of range"))?,
        );
    }
    let name = if !c.host.exports_containers()
        && let Some(element) = element_layout(c, item)?
    {
        c.host.instance_class_name(&Value::Elem(element))?
    } else {
        c.host.instance_class_name(item)?
    };
    if let Some(v) = lookup(c, "PRECEDENCE_TRADITIONAL", &name, prec::traditional(&name))? {
        Ok(v)
    } else {
        precedence_value(c, item)
    }
}
fn signed_value(c: &Ctx<'_>, item: &Value, float: bool, positive: &str) -> Result<Value> {
    let value = if float {
        item.clone()
    } else {
        attr(c, item, "p")?
    };
    rank(
        c,
        if c.host.compare("<", &value, &Value::int(0))? {
            "Add"
        } else {
            positive
        },
    )
}
fn mul_value(c: &Ctx<'_>, item: &Value) -> Result<Value> {
    for arg in crate::context::readers::list(c, &attr(c, item, "args")?)? {
        // Preserve the reviewed held-expression sign/grouping correction
        // (#29400): a minus outside an opaque held child is multiplication,
        // not an additive minus that a printer may move inside the child.
        if c.host
            .instance_of(&arg, &Value::Class("UnevaluatedExpr".into()))?
        {
            return rank(c, "Mul");
        }
        if optional(c, &arg, "precedence")?.is_some()
            && c.host.instance_of(&arg, &Value::Class("Function".into()))?
        {
            let p = attr(c, &arg, "precedence")?;
            if c.host.compare("<", &p, &rank(c, "Mul")?)? {
                return rank(c, "Mul");
            }
        }
    }
    let minus = if let Value::Expr(e) = item
        && !c.host.overrides(item, "could_extract_minus_sign")
    {
        c.core.has_minus_sign(e)?
    } else {
        c.host.truthy(&c.host.call_method_preserving(
            item,
            "could_extract_minus_sign",
            vec![],
            vec![],
        )?)?
    };
    rank(c, if minus { "Add" } else { "Mul" })
}
fn poly_value(c: &Ctx<'_>, item: &Value) -> Result<Value> {
    if let Some((generator, ground, term, coefficient)) = polynomial_layout(c, item)? {
        if generator {
            return rank(c, "Atom");
        }
        if ground {
            return precedence_value(c, &coefficient);
        }
        return rank(c, if term { "Mul" } else { "Add" });
    }
    let owned = owner(c, item)?;
    let item = &owned;
    if c.host.truthy(&attr(c, item, "is_generator")?)? {
        rank(c, "Atom")
    } else if c.host.truthy(&attr(c, item, "is_ground")?)? {
        precedence_value(
            c,
            &c.host
                .call_method_preserving(item, "coeff", vec![Value::int(1)], vec![])?,
        )
    } else {
        rank(
            c,
            if c.host.truthy(&attr(c, item, "is_term")?)? {
                "Mul"
            } else {
                "Add"
            },
        )
    }
}
fn frac_value(c: &Ctx<'_>, item: &Value) -> Result<Value> {
    if let Some(element) = element_layout(c, item)?
        && (!c.host.exports_containers() || c.host.native_attributes(item, &["numer", "denom"]))
    {
        use bela_polys::domain::{Coef, Dom};
        let parts = match &element.coef {
            Coef::Frac(fraction) => Some((
                fraction.denom.is_one(),
                Value::element(
                    &Dom::Poly(fraction.ring.clone()),
                    Coef::Poly(std::sync::Arc::new(fraction.numer.clone())),
                ),
                Value::element(
                    &Dom::Poly(fraction.ring.clone()),
                    Coef::Poly(std::sync::Arc::new(fraction.denom.clone())),
                ),
            )),
            Coef::BigFrac(fraction) => Some((
                fraction.denom.is_one(),
                Value::element(
                    &Dom::Poly(fraction.ring.clone()),
                    Coef::BigPoly(std::sync::Arc::new(fraction.numer.clone())),
                ),
                Value::element(
                    &Dom::Poly(fraction.ring.clone()),
                    Coef::BigPoly(std::sync::Arc::new(fraction.denom.clone())),
                ),
            )),
            _ => None,
        };
        if let Some((one, numerator, denominator)) = parts
            && (!c.host.exports_containers() || c.host.native_attributes(&denominator, &["__eq__"]))
        {
            return if one {
                poly_value(c, &numerator)
            } else {
                rank(c, "Mul")
            };
        }
    }
    if c.truthy(&crate::object::compare::rich_equal(
        c,
        &attr(c, item, "denom")?,
        &Value::int(1),
    )?)? {
        poly_value(c, &attr(c, item, "numer")?)
    } else {
        rank(c, "Mul")
    }
}
fn held_value(c: &Ctx<'_>, item: &Value) -> Result<Value> {
    let args = crate::context::readers::list(c, &attr(c, item, "args")?)?;
    let first = args
        .first()
        .ok_or_else(|| crate::context::readers::index_error("tuple index out of range"))?;
    let value = precedence_value(c, first)?;
    if let Some(result) = c.host.binary_operator("-", &value, &Value::Float(0.5))? {
        return Ok(result);
    }
    if matches!(value, Value::Int(_) | Value::Bool(_) | Value::Float(_)) {
        return Ok(Value::Float(
            crate::context::native_float(&value).unwrap() - 0.5,
        ));
    }
    let (left, right) = (c.convert(&value)?, c.convert(&Value::Float(0.5))?);
    Ok(Value::Expr(c.core.sub(&left, &right)?))
}
fn function_value(c: &Ctx<'_>, name: &str, item: &Value) -> Result<Value> {
    match name {
        "Integer" => signed_value(c, item, false, "Atom"),
        "Rational" => signed_value(c, item, false, "Mul"),
        "Float" => signed_value(c, item, true, "Atom"),
        "Mul" => mul_value(c, item),
        "PolyElement" => poly_value(c, item),
        "FracElement" => frac_value(c, item),
        "UnevaluatedExpr" => held_value(c, item),
        _ => Err(Error::Key(name.into()).into()),
    }
}
fn partial_value(c: &Ctx<'_>, item: &Value) -> Result<bool> {
    if c.host
        .instance_of(item, &Value::Class("Derivative".into()))?
    {
        return partial_value(c, &attr(c, item, "expr")?);
    }
    let free = attr(c, item, "free_symbols")?;
    let iterable_class = c
        .host
        .module_value("collections.abc", "Iterable", Value::None)?;
    let iterable = if iterable_class.is_none() {
        matches!(
            free,
            Value::List(_)
                | Value::Tuple(_)
                | Value::Set(_)
                | Value::FrozenSet(_)
                | Value::Dict(_)
                | Value::Str(_)
        ) || c.host.type_mro_names(&free)?.iter().any(|name| {
            matches!(
                name.as_str(),
                "set" | "frozenset" | "list" | "tuple" | "dict" | "str"
            )
        })
    } else {
        c.host.instance_of(&free, &iterable_class)?
    };
    if !iterable {
        let variables = crate::context::readers::list(c, &attr(c, item, "variables")?)?;
        let mut unique = Vec::new();
        for value in variables {
            let hash = if c.host.exports_containers() {
                c.host.hash_value(&value)?
            } else {
                crate::object::key::hash(&value)?
            };
            let mut found = false;
            for (previous_hash, previous) in &unique {
                if hash == *previous_hash
                    && (c.host.same_object(previous, &value) || c.host.eq(previous, &value)?)
                {
                    found = true;
                    break;
                }
            }
            if !found {
                unique.push((hash, value));
            }
        }
        return Ok(unique.len() > 1);
    }
    let free = attr(c, item, "free_symbols")?;
    let iterator = c.host.iterator(&free)?;
    let mut count = 0;
    while let Some(symbol) = c.host.next_item(&iterator)? {
        if !c.host.truthy(&attr(c, &symbol, "is_integer")?)? {
            count += 1;
        }
    }
    Ok(count > 1)
}

/// Existing sparse-element transport is a mathematical leaf, not a source
/// instance dictionary. Read its established Rust polynomial primitives only
/// when runtime descriptor metadata confirms the native layout is unchanged.
/// Both adapters take this same default path; caller fields use the protocol.
fn polynomial_layout(c: &Ctx<'_>, item: &Value) -> Result<Option<(bool, bool, bool, Value)>> {
    let Some(element) = element_layout(c, item)? else {
        return Ok(None);
    };
    if c.host.exports_containers()
        && !c
            .host
            .native_attributes(item, &["is_generator", "is_ground", "is_term", "coeff"])
    {
        return Ok(None);
    }
    use bela_polys::domain::Coef;
    Ok(match &element.coef {
        Coef::Poly(polynomial) => Some((
            polynomial.is_generator(),
            polynomial.is_ground(),
            polynomial.terms.len() <= 1,
            Value::element(&polynomial.ring.dom, polynomial.constant()),
        )),
        Coef::BigPoly(polynomial) => Some((
            polynomial.is_generator(),
            polynomial.is_ground(),
            polynomial.terms.len() <= 1,
            Value::element(&polynomial.ring.dom, polynomial.constant()),
        )),
        _ => None,
    })
}

/// Snapshot the two existing element transport layouts, never a caller-owned
/// source dictionary or a synthetic object-model profile.
fn element_layout(
    c: &Ctx<'_>,
    item: &Value,
) -> Result<Option<std::sync::Arc<crate::value::Element>>> {
    if let Some(element) = bela_native_poly_values::models::transport::elem(&(item)) {
        return Ok(Some(element.clone()));
    }
    if let Value::Shared(parent) = item
        && crate::object::instance::of(item).is_none()
        && let Some((dom, coef)) = crate::elements::element_of(c, item)?
    {
        return Ok(Some(std::sync::Arc::new(crate::value::Element {
            rational_source: Default::default(),
            parent: Some(parent.clone()),
            dom,
            coef,
        })));
    }
    Ok(None)
}
