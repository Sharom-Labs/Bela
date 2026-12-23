//! Relationals and Boolean logic: SymPy's `Eq`, `Ne`, `<`, `<=`, `>`,
//! `>=` and `And`, `Or`, `Not`, `Xor`, `Implies`, `Equivalent`, with
//! `true` and `false`.
//!
//! Ported from SymPy 1.14 (`sympy/core/relational.py`,
//! `sympy/logic/boolalg.py` and `LatticeOp` in `sympy/core/operations.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).

mod argset;
mod by_name;
pub use by_name::logic_kind;

use super::num::Coeff;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::order::ordered;

/// `isinstance(e, Boolean)`: `true`, `false`, relationals, logic functions
/// and symbols.
pub fn is_boolean(e: &Expr) -> bool {
    match e.node() {
        Node::Special(s) => s.is_boolean(),
        Node::Compound(k, _) => k.is_boolean(),
        Node::Symbol(_) => true,
        // `sympy.codegen.cfunctions.isnan` and `isinf` are BooleanFunctions.
        Node::Func(crate::expr::Func::Isnan | crate::expr::Func::Isinf, _) => true,
        Node::Opaque(c, _) => c.has(crate::opaque::hooks::BOOLEAN),
        _ => false,
    }
}

/// `isinstance(e, Expr)`.
pub fn is_expr(e: &Expr) -> bool {
    match e.node() {
        Node::Special(s) => !s.is_boolean(),
        Node::Compound(k, _) => {
            !k.is_boolean()
                && !k.is_set()
                && !matches!(
                    k,
                    Compound::Tuple
                        | Compound::TupleArg
                        | Compound::ExprCondPair
                        | Compound::Ordinal
                        | Compound::OrdinalZero
                        | Compound::OrdinalOmega
                        | Compound::OmegaPower
                )
                && !matches!(k, Compound::Ext(h)
                    if h.has(crate::ext::flags::NOT_EXPR | crate::ext::flags::BASIC))
        }
        Node::Opaque(c, _) => c.is_expr(),
        _ => true,
    }
}

/// `type(e)` of a non-`Expr` `e` as Python prints it,
/// `<class 'sympy.sets.sets.Interval'>`.
pub(crate) fn non_expr_type_repr(e: &Expr) -> String {
    type_repr(e)
}

/// Qualified built-in type metadata for Python protocol diagnostics.
pub fn type_repr(e: &Expr) -> String {
    if let Node::Opaque(class, _) = e.node()
        && let Some(repr) = class.def().type_repr()
    {
        return repr;
    }
    let name = crate::order::class_name(e);
    let module = match e.node() {
        Node::Compound(k, _) if k.is_relational() => "sympy.core.relational",
        Node::Compound(k, _) if k.is_boolean() => "sympy.logic.boolalg",
        Node::Special(s) if s.is_boolean() => "sympy.logic.boolalg",
        Node::Compound(Compound::Tuple, _) => "sympy.core.containers",
        Node::Compound(Compound::AccumBounds, _) => "sympy.calculus.accumulationbounds",
        Node::Compound(Compound::ExprCondPair, _) => "sympy.functions.elementary.piecewise",
        Node::Compound(Compound::ConditionSet, _) => "sympy.sets.conditionset",
        Node::Compound(Compound::Ext(h), _)
            if let Some(m) = crate::ext::family(h.family).module(*h) =>
        {
            m
        }
        Node::Compound(k, _) if k.is_set() => match name {
            "Naturals"
            | "Naturals0"
            | "Integers"
            | "Rationals"
            | "Reals"
            | "Complexes"
            | "ImageSet"
            | "Range"
            | "ComplexRegion"
            | "CartesianComplexRegion"
            | "PolarComplexRegion" => "sympy.sets.fancysets",
            _ => "sympy.sets.sets",
        },
        _ => "sympy.core.basic",
    };
    format!("<class '{module}.{name}'>")
}

/// `e.binary_symbols`: the symbols used as truth values.
pub(crate) fn binary_symbols(e: &Expr) -> Vec<Expr> {
    match e.node() {
        Node::Symbol(_) => vec![e.clone()],
        Node::Compound(Compound::Equality | Compound::Unequality, a) => {
            let is_tf = |x: &Expr| matches!(x.node(), Node::Special(s) if s.is_boolean());
            if is_tf(&a[0]) || is_tf(&a[1]) {
                a.iter()
                    .filter(|x| matches!(x.node(), Node::Symbol(_)))
                    .cloned()
                    .collect()
            } else {
                vec![]
            }
        }
        Node::Compound(k, a) if k.is_boolean() && !k.is_relational() => {
            let mut out: Vec<Expr> = vec![];
            for x in a.iter() {
                if is_boolean(x) {
                    for s in binary_symbols(x) {
                        if !out.contains(&s) {
                            out.push(s);
                        }
                    }
                }
            }
            out
        }
        _ => vec![],
    }
}

fn relational(e: &Expr) -> Option<(Compound, &Expr, &Expr)> {
    match e.node() {
        Node::Compound(k, a) if k.is_relational() => Some((*k, &a[0], &a[1])),
        _ => None,
    }
}

/// The class `reversed` swaps to: `<` with `>`, `<=` with `>=`.
fn reversed_op(k: Compound) -> Compound {
    match k {
        Compound::StrictLessThan => Compound::StrictGreaterThan,
        Compound::StrictGreaterThan => Compound::StrictLessThan,
        Compound::LessThan => Compound::GreaterThan,
        Compound::GreaterThan => Compound::LessThan,
        k => k,
    }
}

/// The class `negated` gives.
fn negated_op(k: Compound) -> Compound {
    match k {
        Compound::Equality => Compound::Unequality,
        Compound::Unequality => Compound::Equality,
        Compound::StrictLessThan => Compound::GreaterThan,
        Compound::GreaterThan => Compound::StrictLessThan,
        Compound::LessThan => Compound::StrictGreaterThan,
        Compound::StrictGreaterThan => Compound::LessThan,
        k => k,
    }
}

impl Context {
    /// `S.true` or `S.false`.
    pub fn boolean(&self, b: bool) -> Expr {
        self.special(if b { Special::True } else { Special::False })
    }

    fn is_true(e: &Expr) -> bool {
        matches!(e.node(), Node::Special(Special::True))
    }

    fn is_false(e: &Expr) -> bool {
        matches!(e.node(), Node::Special(Special::False))
    }

    /// `Basic.__new__(cls, *args)` for a relational or logic class.
    pub fn logic_unevaluated(&self, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        if k.is_relational() && args.len() != 2 {
            return Err(Error::Type(format!("{} takes 2 arguments", k.name())));
        }
        Ok(self.intern(Node::Compound(k, args.into())))
    }

    /// `Eq(lhs, rhs)`, `Lt(lhs, rhs)` and the other relationals, evaluated.
    pub fn relational(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<Expr> {
        self.check_all(&[lhs.clone(), rhs.clone()])?;
        if lhs.has_units() || rhs.has_units() {
            crate::dimension::units::sum_dimension(&[lhs.clone(), rhs.clone()])?;
            // Comparing scale-bearing unit factors as bare numbers would be
            // unsound (e.g. 1 km versus 1 m). Keep a symbolic relation.
            return self.logic_unevaluated(k, vec![lhs.clone(), rhs.clone()]);
        }
        let is_set = |e: &Expr| matches!(e.node(), Node::Compound(k, _) if k.is_set());
        if matches!(k, Compound::Equality | Compound::Unequality) && (is_set(lhs) || is_set(rhs)) {
            let raw = || self.intern(Node::Compound(k, vec![lhs.clone(), rhs.clone()].into()));
            let Some(v) = self.set_is_eq(lhs, rhs)? else {
                return Ok(raw());
            };
            if k == Compound::Equality {
                return Ok(v);
            }
            // fuzzy_not(is_eq(...)): `not v`, which a Relational refuses.
            return match v.node() {
                Node::Special(Special::True) => Ok(self.boolean(false)),
                Node::Special(Special::False) => Ok(self.boolean(true)),
                Node::Compound(j, _) if j.is_relational() => Err(Error::Type(format!(
                    "cannot determine truth value of Relational: {v}"
                ))),
                _ => Ok(self.boolean(false)),
            };
        }
        if !matches!(k, Compound::Equality | Compound::Unequality) && (is_set(lhs) || is_set(rhs)) {
            return Err(Error::Type("Invalid comparison of sets".into()));
        }
        let val = match k {
            Compound::Equality => self.is_eq(lhs, rhs),
            Compound::Unequality => crate::assume::fuzzy_not(self.is_eq(lhs, rhs)),
            _ => {
                for me in [lhs, rhs] {
                    if crate::assume::facts(me).extended_real() == Some(false) {
                        return Err(Error::Type(format!("Invalid comparison of non-real {me}")));
                    }
                    if matches!(me.node(), Node::Special(Special::NaN)) {
                        return Err(Error::Type("Invalid NaN comparison".into()));
                    }
                }
                if !(is_expr(lhs) && is_expr(rhs)) {
                    return Err(Error::Type(
                        "Can only compare inequalities with Expr".into(),
                    ));
                }
                let decided = match k {
                    Compound::StrictLessThan => self.is_lt(lhs, rhs),
                    Compound::LessThan => self.is_le(lhs, rhs),
                    Compound::StrictGreaterThan => self.is_gt(lhs, rhs),
                    Compound::GreaterThan => self.is_ge(lhs, rhs),
                    _ => unreachable!("relational"),
                };
                decided.or_else(|| {
                    if ![lhs, rhs].into_iter().all(crate::assume::is_number) {
                        return None;
                    }
                    let order = crate::ext::certified_sign::compare(lhs, rhs)?;
                    Some(match k {
                        Compound::StrictLessThan | Compound::LessThan => order.is_lt(),
                        Compound::StrictGreaterThan | Compound::GreaterThan => order.is_gt(),
                        _ => unreachable!("relational"),
                    })
                })
            }
        };
        Ok(match val {
            Some(b) => self.boolean(b),
            None => self.intern(Node::Compound(k, vec![lhs.clone(), rhs.clone()].into())),
        })
    }

    fn rel_raw(&self, k: Compound, a: &Expr, b: &Expr) -> Expr {
        self.intern(Node::Compound(k, vec![a.clone(), b.clone()].into()))
    }

    /// `r.reversed`.
    pub fn rel_reversed(&self, r: &Expr) -> Option<Expr> {
        let (k, a, b) = relational(r)?;
        Some(self.rel_raw(reversed_op(k), b, a))
    }

    /// `r.weak`: `<` and `>` as `<=` and `>=` (evaluated); any other
    /// relation is its own weak version.
    pub fn relational_weak(&self, r: &Expr) -> Option<Result<Expr>> {
        let (k, a, b) = relational(r)?;
        Some(match k {
            Compound::StrictLessThan => self.relational(Compound::LessThan, a, b),
            Compound::StrictGreaterThan => self.relational(Compound::GreaterThan, a, b),
            _ => Ok(r.clone()),
        })
    }

    /// `r.strict`: `<=` and `>=` as `<` and `>` (evaluated); any other
    /// relation is its own strict version.
    pub fn relational_strict(&self, r: &Expr) -> Option<Result<Expr>> {
        let (k, a, b) = relational(r)?;
        Some(match k {
            Compound::LessThan => self.relational(Compound::StrictLessThan, a, b),
            Compound::GreaterThan => self.relational(Compound::StrictGreaterThan, a, b),
            _ => Ok(r.clone()),
        })
    }

    /// `r.reversedsign`.
    pub fn rel_reversedsign(&self, r: &Expr) -> Option<Expr> {
        let (k, a, b) = relational(r)?;
        let atom = |e: &Expr| matches!(e.node(), Node::Special(s) if s.is_boolean());
        if atom(a) || atom(b) {
            return Some(r.clone());
        }
        Some(self.rel_raw(reversed_op(k), &self.neg_(a), &self.neg_(b)))
    }

    /// `r.negated`.
    pub fn rel_negated(&self, r: &Expr) -> Option<Expr> {
        let (k, a, b) = relational(r)?;
        Some(self.rel_raw(negated_op(k), a, b))
    }

    /// `r.canonical`.
    pub fn rel_canonical(&self, r0: &Expr) -> Result<Expr> {
        let Some((k, a0, b0)) = relational(r0) else {
            return Ok(r0.clone());
        };
        let args = [a0.clone(), b0.clone()];
        let mut cargs = Vec::with_capacity(2);
        for x in &args {
            cargs.push(if relational(x).is_some() {
                self.rel_canonical(x)?
            } else {
                x.clone()
            });
        }
        let mut r = if cargs != args {
            let r = self.relational(k, &cargs[0], &cargs[1])?;
            if relational(&r).is_none() {
                return Ok(r);
            }
            r
        } else {
            r0.clone()
        };
        {
            let (_, lhs, rhs) = relational(&r).expect("relational");
            let number = |e: &Expr| crate::assume::is_number(e) && is_expr(e);
            let is_num_class = |e: &Expr| Coeff::of(e).is_some_and(|c| c.is_number_class());
            if number(rhs) {
                if is_num_class(rhs) && is_num_class(lhs) && self.is_gt(lhs, rhs) == Some(true) {
                    r = self.rel_reversed(&r).expect("relational");
                }
            } else if number(lhs) {
                r = self.rel_reversed(&r).expect("relational");
            } else {
                let mut o = cargs.clone();
                ordered(&mut o);
                if o != cargs {
                    r = self.rel_reversed(&r).expect("relational");
                }
            }
        }
        let (_, lhs, rhs) = relational(&r).expect("relational");
        let atom = |e: &Expr| matches!(e.node(), Node::Special(s) if s.is_boolean());
        if atom(lhs) || atom(rhs) {
            return Ok(r);
        }
        let cems = |e: &Expr| is_expr(e) && self.could_extract_minus_sign(e);
        if cems(lhs) {
            return Ok(self.rel_reversedsign(&r).expect("relational"));
        }
        let rhs_number = crate::assume::is_number(rhs) && is_expr(rhs);
        if !rhs_number && cems(rhs) {
            let mut pair = vec![lhs.clone(), self.neg_(rhs)];
            ordered(&mut pair);
            if pair[0] != *lhs {
                let rev = self.rel_reversed(&r).expect("relational");
                return Ok(self.rel_reversedsign(&rev).expect("relational"));
            }
        }
        Ok(r)
    }

    /// `as_Boolean(e)`.
    pub fn as_boolean(&self, e: &Expr) -> Result<Expr> {
        if e.is_one() || Self::is_true(e) {
            return Ok(self.boolean(true));
        }
        if e.is_zero() || Self::is_false(e) {
            return Ok(self.boolean(false));
        }
        if let Node::Symbol(_) = e.node() {
            return Ok(match crate::assume::facts(e).zero() {
                None => e.clone(),
                Some(z) => self.boolean(!z),
            });
        }
        if is_boolean(e) {
            return Ok(e.clone());
        }
        Err(Error::Type(format!(
            "expecting bool or Boolean, not `{e}`."
        )))
    }

    /// `And(*args)` (`is_and`) or `Or(*args)`, as `LatticeOp.__new__`.
    pub fn and_or(&self, is_and: bool, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        let (zero, identity) = (self.boolean(!is_and), self.boolean(is_and));
        let kind = if is_and { Compound::And } else { Compound::Or };
        let mut checked = Vec::with_capacity(args.len());
        for a in &args {
            checked.push(self.as_boolean(a)?);
        }
        // LatticeOp._new_args_filter, with the relational checks of
        // And._new_args_filter (after it) or Or._new_args_filter (before).
        let lattice = |seq: Vec<Expr>| -> Option<Vec<Expr>> {
            let mut out = Vec::new();
            for a in seq {
                if a == zero {
                    return None;
                }
                if a == identity {
                    continue;
                }
                match a.node() {
                    Node::Compound(k, xs) if *k == kind => out.extend(xs.iter().cloned()),
                    _ => out.push(a),
                }
            }
            Some(out)
        };
        let rel_filter = |seq: Vec<Expr>| -> Result<Option<Vec<Expr>>> {
            let mut newargs = Vec::new();
            let mut rel: Vec<Expr> = Vec::new();
            for x in seq {
                if relational(&x).is_some() {
                    let c = self.rel_canonical(&x)?;
                    if rel.contains(&c) {
                        continue;
                    }
                    let n = self
                        .rel_negated(&c)
                        .map_or(Ok(c.clone()), |n| self.rel_canonical(&n))?;
                    if rel.contains(&n) {
                        return Ok(None);
                    }
                    rel.push(c);
                }
                newargs.push(x);
            }
            Ok(Some(newargs))
        };
        let filtered = if is_and {
            match lattice(checked) {
                None => return Ok(zero),
                Some(mut v) => {
                    ordered(&mut v);
                    match rel_filter(v)? {
                        None => return Ok(self.boolean(false)),
                        Some(v) => v,
                    }
                }
            }
        } else {
            match rel_filter(checked)? {
                None => return Ok(self.boolean(true)),
                Some(v) => match lattice(v) {
                    None => return Ok(zero),
                    Some(v) => v,
                },
            }
        };
        // frozenset
        let mut set: Vec<Expr> = Vec::new();
        for a in filtered {
            if !set.contains(&a) {
                set.push(a);
            }
        }
        match set.len() {
            0 => Ok(identity),
            1 => Ok(set.pop().expect("one")),
            _ => {
                let traversal = self.boolean_frozenset_order(&set, false);
                // `ordered(self._argset)`: ties keep the set's order.
                set.clone_from(&traversal);
                ordered(&mut set);
                let e = self.intern(Node::Compound(kind, set.into()));
                e.set_boolean_argset(&traversal);
                Ok(e)
            }
        }
    }

    /// `Not(arg)`.
    pub fn not(&self, arg: &Expr) -> Result<Expr> {
        self.check_all(std::slice::from_ref(arg))?;
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            return Ok(self.boolean(c.is_zero()));
        }
        if Self::is_true(arg) || Self::is_false(arg) {
            return Ok(self.boolean(Self::is_false(arg)));
        }
        if let Node::Compound(Compound::Not, a) = arg.node() {
            return Ok(a[0].clone());
        }
        if let Some(n) = self.rel_negated(arg) {
            return Ok(n);
        }
        Ok(self.intern(Node::Compound(Compound::Not, vec![arg.clone()].into())))
    }

    /// `arg in (True, False)` for a sympified argument, or a Number.
    fn truth(e: &Expr) -> Option<bool> {
        if Self::is_true(e) {
            return Some(true);
        }
        if Self::is_false(e) {
            return Some(false);
        }
        Coeff::of(e)
            .filter(Coeff::is_number_class)
            .map(|c| !c.is_zero())
    }

    /// `(r, r.canonical, r.negated.canonical)` for the relationals in `set`.
    fn rel_triples(&self, set: &[Expr]) -> Result<Vec<(Expr, Expr, Expr)>> {
        let mut out = Vec::new();
        for r in set {
            if relational(r).is_some() {
                let c = self.rel_canonical(r)?;
                let n = self.rel_negated(r).expect("relational");
                out.push((r.clone(), c, self.rel_canonical(&n)?));
            }
        }
        Ok(out)
    }

    /// `Xor(*args)`.
    pub fn xor(&self, args: Vec<Expr>) -> Result<Expr> {
        self.xor_opt(args, true)
    }

    /// `Xor(*args, remove_true=remove_true)`: without `remove_true`, a
    /// `true` argument stays instead of making the result `~Xor(...)`.
    pub fn xor_opt(&self, args: Vec<Expr>, remove_true: bool) -> Result<Expr> {
        self.check_all(&args)?;
        let t = self.boolean(true);
        let mut argset: Vec<Expr> = Vec::new();
        let toggle = |set: &mut Vec<Expr>, a: Expr| match set.iter().position(|x| *x == a) {
            Some(i) => {
                set.remove(i);
            }
            None => set.push(a),
        };
        for arg in args {
            let arg = match Self::truth(&arg) {
                Some(true) => t.clone(),
                Some(false) => continue,
                None => arg,
            };
            if let Node::Compound(Compound::Xor, xs) = arg.node() {
                for a in xs.iter() {
                    toggle(&mut argset, a.clone());
                }
            } else {
                toggle(&mut argset, arg);
            }
        }
        let rel = self.rel_triples(&argset)?;
        let mut odd = false;
        let mut remove = Vec::new();
        for i in 0..rel.len() {
            let (r, c, nc) = &rel[i];
            for (rj, cj, _) in &rel[i + 1..] {
                if cj == nc {
                    odd = !odd;
                    remove.push((r.clone(), rj.clone()));
                    break;
                } else if cj == c {
                    remove.push((r.clone(), rj.clone()));
                    break;
                }
            }
        }
        if odd {
            toggle(&mut argset, t.clone());
        }
        for (a, b) in remove {
            argset.retain(|x| *x != a);
            argset.retain(|x| *x != b);
        }
        match argset.len() {
            0 => Ok(self.boolean(false)),
            1 => Ok(argset.pop().expect("one")),
            _ if remove_true && argset.contains(&t) => {
                argset.retain(|x| *x != t);
                let inner = self.xor(argset)?;
                self.not(&inner)
            }
            _ => {
                let traversal = self.boolean_frozenset_order(&argset, true);
                // `ordered(self._argset)`: ties keep the set's order.
                argset.clone_from(&traversal);
                ordered(&mut argset);
                let e = self.intern(Node::Compound(Compound::Xor, argset.into()));
                e.set_boolean_argset(&traversal);
                Ok(e)
            }
        }
    }

    /// `Implies(a, b)`.
    pub fn implies(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.check_all(&[a.clone(), b.clone()])?;
        let norm = |x: &Expr| match Coeff::of(x).filter(Coeff::is_number_class) {
            Some(c) => self.boolean(!c.is_zero()),
            None if x.is_one() => self.boolean(true),
            None => x.clone(),
        };
        let (na, nb) = (norm(a), norm(b));
        if Self::truth(&na).is_some() || Self::truth(&nb).is_some() {
            let not_a = self.not(&na)?;
            return self.and_or(false, vec![not_a, nb]);
        }
        if na == nb {
            return Ok(self.boolean(true));
        }
        if relational(&na).is_some() && relational(&nb).is_some() {
            let (ca, cb) = (self.rel_canonical(&na)?, self.rel_canonical(&nb)?);
            if ca == cb {
                return Ok(self.boolean(true));
            }
            let nca = self.rel_canonical(&self.rel_negated(&na).expect("relational"))?;
            if nca == cb {
                return Ok(nb);
            }
        }
        Ok(self.intern(Node::Compound(
            Compound::Implies,
            vec![a.clone(), b.clone()].into(),
        )))
    }

    /// `Equivalent(*args)`.
    pub fn equivalent(&self, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        let (t, f) = (self.boolean(true), self.boolean(false));
        let mut argset: Vec<Expr> = Vec::new();
        let add = |set: &mut Vec<Expr>, a: Expr| {
            if !set.contains(&a) {
                set.push(a);
            }
        };
        for x in &args {
            match Self::truth(x) {
                Some(v) => add(&mut argset, self.boolean(v)),
                None => add(&mut argset, x.clone()),
            }
        }
        let rel = self.rel_triples(&argset)?;
        let mut remove = Vec::new();
        for i in 0..rel.len() {
            let (r, c, nc) = &rel[i];
            for (rj, cj, _) in &rel[i + 1..] {
                if cj == nc {
                    return Ok(f);
                } else if cj == c {
                    remove.push((r.clone(), rj.clone()));
                    break;
                }
            }
        }
        for (a, b) in remove {
            argset.retain(|x| *x != a && *x != b);
            add(&mut argset, t.clone());
        }
        if argset.len() <= 1 {
            return Ok(t);
        }
        if argset.contains(&t) {
            argset.retain(|x| *x != t);
            return self.and_or(true, argset);
        }
        if argset.contains(&f) {
            argset.retain(|x| *x != f);
            let mut nots = Vec::with_capacity(argset.len());
            for a in &argset {
                nots.push(self.not(a)?);
            }
            return self.and_or(true, nots);
        }
        let traversal = self.boolean_frozenset_order(&argset, true);
        // `ordered(self._argset)`: ties keep the set's order.
        argset.clone_from(&traversal);
        ordered(&mut argset);
        let e = self.intern(Node::Compound(Compound::Equivalent, argset.into()));
        e.set_boolean_argset(&traversal);
        Ok(e)
    }

    /// `ITE(a, b, c)` (`ITE.__new__` and `ITE.eval`).
    pub fn ite(&self, a: &Expr, b: &Expr, c: &Expr) -> Result<Expr> {
        self.check_all(&[a.clone(), b.clone(), c.clone()])?;
        let (mut a, b, c) = if matches!(
            a.node(),
            Node::Compound(Compound::Equality | Compound::Unequality, _)
        ) {
            // An Eq/Ne of a binary symbol and true/false is the symbol (or
            // its negation).
            let (b, c) = (self.as_boolean(b)?, self.as_boolean(c)?);
            let mut bin = binary_symbols(&b);
            for s in binary_symbols(&c) {
                if !bin.contains(&s) {
                    bin.push(s);
                }
            }
            let args = a.args();
            let mut rest: Vec<Expr> = vec![];
            for x in args.iter() {
                if !bin.contains(x) && !rest.contains(x) {
                    rest.push(x.clone());
                }
            }
            let n_rest = rest.len();
            let mut aa = a.clone();
            if n_rest == 1 {
                let (l, r) = (&args[0], &args[1]);
                aa = if Self::is_true(l) {
                    r.clone()
                } else if Self::is_true(r) {
                    l.clone()
                } else if Self::is_false(l) {
                    self.not(r)?
                } else if Self::is_false(r) {
                    self.not(l)?
                } else {
                    self.boolean(false)
                };
                if matches!(a.node(), Node::Compound(Compound::Unequality, _)) {
                    aa = self.not(&aa)?;
                }
            }
            (aa, b, c)
        } else {
            (
                self.as_boolean(a)?,
                self.as_boolean(b)?,
                self.as_boolean(c)?,
            )
        };
        // ITE.eval
        if let Node::Compound(k @ (Compound::Equality | Compound::Unequality), xs) = a.node() {
            let (l, r) = (xs[0].clone(), xs[1].clone());
            let mut changed = true;
            let mut na = if Self::is_true(&l) || Self::is_true(&r) {
                if Self::is_true(&r) { l } else { r }
            } else if Self::is_false(&l) || Self::is_false(&r) {
                if Self::is_false(&r) {
                    self.not(&l)?
                } else {
                    self.not(&r)?
                }
            } else {
                changed = false;
                a.clone()
            };
            if changed && *k == Compound::Unequality {
                na = self.not(&na)?;
            }
            a = na;
        }
        if Self::is_true(&a) {
            return Ok(b);
        }
        if Self::is_false(&a) {
            return Ok(c);
        }
        if b == c {
            return Ok(b);
        }
        if Self::is_true(&b) && Self::is_false(&c) {
            return Ok(a);
        }
        if Self::is_false(&b) && Self::is_true(&c) {
            return self.not(&a);
        }
        Ok(self.intern(Node::Compound(Compound::ITE, vec![a, b, c].into())))
    }

    /// Build a relational or logic node of kind `k`, evaluating.
    pub fn logic_rebuild_pub(&self, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        self.logic_rebuild(k, args)
    }

    /// Rebuild a relational or logic node with new arguments, evaluating.
    pub fn logic_rebuild(&self, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        match k {
            k if k.is_relational() => self.relational(k, &args[0], &args[1]),
            Compound::And => self.and_or(true, args),
            Compound::Or => self.and_or(false, args),
            Compound::Not => self.not(&args[0]),
            Compound::Xor => self.xor(args),
            Compound::Implies => self.implies(&args[0], &args[1]),
            Compound::Equivalent => self.equivalent(args),
            Compound::ITE => self.ite(&args[0], &args[1], &args[2]),
            Compound::Nand => self.not(&self.and_or(true, args)?),
            Compound::Nor => self.not(&self.and_or(false, args)?),
            Compound::Xnor => self.not(&self.xor(args)?),
            Compound::Predicate(_) | Compound::UndefinedPredicate | Compound::AppliedPredicate => {
                Ok(self.intern(Node::Compound(k, args.into())))
            }
            _ => unreachable!("logic kind"),
        }
    }
}
