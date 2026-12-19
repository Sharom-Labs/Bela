//! Runtime policy for the engine-owned holonomic series algorithms.
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, NativeError, Result, Value};
use std::sync::Arc;
use bela_core::{Error as CoreError, Expr};
use bela_holonomic::sequence::SeqSol;
use bela_holonomic::series::{HfSeries, HyperOut, Limits, Series, SeriesHost, SeriesOut, Solved};
use bela_holonomic::{Alg, Base, Error, Hf, Ics, Op as Differential, Val};
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub fn host_error(error: NativeError) -> Error {
    Error::Core(error.into_core())
}
fn values(exprs: &[Expr]) -> Value {
    Value::List(exprs.iter().cloned().map(Value::Expr).collect())
}
fn invoke(
    c: &Ctx<'_>,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    use bela_core::Func;
    match name {
        "Symbol" => {
            let name = c.string(&args[0], "name")?;
            let assumptions = kwargs
                .iter()
                .map(|(k, v)| {
                    let fact = bela_core::assume::Fact::from_name(k)
                        .ok_or_else(|| CoreError::Type(format!("unknown assumption {k}")))?;
                    Ok((fact, c.host.truthy(v)?))
                })
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(c.core.symbol_with(&name, &assumptions)?));
        }
        "rf" | "gamma" => {
            let exprs = args
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(c.core.func(
                if name == "rf" {
                    Func::RisingFactorial
                } else {
                    Func::Gamma
                },
                &exprs,
            )?));
        }
        "hyper" => {
            let ap = c.core.tuple(&expressions(c, &args[0])?)?;
            let bq = c.core.tuple(&expressions(c, &args[1])?)?;
            return Ok(Value::Expr(
                c.core
                    .func(Func::Hyper, &[ap, bq, c.sympify_expr(&args[2])?])?,
            ));
        }
        "meijerg" => {
            let mut groups = Vec::new();
            for pair in args[..4].chunks(2) {
                let a = c.core.tuple(&expressions(c, &pair[0])?)?;
                let b = c.core.tuple(&expressions(c, &pair[1])?)?;
                groups.push(c.core.tuple(&[a, b])?);
            }
            groups.push(c.sympify_expr(&args[4])?);
            return Ok(Value::Expr(c.core.func(Func::Meijerg, &groups)?));
        }
        "Order" => {
            return Ok(Value::Expr(c.core.order(
                &c.sympify_expr(&args[0])?,
                Some(&[(c.sympify_expr(&args[1])?, c.core.zero())]),
            )?));
        }
        _ => (),
    }
    let op = crate::ops::find(name)
        .ok_or_else(|| CoreError::Unsupported(format!("holonomic helper {name}")))?;
    op.run(c, &crate::bind::bind(op, args, kwargs)?)
}
fn global(
    c: &Ctx<'_>,
    module: &str,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let native_kw = kwargs.clone();
    base::call_global(c, module, name, args, kwargs, |c, args| {
        invoke(c, name, args, native_kw)
    })
}
fn expressions(c: &Ctx<'_>, value: &Value) -> Result<Vec<Expr>> {
    let it = iter::of(c, value)?;
    let mut out = Vec::new();
    while let Some(v) = c.host.next_item(&it)? {
        out.push(c.sympify_expr(&v)?);
    }
    Ok(out)
}
fn pairs(c: &Ctx<'_>, value: &Value) -> Result<Vec<(Expr, Expr)>> {
    let items = attr::call(c, value, "items", vec![])?;
    let it = iter::of(c, &items)?;
    let mut out = Vec::new();
    while let Some(pair) = c.host.next_item(&it)? {
        let pair = iter::items(c, &pair)?;
        out.push((c.sympify_expr(&pair[0])?, c.sympify_expr(&pair[1])?));
    }
    Ok(out)
}
fn integer_value(c: &Ctx<'_>, e: &Expr) -> Result<Value> {
    let value = Value::Expr(e.clone());
    if !c.host.exports_containers() {
        return c.host.int(&value).map(Value::Int);
    }
    attr::call(c, &value, "__int__", vec![])
}
pub struct Runtime<'a, 'h>(pub &'a Ctx<'h>);
impl SeriesHost for Runtime<'_, '_> {
    fn symbol(&self, name: &str, assumptions: &[(&str, bool)]) -> bela_holonomic::Result<Expr> {
        let c = self.0;
        let result = global(
            c,
            "sympy",
            "Symbol",
            vec![Value::str(name)],
            assumptions
                .iter()
                .map(|(k, v)| ((*k).into(), Value::Bool(*v)))
                .collect(),
        );
        result.and_then(|v| c.sympify_expr(&v)).map_err(host_error)
    }
    fn call(&self, name: &str, args: &[Expr]) -> bela_holonomic::Result<Expr> {
        let c = self.0;
        global(
            c,
            "sympy",
            name,
            args.iter().cloned().map(Value::Expr).collect(),
            vec![],
        )
        .and_then(|v| c.sympify_expr(&v))
        .map_err(host_error)
    }
    fn method(&self, value: &Expr, name: &str, args: &[Expr]) -> bela_holonomic::Result<Expr> {
        let c = self.0;
        attr::call(
            c,
            &Value::Expr(value.clone()),
            name,
            args.iter().cloned().map(Value::Expr).collect(),
        )
        .and_then(|v| c.sympify_expr(&v))
        .map_err(host_error)
    }
    fn solve(&self, equations: &[Expr], unknowns: &[Expr]) -> bela_holonomic::Result<Solved> {
        let c = self.0;
        let run = || -> Result<Solved> {
            let mut args = vec![values(equations)];
            args.extend(unknowns.iter().cloned().map(Value::Expr));
            let result = global(c, "sympy", "solve", args, vec![])?;
            let dict = base::global_value(c, "builtins", "dict", Value::Class("dict".into()))?;
            if c.host.instance_of(&result, &dict)? {
                return Ok(Solved::Dict(pairs(c, &result)?));
            }
            let it = iter::of(c, &result)?;
            let mut out = Vec::new();
            while let Some(item) = c.host.next_item(&it)? {
                if c.host.instance_of(&item, &dict)? {
                    out.push(pairs(c, &item)?);
                }
            }
            Ok(Solved::List(out))
        };
        run().map_err(host_error)
    }
    fn ordered(&self, exprs: &[Expr]) -> bela_holonomic::Result<Vec<Expr>> {
        let c = self.0;
        global(c, "sympy", "ordered", vec![values(exprs)], vec![])
            .and_then(|v| expressions(c, &v))
            .map_err(host_error)
    }
    fn sorted_indices(&self, keys: &[Expr]) -> bela_holonomic::Result<Vec<usize>> {
        let c = self.0;
        let run = || -> Result<Vec<usize>> {
            if c.host.exports_containers() {
                let items = Value::List(
                    keys.iter()
                        .enumerate()
                        .map(|(i, e)| {
                            Value::Tuple(vec![Value::Expr(e.clone()), Value::int(i as i64)])
                        })
                        .collect(),
                );
                let key = global(c, "operator", "itemgetter", vec![Value::int(0)], vec![])?;
                let result = global(
                    c,
                    "builtins",
                    "sorted",
                    vec![items],
                    vec![("key".into(), key)],
                )?;
                return iter::items(c, &result)?
                    .iter()
                    .map(|item| {
                        let index = slot::get_item(c, item, &Value::int(1))?;
                        crate::context::readers::usize_of(c, &index)
                    })
                    .collect();
            }
            let mut indices: Vec<usize> = Vec::new();
            for i in 0..keys.len() {
                let mut j = indices.len();
                while j > 0
                    && c.host.compare(
                        "<",
                        &Value::Expr(keys[i].clone()),
                        &Value::Expr(keys[indices[j - 1]].clone()),
                    )?
                {
                    j -= 1;
                }
                indices.insert(j, i);
            }
            Ok(indices)
        };
        run().map_err(host_error)
    }
    fn minimum(&self, exprs: &[Expr]) -> bela_holonomic::Result<Expr> {
        let c = self.0;
        let run = || -> Result<Expr> {
            if c.host.exports_containers() {
                return global(c, "builtins", "min", vec![values(exprs)], vec![])
                    .and_then(|v| c.sympify_expr(&v));
            }
            let mut best = exprs.first().cloned().ok_or_else(|| {
                CoreError::InvalidArgument("min() arg is an empty sequence".into())
            })?;
            for value in &exprs[1..] {
                if c.host
                    .compare("<", &Value::Expr(value.clone()), &Value::Expr(best.clone()))?
                {
                    best = value.clone();
                }
            }
            Ok(best)
        };
        run().map_err(host_error)
    }
    fn equal_valued(&self, a: &Expr, b: &Expr) -> bela_holonomic::Result<bool> {
        let c = self.0;
        global(
            c,
            "sympy.core.numbers",
            "equal_valued",
            vec![Value::Expr(a.clone()), Value::Expr(b.clone())],
            vec![],
        )
        .and_then(|v| c.host.truthy(&v))
        .map_err(host_error)
    }
    fn int_valued(&self, e: &Expr) -> bool {
        use bela_core::{Node, Number};
        match e.node() {
            Node::Number(Number::Integer(_)) => true,
            Node::Number(Number::Float(_)) => {
                let c = self.0;
                let run = || -> Result<bool> {
                    let mpf = attr::get(c, &Value::Expr(e.clone()), "_mpf_")?;
                    let exp = slot::get_item(c, &mpf, &Value::int(2))?;
                    Ok(c.index(&exp, "exponent")? >= 0)
                };
                run().unwrap_or(false)
            }
            _ => false,
        }
    }
    fn integer(&self, e: &Expr) -> bela_holonomic::Result<i64> {
        let c = self.0;
        integer_value(c, e)
            .and_then(|v| c.index(&v, "integer"))
            .map_err(host_error)
    }
    fn less(&self, a: &Expr, b: &Expr) -> bela_holonomic::Result<bool> {
        self.0
            .host
            .compare("<", &Value::Expr(a.clone()), &Value::Expr(b.clone()))
            .map_err(host_error)
    }
    fn ge_zero(&self, e: &Expr) -> bela_holonomic::Result<bool> {
        self.0
            .host
            .compare(">=", &Value::Expr(e.clone()), &Value::int(0))
            .map_err(host_error)
    }
    fn le_zero(&self, e: &Expr) -> bela_holonomic::Result<bool> {
        self.0
            .host
            .compare("<=", &Value::Expr(e.clone()), &Value::int(0))
            .map_err(host_error)
    }
    fn integer_equal(&self, e: &Expr) -> bela_holonomic::Result<bool> {
        let c = self.0;
        integer_value(c, e)
            .and_then(|v| c.host.eq(&v, &Value::Expr(e.clone())))
            .map_err(host_error)
    }
    fn as_real_imag(&self, e: &Expr) -> bela_holonomic::Result<(Expr, Expr)> {
        let c = self.0;
        let run = || -> Result<(Expr, Expr)> {
            let pair = attr::call(c, &Value::Expr(e.clone()), "as_real_imag", vec![])?;
            Ok((
                c.sympify_expr(&slot::get_item(c, &pair, &Value::int(0))?)?,
                c.sympify_expr(&slot::get_item(c, &pair, &Value::int(1))?)?,
            ))
        };
        run().map_err(host_error)
    }
    fn hyper(&self, ap: &[Expr], bq: &[Expr], z: &Expr) -> bela_holonomic::Result<Expr> {
        let c = self.0;
        global(
            c,
            "sympy",
            "hyper",
            vec![values(ap), values(bq), Value::Expr(z.clone())],
            vec![],
        )
        .and_then(|v| c.sympify_expr(&v))
        .map_err(host_error)
    }
    fn hyper_args(&self, e: &Expr) -> bela_holonomic::Result<(Vec<Expr>, Vec<Expr>, Expr)> {
        let c = self.0;
        let value = Value::Expr(e.clone());
        let run = || -> Result<_> {
            let ap = expressions(c, &attr::get(c, &value, "ap")?)?;
            let bq = expressions(c, &attr::get(c, &value, "bq")?)?;
            let args = attr::get(c, &value, "args")?;
            Ok((
                ap,
                bq,
                c.sympify_expr(&slot::get_item(c, &args, &Value::int(2))?)?,
            ))
        };
        run().map_err(host_error)
    }
    fn meijerg(&self, an: &[Expr], bmq: &[Expr], z: &Expr) -> bela_holonomic::Result<Expr> {
        let c = self.0;
        let tuple = |e: &[Expr]| Value::Tuple(e.iter().cloned().map(Value::Expr).collect());
        global(
            c,
            "sympy",
            "meijerg",
            vec![
                tuple(an),
                tuple(&[]),
                tuple(&[c.core.zero()]),
                tuple(bmq),
                Value::Expr(z.clone()),
            ],
            vec![],
        )
        .and_then(|v| c.sympify_expr(&v))
        .map_err(host_error)
    }
    fn order(&self, power: &Expr, x: &Expr) -> bela_holonomic::Result<Expr> {
        self.call("Order", &[power.clone(), x.clone()])
    }
    fn is_series_error(&self, error: &Error) -> bool {
        if matches!(error, Error::NotHyperSeries(..)) {
            return true;
        }
        let Error::Core(error) = error else {
            return false;
        };
        let native = NativeError::from(error.clone());
        ["NotHyperSeriesError", "NotPowerSeriesError"]
            .iter()
            .any(|name| {
                let class = base::global_value(
                    self.0,
                    "sympy.holonomic.holonomicerrors",
                    name,
                    Value::Class((*name).into()),
                );
                class
                    .and_then(|class| self.0.host.exception_matches(&native, &class))
                    .unwrap_or(false)
            })
    }
    fn evalf_at(
        &self,
        f: &Hf,
        point: &Expr,
        derivatives: bool,
    ) -> bela_holonomic::Result<Vec<Expr>> {
        let value = super::slim_ho1_numeric::single(self.0, f, point, "RK4", 0.05, derivatives)?;
        if derivatives {
            expressions(self.0, &value).map_err(host_error)
        } else {
            self.0
                .sympify_expr(&value)
                .map(|v| vec![v])
                .map_err(host_error)
        }
    }
    fn convert(
        &self,
        func: &Expr,
        x: &Expr,
        x0: &Expr,
        lenics: Option<usize>,
        domain: &bela_polys::domain::Dom,
    ) -> bela_holonomic::Result<Hf> {
        // The old codec reads this attribute even with an explicit domain.
        let symbols =
            attr::get(self.0, &Value::Expr(func.clone()), "free_symbols").map_err(host_error)?;
        expressions(self.0, &symbols).map_err(host_error)?;
        bela_holonomic::convert::expr_to_holonomic(func, x, x0, Ics::None, lenics, domain, true)
    }
}

/// Stable record codec: (coefficients, x, x0, initial conditions, domain).
pub fn encode(f: &Hf) -> Value {
    let y0 = super::holonomic_policy::initial_value(&f.y0);
    Value::Tuple(vec![
        values(
            &f.ann
                .coeffs
                .iter()
                .map(|p| f.base().to_sympy(p))
                .collect::<Vec<_>>(),
        ),
        Value::Expr(f.x.clone()),
        Value::Expr(f.x0.clone()),
        y0,
        Value::Domain(f.base().k.clone()),
    ])
}
pub fn decode(c: &Ctx<'_>, value: &Value) -> Result<Hf> {
    // Holonomic polynomials and recurrence builders use the engine's global
    // context. Import C-owned inputs at this codec boundary, not mid-series.
    let global = Ctx::new(bela_core::Context::global(), c.host);
    let c = if c.host.exports_containers() {
        c
    } else {
        &global
    };
    let data = iter::items(c, value)?;
    if data.len() != 5 {
        return Err(CoreError::Type("expected (coefficients, x, x0, y0, domain)".into()).into());
    }
    let domain = bela_native_poly_values::value_policy::domain(c, &data[4])?
        .ok_or_else(|| CoreError::Type("expected a coefficient domain".into()))?;
    let x = c.sympify_expr(&data[1])?;
    let base = Base::with_gen(&domain, &x).map_err(engine_error)?;
    let alg = Arc::new(Alg {
        base,
        gen_symbol: c.core.symbol("Dx"),
        shift: false,
    });
    let coefficients = expressions(c, &data[0])?
        .iter()
        .map(|e| alg.base.from_sympy(e).map_err(engine_error))
        .collect::<Result<Vec<_>>>()?;
    if coefficients.is_empty() {
        return Err(CoreError::Type("empty annihilator".into()).into());
    }
    let initial = &data[3];
    let y0 = if initial.is_none() {
        Ics::None
    } else {
        let dict = base::global_value(c, "builtins", "dict", Value::Class("dict".into()))?;
        if c.host.instance_of(initial, &dict)? {
            let items = attr::call(c, initial, "items", vec![])?;
            let mut pairs = Vec::new();
            for pair in iter::items(c, &items)? {
                let pair = iter::items(c, &pair)?;
                pairs.push((c.sympify_expr(&pair[0])?, expressions(c, &pair[1])?));
            }
            Ics::Dict(pairs)
        } else if c.host.exact_unpack_items(initial)?.is_some() {
            Ics::List(expressions(c, initial)?)
        } else {
            Ics::Other(c.sympify_expr(initial)?)
        }
    };
    Ok(Hf::new(
        Differential::new(coefficients, &alg),
        &x,
        c.sympify_expr(&data[2])?,
        y0,
    ))
}
fn series_value(out: SeriesOut) -> Value {
    match out {
        SeriesOut::E(e) => Value::Expr(e),
        SeriesOut::Coeffs(v) => values(&v),
        SeriesOut::List(v) => Value::List(v.into_iter().map(series_value).collect()),
    }
}
fn hyper_value(out: HyperOut) -> Value {
    match out {
        HyperOut::E(e) => Value::Expr(e),
        HyperOut::List(v) => Value::List(
            v.iter()
                .map(|row| Value::Tuple(row.iter().cloned().map(Value::Expr).collect()))
                .collect(),
        ),
    }
}
fn sequences(out: Vec<SeqSol>) -> Value {
    Value::List(
        out.into_iter()
            .map(|s| {
                Value::Tuple(vec![
                    values(
                        &s.seq
                            .rec
                            .coeffs
                            .iter()
                            .map(|p| s.seq.rec.base().to_sympy(p))
                            .collect::<Vec<_>>(),
                    ),
                    Value::Expr(s.seq.n().clone()),
                    Value::Domain(s.seq.rec.base().k.clone()),
                    values(&s.seq.u0),
                    s.p.map(Value::Expr).unwrap_or(Value::None),
                    s.n0.map(Value::int).unwrap_or(Value::None),
                ])
            })
            .collect(),
    )
}
fn argument(c: &Ctx<'_>, v: &Value, n: usize) -> Result<Vec<Value>> {
    let args = iter::items(c, v)?;
    if args.len() != n {
        return Err(CoreError::Type(format!("expected {n} method arguments")).into());
    }
    Ok(args)
}
struct NativeFunctionHost;
impl bela_holonomic::Host for NativeFunctionHost {
    fn change_ics(&self, f: &Hf, b: &Expr, lenics: Option<usize>) -> bela_holonomic::Result<Hf> {
        crate::iter_host::iter_ctx(|c| Series::new(f, &Runtime(c)).change_ics(b, lenics))
    }
}
fn dispatch(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let global = Ctx::new(bela_core::Context::global(), c.host);
    let c = if c.host.exports_containers() {
        c
    } else {
        &global
    };
    // Existing Python registration already owns this once-only hook there.
    // A C-only process installs the native implementation instead.
    bela_holonomic::set_host(Box::new(NativeFunctionHost));
    let f = decode(c, &a.value(0))?;
    let method = c.string(&a.value(1), "method")?;
    let arg = a.value(2);
    let runtime = Runtime(c);
    let series = Series::new(&f, &runtime);
    let boolean = |v: &Value| c.host.strict_bool(v, "flag");
    match method.as_str() {
        "to_sequence" => series
            .to_sequence(boolean(&arg)?)
            .map(sequences)
            .map_err(engine_error),
        "frobenius" => series
            .frobenius(boolean(&arg)?)
            .map(sequences)
            .map_err(engine_error),
        "series" => {
            let args = argument(c, &arg, 3)?;
            series
                .series(
                    c.index(&args[0], "n")?,
                    boolean(&args[1])?,
                    boolean(&args[2])?,
                    None,
                )
                .map(series_value)
                .map_err(engine_error)
        }
        "to_hyper" => series
            .to_hyper(boolean(&arg)?, None)
            .map(hyper_value)
            .map_err(engine_error),
        "to_expr" => series.to_expr().map(Value::Expr).map_err(engine_error),
        "to_meijerg" => series.to_meijerg().map(Value::Expr).map_err(engine_error),
        "change_x" => series
            .change_x(&c.sympify_expr(&arg)?)
            .map(|f| encode(&f))
            .map_err(engine_error),
        "change_ics" => {
            let args = argument(c, &arg, 2)?;
            let lenics = if args[1].is_none() {
                None
            } else {
                Some(crate::context::readers::usize_of(c, &args[1])?)
            };
            series
                .change_ics(&c.sympify_expr(&args[0])?, lenics)
                .map(|f| encode(&f))
                .map_err(engine_error)
        }
        "integrate" => {
            let args = argument(c, &arg, 2)?;
            let limits = if args[0].is_none() {
                Limits::Var
            } else {
                Limits::Tuple(expressions(c, &args[0])?)
            };
            series
                .integrate(&limits, boolean(&args[1])?)
                .map(|v| match v {
                    Val::F(f) => encode(&f),
                    Val::E(e) => Value::Expr(e),
                })
                .map_err(engine_error)
        }
        _ => Err(
            CoreError::InvalidArgument(format!("unknown holonomic series method {method:?}"))
                .into(),
        ),
    }
}
fn repr_function(f: &Hf) -> String {
    let c = crate::protocols::native_ctx();
    let string = |v: Value| c.host.to_str(&v).unwrap_or_default();
    if f.have_init_cond() {
        let data = encode(f);
        let Value::Tuple(data) = data else {
            unreachable!()
        };
        format!(
            "HolonomicFunction({}, {}, {}, {})",
            f.ann.to_str(),
            string(Value::Expr(f.x.clone())),
            string(Value::Expr(f.x0.clone())),
            string(data[3].clone())
        )
    } else {
        format!(
            "HolonomicFunction({}, {})",
            f.ann.to_str(),
            string(Value::Expr(f.x.clone()))
        )
    }
}
pub fn engine_error(error: Error) -> NativeError {
    match error {
        Error::NotHyperSeries(f, x) => {
            let function = repr_function(&f);
            NativeError::Raised {
                module: "sympy.holonomic.holonomicerrors",
                class: "NotHyperSeriesError",
                message: format!(
                    "Power series expansion of {function} about {x} is not hypergeometric"
                ),
                args: vec![Value::str(&function), Value::Expr(x)],
            }
        }
        Error::Singularity(f, x) => {
            let function = repr_function(&f);
            NativeError::Raised {
                module: "sympy.holonomic.holonomicerrors",
                class: "SingularityError",
                message: format!("{function} has a singularity at {x}."),
                args: vec![Value::str(&function), Value::Expr(x)],
            }
        }
        error => bela_holonomic::api::core_error(error).into(),
    }
}
pub static FUNCTION: Op = Op::function(
    "_slim_ho1_function",
    "sympy_bela._runtime._slim_ho1_function",
    &[
        pos("record", Ty::Any),
        pos("method", Ty::Str),
        pos("argument", Ty::Any),
    ],
    Ty::Any,
    dispatch,
);
crate::register_ops! { FUNCTION, CONVERT }

fn is_none(c: &Ctx<'_>, v: &Value) -> bool {
    v.is_none() || c.host.same_object(v, &Value::None)
}
fn builtin_instance(c: &Ctx<'_>, v: &Value, name: &str) -> Result<bool> {
    c.host.instance_of(
        v,
        &base::global_value(c, "builtins", name, Value::Class(name.into()))?,
    )
}
/// Primitive initial-condition codec shared with the Python class views.
pub fn initial_conditions(c: &Ctx<'_>, v: &Value) -> Result<Ics> {
    if is_none(c, v) {
        return Ok(Ics::None);
    }
    if builtin_instance(c, v, "dict")? {
        let items = base::call_on_class(
            c,
            base::Base::Named("builtins", "dict"),
            "items",
            vec![v.clone()],
            vec![],
        )?;
        let it = iter::of(c, &items)?;
        let mut out = Vec::new();
        while let Some(pair) = c.host.next_item(&it)? {
            let pair = iter::items(c, &pair)?;
            let vals = if builtin_instance(c, &pair[1], "list")?
                || builtin_instance(c, &pair[1], "tuple")?
            {
                expressions(c, &pair[1])?
            } else {
                vec![c.sympify_expr(&pair[1])?]
            };
            out.push((c.sympify_expr(&pair[0])?, vals));
        }
        return Ok(Ics::Dict(out));
    }
    if builtin_instance(c, v, "list")? || builtin_instance(c, v, "tuple")? {
        return Ok(Ics::List(expressions(c, v)?));
    }
    Ok(Ics::Other(c.sympify_expr(v)?))
}
/// Preserve the runtime's free-symbol iteration order when choosing the
/// variable and adjoining the remaining symbols to the coefficient field.
#[allow(clippy::too_many_arguments)]
pub fn convert_expression(
    c: &Ctx<'_>,
    func: &Expr,
    x: Option<&Expr>,
    x0: &Expr,
    y0: Ics,
    lenics: Option<usize>,
    domain: Option<bela_polys::domain::Dom>,
    initcond: bool,
) -> bela_holonomic::Result<Hf> {
    convert_expression_with_domain(c, func, x, x0, y0, lenics, domain, initcond, &|v| {
        domain_value(c, v)
    })
}
fn domain_value(c: &Ctx<'_>, value: &Value) -> Result<bela_polys::domain::Dom> {
    bela_native_poly_values::value_policy::domain(c, value)?
        .ok_or_else(|| CoreError::Type("expected a coefficient domain".into()).into())
}
#[allow(clippy::too_many_arguments)]
fn convert_expression_with_domain(
    c: &Ctx<'_>,
    func: &Expr,
    x: Option<&Expr>,
    x0: &Expr,
    y0: Ics,
    lenics: Option<usize>,
    domain: Option<bela_polys::domain::Dom>,
    initcond: bool,
    domain_codec: &dyn Fn(&Value) -> Result<bela_polys::domain::Dom>,
) -> bela_holonomic::Result<Hf> {
    let select = || -> Result<_> {
        let mut syms = expressions(
            c,
            &attr::get(c, &Value::Expr(func.clone()), "free_symbols")?,
        )?;
        let x = match x {
            None if syms.len() == 1 => syms.pop().unwrap(),
            None => {
                return Err(CoreError::InvalidArgument(
                    "Specify the variable for the function".into(),
                )
                .into());
            }
            Some(x) => {
                syms.retain(|s| s != x);
                x.clone()
            }
        };
        let domain = match domain {
            Some(domain) => domain,
            None => {
                let float = base::global_value(c, "sympy", "Float", Value::Class("Float".into()))?;
                let has = attr::call(c, &Value::Expr(func.clone()), "has", vec![float])?;
                let (name, native) = if c.host.truthy(&has)? {
                    ("RR", bela_polys::domain::Dom::RR(53))
                } else {
                    ("QQ", bela_polys::domain::Dom::QQ)
                };
                let mut domain = base::global_value(c, "sympy", name, Value::Domain(native))?;
                if !c.host.exports_containers()
                    && let Some(domain) = bela_native_poly_values::models::transport::domain(&(&domain))
                {
                    if syms.is_empty() {
                        domain.clone()
                    } else {
                        let gens = syms.iter().map(|s| c.core.expr_gen(s)).collect();
                        bela_polys::domain::Dom::Poly(bela_polys::rings::PolyRing::new(
                            gens,
                            domain.clone(),
                        ))
                        .get_field()
                    }
                } else {
                    if !syms.is_empty() {
                        domain = slot::get_item(c, &domain, &values(&syms))?;
                        domain = attr::call(c, &domain, "get_field", vec![])?;
                    }
                    domain_codec(&domain)?
                }
            }
        };
        Ok((x, domain))
    };
    let (x, domain) = select().map_err(host_error)?;
    bela_holonomic::convert::expr_to_holonomic(func, &x, x0, y0, lenics, &domain, initcond)
}
#[allow(clippy::too_many_arguments)]
pub fn expression_constructor(
    c: &Ctx<'_>,
    func: &Value,
    x: Option<&Value>,
    x0: Option<&Value>,
    y0: Option<&Value>,
    lenics: Option<usize>,
    domain: Option<&Value>,
    initcond: bool,
) -> bela_holonomic::Result<Hf> {
    expression_constructor_with_domain(c, func, x, x0, y0, lenics, domain, initcond, &|v| {
        domain_value(c, v)
    })
}
/// A primitive domain codec keeps binding-specific downcast failures exact,
/// without moving conversion order or coefficient-field policy into a binding.
#[allow(clippy::too_many_arguments)]
pub fn expression_constructor_with_domain(
    c: &Ctx<'_>,
    func: &Value,
    x: Option<&Value>,
    x0: Option<&Value>,
    y0: Option<&Value>,
    lenics: Option<usize>,
    domain: Option<&Value>,
    initcond: bool,
    domain_codec: &dyn Fn(&Value) -> Result<bela_polys::domain::Dom>,
) -> bela_holonomic::Result<Hf> {
    bela_holonomic::set_host(Box::new(NativeFunctionHost));
    let prepare = || -> Result<_> {
        let x = x
            .filter(|v| !is_none(c, v))
            .map(|v| c.sympify_expr(v))
            .transpose()?;
        if x0.is_some_and(|v| is_none(c, v))
            && initcond
            && !y0.map_or(Ok(false), |v| c.host.truthy(v))?
        {
            let f = if c.host.exports_containers() {
                global(c, "sympy", "sympify", vec![func.clone()], vec![])?
            } else {
                c.sympify(func)?
            };
            let var = match &x {
                Some(x) => Value::Expr(x.clone()),
                None => {
                    let symbols = iter::of(c, &attr::get(c, &f, "free_symbols")?)?;
                    match c.host.next_item(&symbols)? {
                        Some(v) => v,
                        None => global(c, "sympy", "Symbol", vec![Value::str("x")], vec![])?,
                    }
                }
            };
            attr::call(c, &f, "subs", vec![var, Value::None])?;
        }
        let x0 = x0
            .filter(|v| !is_none(c, v))
            .map(|v| c.sympify_expr(v))
            .transpose()?
            .unwrap_or_else(|| c.core.zero());
        let y0 = y0
            .map(|v| initial_conditions(c, v))
            .transpose()?
            .unwrap_or(Ics::None);
        let domain = domain
            .filter(|v| !is_none(c, v))
            .map(domain_codec)
            .transpose()?;
        Ok((c.sympify_expr(func)?, x, x0, y0, domain))
    };
    let (func, x, x0, y0, domain) = prepare().map_err(host_error)?;
    convert_expression_with_domain(
        c,
        &func,
        x.as_ref(),
        &x0,
        y0,
        lenics,
        domain,
        initcond,
        domain_codec,
    )
}
pub static CONVERT: Op = Op::function(
    "_slim_ho1_convert",
    "sympy_bela._runtime._slim_ho1_convert",
    &[
        pos("func", Ty::Any),
        crate::op::opt("x", Ty::Any, crate::op::Lit::None),
        crate::op::opt("x0", Ty::Any, crate::op::Lit::Int(0)),
        crate::op::opt("y0", Ty::Any, crate::op::Lit::None),
        crate::op::opt("lenics", Ty::Any, crate::op::Lit::None),
        crate::op::opt("domain", Ty::Any, crate::op::Lit::None),
        crate::op::opt("initcond", Ty::Any, crate::op::Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| {
        let lenics = if is_none(c, &a.value(4)) {
            None
        } else {
            Some(crate::context::readers::usize_of(c, &a.value(4))?)
        };
        expression_constructor(
            c,
            &a.value(0),
            Some(&a.value(1)),
            Some(&a.value(2)),
            Some(&a.value(3)),
            lenics,
            Some(&a.value(5)),
            c.host.strict_bool(&a.value(6), "initcond")?,
        )
        .map(|f| encode(&f))
        .map_err(engine_error)
    },
)
.borrow_objects();
