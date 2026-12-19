//! Runtime numeric policy for the engine's Euler/RK4 path integrator.
//! Coefficients cross as (descending numerator, descending denominator).
use crate::context::readers::list;
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, NativeError, Result, Value, raw_ops};
use bela_core::Error;
use bela_holonomic::numerical::{self, Arithmetic};

struct Numbers<'a, 'b>(&'a Ctx<'b>);
impl Arithmetic for Numbers<'_, '_> {
    type Number = Value;
    type Coefficient = (Vec<Value>, Vec<Value>);
    type Error = NativeError;
    fn number(&self, v: &Value) -> Result<Value> {
        let c = self.0;
        if c.host.exports_containers() {
            let value = c.sympify(v)?;
            let mp = c
                .host
                .module_value("mpmath", "mp", super::holonomic22_subs::native_mp())?;
            // Preserve the original conversion's order: sympify, then read
            // live mp.prec, then invoke the numeric object's _to_mpmath.
            let precision = attr::get(c, &mp, "prec")?;
            attr::call(c, &value, "_to_mpmath", vec![precision])
        } else {
            let mp = c
                .host
                .module_value("mpmath", "mp", super::holonomic22_subs::native_mp())?;
            super::holonomic22_subs::mpmath_coefficient(c, v, Some(&mp))
        }
    }
    fn integer(&self, n: i64) -> Value {
        Value::int(n)
    }
    fn add(&self, a: &Value, b: &Value) -> Result<Value> {
        raw_ops::binary(self.0, Arith::Add, a, b)
    }
    fn sub(&self, a: &Value, b: &Value) -> Result<Value> {
        raw_ops::binary(self.0, Arith::Sub, a, b)
    }
    fn mul(&self, a: &Value, b: &Value) -> Result<Value> {
        raw_ops::binary(self.0, Arith::Mul, a, b)
    }
    fn div(&self, a: &Value, b: &Value) -> Result<Value> {
        raw_ops::true_divide(self.0, a, b)
    }
    fn coefficient(&self, r: &Self::Coefficient, x: &Value) -> Result<Value> {
        let eval = |coefficients: &[Value]| -> Result<Value> {
            let mut sum = Value::Expr(self.0.core.zero());
            for (i, coefficient) in coefficients.iter().rev().enumerate() {
                let coefficient = self.number(coefficient)?;
                let power = raw_ops::natural_power(self.0, x, i)?;
                sum = self.add(&sum, &self.mul(&coefficient, &power)?)?;
            }
            Ok(sum)
        };
        self.div(&eval(&r.0)?, &eval(&r.1)?)
    }
}

/// Portable codec, shared with the thin HolonomicFunction binding.
pub fn propagate(
    c: &Ctx<'_>,
    coefficients: &Value,
    x0: &Value,
    points: &Value,
    y0: &Value,
    method: &str,
    derivatives: bool,
) -> Result<Value> {
    let mut red = Vec::new();
    for r in list(c, coefficients)? {
        let pair = list(c, &r)?;
        if pair.len() != 2 {
            return Err(Error::Type("expected numerator/denominator pair".into()).into());
        }
        red.push((list(c, &pair[0])?, list(c, &pair[1])?));
    }
    let y0 = list(c, y0)?;
    if y0.len() < red.len() {
        return Err(Error::Type("Not Enough Initial Conditions".into()).into());
    }
    let points = list(c, points)?;
    if points.is_empty() || y0.is_empty() {
        return Err(Error::Index("list index out of range".into()).into());
    }
    let result = numerical::path(&Numbers(c), &red, x0, &points, &y0, method)?;
    let mut values = Vec::with_capacity(result.len());
    for row in result {
        values.push(if derivatives {
            Value::List(
                row.into_iter()
                    .map(|value| c.sympify(&value))
                    .collect::<Result<Vec<_>>>()?,
            )
        } else {
            c.sympify(&row[0])?
        });
    }
    Ok(Value::List(values))
}
fn kernel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    propagate(
        c,
        &a.value(0),
        &a.value(1),
        &a.value(2),
        &a.value(3),
        &c.string(&a.value(4), "method")?,
        c.host.strict_bool(&a.value(5), "derivatives")?,
    )
}
pub static PATH: Op = Op::function(
    "_slim_ho1_numeric_path",
    "sympy_bela._runtime._slim_ho1_numeric_path",
    &[
        pos("coefficients", Ty::Any),
        pos("x0", Ty::Any),
        pos("points", Ty::Any),
        pos("y0", Ty::Any),
        pos("method", Ty::Str),
        pos("derivatives", Ty::Any),
    ],
    Ty::Any,
    kernel,
);
crate::register_ops! { PATH }

/// Full-function policy, shared by the binding and series/ICS conversion.
pub fn check_singular(
    c: &Ctx<'_>,
    f: &bela_holonomic::Hf,
    points: &[Value],
) -> bela_holonomic::Result<()> {
    let last = f.base().to_sympy(f.ann.coeffs.last().unwrap());
    for (root, _) in bela_holonomic::util::roots(&last, &f.x, None)? {
        let mut on = root == f.x0;
        for point in points {
            if c.host
                .eq(&Value::Expr(root.clone()), point)
                .map_err(super::slim_ho1_series::host_error)?
            {
                on = true;
            }
        }
        if on {
            return Err(bela_holonomic::Error::Singularity(
                Box::new(f.clone()),
                root,
            ));
        }
    }
    Ok(())
}
fn propagate_function(
    c: &Ctx<'_>,
    f: &bela_holonomic::Hf,
    points: &[Value],
    derivatives: bool,
    method: &str,
) -> bela_holonomic::Result<Vec<Value>> {
    let red = bela_holonomic::numerical::coefficients(f)?;
    let red = Value::List(
        red.into_iter()
            .map(|(num, den)| {
                Value::Tuple(vec![
                    Value::List(num.into_iter().map(Value::Expr).collect()),
                    Value::List(den.into_iter().map(Value::Expr).collect()),
                ])
            })
            .collect(),
    );
    let y0 = Value::List(f.y0.list().into_iter().map(Value::Expr).collect());
    let result = propagate(
        c,
        &red,
        &Value::Expr(f.x0.clone()),
        &Value::List(points.to_vec()),
        &y0,
        method,
        derivatives,
    )
    .map_err(super::slim_ho1_series::host_error)?;
    list(c, &result).map_err(super::slim_ho1_series::host_error)
}
pub fn function_path(
    c: &Ctx<'_>,
    f: &bela_holonomic::Hf,
    points: &[Value],
    derivatives: bool,
    method: &str,
) -> bela_holonomic::Result<Vec<Value>> {
    check_singular(c, f, points)?;
    propagate_function(c, f, points, derivatives, method)
}
pub fn single(
    c: &Ctx<'_>,
    f: &bela_holonomic::Hf,
    b: &bela_core::Expr,
    method: &str,
    h: f64,
    derivatives: bool,
) -> bela_holonomic::Result<Value> {
    let point = Value::Expr(b.clone());
    if f.x0 == *b {
        return Ok(propagate_function(c, f, &[point], derivatives, method)?
            .last()
            .unwrap()
            .clone());
    }
    if !bela_holonomic::util::is_number_atom(b) {
        return Err(bela_holonomic::Error::NotImplemented(String::new()));
    }
    let run = || -> Result<Vec<Value>> {
        let start = Value::Expr(f.x0.clone());
        let mut step = Value::Float(h);
        if c.host.compare(">", &start, &point)? {
            step = raw_ops::negate(c, &step)?;
        }
        let distance = raw_ops::binary(c, Arith::Sub, &point, &start)?;
        let count = raw_ops::true_divide(c, &distance, &step)?;
        let count = attr::call(c, &count, "__int__", vec![])?;
        let n = c.index(&count, "steps")?;
        let mut points = vec![raw_ops::binary(c, Arith::Add, &start, &step)?];
        for _ in 0..(n - 1).max(0) {
            points.push(raw_ops::binary(
                c,
                Arith::Add,
                points.last().unwrap(),
                &step,
            )?);
        }
        Ok(points)
    };
    let points = run().map_err(super::slim_ho1_series::host_error)?;
    check_singular(c, f, &points)?;
    Ok(propagate_function(c, f, &points, derivatives, method)?
        .last()
        .unwrap()
        .clone())
}
