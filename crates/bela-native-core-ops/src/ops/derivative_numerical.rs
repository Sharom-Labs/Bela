//! Numerical derivative verification and mpmath's central-difference algorithm.
//!
//! Ported from SymPy 1.14 and mpmath 1.3 (`calculus/differentiation.py`), BSD-3-Clause.

use crate::context::SympifyOptions;
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, EvalfDictOptions, EvalfQuad};
use bela_mp::mpf::{self as mp, Mpf, Rnd};

pub const RND: Rnd = Rnd::Nearest;

pub static TEST_DERIVATIVE_NUMERICALLY: Op = Op::function(
    "test_derivative_numerically",
    "sympy.core.random.test_derivative_numerically",
    &[
        pos("f", Ty::Any),
        pos("z", Ty::Any),
        opt("tol", Ty::Any, Lit::Float(1e-6)),
        opt("a", Ty::Any, Lit::Int(2)),
        opt("b", Ty::Any, Lit::Int(-1)),
        opt("c", Ty::Any, Lit::Int(3)),
        opt("d", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    test_derivative_numerically,
)
.borrow_objects();

pub static DERIVATIVE_DOIT_NUMERICALLY: Op = Op::method(
    "Derivative.doit_numerically",
    "sympy.core.function.Derivative.doit_numerically",
    "Derivative",
    &[pos("self", Ty::Any), pos("z0", Ty::Any)],
    Ty::Any,
    derivative_doit_numerically,
)
.borrow_objects();

pub fn method(c: &Ctx<'_>, value: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    super::numeric_verification::method(c, value, name, args)
}

pub fn test_derivative_numerically(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let comp = base::global_value(c, "sympy.core.numbers", "comp", Value::None)?;
    let constructor = base::global_value(c, "sympy.core.function", "Derivative", Value::None)?;
    let point = base::call_global(
        c,
        "sympy.core.random",
        "random_complex_number",
        (3..7).map(|i| a.value(i)).collect(),
        vec![],
        |c, args| {
            c.host
                .call_operation(c, &super::core_random4::COMPLEX, args)
        },
    )?;
    let f = a.value(0);
    let z = a.value(1);
    let symbolic = method(c, &f, "diff", vec![z.clone()])?;
    let symbolic = method(c, &symbolic, "subs", vec![z.clone(), point.clone()])?;
    let derivative = if c.host.exports_containers() {
        c.host.call_object(&constructor, vec![f, z])?
    } else {
        Value::Expr(c.core.derivative(
            &c.sympify_expr(&f)?,
            &[(c.sympify_expr(&z)?, c.core.one())],
            false,
        )?)
    };
    let numerical = method(c, &derivative, "doit_numerically", vec![point])?;
    let symbolic = method(c, &symbolic, "n", vec![])?;
    let numerical = method(c, &numerical, "n", vec![])?;
    if c.host.exports_containers() {
        c.host
            .call_object(&comp, vec![symbolic, numerical, a.value(2)])
    } else {
        c.host.call_operation(
            c,
            &super::core_helpers4::H13,
            vec![symbolic, numerical, a.value(2)],
        )
    }
}

#[derive(Clone)]
pub enum Num {
    Real(Mpf),
    Complex(Mpf, Mpf),
}

pub fn tuple(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    c.host.tuple_items(&c.host.tuple_value(value)?)
}

pub fn integer(c: &Ctx<'_>, value: &Value) -> Result<i64> {
    c.host
        .int(value)?
        .to_i64()
        .ok_or_else(|| Error::Overflow("integer too large to convert to i64".into()).into())
}

pub fn mpf(c: &Ctx<'_>, value: &Value) -> Result<Mpf> {
    let fields = tuple(c, value)?;
    if fields.len() != 4 {
        return Err(Error::InvalidArgument("expected an mpf tuple of length 4".into()).into());
    }
    Ok(Mpf::new(
        integer(c, &fields[0])? as u8,
        c.host.int(&fields[1])?.to_big(),
        c.host.int(&fields[2])?.to_big(),
        integer(c, &fields[3])?,
    ))
}

pub fn mpf_tuple(value: &Mpf) -> Value {
    Value::Tuple(vec![
        Value::int(i64::from(value.sign)),
        Value::Int(bela_core::Integer::from_big(value.man.clone())),
        Value::Int(bela_core::Integer::from_big(value.exp.to_big())),
        Value::int(value.bc),
    ])
}

impl Num {
    pub fn from_runtime(c: &Ctx<'_>, value: &Value) -> Result<Self> {
        if c.host
            .instance_of(value, &Value::Class("builtins.int".into()))?
        {
            return Ok(Self::Real(mp::from_int(
                c.host.int(value)?.to_big(),
                0,
                RND,
            )));
        }
        if let Some(parts) = c.host.optional_attribute(value, "_mpc_")? {
            let parts = tuple(c, &parts)?;
            let count = parts.len();
            if count != 2 {
                let message = if count < 2 {
                    format!("not enough values to unpack (expected 2, got {count})")
                } else {
                    format!("too many values to unpack (expected 2, got {count})")
                };
                return Err(Error::InvalidArgument(message).into());
            }
            return Ok(Self::Complex(mpf(c, &parts[0])?, mpf(c, &parts[1])?));
        }
        Ok(Self::Real(mpf(c, &attr::get(c, value, "_mpf_")?)?))
    }

    pub fn from_expr(c: &Ctx<'_>, value: &Value, prec: i64) -> Result<Self> {
        let expr = c.sympify_expr(value)?;
        if let Some(value) = c.core.as_mpf_val(&expr, prec) {
            return Ok(Self::Real(value));
        }
        match c
            .core
            .evalf_parts(&expr, prec, &EvalfDictOptions::default())
        {
            Ok(EvalfQuad::Parts(parts)) => {
                return Ok(match parts.im {
                    Some(im) => Self::Complex(parts.re.unwrap_or_else(Mpf::zero), im),
                    None => Self::Real(parts.re.unwrap_or_else(Mpf::zero)),
                });
            }
            Ok(EvalfQuad::Zoo) | Err(bela_core::EvalfError::NotImplemented(_)) => {}
            Err(error) => return Err(super::tier1_evalf::error(error)),
        }
        let failure = || Error::InvalidArgument("cannot convert to mpmath number".into());
        let value = c.core.eval_evalf_at(&expr, prec).ok_or_else(failure)?;
        if let Some(bela_core::Number::Float(value)) = value.as_number() {
            return Ok(Self::Real(value.mpf().clone()));
        }
        let (re, im) = c.core.as_real_imag_pub(&value)?;
        let part = |expr: &bela_core::Expr| -> Result<Mpf> {
            match expr.as_number() {
                Some(bela_core::Number::Integer(value)) => {
                    Ok(mp::from_int(value.to_big(), 0, RND))
                }
                Some(bela_core::Number::Float(value)) => Ok(value.mpf().clone()),
                _ => Err(failure().into()),
            }
        };
        Ok(Self::Complex(part(&re)?, part(&im)?))
    }

    pub fn of(c: &Ctx<'_>, value: &Value, prec: i64) -> Result<Self> {
        if c.host.exports_containers() {
            let value = method(c, value, "_to_mpmath", vec![Value::int(prec)])?;
            Self::from_runtime(c, &value)
        } else {
            Self::from_expr(c, value, prec)
        }
    }

    pub fn runtime(&self, c: &Ctx<'_>) -> Result<Value> {
        let make = |part: &Mpf| {
            let constructor = base::global_value(c, "mpmath", "mpf", Value::None)?;
            c.host.call_object(&constructor, vec![mpf_tuple(part)])
        };
        match self {
            Self::Real(re) => make(re),
            Self::Complex(re, im) => {
                let constructor = base::global_value(c, "mpmath", "mpc", Value::None)?;
                c.host.call_object(&constructor, vec![make(re)?, make(im)?])
            }
        }
    }

    pub fn expr(&self, c: &Ctx<'_>, prec: i64) -> Result<Value> {
        if c.host.exports_containers() {
            let class = base::global_value(c, "sympy.core.expr", "Expr", Value::None)?;
            return attr::call(
                c,
                &class,
                "_from_mpmath",
                vec![self.runtime(c)?, Value::int(prec)],
            );
        }
        let make = |part: &Mpf| c.core.float_mpf(part.clone(), prec, true);
        let result = match self {
            Self::Real(re) => make(re),
            Self::Complex(re, im) => c.core.add(vec![
                make(re),
                c.core.mul(vec![
                    make(im),
                    c.core.special(bela_core::Special::ImaginaryUnit),
                ])?,
            ])?,
        };
        Ok(Value::Expr(result))
    }

    pub fn add(&self, other: &Self, prec: i64) -> Self {
        let add = |a: &Mpf, b: &Mpf| mp::mpf_add(a, b, prec, RND);
        match (self, other) {
            (Self::Real(a), Self::Real(b)) => Self::Real(add(a, b)),
            (Self::Real(a), Self::Complex(b, c)) | (Self::Complex(b, c), Self::Real(a)) => {
                Self::Complex(add(b, a), c.clone())
            }
            (Self::Complex(a, b), Self::Complex(c, d)) => Self::Complex(add(a, c), add(b, d)),
        }
    }

    pub fn neg(&self) -> Self {
        match self {
            Self::Real(re) => Self::Real(mp::mpf_neg(re, 0, RND)),
            Self::Complex(re, im) => {
                Self::Complex(mp::mpf_neg(re, 0, RND), mp::mpf_neg(im, 0, RND))
            }
        }
    }

    pub fn div(&self, norm: &Mpf, prec: i64) -> Self {
        let div = |part: &Mpf| mp::finish(mp::mpf_div(part, norm, prec, RND));
        match self {
            Self::Real(re) => Self::Real(div(re)),
            Self::Complex(re, im) => Self::Complex(div(re), div(im)),
        }
    }

    pub fn pos(&self, prec: i64) -> Self {
        match self {
            Self::Real(re) => Self::Real(mp::mpf_pos(re, prec, RND)),
            Self::Complex(re, im) => {
                Self::Complex(mp::mpf_pos(re, prec, RND), mp::mpf_pos(im, prec, RND))
            }
        }
    }
}

pub fn derivative_doit_numerically(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let derivative = a.value(0);
    let point = a.value(1);
    let point = if matches!(point, Value::Expr(_))
        || c.host.optional_attribute(&point, "_op_priority")?.is_some()
    {
        point
    } else {
        match c.host.sympify_with(
            c.core,
            &point,
            &SympifyOptions {
                strict: true,
                ..Default::default()
            },
        ) {
            Ok(value) => value,
            Err(error) if crate::exception_class(&error) == Some("SympifyError") => {
                return base::global_value(
                    c,
                    "builtins",
                    "NotImplementedError",
                    Value::Class("builtins.NotImplementedError".into()),
                );
            }
            Err(error) => return Err(error),
        }
    };
    let native_args = if !c.host.exports_containers() {
        match &derivative {
            Value::Expr(expr)
                if matches!(
                    expr.node(),
                    bela_core::Node::Compound(bela_core::Compound::Derivative, _)
                ) =>
            {
                Some(expr.args())
            }
            _ => None,
        }
    } else {
        None
    };
    let free = super::numeric_verification::attribute(c, &derivative, "free_symbols")?;
    if c.host.len_object(&free)? != 1 {
        return Err(Error::NotImplemented("partials and higher order derivatives".into()).into());
    }
    let one_variable = if let Some(args) = native_args {
        args.len() == 2 && args[1].args().get(1) == Some(&c.core.one())
    } else {
        c.host.len_object(&super::numeric_verification::attribute(
            c,
            &derivative,
            "variables",
        )?)? == 1
    };
    if !one_variable {
        return Err(Error::NotImplemented("partials and higher order derivatives".into()).into());
    }
    let iterator = c.host.iterator(&free)?;
    let symbol = c
        .host
        .next_item(&iterator)?
        .ok_or_else(|| Error::Runtime("missing derivative symbol".into()))?;
    let expr = if let Some(args) = native_args {
        Value::Expr(args[0].clone())
    } else {
        super::numeric_verification::attribute(c, &derivative, "expr")?
    };
    let context = base::global_value(c, "mpmath", "mp", Value::None)?;
    let prec = if c.host.exports_containers() {
        integer(c, &attr::get(c, &context, "prec")?)?
    } else {
        53
    };
    let x = Num::of(c, &point, prec)?;
    let workprec = (prec + 20) * 2;
    let h = mp::mpf_shift(&mp::from_int(1, 0, RND), -prec - 10);
    if c.host.exports_containers() {
        c.host.set_attr(&context, "prec", Value::int(workprec))?;
    }
    let result: Result<Num> = (|| {
        let mut values = Vec::new();
        for k in [-1i64, 1] {
            let step = mp::mpf_mul_int(&h, &k.into(), workprec, RND);
            let point = x.add(&Num::Real(step), workprec).expr(c, workprec)?;
            let value = method(c, &expr, "subs", vec![symbol.clone(), point])?;
            let value = method(
                c,
                &value,
                "evalf",
                vec![Value::int(bela_core::prec_to_dps(workprec))],
            )?;
            values.push(Num::of(c, &value, workprec)?);
        }
        let norm = mp::mpf_shift(&h, 1);
        Ok(Num::Real(Mpf::zero())
            .add(&values[0].neg(), workprec)
            .add(&values[1], workprec)
            .div(&norm, workprec))
    })();
    if c.host.exports_containers() {
        c.host.set_attr(&context, "prec", Value::int(prec))?;
    }
    let value: Num = result?;
    value.pos(prec).expr(c, prec)
}

crate::register_ops! { TEST_DERIVATIVE_NUMERICALLY, DERIVATIVE_DOIT_NUMERICALLY, }
