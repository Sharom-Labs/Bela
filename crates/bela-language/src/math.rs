use super::*;
use bela_core::Func;
use bela_core::Special;
use bela_core::matrix_data::DetMethod;
use bela_core::matrix_data::Matrix;
use bela_matrix::prelude::DmContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
use bela_polytools::prelude::PolyRationalContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
pub fn func_name(f: Func) -> &'static str {
    match f {
        Func::Hyper => "HypergeometricPFQ",
        Func::RisingFactorial => "Pochhammer",
        Func::FallingFactorial => "FactorialPower",
        Func::Uppergamma => "Gamma",
        Func::AssocLegendre => "LegendreP",
        Func::Re => "Re",
        Func::Im => "Im",
        Func::Sign => "Sign",
        Func::Beta => "Beta",
        Func::Zeta => "Zeta",
        Func::Besselj => "BesselJ",
        Func::Bessely => "BesselY",
        Func::Besseli => "BesselI",
        Func::Besselk => "BesselK",
        Func::Legendre => "LegendreP",
        Func::Hermite => "HermiteH",
        Func::ChebyshevT => "ChebyshevT",
        Func::Binomial => "Binomial",
        Func::Factorial => "Factorial",
        Func::Fibonacci => "Fibonacci",
        Func::Floor => "Floor",
        Func::Ceiling => "Ceiling",
        Func::Sin => "Sin",
        Func::Sinc => "Sinc",
        Func::Cos => "Cos",
        Func::Tan => "Tan",
        Func::Log => "Log",
        Func::Exp => "Exp",
        Func::Abs => "Abs",
        Func::Sinh => "Sinh",
        Func::Cosh => "Cosh",
        Func::Asin => "ArcSin",
        Func::Acos => "ArcCos",
        Func::Atan => "ArcTan",
        Func::Atan2 => "ArcTan",
        Func::Cot => "Cot",
        Func::Sec => "Sec",
        Func::Csc => "Csc",
        Func::Acot => "ArcCot",
        Func::Asec => "ArcSec",
        Func::Acsc => "ArcCsc",
        Func::Asinh => "ArcSinh",
        Func::Acosh => "ArcCosh",
        Func::Atanh => "ArcTanh",
        Func::Acoth => "ArcCoth",
        Func::Asech => "ArcSech",
        Func::Acsch => "ArcCsch",
        Func::Tanh => "Tanh",
        Func::Coth => "Coth",
        Func::Sech => "Sech",
        Func::Csch => "Csch",
        Func::LogGamma => "LogGamma",
        Func::Gamma => "Gamma",
        Func::Erf => "Erf",
        Func::Erfc => "Erfc",
        Func::Fresnels => "FresnelS",
        Func::Fresnelc => "FresnelC",
        Func::Expint => "ExpIntegralE",
        Func::Si => "SinIntegral",
        Func::Ci => "CosIntegral",
        Func::Shi => "SinhIntegral",
        Func::Chi => "CoshIntegral",
        Func::Polygamma => "PolyGamma",
        Func::LambertW => "ProductLog",
        Func::Erfi => "Erfi",
        Func::Ei => "ExpIntegralEi",
        Func::LogIntegral => "LogIntegral",
        Func::Polylog => "PolyLog",
        Func::EllipticE => "EllipticE",
        Func::EllipticF => "EllipticF",
        Func::EllipticPi => "EllipticPi",
        Func::Appellf1 => "AppellF1",
        Func::OwensT => "OwenT",
        _ => f.name(),
    }
}
impl Session {
    pub(super) fn native(&self, v: &Value) -> Result<Expr> {
        if let Value::Expr(e) = v {
            if v.name() == Some("Degree") {
                return self
                    .context
                    .div(
                        &self.context.special(Special::Pi),
                        &self.context.integer(180),
                    )
                    .map_err(|e| e.to_string());
            }
            return Ok(v
                .name()
                .and_then(tier2::constant)
                .map(|s| self.context.special(s))
                .unwrap_or_else(|| e.clone()));
        }
        if let Value::Call(head, args) = v
            && let Value::Call(d, functions) = head.as_ref()
            && d.is("Derivative")
            && d.args().len() == 1
            && functions.len() == 1
            && args.len() == 1
        {
            let n = d.args()[0].integer()?;
            let arg = self.native(&args[0])?;
            let x = if matches!(arg.node(), Node::Symbol(_)) {
                arg.clone()
            } else {
                self.context.symbol(&self.fresh_name("$derivativeVariable"))
            };
            let applied = self.native(&Value::Call(
                Box::new(functions[0].clone()),
                vec![Value::Expr(x.clone())],
            ))?;
            let derivative = self
                .context
                .derivative(&applied, &[(x.clone(), self.context.integer(n))], true)
                .map_err(|e| e.to_string())?;
            return self
                .context
                .subs(&derivative, &x, &arg)
                .map_err(|e| e.to_string());
        }
        if let Value::Call(head, args) = v
            && let Value::Expr(e) = head.as_ref()
            && let Some(function) = bela_core::raw::as_function_class(e)
        {
            let xs = args
                .iter()
                .map(|a| self.native(a))
                .collect::<Result<Vec<_>>>()?;
            return function
                .apply(&self.context, &xs)
                .map_err(|e| e.to_string());
        }
        let h = v.head().ok_or("not a math expression")?;
        if h == "Hypergeometric2F1" {
            if v.args().len() != 4 {
                return Err("Hypergeometric2F1 expects four arguments".into());
            }
            let xs = v
                .args()
                .iter()
                .map(|x| self.native(x))
                .collect::<Result<Vec<_>>>()?;
            return self
                .context
                .func(
                    Func::Hyper,
                    &[
                        self.context.tuple(&xs[..2]).map_err(|e| e.to_string())?,
                        self.context.tuple(&xs[2..3]).map_err(|e| e.to_string())?,
                        xs[3].clone(),
                    ],
                )
                .map_err(|e| e.to_string());
        }
        // Native hypergeometric DAGs store parameter vectors as tuples. Their
        // held representation is List, not an undefined scalar function.
        if ["hyper", "HypergeometricPFQ"].contains(&h) && v.args().len() == 3 {
            let tuple = |v: &Value| -> Result<Expr> {
                if v.is("List") {
                    self.context
                        .tuple(
                            &v.args()
                                .iter()
                                .map(|x| self.native(x))
                                .collect::<Result<Vec<_>>>()?,
                        )
                        .map_err(|e| e.to_string())
                } else {
                    self.native(v)
                }
            };
            return self
                .context
                .func(
                    Func::Hyper,
                    &[
                        tuple(&v.args()[0])?,
                        tuple(&v.args()[1])?,
                        self.native(&v.args()[2])?,
                    ],
                )
                .map_err(|e| e.to_string());
        }
        let a = v
            .args()
            .iter()
            .map(|v| self.native(v))
            .collect::<Result<Vec<_>>>()?;
        let c = &self.context;
        if let Some(f) = tier2::function(h) {
            return self.special_value(h, f, &a);
        }
        let r = match h {
            "D" if a.len() >= 2 => {
                let mut e = a[0].clone();
                for x in &a[1..] {
                    e = bela_core::diff::diff(&e, x).map_err(|e| e.to_string())?;
                }
                Ok(e)
            }
            "Plus" => c.add(a),
            "Times" => c.mul(a),
            "Power" if a.len() == 2 => c.pow(&a[0], &a[1]),
            "Rational" if a.len() == 2 => c.div(&a[0], &a[1]),
            "Log" if a.len() == 2 => {
                let n = c
                    .func(Func::Log, &[a[1].clone()])
                    .map_err(|e| e.to_string())?;
                let d = c
                    .func(Func::Log, &[a[0].clone()])
                    .map_err(|e| e.to_string())?;
                c.div(&n, &d)
            }
            "ArcTan" if a.len() == 2 => c.func(Func::Atan2, &[a[1].clone(), a[0].clone()]),
            "Sqrt" if a.len() == 1 => c.pow(&a[0], &c.rational(1, 2).map_err(|e| e.to_string())?),
            "Floor" => c.func(Func::Floor, &a),
            "Ceiling" => c.func(Func::Ceiling, &a),
            _ => {
                if let Some(f) = tier2::function(h).or_else(|| crate::functions::func_of(h)) {
                    c.func(f, &a)
                } else {
                    return self.native_structural(h, &a);
                }
            }
        };
        r.map_err(|e| e.to_string())
    }
    pub(super) fn math(
        &mut self,
        h: &str,
        a: &[Value],
    ) -> std::result::Result<Option<Value>, Flow> {
        if let Some(v) = self.math_tier2(h, a)? {
            return Ok(Some(v));
        }
        let arity = |n| {
            if a.len() < n {
                Err(Flow::Error(format!("{h} expects {n} arguments")))
            } else {
                Ok(())
            }
        };
        // Exp[z] evaluates to Power[E,z], including symbolic patterns whose
        // arguments cannot yet be lowered to a native mathematical expression.
        if h == "Exp" && a.len() == 1 {
            let power = self.call("Power", vec![self.sym("E"), a[0].clone()]);
            return Ok(Some(match self.native(&power) {
                Ok(e) => Value::Expr(e),
                Err(_) => power,
            }));
        }
        if ["Plus", "Times", "Power", "Rational", "Sqrt"].contains(&h)
            || crate::functions::func_of(h).is_some()
        {
            let n = match h {
                "Power" | "Rational" => 2,
                "Plus" | "Times" => 0,
                _ => 1,
            };
            arity(n)?;
            let call = self.call(h, a.to_vec());
            return match self.native(&call) {
                Ok(e) => Ok(Some(Value::Expr(e))),
                Err(_) => Ok(None),
            };
        }
        let e = match h {
            "D" => {
                arity(2)?;
                let mut e = self.native(&a[0])?;
                for v in &a[1..] {
                    let (x, n) = if v.is("List") && v.args().len() == 2 {
                        (self.native(&v.args()[0])?, v.args()[1].integer()?)
                    } else {
                        (self.native(v)?, 1)
                    };
                    if !(0..=100).contains(&n) {
                        return Err("derivative order".to_string().into());
                    }
                    for _ in 0..n {
                        e = bela_core::diff::diff(&e, &x)?;
                    }
                }
                e
            }
            "Together" => {
                arity(1)?;
                self.context.together(&self.native(&a[0])?)?
            }
            "Apart" => {
                arity(1)?;
                let x = a.get(1).map(|v| self.native(v)).transpose()?;
                self.context
                    .apart(&self.native(&a[0])?, x.as_ref(), false)?
            }
            "Det" => {
                arity(1)?;
                self.context
                    .matrix_det(&self.matrix(&a[0])?, DetMethod::Bareiss)
                    .map_err(|e| e.to_string())?
            }
            "Inverse" => {
                arity(1)?;
                let m = self
                    .context
                    .matrix_inv(&self.matrix(&a[0])?)
                    .map_err(|e| e.to_string())?;
                return Ok(Some(self.matrix_value(&m)));
            }
            _ => return Ok(None),
        };
        Ok(Some(Value::Expr(e)))
    }
    pub(super) fn matrix(&self, v: &Value) -> Result<Matrix> {
        if !v.is("List") || v.args().is_empty() {
            return Err("expected nonempty matrix".into());
        }
        let rows = v.args();
        let n = rows[0].args().len();
        if rows.iter().any(|r| !r.is("List") || r.args().len() != n) {
            return Err("ragged matrix".into());
        }
        let data = rows
            .iter()
            .flat_map(|r| r.args())
            .map(|v| self.native(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Matrix::new(rows.len(), n, data))
    }
    pub(super) fn matrix_value(&self, m: &Matrix) -> Value {
        self.call(
            "List",
            (0..m.rows)
                .map(|i| {
                    self.call(
                        "List",
                        (0..m.cols)
                            .map(|j| Value::Expr(m.get(i, j).clone()))
                            .collect(),
                    )
                })
                .collect(),
        )
    }
}

/// Public argument conventions for a native hypergeometric node.
pub(super) fn hyper_parts(a: &[Expr]) -> (&'static str, Vec<&Expr>) {
    if a.len() == 3 && a[0].args().len() == 2 && a[1].args().len() == 1 {
        (
            "Hypergeometric2F1",
            vec![&a[0].args()[0], &a[0].args()[1], &a[1].args()[0], &a[2]],
        )
    } else {
        ("HypergeometricPFQ", a.iter().collect())
    }
}
