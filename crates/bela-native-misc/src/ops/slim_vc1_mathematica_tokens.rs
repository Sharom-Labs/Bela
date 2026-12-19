//! Full-form data codecs and tokenizer/parser entry points for all runtimes.
use crate::{Ctx, Result, NativeError, Value};
use crate::object::iter;
use crate::op::{Op, Ty, pos, opt, Lit};
use bela_core::Error;
use bela_parsing::mathematica::{self as mma, Tok, Fail, IdentifierVersion};

pub trait TokenCodec {
    fn text(&self, c: &Ctx<'_>, value: &Value) -> Result<Option<String>>;
    fn next(&self, c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>>;
}
pub struct NativeCodec;
impl TokenCodec for NativeCodec {
    fn text(&self, c: &Ctx<'_>, value: &Value) -> Result<Option<String>> {
        Ok(if c.host.native_expression(value)?.is_some() { None } else { c.string_value(value) })
    }
    fn next(&self, c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> { c.host.next_item(iterator) }
}
pub fn token_with(c: &Ctx<'_>, value: &Value, codec: &dyn TokenCodec) -> Result<Tok> {
    if let Some(text) = codec.text(c, value)? { return Ok(Tok::S(text)); }
    let iterator = iter::of(c, value)?; let mut items = Vec::new();
    while let Some(value) = codec.next(c, &iterator)? { items.push(token_with(c, &value, codec)?); }
    Ok(Tok::L(items))
}
pub fn token_list(token: Tok) -> Vec<Tok> { match token { Tok::L(items) => items, token => vec![token] } }
pub fn value(token: Tok) -> Value {
    match token { Tok::S(text) => Value::str(&text), Tok::L(items) => Value::List(items.into_iter().map(value).collect()) }
}
pub fn fail(c: &Ctx<'_>, error: Fail) -> NativeError {
    let (class, text) = match error {
        Fail::Core(error) => return error.into(),
        Fail::Key(text) => { let key = Value::str(&text); let message = c.host.repr(&key).unwrap_or_default(); return NativeError::Key { key, message }; }
        Fail::Syntax(text) => ("SyntaxError", text), Fail::Value(text) => ("ValueError", text),
        Fail::Type(text) => ("TypeError", text), Fail::Index(text) => ("IndexError", text),
        Fail::Runtime(text) => ("RuntimeError", text), Fail::Unsupported(text) => ("NotImplementedError", text),
    };
    NativeError::raised(c, "builtins", class, vec![Value::str(&text)])
}
pub fn transform(c: &Ctx<'_>, name: &str, input: &Value, inside: bool, version: IdentifierVersion, codec: &dyn TokenCodec) -> Result<Value> {
    let parser = |result: std::result::Result<Tok, Fail>| result.map(value).map_err(|error| fail(c, error));
    match name {
        "named_characters" => Ok(Value::str(&mma::named_characters_to_unicode(&c.string(input, "source")?).map_err(|error| fail(c, error))?)),
        "literal_pattern" => Ok(Value::str(&version.literal_pattern())),
        "source_fullform" => parser(mma::fullform_version(&c.string(input, "source")?, version)),
        "tokens" => parser(mma::tokenize_version(&c.string(input, "source")?, version).map(Tok::L)),
        "fullform_to_list" => parser(mma::fullform_to_list(&c.string(input, "source")?)),
        "fullformlist" => parser(mma::fullformlist(token_list(token_with(c, input, codec)?))),
        "after_braces" => parser(mma::parse_after_braces(&mut token_list(token_with(c, input, codec)?), inside)),
        "is_op" => Ok(Value::Bool(mma::is_op_version(&token_with(c, input, codec)?, version))),
        "neg" => Ok(value(mma::neg(token_with(c, input, codec)?))),
        "inv" => Ok(value(mma::inv(token_with(c, input, codec)?))),
        _ => Err(Error::InvalidArgument(format!("unknown Mathematica token operation {name:?}")).into()),
    }
}
pub static TRANSFORM: Op = Op::function("_slim_vc1_mma_token", "sympy_bela._runtime._slim_vc1_mma_token",
    &[pos("name", Ty::Str), pos("input", Ty::Any), opt("inside_enclosure", Ty::Truthy, Lit::Bool(false)), opt("unicode_version", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let version = a.value(3);
        let version = if version.is_none() || c.host.same_object(&version, &Value::None) { IdentifierVersion::default() }
            else { mma::identifier_version(&c.string(&version, "unicode_version")?).map_err(|error| fail(c, error))? };
        transform(c, &c.string(&a.value(0), "name")?, &a.value(1), c.truthy(&a.value(2))?, version, &NativeCodec)
    }).borrow_objects();
crate::register_ops! { TRANSFORM }
