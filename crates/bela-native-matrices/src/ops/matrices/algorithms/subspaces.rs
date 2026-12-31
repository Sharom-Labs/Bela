//! Row reduction results: the null, column and row spaces, the echelon
//! form, and the characteristic polynomial.
use bela_matrix::prelude::DmSymbolicContext as _;
use bela_matrix::prelude::ReduceContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;
use bela_core::{Expr, Node};

use super::elimination::CallbackPolicy;
use super::shape::non_square;
use super::{ints, matrix_method, recv, same};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Ty, opt, pos};
use crate::value::Value;

const SELF: crate::op::Param = pos("self", Ty::Matrix);
const SIMPLIFY: crate::op::Param = opt("simplify", Ty::Callable, Lit::Bool(false));
const ISZERO: crate::op::Param = opt("iszerofunc", Ty::Callable, Lit::Name("_iszero"));

matrix_method!(
    NULLSPACE,
    "nullspace",
    &[SELF, SIMPLIFY, ISZERO],
    Ty::Any,
    nullspace
);
matrix_method!(
    COLUMNSPACE,
    "columnspace",
    &[SELF, SIMPLIFY],
    Ty::Any,
    columnspace
);
matrix_method!(ROWSPACE, "rowspace", &[SELF, SIMPLIFY], Ty::Any, rowspace);
matrix_method!(
    ECHELON_FORM,
    "echelon_form",
    &[
        SELF,
        ISZERO,
        SIMPLIFY,
        opt("with_pivots", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    echelon_form
);
matrix_method!(
    CHARPOLY,
    "charpoly",
    &[
        SELF,
        opt("x", Ty::Any, Lit::Str("lambda")),
        opt("simplify", Ty::Callable, Lit::Name("_simplify")),
    ],
    Ty::Any,
    charpoly
);

/// The basis `kind` (`"nullspace"`, ...) under the zero test and
/// simplifier given.
fn basis(ctx: &Ctx<'_>, a: &Args, kind: &str, zero: Value, simplify: Value) -> Result<Value> {
    let m = recv(ctx, a)?;
    let mut p = CallbackPolicy::new(ctx, zero, simplify);
    let fast = match kind {
        _ if !p.supports_exact_domains() => None,
        "nullspace" => p.run(|core, _| Ok(core.matrix_nullspace_polynomial(&m)?))?,
        "columnspace" => p.run(|core, _| Ok(core.matrix_columnspace_polynomial(&m)?))?,
        _ => None,
    };
    let vs = match fast {
        Some(result) => result,
        None => p.run(|core, p| core.matrix_basis_with(&m, kind, p))?,
    };
    Ok(Value::List(vs.into_iter().map(same).collect()))
}

fn nullspace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    basis(ctx, a, "nullspace", a.value(2), a.value(1))
}

fn columnspace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    basis(ctx, a, "columnspace", Value::Builtin("_iszero"), a.value(1))
}

fn rowspace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    basis(ctx, a, "rowspace", Value::Builtin("_iszero"), a.value(1))
}

/// `M.echelon_form(iszerofunc=_iszero, simplify=False, with_pivots=False)`.
fn echelon_form(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let mut p = CallbackPolicy::new(ctx, a.value(1), a.value(2));
    let r = p.run(|core, p| core.matrix_row_reduce_with(&m, true, false, false, p))?;
    let mat = same(r.matrix);
    if a.truthy(ctx, 3)? {
        return Ok(Value::Tuple(vec![mat, Value::Tuple(ints(r.pivots))]));
    }
    Ok(mat)
}

/// SymPy's `uniquely_named_symbol(x, [M], modify=lambda s: '_' + s)`:
/// `str(x)`, prefixed with `_` while a symbol (or undefined function) of
/// the entries has that name.
pub fn unique_symbol(ctx: &Ctx<'_>, m: &Matrix, x: &Value) -> Result<Expr> {
    let mut name = ctx.host.to_str(x)?;
    let mut names = std::collections::HashSet::new();
    for n in bela_core::traverse::post_order(&m.data) {
        match n.node() {
            Node::Symbol(s) => {
                names.insert(s.name().to_string());
            }
            Node::Apply(h, _) if h.is_undefined() => {
                names.insert(h.name().to_string());
            }
            _ => {}
        }
    }
    while names.contains(&name) {
        name = format!("_{name}");
    }
    Ok(ctx.core.symbol(&name))
}

/// `M.charpoly(x='lambda', simplify=_simplify)`: a `PurePoly` over the
/// entries' domain.
fn charpoly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    if !m.is_square() {
        return Err(non_square());
    }
    let simplify = a.value(2);
    if !ctx.host.is_builtin(&simplify, "_simplify") {
        return Err(crate::error::transport(MatrixError::NotImplemented(
            "charpoly with a custom simplify".into(),
        )));
    }
    let x = unique_symbol(ctx, &m, &a.value(1))?;
    let core = ctx.core;
    let p = ctx.detached(|| core.matrix_charpoly_poly(&m, &x))?;
    Ok(Value::poly(p, true))
}
