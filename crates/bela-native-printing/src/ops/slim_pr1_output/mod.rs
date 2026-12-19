//! Human/nonhuman output and record reset, without runtime-specific types.
use crate::object::attr;
use crate::{Ctx, Result, Value};
use bela_code_printing::code::{CodePrinter, PrintError};

use super::slim_pr1_values::empty_set;
pub fn reset(c: &Ctx<'_>, printer: &Value) -> Result<()> {
    attr::set(c, printer, "_not_supported", empty_set(c)?)?;
    attr::set(c, printer, "_number_symbols", empty_set(c)?)
}

/// Engine failures stay separate until the adapter restores a retained
/// callback exception. Runtime failures already retain their exact values.
pub fn finish(c: &Ctx<'_>, printer: &Value, engine: &mut CodePrinter<'_>, body: &str)
    -> Result<std::result::Result<Value, PrintError>> {
    let unsupported = attr::get(c, printer, "_not_supported")?;
    let numbers = attr::get(c, printer, "_number_symbols")?;
    let result = if engine.settings().human {
        let mut not_supported = Vec::new();
        let iterator = c.host.iterator(&unsupported)?;
        while let Some(expression) = c.host.next_object(&iterator)? {
            let text = c.host.to_str(&expression)?;
            let name = if c.host.exports_containers() {
                let class = c.host.class_of(&expression)?;
                c.string(&attr::get(c, &class, "__name__")?, "__name__")?
            } else { c.host.type_name(&expression) };
            not_supported.push((text, name));
        }
        let mut pairs = Vec::new();
        let iterator = c.host.iterator(&numbers)?;
        while let Some(pair) = c.host.next_object(&iterator)? {
            let pair = super::slim_pr1_callbacks::fixed_tuple(c, &pair, 2)?;
            pairs.push((c.host.convert(c.core, &pair[0])?, c.host.convert(c.core, &pair[1])?));
        }
        match engine.finish(body, not_supported, &pairs) {
            Ok(text) => Value::str(&text),
            Err(error) => return Ok(Err(error)),
        }
    } else {
        let code = match engine.format_lines(body) {
            Ok(code) => code,
            Err(error) => return Ok(Err(error)),
        };
        let symbols = empty_set(c)?;
        let iterator = c.host.iterator(&numbers)?;
        while let Some(pair) = c.host.next_object(&iterator)? {
            let pair = super::slim_pr1_callbacks::fixed_tuple(c, &pair, 2)?;
            let printed = attr::call(c, printer, "_print", vec![pair[1].clone()])?;
            attr::call(c, &symbols, "add", vec![Value::Tuple(vec![pair[0].clone(), printed])])?;
        }
        Value::Tuple(vec![symbols, unsupported, Value::str(&code)])
    };
    reset(c, printer)?;
    Ok(Ok(result))
}
