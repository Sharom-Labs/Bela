//! `TensMul`: products of tensors and a coefficient, with the Einstein
//! summation of repeated indices.
#[allow(unused_imports)]
use crate::prelude::*;

use super::expr::{
    coeff, components, get_dummy_indices, get_free_indices, get_indices, replace_indices,
};
use super::structure::{DummyNames, IndexStructure};
use super::{
    T, class, index_type, is, is_index, is_tens_expr, is_tensor, is_up, name, neg, raw, value_error,
};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};

/// A dummy pair found by `_indices_to_free_dum`: the contravariant index,
/// the arguments and the positions of its two occurrences.
#[derive(Clone, Debug)]
pub struct DummyData {
    pub index: Expr,
    pub arg_up: usize,
    pub arg_down: usize,
    pub pos_up: usize,
    pub pos_down: usize,
}

/// `TensMul._indices_to_free_dum(args_indices)`: the indices, the free ones
/// with their positions, their names, and the dummy pairs.
#[allow(clippy::type_complexity)]
pub fn indices_to_free_dum(
    args_indices: &[Vec<Expr>],
) -> Result<(Vec<Expr>, Vec<(Expr, usize)>, Vec<String>, Vec<DummyData>)> {
    let mut free1: Vec<(Expr, usize)> = vec![];
    let mut free2: Vec<(Expr, usize)> = vec![];
    let mut dummy = vec![];
    let mut indices = vec![];
    let mut pos2 = 0;
    for (pos1, arg_indices) in args_indices.iter().enumerate() {
        for index in arg_indices {
            if !is_index(index) {
                return Err(Error::Type("expected TensorIndex".into()));
            }
            let n = neg(index);
            if let Some(k) = free1.iter().position(|(i, _)| *i == n) {
                let (_, other1) = free1.remove(k);
                let k2 = free2.iter().position(|(i, _)| *i == n).unwrap();
                let (_, other2) = free2.remove(k2);
                if is_up(index) {
                    dummy.push(DummyData {
                        index: index.clone(),
                        arg_up: pos1,
                        arg_down: other1,
                        pos_up: pos2,
                        pos_down: other2,
                    });
                } else {
                    dummy.push(DummyData {
                        index: n.clone(),
                        arg_up: other1,
                        arg_down: pos1,
                        pos_up: other2,
                        pos_down: pos2,
                    });
                }
                indices.push(index.clone());
            } else if free1.iter().any(|(i, _)| i == index) {
                return Err(value_error(format!("Repeated index: {}", index_str(index))));
            } else {
                free1.push((index.clone(), pos1));
                free2.push((index.clone(), pos2));
                indices.push(index.clone());
            }
            pos2 += 1;
        }
    }
    let names = free2.iter().map(|(i, _)| name(i)).collect();
    dummy.sort_by_key(|d| d.pos_up);
    Ok((indices, free2, names, dummy))
}

/// How an index prints (`-name` when covariant).
pub(crate) fn index_str(i: &Expr) -> String {
    if is_up(i) {
        name(i)
    } else {
        format!("-{}", name(i))
    }
}

/// The indices, free indices and dummy pairs of a product of `args`.
#[allow(clippy::type_complexity)]
pub fn free_dum(args: &[Expr]) -> Result<(Vec<Expr>, Vec<(Expr, usize)>, Vec<(usize, usize)>)> {
    let ai = args.iter().map(get_indices).collect::<Result<Vec<_>>>()?;
    let (indices, free, _, dummy) = indices_to_free_dum(&ai)?;
    Ok((
        indices,
        free,
        dummy.iter().map(|d| (d.pos_up, d.pos_down)).collect(),
    ))
}

/// `TensMul._tensMul_contract_indices(args, replace_indices)`: with
/// `replace`, the dummies renamed (`L_0`, `L_1`, ...).
#[allow(clippy::type_complexity)]
pub fn contract_indices(
    mut args: Vec<Expr>,
    replace: bool,
) -> Result<(
    Vec<Expr>,
    Vec<Expr>,
    Vec<(Expr, usize)>,
    Vec<(usize, usize)>,
)> {
    let ai = args.iter().map(get_indices).collect::<Result<Vec<_>>>()?;
    let (mut indices, mut free, mut names, mut dummy) = indices_to_free_dum(&ai)?;
    // With no contractions the first pass already has the complete index
    // structure. Rebuilding every factor with an empty replacement used to
    // recursively reconstruct derivatives and repeat their index analysis.
    if replace && !dummy.is_empty() {
        let mut repls: Vec<Vec<(Expr, Expr)>> = vec![vec![]; args.len()];
        let mut counters: std::collections::HashMap<Expr, usize> = Default::default();
        for d in &dummy {
            let typ = index_type(&d.index).clone();
            let dummy_name = loop {
                let c = counters.entry(typ.clone()).or_insert(0);
                let n = format!("{}_{}", super::dummy_name(&typ), *c);
                *c += 1;
                if !names.contains(&n) {
                    break n;
                }
            };
            let new = super::renamed(&d.index, &dummy_name);
            repls[d.arg_up].push((d.index.clone(), new.clone()));
            repls[d.arg_down].push((neg(&d.index), neg(&new)));
            indices[d.pos_up] = new.clone();
            indices[d.pos_down] = neg(&new);
        }
        args = args
            .iter()
            .zip(&repls)
            .map(|(a, r)| {
                if is_tens_expr(a) {
                    replace_indices(a, r)
                } else {
                    Ok(a.clone())
                }
            })
            .collect::<Result<_>>()?;
        let ai = args.iter().map(get_indices).collect::<Result<Vec<_>>>()?;
        (indices, free, names, dummy) = indices_to_free_dum(&ai)?;
        let _ = names;
    }
    let dum = dummy.iter().map(|d| (d.pos_up, d.pos_down)).collect();
    Ok((args, indices, free, dum))
}

/// `TensMul._dedupe_indices(new, exclude)`: `new` with its dummies that
/// are among `exclude` renamed, `None` if none are.
pub fn dedupe_indices(new: &Expr, exclude: &[Expr]) -> Result<Option<Expr>> {
    let dums = get_dummy_indices(new)?;
    let free = get_free_indices(new)?;
    let mut conflicts: Vec<Expr> = vec![];
    for d in &dums {
        if exclude.contains(d) && !conflicts.contains(d) {
            conflicts.push(d.clone());
        }
    }
    if conflicts.is_empty() {
        return Ok(None);
    }
    let mut all: Vec<Expr> = exclude.to_vec();
    all.extend(dums.iter().cloned());
    all.extend(free.iter().cloned());
    let mut namer = DummyNames::new(all.iter())?;
    let mut repl: Vec<(Expr, Expr)> = vec![];
    for d in &conflicts {
        if repl.iter().any(|(k, _)| *k == neg(d)) {
            continue;
        }
        let n = namer.next(index_type(d));
        let nd = super::renamed(d, &n);
        repl.push((d.clone(), nd.clone()));
        repl.push((neg(d), neg(&nd)));
    }
    if repl.is_empty() {
        return Ok(None);
    }
    Ok(Some(replace_indices(new, &repl)?))
}

/// `TensMul(*args)`: dummies clashing with the other factors' indices
/// renamed, nested products flattened.
pub fn new(ctx: &Context, args: Vec<Expr>) -> Result<Expr> {
    let mut free: Vec<Expr> = vec![];
    for a in &args {
        free.extend(get_free_indices(a)?);
    }
    let mut newargs: Vec<Expr> = vec![];
    for a in args {
        let dum_this = get_dummy_indices(&a)?;
        if dum_this.iter().any(|d| free.contains(d)) {
            let mut exclude = get_free_indices(&a)?;
            exclude.extend(free.iter().cloned());
            for n in &newargs {
                exclude.extend(get_dummy_indices(n)?);
            }
            newargs.push(dedupe_indices(&a, &exclude)?.unwrap_or(a));
        } else {
            newargs.push(a);
        }
    }
    let flat = flatten_args(newargs);
    contract_indices(flat.clone(), false)?;
    Ok(raw(ctx, T::TensMul, flat))
}

/// `TensMul._flatten_args`: preserve factor order while exposing scalars
/// and tensor factors from nested ordinary or tensor products.
fn flatten_args(args: Vec<Expr>) -> Vec<Expr> {
    let mut flat = vec![];
    for arg in args {
        if is(&arg, T::TensMul) {
            flat.extend(arg.args().iter().cloned());
        } else if matches!(arg.node(), Node::Mul(_)) {
            flat.extend(crate::order::sympy_args(&arg));
        } else {
            flat.push(arg);
        }
    }
    flat
}

/// `TensMul.fromiter(args).doit(deep=False)` and the like: a product
/// done, scalar or tensor.
pub fn doit_any(e: &Expr, deep: bool) -> Result<Expr> {
    super::expr::doit_with(e, deep)
}

/// `TensMul.doit(deep)`.
pub fn doit(e: &Expr, deep: bool) -> Result<Expr> {
    let ctx = e.context();
    let mut args: Vec<Expr> = if deep {
        let done = e
            .args()
            .iter()
            .map(super::expr::doit_any)
            .collect::<Result<Vec<_>>>()?;
        let rule = dedupe_in_rule(e, e.args(), &done)?;
        e.args()
            .iter()
            .map(|a| rule.iter().find(|(k, _)| k == a).unwrap().1.clone())
            .collect()
    } else {
        e.args().to_vec()
    };
    args.retain(|a| !a.is_one());
    // Deep evaluation can turn a sum into a new TensMul. Its scalar
    // coefficient must be visible before coefficient extraction, not only
    // when the final constructor flattens it into the resulting product.
    let args = flatten_args(args);
    let mut c = ctx.one();
    for a in args.iter().filter(|a| !is_tens_expr(a)) {
        c = ctx.mul([c, a.clone()])?;
    }
    let mut args: Vec<Expr> = args.into_iter().filter(is_tens_expr).collect();
    if args.is_empty() {
        return Ok(c);
    }
    if !c.is_one() {
        args.insert(0, c.clone());
    }
    if c.is_zero() {
        return Ok(ctx.zero());
    }
    if args.len() == 1 {
        return Ok(args.remove(0));
    }
    let (args, _, _, _) = contract_indices(args, true)?;
    new(&ctx, args)
}

/// `TensMul._dedupe_indices_in_rule(rule)` over `old -> new` pairs.
fn dedupe_in_rule(e: &Expr, olds: &[Expr], news: &[Expr]) -> Result<Vec<(Expr, Expr)>> {
    let mut rule: Vec<(Expr, Expr)> = vec![];
    for (o, n) in olds.iter().zip(news) {
        match rule.iter_mut().find(|(k, _)| k == o) {
            Some(x) => x.1 = n.clone(),
            None => rule.push((o.clone(), n.clone())),
        }
    }
    let mut exclude = get_indices(e)?;
    let mut out: Vec<(Expr, Expr)> = vec![];
    for (k, v) in &rule {
        if is_index(k) {
            out.push((k.clone(), v.clone()));
            exclude.push(k.clone());
            exclude.push(v.clone());
        }
    }
    for (old, new) in rule {
        if is_index(&old) {
            continue;
        }
        let renamed = dedupe_indices(&new, &exclude)?;
        match renamed {
            Some(r) if old != new => {
                exclude.extend(get_indices(&r)?);
                out.push((old, r));
            }
            _ => out.push((old, new)),
        }
    }
    Ok(out)
}

/// The argument number of each index position (`_get_indices_to_args_pos`).
pub fn indices_to_args_pos(e: &Expr) -> Result<Vec<usize>> {
    let mut out = vec![];
    for (i, a) in e.args().iter().enumerate() {
        if !is_tens_expr(a) {
            continue;
        }
        if !is_tensor(a) {
            return Err(value_error("AssertionError"));
        }
        for _ in 0..super::expr::ext_rank(a)? {
            out.push(i);
        }
    }
    Ok(out)
}

/// `TensMul._get_position_offset_for_indices()`.
fn position_offsets(e: &Expr) -> Result<Vec<usize>> {
    let mut out = vec![];
    let mut counter = 0;
    for a in e.args() {
        if !is_tens_expr(a) {
            continue;
        }
        let n = super::expr::ext_rank(a)?;
        for _ in 0..n {
            out.push(counter);
        }
        counter += n;
    }
    Ok(out)
}

/// `TensMul.free_in_args`: `(index, position in its tensor, argument)`.
pub fn free_in_args(e: &Expr) -> Result<Vec<(Expr, usize, usize)>> {
    let off = position_offsets(e)?;
    let argpos = indices_to_args_pos(e)?;
    Ok(super::expr::free(e)?
        .into_iter()
        .map(|(i, p)| (i, p - off[p], argpos[p]))
        .collect())
}

/// `TensMul.dum_in_args`.
pub fn dum_in_args(e: &Expr) -> Result<Vec<(usize, usize, usize, usize)>> {
    let off = position_offsets(e)?;
    let argpos = indices_to_args_pos(e)?;
    Ok(super::expr::dum(e)?
        .into_iter()
        .map(|(p1, p2)| (p1 - off[p1], p2 - off[p2], argpos[p1], argpos[p2]))
        .collect())
}

/// `TensMul._set_indices(*indices)`: the product with new indices.
pub fn set_indices(e: &Expr, indices: &[Expr]) -> Result<Expr> {
    let ctx = e.context();
    if indices.len() != super::expr::ext_rank(e)? {
        return Err(value_error("indices length mismatch"));
    }
    let mut args = e.args().to_vec();
    let mut pos = 0;
    for a in args.iter_mut() {
        if !is_tens_expr(a) {
            continue;
        }
        if !is_tensor(a) {
            return Err(value_error("AssertionError"));
        }
        let n = super::expr::ext_rank(a)?;
        *a = super::tensor::set_indices(a, &indices[pos..pos + n])?;
        pos += n;
    }
    doit(&new(&ctx, args)?, false)
}

/// `_set_new_index_structure(im)` of a tensor or product.
pub fn set_new_index_structure(e: &Expr, im: &IndexStructure) -> Result<Expr> {
    if is(e, T::TensMul) {
        set_indices(e, &im.indices)
    } else {
        super::tensor::set_indices(e, &im.indices)
    }
}

/// `TensMul._sort_args_for_sorted_components()`.
pub fn sort_args_for_sorted_components(e: &Expr) -> Result<Vec<Expr>> {
    let ctx = e.context();
    let mut cv: Vec<Expr> = e
        .args()
        .iter()
        .filter(|a| is_tens_expr(a))
        .cloned()
        .collect();
    let mut sign = 1;
    let n = cv.len().saturating_sub(1);
    for i in 0..n {
        for j in (i + 1..=n).rev() {
            let c = commutes_with(&cv[j - 1], &cv[j]);
            if !matches!(c, Some(0 | 1)) {
                continue;
            }
            let key = |t: &Expr| -> (Vec<Expr>, String) {
                let h = super::component(t);
                let mut types: Vec<Expr> = vec![];
                for x in super::head_index_types(h) {
                    if !types.contains(&x) {
                        types.push(x);
                    }
                }
                types.sort_by_key(name);
                (types, name(h))
            };
            let (t1, n1) = key(&cv[j - 1]);
            let (t2, n2) = key(&cv[j]);
            let ord = super::cmp_lists(&t1, &t2, super::cmp_type).then_with(|| n1.cmp(&n2));
            if ord == std::cmp::Ordering::Greater {
                cv.swap(j - 1, j);
                if c == Some(1) {
                    sign = -sign;
                }
            }
        }
    }
    let c = ctx.mul([ctx.int(sign), coeff(e)?])?;
    if !c.is_one() {
        cv.insert(0, c);
    }
    Ok(cv)
}

/// `tensor.commutes_with(other)`: 0, 1, or neither.
fn commutes_with(a: &Expr, b: &Expr) -> Option<i64> {
    if !is_tens_expr(b) {
        return Some(0);
    }
    if is_tensor(a) && is_tensor(b) {
        return super::head::commutes_with(super::component(a), super::component(b));
    }
    // `NotImplementedError` (the class), neither 0 nor 1.
    Some(2)
}

/// `TensMul.sorted_components()`.
pub fn sorted_components(e: &Expr) -> Result<Expr> {
    if !is(e, T::TensMul) {
        return Ok(e.clone());
    }
    let args = sort_args_for_sorted_components(e)?;
    doit(&new(&e.context(), args)?, false)
}

/// `TensMul._eval_expand_mul()`: the sums among the factors distributed.
pub fn expand_mul(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let options: Vec<Vec<Expr>> = e
        .args()
        .iter()
        .map(|a| match a.node() {
            Node::Add(_) => crate::order::sympy_args(a),
            _ if is(a, T::TensAdd) => a.args().to_vec(),
            _ => vec![a.clone()],
        })
        .collect();
    let mut combos: Vec<Vec<Expr>> = vec![vec![]];
    for opts in &options {
        let mut next = vec![];
        for p in &combos {
            for o in opts {
                let mut v = p.clone();
                v.push(o.clone());
                next.push(v);
            }
        }
        combos = next;
    }
    let terms = combos
        .into_iter()
        .map(|c| doit(&new(&ctx, c)?, false))
        .collect::<Result<Vec<_>>>()?;
    super::add::new(&ctx, terms)
}

/// `TensMul.split()`: the factors, the coefficient on the next tensor.
pub fn split(e: &Expr) -> Result<Vec<Expr>> {
    let ctx = e.context();
    if !is(e, T::TensMul) || e.args().is_empty() {
        return Ok(vec![e.clone()]);
    }
    let mut out = vec![];
    let mut res = ctx.one();
    for a in e.args() {
        if is_tensor(a) {
            out.push(super::expr::times(&ctx, &res, a)?);
            res = ctx.one();
        } else {
            res = super::expr::times(&ctx, &res, a)?;
        }
    }
    Ok(out)
}

/// `TensMul.substitute_indices(*index_tuples)`.
pub fn substitute_indices(e: &Expr, tuples: &[(Expr, Expr)]) -> Result<Expr> {
    let ctx = e.context();
    let args = e
        .args()
        .iter()
        .map(|a| {
            if is_tens_expr(a) {
                super::canon::substitute_indices(a, tuples)
            } else {
                Ok(a.clone())
            }
        })
        .collect::<Result<Vec<_>>>()?;
    doit(&new(&ctx, args)?, false)
}

/// `TensMul._eval_partial_derivative(s)`: the product rule.
pub fn eval_partial_derivative(e: &Expr, s: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let args = e.args();
    let mut terms = vec![];
    for (i, a) in args.iter().enumerate() {
        let d = if is_tens_expr(a) {
            super::partial::eval_partial(a, s)?
        } else if ctx.diff_wrt(s)? {
            ctx.diff1(a, s)?
        } else {
            ctx.zero()
        };
        if d.is_zero() {
            continue;
        }
        let mut v = args[..i].to_vec();
        v.push(d);
        v.extend(args[i + 1..].iter().cloned());
        terms.push(doit_any(&new(&ctx, v)?, false)?);
    }
    super::add::doit_any(&super::add::new(&ctx, terms)?, false)
}

/// `tensmul.equals(other)`.
pub fn equals(e: &Expr, other: &Expr) -> Result<bool> {
    if other.is_zero() {
        return Ok(coeff(e)?.is_zero());
    }
    if !is_tens_expr(other) {
        if !components(e)?.is_empty() {
            return Err(value_error("AssertionError"));
        }
        return Ok(coeff(e)? == *other);
    }
    Ok(super::canon::canon_bp(e)? == super::canon::canon_bp(other)?)
}

/// Whether `e` is a product of tensors.
pub fn is_mul(e: &Expr) -> bool {
    class(e) == Some(T::TensMul)
}

/// `TensMul.from_data(coeff, components, free, dum)`: the tensors of the
/// components with the free and dummy indices distributed on them.
pub fn from_data(
    ctx: &Context,
    coeff: &Expr,
    components: &[Expr],
    free: Vec<(Expr, usize)>,
    dum: Vec<(usize, usize)>,
) -> Result<Expr> {
    let im = IndexStructure::from_components_free_dum(components, free, dum)?;
    let mut args = vec![coeff.clone()];
    let mut pos = 0;
    for c in components {
        let r = super::head::head_rank(c);
        args.push(super::tensor::tensor(
            ctx,
            c,
            im.indices[pos..pos + r].to_vec(),
        )?);
        pos += r;
    }
    doit(&new(ctx, args)?, false)
}
