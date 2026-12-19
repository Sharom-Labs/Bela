//! SMT-LIB orchestration and portable typed table codecs.
use crate::object::{attr, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, NativeError, Result, SympifyOptions, Value};
use std::cell::RefCell;
use std::rc::Rc;
use bela_core::raw::FunctionRef;
use bela_core::{Error, Expr};
use bela_printing::smtlib as smt;
use bela_printing::smtlib::ClassKey;
use bela_printing::smtlib::Item;
use bela_printing::smtlib::Key;
use bela_printing::smtlib::SmtError;
use bela_printing::smtlib::SmtHost;
use bela_printing::smtlib::SmtOptions;
use bela_printing::smtlib::SmtResult;
use bela_printing::smtlib::SmtlibPrinter;
use bela_printing::smtlib::SmtlibSettings;
use bela_printing::smtlib::SymKind;
use bela_printing::smtlib::SymVal;
use bela_printing::smtlib::SymbolTable;
use bela_printing::smtlib::Table;
use bela_printing::smtlib::TypeKey;

pub static SMTLIB_CODE: Op = Op::function(
    "smtlib_code",
    "sympy.printing.smtlib.smtlib_code",
    &[
        pos("expr", Ty::Any),
        opt("auto_assert", Ty::Any, Lit::Bool(true)),
        opt("auto_declare", Ty::Any, Lit::Bool(true)),
        opt("precision", Ty::Any, Lit::None),
        opt("symbol_table", Ty::Any, Lit::None),
        opt("known_types", Ty::Any, Lit::None),
        opt("known_constants", Ty::Any, Lit::None),
        opt("known_functions", Ty::Any, Lit::None),
        opt("prefix_expressions", Ty::Any, Lit::None),
        opt("suffix_expressions", Ty::Any, Lit::None),
        opt("log_warn", Ty::Any, Lit::None),
    ],
    Ty::Any,
    smtlib_code,
);

fn optional_attr(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Option<Value>> {
    match attr::get(c, value, name) {
        Ok(v) => Ok(Some(v)),
        Err(NativeError::Core(Error::Attribute(_))) => Ok(None),
        Err(e) if c.host.is_attribute_error(&e) => Ok(None),
        Err(e) => Err(e),
    }
}
pub(crate) fn mapping(c: &Ctx<'_>, value: &Value) -> Result<Vec<(Value, Value)>> {
    if let Value::Dict(items) = value {
        return Ok(items.clone());
    }
    if let Some(state) = crate::object::dict::of(value) {
        return crate::object::dict::items(c, &state);
    }
    let items = c.host.call_method(value, "items", vec![], vec![])?;
    crate::context::readers::list(c, &items)?
        .into_iter()
        .map(|pair| {
            Ok((
                slot::get_item(c, &pair, &Value::int(0))?,
                slot::get_item(c, &pair, &Value::int(1))?,
            ))
        })
        .collect()
}

fn is_type(c: &Ctx<'_>, value: &Value) -> bool {
    if matches!(value, Value::Builtin(_)) {
        return matches!(
            crate::object::value::attribute(c, value, "__class__"),
            Ok(Some(Value::Builtin("type")))
        );
    }
    c.host.is_type(value)
}
pub(crate) fn cannot_print(c: &Ctx<'_>, value: &Value) -> NativeError {
    let repr = c.host.repr(value).unwrap_or_default();
    let class = match value {
        Value::Expr(e) if !e.has_opaque() => bela_printing::sympy_type_repr(e),
        Value::Expr(_) | Value::Foreign(_) => attr::get(c, value, "__class__")
            .and_then(|v| c.host.repr(&v))
            .unwrap_or_default(),
        _ => bela_printing::sympy_class_repr(&c.host.type_name(value), false),
    };
    Error::NotImplemented(format!("Cannot convert `{repr}` of type `{class}` to SMT.")).into()
}

#[derive(Default)]
pub(crate) struct Registry {
    objects: Vec<Value>,
    classes: Vec<(ClassKey, Value)>,
}
impl Registry {
    fn index(&mut self, c: &Ctx<'_>, value: &Value) -> usize {
        if let Some(index) = self
            .objects
            .iter()
            .position(|v| c.host.same_object(v, value) || c.host.eq(v, value).unwrap_or(false))
        {
            return index;
        }
        self.objects.push(value.clone());
        self.objects.len() - 1
    }
    fn builtin(c: &Ctx<'_>, value: &Value) -> Result<Option<TypeKey>> {
        for (name, key) in [
            ("bool", TypeKey::Bool),
            ("int", TypeKey::Int),
            ("float", TypeKey::Float),
        ] {
            if let Value::Builtin(pattern) = value
                && *pattern == name
            {
                return Ok(Some(key));
            }
            if let Value::Class(pattern) = value
                && pattern.strip_prefix("builtins.").unwrap_or(pattern) == name
            {
                return Ok(Some(key));
            }
            let class = c
                .host
                .module_value("builtins", name, Value::Class(name.into()))?;
            let same_class = is_type(c, value)
                && match (c.host.class_identity(value), c.host.class_identity(&class)) {
                    (Ok(left), Ok(right)) => crate::class_identity::Identity::same(&left, &right),
                    _ => false,
                };
            if c.host.same_object(value, &class) || same_class {
                return Ok(Some(key));
            }
        }
        Ok(None)
    }
    pub(crate) fn type_key(&mut self, c: &Ctx<'_>, value: &Value) -> Result<TypeKey> {
        Ok(match Self::builtin(c, value)? {
            Some(key) => key,
            None => TypeKey::Other(self.index(c, value)),
        })
    }
    fn sym_val(&mut self, c: &Ctx<'_>, value: &Value) -> Result<SymVal> {
        if let Some(key) = Self::builtin(c, value)? {
            return Ok(SymVal::of(key));
        }
        let id = self.index(c, value);
        let kind = if is_type(c, value) {
            SymKind::Type(TypeKey::Other(id))
        } else if let Some(args) = optional_attr(c, value, "__args__")? {
            let args = crate::context::readers::list(c, &args)?
                .iter()
                .map(|v| self.type_key(c, v))
                .collect::<Result<_>>()?;
            SymKind::Callable(args)
        } else {
            SymKind::Other
        };
        Ok(SymVal { kind, id: Some(id) })
    }
    pub(crate) fn key(&mut self, c: &Ctx<'_>, value: &Value) -> Result<Key> {
        if let Some(e) = c.host.native_expression(value)? {
            return Ok(Key::Expr(e));
        }
        let function = c.host.function_reference(value)?;
        if is_type(c, value) || function.is_some() {
            let key = match function {
                Some(FunctionRef::Head(head)) => ClassKey::Head(head),
                Some(FunctionRef::Builtin(f)) => ClassKey::Named(f.name().into()),
                None => ClassKey::Named(c.host.to_str(&attr::get(c, value, "__name__")?)?),
            };
            if !self.classes.iter().any(|(k, _)| k == &key) {
                self.classes.push((key.clone(), value.clone()));
            }
            return Ok(Key::Class(key));
        }
        Ok(Key::Other(self.index(c, value)))
    }
    fn type_value(&self, c: &Ctx<'_>, key: &TypeKey) -> Result<Value> {
        let name = match key {
            TypeKey::Bool => "bool",
            TypeKey::Int => "int",
            TypeKey::Float => "float",
            TypeKey::Other(i) => return Ok(self.objects[*i].clone()),
        };
        c.host
            .module_value("builtins", name, Value::Class(name.into()))
    }
    pub(crate) fn sym_value(&self, c: &Ctx<'_>, value: &SymVal) -> Result<Value> {
        if let Some(i) = value.id {
            return Ok(self.objects[i].clone());
        }
        match &value.kind {
            SymKind::Type(key) => self.type_value(c, key),
            _ => Ok(Value::None),
        }
    }
    fn key_value(&self, c: &Ctx<'_>, key: &Key) -> Result<Value> {
        Ok(match key {
            Key::Expr(e) => Value::Expr(e.clone()),
            Key::Other(i) => self.objects[*i].clone(),
            Key::Class(key) => match self.classes.iter().find(|(k, _)| k == key) {
                Some((_, value)) => value.clone(),
                None => match key {
                    ClassKey::Head(h) => Value::Function(FunctionRef::Head(h.clone())),
                    ClassKey::Named(name) => {
                        c.host
                            .module_value("sympy", name, Value::Class(name.clone().into()))?
                    }
                },
            },
        })
    }
    pub(crate) fn table(&mut self, c: &Ctx<'_>, value: &Value) -> Result<SymbolTable> {
        let mut table = SymbolTable::default();
        for (key, value) in mapping(c, value)? {
            table.insert(self.key(c, &key)?, self.sym_val(c, &value)?);
        }
        Ok(table)
    }
    fn export_table(&self, c: &Ctx<'_>, table: &SymbolTable) -> Result<Value> {
        let items = table
            .0
            .iter()
            .map(|(k, v)| Ok((self.key_value(c, k)?, self.sym_value(c, v)?)))
            .collect::<Result<_>>()?;
        c.host.dictionary(items)
    }
    fn settings(
        &mut self,
        c: &Ctx<'_>,
        precision: &Value,
        types: &Value,
        constants: &Value,
        functions: &Value,
    ) -> Result<SmtlibSettings> {
        let precision = if c.host.truthy(precision)? {
            Some(c.index(precision, "precision")?)
        } else {
            None
        };
        let mut known_types = smt::default_known_types();
        if c.host.truthy(types)? {
            known_types = Table::default();
            for (k, v) in mapping(c, types)? {
                known_types.insert(self.type_key(c, &k)?, c.host.to_str(&v)?);
            }
        }
        let mut known_constants = Table::default();
        if c.host.truthy(constants)? {
            for (k, v) in mapping(c, constants)? {
                if let Some(e) = c.host.native_expression(&k)? {
                    known_constants.insert(
                        e,
                        if c.host.truthy(&v)? {
                            c.host.to_str(&v)?
                        } else {
                            String::new()
                        },
                    );
                }
            }
        }
        let mut known_functions = smt::default_known_functions(c.core);
        if c.host.truthy(functions)? {
            known_functions = Table::default();
            for (k, v) in mapping(c, functions)? {
                known_functions.insert(self.key(c, &k)?, c.host.to_str(&v)?);
            }
        }
        Ok(SmtlibSettings {
            precision,
            known_types,
            known_constants,
            known_functions,
        })
    }
    pub(crate) fn error(&self, c: &Ctx<'_>, error: SmtError) -> NativeError {
        let raised = |class, args| NativeError::raised(c, "builtins", class, args);
        match error {
            SmtError::Key(key) => match self.key_value(c, &key) {
                Ok(k) => {
                    let message = c.host.repr(&k).unwrap_or_default();
                    NativeError::Key { key: k, message }
                }
                Err(e) => e,
            },
            SmtError::KeyType(key) => match self.type_value(c, &key) {
                Ok(k) => {
                    let message = c.host.repr(&k).unwrap_or_default();
                    NativeError::Key { key: k, message }
                }
                Err(e) => e,
            },
            SmtError::ValueError(s) => Error::InvalidArgument(s).into(),
            SmtError::TypeError(s) => Error::Type(s).into(),
            SmtError::Conflict { sym, old, new } => {
                let show = |v: &SymVal| {
                    self.sym_value(c, v)
                        .and_then(|v| match &v {
                            Value::Class(name) => Ok(bela_printing::sympy_class_repr(
                                name.strip_prefix("builtins.").unwrap_or(name),
                                c.host.function_reference(&v)?.is_some(),
                            )),
                            Value::Builtin(name) if is_type(c, &v) => {
                                Ok(bela_printing::sympy_class_repr(name, false))
                            }
                            _ => c.host.to_str(&v),
                        })
                        .unwrap_or_default()
                };
                Error::Type(format!(
                    "Could not infer type of `{}`. Apparently both `{}` and `{}`?",
                    bela_core::display::to_str(&sym),
                    show(&old),
                    show(&new)
                ))
                .into()
            }
            SmtError::AssertionError => raised("AssertionError", vec![]),
            SmtError::NotImplemented(e) => cannot_print(c, &Value::Expr(e)),
            SmtError::NoArgs(v) => match self.sym_value(c, &v) {
                Ok(v) if is_type(c, &v) => {
                    let name = attr::get(c, &v, "__name__")
                        .and_then(|n| c.host.to_str(&n))
                        .unwrap_or_else(|_| match &v {
                            Value::Class(name) => {
                                name.strip_prefix("builtins.").unwrap_or(name).to_string()
                            }
                            _ => c.host.type_name(&v),
                        });
                    Error::Attribute(format!("type object '{name}' has no attribute '__args__'"))
                        .into()
                }
                Ok(v) => Error::Attribute(format!(
                    "'{}' object has no attribute '__args__'",
                    c.host.type_name(&v)
                ))
                .into(),
                Err(e) => e,
            },
            SmtError::IndexError => {
                raised("IndexError", vec![Value::str("tuple index out of range")])
            }
            SmtError::RecursionError => raised(
                "RecursionError",
                vec![Value::str(bela_core::recursion::RECURSION_MSG)],
            ),
            SmtError::Host => raised("RuntimeError", vec![Value::str("printing failed")]),
        }
    }
}

type Failure = Rc<RefCell<Option<NativeError>>>;
struct Host<'a, 'c> {
    c: &'a Ctx<'c>,
    reg: &'a Registry,
    printer: Option<Value>,
    warning: Option<Value>,
    failure: Failure,
    fixes: [Value; 2],
    declare: Value,
    assert: Value,
}
impl Host<'_, '_> {
    fn result<T>(&self, value: Result<T>) -> SmtResult<T> {
        value.map_err(|e| {
            self.failure.borrow_mut().get_or_insert(e);
            SmtError::Host
        })
    }
}
impl SmtHost for Host<'_, '_> {
    fn warn(&mut self, message: &str) {
        if self.failure.borrow().is_some() {
            return;
        }
        if let Some(f) = &self.warning {
            let _ = self.result(self.c.host.call_kw_preserving(
                f,
                vec![Value::str(message)],
                vec![],
            ));
        }
    }
    fn ready(&mut self, table: &SymbolTable) {
        if let Some(printer) = &self.printer {
            let _ = self.result(self.reg.export_table(self.c, table).and_then(|v| {
                let existing = attr::get(self.c, printer, "symbol_table")?;
                self.c
                    .host
                    .call_method(&existing, "update", vec![v], vec![])
            }));
        }
    }
    fn check(&self) -> SmtResult<()> {
        if self.failure.borrow().is_some() {
            Err(SmtError::Host)
        } else {
            Ok(())
        }
    }
    fn signature_callable(&mut self, signature: &SymVal) -> SmtResult<bool> {
        let value = self.result(self.reg.sym_value(self.c, signature))?;
        Ok(is_type(self.c, &value) || self.c.host.is_callable(&value))
    }
    fn auto_declare(&mut self, _: bool) -> SmtResult<bool> {
        self.result(self.c.host.truthy(&self.declare))
    }
    fn auto_assert(&mut self, _: bool) -> SmtResult<bool> {
        self.result(self.c.host.truthy(&self.assert))
    }
    fn is_boolean(&mut self, e: &Expr) -> bool {
        if !e.has_opaque() {
            return smt::classes(e).contains(&"Boolean");
        }
        let class = self.c.host.module_value(
            "sympy.logic.boolalg",
            "Boolean",
            Value::Class("Boolean".into()),
        );
        self.result(
            class.and_then(|class| self.c.host.instance_of(&Value::Expr(e.clone()), &class)),
        )
        .unwrap_or(false)
    }
    fn print_sequence(
        &mut self,
        index: usize,
        p: &mut SmtlibPrinter<'_>,
    ) -> SmtResult<Vec<String>> {
        let iterator = self.result(self.c.host.iterator(&self.fixes[index]))?;
        let mut text = Vec::new();
        while let Some(value) = self.result(self.c.host.next_item(&iterator))? {
            if let Some(s) = self.c.string_value(&value) {
                text.push(s);
            } else if let Some(printer) = &self.printer {
                let printed = self
                    .c
                    .host
                    .call_method(printer, "doprint", vec![value], vec![])
                    .and_then(|v| self.c.host.to_str(&v));
                text.push(self.result(printed)?);
            } else if matches!(value, Value::Bool(_)) {
                // Python bool inherits int: SMTLibPrinter._print_int uses
                // str(True), unlike its symbolic BooleanTrue printer.
                text.push(self.result(self.c.host.to_str(&value))?);
            } else if let Some(FunctionRef::Head(head)) =
                self.result(self.c.host.function_reference(&value))?
            {
                if !smt::is_legal_name(head.name()) {
                    return self.result(Err(NativeError::raised(
                        self.c,
                        "builtins",
                        "AssertionError",
                        vec![],
                    )));
                }
                text.push(head.name().to_string());
            } else if matches!(value, Value::Expr(_) | Value::Int(_) | Value::Float(_)) {
                let e = self.result(self.c.sympify_expr(&value))?;
                text.push(p.doprint(&e)?);
            } else {
                return self.result(Err(cannot_print(self.c, &value)));
            }
        }
        Ok(text)
    }
}

fn smtlib_code(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // log_warn's truth test precedes sympification, as in the source.
    let warning = a.value(10);
    let warning = if c.host.truthy(&warning)? {
        Some(warning)
    } else {
        None
    };
    let input = a.value(0);
    let list = matches!(&input, Value::List(_))
        || c.host
            .instance_of(&input, &Value::Class("builtins.list".into()))?;
    let input = if list {
        crate::context::readers::list(c, &input)?
    } else {
        vec![input]
    };
    let options = SympifyOptions {
        strict: true,
        evaluate: Some(false),
        convert_xor: false,
        ..Default::default()
    };
    let expressions = input
        .iter()
        .map(|v| {
            let v = c.host.sympify_with(c.core, v, &options)?;
            c.sympify_expr(&v)
        })
        .collect::<Result<Vec<_>>>()?;
    let mut reg = Registry::default();
    let table = a.value(4);
    let table = if c.host.truthy(&table)? {
        reg.table(c, &table)?
    } else {
        SymbolTable::default()
    };
    let table = smt::infer_types(&expressions, &table).map_err(|e| reg.error(c, e))?;
    let mut settings = Vec::new();
    for (name, index) in [
        ("precision", 3),
        ("known_types", 5),
        ("known_functions", 7),
        ("known_constants", 6),
    ] {
        let v = a.value(index);
        if c.host.truthy(&v)? {
            settings.push((Value::str(name), v));
        }
    }
    let mut fixes = [a.value(8), a.value(9)];
    for fix in &mut fixes {
        if !c.host.truthy(fix)? {
            *fix = Value::List(vec![]);
        }
    }
    let class = c
        .host
        .module_value("sympy.printing.smtlib", "SMTLibPrinter", Value::None)?;
    let printer = if class.is_none() {
        None
    } else {
        Some(c.host.call_kw_preserving(
            &class,
            vec![Value::Dict(settings), reg.export_table(c, &table)?],
            vec![],
        )?)
    };
    let settings = if let Some(printer) = &printer {
        reg.settings(
            c,
            &attr::get(c, printer, "_precision")?,
            &attr::get(c, printer, "_known_types")?,
            &attr::get(c, printer, "_known_constants")?,
            &attr::get(c, printer, "_known_functions")?,
        )?
    } else {
        reg.settings(c, &a.value(3), &a.value(5), &a.value(6), &a.value(7))?
    };
    let table = if let Some(printer) = &printer {
        reg.table(c, &attr::get(c, printer, "symbol_table")?)?
    } else {
        table
    };
    let failure: Failure = Rc::new(RefCell::new(None));
    let hook = printer.as_ref().map(|printer| {
        let printer = printer.clone();
        let failure = failure.clone();
        Box::new(move |e: &Expr, _| {
            if failure.borrow().is_some() {
                return Some(String::new());
            }
            match c
                .host
                .call_method(&printer, "_print", vec![Value::Expr(e.clone())], vec![])
                .and_then(|v| c.host.to_str(&v))
            {
                Ok(s) => Some(s),
                Err(err) => {
                    failure.borrow_mut().get_or_insert(err);
                    Some(String::new())
                }
            }
        }) as bela_core::display::settings::StrHook<'_>
    });
    let opts = SmtOptions {
        auto_assert: true,
        auto_declare: true,
        settings,
        symbol_table: table,
        prefix: vec![Item::HostSequence(0)],
        suffix: vec![Item::HostSequence(1)],
    };
    let mut host = Host {
        c,
        reg: &reg,
        printer,
        warning,
        failure: failure.clone(),
        fixes,
        declare: a.value(2),
        assert: a.value(1),
    };
    let result = smt::code::smtlib_code_inferred(&expressions, opts, hook, &mut host);
    if let Some(error) = failure.borrow_mut().take() {
        return Err(error);
    }
    result.map(|s| Value::str(&s)).map_err(|e| reg.error(c, e))
}
crate::register_ops! { SMTLIB_CODE }
