//! `match_common_args` and SymPy's `FuncArgTracker`: subsets of arguments
//! shared by several sums (or products), pulled out as unevaluated sums
//! (products) so that `tree_cse` sees them repeated.

use std::collections::HashMap;

use indexmap::IndexSet;
use bela_core::Expr;

use super::opt::{Opt, UnevalFunc, Val, args_of};

/// The mapping from functions to argument numbers and back. Every argument
/// gets a value number, so arguments are compared once.
struct FuncArgTracker {
    value_numbers: HashMap<Val, usize>,
    values: Vec<Val>,
    arg_to_funcset: Vec<IndexSet<usize>>,
    func_to_argset: Vec<IndexSet<usize>>,
}

impl FuncArgTracker {
    fn new(funcs: &[Expr]) -> Self {
        let mut t = FuncArgTracker {
            value_numbers: HashMap::new(),
            values: Vec::new(),
            arg_to_funcset: Vec::new(),
            func_to_argset: Vec::new(),
        };
        for (i, f) in funcs.iter().enumerate() {
            let mut argset = IndexSet::new();
            for a in args_of(f) {
                let n = t.number(Val::E(a));
                argset.insert(n);
                t.arg_to_funcset[n].insert(i);
            }
            t.func_to_argset.push(argset);
        }
        t
    }

    /// `get_or_add_value_number`.
    fn number(&mut self, v: Val) -> usize {
        let n = self.values.len();
        let k = *self.value_numbers.entry(v.clone()).or_insert(n);
        if k == n {
            self.values.push(v);
            self.arg_to_funcset.push(IndexSet::new());
        }
        k
    }

    /// `get_args_in_value_order`.
    fn args_in_value_order(&self, argset: &IndexSet<usize>) -> Vec<Val> {
        let mut ns: Vec<usize> = argset.iter().copied().collect();
        ns.sort_unstable();
        ns.into_iter().map(|n| self.values[n].clone()).collect()
    }

    /// `stop_arg_tracking`.
    fn stop_tracking(&mut self, i: usize) {
        for &a in &self.func_to_argset[i] {
            self.arg_to_funcset[a].shift_remove(&i);
        }
    }

    /// `get_common_arg_candidates`: the functions numbered `min` or more
    /// with at least two arguments in `argset`, by the number they share
    /// and then by number.
    fn common_arg_candidates(&self, argset: &IndexSet<usize>, min: usize) -> Vec<usize> {
        let mut count: HashMap<usize, usize> = HashMap::new();
        for &a in argset {
            for &f in &self.arg_to_funcset[a] {
                if f >= min {
                    *count.entry(f).or_insert(0) += 1;
                }
            }
        }
        let mut c: Vec<(usize, usize)> = count
            .into_iter()
            .filter(|&(_, n)| n >= 2)
            .map(|(f, n)| (n, f))
            .collect();
        c.sort_unstable();
        c.into_iter().map(|(_, f)| f).collect()
    }

    /// `get_subset_candidates`: the functions among `restrict` whose
    /// arguments contain `argset`, in the order of the first argument's.
    fn subset_candidates(
        &self,
        argset: &IndexSet<usize>,
        restrict: &IndexSet<usize>,
    ) -> Vec<usize> {
        let mut it = argset.iter();
        let Some(&first) = it.next() else {
            return Vec::new();
        };
        let rest: Vec<usize> = it.copied().collect();
        self.arg_to_funcset[first]
            .iter()
            .copied()
            .filter(|f| restrict.contains(f))
            .filter(|f| rest.iter().all(|&a| self.arg_to_funcset[a].contains(f)))
            .collect()
    }

    /// `update_func_argset`.
    fn update(&mut self, i: usize, new_args: IndexSet<usize>) {
        let old = std::mem::take(&mut self.func_to_argset[i]);
        for a in old.iter().filter(|a| !new_args.contains(*a)) {
            self.arg_to_funcset[*a].shift_remove(&i);
        }
        for a in new_args.iter().filter(|a| !old.contains(*a)) {
            self.arg_to_funcset[*a].insert(i);
        }
        self.func_to_argset[i] = new_args;
    }
}

fn difference(a: &IndexSet<usize>, b: &IndexSet<usize>) -> IndexSet<usize> {
    a.iter().copied().filter(|x| !b.contains(x)).collect()
}

fn with(mut s: IndexSet<usize>, n: usize) -> IndexSet<usize> {
    s.insert(n);
    s
}

/// SymPy's `match_common_args(func_class, funcs, opt_subs)`: replace the
/// arguments common to several of `funcs` (sums, or products, all
/// commutative) by an unevaluated `func` of them, recording the changed
/// functions in `opt.subs`.
pub(crate) fn match_common_args(func: UnevalFunc, funcs: &[Expr], opt: &mut Opt) {
    // Whole-function subexpressions come before the ones that use them.
    let mut funcs = funcs.to_vec();
    funcs.sort_by_key(|f| args_of(f).len());
    let mut t = FuncArgTracker::new(&funcs);
    let mut changed: IndexSet<usize> = IndexSet::new();
    for (i, func_i) in funcs.iter().enumerate() {
        // Smaller matches are tried first.
        let mut candidates: IndexSet<usize> = t
            .common_arg_candidates(&t.func_to_argset[i], i + 1)
            .into_iter()
            .collect();
        while let Some(j) = candidates.shift_remove_index(0) {
            let com_args: IndexSet<usize> = t.func_to_argset[i]
                .iter()
                .copied()
                .filter(|a| t.func_to_argset[j].contains(a))
                .collect();
            if com_args.len() <= 1 {
                // Combined in an earlier iteration already.
                continue;
            }
            let diff_i = difference(&t.func_to_argset[i], &com_args);
            let com_number = if diff_i.is_empty() {
                // The whole function is the common subexpression: an
                // unevaluated copy would not compare equal to it.
                t.number(Val::E(func_i.clone()))
            } else {
                let u = opt.uneval(func, t.args_in_value_order(&com_args));
                let n = t.number(Val::U(u));
                t.update(i, with(diff_i, n));
                changed.insert(i);
                n
            };
            let diff_j = difference(&t.func_to_argset[j], &com_args);
            t.update(j, with(diff_j, com_number));
            changed.insert(j);
            for k in t.subset_candidates(&com_args, &candidates) {
                let diff_k = difference(&t.func_to_argset[k], &com_args);
                t.update(k, with(diff_k, com_number));
                changed.insert(k);
            }
        }
        if changed.contains(&i) {
            let u = opt.uneval(func, t.args_in_value_order(&t.func_to_argset[i]));
            opt.subs.insert(func_i.clone(), Val::U(u));
        }
        t.stop_tracking(i);
    }
}
