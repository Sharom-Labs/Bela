use super::*;

impl Context {
    /// `Pow._eval_expand_multinomial`.
    fn expand_multinomial_method(&self, e: &Expr, base: &Expr, exp: &Expr) -> Expr {
        self.expand_multinomial_method_f(e, base, exp, false)
    }

    /// `Pow._eval_expand_multinomial(force=force)`.
    pub(super) fn expand_multinomial_method_f(
        &self,
        e: &Expr,
        base: &Expr,
        exp: &Expr,
        force: bool,
    ) -> Expr {
        let rat = exp
            .as_number()
            .filter(|n| n.is_exact())
            .and_then(Number::as_fraction);
        let is_add = matches!(base.node(), Node::Add(_));
        if let Some((p, q)) = rat.clone() {
            if p > Integer::ZERO && is_add {
                if !q.is_one() {
                    let n = p.div_mod_floor(&q).0;
                    if n.is_zero() {
                        return e.clone();
                    }
                    let radical = self.pow_(
                        base,
                        &self.sub_(exp, &self.number(Number::Integer(n.clone()))),
                    );
                    let mut expanded = self.pow_(base, &self.number(Number::Integer(n)));
                    if let Node::Pow([b2, x2]) = expanded.node() {
                        expanded =
                            self.expand_multinomial_method(&expanded, &b2.clone(), &x2.clone());
                    }
                    let terms = self
                        .make_add_args(&expanded)
                        .into_iter()
                        .map(|t| self.mul_(vec![t, radical.clone()]))
                        .collect();
                    return self.add_(terms);
                }
                let Some(n) = p.to_u32() else {
                    return e.clone();
                };
                if !crate::assume::commutes(base) {
                    return self.power_in_order(e, base, n);
                }
                // (f(x) + O(x^n))^m -> f(x)^m + m*f(x)^{m-1} *O(x^n)
                let (orders, others): (Vec<Expr>, Vec<Expr>) = sympy_args(base)
                    .into_iter()
                    .partition(super::super::series::is_order);
                if !orders.is_empty() {
                    let shallow = Hints {
                        deep: false,
                        ..Hints::default()
                    };
                    let f = self.add_(others);
                    let o = self.add_(orders);
                    let nn = self.int(n as i64);
                    if n == 2 {
                        let sq = self.pow_(&f, &nn);
                        let sq = self.expand_hint_h(&sq, Hint::Multinomial, &shallow);
                        return self.add_(vec![sq, self.mul_(vec![nn, f, o])]);
                    }
                    let g = self.pow_(&f, &self.int(n as i64 - 1));
                    let g = self.expand_hint_h(&g, Hint::Multinomial, &shallow);
                    let fg = self.mul_(vec![f, g.clone()]);
                    let fg = self.expand_hint_h(&fg, Hint::Mul, &shallow);
                    return self.add_(vec![fg, self.mul_(vec![nn, g, o])]);
                }
                if base.is_constant() {
                    let (a, b) = self.as_real_imag_full(base, true);
                    if let (Some(an), Some(bn)) = (rational(&a), rational(&b)) {
                        return self.gaussian_power(&an, &bn, n);
                    }
                }
                return self.multinomial(&sympy_args(base), n);
            }
            if p < Integer::ZERO && is_add && p.abs() > q {
                let pos = self.pow_(base, &self.neg_(exp));
                let expanded = match pos.node() {
                    Node::Pow([b2, x2]) => {
                        self.expand_multinomial_method(&pos, &b2.clone(), &x2.clone())
                    }
                    _ => pos.clone(),
                };
                return self.div_(&self.one(), &expanded);
            }
        }
        if let (Node::Add(_), Some(_)) =
            (exp.node(), Coeff::of(base).filter(Coeff::is_number_class))
        {
            if force || facts(base).zero() == Some(false) || all_nonneg_or_nonpos(exp) {
                let mut coeff = Vec::new();
                let mut tail = Vec::new();
                for t in sympy_args(exp) {
                    if Coeff::of(&t).is_some_and(|c| c.is_number_class()) {
                        coeff.push(self.pow_(base, &t));
                    } else {
                        tail.push(t);
                    }
                }
                coeff.push(self.pow_(base, &self.raw_add(tail)));
                return self.mul_(coeff);
            }
        }
        e.clone()
    }

    /// The `n`th power `e` of a sum with noncommutative terms, multiplied out
    /// term by term in order; `e` itself if it has too many terms to hold.
    fn power_in_order(&self, e: &Expr, base: &Expr, n: u32) -> Expr {
        let args = sympy_args(base);
        // One round for each factor: so many never end.
        if n as usize > MOST_WORDS {
            return e.clone();
        }
        let words = words_that_stay_apart(&args);
        if words > 1 && words.checked_pow(n).is_none_or(|count| count > MOST_WORDS) {
            return e.clone();
        }
        let mut power = args.clone();
        for _ in 1..n {
            if args.len().saturating_mul(power.len()) > MOST_WORDS {
                return e.clone();
            }
            bela_par::work::charge_with(|| super::products::product_work(&args, &power));
            let mut terms = Vec::with_capacity(args.len() * power.len());
            for f in &args {
                for g in &power {
                    if bela_par::work::stop() {
                        return e.clone();
                    }
                    terms.push(self.mul_(vec![f.clone(), g.clone()]));
                }
            }
            power = self.make_add_args(&self.add_(terms));
        }
        self.add_(power)
    }

    /// `(a + b*I)**n` for rationals `a`, `b`, as `c + I*d` (the `base.is_number`
    /// case of `_eval_expand_multinomial`).
    fn gaussian_power(&self, a: &Number, b: &Number, n: u32) -> Expr {
        let (ap, aq) = a.as_fraction().unwrap();
        let (bp, bq) = b.as_fraction().unwrap();
        // Scale to integers: (a + b*I) = (a' + b'*I)/k
        let (k, mut x, mut y) = if !aq.is_one() {
            if !bq.is_one() {
                (aq.mul(&bq), ap.mul(&bq), aq.mul(&bp))
            } else {
                (aq.clone(), ap.clone(), aq.mul(&bp))
            }
        } else if !bq.is_one() {
            (bq.clone(), ap.mul(&bq), bp.clone())
        } else {
            (Integer::ONE, ap.clone(), bp.clone())
        };
        let (mut c, mut d) = (Integer::ONE, Integer::ZERO);
        let n_orig = n;
        let mut n = n;
        while n > 0 {
            if n & 1 == 1 {
                let nc = x.mul(&c).sub(&y.mul(&d));
                let nd = y.mul(&c).add(&x.mul(&d));
                (c, d) = (nc, nd);
                n -= 1;
            }
            let nx = x.mul(&x).sub(&y.mul(&y));
            let ny = Integer::Small(2).mul(&x).mul(&y);
            (x, y) = (nx, ny);
            n /= 2;
        }
        let i = self.imaginary_unit();
        let int = |v: Integer| self.number(Number::Integer(v));
        if k.is_one() {
            return self.add_(vec![int(c), self.mul_(vec![i, int(d)])]);
        }
        // Integer(c)/k + I*d/k with k = scale**n
        let kn = int(k.pow(n_orig));
        let re = self.div_(&int(c), &kn);
        let im = self.div_(&self.mul_(vec![i, int(d)]), &kn);
        self.add_(vec![re, im])
    }

    /// `basic_from_dict(multinomial_coefficients(len(p), n), *p)`.
    pub(super) fn multinomial(&self, p: &[Expr], n: u32) -> Expr {
        let m = p.len();
        // Each term has a list of its exponents. Before any of them is made:
        // the 30th power of 12 terms has more than the memory holds.
        bela_par::work::charge_with(|| multinomial_count(m, n).saturating_mul(1 + m / 8));
        if bela_par::work::stop() {
            return self.pow_(&self.add_(p.to_vec()), &self.int(i64::from(n)));
        }
        if let Some(e) = self.multinomial_monomials(p, n) {
            return e;
        }
        let mut terms = Vec::new();
        bela_par::work::charge_with(|| power_work(m, n));
        if bela_par::work::stop() {
            return self.pow_(&self.add_(p.to_vec()), &self.int(i64::from(n)));
        }
        // In the order of SymPy's dict (the order Add sums Floats in).
        let all = multinomial_order(m, n);
        let fact = |k: u32| (1..=k).fold(Integer::ONE, |acc, j| acc.mul(&Integer::from(j as i64)));
        let nf = fact(n);
        for ex in all {
            if bela_par::work::stop() {
                break;
            }
            let mut denom = Integer::ONE;
            for &k in &ex {
                denom = denom.mul(&fact(k));
            }
            let coeff = nf.div_mod_floor(&denom).0;
            let mut term = vec![self.number(Number::Integer(coeff))];
            for (g, &k) in p.iter().zip(&ex) {
                if k > 0 {
                    term.push(self.pow_(g, &self.int(k as i64)));
                }
            }
            terms.push(self.mul_(term));
        }
        self.add_(terms)
    }

    /// [`Self::multinomial`] of terms that are each a rational times
    /// commutative symbols to positive integer powers (a truncated series,
    /// say): the sum of the same terms, collected in a dictionary of
    /// exponent vectors instead of by `Add`. With exact coefficients the
    /// sum does not depend on the order its terms are added in. `None` for
    /// any other terms.
    fn multinomial_monomials(&self, p: &[Expr], n: u32) -> Option<Expr> {
        use std::collections::BTreeMap;
        let mut syms: Vec<Expr> = Vec::new();
        let mut base: Vec<(Coeff, Vec<(usize, i64)>)> = Vec::with_capacity(p.len());
        for t in p {
            let mut coeff = Coeff::int(1);
            let mut powers: Vec<(usize, i64)> = Vec::new();
            let factors = match t.node() {
                Node::Mul(xs) => &xs[..],
                _ => std::slice::from_ref(t),
            };
            for f in factors {
                let (s, k) = match f.node() {
                    Node::Number(_) => {
                        let c = Coeff::of(f).filter(Coeff::is_rational)?;
                        coeff = coeff.mul(&c);
                        continue;
                    }
                    Node::Symbol(_) => (f, 1),
                    Node::Pow([b, x]) if matches!(b.node(), Node::Symbol(_)) => {
                        let Node::Number(Number::Integer(k)) = x.node() else {
                            return None;
                        };
                        (b, k.to_i64().filter(|k| (1..1 << 32).contains(k))?)
                    }
                    _ => return None,
                };
                if s.maybe_nc() {
                    return None;
                }
                let i = match syms.iter().position(|y| y == s) {
                    // Equal symbols that are different objects would be
                    // merged under whichever one `Mul` happens to keep.
                    Some(i) if !std::sync::Arc::ptr_eq(&syms[i].0, &s.0) => return None,
                    Some(i) => i,
                    None => {
                        syms.push(s.clone());
                        syms.len() - 1
                    }
                };
                powers.push((i, k));
            }
            base.push((coeff, powers));
        }
        let vector = |powers: &[(usize, i64)]| {
            let mut v = vec![0i64; syms.len()];
            for &(i, k) in powers {
                v[i] += k;
            }
            v
        };
        let base: Vec<(Vec<i64>, Coeff)> =
            base.iter().map(|(c, ps)| (vector(ps), c.clone())).collect();
        // The result's exponents (at most n times the largest) as machine words.
        let largest = base.iter().flat_map(|(v, _)| v).copied().max().unwrap_or(0);
        if largest
            .checked_mul(i64::from(n))
            .is_none_or(|d| d >= 1 << 62)
        {
            return None;
        }
        let mut acc: BTreeMap<Vec<i64>, Coeff> = BTreeMap::new();
        let accumulate = |acc: &mut BTreeMap<Vec<i64>, Coeff>, key: Vec<i64>, term: Coeff| match acc
            .get_mut(&key)
        {
            Some(slot) => *slot = slot.add(&term),
            None => {
                acc.insert(key, term);
            }
        };
        if syms.len() <= 1 {
            // One variable: multiply out, n times, collecting as we go.
            acc.insert(vec![0; syms.len()], Coeff::int(1));
            for _ in 0..n {
                let mut next = BTreeMap::new();
                for (m, c) in &acc {
                    for (bm, bc) in &base {
                        let key = m.iter().zip(bm).map(|(a, b)| a + b).collect();
                        accumulate(&mut next, key, c.mul(bc));
                    }
                }
                acc = next;
            }
        } else {
            // The multinomial theorem, term by term as below, but with
            // numbers for the products.
            let fact: Vec<Integer> = std::iter::once(Integer::ONE)
                .chain((1..=n).scan(Integer::ONE, |f, j| {
                    *f = f.mul(&Integer::from(j as i64));
                    Some(f.clone())
                }))
                .collect();
            let powers: Vec<Vec<Coeff>> = base
                .iter()
                .map(|(_, c)| {
                    std::iter::successors(Some(Coeff::int(1)), |q| Some(q.mul(c)))
                        .take(n as usize + 1)
                        .collect()
                })
                .collect();
            for ex in multinomial_order(base.len(), n) {
                if bela_par::work::stop() {
                    break;
                }
                let mut denom = Integer::ONE;
                for &k in &ex {
                    denom = denom.mul(&fact[k as usize]);
                }
                let mut c = Coeff::Num(Number::Integer(fact[n as usize].div_mod_floor(&denom).0));
                let mut key = vec![0i64; syms.len()];
                for (i, &k) in ex.iter().enumerate() {
                    if k > 0 {
                        c = c.mul(&powers[i][k as usize]);
                        for (slot, e) in key.iter_mut().zip(&base[i].0) {
                            *slot += e * i64::from(k);
                        }
                    }
                }
                accumulate(&mut acc, key, c);
            }
        }
        acc.retain(|_, c| !c.is_zero());
        let terms = acc
            .into_iter()
            .map(|(m, c)| {
                if bela_par::work::stop() {
                    return None;
                }
                let mut factors = vec![c.expr(self)];
                for (s, k) in syms.iter().zip(m) {
                    if k != 0 {
                        factors.push(self.pow_(s, &self.int(k)));
                    }
                }
                Some(self.mul_(factors))
            })
            .collect::<Option<_>>()?;
        Some(self.add_(terms))
    }
}

/// The work to make the terms of a power one by one, as that of a product of
/// sums: a term has as many factors as there are bases in it.
fn power_work(m: usize, n: u32) -> usize {
    use super::products::{FACTOR, MOST_TERMS, TERM};
    let count = multinomial_count(m, n);
    if count > MOST_TERMS {
        return usize::MAX;
    }
    count * (TERM + FACTOR * m.min(n as usize))
}

/// The number of terms of the `n`th power of a sum of `m` terms, `usize::MAX`
/// if it is larger.
fn multinomial_count(m: usize, n: u32) -> usize {
    let (n, others) = (n as usize, m.saturating_sub(1));
    let (small, large) = (n.min(others), n.max(others));
    let mut count = 1usize;
    for k in 1..=small {
        // `count * (large + k)` is divisible by `k`.
        let Some(next) = count.checked_mul(large.saturating_add(k)) else {
            return usize::MAX;
        };
        count = next / k;
    }
    count
}

/// The most terms of a power of a noncommutative sum that are made, also where
/// the work has no limit: at 600 to 850 bytes each they take gigabytes.
const MOST_WORDS: usize = 1 << 22;

/// A number `k` such that the `n`th power of the sum of `terms` has at least
/// `k**n` terms, or 0 if none is known. Words of noncommutative symbols with
/// the same length make different products in each different order, and the
/// products of the longest words can't cancel with those of shorter ones.
fn words_that_stay_apart(terms: &[Expr]) -> usize {
    // The noncommutative factors of each term, equal neighbors as one power.
    let mut words: Vec<(u64, Vec<(Expr, u64)>)> = Vec::with_capacity(terms.len());
    for t in terms {
        let factors = match t.node() {
            Node::Mul(factors) => &factors[..],
            _ => std::slice::from_ref(t),
        };
        let (mut length, mut word) = (0u64, Vec::<(Expr, u64)>::new());
        for f in factors {
            if crate::assume::commutes(f) {
                continue;
            }
            let (symbol, k) = match f.node() {
                Node::Symbol(_) => (f, 1),
                Node::Pow([b, x]) if matches!(b.node(), Node::Symbol(_)) => {
                    let Node::Number(Number::Integer(k)) = x.node() else {
                        return 0;
                    };
                    let Some(k) = k.to_u32().filter(|k| *k > 0) else {
                        return 0;
                    };
                    (b, u64::from(k))
                }
                _ => return 0,
            };
            length += k;
            match word.last_mut() {
                Some((last, count)) if last == symbol => *count += k,
                _ => word.push((symbol.clone(), k)),
            }
        }
        words.push((length, word));
    }
    let longest = words.iter().map(|(length, _)| *length).max().unwrap_or(0);
    let longest: Vec<_> = words
        .iter()
        .filter(|(length, _)| *length == longest && longest > 0)
        .map(|(_, word)| word)
        .collect();
    // Terms with the same word could cancel each other: only the others count.
    longest
        .iter()
        .filter(|word| longest.iter().filter(|other| other == word).count() == 1)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_noncommutative_power_too_large_to_hold_stays() {
        let c = Context::new();
        let nc = |name: &str| {
            c.symbol_with(name, &[(crate::assume::Fact::Commutative, false)])
                .unwrap()
        };
        let (a, b) = (nc("A"), nc("B"));
        let sum = c.add_(vec![a.clone(), b.clone()]);
        let power = c.pow_(&sum, &c.int(1_000_000_000));
        assert_eq!(c.expand_(&power), power);
        // One noncommutative symbol: its powers collect.
        let one = c.pow_(&c.add_(vec![c.int(1), a]), &c.int(40));
        assert_eq!(sympy_args(&c.expand_(&one)).len(), 41);
        let limited = c.pow_(&sum, &c.int(16));
        let mut same = None;
        let _ = bela_par::work::limited(10_000, || same = Some(c.expand_(&limited)));
        assert_eq!(same, Some(limited));
    }

    #[test]
    fn a_power_too_large_to_hold_stays_when_work_is_limited() {
        assert_eq!(multinomial_count(3, 4), 15);
        assert_eq!(multinomial_count(1, 9), 1);
        assert_eq!(multinomial_count(12, 30), 3_159_461_968);
        let c = Context::new();
        let terms = (0..12).map(|i| c.symbol(&format!("x{i}"))).collect();
        let power = c.pow_(&c.add_(terms), &c.int(30));
        let mut same = None;
        let found = bela_par::work::limited(100_000, || same = Some(c.expand_(&power)));
        assert!(found.is_none());
        assert_eq!(same, Some(power));
    }

    #[test]
    fn the_terms_of_a_power_count_before_they_are_made() {
        let c = Context::new();
        let y = c.symbol("y");
        // Not monomials, so each term is a product of its own: 6,188 of them.
        let terms = (0..6)
            .map(|i| c.pow_(&c.symbol(&format!("x{i}")), &y))
            .collect();
        let power = c.pow_(&c.add_(terms), &c.int(12));
        let mut same = None;
        let found = bela_par::work::limited(20_000, || same = Some(c.expand_(&power)));
        assert!(found.is_none());
        assert_eq!(same, Some(power));
    }
}
