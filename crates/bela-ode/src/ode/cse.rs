//! SymPy's `cse` (`sympy/simplify/cse_main.py`) for commutative scalar
//! expressions with the default options, as `constantsimp` uses it:
//! `opt_cse` (negations, common arguments of sums and products) and then
//! `tree_cse`, naming the shared subexpressions `x0, x1, ...`.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashSet;

use crate::Result;
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::hash::{ExprMap, ExprSet};
use crate::order::{ordered, sympy_args};

/// An expression or an `Unevaluated(func, args)` (compared by identity).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Val {
    E(Expr),
    U(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Op {
    Add,
    Mul,
    Pow,
}

struct Unevaluated {
    op: Op,
    args: Vec<Val>,
}

struct Cse<'a> {
    c: &'a Context,
    arena: Vec<Unevaluated>,
    opt_subs: ExprMap<Val>,
}

fn is_atom(e: &Expr) -> bool {
    e.args().is_empty() && !matches!(e.node(), Node::Compound(Compound::Tuple, _))
        || matches!(
            e.node(),
            Node::Number(_) | Node::Symbol(_) | Node::Special(_)
        )
}

fn is_order(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Order, _))
}

/// Whether only the parts of `e` can have a name: a symbol is no case of a
/// `Piecewise`.
fn is_container(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(Compound::Tuple | Compound::ExprCondPair, _)
    )
}

/// An ordered set of value numbers.
#[derive(Clone, Default, Debug)]
struct OSet(Vec<usize>);

impl OSet {
    fn contains(&self, v: usize) -> bool {
        self.0.contains(&v)
    }
    fn add(&mut self, v: usize) {
        if !self.contains(v) {
            self.0.push(v);
        }
    }
    fn remove(&mut self, v: usize) {
        self.0.retain(|x| *x != v);
    }
    fn difference(&self, o: &OSet) -> OSet {
        OSet(self.0.iter().copied().filter(|x| !o.contains(*x)).collect())
    }
    fn intersection(&self, o: &OSet) -> OSet {
        OSet(self.0.iter().copied().filter(|x| o.contains(*x)).collect())
    }
    fn len(&self) -> usize {
        self.0.len()
    }
}

struct Tracker {
    value_numbers: Vec<Val>,
    arg_to_funcset: Vec<OSet>,
    func_to_argset: Vec<OSet>,
}

impl Tracker {
    fn new(funcs: &[Expr]) -> Tracker {
        let mut t = Tracker {
            value_numbers: vec![],
            arg_to_funcset: vec![],
            func_to_argset: vec![],
        };
        for (i, f) in funcs.iter().enumerate() {
            let mut set = OSet::default();
            for a in sympy_args(f) {
                let n = t.number(Val::E(a));
                set.add(n);
                t.arg_to_funcset[n].add(i);
            }
            t.func_to_argset.push(set);
        }
        t
    }

    fn number(&mut self, v: Val) -> usize {
        if let Some(i) = self.value_numbers.iter().position(|x| *x == v) {
            return i;
        }
        self.value_numbers.push(v);
        self.arg_to_funcset.push(OSet::default());
        self.value_numbers.len() - 1
    }

    fn args_in_value_order(&self, set: &OSet) -> Vec<Val> {
        let mut s = set.0.clone();
        s.sort_unstable();
        s.into_iter()
            .map(|i| self.value_numbers[i].clone())
            .collect()
    }

    fn stop_arg_tracking(&mut self, i: usize) {
        for a in self.func_to_argset[i].0.clone() {
            self.arg_to_funcset[a].remove(i);
        }
    }

    fn common_arg_candidates(&self, argset: &OSet, min_func_i: usize) -> Vec<(usize, usize)> {
        // `count_map` in insertion order
        let mut count: Vec<(usize, usize)> = vec![];
        let bump = |count: &mut Vec<(usize, usize)>, k: usize| match count
            .iter_mut()
            .find(|(f, _)| *f == k)
        {
            Some(e) => e.1 += 1,
            None => count.push((k, 1)),
        };
        if argset.0.is_empty() {
            return count;
        }
        let funcsets: Vec<&OSet> = argset.0.iter().map(|a| &self.arg_to_funcset[*a]).collect();
        let mut largest = 0;
        for (k, f) in funcsets.iter().enumerate() {
            if f.len() > funcsets[largest].len() {
                largest = k;
            }
        }
        for (k, f) in funcsets.iter().enumerate() {
            if k == largest {
                continue;
            }
            for &fi in &f.0 {
                if fi >= min_func_i {
                    bump(&mut count, fi);
                }
            }
        }
        let lf = funcsets[largest];
        if lf.len() <= count.len() {
            // iterate the largest funcset (defaultdict lookups add zeros)
            for &fi in &lf.0 {
                match count.iter_mut().find(|(f, _)| *f == fi) {
                    Some(e) if e.1 >= 1 => e.1 += 1,
                    Some(_) => {}
                    None => count.push((fi, 0)),
                }
            }
        } else {
            for e in count.iter_mut() {
                if e.1 >= 1 && lf.contains(e.0) {
                    e.1 += 1;
                }
            }
        }
        count.into_iter().filter(|(_, v)| *v >= 2).collect()
    }

    fn subset_candidates(&self, argset: &OSet, restrict: &OSet) -> OSet {
        let mut it = argset.0.iter();
        let first = *it.next().unwrap();
        let mut indices = self.arg_to_funcset[first].clone();
        indices = indices.intersection(restrict);
        for a in it {
            indices = indices.intersection(&self.arg_to_funcset[*a]);
        }
        indices
    }

    fn update(&mut self, i: usize, new: OSet) {
        let old = self.func_to_argset[i].clone();
        for d in old.difference(&new).0 {
            self.arg_to_funcset[d].remove(i);
        }
        for a in new.difference(&old).0 {
            self.arg_to_funcset[a].add(i);
        }
        self.func_to_argset[i] = new;
    }
}

impl<'a> Cse<'a> {
    fn unevaluated(&mut self, op: Op, args: Vec<Val>) -> Val {
        self.arena.push(Unevaluated { op, args });
        Val::U(self.arena.len() - 1)
    }

    /// `opt_cse(exprs)`.
    fn opt_cse(&mut self, exprs: &[Expr]) -> Result<()> {
        let mut adds: Vec<Expr> = vec![];
        let mut muls: Vec<Expr> = vec![];
        let mut seen = ExprSet::default();
        for e in exprs {
            self.find_opts(e, &mut seen, &mut adds, &mut muls)?;
        }
        let mut commutative_muls: Vec<Expr> = vec![];
        for m in &muls {
            let c_args = args_cnc(self.c, m);
            if c_args.len() > 1 {
                let c_mul = self.c.mul_(c_args);
                if !commutative_muls.contains(&c_mul) {
                    commutative_muls.push(c_mul);
                }
            }
        }
        self.match_common_args(Op::Add, adds);
        self.match_common_args(Op::Mul, commutative_muls);
        Ok(())
    }

    fn find_opts(
        &mut self,
        expr: &Expr,
        seen: &mut ExprSet,
        adds: &mut Vec<Expr>,
        muls: &mut Vec<Expr>,
    ) -> Result<()> {
        if is_atom(expr) || is_order(expr) {
            return Ok(());
        }
        if is_container(expr) {
            for a in expr.args() {
                self.find_opts(a, seen, adds, muls)?;
            }
            return Ok(());
        }
        if seen.contains(expr) {
            return Ok(());
        }
        seen.insert(expr.clone());
        for a in sympy_args(expr) {
            self.find_opts(&a, seen, adds, muls)?;
        }
        let c = self.c;
        let mut expr = expr.clone();
        if is_expr_like(&expr) && c.could_extract_minus_sign(&expr) {
            let neg_expr = if let Node::Add(_) = expr.node() {
                c.add_(sympy_args(&expr).iter().map(|i| c.neg_(i)).collect())
            } else {
                c.neg_(&expr)
            };
            if !is_atom(&neg_expr) {
                let u = self.unevaluated(
                    Op::Mul,
                    vec![Val::E(c.integer(-1)), Val::E(neg_expr.clone())],
                );
                self.opt_subs.insert(expr.clone(), u);
                seen.insert(neg_expr.clone());
                expr = neg_expr;
            }
        }
        match expr.node() {
            Node::Mul(_) => {
                if !muls.contains(&expr) {
                    muls.push(expr);
                }
            }
            Node::Add(_) => {
                if !adds.contains(&expr) {
                    adds.push(expr);
                }
            }
            Node::Pow([b, e]) if c.could_extract_minus_sign(e) => {
                let inner = c.pow_(b, &c.neg_(e));
                let u = self.unevaluated(Op::Pow, vec![Val::E(inner), Val::E(c.integer(-1))]);
                self.opt_subs.insert(expr.clone(), u);
            }
            _ => {}
        }
        Ok(())
    }

    fn match_common_args(&mut self, op: Op, mut funcs: Vec<Expr>) {
        funcs.sort_by_key(|f| sympy_args(f).len());
        let mut t = Tracker::new(&funcs);
        let mut changed = OSet::default();
        for (i, func) in funcs.iter().enumerate() {
            let mut cands = t.common_arg_candidates(&t.func_to_argset[i].clone(), i + 1);
            cands.sort_by_key(|(k, v)| (*v, *k));
            let mut cand_set = OSet(cands.into_iter().map(|(k, _)| k).collect());
            while !cand_set.0.is_empty() {
                let j = cand_set.0.remove(0);
                let com_args = t.func_to_argset[i].intersection(&t.func_to_argset[j]);
                if com_args.len() <= 1 {
                    continue;
                }
                let diff_i = t.func_to_argset[i].difference(&com_args);
                let com_number;
                if !diff_i.0.is_empty() {
                    let a = t.args_in_value_order(&com_args);
                    let u = self.unevaluated(op, a);
                    com_number = t.number(u);
                    let mut n = diff_i.clone();
                    n.add(com_number);
                    t.update(i, n);
                    changed.add(i);
                } else {
                    com_number = t.number(Val::E(func.clone()));
                }
                let mut diff_j = t.func_to_argset[j].difference(&com_args);
                diff_j.add(com_number);
                t.update(j, diff_j);
                changed.add(j);
                for k in t.subset_candidates(&com_args, &cand_set).0 {
                    let mut diff_k = t.func_to_argset[k].difference(&com_args);
                    diff_k.add(com_number);
                    t.update(k, diff_k);
                    changed.add(k);
                }
            }
            if changed.contains(i) {
                let a = t.args_in_value_order(&t.func_to_argset[i].clone());
                let u = self.unevaluated(op, a);
                self.opt_subs.insert(func.clone(), u);
            }
            t.stop_arg_tracking(i);
        }
    }

    fn find_repeated(
        &self,
        v: &Val,
        seen: &mut HashSet<Val>,
        to_eliminate: &mut HashSet<Val>,
        excluded: &mut HashSet<String>,
    ) {
        let args: Vec<Val> = match v {
            Val::E(e) => {
                if matches!(e.node(), Node::Compound(Compound::CRootOf, _)) {
                    return;
                }
                if is_atom(e) || is_order(e) {
                    if let Node::Symbol(s) = e.node() {
                        excluded.insert(s.name().to_string());
                    }
                    return;
                }
                if is_container(e) {
                    e.args().iter().cloned().map(Val::E).collect()
                } else {
                    if seen.contains(v) {
                        to_eliminate.insert(v.clone());
                        return;
                    }
                    seen.insert(v.clone());
                    match self.opt_subs.get(e) {
                        Some(Val::U(u)) => self.arena[*u].args.clone(),
                        Some(Val::E(x)) => sympy_args(x).into_iter().map(Val::E).collect(),
                        None => sympy_args(e).into_iter().map(Val::E).collect(),
                    }
                }
            }
            Val::U(u) => {
                if seen.contains(v) {
                    to_eliminate.insert(v.clone());
                    return;
                }
                seen.insert(v.clone());
                self.arena[*u].args.clone()
            }
        };
        for a in &args {
            self.find_repeated(a, seen, to_eliminate, excluded);
        }
    }

    fn build(&self, op: Op, args: Vec<Expr>) -> Expr {
        match op {
            Op::Add => self.c.add_(args),
            Op::Mul => self.c.mul_(args),
            Op::Pow => self.c.pow_(&args[0], &args[1]),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn rebuild(
        &self,
        v: &Val,
        subs: &mut Vec<(Val, Expr)>,
        to_eliminate: &HashSet<Val>,
        symbols: &mut dyn Iterator<Item = Expr>,
        replacements: &mut Vec<(Expr, Expr)>,
    ) -> Result<Expr> {
        let c = self.c;
        if let Val::E(e) = v {
            if e.args().is_empty() {
                return Ok(e.clone());
            }
            if is_container(e) {
                let mut na = vec![];
                for a in e.args() {
                    na.push(self.rebuild(
                        &Val::E(a.clone()),
                        subs,
                        to_eliminate,
                        symbols,
                        replacements,
                    )?);
                }
                return c.rebuild(e.node(), na);
            }
        }
        if let Some((_, s)) = subs.iter().find(|(k, _)| k == v) {
            return Ok(s.clone());
        }
        let orig = v.clone();
        let expr: Val = match v {
            Val::E(e) => self.opt_subs.get(e).cloned().unwrap_or_else(|| v.clone()),
            Val::U(_) => v.clone(),
        };
        let new_expr = match &expr {
            Val::U(u) => {
                let ue = &self.arena[*u];
                let mut na = vec![];
                for a in &ue.args {
                    na.push(self.rebuild(a, subs, to_eliminate, symbols, replacements)?);
                }
                self.build(ue.op, na)
            }
            Val::E(e) => {
                let args: Vec<Expr> = match e.node() {
                    Node::Mul(_) => {
                        let mut cc = args_cnc(c, e);
                        if cc.len() == 1 && cc[0].is_one() {
                            vec![]
                        } else {
                            ordered(&mut cc);
                            cc
                        }
                    }
                    Node::Add(_) => {
                        let mut a = sympy_args(e);
                        ordered(&mut a);
                        a
                    }
                    _ => sympy_args(e),
                };
                let mut na = vec![];
                for a in &args {
                    na.push(self.rebuild(
                        &Val::E(a.clone()),
                        subs,
                        to_eliminate,
                        symbols,
                        replacements,
                    )?);
                }
                if na != args {
                    c.rebuild(e.node(), na)?
                } else {
                    e.clone()
                }
            }
        };
        if to_eliminate.contains(&orig) {
            let sym = symbols.next().unwrap();
            subs.push((orig, sym.clone()));
            replacements.push((sym.clone(), new_expr));
            return Ok(sym);
        }
        Ok(new_expr)
    }
}

/// Whether `-expr` is meaningful (an `Expr` that isn't a relational or a
/// boolean).
fn is_expr_like(e: &Expr) -> bool {
    !matches!(
        e.node(),
        Node::Compound(k, _) if k.is_relational() || k.is_boolean()
    ) && !matches!(e.node(), Node::Special(Special::True | Special::False))
}

/// The commutative part of `m.args_cnc()`: a negative number coefficient
/// other than `-1` split into `-1` and its negation.
fn args_cnc(c: &Context, m: &Expr) -> Vec<Expr> {
    let mut a = sympy_args(m);
    if let Some(n) = a.first().and_then(|x| x.as_number()) {
        if n.is_negative() && a[0] != c.integer(-1) {
            let pos = c.neg_(&a[0]);
            a[0] = pos;
            a.insert(0, c.integer(-1));
        }
    }
    a
}

/// `cse(exprs)`: the replacements `(xi, subexpression)` and the reduced
/// expressions.
/// `(symbol, subexpression)` pairs, in order.
pub type Replacements = Vec<(Expr, Expr)>;

pub fn cse(c: &Context, exprs: &[Expr]) -> Result<(Replacements, Vec<Expr>)> {
    let mut st = Cse {
        c,
        arena: vec![],
        opt_subs: ExprMap::default(),
    };
    st.opt_cse(exprs)?;
    let mut seen = HashSet::new();
    let mut to_eliminate = HashSet::new();
    let mut excluded = HashSet::new();
    for e in exprs {
        st.find_repeated(
            &Val::E(e.clone()),
            &mut seen,
            &mut to_eliminate,
            &mut excluded,
        );
    }
    let mut symbols = (0..)
        .map(|i| format!("x{i}"))
        .filter(|n| !excluded.contains(n))
        .map(|n| c.symbol(&n));
    let mut subs = vec![];
    let mut replacements = vec![];
    let mut reduced = vec![];
    for e in exprs {
        reduced.push(st.rebuild(
            &Val::E(e.clone()),
            &mut subs,
            &to_eliminate,
            &mut symbols,
            &mut replacements,
        )?);
    }
    Ok((replacements, reduced))
}
