use super::*;

impl Context {
    // -- operators --

    /// `a + b` (`Expr.__add__` and Number's overrides). Unlike `Add`,
    /// number arithmetic does not first combine each operand with integer 0.
    /// In particular, Float(0) + 1 is Float(1), but Add(Float(0), 1) is 1.
    pub fn add2_(&self, a: &Expr, b: &Expr) -> Expr {
        if let (Some(x), Some(y)) = (
            Coeff::of(a).filter(Coeff::is_number_class),
            Coeff::of(b).filter(Coeff::is_number_class),
        ) {
            return x.add(&y).expr(self);
        }
        self.add_(vec![a.clone(), b.clone()])
    }

    /// `a - b` (`Expr.__sub__`).
    pub fn sub_(&self, a: &Expr, b: &Expr) -> Expr {
        let nb = self.neg_(b);
        self.add2_(a, &nb)
    }

    /// `a / b` (`Expr.__truediv__`; numbers divide directly, which gives the
    /// same result).
    pub fn div_(&self, a: &Expr, b: &Expr) -> Expr {
        if let (Some(x), Some(y)) = (
            Coeff::of(a).filter(Coeff::is_number_class),
            Coeff::of(b).filter(Coeff::is_number_class),
        ) {
            if let Some(q) = self.number_div(&x, &y) {
                return q;
            }
        }
        let denom = self.pow_(b, &self.int(-1));
        if a.is_one() {
            denom
        } else {
            self.mul_(vec![a.clone(), denom])
        }
    }

    /// `x / y` for SymPy numbers (`Number.__truediv__` and its overrides), or
    /// `None` where SymPy falls back to `Mul(x, Pow(y, -1))`.
    fn number_div(&self, x: &Coeff, y: &Coeff) -> Option<Expr> {
        use Coeff::*;
        Some(match (x, y) {
            (NaN, _) | (_, NaN) => self.nan(),
            (Inf | NegInf, Inf | NegInf) => self.nan(),
            (Inf | NegInf, _) => {
                if y.is_positive() || y.is_zero() {
                    x.expr(self)
                } else {
                    x.neg().expr(self)
                }
            }
            (Num(_), Inf | NegInf) => self.zero(),
            (Num(n), Num(d)) if n.is_exact() && d.is_exact() => {
                if d.is_zero() {
                    return Some(if n.is_zero() { self.nan() } else { self.zoo() });
                }
                self.number(
                    n.mul(
                        &Number::rational(d.as_fraction().unwrap().1, d.as_fraction().unwrap().0)
                            .unwrap(),
                    )
                    .unwrap(),
                )
            }
            (Num(n), Num(d @ Number::Float(f))) if n.is_exact() => {
                // self*(1/other), where 1/Float(0) is zoo.
                if f.is_zero() {
                    return Some(if n.is_zero() { self.nan() } else { self.zoo() });
                }
                Coeff::from_number(n.float_div(d)).expr(self)
            }
            (Num(n @ Number::Float(_)), Num(d)) if !d.is_zero() => {
                Coeff::from_number(n.float_div(d)).expr(self)
            }
            _ => return None,
        })
    }

    /// `-e` (`__neg__` of each class).
    pub fn neg_(&self, e: &Expr) -> Expr {
        if let Some(c) = Coeff::of(e) {
            return c.neg().expr(self);
        }
        match e.node() {
            // Internal callers (including _keep_coeff) need the subclass's
            // negation too, not an unevaluated Mul(-1, bounds).
            Node::Compound(crate::expr::Compound::AccumBounds, _) => {
                self.accum_neg(e).unwrap_or_else(|error| {
                    defer_error(error);
                    self.nan()
                })
            }
            // Mul.__neg__
            Node::Mul(_) => {
                let rest = self.neg_mul_args(&sympy_args(e));
                // Mul._from_args keeps the original argument order, even
                // for an unevaluated product from reflected bound division.
                self.ordered_assoc(rest, Node::Mul, 1)
            }
            // Add.__neg__ (with distribution on)
            Node::Add(_) => self.mul_(vec![self.int(-1), e.clone()]),
            // Order.__neg__
            Node::Compound(crate::expr::Compound::Order, _) => e.clone(),
            // Expr.__neg__
            _ => self.raw_mul(vec![self.int(-1), e.clone()]),
        }
    }

    /// The arguments `Mul.__neg__` gives `Mul._from_args`, for a product
    /// with arguments `args`.
    fn neg_mul_args(&self, args: &[Expr]) -> Vec<Expr> {
        let (mut c, mut rest) = match Coeff::of(&args[0]).filter(Coeff::is_number_class) {
            Some(c0) if c0.is_rational() => (c0, args[1..].to_vec()),
            Some(c0) if c0.is_negative() => {
                let mut rest = vec![c0.neg().expr(self)];
                rest.extend_from_slice(&args[1..]);
                (Coeff::int(-1), rest)
            }
            _ => (Coeff::int(1), args.to_vec()),
        };
        if !matches!(rest[0].node(), Node::Special(Special::ComplexInfinity)) {
            c = c.neg();
        }
        if !c.is_one() {
            match Coeff::of(&rest[0]).filter(Coeff::is_number_class) {
                Some(r0) => {
                    rest[0] = if c.is_minus_one() {
                        r0.neg()
                    } else {
                        r0.mul(&c)
                    }
                    .expr(self)
                }
                None => rest.insert(0, c.expr(self)),
            }
        }
        rest
    }

    /// Whether `-(-x)` is `x` itself, for a product `x`, decided on the
    /// arguments without building either negation. Only says yes when
    /// sure: a commutative product without `Subs`, whose double
    /// negation's arguments are `x`'s own arguments (the same nodes, in
    /// the same order), through an intermediate product of at least two
    /// arguments. Then `-x` is `Mul._from_args` of the first list, whose
    /// arguments are that list, and `-(-x)` is `Mul._from_args` of
    /// `x.args`, the node `x`.
    pub fn neg_neg_is_self(&self, x: &Expr) -> bool {
        if !matches!(x.node(), Node::Mul(_)) || x.maybe_nc() || x.has_subs() {
            return false;
        }
        let args = sympy_args(x);
        let once = self.neg_mul_args(&args);
        if once.len() < 2 {
            return false;
        }
        let twice = self.neg_mul_args(&once);
        twice.len() == args.len() && twice.iter().zip(args.iter()).all(|(a, b)| a.ptr_eq(b))
    }

    /// `c * e` for a number `c` (`Number.__mul__`).
    pub fn coeff_times(&self, c: &Coeff, e: &Expr) -> Expr {
        match Coeff::of(e) {
            Some(n) if n.is_number_class() && c.is_number_class() => c.mul(&n).expr(self),
            _ => self.mul_(vec![c.expr(self), e.clone()]),
        }
    }

    /// `e.could_extract_minus_sign()`.
    pub fn could_extract_minus_sign(&self, e: &Expr) -> bool {
        if let Some(c) = Coeff::of(e) {
            return c.is_number_class() && c.is_negative();
        }
        match e.node() {
            Node::Mul(_) => {
                let negative = crate::order::sympy_args_iter(e)
                    .next()
                    .and_then(Coeff::of)
                    .is_some_and(|c| c.is_number_class() && c.is_negative());
                // `self == -self` is only needed when the answer could be
                // true. Negating a commutative product of built-in nodes
                // can't fail, so skipping it otherwise is unobservable.
                if !negative && !e.maybe_nc() && !e.has_impure_opaque() {
                    return false;
                }
                // With a negative number first and no coefficient-like
                // second argument, `-self` (`Mul.__neg__`) changes the
                // leading number's sign or drops a leading -1: never `self`.
                if negative
                    && !e.maybe_nc()
                    && !e.has_impure_opaque()
                    && crate::order::sympy_args_iter(e)
                        .nth(1)
                        .is_some_and(|a| Coeff::of(a).is_none())
                {
                    return true;
                }
                negative && self.neg_(e) != *e
            }
            Node::Add(xs) => {
                let negative = xs
                    .iter()
                    .filter(|a| self.could_extract_minus_sign(a))
                    .count();
                let positive = xs.len() - negative;
                if positive != negative {
                    return positive < negative;
                }
                let mut keys = crate::order::SortKeys;
                keys.key(e) < keys.key(&self.neg_(e))
            }
            // MatMul: Mul's rule, `-self` the matrix negation.
            Node::Compound(_, a) if crate::ext::operations::is_mul(e) => {
                if crate::ext::operations::of(e)
                    .and_then(|f| f.negate(self, e))
                    .unwrap_or_else(|| Ok(self.neg_(e)))
                    .is_ok_and(|n| n == *e)
                {
                    return false;
                }
                Coeff::of(&a[0]).is_some_and(|c| c.is_number_class() && c.is_negative())
            }
            // MatAdd: `_could_extract_minus_sign`.
            Node::Compound(_, xs) if crate::ext::operations::is_add(e) => {
                let negative = xs
                    .iter()
                    .filter(|a| self.could_extract_minus_sign(a))
                    .count();
                let positive = xs.len() - negative;
                if positive != negative {
                    return positive < negative;
                }
                let Ok(n) = crate::ext::operations::of(e)
                    .and_then(|f| f.negate(self, e))
                    .unwrap_or_else(|| Ok(self.neg_(e)))
                else {
                    return false;
                };
                let mut keys = crate::order::SortKeys;
                keys.key(e) < keys.key(&n)
            }
            _ => false,
        }
    }
}
