//! `sympy.combinatorics.tensor_can` and the canonicalization checks of
//! `sympy.combinatorics.testutil`.

use bela_combinatorics::perm::Af;
use bela_combinatorics::tensor_can::{self as tc, Metrics, TensorSpec, bsgs};

use super::support::*;
use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::value::Value;

macro_rules! func {
    ($id:ident, $module:literal, $name:literal, [$($p:expr),* $(,)?], $k:expr) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.combinatorics.", $module, ".", $name),
            &[$($p),*],
            Ty::Any,
            $k,
        );
    };
}

const SYM: &str = "sym must be 0, 1 or None";

/// A metric symmetry: `None`, 0 (symmetric) or 1 (antisymmetric).
fn sym_of(v: &Value, msg: &str) -> Result<bsgs::Sym> {
    let n = match v {
        Value::None => return Ok(None),
        Value::Int(i) => i.to_i64(),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Expr(e) => match e.as_number() {
            Some(bela_core::Number::Integer(i)) => i.to_i64(),
            _ => None,
        },
        _ => None,
    };
    match n {
        Some(v @ (0 | 1)) => Ok(Some(v)),
        _ => Err(value_error(msg)),
    }
}

/// Generators given as permutations or as array forms.
fn gens_of(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Af>> {
    items(ctx, v)?
        .iter()
        .map(|g| match try_af(ctx, g)? {
            Some(a) => Ok(a),
            None => usize_list(ctx, g),
        })
        .collect()
}

fn lists(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Vec<usize>>> {
    items(ctx, v)?.iter().map(|x| usize_list(ctx, x)).collect()
}

/// The `(key, value)` items of a `dict`.
fn dict_items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<(Value, Value)>> {
    match v {
        Value::Dict(d) => Ok(d.clone()),
        _ => match ctx.items(v)? {
            Some(Items::Mapping(d)) => Ok(d),
            _ => Err(type_error(format!(
                "'{}' object cannot be cast as 'dict'",
                ctx.host.type_name(v)
            ))),
        },
    }
}

/// `0` (the tensor vanishes) or the canonical array form.
fn canon_out(r: Option<Af>) -> Value {
    match r {
        Some(a) => ints(&a),
        None => Value::int(0),
    }
}

fn bsgs_out(ctx: &Ctx<'_>, base: &[usize], gens: &[Af]) -> Result<Value> {
    Ok(Value::Tuple(vec![ints(base), perms(ctx, gens)?]))
}

fn sized_out(ctx: &Ctx<'_>, r: (usize, Vec<usize>, Vec<Af>)) -> Result<Value> {
    Ok(Value::Tuple(vec![int(r.0), ints(&r.1), perms(ctx, &r.2)?]))
}

fn flag(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<bool> {
    ctx.truthy(&a.value(i))
}

func!(
    DUMMY_SGS,
    "tensor_can",
    "dummy_sgs",
    [
        pos("dummies", Ty::Any),
        pos("sym", Ty::Any),
        pos("n", Ty::Any)
    ],
    |ctx, a| {
        let d = usize_list(ctx, &a.value(0))?;
        // SymPy tests `sym is not None`, then `sym == 1`.
        let s = match a.value(1) {
            Value::None => None,
            v => Some(i64::from(sym_of(&v, SYM).ok() == Some(Some(1)))),
        };
        let n = py_usize(ctx, &a.value(2))?;
        Ok(int_lists(&bsgs::dummy_sgs(&d, s, n).map_err(cerr)?))
    }
);

func!(
    TRANSVERSAL2COSET,
    "tensor_can",
    "transversal2coset",
    [
        pos("size", Ty::Any),
        pos("base", Ty::Any),
        pos("transversal", Ty::Any)
    ],
    |ctx, a| {
        let size = py_i64(ctx, &a.value(0))?.max(0) as usize;
        let base = usize_list(ctx, &a.value(1))?;
        let trs = items(ctx, &a.value(2))?;
        let trivial = Value::List(vec![ints(&(0..size).collect::<Vec<_>>())]);
        let mut out = Vec::new();
        let mut last = None;
        let mut j = 0;
        for i in 0..size {
            if base.contains(&i) {
                let t = trs.get(j).ok_or_else(index_error)?;
                let mut rows = dict_items(ctx, t)?
                    .iter()
                    .map(|(_, v)| usize_list(ctx, v))
                    .collect::<Result<Vec<_>>>()?;
                rows.sort();
                last = Some(i);
                j += 1;
                out.push(int_lists(&rows));
            } else {
                out.push(trivial.clone());
            }
        }
        // SymPy walks back over the trailing trivial cosets (and past the
        // start of the list when every coset is trivial).
        let last = last.ok_or_else(index_error)?;
        out.truncate(last + 1);
        Ok(Value::List(out))
    }
);

func!(
    DOUBLE_COSET_CAN_REP,
    "tensor_can",
    "double_coset_can_rep",
    [
        pos("dummies", Ty::Any),
        pos("sym", Ty::Any),
        pos("b_S", Ty::Any),
        pos("sgens", Ty::Any),
        pos("S_transversals", Ty::Any),
        pos("g", Ty::Any),
    ],
    |ctx, a| {
        let dummies = lists(ctx, &a.value(0))?;
        let syms = items(ctx, &a.value(1))?
            .iter()
            .map(|s| sym_of(s, SYM))
            .collect::<Result<Vec<_>>>()?;
        let b_s = usize_list(ctx, &a.value(2))?;
        // `sgensx = [h._array_form for h in sgens]`: Permutations only.
        let sgens = items(ctx, &a.value(3))?
            .iter()
            .map(|h| match try_af(ctx, h)? {
                Some(a) => Ok(a),
                None => Err(crate::error::NativeError::Core(
                    bela_core::Error::Attribute(format!(
                        "'{}' object has no attribute '_array_form'",
                        ctx.host.type_name(h)
                    )),
                )),
            })
            .collect::<Result<Vec<_>>>()?;
        let trs = items(ctx, &a.value(4))?
            .iter()
            .map(|d| {
                dict_items(ctx, d)?
                    .iter()
                    .map(|(k, v)| Ok((py_usize(ctx, k)?, usize_list(ctx, v)?)))
                    .collect::<Result<_>>()
            })
            .collect::<Result<Vec<_>>>()?;
        let g = af(ctx, &a.value(5))?;
        Ok(canon_out(
            tc::double_coset_can_rep(&dummies, &syms, &b_s, &sgens, &trs, &g).map_err(cerr)?,
        ))
    }
);

func!(
    CANONICAL_FREE,
    "tensor_can",
    "canonical_free",
    [
        pos("base", Ty::Any),
        pos("gens", Ty::Any),
        pos("g", Ty::Any),
        pos("num_free", Ty::Any),
    ],
    |ctx, a| {
        let base = usize_list(ctx, &a.value(0))?;
        let gens = gens_of(ctx, &a.value(1))?;
        let g = af(ctx, &a.value(2))?;
        let n = py_usize(ctx, &a.value(3))?;
        // SymPy's errors where the transversals and `h1.index(ix)` would
        // read past the arrays (were panics).
        if !base.is_empty() {
            let Some(degree) = gens.first().map(Vec::len) else {
                return Err(index_error());
            };
            if base.iter().any(|&b| b >= degree) {
                return Err(crate::error::NativeError::Core(bela_core::Error::Index(
                    "list assignment index out of range".into(),
                )));
            }
            if g.len() < degree {
                return Err(index_error());
            }
            if n > degree {
                return Err(value_error(format!("{degree} is not in list")));
            }
        }
        Ok(ints(&tc::canonical_free(&base, &gens, &g, n)))
    }
);

fn metrics(ctx: &Ctx<'_>, dummies: &Value, msym: &Value) -> Result<Metrics> {
    if let Value::List(syms) = msym {
        let syms = syms
            .iter()
            .map(|s| sym_of(s, "msym entries must be 0, 1 or None"))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Metrics::Many(lists(ctx, dummies)?, syms));
    }
    let s = sym_of(msym, "msym must be 0, 1 or None")?;
    Ok(Metrics::One(usize_list(ctx, dummies)?, s))
}

fn specs(ctx: &Ctx<'_>, v: &[Value]) -> Result<Vec<TensorSpec>> {
    v.iter()
        .map(|t| {
            let t = items(ctx, t)?;
            let [base, gens, n, sym] = t.as_slice() else {
                return Err(value_error(format!(
                    "not enough values to unpack (expected 4, got {})",
                    t.len()
                )));
            };
            Ok(TensorSpec {
                base: usize_list(ctx, base)?,
                gens: gens_of(ctx, gens)?,
                n: py_usize(ctx, n)?,
                sym: sym_of(sym, SYM)?,
            })
        })
        .collect()
}

fn canonicalize(ctx: &Ctx<'_>, a: &Args, naive: bool) -> Result<Value> {
    let g = af(ctx, &a.value(0))?;
    let m = metrics(ctx, &a.value(1), &a.value(2))?;
    let v = specs(ctx, &a.varargs)?;
    let r = if naive {
        tc::canonicalize_naive(&g, &m, &v)
    } else {
        tc::canonicalize(&g, &m, &v)
    };
    Ok(canon_out(r.map_err(cerr)?))
}

func!(
    CANONICALIZE,
    "tensor_can",
    "canonicalize",
    [
        pos("g", Ty::Any),
        pos("dummies", Ty::Any),
        pos("msym", Ty::Any),
        varargs("v", Ty::Any),
    ],
    |ctx, a| canonicalize(ctx, a, false)
);

func!(
    CANONICALIZE_NAIVE,
    "testutil",
    "canonicalize_naive",
    [
        pos("g", Ty::Any),
        pos("dummies", Ty::Any),
        pos("sym", Ty::Any),
        varargs("v", Ty::Any),
    ],
    |ctx, a| canonicalize(ctx, a, true)
);

func!(
    GRAPH_CERTIFICATE,
    "testutil",
    "graph_certificate",
    [pos("gr", Ty::Any)],
    |ctx, a| {
        let gr = dict_items(ctx, &a.value(0))?
            .iter()
            .map(|(k, v)| Ok((py_usize(ctx, k)?, usize_list(ctx, v)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(canon_out(tc::graph_certificate(&gr).map_err(cerr)?))
    }
);

func!(
    PERM_AF_DIRECT_PRODUCT,
    "tensor_can",
    "perm_af_direct_product",
    [
        pos("gens1", Ty::Any),
        pos("gens2", Ty::Any),
        opt("signed", Ty::Any, Lit::Bool(true)),
    ],
    |ctx, a| {
        let g1 = lists(ctx, &a.value(0))?;
        let g2 = lists(ctx, &a.value(1))?;
        let r = bsgs::try_perm_af_direct_product(&g1, &g2, flag(ctx, a, 2)?)
            .ok_or_else(|| bela_core::Error::Index("list index out of range".into()))?;
        Ok(int_lists(&r))
    }
);

func!(
    BSGS_DIRECT_PRODUCT,
    "tensor_can",
    "bsgs_direct_product",
    [
        pos("base1", Ty::Any),
        pos("gens1", Ty::Any),
        pos("base2", Ty::Any),
        pos("gens2", Ty::Any),
        opt("signed", Ty::Any, Lit::Bool(true)),
    ],
    |ctx, a| {
        let (b, g) = bsgs::try_bsgs_direct_product(
            &usize_list(ctx, &a.value(0))?,
            &afs(ctx, &a.value(1))?,
            &usize_list(ctx, &a.value(2))?,
            &afs(ctx, &a.value(3))?,
            flag(ctx, a, 4)?,
        )
        .ok_or_else(|| bela_core::Error::Index("list index out of range".into()))?;
        bsgs_out(ctx, &b, &g)
    }
);

func!(
    GET_SYMMETRIC_GROUP_SGS,
    "tensor_can",
    "get_symmetric_group_sgs",
    [pos("n", Ty::Any), opt("antisym", Ty::Any, Lit::Bool(false))],
    |ctx, a| {
        let (b, g) = bsgs::symmetric_group_sgs(py_usize(ctx, &a.value(0))?, flag(ctx, a, 1)?);
        bsgs_out(ctx, &b, &g)
    }
);

func!(
    GET_TRANSVERSALS,
    "tensor_can",
    "get_transversals",
    [pos("base", Ty::Any), pos("gens", Ty::Any)],
    |ctx, a| {
        let (base, gens) = (usize_list(ctx, &a.value(0))?, afs(ctx, &a.value(1))?);
        // `degree = gens[0].size`, then `_orbit_transversal`'s
        // `used[alpha] = True` for each base point.
        if !base.is_empty() {
            let Some(g0) = gens.first() else {
                return Err(index_error());
            };
            if base.iter().any(|&b| b >= g0.len()) {
                return Err(
                    bela_core::Error::Index("list assignment index out of range".into()).into(),
                );
            }
        }
        let trs = bsgs::get_transversals(&base, &gens);
        Ok(Value::List(
            trs.iter()
                .map(|t| Value::Dict(t.items().iter().map(|(k, v)| (int(*k), ints(v))).collect()))
                .collect(),
        ))
    }
);

func!(
    GET_MINIMAL_BSGS,
    "tensor_can",
    "get_minimal_bsgs",
    [pos("base", Ty::Any), pos("gens", Ty::Any)],
    |ctx, a| match bsgs::get_minimal_bsgs(&afs(ctx, &a.value(1))?) {
        Some((b, g)) => bsgs_out(ctx, &b, &g),
        None => Ok(Value::None),
    }
);

fn tensor_type(
    ctx: &Ctx<'_>,
    base: &Value,
    gens: &Value,
    free: &Value,
    sym: &Value,
) -> Result<bsgs::TensorType> {
    let t = bsgs::TensorType {
        base: usize_list(ctx, base)?,
        gens: afs(ctx, gens)?,
        free: lists(ctx, free)?,
        sym: sym_of(sym, SYM)?,
    };
    // A free index past the slots reads past a generator's array form
    // (SymPy's IndexError; was a panic).
    if let Some(size) = t.gens.first().map(Vec::len)
        && t.free.iter().flatten().any(|&i| i >= size)
    {
        return Err(index_error());
    }
    Ok(t)
}

func!(
    TENSOR_GENS,
    "tensor_can",
    "tensor_gens",
    [
        pos("base", Ty::Any),
        pos("gens", Ty::Any),
        pos("list_free_indices", Ty::Any),
        opt("sym", Ty::Any, Lit::Int(0)),
    ],
    |ctx, a| {
        let t = tensor_type(ctx, &a.value(0), &a.value(1), &a.value(2), &a.value(3))?;
        sized_out(ctx, bsgs::tensor_gens(&t))
    }
);

func!(
    GENS_PRODUCTS,
    "tensor_can",
    "gens_products",
    [varargs("v", Ty::Any)],
    |ctx, a| {
        let types = a
            .varargs
            .iter()
            .map(|t| {
                let t = items(ctx, t)?;
                let [base, gens, free, sym] = t.as_slice() else {
                    return Err(value_error(format!(
                        "not enough values to unpack (expected 4, got {})",
                        t.len()
                    )));
                };
                tensor_type(ctx, base, gens, free, sym)
            })
            .collect::<Result<Vec<_>>>()?;
        if types.is_empty() {
            return Err(index_error());
        }
        sized_out(ctx, bsgs::gens_products(&types))
    }
);
