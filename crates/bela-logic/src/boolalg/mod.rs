//! Normal forms and `simplify_logic` from `sympy/logic/boolalg.py`:
//! `to_cnf`, `to_dnf`, `is_cnf`, `is_dnf`, `is_nnf`, the distributions,
//! the Quine-McCluskey minimization behind `SOPform`/`POSform`, and
//! `BooleanFunction._eval_simplify`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::build::simplify_settings::SimplifyOpts;
use crate::error::Error;
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::number::Number;
use crate::order::{ordered, sympy_args};
use crate::traverse::post_order;

pub mod anf;
pub mod patterns;
pub mod qm;
pub mod relational_atoms;
use patterns::{BoolalgPatternsLocalContextInternal as _, PatternSet};

/// Every `k`-subset of `0..n`, in `itertools.combinations` order.
#[doc(hidden)]
pub fn combinations(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out = vec![];
    let mut idx: Vec<usize> = (0..k).collect();
    if k > n {
        return out;
    }
    loop {
        out.push(idx.clone());
        let Some(i) = (0..k).rev().find(|&i| idx[i] != i + n - k) else {
            return out;
        };
        idx[i] += 1;
        for j in i + 1..k {
            idx[j] = idx[j - 1] + 1;
        }
    }
}

/// A term of a truth table: 0, 1, or 3 for "don't care".
pub type Bits = Vec<i64>;

pub use crate::boolean_support::{is_boolean_function, is_cnf, is_literal};
use crate::boolean_support::{is_form, is_kind};

pub(crate) fn is_relational(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(
            Compound::Equality
                | Compound::Unequality
                | Compound::StrictLessThan
                | Compound::LessThan
                | Compound::StrictGreaterThan
                | Compound::GreaterThan,
            _
        )
    )
}

/// `is_dnf(expr)`.
pub fn is_dnf(e: &Expr) -> bool {
    is_form(e, Compound::Or, Compound::And)
}

/// `is_nnf(expr, simplified=True)`: whether `expr` is in negation normal
/// form (with `simplified`, no `And`/`Or` has an argument and its
/// negation).
pub fn is_nnf(c: &Context, e: &Expr, simplified: bool) -> Result<bool> {
    if is_literal(e) {
        return Ok(true);
    }
    let mut stack = vec![e.clone()];
    while let Some(e) = stack.pop() {
        if is_kind(&e, Compound::And) || is_kind(&e, Compound::Or) {
            let args = e.args();
            if simplified {
                for a in args.iter() {
                    let not_a = c.not(a)?;
                    if args.contains(&not_a) {
                        return Ok(false);
                    }
                }
            }
            stack.extend(args.iter().cloned());
        } else if !is_literal(&e) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `_check_pair(minterm1, minterm2)`: the one position where they differ.
fn check_pair(a: &[i64], b: &[i64]) -> Option<usize> {
    let mut index = None;
    for (x, (i, j)) in a.iter().zip(b).enumerate() {
        if i != j {
            if index.is_none() {
                index = Some(x);
            } else {
                return None;
            }
        }
    }
    index
}

/// `_simplified_pairs(terms)`.
fn simplified_pairs(terms: &[Bits]) -> Vec<Bits> {
    if terms.is_empty() {
        return vec![];
    }
    let mut simplified: Vec<Bits> = vec![];
    let mut todo: Vec<Option<usize>> = (0..terms.len()).map(Some).collect();
    let nvars = terms[0].len();
    let mut termdict: Vec<Vec<usize>> = vec![vec![]; nvars + 2];
    for (n, t) in terms.iter().enumerate() {
        let ones = t.iter().filter(|&&v| v == 1).count();
        termdict[ones].push(n);
    }
    for k in 0..nvars {
        for &i in &termdict[k] {
            for &j in &termdict[k + 1] {
                if let Some(index) = check_pair(&terms[i], &terms[j]) {
                    todo[i] = None;
                    todo[j] = None;
                    let mut nt = terms[i].clone();
                    nt[index] = 3;
                    if !simplified.contains(&nt) {
                        simplified.push(nt);
                    }
                }
            }
        }
    }
    if !simplified.is_empty() {
        simplified = simplified_pairs(&simplified);
    }
    simplified.extend(todo.iter().flatten().map(|&i| terms[i].clone()));
    simplified
}

/// `_rem_redundancy(l1, terms)`.
fn rem_redundancy(l1: &[Bits], terms: &[Bits]) -> Vec<Bits> {
    if terms.is_empty() {
        return vec![];
    }
    let (nterms, nl1) = (terms.len(), l1.len());
    let mut dom = vec![vec![0u8; nl1]; nterms];
    let mut colcount = vec![0i64; nl1];
    let mut rowcount = vec![0i64; nterms];
    for (pi, prime) in l1.iter().enumerate() {
        for (ti, term) in terms.iter().enumerate() {
            if prime.iter().zip(term).all(|(t, mt)| *t == 3 || t == mt) {
                dom[ti][pi] = 1;
                colcount[pi] += 1;
                rowcount[ti] += 1;
            }
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        for rowi in 0..nterms {
            if rowcount[rowi] != 0 {
                let row = dom[rowi].clone();
                for row2i in 0..nterms {
                    if rowi != row2i && rowcount[rowi] != 0 && rowcount[rowi] <= rowcount[row2i] {
                        let row2 = dom[row2i].clone();
                        if (0..nl1).all(|n| row2[n] >= row[n]) {
                            rowcount[row2i] = 0;
                            changed = true;
                            for (pi, &p) in row2.iter().enumerate() {
                                if p != 0 {
                                    dom[row2i][pi] = 0;
                                    colcount[pi] -= 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut colcache: Vec<Option<Vec<u8>>> = vec![None; nl1];
        for coli in 0..nl1 {
            if colcount[coli] != 0 {
                let col = colcache[coli]
                    .get_or_insert_with(|| (0..nterms).map(|i| dom[i][coli]).collect())
                    .clone();
                for col2i in 0..nl1 {
                    if coli != col2i && colcount[col2i] != 0 && colcount[coli] >= colcount[col2i] {
                        let col2 = colcache[col2i]
                            .get_or_insert_with(|| (0..nterms).map(|i| dom[i][col2i]).collect())
                            .clone();
                        if (0..nterms).all(|n| col[n] >= col2[n]) {
                            colcount[col2i] = 0;
                            changed = true;
                            for (ti, &t) in col2.iter().enumerate() {
                                if t != 0 && dom[ti][col2i] != 0 {
                                    dom[ti][col2i] = 0;
                                    rowcount[ti] -= 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        if !changed {
            let mut maxterms = 0;
            let mut best: Option<usize> = None;
            for (coli, &s) in colcount.iter().enumerate() {
                if s > maxterms {
                    best = Some(coli);
                    maxterms = s;
                }
            }
            if let Some(b) = best.filter(|_| maxterms > 1) {
                let bestcol = colcache[b].clone().expect("cached column");
                for pi in 0..nl1 {
                    if pi != b {
                        for (ti, &t) in bestcol.iter().enumerate() {
                            if t != 0 && dom[ti][pi] != 0 {
                                dom[ti][pi] = 0;
                                changed = true;
                                rowcount[ti] -= 1;
                                colcount[pi] -= 1;
                            }
                        }
                    }
                }
            }
        }
    }
    (0..nl1)
        .filter(|&i| colcount[i] != 0)
        .map(|i| l1[i].clone())
        .collect()
}

/// Equalities grouped by their number of free symbols, `(free, eq)`.
type Sifted = Vec<(usize, Vec<(Vec<Expr>, Expr)>)>;

/// `_find_predicates(expr)`, in first-seen order.
pub fn find_predicates(e: &Expr) -> Vec<Expr> {
    if !is_boolean_function(e) {
        return vec![e.clone()];
    }
    let mut out: Vec<Expr> = vec![];
    for a in sympy_args(e) {
        for p in find_predicates(&a) {
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BoolalgContext {
    /// `_sop_form(variables, minterms, dontcares)`.
    fn sop_form(&self, vars: &[Expr], minterms: &[Bits], dontcares: &[Bits]) -> Result<Expr>;
    /// `POSform(variables, minterms, dontcares)` with the terms as bits.
    fn pos_form(&self, vars: &[Expr], minterms: &[Bits], dontcares: &[Bits]) -> Result<Expr>;
    /// `to_cnf(expr, simplify, force)`.
    fn to_cnf(&self, e: &Expr, simplify: bool, force: bool) -> Result<Expr>;
    /// `to_dnf(expr, simplify, force)`.
    fn to_dnf(&self, e: &Expr, simplify: bool, force: bool) -> Result<Expr>;
    /// `simplify_logic(expr, form, deep, force, dontcare)`; `form` is
    /// `Some(true)` for `'cnf'` and `Some(false)` for `'dnf'`.
    fn simplify_logic_run(
        &self,
        expr: &Expr,
        form: Option<bool>,
        deep: bool,
        force: bool,
        dontcare: Option<&Expr>,
    ) -> Result<Expr>;
    /// `BooleanFunction._eval_simplify` with the `And`, `Or` and `Xor`
    /// overrides; the pattern-based steps on two or more relationals are
    /// not ported yet.
    fn simplify_boolean(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr>;
}

impl BoolalgContext for crate::Context {
    fn sop_form(&self, vars: &[Expr], minterms: &[Bits], dontcares: &[Bits]) -> Result<Expr> {
        let mut all = minterms.to_vec();
        all.extend_from_slice(dontcares);
        let new = simplified_pairs(&all);
        let essential = rem_redundancy(&new, minterms);
        let mut ors = vec![];
        for x in essential {
            let mut temp = vec![];
            for (n, &v) in x.iter().enumerate() {
                // `variables[n] if val == 1 else Not(variables[n])` for
                // `val != 3`: any other value (a non-binary minterm) is
                // the negated variable.
                match v {
                    1 => temp.push(vars[n].clone()),
                    3 => {}
                    _ => temp.push(self.not(&vars[n])?),
                }
            }
            ors.push(self.and_or(true, temp)?);
        }
        self.and_or(false, ors)
    }
    fn pos_form(&self, vars: &[Expr], minterms: &[Bits], dontcares: &[Bits]) -> Result<Expr> {
        if minterms.is_empty() {
            return Ok(self.boolean(false));
        }
        let n = vars.len();
        let mut maxterms = vec![];
        for i in 0..(1usize << n) {
            let t: Bits = (0..n).map(|b| ((i >> (n - 1 - b)) & 1) as i64).collect();
            if !minterms.contains(&t) && !dontcares.contains(&t) {
                maxterms.push(t);
            }
        }
        let mut all = maxterms.clone();
        all.extend_from_slice(dontcares);
        let new = simplified_pairs(&all);
        let essential = rem_redundancy(&new, &maxterms);
        let mut ands = vec![];
        for x in essential {
            let mut temp = vec![];
            for (k, &v) in x.iter().enumerate() {
                // `variables[n] if val == 0 else Not(variables[n])` for
                // `val != 3`.
                match v {
                    0 => temp.push(vars[k].clone()),
                    3 => {}
                    _ => temp.push(self.not(&vars[k])?),
                }
            }
            ands.push(self.and_or(false, temp)?);
        }
        self.and_or(true, ands)
    }
    fn to_cnf(&self, e: &Expr, simplify: bool, force: bool) -> Result<Expr> {
        if !is_boolean_function(e) {
            return Ok(e.clone());
        }
        if simplify {
            if !force && find_predicates(e).len() > 8 {
                return Err(Self::too_many_vars_error());
            }
            return self.simplify_logic_run(e, Some(true), true, force, None);
        }
        if is_cnf(e) {
            return Ok(e.clone());
        }
        let e = self.to_nnf_raw(e)?;
        self.distribute_and_over_or(&e)
    }
    fn to_dnf(&self, e: &Expr, simplify: bool, force: bool) -> Result<Expr> {
        if !is_boolean_function(e) {
            return Ok(e.clone());
        }
        if simplify {
            if !force && find_predicates(e).len() > 8 {
                return Err(Self::too_many_vars_error());
            }
            return self.simplify_logic_run(e, Some(false), true, force, None);
        }
        if is_dnf(e) {
            return Ok(e.clone());
        }
        let e = self.to_nnf_raw(e)?;
        self.distribute_or_over_and(&e)
    }
    fn simplify_logic_run(
        &self,
        expr: &Expr,
        form: Option<bool>,
        deep: bool,
        force: bool,
        dontcare: Option<&Expr>,
    ) -> Result<Expr> {
        if let Some(cnf) = form {
            let ok = if cnf { is_cnf(expr) } else { is_dnf(expr) };
            if ok && dontcare.is_none() && sympy_args(expr).iter().all(is_literal) {
                return Ok(expr.clone());
            }
        }
        let mut expr = expr.clone();
        if deep {
            let mut map = crate::hash::ExprMap::default();
            // `simplify(r)` with the default measure, whatever measure an
            // enclosing `simplify` was given.
            for r in self.relational_atoms(&expr) {
                let s = crate::build::simplify_settings::with_default_simplify_measure(|| {
                    self.simplify(&r, SimplifyOpts::default())
                })?;
                map.insert(r, s);
            }
            expr = self.xreplace_one(&expr, &map);
        }
        if !is_boolean_function(&expr) && dontcare.is_none() {
            return Ok(expr);
        }
        // Replace the relationals by dummies.
        let mut repl = crate::hash::ExprMap::default();
        let mut undo = crate::hash::ExprMap::default();
        let dontcare = dontcare.cloned();
        let mut variables = self.relational_atom_set(&expr, dontcare.as_ref());
        while !variables.is_empty() {
            let var = variables.remove(0);
            let d = self.dummy(None, &[], None)?;
            undo.insert(d.clone(), var.clone());
            repl.insert(var.clone(), d.clone());
            if let Some(nvar) = self.rel_negated(&var) {
                if let Some(pos) = variables.iter().position(|v| *v == nvar) {
                    repl.insert(nvar, self.not(&d)?);
                    variables.remove(pos);
                }
            }
        }
        let expr = self.xreplace_one(&expr, &repl);
        let mut dontcare = dontcare.map(|d| self.xreplace_one(&d, &repl));
        let undo_expr = |e: &Expr| self.xreplace_one(e, &undo);
        let mut vars = find_predicates(&expr);
        if !force && vars.len() > 8 {
            return Ok(undo_expr(&expr));
        }
        if let Some(dc) = &dontcare {
            for v in find_predicates(dc) {
                if !vars.contains(&v) {
                    vars.push(v);
                }
            }
            if !force && vars.len() > 8 {
                vars = find_predicates(&expr);
                dontcare = None;
            }
        }
        ordered(&mut vars);
        // `x in (True, False)`: Python's `==`, so the Integers 1 and 0 (a
        // `dontcare` of 1 or 0) are constants too; `i == True` is the bit.
        let is_true = |x: &Expr| {
            matches!(x.node(), Node::Special(Special::True))
                || matches!(x.as_number(), Some(Number::Integer(i)) if i.is_one())
        };
        let is_const = |x: &Expr| {
            is_true(x)
                || matches!(x.node(), Node::Special(Special::False))
                || matches!(x.as_number(), Some(Number::Integer(i)) if i.is_zero())
        };
        let c: Vec<Expr> = vars.iter().filter(|x| is_const(x)).cloned().collect();
        let v: Vec<Expr> = vars.iter().filter(|x| !is_const(x)).cloned().collect();
        let mut variables = c.clone();
        variables.extend(v.iter().cloned());
        let cbits: Bits = c.iter().map(|x| i64::from(is_true(x))).collect();
        let mut truthtable = self.get_truthtable(&v, &expr, &cbits)?;
        let dctruthtable = match &dontcare {
            Some(dc) => {
                let dct = self.get_truthtable(&v, dc, &cbits)?;
                truthtable.retain(|t| !dct.contains(t));
                dct
            }
            None => vec![],
        };
        let big = truthtable.len() >= (1usize << variables.len()) / 2;
        let r = if form == Some(false) || (form.is_none() && big) {
            self.sop_form(&variables, &truthtable, &dctruthtable)?
        } else {
            self.pos_form(&variables, &truthtable, &dctruthtable)?
        };
        Ok(undo_expr(&r))
    }
    fn simplify_boolean(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        let Node::Compound(k, _) = e.node() else {
            return Ok(e.clone());
        };
        if *k == Compound::Xor {
            // Xor._eval_simplify: the ANF of the simplified arguments, then
            // the Xor patterns.
            let args = sympy_args(e)
                .iter()
                .map(|a| self.simplify(a, opts))
                .collect::<Result<Vec<_>>>()?;
            // This is the method call rv.to_anf(), not the top-level
            // to_anf(rv), whose literal fast path can bypass the method.
            let rv = self.xor(args)?;
            if !is_boolean_function(&rv) {
                return Ok(rv);
            }
            let rv = self.anf_method(&rv, true)?;
            if !is_kind(&rv, Compound::Xor) {
                return Ok(rv);
            }
            let pats = self.bool_patterns(PatternSet::Xor)?;
            return self.patternbased(&rv, &pats, None, None);
        }
        if *k == Compound::Or {
            // Or: Le/Ge -> Or(Eq, strict)
            let mut map = crate::hash::ExprMap::default();
            for n in post_order(std::slice::from_ref(e)) {
                if let Node::Compound(rk @ (Compound::LessThan | Compound::GreaterThan), a) =
                    n.node()
                {
                    let strict = if *rk == Compound::LessThan {
                        Compound::StrictLessThan
                    } else {
                        Compound::StrictGreaterThan
                    };
                    let eq = self.relational(Compound::Equality, &a[0], &a[1])?;
                    let st = self.relational(strict, &a[0], &a[1])?;
                    map.insert(n.clone(), self.and_or(false, vec![eq, st])?);
                }
            }
            if !map.is_empty() {
                let new = self.xreplace_one(e, &map);
                return self.simplify(&new, opts);
            }
        }
        // `simplify_univariate`
        let rv = self.simplify_univariate(e)?;
        if !is_boolean_function(&rv) {
            return self.simplify(&rv, opts);
        }
        let Node::Compound(rk, _) = rv.node() else {
            unreachable!("a boolean function")
        };
        let args = sympy_args(&rv)
            .iter()
            .map(|a| self.simplify(a, opts))
            .collect::<Result<Vec<_>>>()?;
        let rv = self.logic_rebuild(*rk, args)?;
        let rv = self.simplify_logic_run(&rv, None, true, false, None)?;
        match rv.node() {
            Node::Compound(Compound::And, _) if *k == Compound::And => {
                let rv = self.simplify_and_eqs(&rv, opts)?;
                let pats = self.bool_patterns(PatternSet::And)?;
                let three = self.bool_patterns(PatternSet::And3)?;
                self.patternbased(&rv, &pats, Some(false), Some(&three))
            }
            Node::Compound(Compound::Or, _) if *k == Compound::Or => {
                let pats = self.bool_patterns(PatternSet::Or)?;
                self.patternbased(&rv, &pats, Some(true), None)
            }
            _ => Ok(rv),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait BoolalgContextInternal {
    fn too_many_vars_error() -> Error;
    /// `eliminate_implications(expr)`: `to_nnf(expr, simplify=False)`.
    fn to_nnf_raw(&self, e: &Expr) -> Result<Expr>;
    /// `_get_truthtable(variables, expr, const)`.
    fn get_truthtable(&self, variables: &[Expr], expr: &Expr, cbits: &[i64]) -> Result<Vec<Bits>>;
    /// The equality step of `And._eval_simplify`: `x == 0 & x == y` ->
    /// `x == 0 & y == 0`.
    fn simplify_and_eqs(&self, rv: &Expr, opts: SimplifyOpts) -> Result<Expr>;
}

impl BoolalgContextInternal for crate::Context {
    fn too_many_vars_error() -> Error {
        Error::InvalidArgument(
            "\nTo simplify a logical expression with more than 8 variables may take a\nlong time and requires the use of `force=True`.".into(),
        )
    }
    fn to_nnf_raw(&self, e: &Expr) -> Result<Expr> {
        self.to_nnf_opt(e, false)
    }
    fn get_truthtable(&self, variables: &[Expr], expr: &Expr, cbits: &[i64]) -> Result<Vec<Bits>> {
        let mut inputs: Vec<(Expr, Bits)> = vec![(expr.clone(), vec![])];
        let f = self.boolean(false);
        let t = self.boolean(true);
        for v in variables.iter().rev() {
            let mut tab = vec![];
            for val in [&f, &t] {
                let mut map = crate::hash::ExprMap::default();
                map.insert(v.clone(), val.clone());
                for (e, bits) in &inputs {
                    if *e == f {
                        continue;
                    }
                    let mut nb = vec![i64::from(*val == t)];
                    nb.extend_from_slice(bits);
                    tab.push((self.xreplace_one(e, &map), nb));
                }
            }
            inputs = tab;
        }
        let mut res = vec![];
        for (e, bits) in inputs {
            // `if k[0]`: Python's truth value (a number's is nonzero, a
            // Relational's raises, any other Basic's is true).
            let truth = match e.node() {
                Node::Special(Special::True) => true,
                Node::Special(Special::False) => false,
                Node::Number(n) => !n.is_zero(),
                Node::Compound(c, _) if !c.is_relational() => true,
                Node::Symbol(_) | Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..) => {
                    true
                }
                _ => {
                    return Err(Error::Type(format!(
                        "cannot determine truth value of {}",
                        crate::order::class_name(&e)
                    )));
                }
            };
            if truth {
                let mut row = cbits.to_vec();
                row.extend(bits);
                res.push(row);
            }
        }
        if res.len() == 1 && res[0].is_empty() {
            return Ok(vec![]);
        }
        Ok(res)
    }
    fn simplify_and_eqs(&self, rv: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        if !is_kind(rv, Compound::And) {
            return Ok(rv.clone());
        }
        let args = sympy_args(rv);
        let (rels, non_rel): (Vec<Expr>, Vec<Expr>) = args.into_iter().partition(is_relational);
        if rels.is_empty() {
            return Ok(rv.clone());
        }
        let (eqs0, other): (Vec<Expr>, Vec<Expr>) = rels
            .into_iter()
            .partition(|r| is_kind(r, Compound::Equality));
        if eqs0.is_empty() {
            return Ok(rv.clone());
        }
        let measure_ok = |a: &Expr, b: &Expr| match opts.ratio {
            None => true,
            Some(r) => self.count_ops(a) as f64 <= r * self.count_ops(b) as f64,
        };
        // `sift(ordered([(i.free_symbols, i) for i in eqs]), len(free))`
        let free_of = |e: &Expr| -> Vec<Expr> {
            let mut f: Vec<Expr> = self.free_symbols(e).into_iter().collect();
            f.sort_by_key(crate::order::sort_key);
            f
        };
        let mut items: Vec<(f64, crate::order::Key, (Vec<Expr>, Expr))> = eqs0
            .iter()
            .map(|e| {
                let f = free_of(e);
                let nodes = 1.0 + (1.0 + f.len() as f64) + crate::order::node_count(e);
                let fk = crate::order::iterable_key(
                    "set",
                    f.iter().map(crate::order::sort_key).collect(),
                );
                let key = crate::order::iterable_key("tuple", vec![fk, crate::order::sort_key(e)]);
                (nodes, key, (f, e.clone()))
            })
            .collect();
        items.sort_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.cmp(&b.1))
        });
        let mut sifted: Sifted = vec![];
        let sift_push = |sifted: &mut Sifted, f: Vec<Expr>, e: Expr| {
            let n = f.len();
            match sifted.iter_mut().find(|(k, _)| *k == n) {
                Some(s) => s.1.push((f, e)),
                None => sifted.push((n, vec![(f, e)])),
            }
        };
        for (_, _, (f, e)) in items {
            sift_push(&mut sifted, f, e);
        }
        let mut reps: Vec<(Expr, Expr)> = vec![];
        let mut eqs: Vec<Expr> = vec![];
        let mut nonlineqs: Vec<Expr> = vec![];
        while let Some(pos) = sifted.iter().position(|(k, _)| *k == 1) {
            let (_, group) = sifted.remove(pos);
            for (free, mut e) in group {
                let x = free[0].clone();
                let rep_of = |x: &Expr, reps: &[(Expr, Expr)]| {
                    reps.iter().find(|(k, _)| k == x).map(|(_, v)| v.clone())
                };
                let (lhs, rhs) = (e.args()[0].clone(), e.args()[1].clone());
                if (lhs != x || self.free_symbols(&rhs).contains(&x)) && rep_of(&x, &reps).is_none()
                {
                    let terms = [lhs.clone(), self.neg_(&rhs)];
                    if let Some(v) = self.linear_coeffs_terms(&terms, &x) {
                        let (m, b) = (&v[0], &v[1]);
                        let enew =
                            self.relational(Compound::Equality, &x, &self.div_(&self.neg_(b), m))?;
                        if measure_ok(&enew, &e) {
                            e = enew;
                        } else {
                            eqs.push(e);
                            continue;
                        }
                    }
                }
                if let Some(r) = rep_of(&x, &reps) {
                    eqs.push(self.subs(&e, &x, &r)?);
                } else if is_kind(&e, Compound::Equality)
                    && e.args()[0] == x
                    && !self.free_symbols(&e.args()[1]).contains(&x)
                {
                    reps.push((x.clone(), e.args()[1].clone()));
                    eqs.push(e);
                } else {
                    nonlineqs.push(e);
                }
            }
            let map: crate::hash::ExprMap<Expr> = reps.iter().cloned().collect();
            let mut resifted = vec![];
            for (_, group) in std::mem::take(&mut sifted) {
                for (_, e) in group {
                    let e = self.xreplace_one(&e, &map);
                    let f = free_of(&e);
                    sift_push(&mut resifted, f, e);
                }
            }
            sifted = resifted;
        }
        for (_, group) in sifted {
            eqs.extend(group.into_iter().map(|(_, e)| e));
        }
        let subs_all = |e: &Expr| -> Result<Expr> {
            let d: Vec<(Expr, Expr)> = reps.clone();
            if d.is_empty() {
                Ok(e.clone())
            } else {
                self.subs_dict(e, &d)
            }
        };
        let nonlineqs = nonlineqs.iter().map(subs_all).collect::<Result<Vec<_>>>()?;
        let mut inequalities = vec![];
        for e in &other {
            let found = subs_all(e);
            match crate::build::take_deferred_error().map_or(found, Err) {
                Ok(e) => inequalities.push(e),
                // `1/x < 0` isn't true at `x = 0`: a side has no real value.
                Err(Error::Type(_)) => return Ok(self.boolean(false)),
                Err(e) => return Err(e),
            }
        }
        let mut all = vec![];
        for i in eqs.iter().chain(&nonlineqs).chain(&inequalities) {
            all.push(self.rel_canonical(i)?);
        }
        all.extend(non_rel);
        self.and_or(true, all)
    }
}
