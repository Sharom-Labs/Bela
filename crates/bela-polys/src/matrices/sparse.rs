//! The algorithms of `sympy/polys/matrices/sdm.py` on dicts of rows
//! (`sdm_irref`, `sdm_rref_den`, `sdm_matmul`, `sdm_berk`, ...).

use std::collections::{BTreeMap, BTreeSet};

use super::{DMResult, SRow};
use crate::domain::{Coef, Dom};

pub type Rows = BTreeMap<usize, SRow>;

/// `binop_dict(A, B, fab, fa, fb)`: a sparse elementwise operation,
/// dropping zero results.
pub fn binop(
    a: &Rows,
    b: &Rows,
    fab: &dyn Fn(&Coef, &Coef) -> Coef,
    fa: &dyn Fn(&Coef) -> Coef,
    fb: &dyn Fn(&Coef) -> Coef,
) -> Rows {
    let mut c = Rows::new();
    let keys: BTreeSet<usize> = a.keys().chain(b.keys()).copied().collect();
    for i in keys {
        let mut ci = SRow::new();
        match (a.get(&i), b.get(&i)) {
            (Some(ai), Some(bi)) => {
                let cols: BTreeSet<usize> = ai.keys().chain(bi.keys()).copied().collect();
                for j in cols {
                    let v = match (ai.get(&j), bi.get(&j)) {
                        (Some(x), Some(y)) => fab(x, y),
                        (Some(x), None) => fa(x),
                        (None, Some(y)) => fb(y),
                        (None, None) => unreachable!(),
                    };
                    if !v.is_zero() {
                        ci.insert(j, v);
                    }
                }
            }
            (Some(ai), None) => {
                for (&j, x) in ai {
                    let v = fa(x);
                    if !v.is_zero() {
                        ci.insert(j, v);
                    }
                }
            }
            (None, Some(bi)) => {
                for (&j, y) in bi {
                    let v = fb(y);
                    if !v.is_zero() {
                        ci.insert(j, v);
                    }
                }
            }
            (None, None) => {}
        }
        if !ci.is_empty() {
            c.insert(i, ci);
        }
    }
    c
}

/// `unop_dict(A, f)`.
pub fn unop(a: &Rows, f: &dyn Fn(&Coef) -> Coef) -> Rows {
    let mut b = Rows::new();
    for (&i, ai) in a {
        let bi: SRow = ai
            .iter()
            .map(|(&j, x)| (j, f(x)))
            .filter(|(_, v)| !v.is_zero())
            .collect();
        if !bi.is_empty() {
            b.insert(i, bi);
        }
    }
    b
}

/// `unop_dict(A, f)` for a fallible `f`.
pub fn try_unop(a: &Rows, f: &dyn Fn(&Coef) -> DMResult<Coef>) -> DMResult<Rows> {
    let mut b = Rows::new();
    for (&i, ai) in a {
        let mut bi = SRow::new();
        for (&j, x) in ai {
            let v = f(x)?;
            if !v.is_zero() {
                bi.insert(j, v);
            }
        }
        if !bi.is_empty() {
            b.insert(i, bi);
        }
    }
    Ok(b)
}

/// `sdm_transpose`.
pub fn transpose(m: &Rows) -> Rows {
    let mut t = Rows::new();
    for (&i, mi) in m {
        for (&j, x) in mi {
            t.entry(j).or_default().insert(i, x.clone());
        }
    }
    t
}

/// `sdm_dotvec(A, B, K)`.
pub fn dotvec(a: &SRow, b: &SRow, k: &Dom) -> Coef {
    let mut s = k.zero();
    for (j, x) in a {
        if let Some(y) = b.get(j) {
            s = k.add(&s, &k.mul(x, y));
        }
    }
    s
}

/// `sdm_matvecmul(A, B, K)`.
pub fn matvecmul(a: &Rows, b: &SRow, k: &Dom) -> SRow {
    let mut c = SRow::new();
    for (&i, ai) in a {
        let v = dotvec(ai, b, k);
        if !v.is_zero() {
            c.insert(i, v);
        }
    }
    c
}

/// `sdm_matmul(A, B, K, m, o)`.
pub fn matmul(a: &Rows, b: &Rows, k: &Dom, m: usize, o: usize) -> Rows {
    if k.is_exraw() {
        return matmul_exraw(a, b, k, m, o);
    }
    let mut c = Rows::new();
    for (&i, ai) in a {
        let mut ci = SRow::new();
        for (kk, aik) in ai {
            let Some(bk) = b.get(kk) else { continue };
            for (&j, bkj) in bk {
                let p = k.mul(aik, bkj);
                match ci.get(&j) {
                    Some(cij) => {
                        let v = k.add(cij, &p);
                        if v.is_zero() {
                            ci.remove(&j);
                        } else {
                            ci.insert(j, v);
                        }
                    }
                    None => {
                        if !p.is_zero() {
                            ci.insert(j, p);
                        }
                    }
                }
            }
        }
        if !ci.is_empty() {
            c.insert(i, ci);
        }
    }
    c
}

/// `sdm_matmul_exraw`: as `sdm_matmul`, but keeping the products of zero
/// with elements whose products with zero aren't zero (`oo`, `nan`).
fn matmul_exraw(a: &Rows, b: &Rows, k: &Dom, m: usize, o: usize) -> Rows {
    let zero = k.zero();
    let mut c = Rows::new();
    for (&i, ai) in a {
        let mut ci_list: BTreeMap<usize, Vec<Coef>> = BTreeMap::new();
        for (kk, aik) in ai {
            match b.get(kk) {
                Some(bk) => {
                    if k.mul(&zero, aik) == zero {
                        for (&j, bkj) in bk {
                            ci_list.entry(j).or_default().push(k.mul(aik, bkj));
                        }
                    } else {
                        for j in 0..o {
                            let bkj = bk.get(&j).cloned().unwrap_or_else(|| zero.clone());
                            ci_list.entry(j).or_default().push(k.mul(aik, &bkj));
                        }
                    }
                }
                None => {
                    let z = k.mul(&zero, aik);
                    if z != zero {
                        for j in 0..o {
                            ci_list.entry(j).or_default().push(z.clone());
                        }
                    }
                }
            }
        }
        let mut ci = SRow::new();
        for (j, l) in ci_list {
            let mut s = k.zero();
            for x in &l {
                s = k.add(&s, x);
            }
            if !s.is_zero() {
                ci.insert(j, s);
            }
        }
        if !ci.is_empty() {
            c.insert(i, ci);
        }
    }
    for (kk, bk) in b {
        for (&j, bkj) in bk {
            if k.mul(&zero, bkj) != zero {
                for i in 0..m {
                    let aik = a
                        .get(&i)
                        .and_then(|r| r.get(kk))
                        .cloned()
                        .unwrap_or_else(|| zero.clone());
                    if aik == zero {
                        let mut ci = c.get(&i).cloned().unwrap_or_default();
                        let cij = k.add(ci.get(&j).unwrap_or(&zero), &k.mul(&aik, bkj));
                        if cij != zero {
                            ci.insert(j, cij);
                            c.insert(i, ci);
                        } else {
                            ci.remove(&j);
                            if ci.is_empty() {
                                c.remove(&i);
                            } else {
                                c.insert(i, ci);
                            }
                        }
                    }
                }
            }
        }
    }
    c
}

/// The reduced row echelon form, the pivot columns and the rows with a
/// nonzero element in each column.
pub type Irref = (Rows, Vec<usize>, BTreeMap<usize, BTreeSet<usize>>);

/// `sdm_irref(A)`: the reduced row echelon form over a field, the pivot
/// columns and, per column, the rows with a nonzero element there.
pub fn irref(a: &Rows, k: &Dom) -> DMResult<Irref> {
    // The rows in order of their first column; `pop` takes the last.
    let mut arows: Vec<SRow> = a.values().cloned().collect();
    arows.sort_by_key(|r| *r.keys().next().expect("a nonzero row"));
    let mut pivot_row_map: BTreeMap<usize, SRow> = BTreeMap::new();
    let mut reduced: BTreeSet<usize> = BTreeSet::new();
    // A CPython set: `nonreduced_pivots & set(Ai)` iterates in its table
    // order, the order of the eliminations into `Ai` (which shows in the
    // rounding of inexact domains).
    let mut nonreduced = bela_combinatorics::pyset::IntSet::new();
    let mut nonzero_columns: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    while let Some(ai) = arows.pop() {
        let mut ai: SRow = ai
            .into_iter()
            .filter(|(j, _)| !reduced.contains(j))
            .collect();
        let ai_keys =
            bela_combinatorics::pyset::IntSet::from_dict_keys(ai.keys().map(|&j| (j as i64, j)));
        let js: Vec<usize> = nonreduced.intersection(&ai_keys).to_vec();
        for j in js {
            let aj = pivot_row_map[&j].clone();
            let aij = ai[&j].clone();
            for (&kk, ajk) in &aj {
                if kk == j {
                    continue;
                }
                match ai.get(&kk) {
                    None => {
                        ai.insert(kk, k.neg(&k.try_mul(&aij, ajk)?));
                    }
                    Some(aik) => {
                        let v = k.try_sub(aik, &k.try_mul(&aij, ajk)?)?;
                        if v.is_zero() {
                            ai.remove(&kk);
                        } else {
                            ai.insert(kk, v);
                        }
                    }
                }
            }
            ai.remove(&j);
        }
        let Some((&j, aij)) = ai.iter().next() else {
            continue;
        };
        let inv = super::dense::inverse(k, aij)?;
        for v in ai.values_mut() {
            *v = k.try_mul(v, &inv)?;
        }
        let ainz: Vec<usize> = ai.keys().copied().collect();
        for kr in nonzero_columns.remove(&j).unwrap_or_default() {
            let mut ak = pivot_row_map.remove(&kr).expect("a pivot row");
            let akj = ak[&j].clone();
            for &l in &ainz {
                if l == j {
                    continue;
                }
                match ak.get(&l) {
                    None => {
                        ak.insert(l, k.neg(&k.try_mul(&akj, &ai[&l])?));
                        nonzero_columns.entry(l).or_default().insert(kr);
                    }
                    Some(akl) => {
                        let v = k.try_sub(akl, &k.try_mul(&akj, &ai[&l])?)?;
                        if v.is_zero() {
                            ak.remove(&l);
                            if let Some(s) = nonzero_columns.get_mut(&l) {
                                s.remove(&kr);
                            }
                        } else {
                            ak.insert(l, v);
                        }
                    }
                }
            }
            ak.remove(&j);
            if ak.len() == 1 {
                reduced.insert(kr);
                nonreduced.remove_int(kr);
            }
            pivot_row_map.insert(kr, ak);
        }
        if ai.len() == 1 {
            reduced.insert(j);
        } else {
            nonreduced.add_int(j);
            for &l in &ainz {
                if l != j {
                    nonzero_columns.entry(l).or_default().insert(j);
                }
            }
        }
        pivot_row_map.insert(j, ai);
    }
    let pivots: Vec<usize> = reduced
        .iter()
        .chain(nonreduced.iter())
        .copied()
        .collect::<BTreeSet<usize>>()
        .into_iter()
        .collect();
    let pivot2row: BTreeMap<usize, usize> =
        pivots.iter().enumerate().map(|(n, &p)| (p, n)).collect();
    let nzc = nonzero_columns
        .into_iter()
        .map(|(c, s)| (c, s.iter().map(|p| pivot2row[p]).collect()))
        .collect();
    let rref = pivots
        .iter()
        .enumerate()
        .map(|(n, p)| (n, pivot_row_map[p].clone()))
        .collect();
    Ok((rref, pivots, nzc))
}

/// `sdm_rref_den(A, K)`: the fraction-free reduced row echelon form, its
/// denominator and the pivot columns.
pub fn rref_den(a: &Rows, k: &Dom) -> DMResult<(Rows, Coef, Vec<usize>)> {
    if a.is_empty() {
        return Ok((Rows::new(), k.one(), vec![]));
    }
    if a.len() == 1 {
        let ai = a.values().next().expect("one row").clone();
        let (&j, aij) = ai.iter().next().expect("a nonzero row");
        let aij = aij.clone();
        return Ok((Rows::from([(0, ai)]), aij, vec![j]));
    }
    let exact = k.is_exact();
    let exquo = |x: &Coef, d: &Coef| -> DMResult<Coef> {
        Ok(if exact { k.exquo(x, d)? } else { k.quo(x, d)? })
    };
    let mut col_to_row_reduced: BTreeMap<usize, usize> = BTreeMap::new();
    let mut col_to_row_unreduced: BTreeMap<usize, usize> = BTreeMap::new();
    let mut rref_rows: Vec<SRow> = vec![];
    let mut denom: Option<Coef> = None;
    let mut divisor: Option<Coef> = None;
    let mut a_rows: Vec<SRow> = a.values().cloned().collect();
    a_rows.sort_by_key(|r| *r.keys().next().expect("a nonzero row"));
    for ai in a_rows {
        let mut ai: SRow = ai
            .into_iter()
            .filter(|(j, _)| !col_to_row_reduced.contains_key(j))
            .collect();
        let mut cancel = SRow::new();
        let js: Vec<usize> = col_to_row_unreduced
            .keys()
            .filter(|j| ai.contains_key(j))
            .copied()
            .collect();
        for j in js {
            let aij = ai.remove(&j).expect("present");
            let aj = &rref_rows[col_to_row_unreduced[&j]];
            for (&kk, ajk) in aj {
                let p = k.mul(&aij, ajk);
                match cancel.get(&kk) {
                    None => {
                        cancel.insert(kk, p);
                    }
                    Some(c) => {
                        let v = k.add(c, &p);
                        if v.is_zero() {
                            cancel.remove(&kk);
                        } else {
                            cancel.insert(kk, v);
                        }
                    }
                }
            }
        }
        let d = denom.clone().unwrap_or_else(|| k.one());
        let keys: BTreeSet<usize> = ai.keys().chain(cancel.keys()).copied().collect();
        for kk in keys {
            match (ai.get(&kk), cancel.get(&kk)) {
                (None, Some(c)) => {
                    ai.insert(kk, k.neg(c));
                }
                (Some(x), None) => {
                    let v = k.mul(x, &d);
                    ai.insert(kk, v);
                }
                (Some(x), Some(c)) => {
                    let v = k.sub(&k.mul(x, &d), c);
                    if v.is_zero() {
                        ai.remove(&kk);
                    } else {
                        ai.insert(kk, v);
                    }
                }
                (None, None) => {}
            }
        }
        let Some(&j) = ai.keys().next() else { continue };
        let aij = ai.remove(&j).expect("present");
        for (pk, kr) in col_to_row_unreduced.clone() {
            let ak = &mut rref_rows[kr];
            let Some(akj) = ak.remove(&j) else {
                for v in ak.values_mut() {
                    let x = k.mul(v, &aij);
                    *v = match &divisor {
                        Some(dv) => exquo(&x, dv)?,
                        None => x,
                    };
                }
                continue;
            };
            let keys: BTreeSet<usize> = ai.keys().chain(ak.keys()).copied().collect();
            for l in keys {
                let v = match (ai.get(&l), ak.get(&l)) {
                    (Some(ail), None) => Some(k.neg(&k.mul(&akj, ail))),
                    (None, Some(akl)) => Some(k.mul(&aij, akl)),
                    (Some(ail), Some(akl)) => {
                        let v = k.sub(&k.mul(&aij, akl), &k.mul(&akj, ail));
                        if v.is_zero() { None } else { Some(v) }
                    }
                    (None, None) => continue,
                };
                match v {
                    Some(v) => {
                        let v = match &divisor {
                            Some(dv) => exquo(&v, dv)?,
                            None => v,
                        };
                        ak.insert(l, v);
                    }
                    None => {
                        ak.remove(&l);
                    }
                }
            }
            if ak.is_empty() {
                col_to_row_unreduced.remove(&pk);
                col_to_row_reduced.insert(pk, kr);
            }
        }
        let i = rref_rows.len();
        let empty = ai.is_empty();
        rref_rows.push(ai);
        if empty {
            col_to_row_reduced.insert(j, i);
        } else {
            col_to_row_unreduced.insert(j, i);
        }
        if !k.is_one(&aij) {
            denom = Some(match denom {
                None => aij,
                Some(dn) => k.mul(&dn, &aij),
            });
        }
        if let Some(dv) = &divisor {
            let dn = denom.clone().expect("a denominator after a divisor");
            denom = Some(exquo(&dn, dv)?);
        }
        divisor = denom.clone();
    }
    let denom = denom.unwrap_or_else(|| k.one());
    let mut row_to_col: BTreeMap<usize, usize> = BTreeMap::new();
    for (&j, &i) in col_to_row_reduced.iter().chain(col_to_row_unreduced.iter()) {
        row_to_col.insert(i, j);
    }
    let mut rows_col: Vec<(usize, SRow)> = rref_rows
        .into_iter()
        .enumerate()
        .map(|(i, r)| (row_to_col[&i], r))
        .collect();
    rows_col.sort_by_key(|(c, _)| *c);
    let pivots: Vec<usize> = rows_col.iter().map(|(c, _)| *c).collect();
    let mut out = Rows::new();
    for (i, (p, mut r)) in rows_col.into_iter().enumerate() {
        r.insert(p, denom.clone());
        out.insert(i, r);
    }
    Ok((out, denom, pivots))
}

/// `sdm_nullspace_from_rref(A, one, ncols, pivots, nonzero_cols)`.
pub fn nullspace_from_rref(
    a: &Rows,
    one: &Coef,
    ncols: usize,
    pivots: &[usize],
    nonzero_cols: &BTreeMap<usize, BTreeSet<usize>>,
    k: &Dom,
) -> (Vec<SRow>, Vec<usize>) {
    let nonpivots: Vec<usize> = (0..ncols).filter(|j| !pivots.contains(j)).collect();
    let mut basis = vec![];
    for &j in &nonpivots {
        let mut kj = SRow::from([(j, one.clone())]);
        if let Some(rows) = nonzero_cols.get(&j) {
            for &i in rows {
                kj.insert(pivots[i], k.neg(&a[&i][&j]));
            }
        }
        basis.push(kj);
    }
    (basis, nonpivots)
}

/// `sdm_particular_from_rref(A, ncols, pivots)`.
pub fn particular_from_rref(a: &Rows, ncols: usize, pivots: &[usize], k: &Dom) -> DMResult<SRow> {
    let mut p = SRow::new();
    for (i, &j) in pivots.iter().enumerate() {
        if let Some(ain) = a[&i].get(&(ncols - 1)) {
            p.insert(j, k.exquo(ain, &a[&i][&j])?);
        }
    }
    Ok(p)
}

/// `sdm_berk(M, n, K)`: the characteristic polynomial's coefficients by
/// degree from the leading one (`{0: 1, 1: -trace, ...}`).
pub fn berk(m: &Rows, n: usize, k: &Dom) -> BTreeMap<usize, Coef> {
    let (zero, one) = (k.zero(), k.one());
    if n == 0 {
        return BTreeMap::from([(0, one)]);
    } else if n == 1 {
        let mut p = BTreeMap::from([(0, one)]);
        let m00 = m.get(&0).and_then(|r| r.get(&0)).cloned().unwrap_or(zero);
        if !m00.is_zero() {
            p.insert(1, k.neg(&m00));
        }
        return p;
    }
    let mut a = k.zero();
    let (mut r, mut c, mut am) = (SRow::new(), SRow::new(), Rows::new());
    for (&i, mi) in m {
        for (&j, mij) in mi {
            match (i, j) {
                (0, 0) => a = mij.clone(),
                (0, _) => {
                    r.insert(j - 1, mij.clone());
                }
                (_, 0) => {
                    c.insert(i - 1, mij.clone());
                }
                _ => {
                    am.entry(i - 1).or_default().insert(j - 1, mij.clone());
                }
            }
        }
    }
    let mut anc = c.clone();
    let rc = dotvec(&r, &c, k);
    let mut tvals = vec![one, k.neg(&a), k.neg(&rc)];
    for _ in 3..=n {
        anc = matvecmul(&am, &anc, k);
        if anc.is_empty() {
            break;
        }
        tvals.push(k.neg(&dotvec(&r, &anc, k)));
    }
    while tvals.last().is_some_and(Coef::is_zero) {
        tvals.pop();
    }
    let q = berk(&am, n - 1, k);
    tvals.reverse();
    let mut tq = BTreeMap::new();
    let qmin = *q.keys().next().expect("nonempty");
    let qmax = *q.keys().last().expect("nonempty");
    let hi = (qmax + tvals.len()).min(n + 1);
    for i in qmin..hi {
        // `Ti = dict(enumerate(Tvals, i - len(Tvals) + 1))`
        let start = i as i64 - tvals.len() as i64 + 1;
        let mut s = k.zero();
        for (t, tv) in tvals.iter().enumerate() {
            let idx = start + t as i64;
            if idx < 0 {
                continue;
            }
            if let Some(qv) = q.get(&(idx as usize)) {
                s = k.add(&s, &k.mul(tv, qv));
            }
        }
        if !s.is_zero() {
            tq.insert(i, s);
        }
    }
    tq
}

/// `_strongly_connected_components(V, E)` of the matrix's graph (an edge
/// `i -> j` for each nonzero `A[i][j]`), in SymPy's order (Tarjan's
/// algorithm, components in reverse topological order).
pub fn scc(a: &Rows, n: usize) -> Vec<Vec<usize>> {
    let edges: Vec<Vec<usize>> = (0..n)
        .map(|v| {
            a.get(&v)
                .map(|r| r.keys().copied().collect())
                .unwrap_or_default()
        })
        .collect();
    tarjan(n, &edges)
}

/// Tarjan's algorithm as `sympy.utilities.iterables._strongly_connected_components`.
fn tarjan(n: usize, edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut lowlink: Vec<Option<usize>> = vec![None; n];
    let mut index: Vec<Option<usize>> = vec![None; n];
    let mut stack: Vec<usize> = vec![];
    let mut on_stack = vec![false; n];
    let mut sccs = vec![];
    for v0 in 0..n {
        if index[v0].is_some() {
            continue;
        }
        // An explicit DFS: (vertex, next edge position).
        let mut call: Vec<(usize, usize)> = vec![(v0, 0)];
        index[v0] = Some(stack.len());
        lowlink[v0] = Some(stack.len());
        stack.push(v0);
        on_stack[v0] = true;
        while let Some(&mut (v, ref mut pos)) = call.last_mut() {
            if *pos < edges[v].len() {
                let w = edges[v][*pos];
                *pos += 1;
                if index[w].is_none() {
                    index[w] = Some(stack.len());
                    lowlink[w] = Some(stack.len());
                    stack.push(w);
                    on_stack[w] = true;
                    call.push((w, 0));
                } else if on_stack[w] {
                    lowlink[v] = lowlink[v].min(index[w]);
                }
            } else {
                call.pop();
                if let Some(&(u, _)) = call.last() {
                    lowlink[u] = lowlink[u].min(lowlink[v]);
                }
                if lowlink[v] == index[v] {
                    let mut comp = vec![];
                    loop {
                        let w = stack.pop().expect("on the stack");
                        on_stack[w] = false;
                        comp.push(w);
                        if w == v {
                            break;
                        }
                    }
                    comp.reverse();
                    sccs.push(comp);
                }
            }
        }
    }
    sccs
}
