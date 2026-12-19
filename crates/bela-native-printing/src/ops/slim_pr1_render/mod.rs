//! Configured native code-printer body. The Python adapter supplies its own
//! Python-only subclass dispatch hook; C callers use generic callback values.
use std::cell::RefCell;
use std::rc::Rc;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, NativeError, Result, Value};
use bela_code_printing::code::{Ask, CodePrinter, PrintError};

pub fn error(c: &Ctx<'_>, printer: &Value, error: PrintError) -> NativeError {
    use bela_core::Error;
    match error {
        PrintError::NotSupported { expr, method } => {
            let expression_type = c.host.type_repr(&Value::Expr(expr));
            let printer_type = c.host.type_repr(printer);
            let mut message = format!("Unsupported by {printer_type}: {expression_type}");
            if let Some(method) = method { message.push_str(&format!("\nPrinter has no method: {method}")); }
            message.push_str("\nSet the printer option 'strict' to False in order to generate partially printed code.");
            NativeError::raised(c, "sympy.printing.codeprinter", "PrintMethodNotImplementedError", vec![Value::str(&message)])
        }
        PrintError::Assignment(message) => NativeError::raised(c, "sympy.printing.codeprinter", "AssignmentError", vec![Value::str(&message)]),
        PrintError::UnboundLocal(message) => Error::UnboundLocal(message).into(),
        PrintError::Key(key) => Error::Key(key).into(),
        PrintError::KeyObject(key) => {
            let key = Value::Expr(key);
            let message = c.host.repr(&key).unwrap_or_default();
            NativeError::Key { key, message }
        }
        PrintError::NoMethod(method) => Error::Attribute(format!("'{}' object has no attribute '_print_{method}'", c.host.type_name(printer))).into(),
        PrintError::Value(message) => Error::InvalidArgument(message).into(),
        PrintError::Type(message) => Error::Type(message).into(),
        PrintError::NotImplemented(message) => Error::NotImplemented(message).into(),
        PrintError::Index(message) => Error::Index(message).into(),
        PrintError::Recursion => Error::Recursion(bela_core::recursion::RECURSION_MSG.into()).into(),
        PrintError::DerivativeArgs => Error::InvalidArgument(format!(
            "{}._print_Derivative(...) only supports functions with symbols as arguments.", c.host.type_name(printer)
        )).into(),
        PrintError::Hook => Error::InvalidArgument("printing failed".into()).into(),
        PrintError::Other(error) => error.into(),
    }
}

pub fn configured<'a>(c: &'a Ctx<'_>, printer: &Value, roots: &bela_code_printing::code::Item)
    -> Result<(CodePrinter<'a>, Rc<RefCell<Option<NativeError>>>)> {
        let class = super::slim_pr1_text::class_of(c, printer)?;
        let mut settings = super::slim_pr1_settings::code_settings(c, printer, class)?;
        super::slim_pr1_indexed::load_layouts(c, roots, &mut settings, class)?;
        let mut engine = CodePrinter::new(class, settings);
        if class == bela_code_printing::code::Class::Fortran { super::slim_pr1_state::load_fortran(c, printer, engine.state_mut())?; }
        let raised: Rc<RefCell<Option<NativeError>>> = Rc::new(RefCell::new(None));
        let callback_error = raised.clone();
        let receiver = printer.clone();
        engine.set_hook(Box::new(move |expression, _, ask| {
            if callback_error.borrow().is_some() { return Err(PrintError::Hook); }
            let method = match ask {
                Ask::Known(name) => Some(("conditional", name)),
                Ask::Choose(name) => Some(("choose", name)),
                Ask::Styled(name) => Some(("styled", name)),
                _ => None,
            };
            let Some((method, name)) = method else { return Ok(None); };
            let result = super::slim_pr1_callbacks::function_hook(c, &receiver,
                &Value::Expr(expression.clone()), method, name);
            result.map_err(|error| {
                let displaced = callback_error.replace(Some(error));
                drop(displaced);
                PrintError::Hook
            })
        }));
        let callback_error = raised.clone();
        engine.set_indexed_hook(Box::new(move |_, request| {
            if callback_error.borrow().is_some() { return Err(PrintError::Hook); }
            use bela_code_printing::code::indexed::{Reply, Request};
            let result = match request {
                Request::SetOrder(items) => super::slim_pr1_indexed::set_order(c, items).map(|items| Some(Reply::Indices(items))),
                Request::TermOrder(items) => super::slim_pr1_indexed::term_order(c, items).map(|items| Some(Reply::Indices(items))),
                _ => Ok(None),
            };
            result.map_err(|error| {
                let displaced = callback_error.replace(Some(error));
                drop(displaced);
                PrintError::Hook
            })
        }));
        Ok((engine, raised))
}

fn render(c: &Ctx<'_>, printer: Value, expression: Value, assign_to: Value, finish: bool) -> Result<Value> {
        if super::slim_pr1_text::class_of(c, &printer)? == bela_code_printing::code::Class::Rust
            && let Some(message) = super::slim_pr1_arguments::sparse_guard(c, &printer, &expression)? {
            return Err(NativeError::raised(c, "sympy.printing.codeprinter", "PrintMethodNotImplementedError", vec![Value::str(&message)]));
        }
        let assigned = !assign_to.is_none() && !c.host.same_object(&assign_to, &Value::None);
        let item = super::slim_pr1_arguments::top_item(c, &expression, assigned)?;
        let lhs = if assigned { Some(super::slim_pr1_arguments::assign_item(c, &printer, &assign_to)?) } else { None };
        if finish { super::slim_pr1_output::reset(c, &printer)?; }
        let roots = bela_code_printing::code::Item::Block(vec![item.clone(), lhs.clone().unwrap_or_else(|| bela_code_printing::code::Item::Str(String::new()))]);
        let (mut engine, raised) = configured(c, &printer, &roots)?;
        let result = engine.print_body(&item, lhs.as_ref());
        super::slim_pr1_state::sync(c, &printer, engine.take_state())?;
        let result = match result {
            Ok(text) if finish => super::slim_pr1_output::finish(c, &printer, &mut engine, &text)?,
            Ok(text) => Ok(Value::str(&text)),
            Err(failure) => Err(failure),
        };
        match result {
            Ok(value) => Ok(value),
            Err(PrintError::Hook) => {
                let failure = raised.borrow_mut().take();
                Err(failure.unwrap_or_else(|| error(c, &printer, PrintError::Hook)))
            }
            Err(failure) => Err(error(c, &printer, failure)),
        }
}

pub static PRINT_BODY: Op = Op::function(
    "_slim_pr1_print_body", "sympy_bela._runtime._slim_pr1_print_body",
    &[pos("printer", Ty::Any), pos("expr", Ty::Any), opt("assign_to", Ty::Any, Lit::None)], Ty::Str,
    |c, a| render(c, a.value(0), a.value(1), a.value(2), false),
).borrow_objects();
pub static DOPRINT: Op = Op::function(
    "_slim_pr1_doprint", "sympy_bela._runtime._slim_pr1_doprint",
    &[pos("printer", Ty::Any), pos("expr", Ty::Any), opt("assign_to", Ty::Any, Lit::None)], Ty::Any,
    |c, a| render(c, a.value(0), a.value(1), a.value(2), true),
).borrow_objects();

crate::register_ops! { PRINT_BODY, DOPRINT }
