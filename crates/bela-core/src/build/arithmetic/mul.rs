//! `Mul(*args)`: `AssocOp.__new__` and `Mul.flatten`.

use super::OrderedMap;
use super::add::is_rational;
use super::num::Coeff;
use crate::assume::{commutes, facts};
use crate::expr::{Context, Expr, Node, Special};
use crate::number::{Integer, Number};
use crate::order::sympy_args;

/// SymPy's `is_Add`: an `Add`, or one of its subclasses `MatAdd`,
/// `VectorAdd` and `DyadicAdd`.
fn is_add_class(e: &Expr) -> bool {
    match e.node() {
        Node::Add(_) => true,
        Node::Opaque(class, _) if class.def().assoc_is_mul() == Some(false) => true,
        Node::Compound(crate::expr::Compound::VectorAdd | crate::expr::Compound::DyadicAdd, _) => {
            true
        }
        _ => crate::ext::operations::is_add(e),
    }
}

/// An exact rational as `(p, q)`, for the numeric-power bookkeeping below.
fn frac(n: &Number) -> (Integer, Integer) {
    n.as_fraction().expect("exact")
}

fn is_infinity(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Special(Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity)
    )
}

fn is_basis_mul(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(
            crate::expr::Compound::VectorMul | crate::expr::Compound::DyadicMul,
            _
        )
    )
}

impl Context {
    /// `Mul(*args)`.
    pub fn mul_(&self, args: Vec<Expr>) -> Expr {
        super::assoc_memo::memo(self, 1, args, |args| self.mul_uncached(args))
    }

    pub(super) fn mul_uncached(&self, args: Vec<Expr>) -> Expr {
        self.mul_uncached_postprocess(args, true)
    }

    pub(super) fn mul_uncached_postprocess(&self, args: Vec<Expr>, postprocess: bool) -> Expr {
        // Distinct commuting symbols have no coefficients, nested products or
        // common powers to collect. Bypass general flattening, but not for
        // subclasses/hooks, noncommuting symbols, or a repeated base (x*x).
        if args.len() == 2
            && args.iter().all(|a| {
                matches!(a.node(), Node::Symbol(s) if s.subclass().is_none()) && !a.maybe_nc()
            })
            && args[0] != args[1]
        {
            return self.raw_mul(args);
        }
        // AssocOp.__new__ drops the identity (the integer 1, not 1.0).
        let mut args: Vec<Expr> = args.into_iter().filter(|a| !a.is_one()).collect();
        // The constructor postprocessor of `TensExpr`: a `TensMul`.
        if postprocess
            && args.len() > 1
            && let Some(family) =
                crate::ext::postprocessor(&args, crate::ext::flags::MUL_POSTPROCESS)
        {
            return family.postprocess_mul(self, args).unwrap_or_else(|e| {
                super::defer_error(e);
                self.nan()
            });
        }
        // A product of a scalar and a base vector or dyadic is a `Mul`
        // (SymPy's `VectorMul` subclasses it): its factors flatten in.
        if args.iter().any(is_basis_mul) {
            args = args
                .into_iter()
                .flat_map(|a| {
                    if is_basis_mul(&a) {
                        a.args().to_vec()
                    } else {
                        vec![a]
                    }
                })
                .collect();
        }
        let flatten = args.len() > 1;
        let result = match args.len() {
            0 => self.one(),
            1 => args.pop().unwrap(),
            // `Mul.flatten` takes an Order factor's expression first, so
            // an AccumBounds factor meets the expression, not the Order.
            _ if args.iter().any(super::series::is_order) => {
                // `Mul.flatten` with Order factors, which SymPy may raise
                // from (reported when the result reaches the caller).
                match self.mul_with_orders(args) {
                    Ok(r) => r,
                    Err(e) => {
                        super::defer_error(e);
                        self.nan()
                    }
                }
            }
            _ if args
                .iter()
                .any(crate::calculus::accumbounds::is_accum_or_has) =>
            {
                match self.accum_mul_flatten(&args) {
                    Some(r) => r,
                    None => self.mul_flatten(args, true),
                }
            }
            _ if (args.iter().any(Expr::maybe_nc) || args.iter().any(Expr::has_opaque))
                && !args.iter().all(commutes) =>
            {
                self.mul_nc(args)
            }
            _ => self.mul_flatten(args, true),
        };
        if postprocess
            && flatten
            && matches!(result.node(), Node::Mul(_))
            && let Some(ext) = crate::ext::opaque::mul_postprocessor(result.args())
        {
            let r = ext.postprocess_mul(self, &result).unwrap_or_else(|err| {
                super::defer_error(err);
                self.nan()
            });
            return if matches!(r.node(), Node::Mul(_)) {
                self.evaluated_assoc(r)
            } else {
                r
            };
        }
        if flatten && matches!(result.node(), Node::Mul(_)) {
            self.evaluated_assoc(result)
        } else {
            result
        }
    }

    /// `Mul.flatten` with noncommutative factors (instances of user
    /// classes that are not known to commute, and expressions containing
    /// them): the commutative factors are multiplied as usual and come
    /// first; the others keep their order, with adjacent powers of the
    /// same base combined (`A**2*A**3` is `A**5`, but `A*B*A` stays).
    fn mul_nc(&self, mut seq: Vec<Expr>) -> Expr {
        // Mul.flatten's two-argument normalization precedes the split into
        // commuting/noncommuting factors, including its zero/Add check.
        if seq.len() == 2 && is_rational(&seq[1]) {
            seq.swap(0, 1);
        }
        let mut c_seq: Vec<Expr> = Vec::new();
        let mut nc_part: Vec<Expr> = Vec::new();
        let mut i = 0;
        while i < seq.len() {
            let o = seq[i].clone();
            i += 1;
            if crate::opaque::assoc_is_mul(&o) == Some(true) {
                if commutes(&o) {
                    seq.extend(sympy_args(&o));
                    continue;
                }
                let mut nc_seq = Vec::new();
                for q in sympy_args(&o) {
                    if commutes(&q) {
                        seq.push(q);
                    } else {
                        nc_seq.push(q);
                    }
                }
                if let Err(e) = self.nc_push(&mut nc_part, nc_seq, &mut seq) {
                    super::defer_error(e);
                    return self.nan();
                }
                continue;
            }
            if commutes(&o) {
                c_seq.push(o);
            } else {
                if matches!(o.node(), Node::Add(_))
                    && c_seq
                        .iter()
                        .any(|a| a.as_number().is_some_and(Number::is_zero))
                    && sympy_args(&o)
                        .iter()
                        .any(|t| self.make_mul_args(t).iter().any(is_infinity))
                {
                    return self.nan();
                }
                if let Err(e) = self.nc_push(&mut nc_part, vec![o], &mut seq) {
                    super::defer_error(e);
                    return self.nan();
                }
            }
        }
        c_seq.retain(|a| !a.is_one());
        if nc_part.is_empty() {
            return self.mul_(c_seq);
        }
        // With noncommutative factors, numbers aren't distributed over a
        // sum. The commutative part keeps its factors as `Mul.flatten`
        // leaves them (a factor such as `-I` from `I**3` stays whole).
        let (mut c_part, has_coefficient) = if c_seq.is_empty() {
            (Vec::new(), false)
        } else {
            match self.mul_flatten_parts_with_coefficient(c_seq, false) {
                Ok(parts) => parts,
                // nan or 0
                Err(e) => return e,
            }
        };
        // oo, -oo and zoo absorb the factors whose sign they know.
        // Only slot zero can be the accumulated coefficient. A trailing
        // zoo generated by a power must not trigger coefficient filtering
        // of the noncommutative factors.
        let coeff = has_coefficient.then_some(0);
        match coeff.map(|i| c_part[i].node()) {
            Some(Node::Special(Special::Infinity | Special::NegativeInfinity)) => {
                let mut negate = false;
                nc_part.retain(|t| {
                    let f = facts(t);
                    if f.extended_positive() == Some(true) {
                        return false;
                    }
                    if f.extended_negative() == Some(true) {
                        negate = !negate;
                        return false;
                    }
                    true
                });
                if negate {
                    let i = coeff.unwrap();
                    c_part[i] = self.neg_(&c_part[i]);
                }
            }
            Some(Node::Special(Special::ComplexInfinity)) => {
                nc_part.retain(|t| {
                    let f = facts(t);
                    !(f.zero() == Some(false) && f.extended_real().is_some())
                });
            }
            _ => {}
        }
        if nc_part.is_empty() {
            return self.mul_flatten_result(c_part);
        }
        if c_part.is_empty() && nc_part.len() == 1 {
            return nc_part.pop().unwrap();
        }
        c_part.extend(nc_part);
        self.mul_flatten_result(c_part)
    }

    /// Append the noncommutative factors `nc_seq` to `nc_part`, combining
    /// adjacent powers of the same base whose exponents don't add up to a
    /// sum; a combined power that commutes goes back to `seq`. SymPy combines them with `b1**new_exp`, which raises for a matrix
    /// exponent (`MatrixExpr.__rpow__`: `exp(A)*exp(A)`).
    fn nc_push(
        &self,
        nc_part: &mut Vec<Expr>,
        nc_seq: Vec<Expr>,
        seq: &mut Vec<Expr>,
    ) -> crate::Result<()> {
        let mut nc_seq: std::collections::VecDeque<Expr> = nc_seq.into();
        while let Some(o) = nc_seq.pop_front() {
            let Some(o1) = nc_part.pop() else {
                nc_part.push(o);
                continue;
            };
            let (b1, e1) = self.as_base_exp(&o1);
            let (b2, e2) = self.as_base_exp(&o);
            let new_exp = self.add_(vec![e1, e2]);
            if b1 == b2 && !is_add_class(&new_exp) {
                if crate::matrix_node::is_matrix(&new_exp) && !crate::matrix_node::is_matrix(&b1) {
                    return Err(crate::Error::NotImplemented(
                        "Matrix Power not defined".into(),
                    ));
                }
                let quantum = crate::ext::opaque::pow_postprocessor(&b1, &new_exp).is_some();
                let pending = quantum && super::deferred_error_pending();
                let o12 = self.pow_(&b1, &new_exp);
                if quantum && !pending {
                    // A postprocessor made `b1**new_exp` None, whose
                    // `is_commutative` SymPy then reads.
                    match super::take_deferred_error() {
                        Some(crate::Error::Type(m)) if m == crate::ext::POW_IS_NONE => {
                            return Err(crate::Error::Attribute(
                                "'NoneType' object has no attribute 'is_commutative'".into(),
                            ));
                        }
                        Some(e) => super::defer_error(e),
                        None => {}
                    }
                }
                if commutes(&o12) {
                    seq.push(o12);
                } else {
                    nc_seq.push_front(o12);
                }
            } else {
                nc_part.push(o1);
                nc_part.push(o);
            }
        }
        Ok(())
    }

    /// `Number * Number` for exact numbers.
    fn num_mul(&self, a: &Number, b: &Number) -> Number {
        a.mul(b).expect("exact")
    }

    /// Preserve the exceptional argument order when a collected power
    /// produced zoo among the non-coefficient factors. Ordinary products
    /// stay on the usual canonical interning path without cloning their args.
    fn mul_flatten_result(&self, args: Vec<Expr>) -> Expr {
        if args
            .iter()
            .skip(1)
            .any(|a| matches!(a.node(), Node::Special(Special::ComplexInfinity)))
        {
            self.ordered_assoc(args, Node::Mul, 1)
        } else {
            self.raw_mul(args)
        }
    }

    /// `Mul.flatten`, for commutative arguments. Without `distribute`, a
    /// number is not distributed over a sum (SymPy's `not nc_part`).
    fn mul_flatten(&self, seq: Vec<Expr>, distribute: bool) -> Expr {
        match self.mul_flatten_parts(seq, distribute) {
            Ok(c_part) => self.mul_flatten_result(c_part),
            Err(e) => e,
        }
    }

    /// `Mul.flatten(seq)` of commutative factors: the commutative part, in
    /// the order of the product's arguments (the coefficient first), or
    /// the single factor the product is decided to be (`nan`, `0`, a
    /// distributed sum). Errors on a noncommutative factor.
    pub fn mul_flatten_commutative(&self, seq: Vec<Expr>) -> crate::Result<Vec<Expr>> {
        self.check_all(&seq)?;
        if !seq.iter().all(crate::assume::commutes) {
            return Err(crate::Error::Unsupported(
                "Mul.flatten of noncommutative factors".into(),
            ));
        }
        match self.mul_flatten_parts(seq, true) {
            Ok(c_part) if c_part.is_empty() => Ok(c_part),
            Ok(c_part) if c_part.len() == 1 => Ok(c_part),
            Ok(c_part) => Ok(sympy_args(&self.mul_flatten_result(c_part))),
            Err(e) => Ok(vec![e]),
        }
    }

    /// `Mul.flatten` of commutative arguments: `Ok(c_part)` (the
    /// coefficient first), or `Err(result)` when the product is decided
    /// otherwise.
    fn mul_flatten_parts(&self, seq: Vec<Expr>, distribute: bool) -> Result<Vec<Expr>, Expr> {
        self.mul_flatten_parts_with_coefficient(seq, distribute)
            .map(|(args, _)| args)
    }

    // Remember whether slot zero is the accumulated coefficient; its shape
    // alone is insufficient when a collected power produces a lone zoo.
    fn mul_flatten_parts_with_coefficient(
        &self,
        mut seq: Vec<Expr>,
        distribute: bool,
    ) -> Result<(Vec<Expr>, bool), Expr> {
        if seq.len() == 2 && distribute {
            if is_rational(&seq[1]) {
                seq.swap(0, 1);
            }
            let (a, b) = (seq[0].clone(), seq[1].clone());
            if is_rational(&a) && !a.is_zero() {
                let (r, b) = self.as_coeff_mul(&b);
                if crate::opaque::assoc_is_mul(&b) == Some(false) {
                    let a = Coeff::of(&a).unwrap();
                    if !r.is_one() {
                        // The "2-arg hack": leave the product unevaluated.
                        let ar = a.mul(&r);
                        return Err(if ar.is_one() {
                            b
                        } else {
                            self.raw_mul(vec![ar.expr(self), b])
                        });
                    }
                    // Distribute the number over the sum.
                    if crate::parameters::distribute() {
                        let a = a.expr(self);
                        let terms = sympy_args(&b)
                            .iter()
                            .map(|bi| self.keep_coeff(&a, bi))
                            .collect();
                        return Err(self.add_(terms));
                    }
                }
            }
        }

        let nan = || self.nan();
        let mut coeff = Coeff::int(1);
        // (base, exp) of general factors
        let mut c_powers: Vec<(Expr, Expr)> = Vec::new();
        // (numeric base, exp) with a positive base or integer exponent
        let mut num_exp: Vec<(Expr, Expr)> = Vec::new();
        // exponent of -1, from negative numeric bases and I
        let mut neg1e = Number::zero();
        // numeric base -> rational exponents
        let mut pnum_rat: OrderedMap<Vec<Number>> = OrderedMap::new();

        // --- PART 1: collect powers and coefficient ---
        let mut i = 0;
        while i < seq.len() {
            let o = seq[i].clone();
            i += 1;
            match Coeff::of(&o) {
                Some(Coeff::Zoo) => {
                    if coeff.is_zero() {
                        return Err(nan());
                    }
                    coeff = Coeff::Zoo;
                    continue;
                }
                Some(n) => {
                    if n == Coeff::NaN || (coeff == Coeff::Zoo && n.is_zero()) {
                        return Err(nan());
                    }
                    if coeff.is_number_class() {
                        coeff = coeff.mul(&n);
                        if coeff == Coeff::NaN {
                            return Err(nan());
                        }
                    }
                    continue;
                }
                None => {}
            }
            match o.node() {
                // Splice in SymPy's argument order: the numeric-power
                // bookkeeping below depends on it.
                _ if crate::opaque::assoc_is_mul(&o) == Some(true) && self.options().flatten => {
                    seq.extend(sympy_args(&o));
                    continue;
                }
                Node::Add(_)
                    if coeff.is_zero()
                        && sympy_args(&o)
                            .iter()
                            .any(|t| self.make_mul_args(t).iter().any(is_infinity)) =>
                {
                    return Err(nan());
                }
                Node::Special(Special::ImaginaryUnit) => {
                    neg1e = neg1e.add(&half()).unwrap();
                    continue;
                }
                _ => {}
            }
            let (mut b, e) = self.as_base_exp(&o);
            if let (Node::Pow(_), Some(bn)) =
                (o.node(), Coeff::of(&b).filter(Coeff::is_number_class))
            {
                match Coeff::of(&e) {
                    Some(Coeff::Num(en)) if en.is_exact() => {
                        if matches!(en, Number::Integer(_)) {
                            // An unevaluated power; leave enormous exact
                            // powers in the factor list rather than folding.
                            let p = self.assoc_pow(&b, &e);
                            match Coeff::of(&p) {
                                Some(pc) if coeff.is_number_class() || pc.is_zero() => {
                                    coeff = coeff.mul(&pc);
                                }
                                Some(_) => {}
                                // Past the range of a Float the power stays
                                // as it is (0.1**(2**64 + 1)): a factor.
                                None if p == o => c_powers.push((b.clone(), e.clone())),
                                None => seq.push(p),
                            }
                            continue;
                        }
                        if en.is_negative() {
                            let p = self.pow_(&b, &e);
                            if p == o {
                                c_powers.push((b.clone(), e.clone()));
                            } else {
                                seq.push(p);
                            }
                            continue;
                        }
                        // SymPy tests is_negative, not extended_negative:
                        // -oo must remain the base of the unevaluated power.
                        if facts(&b).negative() == Some(true) {
                            neg1e = neg1e.add(&en).unwrap();
                            b = bn.neg().expr(self);
                        }
                        if !b.is_one() {
                            pnum_rat.entry(&b, Vec::new).push(en);
                        }
                        continue;
                    }
                    _ => {
                        if bn.is_positive() || facts(&e).integer() == Some(true) {
                            num_exp.push((b, e));
                            continue;
                        }
                    }
                }
            }
            c_powers.push((b, e));
        }

        // Gather exponents of common bases: x**2 * x**(3*y) -> x**(2 + 3*y)
        // only when the exponents share a term, as with x**y * x**(2*y).
        let gather = |c_powers: Vec<(Expr, Expr)>| -> Vec<(Expr, Expr)> {
            // Distinct bases with rational or symbol exponents come back
            // as they are (`1*e` is `e`), without rebuilding them.
            if c_powers.len() <= 8
                && c_powers.iter().enumerate().all(|(i, (b, e))| {
                    (is_rational(e) || matches!(e.node(), Node::Symbol(_)))
                        && c_powers[..i].iter().all(|(b0, _)| b0 != b)
                })
            {
                return c_powers;
            }
            let mut common_b: OrderedMap<OrderedMap<Coeff>> = OrderedMap::new();
            for (b, e) in c_powers {
                let (co, t) = self.as_coeff_mul(&e);
                let slot = common_b
                    .entry(&b, OrderedMap::new)
                    .entry(&t, || Coeff::int(0));
                *slot = slot.add(&co);
            }
            let mut out = Vec::new();
            for (b, d) in common_b.entries {
                for (t, c) in d.entries {
                    out.push((b.clone(), self.coeff_times(&c, &t)));
                }
            }
            out
        };
        let mut c_powers = gather(c_powers);
        let num_exp = gather(num_exp);

        // --- PART 2: process collected powers ---
        let mut c_part: Vec<Expr> = Vec::new();
        for _ in 0..2 {
            let mut new_c_powers = Vec::new();
            let mut changed = false;
            c_part.clear();
            for (b, e) in &c_powers {
                if facts(e).zero() == Some(true) {
                    // cancelling out infinities gives NaN
                    if matches!(b.node(), Node::Add(_) | Node::Mul(_))
                        && b.args().iter().any(is_infinity)
                    {
                        return Err(nan());
                    }
                    continue;
                }
                let (mut b, mut e) = (b.clone(), e.clone());
                let p = if e.is_one() {
                    if let Some(bn) = Coeff::of(&b).filter(Coeff::is_number_class) {
                        coeff = coeff.mul(&bn);
                        continue;
                    }
                    b.clone()
                } else {
                    let p = self.assoc_pow(&b, &e);
                    // check that the base doesn't change after exponentiation
                    if matches!(p.node(), Node::Pow(_)) && !matches!(b.node(), Node::Pow(_)) {
                        let bi = b.clone();
                        (b, e) = self.as_base_exp(&p);
                        if b != bi {
                            changed = true;
                        }
                    }
                    p
                };
                c_part.push(p);
                new_c_powers.push((b, e));
            }
            let distinct = {
                let mut bases: Vec<&Expr> = new_c_powers.iter().map(|(b, _)| b).collect();
                bases.sort_unstable();
                bases.dedup();
                bases.len()
            };
            if changed && distinct != new_c_powers.len() {
                c_part.clear();
                c_powers = gather(new_c_powers);
            } else {
                break;
            }
        }

        // 2**x * 3**x -> 6**x
        let mut inv_exp_dict: OrderedMap<Vec<Expr>> = OrderedMap::new();
        for (b, e) in num_exp {
            inv_exp_dict.entry(&e, Vec::new).push(b);
        }
        for (e, bs) in inv_exp_dict.entries {
            if Coeff::of(&e).is_some_and(|c| c.is_zero()) {
                continue;
            }
            let b = self.mul_(bs);
            c_part.push(self.pow_(&b, &e));
        }

        // Numeric bases with rational exponents. Combine bases that share an
        // exponent, and reduce exponents below 1:
        // {3: [1/3], 5: [1/3]} -> 15**(1/3).
        let mut comb_e: Vec<(Number, Vec<Expr>)> = Vec::new();
        for (b, es) in pnum_rat.entries {
            let mut sum = Number::zero();
            for e in &es {
                sum = sum.add(e).unwrap();
            }
            match comb_e.iter_mut().find(|(e, _)| *e == sum) {
                Some((_, bs)) => bs.push(b),
                None => comb_e.push((sum, vec![b])),
            }
        }
        let mut num_rat: Vec<(Number, Number)> = Vec::new();
        for (e, bs) in comb_e {
            let prod = self.mul_(bs);
            let Some(b) = Coeff::of(&prod).and_then(|c| c.as_number().cloned()) else {
                // An infinite base: evaluate the power directly.
                let p = self.pow_(&prod, &self.number(e));
                if let Some(c) = Coeff::of(&p).filter(Coeff::is_number_class) {
                    coeff = coeff.mul(&c);
                } else {
                    // This is the same numeric-power reduction as below.
                    // Every remaining non-Number factor must be a Pow;
                    // e.g. sqrt(-oo) produces I here and trips SymPy's assert.
                    for factor in self.make_mul_args(&p) {
                        if let Some(c) = Coeff::of(&factor).filter(Coeff::is_number_class) {
                            coeff = coeff.mul(&c);
                        } else if matches!(factor.node(), Node::Pow(_)) {
                            c_part.push(factor);
                        } else {
                            super::defer_error(crate::Error::Assertion(String::new()));
                            return Err(self.nan());
                        }
                    }
                }
                continue;
            };
            let (p, q) = frac(&e);
            if q.is_one() {
                self.accumulate_numeric_power(&mut coeff, &mut c_part, &b, &e);
                continue;
            }
            let mut e = e;
            if p > q {
                let (e_i, ep) = p.div_mod_floor(&q);
                self.accumulate_numeric_power(&mut coeff, &mut c_part, &b, &Number::Integer(e_i));
                e = Number::rational(ep, q).unwrap();
            }
            num_rat.push((b, e));
        }

        // Extract the gcd of bases: 2**(1/3) * 6**(1/4) -> 2**(1/3+1/4) * 3**(1/4)
        let mut pnew: Vec<(Number, Vec<Number>)> = Vec::new();
        let mut i = 0;
        while i < num_rat.len() {
            let (mut bi, ei) = num_rat[i].clone();
            if bi.is_one() {
                i += 1;
                continue;
            }
            let mut grow = Vec::new();
            #[allow(clippy::needless_range_loop)] // num_rat[j] is updated in the loop
            for j in i + 1..num_rat.len() {
                let (bj, ej) = num_rat[j].clone();
                let g = rational_gcd(&bi, &bj);
                if !g.is_one() {
                    let mut e = ei.add(&ej).unwrap();
                    let (p, q) = frac(&e);
                    if q.is_one() {
                        self.accumulate_numeric_power(&mut coeff, &mut c_part, &g, &e);
                    } else {
                        if p > q {
                            let (e_i, ep) = p.div_mod_floor(&q);
                            self.accumulate_numeric_power(
                                &mut coeff,
                                &mut c_part,
                                &g,
                                &Number::Integer(e_i),
                            );
                            e = Number::rational(ep, q).unwrap();
                        }
                        // The common divisor with a Float is 1.0, whose powers
                        // are 1.0. Two of them have another one as theirs, so
                        // adding it for them would never end.
                        if !(is_float_one(&bi) || is_float_one(&bj)) {
                            grow.push((g.clone(), e));
                        }
                    }
                    num_rat[j] = (rational_div(&bj, &g), ej);
                    bi = rational_div(&bi, &g);
                    if bi.is_one() {
                        break;
                    }
                }
            }
            if !bi.is_one() {
                let obj = self.pow_(&self.number(bi.clone()), &self.number(ei.clone()));
                if let Some(c) = Coeff::of(&obj).filter(Coeff::is_number_class) {
                    coeff = coeff.mul(&c);
                } else {
                    // changes like sqrt(12) -> 2*sqrt(3)
                    for f in self.make_mul_args(&obj) {
                        if let Some(c) = Coeff::of(&f).filter(Coeff::is_number_class) {
                            coeff = coeff.mul(&c);
                        } else if let Node::Pow([pb, pe]) = f.node() {
                            let (pb, pe) = (number_of(pb), number_of(pe));
                            match pnew.iter_mut().find(|(e, _)| *e == pe) {
                                Some((_, bs)) => bs.push(pb),
                                None => pnew.push((pe, vec![pb])),
                            }
                        }
                    }
                }
            }
            num_rat.extend(grow);
            i += 1;
        }
        // combine bases of the new powers
        let mut pnew: Vec<(Number, Number)> = pnew
            .into_iter()
            .map(|(e, bs)| {
                let b = bs
                    .iter()
                    .fold(Number::one(), |acc, b| self.num_mul(&acc, b));
                (e, b)
            })
            .collect();

        // handle -1 and I
        if !neg1e.is_zero() {
            let (p, q) = frac(&neg1e);
            let (n, p) = p.div_mod_floor(&q);
            if !n.is_even() {
                coeff = coeff.neg();
            }
            if q == Integer::Small(2) {
                c_part.push(self.imaginary_unit());
            } else if !p.is_zero() {
                let neg1e = Number::rational(p, q).unwrap();
                match pnew
                    .iter_mut()
                    .find(|(e, b)| *e == neg1e && b.is_positive())
                {
                    Some((_, b)) => *b = b.neg(),
                    None => c_part.push(self.raw_pow(&self.int(-1), &self.number(neg1e))),
                }
            }
        }
        for (e, b) in pnew {
            c_part.push(self.pow_(&self.number(b), &self.number(e)));
        }

        // oo, -oo
        if matches!(coeff, Coeff::Inf | Coeff::NegInf) {
            let mut sign = Coeff::int(1);
            c_part.retain(|t| {
                let f = facts(t);
                if f.extended_positive() == Some(true) {
                    return false;
                }
                if f.extended_negative() == Some(true) {
                    sign = sign.neg();
                    return false;
                }
                true
            });
            coeff = coeff.mul(&sign);
        }

        if coeff == Coeff::Zoo {
            c_part.retain(|c| {
                let f = facts(c);
                !(f.zero() == Some(false) && f.extended_real().is_some())
            });
        } else if coeff.is_zero() {
            // `never_infinite` proves the query cannot answer False.
            if c_part
                .iter()
                .any(|c| !c.never_infinite() && facts(c).finite() == Some(false))
            {
                return Err(nan());
            }
            return Err(coeff.expr(self));
        }

        // check for straggling numbers
        let mut rest = Vec::with_capacity(c_part.len() + 1);
        for f in c_part {
            match Coeff::of(&f).filter(Coeff::is_number_class) {
                Some(c) => coeff = coeff.mul(&c),
                None => rest.push(f),
            }
        }
        let mut c_part = rest;
        // Mul.flatten sorts the non-coefficient factors by Basic.compare,
        // then inserts its accumulated coefficient. A zoo produced by a
        // collected power is not a Number and remains a trailing factor;
        // do not reclassify it as the coefficient during interning.
        if c_part
            .iter()
            .any(|a| matches!(a.node(), Node::Special(Special::ComplexInfinity)))
        {
            c_part.sort_by(crate::order::compare);
        }
        if !coeff.is_one() {
            c_part.insert(0, coeff.expr(self));
        }

        // 2*(1 + a) -> 2 + 2*a
        if distribute
            && crate::parameters::distribute()
            && c_part.len() == 2
            && coeff.is_number_class()
            && coeff.is_finite() == Some(true)
            && !coeff.is_one()
        {
            if let Some(add) = c_part.iter().find(|f| matches!(f.node(), Node::Add(_))) {
                let terms = sympy_args(add)
                    .iter()
                    .map(|f| self.coeff_times(&coeff, f))
                    .collect();
                return Err(self.add_(terms));
            }
        }
        Ok((c_part, !coeff.is_one()))
    }

    /// Fold evaluated numeric powers into the coefficient; keep powers
    /// outside the numeric backend's range symbolic, as Pow construction does.
    fn accumulate_numeric_power(
        &self,
        coeff: &mut Coeff,
        rest: &mut Vec<Expr>,
        b: &Number,
        e: &Number,
    ) {
        let power = self.pow_(&self.number(b.clone()), &self.number(e.clone()));
        match Coeff::of(&power) {
            Some(value) => *coeff = coeff.mul(&value),
            None => rest.push(power),
        }
    }
}

fn half() -> Number {
    Number::rational(Integer::ONE, Integer::Small(2)).unwrap()
}

fn number_of(e: &Expr) -> Number {
    e.as_number().cloned().expect("number")
}

/// `Rational.gcd`: `Rational(igcd(p1, p2), ilcm(q1, q2))`. With a float the
/// gcd is the float 1.0 (`Number.gcd` through the polys module).
fn is_float_one(n: &Number) -> bool {
    matches!(n, Number::Float(f) if *f.mpf() == bela_mp::Mpf::one())
}

fn rational_gcd(a: &Number, b: &Number) -> Number {
    if !(a.is_exact() && b.is_exact()) {
        // construct_domain uses the maximum Float precision, ignoring exact
        // operands (which do not impose the default 53-bit precision).
        let prec = [a, b]
            .into_iter()
            .filter_map(|n| match n {
                Number::Float(f) => Some(f.prec()),
                _ => None,
            })
            .max()
            .expect("inexact operand");
        return Number::Float(
            crate::number::Float::from_mpf(bela_mp::Mpf::one(), prec).expect("finite unit"),
        );
    }
    let (p1, q1) = frac(a);
    let (p2, q2) = frac(b);
    let g = q1.gcd(&q2);
    let lcm = q1.mul(&q2).div_mod_floor(&g).0;
    Number::rational(p1.gcd(&p2), lcm).unwrap()
}

fn rational_div(a: &Number, b: &Number) -> Number {
    if !(a.is_exact() && b.is_exact()) {
        // Bases here are positive and finite, so the quotient is too.
        return a.float_div(b).expect("nonzero divisor");
    }
    let (p, q) = frac(b);
    a.mul(&Number::rational(q, p).unwrap()).unwrap()
}

#[cfg(test)]
#[path = "mul/binary_symbol_tests.rs"]
mod binary_symbol_tests;
