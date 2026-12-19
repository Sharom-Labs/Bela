//! Compatibility source planner for the retained private `_lambdastr` entry.
//! Its predicates/printer construction differ from public lambdastr30. Runtime
//! factories capture real imports and callables again at each recursive frame.
use super::protocol::*;
use crate::object::attr;
use crate::{Ctx, Result, Value};
struct Frame {
    n: Names,
    printer: Value,
    import_core: Option<Value>,
}
fn frame(c: &Ctx<'_>, printer: &Value, factory: &Value) -> Result<Frame> {
    if !nil(c, factory) {
        let captured = c.call_value(factory, vec![printer.clone()])?;
        let b = c.host.tuple_items(&captured)?;
        if b.len() != 9 {
            return Err(
                bela_core::Error::Type("expected nine captured lambda bindings".into()).into(),
            );
        }
        return Ok(Frame {
            n: Names::captured(&b[..7]),
            printer: b[7].clone(),
            import_core: Some(b[8].clone()),
        });
    }
    Ok(Frame {
        n: Names::new(c)?,
        printer: if nil(c, printer) {
            Value::Builtin("lambdarepr")
        } else {
            printer.clone()
        },
        import_core: None,
    })
}
impl Frame {
    fn core(&self, c: &Ctx<'_>) -> Result<Option<Value>> {
        self.import_core
            .as_ref()
            .map(|f| c.call_value(f, vec![]))
            .transpose()
    }
    fn isiter(&self, c: &Ctx<'_>, value: &Value) -> Result<bool> {
        Ok(self.n.iterable(c, value)? || kind(c, value, "dict")?)
    }
    fn sub_args(&self, c: &Ctx<'_>, args: &Value, dd: &Value) -> Result<String> {
        if let Some(s) = c.string_value(args) {
            return Ok(s);
        }
        if self.n.iterable(c, args)? {
            let it = c.host.iterator(args)?;
            let mut out = vec![];
            while let Some(a) = c.host.next_object(&it)? {
                out.push(self.sub_args(c, &a, dd)?);
            }
            return Ok(out.join(","));
        }
        let core = self.core(c)?;
        if c.host.instance_of(args, &self.n.function)?
            || c.host.instance_of(
                args,
                &if let Some(core) = core {
                    attr::get(c, &core, "Symbol")?
                } else {
                    source_class(c, "sympy.core", "Symbol")?
                },
            )?
            || c.host.instance_of(args, &self.n.derivative)?
        {
            let d = c.call_value(&self.n.dummy, vec![])?;
            put(c, dd, args.clone(), d.clone())?;
            return c.host.to_str(&d);
        }
        c.host.to_str(args)
    }
    fn sub_expr(&self, c: &Ctx<'_>, expr: &Value, dd: &Value) -> Result<Value> {
        let e = if nil(c, &self.n.sympify) {
            expr.clone()
        } else {
            c.call_value(&self.n.sympify, vec![expr.clone()])?
        };
        if c.host.instance_of(&e, &self.n.basic)? {
            return attr::call(c, &e, "xreplace", vec![dd.clone()]);
        }
        if kind(c, &e, "list")? {
            let it = builtin_list_iter(c, &e)?;
            let mut out = vec![];
            while let Some(v) = c.host.next_object(&it)? {
                out.push(self.sub_expr(c, &v, dd)?);
            }
            return c.host.list_value(&Value::List(out));
        }
        Ok(e)
    }
    fn indexes(
        &self,
        c: &Ctx<'_>,
        value: &Value,
        prefix: &[usize],
        out: &mut Vec<Vec<usize>>,
    ) -> Result<()> {
        let it = c.host.iterator(value)?;
        let mut index = 0;
        while let Some(value) = c.host.next_object(&it)? {
            let mut path = prefix.to_vec();
            path.push(index);
            index += 1;
            if self.isiter(c, &value)? {
                self.indexes(c, &value, &path, out)?;
            } else {
                out.push(path);
            }
        }
        Ok(())
    }
}
fn plan(
    c: &Ctx<'_>,
    args: Value,
    expr: Value,
    printer: Value,
    dummify: Value,
    factory: &Value,
) -> Result<String> {
    let f = frame(c, &printer, factory)?;
    let dummify = if !nil(c, &dummify) {
        c.truthy(&dummify)?
    } else {
        let core = f.core(c)?;
        let function = if let Some(core) = &core {
            attr::get(c, core, "Function")?
        } else {
            source_class(c, "sympy.core", "Function")?
        };
        let derivative = if let Some(core) = &core {
            attr::get(c, core, "Derivative")?
        } else {
            source_class(c, "sympy.core", "Derivative")?
        };
        let items = if f.isiter(c, &args)? {
            values(c, &args)?
        } else {
            vec![args.clone()]
        };
        let mut any = false;
        for a in items {
            if c.host.instance_of(&a, &f.n.basic)?
                && c.truthy(&attr::call(
                    c,
                    &a,
                    "atoms",
                    vec![function.clone(), derivative.clone()],
                )?)?
            {
                any = true;
                break;
            }
        }
        any
    };
    if f.isiter(c, &args)? {
        let items = values(c, &args)?;
        let mut nested = false;
        for a in &items {
            if f.isiter(c, a)? {
                nested = true;
                break;
            }
        }
        if nested {
            let mut dummy = vec![];
            for i in 0..items.len() {
                dummy.push(
                    c.host
                        .to_str(&c.call_value(&f.n.dummy, vec![Value::str(&i.to_string())])?)?,
                );
            }
            let mut paths = vec![];
            f.indexes(c, &args, &[], &mut paths)?;
            let indexed: Vec<_> = paths
                .iter()
                .map(|p| {
                    format!(
                        "{}{}",
                        dummy[p[0]],
                        p[1..].iter().map(|i| format!("[{i}]")).collect::<String>()
                    )
                })
                .collect();
            let flat = c.host.list_value(&Value::List(f.n.flatten(c, &args)?))?;
            let inner = plan(c, flat, expr, printer, Value::Bool(dummify), factory)?;
            return Ok(format!(
                "lambda {}: ({inner})({})",
                dummy.join(","),
                indexed.join(",")
            ));
        }
    }
    let dd = dictionary(c)?;
    let args_string = if dummify {
        f.sub_args(c, &args, &dd)?
    } else if let Some(s) = c.string_value(&args) {
        s
    } else if f.isiter(c, &args)? {
        let it = c.host.iterator(&args)?;
        let mut parts = vec![];
        while let Some(a) = c.host.next_object(&it)? {
            parts.push(c.host.to_str(&a)?);
        }
        parts.join(",")
    } else {
        c.host.to_str(&args)?
    };
    let expr = if dummify && !kind(c, &expr, "str")? {
        f.sub_expr(c, &expr, &dd)?
    } else {
        expr
    };
    let printer = if matches!(f.printer, Value::Builtin("lambdarepr")) {
        Printer::Lambda
    } else {
        Printer::Runtime(f.printer.clone())
    };
    let e = recursive(c, &f.n, &printer, &expr)?;
    Ok(format!("lambda {args_string}: ({e})"))
}
pub fn run(c: &Ctx<'_>, a: &crate::bind::Args) -> Result<Value> {
    plan(
        c,
        a.value(0),
        a.value(1),
        a.value(2),
        a.value(3),
        &a.value(4),
    )
    .map(|s| Value::str(&s))
}
