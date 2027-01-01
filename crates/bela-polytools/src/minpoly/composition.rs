use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MinpolyCompositionContextInternal {
    /// `_minpoly_compose(ex, x, dom)`.
    fn mp_compose(&self, ex: &Expr, x: &Expr, dom: &MinpolyDomain) -> Result<Expr>;
    fn mp_compose_guarded(&self, ex: &Expr, x: &Expr, dom: &MinpolyDomain) -> Result<Expr>;
    /// The `Mul` case of `_minpoly_compose`.
    fn mp_compose_mul(&self, ex: &Expr, x: &Expr, dom: &MinpolyDomain) -> Result<Expr>;
}

impl MinpolyCompositionContextInternal for crate::Context {
    fn mp_compose(&self, ex: &Expr, x: &Expr, dom: &MinpolyDomain) -> Result<Expr> {
        crate::recursion::nested(|| self.mp_compose_guarded(ex, x, dom))?
    }

    fn mp_compose_guarded(&self, ex: &Expr, x: &Expr, dom: &MinpolyDomain) -> Result<Expr> {
        if let Some((p, q)) = fraction(ex) {
            return Ok(self.sub_(&self.mp_m2(&self.mp_int(q), x), &self.mp_int(p)));
        }
        match ex.node() {
            Node::Special(Special::ImaginaryUnit) => {
                return Ok(self.mp_a2(&self.mp_powi(x, 2), &self.one()));
            }
            Node::Special(Special::GoldenRatio) => {
                return self.mp_poly_i64(&[1, -1, -1], x);
            }
            Node::Special(Special::TribonacciConstant) => {
                return self.mp_poly_i64(&[1, -1, -1, -1], x);
            }
            _ => {}
        }
        if dom.symbols.contains(ex) {
            return Ok(self.sub_(x, ex));
        }
        if dom.is_qq() && self.mp_is_sum_surds(ex) {
            let v = ex.clone();
            let mut ex = self.sub_(ex, x);
            loop {
                let ex1 = self.mp_separate_sq(&ex)?;
                if ex1 == ex {
                    let factors = self.mp_factor_list(&ex)?;
                    return self.mp_choose_factor(&factors, x, &v, dom);
                }
                ex = ex1;
            }
        }
        match ex.node() {
            Node::Add(_) => self.mp_add_mul(Op::Add, x, dom, &sympy_args(ex)),
            Node::Mul(_) => self.mp_compose_mul(ex, x, dom),
            Node::Pow([b, e]) => self.mp_pow(b, e, x, dom),
            Node::Func(Func::Sin, _) => self.mp_sin(ex, x),
            Node::Func(Func::Cos, _) => self.mp_cos(ex, x),
            Node::Func(Func::Tan, _) => self.mp_tan(ex, x),
            Node::Func(Func::Exp, _) => self.mp_exp(ex, x),
            // `_minpoly_rootof`: the factor of the polynomial with the root.
            Node::Compound(crate::expr::Compound::CRootOf, a) => {
                let g = crate::rootof::rootof_gen(&a[0]).ok_or_else(|| not_algebraic(ex))?;
                let p = self.xreplace1(&a[0], &g, x);
                let factors = self.mp_factor_list(&p)?;
                let qq = MinpolyDomain { symbols: vec![] };
                self.mp_choose_factor(&factors, x, ex, &qq)
            }
            _ => Err(not_algebraic(ex)),
        }
    }
    fn mp_compose_mul(&self, ex: &Expr, x: &Expr, dom: &MinpolyDomain) -> Result<Expr> {
        let f = self.gfactors(ex);
        type Items = Vec<(Expr, Expr)>;
        // `1/35 * 35**(33/35)` has the factors 1 and 35**(-2/35). Splitting off the
        // 1 would leave the same product, and go on forever.
        let (r_true, r_false): (Items, Items) =
            f.0.into_iter()
                .filter(|(b, _)| !b.is_one())
                .partition(|(b, e)| is_rational(b) && is_rational(e));
        if r_true.is_empty() || !dom.is_qq() {
            return self.mp_add_mul(Op::Mul, x, dom, &sympy_args(ex));
        }
        let ex1 = self.mul_(r_false.iter().map(|(b, e)| self.pow_(b, e)).collect());
        let mut r1 = r_true;
        let mut lcmdens = BigInt::one();
        for (_, y) in &r1 {
            lcmdens = lcmdens.lcm(&fraction(y).unwrap().1);
        }
        let neg1 = self.int(-1);
        let expn1 = match r1.iter().position(|(b, _)| *b == neg1) {
            Some(i) => r1.remove(i).1,
            None => self.zero(),
        };
        let nums: Vec<Expr> = r1
            .iter()
            .map(|(base, y)| {
                let (p, q) = fraction(y).unwrap();
                self.pow_(base, &self.mp_int((p * &lcmdens).div_floor(&q)))
            })
            .collect();
        let ex2 = self.mul_(nums);
        // Over `dom`, not over the field of the symbols of `ex1`: a symbol
        // isn't algebraic over `QQ`, with or without a rational factor.
        let mp1 = self
            .minimal_polynomial(&ex1, Some(x), true, Some(dom.clone()))?
            .0;
        let (p2, q2) = fraction(&ex2).ok_or_else(|| not_impl("non-rational ex2".into()))?;
        let lcm_e = self.mp_int(lcmdens.clone());
        let mp2 = self.sub_(
            &self.mp_m2(&self.mp_int(q2), &self.pow_(x, &lcm_e)),
            &self.mp_m2(
                &self.mp_int(p2),
                &self.pow_(&neg1, &self.mp_m2(&expn1, &lcm_e)),
            ),
        );
        let ex2 = self.mp_m2(
            &self.pow_(&neg1, &expn1),
            &self.pow_(&ex2, &self.rat(Integer::ONE, Integer::from_big(lcmdens))),
        );
        // `x**5 + 32` has the root `2*(-1)**(1/5)`, and the factor `x + 2`.
        // With a real root of the number, and a sign, it is irreducible.
        let mp2 = if fraction(&expn1).is_some_and(|(_, q)| q.is_one()) {
            mp2
        } else {
            let factors = self.mp_factor_list(&mp2)?;
            self.mp_choose_factor(&factors, x, &ex2, dom)?
        };
        self.mp_op_algebraic_element(Op::Mul, &ex1, &ex2, x, dom, Some(mp1), Some(mp2))
    }
}
