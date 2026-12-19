//! C source rendering with the printer's recorded include dependencies.
use crate::object::{attr, base, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_code_printing::code::Class;
use bela_code_printing::code::api;

/// `render_as_source_file(content, Printer=C99CodePrinter, settings=None)`
pub static RENDER_AS_SOURCE_FILE: Op = Op::function(
    "render_as_source_file",
    "sympy.codegen.cutils.render_as_source_file",
    &[
        pos("content", Ty::Any),
        opt(
            "Printer",
            Ty::Any,
            Lit::Captured("sympy.codegen.cutils", "C99CodePrinter"),
        ),
        opt("settings", Ty::Any, Lit::None),
    ],
    Ty::Any,
    render_as_source_file,
)
.borrow_objects();

fn render_as_source_file(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = if !c.host.exports_containers() && a.given(1).is_none() {
        // A C caller uses the native counterpart of the captured default,
        // even when the Python adapter captured its own class in this process.
        Value::Builtin("C99CodePrinter")
    } else {
        a.value(1)
    };
    let settings = a.value(2);
    let settings = if c.host.truthy(&settings)? {
        settings
    } else {
        Value::Dict(vec![])
    };
    if !c.host.exports_containers()
        && !matches!(&constructor, Value::Foreign(_))
        && !matches!(&settings, Value::Foreign(_))
    {
        let name = match &constructor {
            Value::Class(name) => Some(name.as_ref()),
            Value::Builtin(name) => Some(*name),
            _ => None,
        };
        let class = match name.and_then(|n| n.rsplit('.').next()) {
            Some("C89CodePrinter") => Class::C89,
            Some("C99CodePrinter") => Class::C99,
            Some("C11CodePrinter") => Class::C11,
            _ => {
                return Err(Error::Type(format!(
                    "'{}' object is not callable",
                    c.host.type_name(&constructor)
                ))
                .into());
            }
        };
        let settings = crate::object::copy::adopt_snapshot(c, settings)?;
        let items = attr::call(c, &settings, "items", vec![])?;
        let mut options = Vec::new();
        for pair in iter::items(c, &items)? {
            let pair = super::fact_kb9::unpack(c, &pair, 2)?;
            options.push((
                c.host.to_str(&pair[0])?,
                super::printing::setting_expr(c.core, &pair[1])?,
            ));
        }
        let options = options
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect::<Vec<_>>();
        let item = super::printing::values::code_item(c.core, &a.value(0), false)?;
        let (code, state) = api::class_item_with_state(class, &item, None, &options).map_err(
            |error| match error {
                Error::Type(message)
                    if message.contains("() got an unexpected keyword argument '") =>
                {
                    let key = message
                        .split_once("() got an unexpected keyword argument '")
                        .unwrap()
                        .1
                        .trim_end_matches('\'');
                    Error::Type(format!("Unknown setting '{key}'."))
                }
                other => other,
            },
        )?;
        let includes = state
            .headers
            .iter()
            .map(|h| format!("#include <{h}>"))
            .collect::<Vec<_>>();
        return Ok(Value::str(&format!("{}\n\n{code}", includes.join("\n"))));
    }
    let constructor = if matches!(constructor, Value::Builtin("C99CodePrinter")) {
        base::global_value(c, "sympy.codegen.cutils", "C99CodePrinter", constructor)?
    } else {
        constructor
    };
    let printer = c
        .host
        .call_kw_preserving(&constructor, vec![settings], vec![])?;
    let code = attr::call(c, &printer, "doprint", vec![a.value(0)])?;
    let headers = attr::get(c, &printer, "headers")?;
    let iterator = iter::of(c, &headers)?;
    let mut includes = Vec::new();
    while let Some(header) = c.host.next_object(&iterator)? {
        includes.push(format!("#include <{}>", c.host.to_str(&header)?));
    }
    crate::raw_ops::binary(
        c,
        crate::Arith::Add,
        &Value::str(&format!("{}\n\n", includes.join("\n"))),
        &code,
    )
}

crate::register_ops! { RENDER_AS_SOURCE_FILE, }
