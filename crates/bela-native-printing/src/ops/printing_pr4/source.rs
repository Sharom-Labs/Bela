//! Shared EvaluatorPrinter source planning. Runtime operations below are the
//! caller's real attribute/iteration/printer protocols; source composition and
//! substitution planning are owned here and in bela-printing::lambdify.
use super::protocol::*;
use crate::object::attr;
use crate::{Ctx, Result, Value};
use bela_printing::lambdify as lf;

enum ArgStr {
    Name(String),
    Nested(Vec<ArgStr>),
}
fn unpack(args: &[ArgStr]) -> String {
    format!(
        "[{}]",
        args.iter()
            .map(|arg| match arg {
                ArgStr::Name(s) => s.clone(),
                ArgStr::Nested(args) => unpack(args),
            })
            .collect::<Vec<_>>()
            .join(", ")
    )
}
struct Evaluator<'a, 'b> {
    c: &'a Ctx<'b>,
    n: Names,
    exprrepr: Printer,
    argrepr: Printer,
    dummify: bool,
}
impl<'a, 'b> Evaluator<'a, 'b> {
    fn new(c: &'a Ctx<'b>, printer: Value, dummify: bool, bindings: Value) -> Result<Self> {
        if !nil(c, &bindings) {
            let b = c.host.tuple_items(&bindings)?;
            if b.len() != 10 {
                return Err(bela_core::Error::Type(
                    "expected ten captured runtime bindings".into(),
                )
                .into());
            }
            let mut n = Names::captured(&b[2..9]);
            n.storage_iter = Some(b[9].clone());
            return Ok(Self {
                c,
                n,
                exprrepr: Printer::Runtime(b[0].clone()),
                argrepr: Printer::Runtime(b[1].clone()),
                dummify,
            });
        }
        let lambda =
            c.host
                .module_value("sympy.printing.lambdarepr", "LambdaPrinter", Value::None)?;
        let exprrepr = if nil(c, &printer) && lambda.is_none() {
            Printer::Lambda
        } else {
            let printer = if nil(c, &printer) {
                c.call_value(&lambda, vec![])?
            } else {
                printer
            };
            let printer = if inspect(c, "isfunction", &printer)?
                || c.host.native_function(&printer).is_some()
            {
                printer
            } else {
                let printer = if inspect(c, "isclass", &printer)? {
                    c.call_value(&printer, vec![])?
                } else {
                    printer
                };
                attr::get(c, &printer, "doprint")?
            };
            Printer::Runtime(printer)
        };
        let n = Names::new(c)?;
        let argrepr = if lambda.is_none() {
            Printer::Lambda
        } else {
            Printer::Runtime(attr::get(c, &c.call_value(&lambda, vec![])?, "doprint")?)
        };
        Ok(Self {
            c,
            n,
            exprrepr,
            argrepr,
            dummify,
        })
    }
    fn repr(&self, value: &Value) -> Result<String> {
        self.exprrepr.print(self.c, value)
    }
    fn update(
        &self,
        arg: &Value,
        dummy: &Value,
        cses: &[(Value, Value)],
        dd: &Value,
    ) -> Result<()> {
        let c = self.c;
        put(c, dd, arg.clone(), dummy.clone())?;
        let mut arg = arg.clone();
        for (repl, sub) in cses {
            let map = dictionary(c)?;
            put(c, &map, sub.clone(), repl.clone())?;
            arg = attr::call(c, &arg, "xreplace", vec![map])?;
            put(c, dd, arg.clone(), dummy.clone())?;
        }
        Ok(())
    }
    fn preprocess(
        &self,
        args: &[Value],
        mut expr: Value,
        cses: &[(Value, Value)],
        dd: &Value,
    ) -> Result<(Vec<ArgStr>, Value)> {
        let c = self.c;
        let mut flat = vec![];
        for arg in args {
            if self.n.iterable(c, arg)? {
                flat.extend(self.n.flatten(c, arg)?);
            } else {
                flat.push(arg.clone());
            }
        }
        let dummify = self.dummify
            || flat
                .iter()
                .any(|arg| c.host.instance_of(arg, &self.n.dummy).unwrap_or(false));
        let mut strings: Vec<Option<ArgStr>> = (0..args.len()).map(|_| None).collect();
        for i in ordered_indexes(c, &self.n, args)?.into_iter().rev() {
            let arg = &args[i];
            let s = if self.n.iterable(c, arg)? {
                let inner = values(c, arg)?;
                let (s, e) = self.preprocess(&inner, expr, cses, dd)?;
                expr = e;
                ArgStr::Nested(s)
            } else if self.n.basic(c, arg)? && c.truthy(&attr::get(c, arg, "is_symbol")?)? {
                let mut s = c.host.to_str(arg)?;
                if dummify || !lf::is_safe_ident(&s) {
                    let mut dummy = self.n.dummy(c)?;
                    if c.host.instance_of(&expr, &self.n.expr)?
                        && let Some(e) = c.host.native_expression(&expr)?
                    {
                        let name = c.string(&attr::get(c, &dummy, "name")?, "name")?;
                        dummy = Value::Expr(c.core.symbol(&lf::unique_name(&name, &e)));
                    }
                    s = self.argrepr.print(c, &dummy)?;
                    self.update(arg, &dummy, cses, dd)?;
                    expr = self.subexpr(&expr, dd)?;
                }
                ArgStr::Name(s)
            } else if dummify
                || c.host.instance_of(arg, &self.n.function)?
                || c.host.instance_of(arg, &self.n.derivative)?
            {
                let dummy = self.n.dummy(c)?;
                let s = self.argrepr.print(c, &dummy)?;
                self.update(arg, &dummy, cses, dd)?;
                expr = self.subexpr(&expr, dd)?;
                ArgStr::Name(s)
            } else {
                ArgStr::Name(c.host.to_str(arg)?)
            };
            strings[i] = Some(s);
        }
        Ok((
            strings
                .into_iter()
                .map(|s| s.expect("every argument"))
                .collect(),
            expr,
        ))
    }
    fn subexpr(&self, expr: &Value, dd: &Value) -> Result<Value> {
        let c = self.c;
        let e = self.n.sympify(c, expr).unwrap_or_else(|_| expr.clone());
        if let Some(replace) = c.host.optional_attribute(&e, "xreplace")?
            && !kind(c, &e, "list")?
            && !kind(c, &e, "tuple")?
            && !kind(c, &e, "dict")?
        {
            return c.call_value(&replace, vec![dd.clone()]);
        }
        if kind(c, &e, "dict")? {
            let out = dictionary(c)?;
            let it = self.n.dict_iter(c, &e)?.expect("dictionary storage");
            while let Some(pair) = c.host.next_object(&it)? {
                let pair = c.host.tuple_items(&pair)?;
                put(
                    c,
                    &out,
                    self.subexpr(&pair[0], dd)?,
                    self.subexpr(&pair[1], dd)?,
                )?;
            }
            return Ok(out);
        }
        if kind(c, &e, "tuple")? {
            let items = c
                .host
                .tuple_items(&e)?
                .iter()
                .map(|arg| self.subexpr(arg, dd))
                .collect::<Result<Vec<_>>>()?;
            return c.host.tuple_value(&Value::Tuple(items));
        }
        if kind(c, &e, "list")? {
            let it = builtin_list_iter(c, &e)?;
            let mut items = vec![];
            while let Some(arg) = c.host.next_object(&it)? {
                items.push(self.subexpr(&arg, dd)?);
            }
            return c.host.list_value(&Value::List(items));
        }
        Ok(e)
    }
    fn handle_subs(
        &self,
        expr: &Value,
        out: &mut Vec<(bela_core::Expr, bela_core::Expr)>,
    ) -> Result<Value> {
        let c = self.c;
        if let Some(e) = c.host.native_expression(expr)? {
            return Ok(Value::Expr(lf::handle_subs(&e, out)?));
        }
        if c.host.instance_of(expr, &self.n.matrix_base)? {
            return Ok(expr.clone());
        }
        if self.n.iterable(c, expr)? {
            let it = c.host.iterator(expr)?;
            let mut items = vec![];
            while let Some(arg) = c.host.next_object(&it)? {
                items.push(self.handle_subs(&arg, out)?);
            }
            let list = c.host.list_value(&Value::List(items))?;
            return c.call_value(&c.host.class_of(expr)?, vec![list]);
        }
        Ok(expr.clone())
    }
    fn doprint(
        &self,
        name: &str,
        args: &Value,
        expr: Value,
        cses: &[(Value, Value)],
    ) -> Result<String> {
        let c = self.c;
        let args = if self.n.iterable(c, args)? {
            values(c, args)?
        } else {
            vec![args.clone()]
        };
        let dd = dictionary(c)?;
        let (argstrs, expr, subexprs) = if cses.is_empty() {
            let (a, e) = self.preprocess(&args, expr, cses, &dd)?;
            (a, e, vec![])
        } else {
            let mut exprs = vec![expr];
            exprs.extend(cses.iter().map(|(_, e)| e.clone()));
            let list = c.host.list_value(&Value::List(exprs))?;
            let (a, e) = self.preprocess(&args, list, cses, &dd)?;
            let mut all = values(c, &e)?;
            let rest = all.split_off(1);
            (a, all.remove(0), rest)
        };
        let mut funcargs = vec![];
        let mut body = vec![];
        for arg in &argstrs {
            match arg {
                ArgStr::Name(s) => funcargs.push(s.clone()),
                ArgStr::Nested(args) => {
                    let d = self.argrepr.print(c, &self.n.dummy(c)?)?;
                    body.push(lf::unpacking(&unpack(args), &d));
                    funcargs.push(d);
                }
            }
        }
        for ((symbol, _), value) in cses.iter().zip(&subexprs) {
            if nil(c, value) {
                body.push(format!("del {}", self.repr(symbol)?));
            } else {
                body.push(format!("{} = {}", self.repr(symbol)?, self.repr(value)?));
            }
        }
        let mut subs = vec![];
        let expr = self.handle_subs(&expr, &mut subs)?;
        for (lhs, rhs) in subs {
            body.push(format!(
                "{} = {}",
                self.repr(&Value::Expr(lhs))?,
                self.repr(&Value::Expr(rhs))?
            ));
        }
        body.push(lf::return_line(&recursive(
            c,
            &self.n,
            &self.exprrepr,
            &expr,
        )?));
        Ok(lf::function_source(name, &funcargs, &body))
    }
}
pub fn source(c: &Ctx<'_>, a: &crate::bind::Args) -> Result<Value> {
    let name = c.string(&a.value(0), "funcname")?;
    let ev = Evaluator::new(c, a.value(3), c.truthy(&a.value(4))?, a.value(6))?;
    let mut pairs = vec![];
    let cses = a.value(5);
    if !nil(c, &cses) {
        let it = c.host.iterator(&cses)?;
        while let Some(pair) = c.host.next_object(&it)? {
            let pair = c.host.iterator(&pair)?;
            let s = c.host.next_object(&pair)?.unwrap_or(Value::None);
            let e = c.host.next_object(&pair)?.unwrap_or(Value::None);
            pairs.push((s, e));
        }
    }
    ev.doprint(&name, &a.value(1), a.value(2), &pairs)
        .map(|s| Value::str(&s))
}
