//! `DomainMatrix`'s algorithms (`sympy.polys.matrices.domainmatrix`):
//! echelon forms, nullspaces, inverses, determinants, solving,
//! decompositions, characteristic polynomials, denominators and LLL, over
//! [`Value::DomainMatrix`] values and the engine's `bela_polys::matrices`.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;

use num_rational::BigRational;
use bela_core::Error;
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{Rep, SMat, rref as rr};

use super::domainmatrix::{dm_err, out, this};
use crate::bind::Args;
use crate::context::Ctx;
use crate::elements;
use crate::error::{NativeError, Result};
use crate::op::{Kernel, Lit, Op, Param, Ty, kwonly, opt, pos};
use crate::value::Value;

const fn method(
    name: &'static str,
    sympy: &'static str,
    params: &'static [Param],
    k: Kernel,
) -> Op {
    Op::method(name, sympy, "DomainMatrix", params, Ty::Any, k)
}

macro_rules! dm_method {
    ($stat:ident, $name:literal, $params:expr, $kernel:ident) => {
        pub static $stat: Op = method(
            concat!("DomainMatrix.", $name),
            concat!("sympy.polys.matrices.domainmatrix.DomainMatrix.", $name),
            $params,
            $kernel,
        );
    };
}

const SELF: &[Param] = &[pos("self", Ty::Any)];
const SELF_B: &[Param] = &[pos("self", Ty::Any), pos("b", Ty::Any)];
const SELF_DENOM: &[Param] = &[pos("self", Ty::Any), pos("denom", Ty::Any)];
const SELF_CONVERT: &[Param] = &[
    pos("self", Ty::Any),
    opt("convert", Ty::Truthy, Lit::Bool(false)),
];
const LLL: &[Param] = &[
    pos("A", Ty::Any),
    opt("delta", Ty::Any, Lit::Name("MPQ(3,4)")),
];

dm_method!(RANK, "rank", SELF, rank);
pub static CLEAR_DENOMS: Op = method(
    "DomainMatrix.clear_denoms",
    "sympy.polys.matrices.domainmatrix.DomainMatrix.clear_denoms",
    SELF_CONVERT,
    clear_denoms,
)
.borrow_objects();
dm_method!(
    RREF,
    "rref",
    &[
        pos("self", Ty::Any),
        kwonly("method", Ty::Str, Lit::Str("auto"))
    ],
    rref
);
dm_method!(
    RREF_DEN,
    "rref_den",
    &[
        pos("self", Ty::Any),
        kwonly("method", Ty::Str, Lit::Str("auto")),
        kwonly("keep_domain", Ty::Truthy, Lit::Bool(true))
    ],
    rref_den
);
dm_method!(COLUMNSPACE, "columnspace", SELF, columnspace);
dm_method!(ROWSPACE, "rowspace", SELF, rowspace);
dm_method!(
    NULLSPACE,
    "nullspace",
    &[
        pos("self", Ty::Any),
        opt("divide_last", Ty::Truthy, Lit::Bool(false))
    ],
    nullspace
);
dm_method!(
    NULLSPACE_FROM_RREF,
    "nullspace_from_rref",
    &[pos("self", Ty::Any), opt("pivots", Ty::Any, Lit::None)],
    nullspace_from_rref
);
dm_method!(INV, "inv", SELF, inv);
dm_method!(DET, "det", SELF, det);
dm_method!(ADJ_DET, "adj_det", SELF, adj_det);
dm_method!(ADJUGATE, "adjugate", SELF, adjugate);
dm_method!(
    INV_DEN,
    "inv_den",
    &[pos("self", Ty::Any), opt("method", Ty::Any, Lit::None)],
    inv_den
);
dm_method!(
    SOLVE_DEN,
    "solve_den",
    &[
        pos("self", Ty::Any),
        pos("b", Ty::Any),
        opt("method", Ty::Any, Lit::None)
    ],
    solve_den
);
dm_method!(SOLVE_DEN_RREF, "solve_den_rref", SELF_B, solve_den_rref);
dm_method!(
    SOLVE_DEN_CHARPOLY,
    "solve_den_charpoly",
    &[
        pos("self", Ty::Any),
        pos("b", Ty::Any),
        opt("cp", Ty::Any, Lit::None),
        opt("check", Ty::Truthy, Lit::Bool(true))
    ],
    solve_den_charpoly
);
dm_method!(
    ADJ_POLY_DET,
    "adj_poly_det",
    &[pos("self", Ty::Any), opt("cp", Ty::Any, Lit::None)],
    adj_poly_det
);
dm_method!(
    EVAL_POLY,
    "eval_poly",
    &[pos("self", Ty::Any), pos("p", Ty::Any)],
    eval_poly
);
dm_method!(
    EVAL_POLY_MUL,
    "eval_poly_mul",
    &[pos("self", Ty::Any), pos("p", Ty::Any), pos("B", Ty::Any)],
    eval_poly_mul
);
dm_method!(LU, "lu", SELF, lu);
dm_method!(QR, "qr", SELF, qr);
dm_method!(
    LU_SOLVE,
    "lu_solve",
    &[pos("self", Ty::Any), pos("rhs", Ty::Any)],
    lu_solve
);
dm_method!(FFLU, "fflu", SELF, fflu);
dm_method!(CHARPOLY, "charpoly", SELF, charpoly);
dm_method!(
    CHARPOLY_FACTOR_LIST,
    "charpoly_factor_list",
    SELF,
    charpoly_factor_list
);
dm_method!(
    CHARPOLY_FACTOR_BLOCKS,
    "charpoly_factor_blocks",
    SELF,
    charpoly_factor_blocks
);
dm_method!(CHARPOLY_BASE, "charpoly_base", SELF, charpoly_base);
dm_method!(CHARPOLY_BERK, "charpoly_berk", SELF, charpoly_berk);
dm_method!(SCC, "scc", SELF, scc);
dm_method!(CANCEL_DENOM, "cancel_denom", SELF_DENOM, cancel_denom);
dm_method!(
    CANCEL_DENOM_ELEMENTWISE,
    "cancel_denom_elementwise",
    SELF_DENOM,
    cancel_denom_elementwise
);
dm_method!(CONTENT, "content", SELF, content);
dm_method!(PRIMITIVE, "primitive", SELF, primitive);
dm_method!(
    CLEAR_DENOMS_ROWWISE,
    "clear_denoms_rowwise",
    SELF_CONVERT,
    clear_denoms_rowwise
);
dm_method!(LLL_, "lll", LLL, lll);
dm_method!(LLL_TRANSFORM, "lll_transform", LLL, lll_transform);

fn elem(k: &Dom, c: Coef) -> Value {
    Value::element(k, c)
}

fn row(k: &Dom, cs: Vec<Coef>) -> Value {
    Value::List(cs.into_iter().map(|c| elem(k, c)).collect())
}

fn ints(xs: Vec<usize>) -> Value {
    Value::Tuple(xs.into_iter().map(|i| Value::int(i as i64)).collect())
}

/// Another `DomainMatrix` argument.
fn other(ctx: &Ctx<'_>, v: &Value) -> Result<Arc<Rep>> {
    ctx.domain_matrix(v)?.ok_or_else(|| {
        NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'rep'",
            ctx.host.type_name(v)
        )))
    })
}

/// SymPy's `1 / a` for an `ANP` `a` (which has no `__rtruediv__`).
pub fn anp_rtruediv() -> NativeError {
    NativeError::Core(Error::Type(
        "unsupported operand type(s) for /: 'int' and 'ANP'".into(),
    ))
}

fn method_str(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<String> {
    ctx.string(&a.value(i), "method")
}

fn rank(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::int(this(ctx, a)?.rank().map_err(dm_err)? as i64))
}

fn rref(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let method = method_str(ctx, a, 1)?;
    // `_dm_rref` divides the fraction-free form by its denominator, which
    // SymPy's `ANP` can't (`1 / den`).
    if method == "FF" && matches!(m.dom(), Dom::Alg(_)) {
        let (_, d, _) = rr::rref_den(&m, &method, true).map_err(dm_err)?;
        if !m.dom().is_one(&d) {
            return Err(anp_rtruediv());
        }
    }
    let (r, p) = rr::rref(&m, &method).map_err(dm_err)?;
    Ok(Value::Tuple(vec![out(r), ints(p)]))
}

fn rref_den(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let method = method_str(ctx, a, 1)?;
    let keep = a.truthy(ctx, 2)?;
    let (r, d, p) = rr::rref_den(&m, &method, keep).map_err(dm_err)?;
    let d = elem(r.dom(), d);
    Ok(Value::Tuple(vec![out(r), d, ints(p)]))
}

fn not_a_field(m: &Rep) -> Result<()> {
    if !m.dom().is_field() {
        return Err(dm_err(bela_polys::matrices::DMError::NotAField(
            "Not a field".into(),
        )));
    }
    Ok(())
}

fn columnspace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    not_a_field(&m)?;
    let (_, pivots) = rr::rref(&m, "auto").map_err(dm_err)?;
    let rows: Vec<usize> = (0..m.shape().0).collect();
    Ok(out(m.extract(&rows, &pivots)))
}

fn rowspace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    not_a_field(&m)?;
    let (_, pivots) = rr::rref(&m, "auto").map_err(dm_err)?;
    let rows: Vec<usize> = (0..pivots.len()).collect();
    let cols: Vec<usize> = (0..m.shape().1).collect();
    Ok(out(m.extract(&rows, &cols)))
}

fn nullspace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let d = a.truthy(ctx, 1)?;
    Ok(out(m.nullspace(d).map_err(dm_err)?))
}

fn nullspace_from_rref(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let pv = a.value(1);
    let pivots = if pv.is_none() {
        None
    } else {
        let xs = super::domainmatrix::items(ctx, &pv)?;
        Some(
            xs.iter()
                .map(|x| {
                    let i = ctx.index(x, "pivots")?;
                    usize::try_from(i).map_err(|_| {
                        NativeError::Core(Error::Overflow(
                            "can't convert negative int to unsigned".into(),
                        ))
                    })
                })
                .collect::<Result<Vec<_>>>()?,
        )
    };
    super::domainmatrix::check_nullspace_pivots(&m, pivots.as_deref())?;
    Ok(out(m.nullspace_from_rref(pivots.as_deref())))
}

fn inv(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(out(this(ctx, a)?.inv().map_err(dm_err)?))
}

fn det(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let d = m.det().map_err(dm_err)?;
    Ok(elem(m.dom(), d))
}

fn adj_det(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let (adj, d) = m.adj_det().map_err(dm_err)?;
    Ok(Value::Tuple(vec![out(adj), elem(m.dom(), d)]))
}

fn adjugate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (adj, _) = this(ctx, a)?.adj_det().map_err(dm_err)?;
    Ok(out(adj))
}

fn opt_method(ctx: &Ctx<'_>, v: &Value) -> Result<Option<String>> {
    if v.is_none() {
        return Ok(None);
    }
    ctx.string(v, "method").map(Some)
}

fn den_pair(x: Rep, d: Coef) -> Value {
    let d = elem(x.dom(), d);
    Value::Tuple(vec![out(x), d])
}

fn inv_den(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let (r, c) = m.shape();
    let eye = Rep::Sparse(SMat::eye(r, c, m.dom()));
    let method = opt_method(ctx, &a.value(1))?;
    let (x, d) = m.solve_den(&eye, method.as_deref()).map_err(dm_err)?;
    Ok(den_pair(x, d))
}

fn solve_den(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let b = other(ctx, &a.value(1))?;
    let method = opt_method(ctx, &a.value(2))?;
    let (x, d) = m.solve_den(&b, method.as_deref()).map_err(dm_err)?;
    Ok(den_pair(x, d))
}

fn solve_den_rref(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let b = other(ctx, &a.value(1))?;
    let (x, d) = m.solve_den_rref(&b).map_err(dm_err)?;
    Ok(den_pair(x, d))
}

/// A list of elements of `k` (a characteristic polynomial's coefficients).
fn coefs(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<Option<Vec<Coef>>> {
    if v.is_none() {
        return Ok(None);
    }
    let xs = super::domainmatrix::items(ctx, v)?;
    xs.iter()
        .map(|x| elements::elem(ctx, x, k))
        .collect::<Result<Vec<_>>>()
        .map(Some)
}

fn solve_den_charpoly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let b = other(ctx, &a.value(1))?;
    let cp = coefs(ctx, &a.value(2), m.dom())?;
    let check = a.truthy(ctx, 3)?;
    let (x, d) = m.solve_den_charpoly(&b, cp, check).map_err(dm_err)?;
    Ok(den_pair(x, d))
}

fn adj_poly_det(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let cp = coefs(ctx, &a.value(1), m.dom())?;
    let (f, d) = m.adj_poly_det(cp).map_err(dm_err)?;
    Ok(Value::Tuple(vec![row(m.dom(), f), elem(m.dom(), d)]))
}

fn eval_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let p = coefs(ctx, &a.value(1), m.dom())?.unwrap_or_default();
    Ok(out(m.eval_poly(&p).map_err(dm_err)?))
}

fn eval_poly_mul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let p = coefs(ctx, &a.value(1), m.dom())?.unwrap_or_default();
    let b = other(ctx, &a.value(2))?;
    Ok(out(m.eval_poly_mul(&p, &b).map_err(dm_err)?))
}

fn lu(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (l, u, s) = this(ctx, a)?.lu().map_err(dm_err)?;
    let swaps = Value::List(
        s.into_iter()
            .map(|(i, j)| Value::Tuple(vec![Value::int(i as i64), Value::int(j as i64)]))
            .collect(),
    );
    Ok(Value::Tuple(vec![out(l), out(u), swaps]))
}

fn qr(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (q, r) = this(ctx, a)?.qr().map_err(dm_err)?;
    Ok(Value::Tuple(vec![out(q), out(r)]))
}

fn lu_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let b = other(ctx, &a.value(1))?;
    Ok(out(m.lu_solve(&b).map_err(dm_err)?))
}

fn fflu(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, l, d, u) = this(ctx, a)?.fflu().map_err(dm_err)?;
    Ok(Value::Tuple(vec![out(p), out(l), out(d), out(u)]))
}

fn charpoly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    Ok(row(m.dom(), m.charpoly().map_err(dm_err)?))
}

fn factors(k: &Dom, fs: bela_polys::matrices::charpoly::Factors) -> Value {
    Value::List(
        fs.into_iter()
            .map(|(f, e)| Value::Tuple(vec![row(k, f), Value::int(e as i64)]))
            .collect(),
    )
}

fn charpoly_factor_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let list = bela_polys::factorization::charpoly_factor_list(&m).map_err(dm_err)?;
    Ok(factors(m.dom(), list))
}

fn charpoly_factor_blocks(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    Ok(factors(
        m.dom(),
        m.charpoly_factor_blocks().map_err(dm_err)?,
    ))
}

fn charpoly_base(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    Ok(row(m.dom(), m.charpoly_base().map_err(dm_err)?))
}

fn charpoly_berk(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    Ok(row(m.dom(), m.charpoly_berk().map_err(dm_err)?))
}

fn scc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cs = this(ctx, a)?.scc().map_err(dm_err)?;
    Ok(Value::List(
        cs.into_iter()
            .map(|c| Value::List(c.into_iter().map(|i| Value::int(i as i64)).collect()))
            .collect(),
    ))
}

fn cancel_denom(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let d = elements::elem(ctx, &a.value(1), m.dom())?;
    let (r, d) = m.cancel_denom(&d).map_err(dm_err)?;
    Ok(Value::Tuple(vec![out(r), elem(m.dom(), d)]))
}

fn cancel_denom_elementwise(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let d = elements::elem(ctx, &a.value(1), m.dom())?;
    let (n, ds) = m.cancel_denom_elementwise(&d).map_err(dm_err)?;
    Ok(Value::Tuple(vec![out(n), out(ds)]))
}

fn content(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    Ok(elem(m.dom(), m.content()))
}

fn primitive(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let (c, p) = m.primitive().map_err(dm_err)?;
    Ok(Value::Tuple(vec![elem(m.dom(), c), out(p)]))
}

fn clear_denoms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let k = m.dom();
    let ring = if k.has_assoc_ring() {
        k.get_ring()
    } else {
        k.clone()
    };
    let (den, num) = m.clear_denoms(a.truthy(ctx, 1)?).map_err(dm_err)?;
    Ok(Value::Tuple(vec![
        super::domain_scalar::record(
            Value::element(&ring, den),
            if ring == *k {
                ctx.host.borrow_attr(&a.value(0), "domain")?
            } else {
                Value::Domain(ring)
            },
        ),
        out(num),
    ]))
}

/// `A.clear_denoms_rowwise(convert)`: the diagonal matrix of the rows'
/// denominators (sparse) and the numerators.
fn clear_denoms_rowwise(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = this(ctx, a)?;
    let convert = a.truthy(ctx, 1)?;
    let k0 = m.dom().clone();
    let k1 = if k0.has_assoc_ring() {
        k0.get_ring()
    } else {
        k0
    };
    let (dens, num) = m.clear_denoms_rowwise(convert).map_err(dm_err)?;
    let (r, _) = m.shape();
    let mut s = SMat::zeros(r, r, &k1);
    for (i, d) in dens.into_iter().enumerate() {
        if !d.is_zero() {
            s.a.insert(i, std::collections::BTreeMap::from([(i, d)]));
        }
    }
    Ok(Value::Tuple(vec![out(Rep::Sparse(s)), out(num)]))
}

/// `delta` as a rational (`QQ.convert(delta)`), SymPy's `MPQ(3, 4)` by
/// default.
pub fn delta(ctx: &Ctx<'_>, a: &Args) -> Result<BigRational> {
    match a.given(1) {
        None => Ok(BigRational::new(3.into(), 4.into())),
        Some(v) => match elements::convert(ctx, v, &Dom::QQ)? {
            Coef::Rat(q) => Ok(q),
            Coef::Int(n) => Ok(BigRational::from_integer(n)),
            _ => Err(NativeError::Core(Error::Type("expected a rational".into()))),
        },
    }
}

/// `A.lll(delta)`: the dense reduction (a sparse matrix through its dense
/// form, back to sparse).
fn lll_of(ctx: &Ctx<'_>, a: &Args, transform: bool) -> Result<(Rep, Option<Rep>)> {
    let m = this(ctx, a)?;
    let d = delta(ctx, a)?;
    let (y, t) = bela_polys::matrices::lll::lll(&m.to_dense(), &d, transform).map_err(dm_err)?;
    let like = |x| {
        if m.is_dense() {
            Rep::Dense(x)
        } else {
            Rep::Sparse(bela_polys::matrices::DMat::to_sparse(&x))
        }
    };
    Ok((like(y), t.map(like)))
}

fn lll(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(out(lll_of(ctx, a, false)?.0))
}

fn lll_transform(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (y, t) = lll_of(ctx, a, true)?;
    Ok(Value::Tuple(vec![out(y), out(t.expect("a transform"))]))
}
