//! `CNF.from_prop` and `EncodedCNF.add_prop` of `sympy/assumptions/cnf.py`,
//! replayed step for step over CPython's set tables, so the variables are
//! numbered (and each clause's literals listed) in the order SymPy's are.
//!
//! SymPy's `CNF` is a `set` of `frozenset`s of `Literal`s, built by
//! `distribute_AND_over_OR` through `CNF._or` (`set(a)`, `update(b)`,
//! `frozenset(...)`, `add`) and `CNF._and` (`union`); `EncodedCNF` numbers
//! the literals as it meets them iterating that set and each frozenset.
//! Every set here is a [`PySet`] holding the elements' Python hashes:
//! `Literal.__hash__` is `hash(("Literal", lit, is_Not))` over SymPy's
//! `Basic.__hash__` (strings by the host's salted hash, so the order
//! follows the process's `PYTHONHASHSEED`, as SymPy's does). Without a
//! Python host, run it inside [`crate::python_hash::with_fixed_string_hash`].
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::boolalg::combinations;
use crate::expr::{Compound, Expr, Node, Special};
use crate::hash::ExprMap;
use crate::order::sympy_args;
use crate::predicate::{Pred, PredRef, as_applied, as_predicate, composite};
use crate::python_hash::str_hash;
use crate::python_hash::structural_hash;
use crate::python_hash::tuple_hash;
use bela_sets::pyset::PySet;
use bela_sets::pyset::int_hash;

/// `Literal(lit, is_Not)` with its hash.
#[derive(Clone, Debug)]
pub struct Lit {
    pub expr: Expr,
    pub neg: bool,
    hash: u64,
}

impl PartialEq for Lit {
    fn eq(&self, other: &Self) -> bool {
        self.neg == other.neg && self.expr == other.expr
    }
}

/// A `frozenset` of literals (one clause) with its hash.
#[derive(Clone, Debug)]
pub struct Clause {
    pub lits: PySet<Lit>,
    hash: u64,
}

impl PartialEq for Clause {
    fn eq(&self, other: &Self) -> bool {
        self.lits.set_eq(&other.lits)
    }
}

impl Clause {
    fn frozen(lits: PySet<Lit>) -> Self {
        let hash = lits.frozenset_hash();
        Clause { lits, hash }
    }
}

/// SymPy's `CNF.clauses`.
pub type Cnf = PySet<Clause>;

/// A literal without a known Python hash (an object SymPy hashes by
/// identity or a class bela does not know the hash of).
#[derive(Debug)]
pub struct Unhashable;

/// `to_NNF`'s value: `AND`, `OR` (their `_args` in order) and `Literal`.
#[derive(Clone, Debug)]
pub(crate) enum Nnf {
    Lit(Lit),
    And(Vec<Nnf>),
    Or(Vec<Nnf>),
}

impl Nnf {
    fn negate(self) -> Nnf {
        match self {
            Nnf::Lit(l) => Nnf::Lit(Lit {
                hash: lit_hash(&l.expr, !l.neg).expect("hashed before"),
                expr: l.expr,
                neg: !l.neg,
            }),
            Nnf::And(a) => Nnf::Or(a.into_iter().map(Nnf::negate).collect()),
            Nnf::Or(a) => Nnf::And(a.into_iter().map(Nnf::negate).collect()),
        }
    }
}

fn lit_hash(e: &Expr, neg: bool) -> Option<u64> {
    Some(tuple_hash([
        str_hash("Literal")?,
        structural_hash(e)?,
        u64::from(neg),
    ]))
}

fn literal(e: &Expr) -> std::result::Result<Nnf, Unhashable> {
    let hash = lit_hash(e, false).ok_or(Unhashable)?;
    Ok(Nnf::Lit(Lit {
        expr: e.clone(),
        neg: false,
        hash,
    }))
}

type Replay<T> = Result<std::result::Result<T, Unhashable>>;

fn single(l: &Lit) -> Cnf {
    let mut fs = PySet::new();
    fs.add(l.clone(), l.hash);
    let c = Clause::frozen(fs);
    let mut s = PySet::new();
    let h = c.hash;
    s.add(c, h);
    s
}

/// `CNF._or`.
fn or2(a: &Cnf, b: &Cnf) -> Cnf {
    let mut clauses = PySet::new();
    for x in a.iter() {
        for y in b.iter() {
            let mut tmp = x.lits.copy();
            tmp.merge(&y.lits);
            let c = Clause::frozen(tmp.copy());
            let h = c.hash;
            clauses.add(c, h);
        }
    }
    clauses
}

/// `distribute_AND_over_OR`.
fn distribute(n: &Nnf) -> Cnf {
    match n {
        Nnf::Lit(l) => single(l),
        Nnf::Or(args) | Nnf::And(args) => {
            let parts: Vec<Cnf> = args.iter().map(distribute).collect();
            let Some((first, rest)) = parts.split_first() else {
                // The constants (SymPy #30715, adopted): `true` is the empty
                // `AND` (no clauses), `false` the empty `OR` (one empty
                // clause).
                let mut s = PySet::new();
                if matches!(n, Nnf::Or(_)) {
                    let c = Clause::frozen(PySet::new());
                    let h = c.hash;
                    s.add(c, h);
                }
                return s;
            };
            let mut b = first.copy();
            for r in rest {
                b = if matches!(n, Nnf::Or(_)) {
                    or2(&b, r)
                } else {
                    b.union(r)
                };
            }
            b
        }
    }
}

/// `EncodedCNF` after `add_prop`: the literals' expressions in numbering
/// order and each clause's integers in its Python set's order.
#[derive(Clone, Debug, Default)]
pub struct EncodedReplay {
    pub symbols: Vec<Expr>,
    pub data: Vec<Vec<i64>>,
}

impl EncodedReplay {
    /// A clause of `false` alone (empty, or legacy encoded zeros only).
    pub fn has_false_clause(&self) -> bool {
        self.data.iter().any(|c| c.iter().all(|&l| l == 0))
    }
}

fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}

#[cfg(test)]
mod tests {
    use crate::Context;
    #[allow(unused_imports)]
    use crate::prelude::*;
    use crate::python_hash::with_fixed_string_hash;

    #[test]
    fn numbering_matches_sympy_with_hash_seed_0() {
        crate::test_support::install_subsystems();
        // `EncodedCNF().add_prop(e)` under `PYTHONHASHSEED=0` (SymPy 1.14,
        // CPython 3.14): symbols [b, a, c], the clauses as printed.
        let c = Context::new();
        let e = bela_parsing::sympy::parse_expr(
            &c,
            "ITE(c, Xor(a & b & c, ~(b | c | ~(a & b))), ~(c & (b | Equivalent(a, b) | Xor(a, c))))",
        )
        .unwrap_or_else(|_| panic!("parses"));
        let enc = with_fixed_string_hash(|| c.encoded_cnf_replay(&e))
            .expect("no error")
            .expect("hashable");
        let names: Vec<String> = enc.symbols.iter().map(|s| s.to_string()).collect();
        assert_eq!(names, ["b", "a", "c"]);
        let expected: Vec<Vec<i64>> = vec![
            vec![3, -3, -1, -2],
            vec![1, 3, -3],
            vec![1, 2, 3, -3],
            vec![2, -3, -1],
            vec![1, -3],
            vec![2, 3, -3, -2],
            vec![1, 2, -3],
            vec![3, -3],
            vec![1, 3, -3, -1],
            vec![3, -3, -1],
            vec![1, -3, -1],
            vec![2, -3],
            vec![2, 3, -3],
            vec![1, 3, -1, -3, -2],
            vec![3, -3, -2],
        ];
        assert_eq!(enc.data, expected);
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SatEncodedContext {
    /// `expr._argset` of an `And`/`Or` (`And.make_args(expr)`): its
    /// arguments in the frozenset's iteration order (without a host string
    /// hash, the order under `PYTHONHASHSEED=0`).
    fn boolean_argset(&self, e: &Expr) -> Vec<Expr>;
    /// `CNF.from_prop(prop).clauses`, or `Unhashable` when a literal has no
    /// known Python hash.
    fn cnf_from_prop_replay(&self, prop: &Expr) -> Replay<Cnf>;
    /// `EncodedCNF(); add_prop(prop)`.
    fn encoded_cnf_replay(&self, prop: &Expr) -> Replay<EncodedReplay>;
}

impl SatEncodedContext for crate::Context {
    fn boolean_argset(&self, e: &Expr) -> Vec<Expr> {
        crate::python_hash::with_fixed_string_hash(|| self.lattice_argset(e, &sympy_args(e)))
    }
    fn cnf_from_prop_replay(&self, prop: &Expr) -> Replay<Cnf> {
        let nnf = match self.replay_nnf(prop)? {
            Ok(n) => n,
            Err(u) => return Ok(Err(u)),
        };
        let clauses = distribute(&nnf);
        // `res = CNF(); res.clauses |= clauses`.
        let mut res = PySet::new();
        res.merge(&clauses);
        Ok(Ok(res))
    }
    fn encoded_cnf_replay(&self, prop: &Expr) -> Replay<EncodedReplay> {
        let cnf = match self.cnf_from_prop_replay(prop)? {
            Ok(c) => c,
            Err(u) => return Ok(Err(u)),
        };
        let mut enc = EncodedReplay::default();
        let mut index: ExprMap<i64> = ExprMap::default();
        for clause in cnf.iter() {
            let mut set: PySet<i64> = PySet::new();
            for lit in clause.lits.iter() {
                let v = if is_false(&lit.expr) {
                    0
                } else {
                    let v = match index.get(&lit.expr) {
                        Some(&v) => v,
                        None => {
                            enc.symbols.push(lit.expr.clone());
                            let v = enc.symbols.len() as i64;
                            index.insert(lit.expr.clone(), v);
                            v
                        }
                    };
                    if lit.neg { -v } else { v }
                };
                set.add(v, int_hash(v));
            }
            enc.data.push(set.iter().copied().collect());
        }
        Ok(Ok(enc))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SatEncodedContextInternal {
    /// The iteration order of an `And`/`Or`'s `_argset` frozenset.
    /// Without a host string hash the constructors kept the arguments in
    /// insertion order; the set's order is computed here (under the fixed
    /// hash of [`crate::python_hash::with_fixed_string_hash`]).
    fn lattice_argset(&self, e: &Expr, args: &[Expr]) -> Vec<Expr>;
    /// `to_NNF(expr, get_composite_predicates())`.
    fn replay_nnf(&self, e: &Expr) -> Replay<Nnf>;
}

impl SatEncodedContextInternal for crate::Context {
    fn lattice_argset(&self, e: &Expr, args: &[Expr]) -> Vec<Expr> {
        let stored = e.boolean_argset();
        if crate::python_hash::host_string_hash_installed() {
            if let Some(order) = stored {
                return order;
            }
        }
        self.boolean_frozenset_order(stored.as_deref().unwrap_or(args), false)
    }
    fn replay_nnf(&self, e: &Expr) -> Replay<Nnf> {
        // Boolean constants are the identities of `AND`/`OR`, never
        // assignable literals (SymPy #30715, adopted; see
        // docs/known-differences.md).
        match e.node() {
            Node::Special(Special::True) => return Ok(Ok(Nnf::And(vec![]))),
            Node::Special(Special::False) => return Ok(Ok(Nnf::Or(vec![]))),
            _ => {}
        }
        let k = match e.node() {
            Node::Compound(k, _) => Some(*k),
            _ => None,
        };
        if let Some(p) = k.and_then(Pred::of_relational) {
            let args = sympy_args(e);
            return self.replay_nnf(&self.q(p, &args));
        }
        let args = sympy_args(e);
        let all = |xs: &[Expr]| -> Replay<Vec<Nnf>> {
            let mut out = Vec::with_capacity(xs.len());
            for x in xs {
                match self.replay_nnf(x)? {
                    Ok(n) => out.push(n),
                    Err(u) => return Ok(Err(u)),
                }
            }
            Ok(Ok(out))
        };
        macro_rules! nnf {
            ($x:expr) => {
                match self.replay_nnf($x)? {
                    Ok(n) => n,
                    Err(u) => return Ok(Err(u)),
                }
            };
        }
        macro_rules! nnfs {
            ($x:expr) => {
                match all($x)? {
                    Ok(n) => n,
                    Err(u) => return Ok(Err(u)),
                }
            };
        }
        let parity = |base: Vec<Nnf>| -> Nnf {
            let mut cnfs = vec![];
            for i in (0..=base.len()).step_by(2) {
                for neg in combinations(base.len(), i) {
                    let clause = base
                        .iter()
                        .enumerate()
                        .map(|(j, s)| {
                            if neg.contains(&j) {
                                s.clone().negate()
                            } else {
                                s.clone()
                            }
                        })
                        .collect();
                    cnfs.push(Nnf::Or(clause));
                }
            }
            Nnf::And(cnfs)
        };
        Ok(Ok(match k {
            Some(Compound::Not) => nnf!(&args[0]).negate(),
            // `Or.make_args(expr)`: the `_argset` frozenset's order.
            Some(Compound::Or) => Nnf::Or(nnfs!(&self.lattice_argset(e, &args))),
            Some(Compound::And) => Nnf::And(nnfs!(&self.lattice_argset(e, &args))),
            Some(Compound::Nand) => Nnf::And(nnfs!(&args)).negate(),
            Some(Compound::Nor) => Nnf::Or(nnfs!(&args)).negate(),
            Some(Compound::Xor) => parity(nnfs!(&args)),
            Some(Compound::Xnor) => parity(nnfs!(&args)).negate(),
            Some(Compound::Implies) => {
                let l = nnf!(&args[0]);
                let r = nnf!(&args[1]);
                Nnf::Or(vec![l.negate(), r])
            }
            Some(Compound::Equivalent) => {
                let mut cnfs = vec![];
                for (i, a) in args.iter().enumerate() {
                    let b = args.get(i + 1).unwrap_or(&args[0]);
                    let a = nnf!(a);
                    let b = nnf!(b);
                    cnfs.push(Nnf::Or(vec![a.negate(), b]));
                }
                Nnf::And(cnfs)
            }
            Some(Compound::ITE) => {
                let l = nnf!(&args[0]);
                let m = nnf!(&args[1]);
                let r = nnf!(&args[2]);
                Nnf::And(vec![
                    Nnf::Or(vec![l.clone().negate(), m]),
                    Nnf::Or(vec![l, r]),
                ])
            }
            _ => {
                // The composite predicates (`Q.real` is `Q.negative |
                // Q.zero | Q.positive`), applied or not; `Or` sorts the
                // decomposition's arguments as SymPy's `rcall` does.
                let applied = as_applied(e).map(|(p, a)| (p.clone(), Some(a.to_vec())));
                let target = applied.or_else(|| as_predicate(e).map(|_| (e.clone(), None)));
                if let Some((p, a)) = target {
                    if let Some(PredRef::Builtin(b)) = as_predicate(&p) {
                        if let Some(parts) = composite(b) {
                            let leaves = parts
                                .iter()
                                .map(|&q| match &a {
                                    Some(a) => self.q(q, a),
                                    None => self.predicate(q),
                                })
                                .collect();
                            let or = self.and_or(false, leaves)?;
                            return self.replay_nnf(&or);
                        }
                    }
                }
                match literal(e) {
                    Ok(l) => l,
                    Err(u) => return Ok(Err(u)),
                }
            }
        }))
    }
}
