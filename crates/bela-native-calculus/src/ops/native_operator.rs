//! Shared entry points for native differential operators, also callable from C.
use std::sync::Arc;

use bela_core::assume::facts;
use bela_core::{Compound, Error, Expr, Node};
use bela_series::differential_operator::{
    Formula, Linearity, operand,
    spectrum::{self, Domain, Spectrum},
};

use crate::op::{Lit, Ty, kwonly, kwonly_required, pos, posonly};
use crate::payload::{
    Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags, ValueProtocols,
};
use crate::{Args, Ctx, Items, Op, Result, Value};

fn unpack(v: &Value) -> Result<&Formula> {
    OPERATOR
        .get(v)
        .ok_or_else(|| Error::Type("expected an Operator".into()).into())
}

fn render(p: &Payload, _: Render) -> Result<String> {
    Ok(format!(
        "Operator({})",
        OPERATOR.borrow(p).expect("operator payload").body()
    ))
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "Operator",
    class: |_| None,
    identity: |p| OPERATOR.borrow(p).map(|f| f as *const Formula as usize),
    c_kind: |_| 185,
    render: |p, _, r| render(p, r),
    to_expr: |_, _| Ok(None),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static OPERATOR: PayloadType<Formula> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.Operator",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |_, f| f.write_str("Operator"),
    legacy_expr: |_| None,
    legacy_truth: None,
    context: |p, c| Ok(c.check(OPERATOR.borrow(p).expect("operator payload").body())?),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("Operator"),
});

fn pack(f: Formula) -> Value {
    OPERATOR.value(Arc::new(f))
}
// The SymPy dialect already installs methods for a quantum `Operator`.
// Keep the shared receiver key distinct as well as the operation lookup keys.
const RECEIVER: &str = "NativeOperator";
const SELF: crate::op::Param = posonly("self", Ty::Any);
const OVER: crate::op::Param = kwonly_required("over", Ty::Any);
const GIVEN: crate::op::Param = kwonly("given", Ty::Any, Lit::None);

pub static FROM_FORMULA: Op = Op::method(
    "native.Operator.from_formula",
    "sympy_bela.Operator.from_formula",
    RECEIVER,
    &[pos("formula", Ty::Callable)],
    Ty::Any,
    |c, a| {
        let callable = a.value(0);
        if !c.host.is_callable(&callable)
            || c.host.parameter_count(&callable)?.is_some_and(|n| n != 1)
        {
            return Err(Error::Type(
                "Operator.from_formula needs a callable taking one operand".into(),
            )
            .into());
        }
        let u = operand(c.core);
        let body = c.sympify_expr(
            &c.host
                .call_native_view(&callable, vec![Value::Expr(u.clone())])?,
        )?;
        if body.needs_host() {
            return Err(Error::Unsupported(
                "an Operator formula must be representable without a runtime callback".into(),
            )
            .into());
        }
        if !bela_core::build::logic::is_expr(&body) {
            return Err(Error::Type(
                "Operator.from_formula needs a scalar expression result".into(),
            )
            .into());
        }
        Ok(pack(Formula::new(u, body)))
    },
)
.staticmethod();

pub static APPLY: Op = Op::method(
    "native.Operator.__call__",
    "sympy_bela.Operator.__call__",
    RECEIVER,
    &[SELF, pos("f", Ty::Any)],
    Ty::Any,
    |c, a| {
        let v = a.value(0);
        let op = unpack(&v)?;
        if let Value::Function(f) = a.value(1) {
            let x = op.coordinate().ok_or_else(|| {
                Error::Unsupported(
                    "use a function application to specify the operator coordinate".into(),
                )
            })?;
            let value = crate::function_value::call(
                c,
                &Value::Function(f),
                vec![Value::Expr(x.clone())],
                vec![],
            )?;
            return Ok(Value::Expr(op.apply(c.core, &c.sympify_expr(&value)?)?));
        }
        Ok(Value::Expr(op.apply(c.core, &a.expr(c, 1)?)?))
    },
);

pub static COMPOSE: Op = Op::method(
    "native.Operator.__mul__",
    "sympy_bela.Operator.__mul__",
    RECEIVER,
    &[SELF, pos("other", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(pack(
            unpack(&a.value(0))?.compose(c.core, unpack(&a.value(1))?)?,
        ))
    },
);

pub static IS_LINEAR: Op = Op::method(
    "native.Operator.is_linear",
    "sympy_bela.Operator.is_linear",
    RECEIVER,
    &[SELF],
    Ty::Any,
    |c, a| {
        Ok(match unpack(&a.value(0))?.linearity(c.core)? {
            Linearity::Linear => Value::Bool(true),
            Linearity::Nonlinear(_) => Value::Bool(false),
            Linearity::Undecided(t) => {
                crate::unknown::value(format!("linearity of term {t}"), None)
            }
        })
    },
);

pub static ADJOINT: Op = Op::method(
    "native.Operator.adjoint",
    "sympy_bela.Operator.adjoint",
    RECEIVER,
    &[SELF],
    Ty::Any,
    |c, a| Ok(pack(unpack(&a.value(0))?.adjoint(c.core)?)),
);

fn domain(c: &Ctx<'_>, v: &Value) -> Result<(Expr, Domain)> {
    let Some(Items::Mapping(items)) = c.items(v)? else {
        return Err(
            Error::InvalidArgument("over= must bind one coordinate to its domain".into()).into(),
        );
    };
    let [(key, region)] = items.as_slice() else {
        return Err(
            Error::InvalidArgument("over= must bind one coordinate to its domain".into()).into(),
        );
    };
    let x = c.convert(key)?;
    if !matches!(x.node(), Node::Symbol(_)) {
        return Err(Error::Type("over= coordinate must be a symbol".into()).into());
    }
    if let Some(Items::Sequence(xs)) = c.items(region)?
        && let [left, right] = xs.as_slice()
    {
        return Ok((
            x,
            Domain::Interval {
                left: c.convert(left)?,
                right: c.convert(right)?,
            },
        ));
    }
    let e = c.convert(region)?;
    if e == c.core.reals() {
        return Ok((x, Domain::RealLine));
    }
    if let Node::Compound(Compound::Interval, args) = e.node()
        && args.len() >= 2
    {
        return Ok((
            x,
            Domain::Interval {
                left: args[0].clone(),
                right: args[1].clone(),
            },
        ));
    }
    Err(Error::Unsupported(
        "ordered spectra currently need the real line or a bounded real interval".into(),
    )
    .into())
}

fn dirichlet(c: &Ctx<'_>, d: &Domain, given: &Value) -> Result<bool> {
    match d {
        Domain::RealLine => {
            if !given.is_none() {
                return Err(Error::Unsupported(
                    "on the real line only the default square-integrability condition is supported"
                        .into(),
                )
                .into());
            }
            Ok(false)
        }
        Domain::Interval { left, right } => {
            let message = || {
                Error::InvalidArgument("finite spectra need given= with homogeneous Dirichlet data, for example {u(a): 0, u(b): 0}".into())
            };
            let Some(Items::Mapping(items)) = c.items(given)? else {
                return Err(message().into());
            };
            let [(a, za), (b, zb)] = items.as_slice() else {
                return Err(message().into());
            };
            let (a, b) = (c.convert(a)?, c.convert(b)?);
            let (Node::Apply(af, ax), Node::Apply(bf, bx)) = (a.node(), b.node()) else {
                return Err(message().into());
            };
            if af != bf
                || ax.len() != 1
                || bx.len() != 1
                || !c.convert(za)?.is_zero()
                || !c.convert(zb)?.is_zero()
                || !((ax[0] == *left && bx[0] == *right) || (ax[0] == *right && bx[0] == *left))
            {
                return Err(message().into());
            }
            Ok(true)
        }
    }
}

pub static IS_SELF_ADJOINT: Op = Op::method(
    "native.Operator.is_self_adjoint",
    "sympy_bela.Operator.is_self_adjoint",
    RECEIVER,
    &[SELF, OVER],
    Ty::Any,
    |c, a| {
        let v = a.value(0);
        let f = unpack(&v)?;
        f.require_linear(c.core)?;
        let (x, d) = domain(c, &a.value(1))?;
        if matches!(d, Domain::RealLine)
            && spectrum::ordered(c.core, f, &x, Domain::RealLine, false).is_ok()
        {
            return Ok(Value::Bool(true));
        }
        // Disagreement of the formal differential expressions rules out
        // self-adjointness on the usual dense domains. Agreement alone is
        // not a boundary-domain proof.
        let Some((original, adjoint)) = f
            .ode(c.core, Some(&x))
            .ok()
            .zip(f.adjoint(c.core).and_then(|a| a.ode(c.core, Some(&x))).ok())
        else {
            return Ok(crate::unknown::value(
                "whether the operator is self-adjoint on this domain",
                None,
            ));
        };
        for k in original.1.keys().chain(adjoint.1.keys()) {
            let zero = c.core.zero();
            let diff = c.core.sub(
                original.1.get(k).unwrap_or(&zero),
                adjoint.1.get(k).unwrap_or(&zero),
            )?;
            if facts(&diff).zero() == Some(false) {
                return Ok(Value::Bool(false));
            }
        }
        Ok(crate::unknown::value(
            "whether the operator is self-adjoint on this domain",
            None,
        ))
    },
);

fn spectrum(c: &Ctx<'_>, a: &Args) -> Result<Spectrum> {
    let v = a.value(0);
    let f = unpack(&v)?;
    f.require_linear(c.core)?;
    let (x, d) = domain(c, &a.value(2))?;
    let is_dirichlet = dirichlet(c, &d, &a.value(3))?;
    Ok(spectrum::ordered(c.core, f, &x, d, is_dirichlet)?)
}

fn ordinal(c: &Ctx<'_>, v: &Value, name: &str, max: usize) -> Result<usize> {
    usize::try_from(c.index_big(v, name)?)
        .ok()
        .filter(|&n| n <= max)
        .ok_or_else(|| {
            Error::InvalidArgument(format!("{name}= must be between 0 and {max}")).into()
        })
}

pub static EIGENVALUE: Op = Op::method(
    "native.Operator.eigenvalue",
    "sympy_bela.Operator.eigenvalue",
    RECEIVER,
    &[SELF, kwonly_required("index", Ty::Int), OVER, GIVEN],
    Ty::Basic,
    |c, a| {
        Ok(Value::Expr(spectrum(c, a)?.eigenvalue(
            c.core,
            ordinal(c, &a.value(1), "index", 999_999_999)?,
        )?))
    },
);

pub static EIGENVALUES: Op = Op::method(
    "native.Operator.eigenvalues",
    "sympy_bela.Operator.eigenvalues",
    RECEIVER,
    &[SELF, kwonly_required("count", Ty::Int), OVER, GIVEN],
    Ty::Any,
    |c, a| {
        let s = spectrum(c, a)?;
        let n = ordinal(c, &a.value(1), "count", 1024)?;
        Ok(Value::Tuple(
            (0..n)
                .map(|k| s.eigenvalue(c.core, k).map(Value::Expr))
                .collect::<bela_core::Result<_>>()?,
        ))
    },
);

crate::register_ops! { FROM_FORMULA, APPLY, COMPOSE, IS_LINEAR, ADJOINT, IS_SELF_ADJOINT, EIGENVALUE, EIGENVALUES }
