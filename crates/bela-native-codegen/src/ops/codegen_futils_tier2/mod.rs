//! Fortran module assembly, with printer-recorded use dependencies.
use super::codegen_ast_tier2::arguments::{NativeEnv, argument};
use crate::object::{attr, base, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_codegen::Arg;
use bela_codegen::CodegenClass;
use bela_codegen::codegen_class;
use bela_codegen::token;
use bela_core::{Error, Expr};
use bela_code_printing::code::Class;
use bela_code_printing::code::api;

pub static RENDER_AS_MODULE: Op = Op::function(
    "codegen.futils.render_as_module",
    "sympy.codegen.futils.render_as_module",
    &[
        pos("definitions", Ty::Any),
        pos("name", Ty::Any),
        opt("declarations", Ty::Any, Lit::EmptyTuple),
        opt("printer_settings", Ty::Any, Lit::None),
    ],
    Ty::Any,
    render_as_module,
)
.borrow_objects();

fn optional(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Option<Value>> {
    match attr::get(c, value, name) {
        Ok(value) => Ok(Some(value)),
        Err(error) if crate::error::exception_class(&error) == Some("AttributeError") => Ok(None),
        Err(error) => Err(error),
    }
}
fn settings(c: &Ctx<'_>, value: Value) -> Result<Value> {
    Ok(if c.host.truthy(&value)? {
        value
    } else {
        Value::Dict(vec![
            (Value::str("standard"), Value::int(2003)),
            (Value::str("source_format"), Value::str("free")),
        ])
    })
}
fn native_settings(c: &Ctx<'_>, settings: Value) -> Result<Vec<(String, Expr)>> {
    let settings = crate::object::copy::adopt_snapshot(c, settings)?;
    let items = attr::call(c, &settings, "items", vec![])?;
    iter::items(c, &items)?
        .iter()
        .map(|pair| {
            let pair = super::fact_kb9::unpack(c, pair, 2)?;
            Ok((
                c.host.to_str(&pair[0])?,
                super::printing::setting_expr(c.core, &pair[1])?,
            ))
        })
        .collect()
}
fn native_print(
    c: &Ctx<'_>,
    value: &Value,
    options: &[(String, Expr)],
) -> Result<(String, Vec<(String, String)>)> {
    let options = options
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect::<Vec<_>>();
    let item = super::printing::values::code_item(c.core, value, false)?;
    let (text, state) =
        api::class_item_with_state(Class::Fortran, &item, None, &options).map_err(|error| {
            match error {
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
            }
        })?;
    Ok((text, state.module_uses))
}
fn runtime_print(c: &Ctx<'_>, printer: &Value, item: Value) -> Result<String> {
    let text = attr::call(c, printer, "doprint", vec![item])?;
    c.host.to_str(&text)
}

fn render_as_module(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let settings = settings(c, a.value(3))?;
    let class = base::global_value(
        c,
        "sympy.printing.fortran",
        "FCodePrinter",
        Value::Builtin("FCodePrinter"),
    )?;
    let native = !c.host.exports_containers()
        && !matches!(&class, Value::Foreign(_))
        && !matches!(&settings, Value::Foreign(_));
    let printer = if native {
        None
    } else {
        Some(
            c.host
                .call_kw_preserving(&class, vec![settings.clone()], vec![])?,
        )
    };
    let dummy = Value::Expr(c.core.dummy(None, &[], None)?);
    let definitions = a.value(0);
    if c.convert(&definitions)
        .ok()
        .as_ref()
        .and_then(codegen_class)
        == Some(CodegenClass::Module)
    {
        return Err(Error::InvalidArgument(
            "This function expects to construct a module on its own.".into(),
        )
        .into());
    }
    let definitions = iter::items(c, &definitions).map_err(|error| {
        let kind = c.host.type_name(&definitions);
        if crate::error::exception_class(&error) == Some("TypeError")
            && crate::error::error_message(&error) == format!("'{kind}' object is not iterable")
        {
            Error::Type(format!(
                "sympy.codegen.ast.CodeBlock() argument after * must be an iterable, not {kind}"
            ))
            .into()
        } else {
            error
        }
    })?;
    let mut declarations = iter::items(c, &a.value(2))?;
    declarations.push(dummy.clone());
    let module = if native {
        let env = NativeEnv::new(c);
        env.finish(token::new(
            c.core,
            CodegenClass::Module,
            vec![
                argument(c, &a.value(1))?,
                Arg::Seq(
                    declarations
                        .iter()
                        .map(|v| argument(c, v))
                        .collect::<Result<_>>()?,
                ),
                Arg::Seq(
                    definitions
                        .iter()
                        .map(|v| argument(c, v))
                        .collect::<Result<_>>()?,
                ),
            ],
            vec![],
            &env,
        ))?
    } else {
        let class = base::global_value(
            c,
            "sympy.codegen.fnodes",
            "Module",
            Value::Class("Module".into()),
        )?;
        c.host.call_kw_preserving(
            &class,
            vec![
                a.value(1),
                Value::List(declarations),
                Value::List(definitions.clone()),
            ],
            vec![],
        )?
    };
    let (text, uses, dummy_code) = if let Some(printer) = printer {
        let text = runtime_print(c, &printer, module)?;
        let uses = attr::get(c, &printer, "module_uses")?;
        let pairs = attr::call(c, &uses, "items", vec![])?;
        let mut lines = Vec::new();
        for pair in iter::items(c, &pairs)? {
            let pair = super::fact_kb9::unpack(c, &pair, 2)?;
            let names = iter::items(c, &pair[1])?
                .iter()
                .map(|v| c.host.to_str(v))
                .collect::<Result<Vec<_>>>()?;
            lines.push(format!(
                "use {}, only: {}",
                c.host.to_str(&pair[0])?,
                names.join(", ")
            ));
        }
        (text, lines, runtime_print(c, &printer, dummy)?)
    } else {
        let options = native_settings(c, settings)?;
        let (text, uses) = native_print(c, &module, &options)?;
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for (module, name) in uses {
            if let Some((_, names)) = groups.iter_mut().find(|(key, _)| key == &module) {
                if !names.contains(&name) {
                    names.push(name);
                }
            } else {
                groups.push((module, vec![name]));
            }
        }
        let lines = groups
            .into_iter()
            .map(|(module, names)| format!("use {module}, only: {}", names.join(", ")))
            .collect();
        (text, lines, native_print(c, &dummy, &options)?.0)
    };
    let mut public = Vec::new();
    for definition in definitions {
        let name = optional(c, &definition, "name")?.or_else(|| {
            c.convert(&definition).ok().and_then(|node| {
                bela_codegen::field(&node, "name")
                    .cloned()
                    .map(Value::Expr)
            })
        });
        if let Some(name) = name
            && c.host.truthy(&name)?
        {
            let text = match &name {
                Value::Expr(node) => bela_codegen::text(node).map(str::to_owned),
                _ => None,
            };
            public.push(match text {
                Some(text) => text,
                None => c.host.to_str(&name)?,
            });
        }
    }
    let replacement = format!(
        "   {}\n   implicit none\n   private\n   public {}\n",
        uses.join("   \n"),
        public.join(", ")
    );
    Ok(Value::str(&text.replace(&dummy_code, &replacement)))
}
crate::register_ops! { RENDER_AS_MODULE, }
