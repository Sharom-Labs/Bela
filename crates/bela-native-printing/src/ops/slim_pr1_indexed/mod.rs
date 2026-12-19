//! Indexed argument/layout policy and accumulation ordering.
use crate::object::{attr, slot};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_core::{Expr, indexed::{Kind, kind}};
use bela_code_printing::code::{Class, CodePrinter, CodeSettings, Item, PrintError};
use bela_code_printing::code::indexed::{Layout, Method, Strides};

pub fn term_order(c: &Ctx<'_>, terms: &[Expr]) -> Result<Vec<Expr>> {
    use bela_code_printing::code::slim_pr1::{self, TermAtom};
    slim_pr1::set_order(terms, |expression| slim_pr1::term_hash(expression, &mut |atom| {
        match atom {
            TermAtom::Expression(expression) => c.host.hash_value(&Value::Expr(expression)),
            TermAtom::Text(text) => c.host.hash_value(&Value::str(&text)),
            TermAtom::Bool(value) => c.host.hash_value(&Value::Bool(value)),
            TermAtom::Fraction(numerator, denominator) => {
                if c.host.exports_containers() {
                    let class = c.host.module_value("fractions", "Fraction", Value::None)?;
                    let value = c.host.call_kw_preserving(&class, vec![Value::Int(numerator), Value::Int(denominator)], vec![])?;
                    c.host.hash_value(&value)
                } else { Ok(slim_pr1::fraction_hash(&numerator, &denominator)) }
            }
        }
    }))
}
pub fn set_order(c: &Ctx<'_>, terms: &[Expr]) -> Result<Vec<Expr>> {
    bela_code_printing::code::slim_pr1::set_order(terms, |expression| c.host.hash_value(&Value::Expr(expression.clone())))
}

pub fn load_layouts(c: &Ctx<'_>, item: &Item, settings: &mut CodeSettings, class: Class) -> Result<()> {
    if class.family() != bela_code_printing::code::classes::Family::C { return Ok(()); }
    let mut roots = vec![];
    bela_code_printing::code::slim_pr1::collect_exprs(item, &mut roots);
    for indexed in bela_core::traverse::post_order(&roots) {
        if kind(&indexed) != Some(Kind::Indexed) { continue; }
        let base = indexed.args()[0].clone();
        if kind(&base) != Some(Kind::Base) || settings.indexed_layouts.iter().any(|layout| layout.base == base) { continue; }
        let object = Value::Expr(base.clone());
        let offset = if c.host.exports_containers() { attr::get(c, &object, "offset")? } else {
            super::slim_pr1_objects::optional_attr(c, &object, "offset")?.unwrap_or_else(|| Value::Expr(c.core.zero()))
        };
        let offset = c.host.convert(c.core, &offset)?;
        let strides = if c.host.exports_containers() { attr::get(c, &object, "strides")? } else {
            super::slim_pr1_objects::optional_attr(c, &object, "strides")?.unwrap_or(Value::None)
        };
        let strides = if super::slim_pr2_settings::nil(c, &strides) { Strides::C }
        else if let Some(text) = c.string_value(&strides) {
            match text.as_str() { "C" => Strides::C, "F" => Strides::F, _ => Strides::Invalid }
        } else { Strides::Explicit(indices(c, &strides)?) };
        settings.indexed_layouts.push(Layout { base, offset, strides });
    }
    Ok(())
}
fn indices(c: &Ctx<'_>, value: &Value) -> Result<Vec<Expr>> {
    let iterator = c.host.iterator(value)?;
    let mut expressions = vec![];
    while let Some(value) = c.host.next_object(&iterator)? { expressions.push(c.host.convert(c.core, &value)?); }
    Ok(expressions)
}
fn tuple(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    if !c.host.is_tuple(value)? {
        return Err(bela_core::Error::Type(format!("'{}' object is not an instance of 'tuple'", c.host.type_name(value))).into());
    }
    c.host.tuple_items(value)
}
pub fn roots(c: &Ctx<'_>, args: &Value) -> Result<Item> {
    let mut roots = vec![];
    for arg in tuple(c, args)? {
        if let Some(expression) = c.host.native_expression(&arg)? { roots.push(Item::Expr(expression)); }
        else if let Ok(iterator) = c.host.iterator(&arg) {
            while let Some(value) = c.host.next_object(&iterator)? {
                if let Some(expression) = c.host.native_expression(&value)? { roots.push(Item::Expr(expression)); }
            }
        }
    }
    Ok(Item::Block(roots))
}

pub fn helper(c: &Ctx<'_>, engine: &mut CodePrinter<'_>, method: &str, args: &Value)
    -> Result<std::result::Result<Value, PrintError>> {
    tuple(c, args)?;
    engine.skip_indexed_method = Some(match method {
        "rate_index_position" => Method::Rate, "sort_optimized" => Method::Sort,
        "expression_indices" => Method::Indices, "loop_opening_ending" => Method::Loops,
        _ => Method::Print,
    });
    let arg = |index| slot::get_item(c, args, &Value::int(index));
    let output = match method {
        "rate_index_position" => {
            let index = c.host.index_integer(&arg(0)?)?.to_i64().ok_or_else(|| bela_core::Error::Overflow("Python int too large to convert to C long".into()))?;
            engine.rate_index_position(index).map(Value::int)
        }
        "sort_optimized" => engine.sort_optimized(&indices(c, &arg(0)?)?, &c.host.convert(c.core, &arg(1)?)?)
            .map(|items| Value::List(items.into_iter().map(Value::Expr).collect())),
        "expression_indices" | "doprint_loops" => {
            let expression = c.host.convert(c.core, &arg(0)?)?;
            let target = arg(1)?;
            let target = if target.is_none() || c.host.same_object(&target, &Value::None) { None } else { Some(c.host.convert(c.core, &target)?) };
            if method == "expression_indices" {
                engine.expression_indices(&expression, target.as_ref()).map(|items| Value::List(items.into_iter().map(Value::Expr).collect()))
            } else { engine.doprint_loops(&expression, target.as_ref()).map(|text| Value::str(&text)) }
        }
        "loop_opening_ending" => engine.loop_opening_ending(&indices(c, &arg(0)?)?).map(|(opening, ending)| {
            Value::Tuple(vec![Value::List(opening.iter().map(|text| Value::str(text)).collect()),
                Value::List(ending.iter().map(|text| Value::str(text)).collect())])
        }),
        _ => return Err(bela_core::Error::InvalidArgument(format!("unknown indexed printer method {method:?}")).into()),
    };
    Ok(output)
}

pub static TERM_ORDER: Op = Op::function(
    "_slim_pr1_term_order", "sympy_bela._runtime._slim_pr1_term_order",
    &[pos("terms", Ty::Any)], Ty::Any,
    |c, a| Ok(Value::List(term_order(c, &indices(c, &a.value(0))?)?.into_iter().map(Value::Expr).collect())),
).borrow_objects();

pub static INDEXED: Op = Op::function(
    "_slim_pr1_indexed", "sympy_bela._runtime._slim_pr1_indexed",
    &[pos("printer", Ty::Any), pos("method", Ty::Str), pos("args", Ty::Any)], Ty::Any,
    |c, a| {
        let printer = a.value(0);
        let method = c.string(&a.value(1), "method")?;
        let args = a.value(2);
        let roots = roots(c, &args)?;
        let (mut engine, raised) = super::slim_pr1_render::configured(c, &printer, &roots)?;
        let result = helper(c, &mut engine, &method, &args)?;
        let result = result.map_err(|failure| {
            if matches!(failure, PrintError::Hook) && let Some(error) = raised.borrow_mut().take() { return error; }
            super::slim_pr1_render::error(c, &printer, failure)
        })?;
        super::slim_pr1_state::sync(c, &printer, engine.take_state())?;
        Ok(result)
    },
).borrow_objects();

crate::register_ops! { TERM_ORDER, INDEXED }
