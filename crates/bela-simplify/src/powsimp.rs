//! `powsimp`, `powdenest` and `_denest_pow` from
//! `sympy/simplify/powsimp.py` (with `measure=count_ops`; no polar
//! numbers).
#[allow(unused_imports)]
use crate::prelude::*;

mod negated_bases;

use num_integer::Integer as _;

use crate::assume::facts;
use crate::build::expand::Hints;
use crate::build::polar::is_polar;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::order::{ordered, sympy_args};

pub use crate::build::power_options::Combine;

fn is_exp(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Exp, _))
}

fn is_pow_or_exp(e: &Expr) -> bool {
    matches!(e.node(), Node::Pow(_)) || is_exp(e)
}

fn int_of(e: &Expr) -> Option<Integer> {
    match e.as_number() {
        Some(Number::Integer(i)) => Some(i.clone()),
        _ => None,
    }
}

thread_local! {
    /// `powsimp` of each subexpression, by `(deep, combine, force)`:
    /// `simplify` runs it over the same subtrees again and again.
    static POWSIMP: crate::build::memo::Memo<(bool, Combine, bool), Expr> = Default::default();
}

/// Empty the `powsimp` memo.
pub(super) fn clear_memo() {
    crate::build::memo::clear(&POWSIMP);
}

/// A key of `common_b`: `(base, q)`.
type BKey = (Expr, Integer);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PowsimpContext {
    /// `powsimp(expr, deep, combine, force)`.
    fn powsimp_run(&self, e: &Expr, deep: bool, combine: Combine, force: bool) -> Expr;
    /// `powdenest(eq)` (`force=False`, `polar=False`): `powsimp`, then
    /// `_denest_pow` on each power, outermost first.
    fn powdenest_run(&self, e: &Expr) -> Expr;
    /// `powdenest(eq, force, polar)`: with `force`, on `posify(eq)` after
    /// denesting the powers of powers whose base may be positive; with
    /// `polar`, on `polarify(eq)` (its symbols polar dummies), unpolarified
    /// after.
    fn powdenest_opts_run(&self, e: &Expr, force: bool, polar: bool) -> crate::Result<Expr>;
}

impl PowsimpContext for crate::Context {
    fn powsimp_run(&self, e: &Expr, deep: bool, combine: Combine, force: bool) -> Expr {
        let y = self.dummy(Some("y"), &[], Some(0x5f79)).expect("a Dummy");
        self.powsimp_(e, deep, combine, force, &y)
    }
    fn powdenest_run(&self, e: &Expr) -> Expr {
        let new = self.powsimp(e, false, Combine::All, false);
        self.xreplace_transform(&new, &|m| is_pow_or_exp(m), &|m| self.denest_pow(m))
    }
    fn powdenest_opts_run(&self, e: &Expr, force: bool, polar: bool) -> crate::Result<Expr> {
        self.check(e)?;
        if force {
            return self.powdenest_force_polar(e, polar);
        }
        if polar {
            return self.powdenest_polar(e);
        }
        Ok(self.powdenest(e))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PowsimpContextInternal {
    fn ins<K: PartialEq + Clone, V>(m: &mut [(K, V)], k: &K) -> Option<usize>;
    /// `powsimp` with SymPy's `_y` Dummy (always the one [`powsimp`]
    /// makes, so the memo key leaves it out).
    ///
    /// [`powsimp`]: Self::powsimp
    fn powsimp_(&self, e: &Expr, deep: bool, combine: Combine, force: bool, y: &Expr) -> Expr;
    fn powsimp_uncached(
        &self,
        e: &Expr,
        deep: bool,
        combine: Combine,
        force: bool,
        y: &Expr,
    ) -> Expr;
    /// `multiplicity(p, n)` for positive rationals (SymPy's rational rule).
    fn multiplicity_rational(&self, p: &Expr, n: &Expr) -> i64;
    /// `bkey(b, e)`: `((b**s, c.q), c.p)` for `e = c*s`.
    fn bkey(&self, b: &Expr, e: Option<&Expr>) -> (BKey, Expr);
    /// `b**e` with Python's operator: bounds as the exponent evaluate
    /// (`AccumBounds.__rpow__`, `2**AccumBounds(-3, 1)` is
    /// `AccumBounds(1/8, 2)`).
    fn bkey_pow(&self, b: &Expr, e: &Expr) -> Expr;
    fn powsimp_exp(&self, expr: &Expr, deep: bool, combine: Combine, force: bool, y: &Expr)
    -> Expr;
    /// `update(b)` inside `powsimp`.
    fn powsimp_update(&self, b: &BKey, common_b: &mut Vec<(BKey, Expr)>, bases: &mut Vec<BKey>);
    fn powsimp_base(&self, expr: &Expr, deep: bool, force: bool, y: &Expr) -> Expr;
    /// `_denest_pow(eq)`.
    fn denest_pow(&self, eq: &Expr) -> Expr;
    /// `gcd(a, b)` of two numbers (`Number.gcd`).
    fn number_gcd(&self, a: &Expr, b: &Expr) -> Expr;
    /// `powdenest(eq, polar=True)`: `eq, rep = polarify(eq)`, then
    /// `unpolarify(powdenest(unpolarify(eq, exponents_only=True)), rep)`.
    fn powdenest_polar_run(&self, e: &Expr) -> crate::Result<Expr>;
}

impl PowsimpContextInternal for crate::Context {
    fn ins<K: PartialEq + Clone, V>(m: &mut [(K, V)], k: &K) -> Option<usize> {
        m.iter().position(|(kk, _)| kk == k)
    }
    fn powsimp_(&self, e: &Expr, deep: bool, combine: Combine, force: bool, y: &Expr) -> Expr {
        if e.args().is_empty() {
            return e.clone();
        }
        crate::recursion::nested_or(
            || e.clone(),
            || {
                crate::build::memo::memoized(
                    &POWSIMP,
                    16384,
                    self,
                    e,
                    (deep, combine, force),
                    || self.powsimp_uncached(e, deep, combine, force, y),
                )
            },
        )
    }
    fn powsimp_uncached(
        &self,
        e: &Expr,
        deep: bool,
        combine: Combine,
        force: bool,
        y: &Expr,
    ) -> Expr {
        let rec = |a: &Expr, c: Combine, d: bool| self.powsimp_(a, d, c, force, y);
        let mut expr = e.clone();
        let is_mul = matches!(expr.node(), Node::Mul(_));
        // A `MatMul` is a `Mul` (`is_Mul`): its scalar factors simplify.
        let is_matmul = crate::ext::operations::is_mul(&expr);
        if deep
            || matches!(expr.node(), Node::Add(_))
            || (is_mul || is_matmul) && !sympy_args(&expr).contains(y)
        {
            let new: Vec<Expr> = sympy_args(&expr)
                .iter()
                .map(|w| rec(w, combine, deep))
                .collect();
            expr = self.rebuild_or_defer(expr.node(), new);
        }
        if is_matmul {
            return expr;
        }
        if matches!(expr.node(), Node::Pow(_)) {
            let m = self.mul_(vec![expr.clone(), y.clone()]);
            return self.div_(&rec(&m, combine, false), y);
        }
        if !matches!(expr.node(), Node::Mul(_)) {
            return expr;
        }
        match combine {
            Combine::Exp | Combine::All => self.powsimp_exp(&expr, deep, combine, force, y),
            Combine::Base => self.powsimp_base(&expr, deep, force, y),
        }
    }
    fn multiplicity_rational(&self, p: &Expr, n: &Expr) -> i64 {
        let (Some(p), Some(n)) = (p.as_number(), n.as_number()) else {
            return 0;
        };
        let (Some(p), Some(n)) = (p.to_big_rational(), n.to_big_rational()) else {
            return 0;
        };
        let mi = |a: &num_bigint::BigInt, b: &num_bigint::BigInt| -> i64 {
            if *a < num_bigint::BigInt::from(2) || num_traits::Zero::is_zero(b) {
                return 0;
            }
            bela_ntheory::multiplicity(a, b)
                .ok()
                .flatten()
                .map_or(0, |m| m as i64)
        };
        let one = num_bigint::BigInt::from(1);
        if p.is_integer() && n.is_integer() {
            return mi(p.numer(), n.numer());
        }
        if *p.denom() == one {
            if *n.numer() == one {
                return -mi(p.numer(), n.denom());
            }
            return mi(p.numer(), n.numer()) - mi(p.numer(), n.denom());
        }
        if *p.numer() == one {
            return mi(p.denom(), n.denom());
        }
        let like = mi(p.numer(), n.numer()).min(mi(p.denom(), n.denom()));
        let cross = mi(p.denom(), n.numer()).min(mi(p.numer(), n.denom()));
        like - cross
    }
    fn bkey(&self, b: &Expr, e: Option<&Expr>) -> (BKey, Expr) {
        let Some(e) = e else {
            let (b2, e2) = self.as_base_exp(b);
            return self.bkey(&b2, Some(&e2));
        };
        match e.as_number() {
            Some(Number::Integer(_)) => return ((b.clone(), Integer::ONE), e.clone()),
            Some(Number::Rational(q)) => {
                return (
                    (b.clone(), q.denom().clone()),
                    self.number(Number::Integer(q.numer().clone())),
                );
            }
            _ => {}
        }
        let (c, m) = self.as_coeff_mul_rational(e);
        if !c.is_one() {
            let (cp, cq) = match c.as_number() {
                Some(Number::Rational(q)) => (q.numer().clone(), q.denom().clone()),
                Some(Number::Integer(i)) => (i.clone(), Integer::ONE),
                _ => unreachable!("a rational coefficient"),
            };
            if facts(&m).integer() == Some(true) {
                return (
                    (b.clone(), cq),
                    self.mul_(vec![m, self.number(Number::Integer(cp))]),
                );
            }
            return ((self.bkey_pow(b, &m), cq), self.number(Number::Integer(cp)));
        }
        ((self.bkey_pow(b, e), Integer::ONE), self.one())
    }
    fn bkey_pow(&self, b: &Expr, e: &Expr) -> Expr {
        if crate::calculus::accumbounds::is_accum(e) {
            if let Ok(p) = self.py_pow(b, e) {
                return p;
            }
        }
        self.pow_(b, e)
    }
    fn powsimp_exp(
        &self,
        expr: &Expr,
        deep: bool,
        combine: Combine,
        force: bool,
        y: &Expr,
    ) -> Expr {
        let rec = |a: &Expr| self.powsimp_(a, deep, combine, force, y);
        let mut c_powers: Vec<(Expr, Vec<Expr>)> = vec![];
        let mut nc_part: Vec<Expr> = vec![];
        let mut coeff = self.one();
        for term0 in sympy_args(expr) {
            if matches!(
                term0.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            ) {
                coeff = self.mul_(vec![coeff, term0]);
                continue;
            }
            let term = if matches!(term0.node(), Node::Pow(_)) {
                self.denest_pow(&term0)
            } else {
                term0
            };
            if !crate::assume::commutes(&term) {
                // Adjacent noncommutative powers of one base combine when
                // their exponents commute.
                if let Some(last) = nc_part.last_mut() {
                    let (b1, e1) = self.as_base_exp(last);
                    let (b2, e2) = self.as_base_exp(&term);
                    if b1 == b2 && crate::assume::commutes(&e1) && crate::assume::commutes(&e2) {
                        *last = self.pow_(&b1, &self.add_(vec![e1, e2]));
                        continue;
                    }
                }
                nc_part.push(term);
                continue;
            }
            let (mut b, mut e) = self.as_base_exp(&term);
            if deep {
                b = rec(&b);
                e = rec(&e);
            }
            if is_pow_or_exp(&b) {
                b = self.pow_(&b, &e);
                e = self.one();
            }
            match Self::ins(&mut c_powers, &b) {
                Some(i) => c_powers[i].1.push(e),
                None => c_powers.push((b, vec![e])),
            }
        }
        // `for b, e in ordered(iter(c_powers.items()))`
        let mut keys: Vec<Expr> = c_powers
            .iter()
            .map(|(b, es)| self.tuple_(vec![b.clone(), self.tuple_(es.clone())]))
            .collect();
        ordered(&mut keys);
        let mut summed: Vec<(Expr, Expr)> = c_powers
            .iter()
            .map(|(b, _)| (b.clone(), self.zero()))
            .collect();
        for k in keys {
            let b = k.args()[0].clone();
            let i = Self::ins(&mut c_powers, &b).unwrap();
            let mut es = c_powers[i].1.clone();
            let rational_b = matches!(
                b.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            );
            if !b.is_zero()
                && rational_b
                && !es.iter().all(|ei| ei.as_number().is_some())
                && !coeff.is_one()
                && b.as_number() != Some(&Number::int(-1))
                && !b.is_one()
            {
                let ab = self.func_(Func::Abs, vec![b.clone()]);
                let ac = self.func_(Func::Abs, vec![coeff.clone()]);
                let m = self.multiplicity_rational(&ab, &ac);
                if m != 0 {
                    es.push(self.int(m));
                    coeff = self.div_(&coeff, &self.pow_(&b, &self.int(m)));
                }
            }
            summed[i].1 = self.add_(es);
        }
        let mut c_powers = summed;
        if !coeff.is_one() {
            match Self::ins(&mut c_powers, &coeff) {
                Some(i) => c_powers[i].1 = self.add_(vec![c_powers[i].1.clone(), self.one()]),
                None => c_powers.push((coeff.clone(), self.one())),
            }
        }
        // Positive bases and their inverses.
        let be = c_powers.clone();
        let mut skip: Vec<Expr> = vec![];
        for (b, e) in &be {
            if skip.contains(b) {
                continue;
            }
            if facts(b).positive() == Some(true) || is_polar(b) {
                let binv = self.div_(&self.one(), b);
                // `equal_valued(b, 1)`: exactly 1, not 1 after rounding to
                // a double.
                if let Some(n @ Number::Float(_)) = b.as_number() {
                    if n.cmp_value(&Number::one()) == std::cmp::Ordering::Equal {
                        let i = Self::ins(&mut c_powers, b).unwrap();
                        c_powers[i].1 = self.one();
                        continue;
                    }
                }
                if *b != binv && Self::ins(&mut c_powers, &binv).is_some() {
                    if self.as_numer_denom(b).0.is_one() {
                        if let Some(i) = Self::ins(&mut c_powers, b) {
                            c_powers.remove(i);
                        }
                        let j = Self::ins(&mut c_powers, &binv).unwrap();
                        c_powers[j].1 = self.sub_(&c_powers[j].1, e);
                    } else {
                        skip.push(binv.clone());
                        let j = Self::ins(&mut c_powers, &binv).unwrap();
                        let e2 = c_powers.remove(j).1;
                        let i = Self::ins(&mut c_powers, b).unwrap();
                        c_powers[i].1 = self.sub_(&c_powers[i].1, &e2);
                    }
                }
            }
        }
        negated_bases::combine(self, &mut c_powers);
        let c_powers: Vec<(Expr, Expr)> =
            c_powers.into_iter().filter(|(_, e)| !e.is_zero()).collect();
        // Radicals: common_b keyed by (base, q).
        let mut common_b: Vec<(BKey, Expr)> = vec![];
        let mut bases: Vec<BKey> = vec![];
        for (b, e) in &c_powers {
            let (k, e) = self.bkey(b, Some(e));
            match Self::ins(&mut common_b, &k) {
                Some(i) => common_b[i].1 = self.add_(vec![common_b[i].1.clone(), e]),
                None => common_b.push((k.clone(), e)),
            }
            if !k.1.is_one() && matches!(k.0.node(), Node::Mul(_)) {
                bases.push(k);
            }
        }
        bases.sort_by_cached_key(|(b, q)| {
            crate::order::sort_key(
                &self.tuple_(vec![b.clone(), self.number(Number::Integer(q.clone()))]),
            )
        });
        bases.sort_by_key(|(b, _)| std::cmp::Reverse(self.count_ops(b)));
        let ratq = |x: &Expr| -> Integer { self.bkey(x, None).0.1 };
        let mut done: Vec<(Expr, Expr)> = vec![];
        for base in bases.clone() {
            if Self::ins(&mut common_b, &base).is_none() {
                continue;
            }
            let (mut b, exponent) = base.clone();
            let mut last = false;
            let mut qlcm = Integer::ONE;
            loop {
                let bstart = b.clone();
                let qstart = qlcm.clone();
                let mut bb: Vec<BKey> = vec![];
                let mut ee: Vec<(Expr, Expr)> = vec![];
                for bi in self.make_mul_args(&b) {
                    let (bib, bie) = self.bkey(&bi, None);
                    let cur = Self::ins(&mut common_b, &bib).map(|i| common_b[i].1.clone());
                    match cur {
                        Some(c) if self.is_lt(&c, &bie) != Some(true) => {
                            ee.push((bie, c));
                            bb.push(bib);
                        }
                        _ => {
                            ee.clear();
                            bb.clear();
                            break;
                        }
                    }
                }
                if !ee.is_empty() {
                    let fdiv = |a: &Expr, b: &Expr| -> Expr {
                        match (int_of(a), int_of(b)) {
                            (Some(x), Some(y)) => {
                                self.number(Number::Integer(x.div_mod_floor(&y).0))
                            }
                            _ => self.func_(Func::Floor, vec![self.div_(a, b)]),
                        }
                    };
                    let mut min1 = fdiv(&ee[0].1, &ee[0].0);
                    let mut ok = true;
                    for (bie, c) in &ee[1..] {
                        let rat = fdiv(c, bie);
                        if self.is_lt(&rat, &self.one()) == Some(true) {
                            ok = false;
                            break;
                        }
                        if self.is_lt(&rat, &min1) == Some(true) {
                            min1 = rat;
                        }
                    }
                    if ok {
                        for (i, bib) in bb.iter().enumerate() {
                            let j = Self::ins(&mut common_b, bib).unwrap();
                            let sub = self.mul_(vec![min1.clone(), ee[i].0.clone()]);
                            common_b[j].1 = self.sub_(&common_b[j].1, &sub);
                            self.powsimp_update(bib, &mut common_b, &mut bases);
                        }
                        if let Some(j) = Self::ins(&mut common_b, &base) {
                            let add = self.mul_(vec![
                                min1,
                                self.number(Number::Integer(qstart.clone())),
                                self.number(Number::Integer(exponent.clone())),
                            ]);
                            common_b[j].1 = self.add_(vec![common_b[j].1.clone(), add]);
                        }
                    }
                }
                if last || common_b.len() == 1 || common_b.iter().all(|(k, _)| k.1.is_one()) {
                    break;
                }
                let qs: Vec<Integer> = self.make_mul_args(&bstart).iter().map(ratq).collect();
                let mut l = Integer::ONE;
                for q in &qs {
                    l = Integer::from_big(l.to_big().lcm(&q.to_big()));
                }
                qlcm = l;
                if qlcm.is_one() {
                    break;
                }
                b = self.pow_(&bstart, &self.number(Number::Integer(qlcm.clone())));
                qlcm = qlcm.mul(&qstart);
                if self.make_mul_args(&b).iter().all(|bi| ratq(bi).is_one()) {
                    last = true;
                }
            }
            let (b, q) = base.clone();
            if let Some(j) = Self::ins(&mut common_b, &base) {
                let v = common_b.remove(j).1;
                let r = self.rat(Integer::ONE, q);
                done.push((b, self.mul_(vec![v, r])));
            }
        }
        let mut c_powers = done;
        for ((b, q), e) in common_b {
            let b = if is_pow_or_exp(&b) && !q.is_one() && {
                let x = self.as_base_exp(&b).1;
                !matches!(
                    x.as_number(),
                    Some(Number::Integer(_) | Number::Rational(_))
                )
            } {
                let (bb, be) = self.as_base_exp(&b);
                self.pow_(&bb, &self.div_(&be, &self.number(Number::Integer(q))))
            } else {
                self.pow_(&b, &self.rat(Integer::ONE, q))
            };
            c_powers.push((b, e));
        }
        let newexpr = self.mul_(c_powers.iter().map(|(b, e)| self.pow_(b, e)).collect());
        let nc = self.mul_(nc_part);
        if combine == Combine::Exp {
            return self.mul_(vec![newexpr, nc]);
        }
        let a = self.powsimp_(&nc, deep, Combine::Base, force, y);
        let b = self.powsimp_(&newexpr, deep, Combine::Base, force, y);
        self.mul_(vec![a, b])
    }
    fn powsimp_update(&self, b: &BKey, common_b: &mut Vec<(BKey, Expr)>, bases: &mut Vec<BKey>) {
        let Some(i) = Self::ins(common_b, b) else {
            return;
        };
        let q = self.number(Number::Integer(b.1.clone()));
        let v = common_b[i].1.clone();
        let (newe, r) = match (int_of(&v), int_of(&q)) {
            (Some(x), Some(y)) => {
                let (d, m) = x.div_mod_floor(&y);
                (self.number(Number::Integer(d)), m)
            }
            _ => return,
        };
        if !r.is_zero() {
            return;
        }
        common_b.remove(i);
        if !newe.is_zero() {
            for m in self.make_mul_args(&self.pow_(&b.0, &newe)) {
                let (k, e) = self.bkey(&m, None);
                match Self::ins(common_b, &k) {
                    Some(j) => common_b[j].1 = self.add_(vec![common_b[j].1.clone(), e]),
                    None => common_b.push((k.clone(), self.add_(vec![self.zero(), e]))),
                }
                if !k.1.is_one() {
                    bases.push(k);
                }
            }
        }
    }
    fn powsimp_base(&self, expr: &Expr, deep: bool, force: bool, y: &Expr) -> Expr {
        let rec = |a: &Expr| self.powsimp_(a, deep, Combine::Base, force, y);
        let (cterms, nc_part): (Vec<Expr>, Vec<Expr>) = sympy_args(expr)
            .into_iter()
            .partition(crate::assume::commutes);
        let mut c_powers: Vec<(Expr, Expr)> = cterms.iter().map(|t| self.as_base_exp(t)).collect();
        for cp in c_powers.iter_mut() {
            let (b, e) = (cp.0.clone(), cp.1.clone());
            let (n, d) = self.as_numer_denom(&b);
            let nonneg =
                facts(&n).nonnegative() == Some(true) && facts(&d).nonnegative() == Some(true);
            if !(nonneg || facts(&e).integer() == Some(true) || force || is_polar(&b)) {
                continue;
            }
            let (c, t) = self.as_coeff_mul_rational(&e);
            if !c.is_one() && !t.is_one() {
                *cp = (self.pow_(&b, &c.expr(self)), t);
            }
        }
        let mut c_exp: Vec<(Expr, Vec<Expr>)> = vec![];
        for (b0, e0) in c_powers {
            let (mut b, mut e) = (b0, e0);
            if deep {
                e = rec(&e);
            }
            if matches!(e.node(), Node::Add(_))
                && (facts(&b).positive() == Some(true) || facts(&e).integer() == Some(true))
            {
                e = self.factor_terms(&e, false, false, true);
                if self.coeff_isneg(&e) {
                    e = self.neg_(&e);
                    b = self.div_(&self.one(), &b);
                }
            }
            match Self::ins(&mut c_exp, &e) {
                Some(i) => c_exp[i].1.push(b),
                None => c_exp.push((e, vec![b])),
            }
        }
        let mut c_powers: Vec<(Expr, Vec<Expr>)> = vec![];
        let add_cp =
            |c_powers: &mut Vec<(Expr, Vec<Expr>)>, b: Expr, e: Expr| match Self::ins(c_powers, &b)
            {
                Some(i) => c_powers[i].1.push(e),
                None => c_powers.push((b, vec![e])),
            };
        for (e, bases) in c_exp {
            let new_base = if bases.len() == 1 {
                bases[0].clone()
            } else if facts(&e).integer() == Some(true) || force {
                self.mul_(bases.clone())
            } else {
                let (mut unk, mut nonneg, mut neg) = (vec![], vec![], vec![]);
                for bi in bases {
                    if facts(&bi).negative() == Some(true) {
                        neg.push(bi);
                    } else if facts(&bi).nonnegative() == Some(true) {
                        nonneg.push(bi);
                    } else if is_polar(&bi) {
                        // polar can be treated like non-negative
                        nonneg.push(bi);
                    } else {
                        unk.push(bi);
                    }
                }
                if unk.len() == 1 && neg.is_empty() || neg.len() == 1 && unk.is_empty() {
                    nonneg.append(&mut unk);
                    nonneg.append(&mut neg);
                } else if !neg.is_empty() {
                    let israt = matches!(
                        e.as_number(),
                        Some(Number::Integer(_) | Number::Rational(_))
                    ) || {
                        let (p, d) = self.as_numer_denom(&e);
                        facts(&p).integer() == Some(true) && facts(&d).integer() == Some(true)
                    };
                    if israt {
                        let k = neg.len();
                        neg = neg.iter().map(|w| self.neg_(w)).collect();
                        unk.extend(std::iter::repeat_n(self.int(-1), k));
                    } else {
                        unk.append(&mut neg);
                    }
                }
                for b in unk {
                    add_cp(&mut c_powers, b, e.clone());
                }
                nonneg.extend(neg);
                let mut nb = self.mul_(nonneg);
                fn terms(e: &Expr) -> usize {
                    match e.node() {
                        Node::Add(_) => sympy_args(e).iter().map(terms).sum(),
                        Node::Mul(_) => sympy_args(e).iter().map(terms).product(),
                        _ => 1,
                    }
                }
                let xnew = self.expand_with(
                    &nb,
                    &Hints {
                        deep: false,
                        power_base: false,
                        power_exp: false,
                        mul: true,
                        log: false,
                        multinomial: false,
                        basic: false,
                        complex: false,
                        trig: false,
                        force: false,
                        factor: false,
                    },
                );
                if self.make_add_args(&xnew).len() < terms(&nb) {
                    nb = self.factor_terms(&xnew, false, false, true);
                }
                nb
            };
            add_cp(&mut c_powers, new_base, e);
        }
        let c_part: Vec<Expr> = c_powers
            .iter()
            .flat_map(|(b, es)| es.iter().map(|ei| self.pow_(b, ei)).collect::<Vec<_>>())
            .chain(nc_part)
            .collect();
        self.mul_(c_part)
    }
    fn denest_pow(&self, eq: &Expr) -> Expr {
        let mut eq = eq.clone();
        let (mut b, mut e) = self.as_base_exp(&eq);
        if matches!(b.node(), Node::Pow(_)) || is_exp(&b) && !e.is_one() {
            if let Some(new) = self.eval_power(&b, &e) {
                eq = new;
                (b, e) = self.as_base_exp(&eq);
            }
        }
        if matches!(b.node(), Node::Special(Special::E)) && matches!(e.node(), Node::Mul(_)) {
            let (mut logs, mut other) = (vec![], vec![]);
            for ei in sympy_args(&e) {
                if self
                    .make_add_args(&ei)
                    .iter()
                    .any(|ai| matches!(ai.node(), Node::Func(Func::Log, _)))
                {
                    logs.push(ei);
                } else {
                    other.push(ei);
                }
            }
            let logs = self.logcombine(&self.mul_(logs), false);
            let other = self.mul_(other);
            // `exp(logs)**other` takes the principal logarithm of
            // `exp(logs)`, which is `logs` only in the principal strip.
            if !(matches!(logs.node(), Node::Func(Func::Log, _))
                || facts(&logs).extended_real() == Some(true)
                || facts(&other).integer() == Some(true))
            {
                return eq;
            }
            return self.pow_(&self.func_(Func::Exp, vec![logs]), &other);
        }
        let (_, be) = self.as_base_exp(&b);
        let rational_nonint = matches!(b.as_number(), Some(Number::Rational(_)));
        if be.is_one()
            && !(matches!(b.node(), Node::Mul(_))
                || rational_nonint
                || facts(&b).positive() == Some(true))
        {
            return eq;
        }
        // handle polar numbers specially
        let (mut polars, mut nonpolars) = (vec![], vec![]);
        for bb in self.make_mul_args(&b) {
            if is_polar(&bb) {
                polars.push(self.as_base_exp(&bb));
            } else {
                nonpolars.push(bb);
            }
        }
        if !polars.is_empty() {
            let rest = self.powdenest(&self.pow_(&self.mul_(nonpolars), &e));
            if polars.len() == 1 && !matches!(polars[0].0.node(), Node::Mul(_)) {
                let (pb, pe) = &polars[0];
                let p = self.pow_(pb, &self.mul_(vec![pe.clone(), e.clone()]));
                return self.mul_(vec![p, rest]);
            }
            let mut factors: Vec<Expr> = polars
                .iter()
                .map(|(bb, ee)| {
                    self.powdenest(&self.pow_(bb, &self.mul_(vec![ee.clone(), e.clone()])))
                })
                .collect();
            factors.push(rest);
            return self.mul_(factors);
        }
        if let Some(Number::Integer(_)) = b.as_number() {
            let logb = self.expand_log_only(&self.func_(Func::Log, vec![b.clone()]));
            if let Node::Mul(_) = logb.node() {
                let la = sympy_args(&logb);
                let (c, lg) = (la[0].clone(), la[1].clone());
                e = self.mul_(vec![e, c]);
                let base = lg.args()[0].clone();
                return self.pow_(&base, &e);
            }
        }
        if !matches!(b.node(), Node::Mul(_))
            || self.make_mul_args(&b).iter().any(|s| s.args().is_empty())
        {
            return eq;
        }
        let nc_gcd = |aa: &Expr, bb: &Expr| -> Expr {
            let (ac, ar) = self.as_coeff_mul(aa);
            let (bc, br) = self.as_coeff_mul(bb);
            let g = self.number_gcd(&ac.expr(self), &bc.expr(self));
            let c = self.as_numer_denom(&g).0;
            let af = self.make_mul_args(&ar);
            let bf = self.make_mul_args(&br);
            let common: Vec<Expr> = af.iter().filter(|x| bf.contains(x)).cloned().collect();
            self.keep_coeff(&c, &self.mul_(common))
        };
        let mut glogb = self.expand_log_only(&self.func_(Func::Log, vec![b.clone()]));
        if let Node::Add(_) = glogb.node() {
            let args = sympy_args(&glogb);
            let mut g = args[0].clone();
            for a in &args[1..] {
                g = nc_gcd(&g, a);
            }
            if !g.is_one() {
                let (cg, rg) = self.as_coeff_mul(&g);
                let parts: Vec<Expr> = args.iter().map(|a| self.div_(a, &g)).collect();
                glogb = self.keep_coeff(&cg.expr(self), &self.mul_(vec![rg, self.add_(parts)]));
            }
        }
        if matches!(glogb.node(), Node::Func(Func::Log, _)) || !matches!(glogb.node(), Node::Mul(_))
        {
            // `glogb.args[0]`: an atom (log(b) expanded to a number, say)
            // has no arguments.
            let Some(a0) = glogb.args().first().cloned() else {
                crate::build::defer_error(crate::Error::Index("tuple index out of range".into()));
                return eq;
            };
            if is_pow_or_exp(&a0) {
                let d = self.denest_pow(&a0);
                let (db, de) = self.as_base_exp(&d);
                let ade = self.func_(Func::Abs, vec![de.clone()]);
                if self.is_lt(&ade, &self.one()) == Some(true) {
                    return self.pow_(&db, &self.mul_(vec![de, e]));
                }
            }
            return eq;
        }
        let (mut add, mut other) = (vec![], vec![]);
        for a in sympy_args(&glogb) {
            if matches!(a.node(), Node::Add(_)) {
                add.push(a);
            } else {
                other.push(a);
            }
        }
        let inner = self.func_(Func::Exp, vec![self.logcombine(&self.mul_(add), false)]);
        self.pow_(&inner, &self.mul_(vec![e, self.mul_(other)]))
    }
    fn number_gcd(&self, a: &Expr, b: &Expr) -> Expr {
        match (
            a.as_number().and_then(|n| n.to_big_rational()),
            b.as_number().and_then(|n| n.to_big_rational()),
        ) {
            (Some(x), Some(y)) => {
                let n = x.numer().gcd(y.numer());
                let d = x.denom().lcm(y.denom());
                self.number(Number::from_big_rational(num_rational::BigRational::new(
                    n, d,
                )))
            }
            _ => self.one(),
        }
    }
    fn powdenest_polar_run(&self, e: &Expr) -> crate::Result<Expr> {
        let (eq, rep) = self.polarify_subs(e)?;
        let inner = self.powdenest(&self.unpolarify_with(&eq, true));
        let back = self.subs_dict(&inner, &rep)?;
        Ok(self.unpolarify_with(&back, false))
    }
}
