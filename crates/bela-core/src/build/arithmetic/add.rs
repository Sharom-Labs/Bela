//! `Add(*args)`: `AssocOp.__new__` and `Add.flatten`.

use super::OrderedMap;
use super::num::Coeff;
use crate::assume::facts;
use crate::expr::{Context, Expr, Node, Special};

impl Context {
    /// `Add(*args)`.
    pub fn add_(&self, args: Vec<Expr>) -> Expr {
        super::assoc_memo::memo(self, 0, args, |args| self.add_uncached(args))
    }

    pub(super) fn add_uncached(&self, args: Vec<Expr>) -> Expr {
        self.add_uncached_postprocess(args, true)
    }

    pub(super) fn add_uncached_postprocess(&self, args: Vec<Expr>, postprocess: bool) -> Expr {
        // AssocOp.__new__ drops the identity (the integer 0, not 0.0).
        let mut args: Vec<Expr> = args.into_iter().filter(|a| !a.is_zero()).collect();
        // `Add.flatten` adds a tensor expression to the coefficient.
        if postprocess
            && args.len() > 1
            && let Some(family) =
                crate::ext::postprocessor(&args, crate::ext::flags::ADD_POSTPROCESS)
        {
            return family.postprocess_add(self, args).unwrap_or_else(|e| {
                super::defer_error(e);
                self.nan()
            });
        }
        let flatten = args.len() > 1;
        let result = match args.len() {
            0 => self.zero(),
            1 => args.pop().unwrap(),
            _ => match self.accum_add_flatten(&args) {
                Some(r) => r,
                None => {
                    let sum = self.add_flatten(args);
                    if postprocess {
                        crate::ext::native_vector::post_add(self, sum)
                    } else {
                        sum
                    }
                }
            },
        };
        if flatten && matches!(result.node(), Node::Add(_)) {
            self.evaluated_assoc(result)
        } else {
            result
        }
    }

    /// `Add.flatten`.
    fn add_flatten(&self, seq: Vec<Expr>) -> Expr {
        if seq.len() == 2 {
            let (mut a, mut b) = (&seq[0], &seq[1]);
            if is_rational(b) {
                std::mem::swap(&mut a, &mut b);
            }
            if is_rational(a) && matches!(b.node(), Node::Mul(_)) {
                return self.raw_add(vec![a.clone(), b.clone()]);
            }
        }
        // A nested sum's terms are flattened in SymPy's argument order,
        // which only shows when float (or infinite) coefficients are
        // rounded together, or in the order of `O` terms. Try the stored
        // order first, which needs no sort, and redo it when those occur.
        if self.options().flatten && seq.iter().any(|a| matches!(a.node(), Node::Add(_))) {
            if let Some(r) = self.add_flatten_in(seq.clone(), false) {
                return r;
            }
        }
        self.add_flatten_in(seq, true).expect("ordered flatten")
    }

    /// `Add.flatten`, with nested sums in SymPy's order when `sorted`;
    /// otherwise `None` once the order could matter.
    fn add_flatten_in(&self, mut seq: Vec<Expr>, sorted: bool) -> Option<Expr> {
        let nan = || Some(self.nan());
        // term -> coefficient
        let mut terms: OrderedMap<Coeff> = OrderedMap::new();
        // a Number or zoo, always in slot 0
        let mut coeff = Coeff::int(0);
        // Order terms, in the order seen
        let mut orders: Vec<Expr> = Vec::new();
        let mut i = 0;
        while i < seq.len() {
            let o = seq[i].clone();
            i += 1;
            let (c, s) = match Coeff::of(&o) {
                Some(Coeff::Zoo) => {
                    if !sorted {
                        return None;
                    }
                    if coeff.is_finite() == Some(false) {
                        return nan();
                    }
                    coeff = Coeff::Zoo;
                    continue;
                }
                Some(n) => {
                    if !sorted && !n.is_rational() {
                        return None;
                    }
                    if n == Coeff::NaN || (coeff == Coeff::Zoo && n.is_finite() == Some(false)) {
                        return nan();
                    }
                    if coeff.is_number_class() {
                        coeff = coeff.add(&n);
                        if coeff == Coeff::NaN {
                            return nan();
                        }
                    }
                    continue;
                }
                None => match o.node() {
                    Node::Compound(crate::expr::Compound::Order, _) => {
                        if !sorted {
                            return None;
                        }
                        orders.push(o);
                        continue;
                    }
                    _ if crate::opaque::assoc_is_mul(&o) == Some(false)
                        && self.options().flatten =>
                    {
                        if sorted {
                            seq.extend(crate::order::sympy_args_iter(&o).cloned());
                        } else {
                            seq.extend(o.args().iter().cloned());
                        }
                        continue;
                    }
                    Node::Mul(_) => self.as_coeff_mul(&o),
                    Node::Pow(_) => {
                        // An unevaluated power of a number, such as 2**3.
                        let (b, e) = self.as_base_exp(&o);
                        let numeric_base = Coeff::of(&b).is_some_and(|c| c.is_number_class());
                        let rational_exp = Coeff::of(&e).filter(Coeff::is_rational);
                        if numeric_base
                            && rational_exp.is_some_and(|x| x.is_integer() || x.is_negative())
                        {
                            // Only materialize powers that fit the implicit
                            // numeric-work budget; otherwise keep the term.
                            let p = self.assoc_pow(&b, &e);
                            if p != o {
                                seq.push(p);
                                continue;
                            }
                        }
                        (Coeff::int(1), o)
                    }
                    _ => (Coeff::int(1), o),
                },
            };
            if !sorted && !c.is_rational() {
                return None;
            }
            // Only a sum of coefficients is known to make the result nan:
            // a first coefficient of nan (from `nan*x` kept unevaluated)
            // becomes a term `Mul(nan, s)`.
            let mut fresh = false;
            let slot = terms.entry(&s, || {
                fresh = true;
                Coeff::int(0)
            });
            if fresh {
                *slot = c;
            } else {
                *slot = slot.add(&c);
                if *slot == Coeff::NaN {
                    return nan();
                }
            }
        }

        let mut newseq: Vec<Expr> = Vec::with_capacity(terms.entries.len() + 1);
        for (s, c) in terms.entries {
            if c.is_zero() {
                continue;
            }
            if c.is_one() {
                newseq.push(s);
                continue;
            }
            newseq.push(match s.node() {
                // `s._new_rawargs(*((c,) + s.args))`: Mul keeps its
                // arguments in order, so prepend c. When `s` has leading
                // numbers of its own (an unevaluated factor such as
                // `-1` in `Mul(-1, I**(3/2))`) or a given order, the raw
                // product keeps the order given rather than sorting its
                // numbers together.
                Node::Mul(xs) => {
                    let mut args = Vec::with_capacity(xs.len() + 1);
                    args.push(c.expr(self));
                    args.extend(crate::order::sympy_args_iter(&s).cloned());
                    if s.is_ordered() || xs.iter().any(crate::order::is_leading_factor) {
                        self.ordered_assoc(args, Node::Mul, 1)
                    } else {
                        self.raw_mul(args)
                    }
                }
                Node::Add(_) => self.raw_mul(vec![c.expr(self), s]),
                _ => self.mul_(vec![c.expr(self), s]),
            });
        }

        match coeff {
            Coeff::Inf => newseq.retain(|f| {
                let f = facts(f);
                !(f.extended_nonnegative() == Some(true) || f.real() == Some(true))
            }),
            Coeff::NegInf => newseq.retain(|f| {
                let f = facts(f);
                !(f.extended_nonpositive() == Some(true) || f.real() == Some(true))
            }),
            Coeff::Zoo => newseq.retain(|t| {
                let f = facts(t);
                !(f.finite() == Some(true) && f.extended_real().is_some())
            }),
            _ => {}
        }
        if !orders.is_empty() {
            // x + O(x) -> O(x), 1 + O(1) -> O(1)
            match self.add_absorb_orders(orders, newseq, &coeff.expr(self)) {
                Ok((ns, drop_coeff)) => {
                    newseq = ns;
                    if drop_coeff {
                        coeff = Coeff::int(0);
                    }
                }
                Err(e) => {
                    super::defer_error(e);
                    return nan();
                }
            }
        }
        if !coeff.is_exact_zero() {
            // `_addsort(newseq); newseq.insert(0, coeff)`: a term that
            // evaluated to a number (`-1*x**0.0`) sorts among the terms,
            // after the coefficient, not with it by value.
            if newseq.iter().any(|t| matches!(t.node(), Node::Number(_))) {
                let mut args = vec![coeff.expr(self)];
                match newseq.len() {
                    1 => args.extend(newseq),
                    _ => args.extend(crate::order::sympy_args(&self.raw_add(newseq))),
                }
                return Some(self.ordered_assoc(args, Node::Add, 0));
            }
            newseq.push(coeff.expr(self));
        }
        Some(self.raw_add(newseq))
    }
}

/// SymPy's `is_Rational`: an exact integer or fraction.
pub(crate) fn is_rational(e: &Expr) -> bool {
    matches!(e.node(), Node::Number(n) if n.is_exact())
}

pub(crate) fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(x) if *x == s)
}
