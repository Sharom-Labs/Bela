//! An integrand as a rational function of monomials, with radicals.
//!
//! The parameters are generators of the field of constants, so what is proved
//! holds for algebraically independent ones. The logarithms of constants
//! (`log(c)`) are generators too. They are independent of the parameters and of
//! each other by Ax's theorem (J. Ax, "On Schanuel's conjectures", 1971),
//! because they are the ones of different primes. Of numbers, only one
//! generator is accepted: the logarithm of a prime number, or `pi`. An
//! exponential of a constant (`exp(a)`, `a**m`, `sin(a)`) ends the proof, as its
//! relations to other constants aren't known.
use std::collections::{BTreeMap, BTreeSet};

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use super::decide::has_any;
use super::exponent::{Exponent, integer_basis, rational_part};
use super::field::{El, R, Refusal, has};
use super::graded::{Graded, Prime, Roots};
use super::linear::constant_relations;
use super::tower::{Kind, Monomial, Tower};
use crate::assume::facts;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::traverse::{has as contains, post_order};

/// The largest number of generators.
const VARIABLES: usize = 24;

/// What a function needs before its value is known.
struct Wanted {
    atom: Expr,
    exponents: Vec<Exponent>,
}

pub(super) struct Builder<'a> {
    pub(super) c: &'a Context,
    pub(super) x: Expr,
    pub(super) tower: Tower,
    pub(super) primes: Vec<Prime>,
    /// The values of the generators of the ring.
    pub(super) values: Vec<Expr>,
    parameters: ExprMap<usize>,
    atoms: ExprMap<Graded>,
    /// The exponents of the exponentials, by generator.
    exponents: BTreeMap<usize, Exponent>,
    /// The logarithms of constant primes, by prime.
    constant_logs: BTreeMap<usize, usize>,
    /// The logarithms that are monomials: the coefficients of the primes.
    logs: Vec<(usize, BTreeMap<usize, El>)>,
    root_of_pi: Option<usize>,
    /// The constant primes below a root, and the base of the root.
    branches: BTreeMap<usize, Expr>,
    /// A function that solves no algebraic differential equation.
    pub(super) hypertranscendental: Option<usize>,
}

fn rational_of(e: &Expr) -> Option<BigRational> {
    e.as_number().filter(|n| n.is_exact())?.to_big_rational()
}

/// Whether the exponent makes a power a function of its own.
fn is_atom(e: &Expr) -> bool {
    match e.node() {
        Node::Func(..) | Node::Special(Special::E) => true,
        Node::Pow([_, n]) => rational_of(n).is_none(),
        _ => false,
    }
}

impl<'a> Builder<'a> {
    pub(super) fn new(c: &'a Context, x: &Expr) -> R<Builder<'a>> {
        let mut tower = Tower::new();
        let var = tower.add_variable("x")?;
        let one = tower.one();
        tower.monomials.push(Monomial {
            var,
            kind: Kind::Primitive,
            eta: one,
            elementary: true,
        });
        Ok(Builder {
            c,
            x: x.clone(),
            tower,
            primes: vec![],
            values: vec![x.clone()],
            parameters: ExprMap::default(),
            atoms: ExprMap::default(),
            exponents: BTreeMap::new(),
            constant_logs: BTreeMap::new(),
            logs: vec![],
            root_of_pi: None,
            branches: BTreeMap::new(),
            hypertranscendental: None,
        })
    }

    fn add_variable(&mut self, name: &str, value: Expr) -> R<usize> {
        if self.values.len() >= VARIABLES {
            return Err("there are too many functions and parameters");
        }
        let v = self.tower.add_variable(name)?;
        self.values.push(value);
        Ok(v)
    }

    fn var(&self, v: usize) -> El {
        El::var(&self.tower.ring, v)
    }

    fn lift(&self, e: &El) -> R<El> {
        e.lift(&self.tower.ring)
    }

    /// `f` in the tower that is built for it.
    pub(super) fn build(&mut self, f: &Expr) -> R<Graded> {
        let mut symbols: Vec<Expr> = self.c.free_symbols(f).into_iter().collect();
        symbols.sort_by_cached_key(crate::order::sort_key);
        let integer = |s: &Expr| {
            let known = facts(s);
            known.integer() == Some(true)
                || known.rational() == Some(true)
                || known.algebraic() == Some(true)
                || known.zero() == Some(true)
                || !crate::assume::commutes(s)
                || known.finite() == Some(false)
        };
        if symbols.iter().any(integer) {
            return Err("a symbol stands for special numbers only");
        }
        symbols.retain(|s| *s != self.x);
        for s in symbols {
            let v = self.add_variable("a", s.clone())?;
            self.parameters.insert(s, v);
        }
        let mut wanted: Vec<Expr> = vec![];
        self.collect(f, &mut wanted)?;
        loop {
            let open: Vec<Expr> = wanted
                .iter()
                .filter(|a| !self.atoms.contains_key(*a))
                .cloned()
                .collect();
            if open.is_empty() {
                break;
            }
            let ready: Vec<Expr> = open.into_iter().filter(|a| self.is_ready(a)).collect();
            if ready.is_empty() {
                return Err("a function can't be written in a tower");
            }
            self.add_functions(&ready)?;
        }
        // Before the constants are counted: `pi` can be outside of all functions.
        let value = self.resolve(f)?;
        let constants = usize::from(self.root_of_pi.is_some())
            + self
                .constant_logs
                .keys()
                .filter(|&&p| self.primes[p].poly.is_ground())
                .count();
        if constants > 1 {
            return Err("it isn't known whether numbers are independent");
        }
        // Another branch adds a multiple of `2*pi*I` to a logarithm.
        if self.root_of_pi.is_some() && !self.constant_logs.is_empty() {
            return Err("it isn't known whether numbers are independent");
        }
        Ok(value)
    }

    /// The functions in `e` and in what is needed for them.
    fn collect(&self, e: &Expr, wanted: &mut Vec<Expr>) -> R<()> {
        for a in post_order(std::slice::from_ref(e)) {
            if !is_atom(&a) || wanted.contains(&a) {
                continue;
            }
            for need in self.needs(&a)? {
                if !wanted.contains(&need) && need != a {
                    self.collect(&need, wanted)?;
                }
            }
            if !wanted.contains(&a) {
                wanted.push(a);
            }
        }
        Ok(())
    }

    /// The expressions whose values the function `a` needs.
    fn needs(&self, a: &Expr) -> R<Vec<Expr>> {
        let mut r = vec![];
        match a.node() {
            Node::Special(_) => {}
            Node::Func(Func::Log, args) if args.len() == 1 => self.log_needs(&args[0], &mut r),
            Node::Func(Func::Expint | Func::Uppergamma | Func::Lowergamma, args)
                if args.len() == 2 =>
            {
                r.push(args[0].clone());
                r.push(args[1].clone());
                self.log_needs(&args[1], &mut r);
            }
            Node::Func(Func::LogIntegral, args) => {
                r.push(args[0].clone());
                r.push(self.log_of(&args[0])?);
            }
            Node::Func(_, args) => r.extend(args.iter().cloned()),
            Node::Pow([b, n]) => {
                r.push(n.clone());
                if contains(n, &self.x) {
                    r.push(self.log_of(b)?);
                } else {
                    self.log_needs(b, &mut r);
                }
            }
            _ => return Err("an expression isn't a function"),
        }
        Ok(r)
    }

    fn log_of(&self, e: &Expr) -> R<Expr> {
        let l = self.c.func_(Func::Log, vec![e.clone()]);
        if crate::build::take_pending_error().is_some() {
            return Err("a logarithm has no value");
        }
        Ok(l)
    }

    fn log_needs(&self, e: &Expr, r: &mut Vec<Expr>) {
        match e.node() {
            Node::Mul(args) => args.iter().for_each(|a| self.log_needs(a, r)),
            Node::Func(Func::Exp, a) => r.push(a[0].clone()),
            Node::Pow([b, n]) if !contains(n, &self.x) => {
                r.push(n.clone());
                self.log_needs(b, r);
            }
            _ => r.push(e.clone()),
        }
    }

    fn is_ready(&self, a: &Expr) -> bool {
        let Ok(needs) = self.needs(a) else {
            return false;
        };
        post_order(&needs)
            .iter()
            .all(|e| !is_atom(e) || self.atoms.contains_key(e))
    }

    /// The value of an expression whose functions are known.
    fn resolve(&mut self, e: &Expr) -> R<Graded> {
        let ring = self.tower.ring.clone();
        if is_atom(e) {
            let value = self.atoms.get(e).ok_or("a function has no value yet")?;
            return value.lift(&ring);
        }
        if let Some(q) = rational_of(e) {
            return Ok(Graded::of(self.tower.rational(&q)?));
        }
        match e.node() {
            Node::Special(Special::ImaginaryUnit) => Ok(Graded::of(self.imaginary()?)),
            Node::Special(Special::Pi) => {
                let v = self.root_of_pi()?;
                Ok(Graded::of(self.var(v).pow(2)?))
            }
            Node::Symbol(_) if *e == self.x => Ok(Graded::of(self.var(0))),
            Node::Symbol(_) => {
                let v = *self.parameters.get(e).ok_or("a symbol is unknown")?;
                Ok(Graded::of(self.var(v)))
            }
            Node::Add(args) => {
                let mut r = Graded::of(El::zero(&ring));
                for a in args.iter() {
                    r = self.resolve(a)?.add(&r.lift(&self.tower.ring)?)?;
                }
                Ok(r)
            }
            Node::Mul(args) => {
                let mut r = Graded::of(El::one(&ring));
                for a in args.iter() {
                    let a = self.resolve(a)?;
                    r = a.mul(&r.lift(&self.tower.ring)?, &self.primes)?;
                }
                Ok(r)
            }
            Node::Pow([b, n]) => {
                let n = rational_of(n).ok_or("an exponent isn't rational")?;
                let value = self.resolve(b)?;
                if !n.is_integer() {
                    self.check_branches(b, &value)?;
                }
                self.power(&value, &n)
            }
            _ => Err("a part of the integrand isn't supported"),
        }
    }

    /// The same without radicals, as the argument of a function.
    fn argument(&mut self, e: &Expr) -> R<El> {
        let g = self.resolve(e)?;
        let e = g.plain(&self.tower.zero())?;
        if self.hypertranscendental.is_some_and(|v| e.has(v)) {
            return Err("a special function is inside of another function");
        }
        Ok(e)
    }

    fn imaginary(&self) -> R<El> {
        El::number(&self.tower.ring, BigRational::zero(), BigRational::one())
    }

    fn root_of_pi(&mut self) -> R<usize> {
        if let Some(v) = self.root_of_pi {
            return Ok(v);
        }
        let pi = self.c.special(Special::Pi);
        let half = self.c.div_(&self.c.one(), &self.c.int(2));
        let v = self.add_variable("p", self.c.pow_(&pi, &half))?;
        self.root_of_pi = Some(v);
        Ok(v)
    }

    /// The prime with the polynomial `p`. A new one takes over `unit`.
    fn prime(&mut self, p: &bela_polys::rings::SPoly, unit: &mut El) -> R<usize> {
        for (i, q) in self.primes.iter().enumerate() {
            if super::field::lifted(&q.poly, &self.tower.ring)? == *p {
                return Ok(i);
            }
        }
        // An exponential has a logarithm of its own, without a factor.
        let own = self
            .exponents
            .keys()
            .any(|&v| El::poly(p.clone()) == Ok(self.var(v)));
        let taken = if own {
            self.tower.one()
        } else {
            std::mem::replace(unit, self.tower.one())
        };
        self.primes.push(Prime {
            poly: p.clone(),
            unit: taken,
        });
        Ok(self.primes.len() - 1)
    }

    /// `e` as powers of primes. Nothing else is left of it.
    fn primes_of(&mut self, e: &El) -> R<Vec<(usize, i64)>> {
        if e.is_zero() {
            return Err("a power or logarithm of zero");
        }
        let (n, d) = (self.tower.factor(e.numer())?, self.tower.factor(e.denom())?);
        let ground = |c| El::poly(bela_polys::rings::SPoly::ground(&self.tower.ring, c));
        let mut unit = ground(n.unit)?.div(&ground(d.unit)?)?;
        let mut all: Vec<(bela_polys::rings::SPoly, i64)> = vec![];
        all.extend(n.powers.into_iter().map(|(p, k)| (p, k as i64)));
        all.extend(d.powers.into_iter().map(|(p, k)| (p, -(k as i64))));
        // First the simple ones with a monomial: one of them can take the unit.
        let vars = self.tower.variables();
        all.sort_by_key(|(p, k)| (k.abs(), !has_any(p, &vars)));
        let mut found = vec![];
        for (p, k) in all {
            // The logarithm of `u*p` for the unit `u` is as good as the one of
            // `p`, and needs no other one for `u`.
            let mut own = match k {
                1 => unit.clone(),
                -1 => unit.inverse()?,
                _ => self.tower.one(),
            };
            let before = own.clone();
            let i = self.prime(&p, &mut own)?;
            if k.abs() == 1 && own != before {
                unit = self.tower.one();
            }
            found.push((i, k));
        }
        // What the primes have taken over for themselves.
        let mut product = self.tower.one();
        for (i, k) in &found {
            product = product.mul(&self.primes[*i].value(&self.tower.ring)?.pow(*k)?)?;
        }
        let unit = e
            .div(&product)?
            .as_rational()
            .ok_or("a power or logarithm of a complex number")?;
        for (n, k) in number_primes(&unit)? {
            let p = bela_polys::rings::SPoly::ground(
                &self.tower.ring,
                bela_polys::domain::Coef::GRat(Box::new((n.into(), BigRational::zero()))),
            );
            let mut one = self.tower.one();
            let i = self.prime(&p, &mut one)?;
            found.push((i, k));
        }
        Ok(found)
    }

    /// Whether the roots of `b`, with the value `value`, have the same
    /// relations to other roots for all values of the parameters. In
    /// `sqrt(a**2) + a` and in `sqrt(a*b) + sqrt(a)*sqrt(b)` they depend on the
    /// signs: for some, the sum is zero. So each constant factor may be in one
    /// base alone, and only once.
    fn check_branches(&mut self, b: &Expr, value: &Graded) -> R<()> {
        const REFUSED: Refusal = "roots of parameters may have several branches";
        for (roots, e) in &value.0 {
            let roots = roots.iter().map(|(p, _)| (*p, 2));
            let all: Vec<(usize, i64)> = roots.chain(self.primes_of(e)?).collect();
            for (p, k) in all {
                if !self.is_constant_prime(p) || self.primes[p].poly.is_ground() {
                    continue;
                }
                let base = self.branches.entry(p).or_insert_with(|| b.clone());
                if k.abs() != 1 || base != b {
                    return Err(REFUSED);
                }
            }
        }
        Ok(())
    }

    /// `b**n` for a rational number `n`.
    fn power(&mut self, b: &Graded, n: &BigRational) -> R<Graded> {
        if n.is_integer() {
            let n = n.to_integer().to_i64().ok_or("an exponent is too large")?;
            return b.pow(n, &self.primes);
        }
        let mut terms = b.0.iter();
        let (Some((roots, e)), None) = (terms.next(), terms.next()) else {
            return Err("a radical is inside of another function");
        };
        let mut powers: BTreeMap<usize, BigRational> =
            roots.iter().map(|(p, k)| (*p, k * n)).collect();
        for (p, k) in self.primes_of(e)? {
            *powers.entry(p).or_insert_with(BigRational::zero) +=
                n * BigRational::from(BigInt::from(k));
        }
        self.product(powers)
    }

    /// The product of rational powers of primes.
    fn product(&self, powers: BTreeMap<usize, BigRational>) -> R<Graded> {
        let mut e = self.tower.one();
        let mut roots: Roots = vec![];
        for (p, n) in powers {
            let whole = n.floor();
            let k = whole
                .to_integer()
                .to_i64()
                .ok_or("an exponent is too large")?;
            e = e.mul(&self.primes[p].value(&self.tower.ring)?.pow(k)?)?;
            let rest = n - whole;
            if rest.is_zero() {
                continue;
            }
            if self.primes[p].poly.is_ground() && *rest.denom() != BigInt::from(2) {
                return Err("a root of a number isn't supported");
            }
            roots.push((p, rest));
        }
        Ok(Graded::term(roots, e))
    }

    /// The logarithm of `e` for a branch on which the logarithm of a product
    /// is the sum of the ones of its factors.
    fn logarithm(&mut self, e: &Expr) -> R<Exponent> {
        match e.node() {
            Node::Mul(args) => {
                let mut r = Exponent::zero(&self.tower.ring);
                for a in args.iter() {
                    let l = self.logarithm(a)?;
                    r = r.lift(&self.tower.ring)?;
                    r.add(&l)?;
                }
                return Ok(r);
            }
            Node::Func(Func::Exp, a) => return Ok(Exponent::of(self.argument(&a[0])?)),
            Node::Pow([b, n]) => {
                let n_value = self.argument(n)?;
                if contains(n, &self.x) {
                    let l = self.log_of(b)?;
                    return Ok(Exponent::of(self.argument(&l)?.mul(&n_value)?));
                }
                let l = self.logarithm(b)?;
                return l.scale(&self.lift(&n_value)?);
            }
            _ => {}
        }
        let g = self.resolve(e)?;
        let mut terms = g.0.iter();
        let (Some((roots, e)), None) = (terms.next(), terms.next()) else {
            return Err("a radical is inside of another function");
        };
        if self.hypertranscendental.is_some_and(|v| e.has(v)) {
            return Err("a special function is inside of another function");
        }
        let mut powers: Vec<(usize, BigRational)> = roots.clone();
        for (p, k) in self.primes_of(e)? {
            powers.push((p, BigRational::from(BigInt::from(k))));
        }
        let mut r = Exponent::zero(&self.tower.ring);
        for (p, k) in powers {
            let k = self.tower.rational(&k)?;
            let own = self.exponents.iter().find(|(v, _)| {
                El::poly(self.primes[p].poly.clone()).and_then(|q| q.lift(&self.tower.ring))
                    == Ok(self.var(**v))
            });
            match own {
                Some((_, exponent)) => r.add(&exponent.lift(&self.tower.ring)?.scale(&k)?)?,
                None => r.add_log(p, &k)?,
            }
        }
        Ok(r)
    }

    /// Whether the prime is free of monomials.
    fn is_constant_prime(&self, p: usize) -> bool {
        !has_any(&self.primes[p].poly, &self.tower.variables())
    }

    /// The logarithms in the plain part with constant coefficients among the
    /// ones of primes, and the rational powers of primes on their own.
    fn normal(&self, e: &Exponent) -> R<(Exponent, BTreeMap<usize, BigRational>)> {
        let mut e = e.lift(&self.tower.ring)?;
        let constant = self
            .constant_logs
            .iter()
            .map(|(p, v)| (*v, BTreeMap::from([(*p, self.tower.one())])));
        let logs: Vec<(usize, BTreeMap<usize, El>)> =
            constant.chain(self.logs.iter().cloned()).collect();
        let all: Vec<usize> = logs.iter().map(|(v, _)| *v).collect();
        for (v, primes) in &logs {
            if e.plain.numer().degree_in(*v) != Some(1) || has(e.plain.denom(), *v) {
                continue;
            }
            let k = El::quotient(e.plain.numer().coeff_wrt(*v, 1), e.plain.denom().clone())?;
            if !self.tower.is_constant(&k) || all.iter().any(|&l| k.has(l)) {
                continue;
            }
            e.plain = e.plain.sub(&k.mul(&self.var(*v))?)?;
            for (p, c) in primes {
                e.add_log(*p, &self.lift(c)?.mul(&k)?)?;
            }
        }
        let mut powers = BTreeMap::new();
        for (p, c) in e.logs.clone() {
            let q = rational_part(&c);
            if !q.is_zero() {
                e.add_log(p, &self.tower.rational(&q)?.neg())?;
                powers.insert(p, q);
            }
        }
        Ok((e, powers))
    }

    fn exponent_value(&self, e: &Exponent) -> R<Expr> {
        let mut factors = vec![self.c.func_(Func::Exp, vec![self.expr(&e.plain)?])];
        for (p, k) in &e.logs {
            let base = self.expr(&self.primes[*p].value(&self.tower.ring)?)?;
            factors.push(self.c.pow_(&base, &self.expr(k)?));
        }
        Ok(self.c.mul_(factors))
    }

    /// The exponentials of `exponents`, new ones as few as possible.
    fn exponentials(&mut self, exponents: &[Exponent]) -> R<Vec<Graded>> {
        let normal = exponents
            .iter()
            .map(|e| self.normal(e))
            .collect::<R<Vec<_>>>()?;
        let plain: Vec<Exponent> = normal.iter().map(|(e, _)| e.clone()).collect();
        let vars = self.tower.variables();
        let (basis, coefficients) = integer_basis(
            &plain,
            &vars,
            |p| self.is_constant_prime(p),
            &self.tower.ring,
        )?;
        let mut generators = vec![];
        for e in basis {
            let e = e.lift(&self.tower.ring)?;
            let constant = self.tower.is_constant(&e.plain)
                && e.logs.keys().all(|&p| self.is_constant_prime(p));
            if e.logs.values().any(|k| !self.tower.is_constant(k)) {
                return Err("an exponent of a power isn't constant");
            }
            if constant {
                // It can have a relation to another constant, such as `a**m` to
                // `exp(m*log(a))`, that nothing later would find.
                return Err("a constant is an exponential");
            }
            let value = self.exponent_value(&e)?;
            let v = self.add_variable("e", value)?;
            let e = e.lift(&self.tower.ring)?;
            let mut eta = self.tower.derivative(&e.plain)?;
            for (p, k) in &e.logs {
                let p = super::field::lifted(&self.primes[*p].poly, &self.tower.ring)?;
                eta = eta.add(&self.tower.dlog(&p)?.mul(k)?)?;
            }
            self.tower.add_monomial(Monomial {
                var: v,
                kind: Kind::Exponential,
                eta,
                elementary: true,
            })?;
            self.exponents.insert(v, e);
            generators.push(v);
        }
        let mut found = vec![];
        for (ks, (_, powers)) in coefficients.iter().zip(normal) {
            let mut r = self.tower.one();
            for (v, k) in generators.iter().zip(ks) {
                r = r.mul(&self.var(*v).pow(*k)?)?;
            }
            let product = self.product(powers)?;
            found.push(product.mul(&Graded::of(r), &self.primes)?);
        }
        Ok(found)
    }

    fn add_functions(&mut self, ready: &[Expr]) -> R<()> {
        // The exponentials first, all together.
        let mut wanted = vec![];
        for a in ready {
            let exponents = self.exponents_for(a)?;
            wanted.push(Wanted {
                atom: a.clone(),
                exponents,
            });
        }
        let all: Vec<Exponent> = wanted
            .iter()
            .flat_map(|w| w.exponents.iter().cloned())
            .collect();
        let mut values = self.exponentials(&all)?.into_iter();
        for w in wanted {
            let mine: Vec<Graded> = values.by_ref().take(w.exponents.len()).collect();
            let value = self.function(&w.atom, &mine)?;
            self.atoms.insert(w.atom, value);
        }
        Ok(())
    }

    /// The exponents of the exponentials that the function needs.
    fn exponents_for(&mut self, a: &Expr) -> R<Vec<Exponent>> {
        let i = self.imaginary()?;
        let (f, args) = match a.node() {
            Node::Special(Special::E) => return Ok(vec![Exponent::of(self.tower.one())]),
            Node::Pow(_) => return Ok(vec![self.logarithm(a)?]),
            Node::Func(f, args) => (*f, args),
            _ => return Err("an expression isn't a function"),
        };
        Ok(match (f, &args[..]) {
            (Func::Exp, [u]) => vec![Exponent::of(self.argument(u)?)],
            (Func::Sin | Func::Cos | Func::Sec | Func::Csc | Func::Si | Func::Ci, [u]) => {
                vec![Exponent::of(self.argument(u)?.mul(&self.lift(&i)?)?)]
            }
            (Func::Sinh | Func::Cosh | Func::Sech | Func::Csch, [u])
            | (Func::Shi | Func::Chi | Func::Ei, [u]) => {
                vec![Exponent::of(self.argument(u)?)]
            }
            (Func::Tan | Func::Cot, [u]) => {
                let two = self.tower.int(2)?;
                vec![Exponent::of(
                    self.argument(u)?.mul(&self.lift(&i)?)?.mul(&two)?,
                )]
            }
            (Func::Tanh | Func::Coth, [u]) => {
                let two = self.tower.int(2)?;
                vec![Exponent::of(self.argument(u)?.mul(&two)?)]
            }
            (Func::Erf | Func::Erfc, [u]) => vec![Exponent::of(self.argument(u)?.pow(2)?.neg())],
            (Func::Erfi, [u]) => vec![Exponent::of(self.argument(u)?.pow(2)?)],
            // `-u` and `s*log(u)` of the integrand `u**(s - 1)*exp(-u)`.
            (Func::Expint | Func::Uppergamma | Func::Lowergamma, [s, u]) => {
                if contains(s, &self.x) {
                    return Err("an order isn't constant");
                }
                let e = Exponent::of(self.argument(u)?.neg());
                let l = self.logarithm(u)?;
                let s = self.argument(s)?;
                let s = if f == Func::Expint {
                    self.tower.one().sub(&s)?
                } else {
                    s
                };
                vec![e, l.scale(&s)?]
            }
            _ => vec![],
        })
    }

    /// The value of the function `a`, given its exponentials.
    fn function(&mut self, a: &Expr, e: &[Graded]) -> R<Graded> {
        let (f, args) = match a.node() {
            Node::Special(Special::E) | Node::Pow(_) => return Ok(e[0].clone()),
            Node::Func(f, args) => (*f, args.clone()),
            _ => return Err("an expression isn't a function"),
        };
        if let [s, u] = &args[..] {
            return match f {
                Func::Expint | Func::Uppergamma | Func::Lowergamma => self.gamma(f, s, u, a, e),
                Func::Zeta => {
                    let order = rational_of(s).filter(BigRational::is_integer);
                    if order.is_none_or(|n| n < BigRational::from(BigInt::from(2))) {
                        return Err("a function isn't supported");
                    }
                    self.hypertranscendental(a, u)
                }
                Func::Polygamma if rational_of(s).is_some_and(|n| n.is_integer()) => {
                    self.hypertranscendental(a, u)
                }
                _ => Err("a function isn't supported"),
            };
        }
        let [u] = &args[..] else {
            return Err("a function isn't supported");
        };
        // `z` and `1/z` for the exponential `z`.
        let pair = |b: &Builder| -> R<(Graded, Graded)> {
            let z = e[0].lift(&b.tower.ring)?;
            let inverse = z.inverse(&b.primes)?;
            Ok((z, inverse))
        };
        let number = |b: &Builder, n: i64| -> R<Graded> { Ok(Graded::of(b.tower.int(n)?)) };
        let times_i = |b: &Builder, g: &Graded, n: i64| -> R<Graded> {
            let k = b.imaginary()?.mul(&b.tower.int(n)?)?;
            g.mul(&Graded::of(k), &b.primes)
        };
        let two = self.tower.rational(&BigRational::new(1.into(), 2.into()))?;
        let half = |b: &Builder, g: &Graded| -> R<Graded> {
            g.mul(&Graded::of(two.lift(&b.tower.ring)?), &b.primes)
        };
        let minus = |b: &Builder, g: &Graded| g.mul(&number(b, -1)?, &b.primes);
        match f {
            Func::Exp => Ok(e[0].clone()),
            Func::Cos | Func::Cosh | Func::Sec | Func::Sech => {
                let (z, w) = pair(self)?;
                let r = half(self, &z.add(&w)?)?;
                if matches!(f, Func::Sec | Func::Sech) {
                    return r.inverse(&self.primes);
                }
                Ok(r)
            }
            Func::Sin | Func::Sinh | Func::Csc | Func::Csch => {
                let (z, w) = pair(self)?;
                let mut r = half(self, &z.add(&minus(self, &w)?)?)?;
                if matches!(f, Func::Sin | Func::Csc) {
                    r = times_i(self, &r, -1)?;
                }
                if matches!(f, Func::Csc | Func::Csch) {
                    return r.inverse(&self.primes);
                }
                Ok(r)
            }
            Func::Tan | Func::Tanh | Func::Cot | Func::Coth => {
                let z = e[0].lift(&self.tower.ring)?;
                let n = z.add(&number(self, -1)?)?;
                let d = z.add(&number(self, 1)?)?;
                let r = n.mul(&d.inverse(&self.primes)?, &self.primes)?;
                match f {
                    Func::Tanh => Ok(r),
                    Func::Tan => times_i(self, &r, -1),
                    Func::Coth => r.inverse(&self.primes),
                    _ => times_i(self, &r.inverse(&self.primes)?, 1),
                }
            }
            Func::Log => self.log(u),
            Func::Atan | Func::Acot | Func::Atanh | Func::Acoth => {
                let u = self.argument(u)?;
                let square = u.pow(2)?;
                let one = self.tower.one();
                let (below, sign) = match f {
                    Func::Atan => (one.add(&square)?, 1),
                    Func::Acot => (one.add(&square)?, -1),
                    _ => (one.sub(&square)?, 1),
                };
                let eta = self.tower.derivative(&u)?.div(&below)?;
                let eta = eta.mul(&self.tower.int(sign)?)?;
                self.primitive(a.clone(), eta, true)
            }
            Func::Erf | Func::Erfc | Func::Erfi => {
                // `erf(u) = 2/sqrt(pi)*t` with `Dt = exp(-u**2)*Du`.
                let u = self.argument(u)?;
                let z = e[0].plain(&self.tower.zero())?;
                let root = self.root_of_pi()?;
                let value = match f {
                    Func::Erfi => a.clone(),
                    _ => self.c.func_(Func::Erf, vec![args[0].clone()]),
                };
                let scale = self.c.div_(&self.values[root], &self.c.int(2));
                let value = self.c.mul_(vec![scale, value]);
                let eta = self.tower.derivative(&self.lift(&u)?)?;
                let eta = eta.mul(&self.lift(&z)?)?;
                let t = self.primitive(value, eta, false)?;
                let k = self.tower.int(2)?.div(&self.var(root))?;
                let t = t.mul(&Graded::of(k), &self.primes)?;
                if f == Func::Erfc {
                    return number(self, 1)?.add(&minus(self, &t)?);
                }
                Ok(t)
            }
            Func::Ei | Func::Si | Func::Ci | Func::Shi | Func::Chi => {
                let (z, w) = pair(self)?;
                let u = self.argument(u)?;
                let (z, w) = (z.plain(&self.tower.zero())?, w.plain(&self.tower.zero())?);
                let half = self.tower.int(2)?.inverse()?;
                let over = match f {
                    Func::Ei => z,
                    Func::Ci | Func::Chi => z.add(&w)?.mul(&half)?,
                    Func::Shi => z.sub(&w)?.mul(&half)?,
                    _ => z.sub(&w)?.mul(&half)?.mul(&self.imaginary()?)?.neg(),
                };
                let eta = self.tower.derivative(&u)?.mul(&over)?.div(&u)?;
                self.primitive(a.clone(), eta, false)
            }
            Func::LogIntegral => {
                let l = self.log_of(u)?;
                let l = self.argument(&l)?;
                let u = self.argument(u)?;
                let eta = self.tower.derivative(&u)?.div(&l)?;
                self.primitive(a.clone(), eta, false)
            }
            Func::Gamma | Func::LogGamma | Func::Digamma | Func::Trigamma => {
                self.hypertranscendental(a, u)
            }
            _ => Err("a function isn't supported"),
        }
    }

    /// `expint(s, u)` is `u**(s - 1)*uppergamma(1 - s, u)`, and
    /// `uppergamma(s, u)` has the derivative `-u**(s - 1)*exp(-u)*Du`.
    fn gamma(&mut self, f: Func, s: &Expr, u: &Expr, a: &Expr, e: &[Graded]) -> R<Graded> {
        let zero = self.tower.zero();
        let (z, power) = (
            e[0].lift(&self.tower.ring)?.plain(&zero)?,
            e[1].lift(&self.tower.ring)?.plain(&zero)?,
        );
        let n = u;
        let u = self.argument(u)?;
        let mut eta = self.tower.derivative(&u)?.mul(&z)?.mul(&power)?.div(&u)?;
        if f != Func::Lowergamma {
            eta = eta.neg();
        }
        let value = if f == Func::Expint {
            let order = self.c.sub_(&self.c.one(), s);
            self.c.mul_(vec![a.clone(), self.c.pow_(n, &order)])
        } else {
            a.clone()
        };
        let t = self.primitive(value, eta, false)?;
        if f != Func::Expint {
            return Ok(t);
        }
        let k = self.lift(&power)?.inverse()?;
        t.mul(&Graded::of(k), &self.primes)
    }

    /// A new primitive monomial.
    fn primitive(&mut self, value: Expr, eta: El, elementary: bool) -> R<Graded> {
        if eta.is_zero() {
            return Err("a function of a constant isn't supported");
        }
        if self.hypertranscendental.is_some_and(|v| eta.has(v)) {
            return Err("a special function is inside of another function");
        }
        let v = self.add_variable("t", value)?;
        self.tower.add_monomial(Monomial {
            var: v,
            kind: Kind::Primitive,
            eta,
            elementary,
        })?;
        Ok(Graded::of(self.var(v)))
    }

    /// Functions such as `gamma(a*x + b)`. It solves no algebraic differential
    /// equation over the rational functions (Hoelder's theorem), so neither do
    /// its logarithm and the derivatives of that, nor do they over the field
    /// of functions that do solve one: all others that a tower has.
    fn hypertranscendental(&mut self, a: &Expr, u: &Expr) -> R<Graded> {
        let u = self.argument(u)?;
        let d = self.tower.derivative(&u)?;
        if d.is_zero() || !self.tower.is_constant(&d) || self.hypertranscendental.is_some() {
            return Err("a special function isn't supported");
        }
        let v = self.add_variable("h", a.clone())?;
        self.hypertranscendental = Some(v);
        Ok(Graded::of(self.var(v)))
    }

    fn constant_log(&mut self, p: usize) -> R<usize> {
        if let Some(v) = self.constant_logs.get(&p) {
            return Ok(*v);
        }
        let q = self.primes[p].value(&self.tower.ring)?;
        let symbols: BTreeSet<usize> = self.parameters.values().copied().collect();
        if (0..self.values.len()).any(|v| q.has(v) && !symbols.contains(&v)) {
            return Err("a constant is a function of another one");
        }
        let value = self.expr(&q)?;
        let v = self.add_variable("l", self.c.func_(Func::Log, vec![value]))?;
        self.constant_logs.insert(p, v);
        Ok(v)
    }

    fn log(&mut self, u: &Expr) -> R<Graded> {
        let l = self.logarithm(u)?;
        let mut r = l.plain.clone();
        let mut rest: BTreeMap<usize, El> = BTreeMap::new();
        for (p, k) in &l.logs {
            if !self.is_constant_prime(*p) {
                rest.insert(*p, k.clone());
                continue;
            }
            let v = self.constant_log(*p)?;
            r = self.lift(&r)?.add(&self.lift(k)?.mul(&self.var(v))?)?;
        }
        if rest.is_empty() {
            return Ok(Graded::of(self.lift(&r)?));
        }
        // In terms of the logarithms that are there, if possible.
        let primes: BTreeSet<usize> = self
            .logs
            .iter()
            .flat_map(|(_, l)| l.keys())
            .chain(rest.keys())
            .copied()
            .collect();
        let column = |l: &BTreeMap<usize, El>| -> R<Vec<El>> {
            primes
                .iter()
                .map(|p| {
                    l.get(p)
                        .map_or_else(|| Ok(self.tower.zero()), |e| self.lift(e))
                })
                .collect()
        };
        let mut columns = vec![column(&rest)?];
        for (_, l) in &self.logs {
            columns.push(column(l)?);
        }
        let relations = constant_relations(&columns, &self.tower.variables())?;
        if let Some(k) = relations.iter().find(|k| !k[0].is_zero()) {
            let mut sum = self.lift(&r)?;
            for ((v, _), k_i) in self.logs.iter().zip(&k[1..]) {
                sum = sum.sub(&self.var(*v).mul(&k_i.div(&k[0])?)?)?;
            }
            return Ok(Graded::of(sum));
        }
        let mut eta = self.tower.zero();
        let mut terms = vec![];
        for (p, k) in &rest {
            let prime = &self.primes[*p];
            let poly = super::field::lifted(&prime.poly, &self.tower.ring)?;
            eta = eta.add(&self.tower.dlog(&poly)?.mul(&self.lift(k)?)?)?;
            let value = self.expr(&prime.value(&self.tower.ring)?)?;
            let log = self.c.func_(Func::Log, vec![value]);
            terms.push(self.c.mul_(vec![self.expr(&self.lift(k)?)?, log]));
        }
        let t = self.primitive(self.c.add_(terms), eta, true)?;
        self.logs.push((self.values.len() - 1, rest));
        t.add(&Graded::of(self.lift(&r)?))
    }

    /// An element as an expression.
    pub(super) fn expr(&self, e: &El) -> R<Expr> {
        let c = self.c;
        let poly = |p: &bela_polys::rings::SPoly| -> R<Expr> {
            let mut terms = vec![];
            for (m, k) in p.terms.iter() {
                let (re, im) = super::field::gaussian(k).ok_or("a coefficient isn't a number")?;
                let q = |q: &BigRational| {
                    c.div_(
                        &c.integer(crate::number::Integer::from_big(q.numer().clone())),
                        &c.integer(crate::number::Integer::from_big(q.denom().clone())),
                    )
                };
                let im = c.mul_(vec![c.imaginary_unit(), q(&im)]);
                let mut factors = vec![c.add_(vec![q(&re), im])];
                for (v, &n) in m.iter().enumerate().filter(|(_, n)| **n > 0) {
                    factors.push(c.pow_(&self.values[v], &c.int(n as i64)));
                }
                terms.push(c.mul_(factors));
            }
            Ok(c.add_(terms))
        };
        Ok(c.div_(&poly(e.numer())?, &poly(e.denom())?))
    }

    /// The value of a sum with radicals.
    pub(super) fn graded_expr(&self, g: &Graded) -> R<Expr> {
        let mut terms = vec![];
        for (roots, e) in &g.0 {
            let mut factors = vec![self.expr(e)?];
            for (p, n) in roots {
                let base = self.expr(&self.primes[*p].value(&self.tower.ring)?)?;
                let n = self.expr(&self.tower.rational(n)?)?;
                factors.push(self.c.pow_(&base, &n));
            }
            terms.push(self.c.mul_(factors));
        }
        Ok(self.c.add_(terms))
    }
}

/// A positive rational number as powers of prime numbers.
fn number_primes(q: &BigRational) -> R<Vec<(BigInt, i64)>> {
    const REFUSED: Refusal = "a power or logarithm of a number isn't supported";
    if !q.is_positive() {
        return Err(REFUSED);
    }
    let mut found = vec![];
    for (n, sign) in [(q.numer(), 1), (q.denom(), -1)] {
        let mut n = n.clone();
        let mut p = BigInt::from(2);
        while &p * &p <= n {
            let mut k = 0;
            while n.is_multiple_of(&p) {
                n /= &p;
                k += 1;
            }
            if k > 0 {
                found.push((p.clone(), sign * k));
            }
            p += 1;
            if p > BigInt::from(10_000) {
                return Err(REFUSED);
            }
        }
        if !n.is_one() {
            found.push((n, sign));
        }
    }
    Ok(found)
}
