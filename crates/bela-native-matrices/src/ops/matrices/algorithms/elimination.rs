//! Explicit-matrix methods: `det`, `rank` and `rref`
//! (`sympy.matrices.matrixbase.MatrixBase`).
//!
//! The zero test (`iszerofunc`) and the pivot simplifier (`simplify`) are
//! callbacks: a host function the engine calls per entry, through the
//! [`Host`](crate::Host). SymPy compares their results by truth, by `==`
//! with `True`/`False`, and by identity with `False`; [`CallbackPolicy`]
//! keeps those three apart as the engine's elimination policy requires.
use bela_matrix::prelude::DetContext as _;
use bela_matrix::prelude::DmSymbolicContext as _;
use bela_matrix::prelude::PolicyContext as _;
use bela_matrix::prelude::ReduceContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use bela_core::matrix_data::DetMethod;
use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::ZeroTest;
use bela_core::{Error, Expr, Number};
use bela_matrix::EliminationPolicy;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{MatrixClass, Value};

pub static DET: Op = Op::method(
    "MatrixBase.det",
    "sympy.matrices.matrixbase.MatrixBase.det",
    "MatrixBase",
    &[
        pos("self", Ty::Matrix),
        opt("method", Ty::Str, Lit::Str("bareiss")),
        opt("iszerofunc", Ty::Callable, Lit::None),
    ],
    Ty::Expr,
    det,
);

pub static RANK: Op = Op::method(
    "MatrixBase.rank",
    "sympy.matrices.matrixbase.MatrixBase.rank",
    "MatrixBase",
    &[
        pos("self", Ty::Matrix),
        opt("iszerofunc", Ty::Callable, Lit::Name("_iszero")),
        opt("simplify", Ty::Callable, Lit::Bool(false)),
    ],
    Ty::Int,
    rank,
);

pub static RREF: Op = Op::method(
    "MatrixBase.rref",
    "sympy.matrices.matrixbase.MatrixBase.rref",
    "MatrixBase",
    &[
        pos("self", Ty::Matrix),
        opt("iszerofunc", Ty::Callable, Lit::Name("_iszero")),
        opt("simplify", Ty::Callable, Lit::Bool(false)),
        opt("pivots", Ty::Truthy, Lit::Bool(true)),
        opt("normalize_last", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Matrix,
    rref,
);

/// The engine's elimination policy over host callbacks.
pub struct CallbackPolicy<'c, 'a> {
    ctx: &'c Ctx<'a>,
    /// A custom zero test; None: the native `default_zero`.
    zero: Option<Value>,
    /// A custom pivot simplifier (a plain function), else the native one.
    simplify: Option<Value>,
    default_zero: ZeroTest,
}

impl<'c, 'a> CallbackPolicy<'c, 'a> {
    /// `iszerofunc` (the named default `_iszero` is the native test; any
    /// other value, `None` included, is called as SymPy calls it) and
    /// `simplify` (kept only when it is a plain function, as SymPy's
    /// `_get_intermediate_simp` does).
    pub fn new(ctx: &'c Ctx<'a>, zero: Value, simplify: Value) -> Self {
        let zero = match zero {
            Value::Builtin("_iszero") => None,
            z => Some(z),
        };
        let simplify = Some(simplify).filter(|s| ctx.host.is_function(s));
        CallbackPolicy {
            ctx,
            zero,
            simplify,
            default_zero: ZeroTest::IsZero,
        }
    }
    pub fn supports_exact_domains(&self) -> bool {
        self.zero.is_none() && self.simplify.is_none()
    }

    /// An elimination with this policy. Without a callback, its arithmetic can
    /// be left at any point when the user stops it.
    pub fn run<T>(&mut self, f: impl FnOnce(&bela_core::Context, &mut Self) -> Result<T>) -> Result<T> {
        let core = self.ctx.core;
        if self.supports_exact_domains() {
            bela_core::interrupt::stoppable(|| f(core, self))?
        } else {
            f(core, self)
        }
    }
}

impl EliminationPolicy for CallbackPolicy<'_, '_> {
    type Value = Value;
    type Error = NativeError;

    fn test(&mut self, x: &Expr) -> Result<Value> {
        if let Some(z) = &self.zero {
            return self.ctx.host.call(z, vec![Value::Expr(x.clone())]);
        }
        Ok(match self.ctx.core.zero_test(self.default_zero, x) {
            Some(b) => Value::Bool(b),
            None => Value::None,
        })
    }
    fn is_given(&self) -> bool {
        self.zero.is_some()
    }
    fn truth(&self, v: &Value) -> Result<bool> {
        self.ctx.truthy(v)
    }
    fn eq(&self, v: &Value, b: bool) -> Result<bool> {
        self.ctx.host.eq_bool(v, b)
    }
    fn unknown(&self, v: &Value) -> bool {
        v.is_none()
    }
    fn eq_none(&self, v: &Value) -> Result<bool> {
        self.ctx.host.eq_none(v)
    }
    fn known(&self, v: &Value) -> Result<bool> {
        Ok(self.ctx.host.eq_bool(v, true)? || self.ctx.host.eq_bool(v, false)?)
    }
    fn false_identity(&self, v: &Value) -> bool {
        matches!(v, Value::Bool(false))
    }
    fn simplify_changed(&mut self, x: &Expr) -> Result<(Expr, bool)> {
        if let Some(s) = &self.simplify {
            let input = Value::Expr(x.clone());
            let out = self.ctx.host.call(s, vec![input.clone()])?;
            let changed = !self.ctx.host.same_object(&out, &input);
            return Ok((self.ctx.convert(&out)?, changed));
        }
        let v = self.simplify(x)?;
        let changed = v != *x;
        Ok((v, changed))
    }
    fn simplify(&mut self, x: &Expr) -> Result<Expr> {
        if let Some(s) = &self.simplify {
            let out = self.ctx.host.call(s, vec![Value::Expr(x.clone())])?;
            return self.ctx.convert(&out);
        }
        if let Some(r) = self.ctx.host.simplify_hook(x)? {
            return Ok(r);
        }
        Ok(self.ctx.core.matrix_pivot_simplify(x)?)
    }
}

/// `method.lower()`.
pub fn lower(ctx: &Ctx<'_>, v: &Value) -> Result<String> {
    match v {
        Value::Str(s) => Ok(s.to_lowercase()),
        other => match ctx.host.str_arg(other) {
            Some(s) => Ok(s.to_lowercase()),
            None => Err(NativeError::Core(Error::Attribute(format!(
                "'{}' object has no attribute 'lower'",
                ctx.host.type_name(other)
            )))),
        },
    }
}

/// `M.det(method="bareiss", iszerofunc=None)`.
fn det(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    det_of(ctx, &receiver, &a.value(1), a.value(2)).map(Value::Expr)
}

/// `M.det(method, iszerofunc)` of the matrix value `m`, its arguments
/// checked in SymPy's order (the method name, the zero test, then the
/// matrix).
pub fn det_of(ctx: &Ctx<'_>, m: &Value, method: &Value, zero: Value) -> Result<Expr> {
    let mut method = lower(ctx, method)?;
    match method.as_str() {
        "bareis" => method = "bareiss".into(),
        "det_lu" => method = "lu".into(),
        _ => {}
    }
    let known = ["bareiss", "berkowitz", "lu", "domain-ge", "bird", "laplace"];
    if !known.contains(&method.as_str()) {
        return Err(NativeError::Core(Error::InvalidArgument(format!(
            "Determinant method '{method}' unrecognized"
        ))));
    }
    if !zero.is_none() && !ctx.host.is_function(&zero) {
        return Err(NativeError::Core(Error::InvalidArgument(format!(
            "Zero testing method '{}' unrecognized",
            ctx.host.to_str(&zero)?
        ))));
    }
    let m = ctx.host.matrix(m)?;
    det_matrix(ctx, &m, &method, zero)
}

/// `det` of an explicit matrix by a known (lowercase) method name.
pub fn det_matrix(ctx: &Ctx<'_>, m: &Matrix, method: &str, zero: Value) -> Result<Expr> {
    let method = DetMethod::from_name(method).ok_or_else(|| {
        NativeError::Core(Error::InvalidArgument(format!(
            "Determinant method '{method}' unrecognized"
        )))
    })?;
    // `det`'s `iszerofunc=None` is the method's own default test.
    let zero = if zero.is_none() {
        Value::Builtin("_iszero")
    } else {
        zero
    };
    let mut p = CallbackPolicy::new(ctx, zero, Value::None);
    if method == DetMethod::Bareiss {
        p.default_zero = ZeroTest::ExpandMul;
    }
    if method == DetMethod::Bareiss && p.zero.is_none() {
        if let Some(det) = p.run(|core, _| Ok(core.matrix_det_polynomial(m)?))? {
            return Ok(det);
        }
    }
    p.run(|core, p| core.matrix_det_with(m, method, p))
}

/// `M.rank(iszerofunc=_iszero, simplify=False)`.
fn rank(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = ctx.host.matrix(&a.value(0))?;
    let mut p = CallbackPolicy::new(ctx, a.value(1), a.value(2));
    if p.zero.is_none() && p.simplify.is_none() {
        if let Some(rank) = p.run(|core, _| Ok(core.matrix_rank_polynomial(&m)?))? {
            return Ok(Value::int(rank as i64));
        }
    }
    let r = p.run(|core, p| core.matrix_rank_with(&m, p))?;
    Ok(Value::int(r as i64))
}

/// `M.rref(iszerofunc=_iszero, simplify=False, pivots=True,
/// normalize_last=True)`: the reduced matrix (a `MutableDenseMatrix` when
/// SymPy reduces a matrix of rationals as a `DomainMatrix`, else the
/// receiver's class) and, with `pivots`, the pivot columns.
fn rref(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let m = ctx.host.matrix(&receiver)?;
    let normalize_last = ctx.host.strict_bool(&a.value(4), "normalize_last")?;
    let mut p = CallbackPolicy::new(ctx, a.value(1), a.value(2));
    let fast = if normalize_last && p.supports_exact_domains() {
        p.run(|core, _| Ok(core.matrix_rref_polynomial(&m)?))?
    } else {
        None
    };
    let (t, piv) = match fast {
        Some(result) => result,
        None => p.run(|core, p| core.matrix_rref_with(&m, normalize_last, p))?,
    };
    let rational = m.data.iter().all(|e| {
        matches!(
            e.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
    });
    let class = if rational && ctx.host.matrix_domain_rep(&receiver)? {
        MatrixClass::MutableDense
    } else {
        MatrixClass::Receiver
    };
    let mat = matrix_owner::values::from_arc(std::sync::Arc::new((t, class)));
    if a.truthy(ctx, 3)? {
        let piv = piv.into_iter().map(|i| Value::int(i as i64)).collect();
        return Ok(Value::Tuple(vec![mat, Value::Tuple(piv)]));
    }
    Ok(mat)
}
