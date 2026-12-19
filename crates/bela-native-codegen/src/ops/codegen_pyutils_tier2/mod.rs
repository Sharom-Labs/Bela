//! Python source modules retain the existing printer's code and import state.
use crate::object::{attr, base, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_code_printing::code::Class;
use bela_code_printing::code::api;

pub static RENDER_AS_MODULE: Op = Op::function(
    "render_as_module",
    "sympy.codegen.pyutils.render_as_module",
    &[
        pos("content", Ty::Any),
        opt("standard", Ty::Any, Lit::Str("python3")),
    ],
    Ty::Any,
    render_as_module,
)
.borrow_objects();

fn render_as_module(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if !c.host.exports_containers() {
        // Retain the existing PythonCodePrinter dependency's input errors.
        // Its non-string-standard/None-content errors differ from SymPy.
        let standard = a.value(1);
        if !standard.is_none() && !matches!(&standard, Value::Str(_)) {
            return Err(Error::Type(format!(
                "'{}' object is not an instance of 'str'",
                c.host.type_name(&standard)
            ))
            .into());
        }
        if !standard.is_none() && !matches!(&standard, Value::Str(s) if s.as_ref() == "python3") {
            return Err(Error::InvalidArgument("Only Python 3 is supported.".into()).into());
        }
        let content = a.value(0);
        if content.is_none() {
            return Err(Error::Type("cannot convert NoneType to an sympy_bela expression".into()).into());
        }
        let item = crate::ops::printing::values::code_item(c.core, &content, false)?;
        let (code, state) = api::class_item_with_state(Class::Python, &item, None, &[])?;
        let mut modules = Vec::new();
        for (module, _) in state.imports {
            if !modules.contains(&module) {
                modules.push(module);
            }
        }
        let lines = modules
            .into_iter()
            .map(|module| format!("import {module}"))
            .collect::<Vec<_>>();
        return Ok(Value::str(&format!("{}\n\n{code}", lines.join("\n"))));
    }
    let constructor = base::global_value(
        c,
        "sympy.codegen.pyutils",
        "PythonCodePrinter",
        Value::Class("PythonCodePrinter".into()),
    )?;
    let settings = Value::Dict(vec![(Value::str("standard"), a.value(1))]);
    let printer = c
        .host
        .call_kw_preserving(&constructor, vec![settings], vec![])?;
    let code = attr::call(c, &printer, "doprint", vec![a.value(0)])?;
    let settings = attr::get(c, &printer, "_settings")?;
    let fully = c
        .host
        .item_object(c, &settings, &Value::str("fully_qualified_modules"))?;
    let fully = c.host.truthy(&fully)?;
    let imports = attr::get(c, &printer, "module_imports")?;
    let mut lines = Vec::new();
    if fully {
        let modules = iter::of(c, &imports)?;
        while let Some(module) = c.host.next_item(&modules)? {
            lines.push(format!("import {}", c.host.to_str(&module)?));
        }
    } else {
        let items = attr::call(c, &imports, "items", vec![])?;
        let items = iter::of(c, &items)?;
        while let Some(pair) = c.host.next_item(&items)? {
            let mut pair = crate::ops::fact_kb9::unpack(c, &pair, 2)?.into_iter();
            let module = pair.next().unwrap();
            let names = attr::call(c, &Value::str(", "), "join", vec![pair.next().unwrap()])?;
            lines.push(format!(
                "from {} import {}",
                c.host.to_str(&module)?,
                c.host.to_str(&names)?
            ));
        }
    }
    crate::raw_ops::binary(
        c,
        crate::Arith::Add,
        &Value::str(&format!("{}\n\n", lines.join("\n"))),
        &code,
    )
}

crate::register_ops! { RENDER_AS_MODULE, }
