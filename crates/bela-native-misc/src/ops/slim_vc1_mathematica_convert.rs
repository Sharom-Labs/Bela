//! Full-form conversion and Function-slot policy, shared with native callers.
use crate::{Ctx, Result, NativeError, Value};
use crate::object::{attr, base, dict, iter, list, slot, callable::{Function, function}};
use crate::op::{Op, Ty, pos, opt, varargs, Lit};
use bela_core::Error;
use bela_parsing::mathematica::{self as mma, Tok, IdentifierVersion, conversions::{Conversion, NODES}};
use super::slim_vc1_mathematica_tokens::{self as tokens, TokenCodec, fail};

pub trait Codec: TokenCodec {
    fn root(&self, c: &Ctx<'_>, name: &str) -> Result<Value>;
    fn begin_nodes(&self, c: &Ctx<'_>) -> Result<()>;
    fn helper(&self, c: &Ctx<'_>, name: &'static str) -> Result<Value>;
    fn version(&self, c: &Ctx<'_>) -> Result<IdentifierVersion>;
}
pub struct NativeCodec(pub IdentifierVersion);
impl TokenCodec for NativeCodec {
    fn text(&self, c: &Ctx<'_>, value: &Value) -> Result<Option<String>> { tokens::NativeCodec.text(c, value) }
    fn next(&self, c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> { tokens::NativeCodec.next(c, iterator) }
}
impl Codec for NativeCodec {
    fn root(&self, c: &Ctx<'_>, name: &str) -> Result<Value> {
        let native = bela_core::Func::from_name(name)
            .map(|function| Value::Function(bela_core::raw::FunctionRef::Builtin(function)))
            .unwrap_or_else(|| Value::Class(name.into()));
        base::global_value(c, "sympy", name, native)
    }
    fn begin_nodes(&self, _: &Ctx<'_>) -> Result<()> { Ok(()) }
    fn helper(&self, _: &Ctx<'_>, name: &'static str) -> Result<Value> {
        Ok(function(Function { op: &APPLY, captures: Value::Tuple(vec![Value::str(name)]), capture_names: &["helper"], defaults: vec![], name, qualname: name, module: "sympy_bela._sympy_bela" }))
    }
    fn version(&self, _: &Ctx<'_>) -> Result<IdentifierVersion> { Ok(self.0) }
}
fn call(c: &Ctx<'_>, callable: &Value, args: Vec<Value>) -> Result<Value> { c.host.call_kw_preserving(callable, args, vec![]) }
fn root_call(c: &Ctx<'_>, name: &str, args: Vec<Value>, codec: &dyn Codec) -> Result<Value> { call(c, &codec.root(c, name)?, args) }
fn new_dict(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() { c.host.dictionary(vec![]) }
    else { Ok(Value::Shared(dict::new(dict::Flavor::Dict).object())) }
}
fn new_list(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() { c.host.list_value(&Value::List(vec![])) }
    else { Ok(Value::Shared(list::new(vec![]).object())) }
}
pub fn node_conversions(c: &Ctx<'_>, codec: &dyn Codec) -> Result<Value> {
    codec.begin_nodes(c)?; let nodes = new_dict(c)?;
    for (name, conversion) in NODES {
        let value = match conversion {
            Conversion::Root(name) => codec.root(c, name)?, Conversion::Helper(name) => codec.helper(c, name)?,
            Conversion::Flatten => base::global_value(c, "sympy.utilities.iterables", "flatten", Value::Builtin("flatten"))?,
        };
        slot::set_item(c, &nodes, Value::str(name), value)?;
    }
    Ok(nodes)
}
pub fn fullform_symbolic(c: &Ctx<'_>, token: &Tok, codec: &dyn Codec) -> Result<Value> {
    if let Some(legacy) = mma::compound_derivative_legacy_form(token).map_err(|error| fail(c, error))? { return fullform_symbolic(c, &legacy, codec); }
    match token {
        Tok::S(text) => root_call(c, "Symbol", vec![Value::str(text)], codec),
        Tok::L(items) => {
            let head = items.first().ok_or_else(|| Error::InvalidArgument("Empty list of expressions".into()))?;
            let args = items[1..].iter().map(|value| fullform_symbolic(c, value, codec)).collect::<Result<Vec<_>>>()?;
            let head = root_call(c, "Function", vec![tokens::value(head.clone())], codec)?;
            call(c, &head, args)
        }
    }
}
pub fn helper(c: &Ctx<'_>, name: &str, args: &[Value], codec: &dyn Codec) -> Result<Value> {
    match name {
        "_mma_log" => root_call(c, "log", args.iter().rev().cloned().collect(), codec),
        "_mma_log2" | "_mma_log10" => {
            let [value] = args else { return Err(Error::Type(format!("{name} expects one argument")).into()); };
            root_call(c, "log", vec![value.clone(), Value::int(if name == "_mma_log2" { 2 } else { 10 })], codec)
        }
        "_mma_arctan" if args.len() == 2 => root_call(c, "atan2", args.iter().rev().cloned().collect(), codec),
        "_mma_arctan" => root_call(c, "atan", args.to_vec(), codec),
        "_mma_null" => if c.host.exports_containers() { attr::get(c, &codec.root(c, "S")?, "Zero") } else { Ok(Value::Expr(c.core.zero())) },
        "_mma_parse_function" => parse_function(c, args, codec),
        _ => Err(Error::InvalidArgument(format!("unknown Mathematica helper {name:?}")).into()),
    }
}
fn parse_function(c: &Ctx<'_>, args: &[Value], codec: &dyn Codec) -> Result<Value> {
    let lambda = codec.root(c, "Lambda")?;
    match args {
        [body] => {
            let slot = root_call(c, "Function", vec![Value::str("Slot")], codec)?;
            let slots = attr::call(c, body, "atoms", vec![slot.clone()])?;
            let numbers = new_list(c)?;
            let slots = iter::of(c, &slots)?;
            while let Some(value) = codec.next(c, &slots)? {
                let number = slot::get_item(c, &attr::get(c, &value, "args")?, &Value::int(0))?;
                attr::call(c, &numbers, "append", vec![number])?;
            }
            let max = base::global_value(c, "builtins", "max", Value::Builtin("max"))?;
            let n = call(c, &max, vec![numbers])?;
            if c.host.instance_of(&n, &codec.root(c, "Integer")?)? {
                let dummy = codec.root(c, "Dummy")?;
                let symbols = codec.root(c, "symbols")?;
                let signature = c.host.call_kw_preserving(&symbols, vec![Value::str(&format!("dummy0:{}", c.host.to_str(&n)?))], vec![("cls".into(), dummy)])?;
                let map = new_dict(c)?;
                let variables = iter::of(c, &signature)?; let mut index = 1;
                loop {
                    let variable = codec.next(c, &variables);
                    if matches!(variable, Ok(None)) { break; }
                    // The source loop calls Slot(i) before unwrapping the
                    // iterator result, including when __next__ failed.
                    let key = call(c, &slot, vec![Value::int(index)])?;
                    slot::set_item(c, &map, key, variable?.expect("not exhausted"))?; index += 1;
                }
                return call(c, &lambda, vec![signature, attr::call(c, body, "xreplace", vec![map])?]);
            }
            call(c, &lambda, vec![Value::Tuple(vec![]), body.clone()])
        }
        [signature, body] => call(c, &lambda, vec![signature.clone(), body.clone()]),
        _ => Err(NativeError::raised(c, "builtins", "SyntaxError", vec![Value::str("Function node expects 1 or 2 arguments")])),
    }
}
pub fn fullform_to_sympy(c: &Ctx<'_>, expression: &Value, codec: &dyn Codec) -> Result<Value> {
    let function = codec.root(c, "Function")?;
    let nodes = node_conversions(c, codec)?;
    let entries = iter::of(c, &attr::call(c, &nodes, "items", vec![])?)?;
    let mut expression = expression.clone();
    while let Some(pair) = codec.next(c, &entries)? {
        let key = slot::get_item(c, &pair, &Value::int(0))?; let value = slot::get_item(c, &pair, &Value::int(1))?;
        let pattern = call(c, &function, vec![key])?;
        expression = attr::call(c, &expression, "replace", vec![pattern, value])?;
    }
    Ok(expression)
}
pub fn to_sympy(c: &Ctx<'_>, token: &Tok, nodes: &Value, codec: &dyn Codec) -> Result<Value> {
    if let Some(legacy) = mma::compound_derivative_legacy_form(token).map_err(|error| fail(c, error))? { return to_sympy(c, &legacy, nodes, codec); }
    if mma::is_derivative(token) { return mma::to_expr_version(c.core, token, codec.version(c)?).map(Value::Expr).map_err(|error| fail(c, error)); }
    match token {
        Tok::L(items) => {
            let first = items.first().ok_or_else(|| Error::Index("list index out of range".into()))?;
            let head = match first {
                Tok::L(_) => to_sympy(c, first, nodes, codec)?,
                Tok::S(name) => {
                    let fallback = root_call(c, "Function", vec![Value::str(name)], codec)?;
                    let key = Value::str(name);
                    if slot::contains(c, nodes, &key)? { slot::get_item(c, nodes, &key)? } else { fallback }
                }
            };
            let args = items[1..].iter().map(|value| to_sympy(c, value, nodes, codec)).collect::<Result<Vec<_>>>()?;
            call(c, &head, args)
        }
        Tok::S(text) => {
            if let Some(special) = mma::atom_special(text) { return Ok(Value::Expr(c.core.special(special))); }
            if text.contains(['$', '`']) && codec.version(c)?.is_literal(text) {
                if let Ok(expression) = mma::to_expr_version(c.core, token, codec.version(c)?) { return Ok(Value::Expr(expression)); }
            }
            root_call(c, "sympify", vec![Value::str(text)], codec)
        }
    }
}
pub fn list_to_sympy(c: &Ctx<'_>, token: &Tok, codec: &dyn Codec) -> Result<Value> {
    let nodes = node_conversions(c, codec)?;
    to_sympy(c, token, &nodes, codec)
}
static APPLY: Op = Op::function("_slim_vc1_mma_apply", "sympy_bela._runtime._slim_vc1_mma_apply",
    &[pos("captures", Ty::Any), varargs("args", Ty::Any)], Ty::Any, |c, a| {
        let captures = c.host.tuple_items(&a.value(0))?;
        helper(c, &c.string(&captures[0], "helper")?, &a.varargs, &NativeCodec(IdentifierVersion::default()))
    }).borrow_objects();
pub static CONVERT: Op = Op::function("_slim_vc1_mma_convert", "sympy_bela._runtime._slim_vc1_mma_convert",
    &[pos("name", Ty::Str), pos("input", Ty::Any), opt("unicode_version", Ty::Any, Lit::None)], Ty::Any, |c, a| {
        let version = a.value(2);
        let version = if version.is_none() || c.host.same_object(&version, &Value::None) { IdentifierVersion::default() } else { mma::identifier_version(&c.string(&version, "unicode_version")?).map_err(|error| fail(c, error))? };
        let codec = NativeCodec(version); let input = a.value(1); let name = c.string(&a.value(0), "name")?;
        match name.as_str() {
            "nodes" => node_conversions(c, &codec), "fullformsympy_to_sympy" => fullform_to_sympy(c, &input, &codec),
            "parse" | "list_to_sympy" | "list_to_fullformsympy" => {
                let token = if name == "parse" { mma::fullform_version(&c.string(&input, "source")?, version).map_err(|error| fail(c, error))? } else { tokens::token_with(c, &input, &codec)? };
                if name == "list_to_fullformsympy" { return fullform_symbolic(c, &token, &codec); }
                if !c.host.exports_containers() { return mma::to_expr_version(c.core, &token, version).map(Value::Expr).map_err(|error| fail(c, error)); }
                list_to_sympy(c, &token, &codec)
            }
            _ => Err(Error::InvalidArgument(format!("unknown Mathematica conversion {name:?}")).into()),
        }
    }).borrow_objects();
crate::register_ops! { APPLY, CONVERT }
