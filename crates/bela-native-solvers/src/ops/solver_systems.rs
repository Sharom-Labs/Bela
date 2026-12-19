//! Matrix and system-solving entry points over shared values.
use super::solver_helpers::{e, es, items, list};
use crate::bind::Args;
use crate::error::Result;
use crate::matrix_support::{of, run_op};
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::{Ctx, Items, NativeError, Value};
use matrix_owner::MatrixClass;
use bela_core::matrix_data::Matrix;
use bela_core::{Error, Expr};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_ode::ode::systems as sy;
use bela_solvers::prelude::DiophantineContext as _;
use bela_solvers::prelude::DiophantineDriverContext as _;
use bela_solvers::prelude::SolveDetQuickContext as _;
use bela_solvers::prelude::SolveLinsysContext as _;
use bela_solvers::prelude::SolveUndeterminedContext as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;
pub fn mat(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<Matrix> {
    ctx.host.matrix(&a.value(i))
}
pub fn rows(m: &Matrix) -> Vec<Vec<Expr>> {
    (0..m.rows)
        .map(|i| m.data[i * m.cols..(i + 1) * m.cols].to_vec())
        .collect()
}
pub fn matrix(m: Matrix) -> Value {
    of(m, MatrixClass::MutableDense)
}
pub fn dictionaries(xs: Option<Vec<(Expr, Expr)>>) -> Value {
    xs.map(|xs| {
        Value::Dict(
            xs.into_iter()
                .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                .collect(),
        )
    })
    .unwrap_or(Value::None)
}
pub fn symbols(ctx: &Ctx<'_>, a: &Args) -> Result<Vec<Expr>> {
    a.varargs.iter().map(|v| ctx.sympify_expr(v)).collect()
}
pub fn det(ctx: &Ctx<'_>, a: &Args, kind: u8) -> Result<Value> {
    let m = mat(ctx, a, 0)?;
    let r = rows(&m);
    let d = ctx.detached(|| match kind {
        0 => ctx.core.det_perm(&r).map(Some),
        1 => ctx.core.det_minor(&r).map(Some),
        _ => ctx.core.det_quick(&r),
    })?;
    if let Some(d) = d {
        return Ok(Value::Expr(d));
    }
    let method = a.value(1);
    let kw = if ctx.truthy(&method)? {
        let method = match method {
            Value::Str(_) => method,
            Value::Foreign(_) => ctx.host.call_method(&method, "lower", vec![], vec![])?,
            v => {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'lower'",
                    ctx.host.type_name(&v)
                ))
                .into());
            }
        };
        vec![("method", method)]
    } else {
        vec![]
    };
    run_op(
        ctx,
        crate::find("MatrixBase.det").expect("registered N17 operation"),
        vec![a.value(0)],
        kw,
    )
}
pub fn det_perm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    det(ctx, a, 0)
}
pub fn det_minor(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    det(ctx, a, 1)
}
pub fn det_quick(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    det(ctx, a, 2)
}
pub fn inv_quick(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = mat(ctx, a, 0)?;
    let r = rows(&m);
    if let Some(r) = ctx.detached(|| ctx.core.inv_quick(&r))? {
        return Ok(matrix(Matrix::new(
            m.rows,
            m.cols,
            r.into_iter().flatten().collect(),
        )));
    }
    let out = run_op(
        ctx,
        crate::find("MatrixBase.inv").expect("registered N17 operation"),
        vec![a.value(0)],
        vec![],
    )?;
    let out = ctx.host.matrix(&out)?;
    ctx.host.matrix_like(ctx.core, &a.value(0), out)
}
pub fn solve_linear_system(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = mat(ctx, a, 0)?;
    let syms = symbols(ctx, a)?;
    if m.cols != syms.len() + 1 {
        return Err(Error::Assertion(String::new()).into());
    }
    let r = rows(&m);
    Ok(dictionaries(
        ctx.detached(|| ctx.core.solve_linear_system(&r, &syms))?,
    ))
}
pub fn minsolve_linear_system(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = mat(ctx, a, 0)?;
    let syms = symbols(ctx, a)?;
    let quick = a
        .varkw
        .iter()
        .find(|(k, _)| k == "quick")
        .map(|(_, v)| ctx.truthy(v))
        .transpose()?
        .unwrap_or(false);
    let r = rows(&m);
    Ok(dictionaries(ctx.detached(|| {
        ctx.core.minsolve_linear_system(&r, &syms, quick)
    })?))
}
pub fn solve_linear_system_lu(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = mat(ctx, a, 0)?;
    if m.cols != m.rows + 1 {
        return Err(Error::InvalidArgument("Rows should be equal to columns - 1".into()).into());
    }
    let n = m.rows;
    let mut av = vec![];
    let mut bv = vec![];
    for i in 0..n {
        for j in 0..n {
            av.push(m.get(i, j).clone());
        }
        bv.push(m.get(i, n).clone());
    }
    let out = run_op(
        ctx,
        crate::find("MatrixBase.LUsolve").expect("registered N17 operation"),
        vec![matrix(Matrix::new(n, n, av)), matrix(Matrix::new(n, 1, bv))],
        vec![],
    )?;
    let out = ctx.host.matrix(&out)?;
    let syms = items(ctx, &a.value(1))?;
    let mut result = vec![];
    for (i, v) in out.data.into_iter().enumerate() {
        let key = syms
            .get(i)
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        result.push((key.clone(), Value::Expr(v)));
    }
    Ok(Value::Dict(result))
}
pub fn solve_undetermined_coeffs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eq = e(ctx, a, 0)?;
    let cs = es(ctx, &a.value(1))?;
    let ss = if a.varargs.len() == 1 {
        match crate::context::iterable_items::iterable_items(ctx, &a.varargs[0])? {
            Some(xs) => xs
                .iter()
                .map(|v| ctx.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?,
            None => symbols(ctx, a)?,
        }
    } else {
        symbols(ctx, a)?
    };
    let flags = super::solvers::solve_flags(ctx, &a.varkw)?;
    let out = ctx.detached(|| ctx.core.solve_undetermined_coeffs(&eq, &cs, &ss, &flags))?;
    Ok(match out {
        None => Value::None,
        Some(bela_solvers::solve::SolveOutput::Set(k, v)) if k.is_empty() && v.is_empty() => {
            Value::Tuple(vec![Value::List(vec![]), Value::Dict(vec![])])
        }
        Some(out) => super::solvers::solve_output(out),
    })
}
pub fn system_result<T>(result: bela_core::Result<T>) -> Result<T> {
    match result {
        Err(Error::InvalidArgument(m)) if m.starts_with("Cannot represent system in") => {
            Err(Error::InvalidArgument(format!("ODEOrderError: {m}")).into())
        }
        Err(Error::InvalidArgument(m)) if m == "The system of ODEs is nonlinear." => {
            Err(Error::InvalidArgument(format!("ODENonlinearError: {m}")).into())
        }
        r => Ok(r?),
    }
}
pub fn opt_mat(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<Option<Matrix>> {
    if a.value(i).is_none() {
        Ok(None)
    } else {
        Ok(Some(mat(ctx, a, i)?))
    }
}
pub fn eqs(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    match crate::context::iterable_items::iterable_items(ctx, v)? {
        Some(v) => v.iter().map(|v| ctx.sympify_expr(v)).collect(),
        None => Ok(vec![ctx.sympify_expr(v)?]),
    }
}
pub fn matrix_exp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = mat(ctx, a, 0)?;
    let t = e(ctx, a, 1)?;
    Ok(matrix(ctx.detached(|| sy::matrix_exp(ctx.core, &m, &t))?))
}
pub fn matrix_exp_jordan_form(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = mat(ctx, a, 0)?;
    let t = e(ctx, a, 1)?;
    let (p, j) = ctx.detached(|| sy::matrix_exp_jordan_form(ctx.core, &m, &t))?;
    Ok(Value::Tuple(vec![matrix(p), matrix(j)]))
}
pub fn value(v: sy::Val) -> Value {
    match v {
        sy::Val::Expr(e) => Value::Expr(e),
        sy::Val::Bool(b) => Value::Bool(b),
        sy::Val::Int(i) => Value::int(i),
        sy::Val::Str(s) => Value::str(&s),
        sy::Val::Mat(m) => matrix(m),
        sy::Val::Exprs(v) => list(v),
        sy::Val::Order(o) => Value::Dict(
            o.into_iter()
                .map(|(e, k)| {
                    (
                        Value::Expr(e),
                        Value::Int(num_bigint::BigInt::from(k).into()),
                    )
                })
                .collect(),
        ),
        sy::Val::Systems(v) => Value::List(v.into_iter().map(list).collect()),
        sy::Val::None => Value::None,
    }
}
pub fn linodesolve_type(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = mat(ctx, a, 0)?;
    let t = e(ctx, a, 1)?;
    let b = opt_mat(ctx, a, 2)?;
    let d = ctx.detached(|| sy::linodesolve_type(ctx.core, &m, &t, b.as_ref()))?;
    Ok(Value::Dict(
        d.0.into_iter()
            .map(|(k, v)| (Value::str(&k), value(v)))
            .collect(),
    ))
}
pub fn linodesolve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut ms = vec![];
    for (i, name) in [
        (0, "The coefficients"),
        (2, "The non-homogeneous terms"),
        (3, "The antiderivative of coefficients"),
    ] {
        if i != 0 && a.value(i).is_none() {
            ms.push(None);
        } else {
            let m = mat(ctx, a, i).map_err(|_| {
                NativeError::Core(Error::InvalidArgument(format!(
                    "\n{name} of the system of ODEs should be of type Matrix"
                )))
            })?;
            ms.push(Some(m));
        }
    }
    let t = e(ctx, a, 1)?;
    let kind = match a.value(4) {
        Value::Str(s) => s.to_string(),
        v => ctx
            .host
            .str_arg(&v)
            .ok_or_else(|| Error::Type("expected str for type".into()))?,
    };
    let doit = a.truthy(ctx, 5)?;
    let tau = if a.value(6).is_none() {
        None
    } else {
        Some(e(ctx, a, 6)?)
    };
    Ok(list(ctx.detached(|| {
        sy::linodesolve(
            ctx.core,
            ms[0].as_ref().unwrap(),
            &t,
            ms[1].as_ref(),
            ms[2].as_ref(),
            &kind,
            doit,
            tau.as_ref(),
        )
    })?))
}
pub fn linear_ode_to_matrix(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eqs = eqs(ctx, &a.value(0))?;
    let fs = es(ctx, &a.value(1))?;
    let t = e(ctx, a, 2)?;
    let order = a.int(ctx, 3)?;
    if order < 0 {
        return Err(Error::Overflow("can't convert negative int to unsigned".into()).into());
    }
    let (ms, b) = system_result(
        ctx.detached(|| sy::linear_ode_to_matrix(ctx.core, &eqs, &fs, &t, order as usize)),
    )?;
    Ok(Value::Tuple(vec![
        Value::List(ms.into_iter().map(matrix).collect()),
        matrix(b),
    ]))
}
pub fn canonical_odes(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eqs = eqs(ctx, &a.value(0))?;
    let fs = es(ctx, &a.value(1))?;
    let t = e(ctx, a, 2)?;
    Ok(Value::List(
        system_result(ctx.detached(|| sy::canonical_odes(ctx.core, &eqs, &fs, &t)))?
            .into_iter()
            .map(list)
            .collect(),
    ))
}
pub fn dsolve_system(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(0);
    let eqs = crate::context::iterable_items::iterable_items(ctx, &v)?.ok_or_else(|| {
        Error::InvalidArgument("List of equations should be passed. The input is not valid.".into())
    })?;
    let eqs = eqs
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let fs = match a.value(1) {
        Value::None => None,
        Value::List(v) => Some(
            v.iter()
                .map(|v| ctx.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?,
        ),
        _ => {
            return Err(Error::InvalidArgument(
                "Input to the funcs should be a list of functions.".into(),
            )
            .into());
        }
    };
    let t = if a.value(2).is_none() {
        None
    } else {
        Some(e(ctx, a, 2)?)
    };
    let mut ics = vec![];
    let iv = a.value(3);
    if ctx.truthy(&iv)? {
        let Some(Items::Mapping(kv)) = ctx.items(&iv)? else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'items'",
                ctx.host.type_name(&iv)
            ))
            .into());
        };
        for (k, v) in kv {
            ics.push((ctx.sympify_expr(&k)?, ctx.sympify_expr(&v)?));
        }
    }
    let doit = a.truthy(ctx, 4)?;
    let simplify = a.truthy(ctx, 5)?;
    Ok(Value::List(
        system_result(ctx.detached(|| {
            sy::dsolve_system(
                ctx.core,
                &eqs,
                fs.as_deref(),
                t.as_ref(),
                &ics,
                doit,
                simplify,
            )
        }))?
        .into_iter()
        .map(list)
        .collect(),
    ))
}
thread_local! {static INTEGER_T: std::cell::RefCell<Option<Expr>>=const {std::cell::RefCell::new(None)};}
// A named literal is immutable, but must belong to the calling context.
pub fn integer_t(ctx: &Ctx<'_>) -> Result<Expr> {
    INTEGER_T.with(|slot| {
        let mut cached = slot.borrow_mut();
        if let Some(e) = cached.as_ref() {
            if ctx.core.owns(e) {
                return Ok(e.clone());
            }
        }
        let e = ctx
            .core
            .symbol_with("t", &[(bela_core::assume::Fact::Integer, true)])?;
        *cached = Some(e.clone());
        Ok(e)
    })
}
pub fn parameter(ctx: &Ctx<'_>, a: &Args) -> Result<Option<Expr>> {
    Ok(match a.value(1) {
        Value::None => None,
        Value::Builtin("t") => Some(integer_t(ctx)?),
        v => Some(ctx.convert(&v)?),
    })
}
pub fn diophantine(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eq = a.basic(ctx, 0)?;
    let param = parameter(ctx, a)?;
    let sv = a.value(2);
    let syms = if ctx.truthy(&sv)? {
        let sequence = match &sv {
            Value::List(_) | Value::Tuple(_) | Value::Dict(_) => true,
            Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => true,
            Value::Expr(e)
                if matches!(
                    e.node(),
                    bela_core::Node::Compound(bela_core::Compound::Tuple, _)
                ) =>
            {
                true
            }
            Value::Foreign(_) => ctx.host.has_attr(&sv, "__getitem__"),
            _ => false,
        };
        if !sequence {
            return Err(
                Error::Type("syms should be given as a sequence, e.g. a list".into()).into(),
            );
        }
        Some(es(ctx, &sv)?)
    } else {
        None
    };
    let permute = a.truthy(ctx, 3)?;
    let result = ctx.detached(|| {
        ctx.core
            .diophantine(&eq, param.as_ref(), syms.as_deref(), permute)
    })?;
    Ok(Value::Set(
        result
            .into_iter()
            .map(|row| Value::Tuple(row.into_iter().map(Value::Expr).collect()))
            .collect(),
    ))
}
pub fn diop_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eq = a.basic(ctx, 0)?;
    let param = parameter(ctx, a)?;
    let result = ctx.detached(|| ctx.core.diop_solve(&eq, param.as_ref()))?;
    Ok(match result {
        bela_solvers::diophantine::DiopSolution::Set(rows) => Value::Set(
            rows.into_iter()
                .map(|row| ctx.core.tuple(&row).map(Value::Expr))
                .collect::<bela_core::Result<Vec<_>>>()?,
        ),
        bela_solvers::diophantine::DiopSolution::Tuple(row) => {
            if row.iter().any(Option::is_none) {
                Value::Tuple(
                    row.into_iter()
                        .map(|v| v.map(Value::Expr).unwrap_or(Value::None))
                        .collect(),
                )
            } else {
                Value::Expr(
                    ctx.core
                        .tuple(&row.into_iter().flatten().collect::<Vec<_>>())?,
                )
            }
        }
    })
}

pub static DET_PERM: Op = Op::function(
    "det_perm",
    "sympy.solvers.solvers.det_perm",
    &[pos("M", Ty::Any)],
    Ty::Any,
    det_perm,
);

pub static DET_MINOR: Op = Op::function(
    "det_minor",
    "sympy.solvers.solvers.det_minor",
    &[pos("M", Ty::Any)],
    Ty::Any,
    det_minor,
);

pub static DET_QUICK: Op = Op::function(
    "det_quick",
    "sympy.solvers.solvers.det_quick",
    &[pos("M", Ty::Any), opt("method", Ty::Any, Lit::None)],
    Ty::Any,
    det_quick,
);

pub static INV_QUICK: Op = Op::function(
    "inv_quick",
    "sympy.solvers.solvers.inv_quick",
    &[pos("M", Ty::Any)],
    Ty::Any,
    inv_quick,
);

pub static SOLVE_LINEAR_SYSTEM: Op = Op::function(
    "solve_linear_system",
    "sympy.solvers.solvers.solve_linear_system",
    &[
        pos("system", Ty::Any),
        varargs("symbols", Ty::Expr),
        varkw("flags"),
    ],
    Ty::Any,
    solve_linear_system,
);

pub static MINSOLVE_LINEAR_SYSTEM: Op = Op::function(
    "minsolve_linear_system",
    "sympy.solvers.solvers.minsolve_linear_system",
    &[
        pos("system", Ty::Any),
        varargs("symbols", Ty::Expr),
        varkw("flags"),
    ],
    Ty::Any,
    minsolve_linear_system,
);

pub static SOLVE_LINEAR_SYSTEM_LU: Op = Op::function(
    "solve_linear_system_LU",
    "sympy.solvers.solvers.solve_linear_system_LU",
    &[pos("matrix", Ty::Any), pos("syms", Ty::Any)],
    Ty::Any,
    solve_linear_system_lu,
);

pub static SOLVE_UNDETERMINED_COEFFS: Op = Op::function(
    "solve_undetermined_coeffs",
    "sympy.solvers.solvers.solve_undetermined_coeffs",
    &[
        pos("equ", Ty::Any),
        pos("coeffs", Ty::Any),
        varargs("syms", Ty::Expr),
        varkw("flags"),
    ],
    Ty::Any,
    solve_undetermined_coeffs,
);

pub static MATRIX_EXP: Op = Op::function(
    "matrix_exp",
    "sympy.solvers.ode.systems.matrix_exp",
    &[pos("A", Ty::Any), pos("t", Ty::Any)],
    Ty::Any,
    matrix_exp,
);

pub static MATRIX_EXP_JORDAN_FORM: Op = Op::function(
    "matrix_exp_jordan_form",
    "sympy.solvers.ode.systems.matrix_exp_jordan_form",
    &[pos("A", Ty::Any), pos("t", Ty::Any)],
    Ty::Any,
    matrix_exp_jordan_form,
);

pub static LINODESOLVE_TYPE: Op = Op::function(
    "linodesolve_type",
    "sympy.solvers.ode.systems.linodesolve_type",
    &[
        pos("A", Ty::Any),
        pos("t", Ty::Any),
        opt("b", Ty::Any, Lit::None),
    ],
    Ty::Any,
    linodesolve_type,
);

pub static LINODESOLVE: Op = Op::function(
    "linodesolve",
    "sympy.solvers.ode.systems.linodesolve",
    &[
        pos("A", Ty::Any),
        pos("t", Ty::Any),
        opt("b", Ty::Any, Lit::None),
        opt("B", Ty::Any, Lit::None),
        opt("type", Ty::Any, Lit::Str("auto")),
        opt("doit", Ty::Truthy, Lit::Bool(false)),
        opt("tau", Ty::Any, Lit::None),
    ],
    Ty::Any,
    linodesolve,
);

pub static LINEAR_ODE_TO_MATRIX: Op = Op::function(
    "linear_ode_to_matrix",
    "sympy.solvers.ode.systems.linear_ode_to_matrix",
    &[
        pos("eqs", Ty::Any),
        pos("funcs", Ty::Any),
        pos("t", Ty::Any),
        pos("order", Ty::Any),
    ],
    Ty::Any,
    linear_ode_to_matrix,
);

pub static CANONICAL_ODES: Op = Op::function(
    "canonical_odes",
    "sympy.solvers.ode.systems.canonical_odes",
    &[
        pos("eqs", Ty::Any),
        pos("funcs", Ty::Any),
        pos("t", Ty::Any),
    ],
    Ty::Any,
    canonical_odes,
);

pub static DSOLVE_SYSTEM: Op = Op::function(
    "dsolve_system",
    "sympy.solvers.ode.systems.dsolve_system",
    &[
        pos("eqs", Ty::Any),
        opt("funcs", Ty::Any, Lit::None),
        opt("t", Ty::Any, Lit::None),
        opt("ics", Ty::Any, Lit::None),
        opt("doit", Ty::Truthy, Lit::Bool(false)),
        opt("simplify", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    dsolve_system,
);

pub static DIOPHANTINE: Op = Op::function(
    "diophantine",
    "sympy.solvers.diophantine.diophantine.diophantine",
    &[
        pos("eq", Ty::Expr),
        opt("param", Ty::Any, Lit::Name("t")),
        opt("syms", Ty::Any, Lit::None),
        opt("permute", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    diophantine,
);

pub static DIOP_SOLVE: Op = Op::function(
    "diop_solve",
    "sympy.solvers.diophantine.diophantine.diop_solve",
    &[pos("eq", Ty::Expr), opt("param", Ty::Any, Lit::Name("t"))],
    Ty::Any,
    diop_solve,
);
