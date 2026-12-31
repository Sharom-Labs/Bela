//! The search for `u = N/(M*y)`, `y**n = R`, that makes the integrand a
//! rational function of `u` times `u'`.
//!
//! With `S = R*M**n`, `u' = W/(n*M*y*S)` for `W = n*N'*S - N*S'`. The integrand
//! vanishes where `u'` does, unless a pole of that rational function hides it.
//! So a factor `A` of its numerator divides `W`, a linear condition on the
//! coefficients of `N`. Every `N` found so is tried. A factor of `R` can cancel
//! one in the numerator, so `A` times such a factor is tried as well.
use crate::field::{Field, Modular, Poly};
use crate::integrand::Element;

/// The largest degree of `N`.
const DEGREE: usize = 8;
/// How many solutions of one linear system are tried.
const SOLUTIONS: usize = 3;
/// The largest degree of a rational function of `u**n`.
const COMPOSED: usize = 16;
/// Up to this many factors every product of them is tried.
const FACTORS: usize = 4;

/// How a substitution was found, which is the same in every field.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Candidate {
    /// Which factors of the numerator divide `W`; none if `N` is constant.
    pub(crate) factors: Vec<usize>,
    /// Which one of [`Problem::scales`] is `M`.
    pub(crate) scale: usize,
    pub(crate) degree: usize,
    pub(crate) solution: usize,
}

/// What the search knows of an integrand `sum(parts[j]*y**j)/denominator`.
pub(crate) struct Problem<'a, F: Field> {
    pub(crate) field: &'a F,
    pub(crate) element: &'a Element<Poly<F>>,
    pub(crate) radicand: &'a Poly<F>,
    /// The irreducible factors of all `parts`, `own` many, and those of the
    /// radicand that aren't among them.
    pub(crate) factors: &'a [Poly<F>],
    pub(crate) own: usize,
    /// The polynomials tried for `M`.
    pub(crate) scales: &'a [Poly<F>],
}

/// `sum(u**power*numerator(u**n)/denominator(u**n))`.
pub(crate) type Composed<F> = Vec<Term<F>>;

pub(crate) struct Term<F: Field> {
    pub(crate) power: usize,
    pub(crate) numerator: Poly<F>,
    pub(crate) denominator: Poly<F>,
}

impl<F: Field> Problem<'_, F> {
    fn index(&self) -> usize {
        self.element.parts.len()
    }

    /// `R*M**n` and its derivative.
    fn radicand_with(&self, scale: &Poly<F>) -> [Poly<F>; 2] {
        let k = self.field;
        let s = k.poly_mul(self.radicand, &k.power(scale, self.index()));
        let slope = k.derivative(&s);
        [s, slope]
    }

    /// The polynomials `N` of this degree at most for which `divisor` divides
    /// `W`.
    fn numerators(
        &self,
        [s, slope]: &[Poly<F>; 2],
        divisor: &Poly<F>,
        degree: usize,
    ) -> Option<Vec<Poly<F>>> {
        let k = self.field;
        let height = divisor.len() - 1;
        let columns = (0..=degree).map(|i| {
            let power = k.monomial(k.integer(1), i);
            let w = self.slope(&power, s, slope);
            let rest = k.poly_div(&w, divisor)?.1;
            let mut column = vec![k.integer(0); height - rest.len()];
            column.extend(rest);
            Some(column)
        });
        let solutions = k.kernel(&columns.collect::<Option<Vec<_>>>()?)?;
        let numerators = solutions.into_iter().take(SOLUTIONS).map(|mut v| {
            v.reverse();
            let zeros = v.iter().take_while(|c| k.is_zero(c)).count();
            v.drain(..zeros);
            v
        });
        Some(numerators.collect())
    }

    /// `W = n*N'*S - N*S'`.
    fn slope(&self, n: &Poly<F>, s: &Poly<F>, slope: &Poly<F>) -> Poly<F> {
        let k = self.field;
        let index = k.integer(self.index() as i64);
        let first = k.scaled(&k.poly_mul(&k.derivative(n), s), &index);
        k.poly_sub(&first, &k.poly_mul(n, slope))
    }

    /// `N` of a candidate found in another field.
    pub(crate) fn numerator(&self, candidate: &Candidate) -> Option<Poly<F>> {
        if candidate.factors.is_empty() {
            let degree = candidate.degree;
            return Some(self.field.monomial(self.field.integer(1), degree));
        }
        let divisor = self.divisor(&candidate.factors);
        let s = self.radicand_with(&self.scales[candidate.scale]);
        let mut found = self.numerators(&s, &divisor, candidate.degree)?;
        (candidate.solution < found.len()).then(|| found.swap_remove(candidate.solution))
    }

    fn divisor(&self, factors: &[usize]) -> Poly<F> {
        let factors: Vec<&Poly<F>> = factors.iter().map(|i| &self.factors[*i]).collect();
        self.field.product(&factors)
    }

    /// The rational function of `u = N/(M*y)` that the integrand is, if it is
    /// one, over `u'`.
    pub(crate) fn composed(&self, numerator: &Poly<F>, scale: &Poly<F>) -> Option<Composed<F>> {
        let (k, n) = (self.field, self.index());
        let [s, slope] = &self.radicand_with(scale);
        let w = self.slope(numerator, s, slope);
        if w.is_empty() {
            return None;
        }
        // `u**n`.
        let (a, b) = k.reduced(&k.power(numerator, n), s)?;
        let inner = Inner::new(k, a, b)?;
        let mut out = vec![];
        // The cheapest one to refuse comes first.
        for (j, part) in self.element.parts.iter().enumerate().rev() {
            if part.is_empty() {
                continue;
            }
            // `y**j/u'` is `u**(n - 1 - j)` times a rational function of `x`.
            let index = k.integer(n as i64);
            let above = k.product(&[part, s, s]);
            let below = k.product(&[
                &self.element.denominator,
                &k.power(scale, j),
                &w,
                &k.power(numerator, n - 1 - j),
            ]);
            let (above, below) = k.reduced(&k.scaled(&above, &index), &below)?;
            let (numerator, denominator) = inner.outer(k, &above, &below)?;
            out.push(Term {
                power: n - 1 - j,
                numerator,
                denominator,
            });
        }
        Some(out)
    }
}

/// The inner function `a/b` of a composition, `a` and `b` of different degrees:
/// `a/b + shift` is the one asked for.
struct Inner<F: Field> {
    a: Poly<F>,
    b: Poly<F>,
    shift: F::Element,
}

impl<F: Field> Inner<F> {
    fn new(k: &F, a: Poly<F>, b: Poly<F>) -> Option<Self> {
        let mut shift = k.integer(0);
        let mut a = a;
        if a.len() == b.len() {
            shift = k.quotient(a.first()?, b.first()?)?;
            a = k.poly_sub(&a, &k.scaled(&b, &shift));
        }
        (!a.is_empty()).then_some(Self { a, b, shift })
    }

    /// `p` and `q` with `p(v)/q(v) = above/below` for the inner function `v`.
    /// Both sides are in lowest terms, so that with `d` for the degree of the
    /// outer function `above = sum(p[i]*a**i*b**(d - i))`, and the degrees of
    /// these terms are all different.
    fn outer(&self, k: &F, above: &Poly<F>, below: &Poly<F>) -> Option<(Poly<F>, Poly<F>)> {
        let degree = self.a.len().max(self.b.len()) - 1;
        let whole = above.len().max(below.len()) - 1;
        if degree == 0 || whole % degree != 0 || whole / degree > COMPOSED {
            return None;
        }
        let d = whole / degree;
        let powers = |p: &Poly<F>| {
            let mut powers = vec![k.unit()];
            for i in 0..d {
                powers.push(k.poly_mul(&powers[i], p));
            }
            powers
        };
        let (a, b) = (powers(&self.a), powers(&self.b));
        let terms: Vec<Poly<F>> = (0..=d).map(|i| k.poly_mul(&a[i], &b[d - i])).collect();
        let first = self.coefficients(k, above, &terms)?;
        let second = self.coefficients(k, below, &terms)?;
        Some((self.shifted(k, first), self.shifted(k, second)))
    }

    /// The coefficients of `p` as a sum of the `terms`, highest first.
    fn coefficients(&self, k: &F, p: &Poly<F>, terms: &[Poly<F>]) -> Option<Poly<F>> {
        let mut rest = p.clone();
        let mut found = vec![k.integer(0); terms.len()];
        let mut order: Vec<usize> = (0..terms.len()).collect();
        order.sort_by_key(|i| std::cmp::Reverse(terms[*i].len()));
        for i in order {
            if rest.len() > terms[i].len() {
                return None;
            }
            if rest.len() == terms[i].len() {
                let c = k.quotient(rest.first()?, terms[i].first()?)?;
                rest = k.poly_sub(&rest, &k.scaled(&terms[i], &c));
                found[terms.len() - 1 - i] = c;
            }
        }
        if !rest.is_empty() {
            return None;
        }
        let zeros = found.iter().take_while(|c| k.is_zero(c)).count();
        found.drain(..zeros);
        Some(found)
    }

    /// `p(v - shift)`.
    fn shifted(&self, k: &F, p: Poly<F>) -> Poly<F> {
        if k.is_zero(&self.shift) {
            return p;
        }
        let step = vec![k.integer(1), k.sub(&k.integer(0), &self.shift)];
        p.iter().fold(vec![], |sum, c| {
            k.poly_add(&k.poly_mul(&sum, &step), &k.monomial(c.clone(), 0))
        })
    }
}

/// The products of factors to try: those of the numerator, the ones with the
/// most factors first, and all of them with one of the others, of which there
/// are `more`.
fn choices(count: usize, more: usize) -> Vec<Vec<usize>> {
    let all: Vec<usize> = (0..count).collect();
    let with_another = (count..count + more.min(FACTORS)).map(|i| [&all[..], &[i]].concat());
    if count > FACTORS {
        let mut out = vec![all.clone()];
        out.extend(all.iter().map(|i| vec![*i]));
        out.extend(with_another);
        return out;
    }
    let mut out: Vec<Vec<usize>> = (1..1usize << count)
        .map(|set| (0..count).filter(|i| set >> i & 1 == 1).collect())
        .collect();
    out.sort_by_key(|c| std::cmp::Reverse(c.len()));
    out.extend(with_another);
    out
}

/// The first substitution that works modulo a prime.
pub(crate) fn find(problem: &Problem<Modular>) -> Option<Candidate> {
    let k = problem.field;
    let mut choices = choices(problem.own, problem.factors.len() - problem.own);
    choices.push(vec![]);
    let mut seen: Vec<(usize, Vec<u64>)> = vec![];
    for (scale, m) in problem.scales.iter().enumerate() {
        let s = problem.radicand_with(m);
        let highest = ((s[0].len() - 1) / problem.index() + 3).min(DEGREE);
        for factors in &choices {
            let divisor = problem.divisor(factors);
            let highest = match factors.is_empty() {
                true => 1,
                false => highest.min(divisor.len()),
            };
            for degree in 0..=highest {
                let numerators = if factors.is_empty() {
                    vec![k.monomial(1, degree)]
                } else {
                    problem.numerators(&s, &divisor, degree)?
                };
                for (solution, n) in numerators.into_iter().enumerate() {
                    // Those of a lower degree come back with every higher one.
                    let monic = k.scaled(&n, &k.quotient(&1, n.first()?)?);
                    if seen.iter().any(|(i, p)| *i == scale && *p == monic) {
                        continue;
                    }
                    seen.push((scale, monic));
                    if problem.composed(&n, m).is_some() {
                        return Some(Candidate {
                            factors: factors.clone(),
                            scale,
                            degree,
                            solution,
                        });
                    }
                }
                if bela_par::work::stop() {
                    return None;
                }
            }
        }
    }
    None
}
