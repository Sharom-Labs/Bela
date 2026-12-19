//! Deprecated translator policy, using primitive codecs for runtime regexes.
use std::sync::Arc;
use crate::{Ctx, Result, NativeError, Value};
use crate::object::{attr, base, dict, iter, list, slot};
use crate::op::{Op, Ty, pos, opt, Lit};
use bela_core::Error;
use bela_parsing::mathematica::legacy::{self, RegexMatch};

/// Frontend primitives, not parser policy. Actual re.Pattern objects and their
/// custom callbacks stay live in Python; native callers use immutable snapshots.
pub trait Codec {
    fn compile(&self, c: &Ctx<'_>, pattern: &str) -> Result<Value>;
    fn string(&self, c: &Ctx<'_>, value: &Value) -> Result<String>;
    fn index(&self, c: &Ctx<'_>, value: &Value) -> Result<usize>;
    fn strings(&self, c: &Ctx<'_>, value: &Value) -> Result<Vec<String>>;
    fn next(&self, c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>>;
    fn class_of(&self, c: &Ctx<'_>, value: &Value) -> Result<Value>;
    fn is_dict(&self, c: &Ctx<'_>, value: &Value) -> Result<bool>;
    fn not_equal(&self, c: &Ctx<'_>, left: &Value, right: &Value) -> Result<bool>;
}
pub struct NativeCodec;
fn regex_error(c: &Ctx<'_>, error: String) -> NativeError { NativeError::raised(c, "re", "error", vec![Value::str(&error)]) }
impl Codec for NativeCodec {
    fn compile(&self, c: &Ctx<'_>, pattern: &str) -> Result<Value> {
        if c.host.exports_containers() {
            let flags = base::global_value(c, "re", "VERBOSE", Value::int(64))?;
            let compile = base::global_value(c, "re", "compile", Value::None)?;
            return c.host.call_kw_preserving(&compile, vec![Value::str(pattern), flags], vec![]);
        }
        legacy::validate_pattern(pattern).map_err(|error| regex_error(c, error))?;
        Ok(Value::RuntimeObject(Arc::new(crate::runtime_object::RuntimeObject {
            class: "re.Pattern".into(), fields: vec![("pattern".into(), Value::str(pattern)), ("flags".into(), Value::int(96))], text: None, original: None,
        })))
    }
    fn string(&self, c: &Ctx<'_>, value: &Value) -> Result<String> { c.string(value, "value") }
    fn index(&self, c: &Ctx<'_>, value: &Value) -> Result<usize> {
        usize::try_from(c.index(value, "index")?).map_err(|_| NativeError::raised(c, "builtins", "OverflowError", vec![Value::str("can't convert negative int to unsigned")]))
    }
    fn strings(&self, c: &Ctx<'_>, value: &Value) -> Result<Vec<String>> {
        let iterator = iter::of(c, value)?; let mut strings = Vec::new();
        while let Some(value) = self.next(c, &iterator)? { strings.push(self.string(c, &value)?); }
        Ok(strings)
    }
    fn next(&self, c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> { c.host.next_item(iterator) }
    fn class_of(&self, c: &Ctx<'_>, value: &Value) -> Result<Value> { base::type_of(c, value) }
    fn is_dict(&self, c: &Ctx<'_>, value: &Value) -> Result<bool> {
        c.host.instance_of(value, &base::global_value(c, "builtins", "dict", Value::Class("dict".into()))?)
    }
    fn not_equal(&self, c: &Ctx<'_>, left: &Value, right: &Value) -> Result<bool> { c.host.compare("!=", left, right) }
}
fn none(c: &Ctx<'_>, value: &Value) -> bool { value.is_none() || c.host.same_object(value, &Value::None) }
fn new_dict(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() { c.host.dictionary(vec![]) }
    else { Ok(Value::Shared(dict::new(dict::Flavor::Dict).object())) }
}
fn strings_list(c: &Ctx<'_>, values: &[String]) -> Result<Value> {
    let values = values.iter().map(|value| Value::str(value)).collect();
    if c.host.exports_containers() { c.host.list_value(&Value::List(values)) }
    else { Ok(Value::Shared(list::new(values).object())) }
}
fn get(c: &Ctx<'_>, obj: &Value, key: &str) -> Result<Value> { slot::get_item(c, obj, &Value::str(key)) }
fn set(c: &Ctx<'_>, obj: &Value, key: &str, value: Value) -> Result<()> { slot::set_item(c, obj, Value::str(key), value) }
fn pattern(value: &Value) -> Option<&crate::runtime_object::RuntimeObject> {
    match value { Value::RuntimeObject(value) if value.class == "re.Pattern" => Some(value), _ => None }
}
enum Match { Native(RegexMatch), Runtime(Value) }
impl Match {
    fn group(&self, c: &Ctx<'_>, codec: &dyn Codec) -> Result<String> {
        match self { Self::Native(value) => Ok(value.group.clone()), Self::Runtime(value) => codec.string(c, &attr::call(c, value, "group", vec![])?) }
    }
    fn start(&self, c: &Ctx<'_>, codec: &dyn Codec) -> Result<usize> {
        match self { Self::Native(value) => Ok(value.start), Self::Runtime(value) => codec.index(c, &attr::call(c, value, "start", vec![])?) }
    }
    fn args(&self, c: &Ctx<'_>, codec: &dyn Codec) -> Result<(Vec<String>, usize)> {
        let (source, end) = match self {
            Self::Native(value) => (value.source.clone(), value.end),
            Self::Runtime(value) => (codec.string(c, &attr::get(c, value, "string")?)?, codec.index(c, &attr::call(c, value, "end", vec![])?)?),
        };
        super::slim_vc1_mathematica_legacy::get_arguments(c, &source, end)
    }
    fn end(&self, c: &Ctx<'_>, codec: &dyn Codec) -> Result<usize> {
        match self { Self::Native(value) => Ok(value.end), Self::Runtime(value) => codec.index(c, &attr::call(c, value, "end", vec![])?) }
    }
}
fn search(c: &Ctx<'_>, regex: &Value, source: &str) -> Result<Option<Match>> {
    if let Some(regex) = pattern(regex) {
        return legacy::regex_search(&c.string(&regex.attribute("pattern")?, "pattern")?, source).map(|value| value.map(Match::Native)).map_err(|error| regex_error(c, error));
    }
    let result = attr::call(c, regex, "search", vec![Value::str(source)])?;
    Ok(if none(c, &result) { None } else { Some(Match::Runtime(result)) })
}
fn rule_value(c: &Ctx<'_>, source: &Value, pattern: &str, to: &str, codec: &dyn Codec) -> Result<Value> {
    let regex = codec.compile(c, pattern)?;
    if let Some(regex) = self::pattern(&regex) {
        return legacy::regex_sub(&c.string(&regex.attribute("pattern")?, "pattern")?, &codec.string(c, source)?, to).map(|value| Value::str(&value)).map_err(|error| regex_error(c, error));
    }
    attr::call(c, &regex, "sub", vec![Value::str(to), source.clone()])
}
fn rule(c: &Ctx<'_>, source: &str, pattern: &str, to: &str, codec: &dyn Codec) -> Result<String> {
    codec.string(c, &rule_value(c, &Value::str(source), pattern, to, codec)?)
}
pub fn compile_dictionary(c: &Ctx<'_>, dictionary: &Value, codec: &dyn Codec) -> Result<Value> {
    let result = new_dict(c)?;
    let entries = iter::of(c, &attr::call(c, dictionary, "items", vec![])?)?;
    while let Some(item) = codec.next(c, &entries)? {
        let fm = codec.string(c, &slot::get_item(c, &item, &Value::int(0))?)?;
        let fs = codec.string(c, &slot::get_item(c, &item, &Value::int(1))?)?;
        legacy::check_input(&fm)?; legacy::check_input(&fs)?;
        let fm = rule(c, &fm, legacy::WHITESPACE, "*", codec)?;
        let fs = rule(c, &fs, legacy::WHITESPACE, "*", codec)?;
        let fm = fm.replace(' ', ""); let fs = fs.replace(' ', "");
        let regex = codec.compile(c, legacy::FM_PATTERN)?;
        let invalid = || Error::InvalidArgument(format!("'{fm}' function form is invalid."));
        let matched = search(c, &regex, &fm)?.ok_or_else(invalid)?;
        let name = matched.group(c, codec)?;
        let (args, end) = matched.args(c, codec)?;
        if matched.start(c, codec)? != 0 || end != fm.chars().count() { return Err(invalid().into()); }
        let arity = if args.last().is_some_and(|value| value.starts_with('*')) { Value::str("*") } else { Value::int(args.len() as i64) };
        let key = Value::Tuple(vec![Value::str(&name), arity]);
        let re_args = args.iter().map(|value| if value.starts_with('*') { format!("\\{value}") } else { value.clone() }).collect::<Vec<_>>();
        let pattern = legacy::ARGS_PATTERN_TEMPLATE.replace("{arguments}", &format!("(?:({}))", re_args.join("|")));
        let regex = codec.compile(c, &pattern)?;
        let entry = new_dict(c)?;
        set(c, &entry, "fs", Value::str(&fs))?; set(c, &entry, "args", strings_list(c, &args)?)?; set(c, &entry, "pat", regex)?;
        slot::set_item(c, &result, key, entry)?;
    }
    Ok(result)
}
pub fn class_translations(c: &Ctx<'_>, codec: &dyn Codec) -> Result<Value> {
    let dictionary = new_dict(c)?;
    for (key, value) in legacy::class_templates() { slot::set_item(c, &dictionary, Value::str(&key), Value::str(&value))?; }
    compile_dictionary(c, &dictionary, codec)
}
fn convert_one(c: &Ctx<'_>, translations: &Value, source: &[char], name: &str, args: &[String], begin: usize, end: usize, codec: &dyn Codec) -> Result<Vec<char>> {
    let key = Value::Tuple(vec![Value::str(name), Value::int(args.len() as i64)]);
    let star = Value::Tuple(vec![Value::str(name), Value::str("*")]);
    let mut replacements = Vec::new();
    let entry = if slot::contains(c, translations, &key)? {
        let entry = slot::get_item(c, translations, &key)?;
        replacements.extend(codec.strings(c, &get(c, &entry, "args")?)?.into_iter().zip(args.iter().cloned()));
        entry
    } else if slot::contains(c, translations, &star)? {
        let entry = slot::get_item(c, translations, &star)?;
        for (i, argument) in codec.strings(c, &get(c, &entry, "args")?)?.into_iter().enumerate() {
            if argument.starts_with('*') { replacements.push((argument, args.get(i..).unwrap_or(&[]).join(","))); break; }
            replacements.push((argument, args.get(i).ok_or_else(|| Error::Index("list index out of range".into()))?.clone()));
        }
        entry
    } else { return Err(Error::InvalidArgument(format!("'{name}' is out of the whitelist.")).into()); };
    let mut template = codec.string(c, &get(c, &entry, "fs")?)?;
    let regex = get(c, &entry, "pat")?;
    let mut scanned = String::new();
    loop {
        let Some(matched) = search(c, &regex, &template)? else { scanned += &template; break; };
        let text = matched.group(c, codec)?; let begin = matched.start(c, codec)?; let end = matched.end(c, codec)?;
        let chars = template.chars().collect::<Vec<_>>(); scanned += &chars[..begin].iter().collect::<String>();
        let replacement = replacements.iter().rev().find(|(key, _)| key == &text).map(|(_, value)| value).ok_or_else(|| { let key = Value::str(&format!("'{text}'")); let message = c.host.repr(&key).unwrap_or_default(); NativeError::Key { key, message } })?;
        scanned += replacement; template = chars[end..].iter().collect();
    }
    let mut output = source[..begin].to_vec(); output.extend(scanned.chars()); output.extend(&source[end.min(source.len())..]); Ok(output)
}
fn convert_function(c: &Ctx<'_>, translations: &Value, source: String, codec: &dyn Codec) -> Result<String> {
    let regex = codec.compile(c, legacy::FM_PATTERN)?;
    let mut source = source.chars().collect::<Vec<_>>(); let mut scanned = String::new();
    loop {
        let text = source.iter().collect::<String>();
        let Some(matched) = search(c, &regex, &text)? else { scanned += &text; break; };
        let name = matched.group(c, codec)?; let (args, end) = matched.args(c, codec)?; let begin = matched.start(c, codec)?;
        source = convert_one(c, translations, &source, &name, &args, begin, end, codec)?;
        scanned += &source[..begin].iter().collect::<String>(); source = source[begin..].to_vec();
    }
    Ok(scanned)
}
pub fn parse_old(c: &Ctx<'_>, translations: &Value, source: &str, codec: &dyn Codec) -> Result<String> {
    legacy::check_input(source)?;
    let source = rule(c, source, legacy::WHITESPACE, "*", codec)?.replace(' ', "");
    let source = rule_value(c, &Value::str(&source), legacy::ADD_STAR_1, "*", codec)?;
    let source = codec.string(c, &rule_value(c, &source, legacy::ADD_STAR_2, "*(", codec)?)?;
    let source = convert_function(c, translations, source, codec)?.replace('^', "**");
    rule(c, &source, legacy::PI, "pi", codec)
}
pub fn initialize(c: &Ctx<'_>, this: &Value, additional: &Value, codec: &dyn Codec) -> Result<()> {
    let translations = new_dict(c)?;
    attr::call(c, &translations, "update", vec![attr::get(c, this, "TRANSLATIONS")?])?;
    let additional = if none(c, additional) { new_dict(c)? } else { additional.clone() };
    let class = codec.class_of(c, this)?;
    if codec.not_equal(c, &attr::get(c, &class, "cache_original")?, &additional)? {
        if !codec.is_dict(c, &additional)? { return Err(Error::InvalidArgument("The argument must be dict type".into()).into()); }
        let compiled = compile_dictionary(c, &additional, codec)?;
        attr::set(c, &class, "cache_original", additional)?; attr::set(c, &class, "cache_compiled", compiled)?;
    }
    attr::call(c, &translations, "update", vec![attr::get(c, &class, "cache_compiled")?])?;
    attr::set(c, this, "translations", translations)
}
pub static COMPILE: Op = Op::function("_slim_vc1_mma_compile_dictionary", "sympy_bela._runtime._slim_vc1_mma_compile_dictionary", &[pos("dictionary", Ty::Any)], Ty::Any, |c, a| compile_dictionary(c, &a.value(0), &NativeCodec)).borrow_objects();
pub static TRANSLATIONS: Op = Op::function("_slim_vc1_mma_class_translations", "sympy_bela._runtime._slim_vc1_mma_class_translations", &[], Ty::Any, |c, _| class_translations(c, &NativeCodec));
pub static PARSE: Op = Op::function("_slim_vc1_mma_parse_old", "sympy_bela._runtime._slim_vc1_mma_parse_old", &[pos("translations", Ty::Any), pos("source", Ty::Str)], Ty::Str, |c, a| Ok(Value::str(&parse_old(c, &a.value(0), &c.string(&a.value(1), "source")?, &NativeCodec)?))).borrow_objects();
pub static INIT: Op = Op::function("_slim_vc1_mma_init", "sympy_bela._runtime._slim_vc1_mma_init", &[pos("this", Ty::Any), opt("additional", Ty::Any, Lit::None)], Ty::Any, |c, a| { initialize(c, &a.value(0), &a.value(1), &NativeCodec)?; Ok(Value::None) }).borrow_objects();
crate::register_ops! { COMPILE, TRANSLATIONS, PARSE, INIT }
