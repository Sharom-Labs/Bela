//! Wolfram result serialization, separate from the evaluator's raw native IR.
use super::*;
use bela_core::{Compound, Func, Number, Special};
use num_traits::Zero;
impl Session {
    pub(super) fn math_print(&self, v: &Value, full: bool) -> T {
        match v {
            Value::Expr(e) => self.math_expr_print(e, full),
            Value::Str(s) => T::Str(s.clone()),
            Value::Call(h, a) if h.name() == Some("SeriesData") && !full && a.len() == 6 => {
                let min = a[3].integer().unwrap_or(0);
                let max = a[4].integer().unwrap_or(0);
                let den = a[5].integer().unwrap_or(1);
                let x = self.math_print(&a[0], false);
                let zero = a[1].expr().is_ok_and(|e| e.is_zero());
                let base = if zero {
                    x
                } else {
                    T::app(
                        "Plus",
                        vec![
                            x,
                            T::app(
                                "Times",
                                vec![T::Num("-1".into()), self.math_print(&a[1], false)],
                            ),
                        ],
                    )
                };
                let power = |n: i64| {
                    if den == 1 {
                        T::Num(n.to_string())
                    } else {
                        T::app(
                            "Rational",
                            vec![T::Num(n.to_string()), T::Num(den.to_string())],
                        )
                    }
                };
                let mut terms = vec![];
                for (i, c) in a[2].args().iter().enumerate() {
                    if c.expr().is_ok_and(|e| e.is_zero()) {
                        continue;
                    }
                    let p = min + i as i64;
                    let coefficient = self.math_print(c, false);
                    if p == 0 {
                        terms.push(coefficient);
                    } else {
                        let monomial = if p == den {
                            base.clone()
                        } else {
                            T::app("Power", vec![base.clone(), power(p)])
                        };
                        if c.expr().is_ok_and(|e| e.is_one()) {
                            terms.push(monomial);
                        } else {
                            terms.push(T::app("Times", vec![coefficient, monomial]));
                        }
                    }
                }
                terms.push(T::app("Power", vec![T::app("O", vec![base]), power(max)]));
                T::app("Plus", terms)
            }
            Value::Call(h, a) => with_stack(|| {
                T::App(
                    Box::new(self.math_print(h, full)),
                    a.iter().map(|x| self.math_print(x, full)).collect(),
                )
            }),
        }
    }
    fn math_expr_print(&self, e: &Expr, full: bool) -> T {
        with_stack(|| self.math_expr_level(e, full))
    }
    fn math_expr_level(&self, e: &Expr, full: bool) -> T {
        if let Node::Symbol(s) = e.node() {
            if self.removed_names.contains_key(s.name()) {
                return self.expr_term(e);
            }
        }
        if let Some(Number::Float(f)) = e.as_number() {
            let zero = f.mpf().man.is_zero();
            let bits = f.prec();
            let p = (bits as f64 * std::f64::consts::LOG10_2 - 1.0).round() as i64;
            let mut s = if zero {
                "0.".into()
            } else if bits == 53 {
                f.value().to_string()
            } else {
                e.to_string()
            };
            if !s.contains('.') && !s.contains('e') {
                s.push('.');
            }
            let (mantissa, exponent) = s
                .split_once('e')
                .map(|(m, e)| (m.to_owned(), Some(e.to_owned())))
                .unwrap_or((s.clone(), None));
            s = if bits != 53 {
                format!("{mantissa}{}{p}.", if zero { "``" } else { "`" })
            } else {
                mantissa
            };
            if let Some(e) = exponent {
                s.push_str("*^");
                s.push_str(&e);
            }
            return T::Num(s);
        }
        if !full && matches!(e.node(), Node::Special(Special::NegativeInfinity)) {
            return T::Sym("-Infinity".into());
        }
        if full {
            let core = if let Node::Symbol(s) = e.node() {
                tier2::constant(s.name())
                    .map(|k| self.context.special(k))
                    .unwrap_or_else(|| e.clone())
            } else {
                e.clone()
            };
            if matches!(
                core.node(),
                Node::Special(
                    Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity
                )
            ) {
                return T::app(
                    "DirectedInfinity",
                    match core.node() {
                        Node::Special(Special::Infinity) => vec![T::Num("1".into())],
                        Node::Special(Special::NegativeInfinity) => vec![T::Num("-1".into())],
                        _ => vec![],
                    },
                );
            }
            if Self::native_numeric(&core)
                && !core.is_number()
                && let Ok((re, im)) = self.context.as_real_imag_pub(&core)
                && re.is_number()
                && im.is_number()
                && !im.is_zero()
            {
                return T::app(
                    "Complex",
                    vec![
                        self.math_expr_print(&re, true),
                        self.math_expr_print(&im, true),
                    ],
                );
            }
        }
        match e.node() {
            Node::Special(Special::NegativeInfinity) => T::app(
                "Times",
                vec![T::Num("-1".into()), T::Sym("Infinity".into())],
            ),
            Node::Add(a) => T::app(
                "Plus",
                a.iter().map(|e| self.math_expr_print(e, full)).collect(),
            ),
            Node::Mul(a)
                if full
                    && a.iter()
                        .any(|e| matches!(e.node(), Node::Special(Special::ImaginaryUnit)))
                    && a.iter().any(Expr::is_number) =>
            {
                let (numeric, other): (Vec<_>, Vec<_>) = a.iter().cloned().partition(|e| {
                    e.is_number() || matches!(e.node(), Node::Special(Special::ImaginaryUnit))
                });
                // A number times I has its parts above, unless the work was
                // stopped: then it is the same product again.
                if let Ok(coefficient) = self.context.mul(numeric)
                    && coefficient != *e
                {
                    let mut terms = vec![self.math_expr_print(&coefficient, full)];
                    terms.extend(other.iter().map(|e| self.math_expr_print(e, full)));
                    T::app("Times", terms)
                } else {
                    self.expr_term(e)
                }
            }
            Node::Mul(a) => T::app(
                "Times",
                a.iter().map(|e| self.math_expr_print(e, full)).collect(),
            ),
            Node::Pow(a) => T::app(
                "Power",
                a.iter().map(|e| self.math_expr_print(e, full)).collect(),
            ),
            Node::Apply(f, a) => T::app(
                f.name(),
                a.iter().map(|e| self.math_expr_print(e, full)).collect(),
            ),
            Node::Func(Func::Hyper, a) => {
                let (h, args) = math::hyper_parts(a);
                T::app(
                    h,
                    args.iter().map(|x| self.math_expr_print(x, full)).collect(),
                )
            }
            Node::Func(Func::Exp, a) if a.len() == 1 => T::app(
                "Power",
                vec![T::Sym("E".into()), self.math_expr_print(&a[0], full)],
            ),
            Node::Func(Func::Lowergamma, a) if a.len() == 2 => T::app(
                "Gamma",
                vec![
                    self.math_expr_print(&a[0], full),
                    T::Num("0".into()),
                    self.math_expr_print(&a[1], full),
                ],
            ),
            Node::Func(Func::Betainc, a) if a.len() == 4 => {
                let mut args = vec![];
                if !a[2].is_zero() {
                    args.push(self.math_expr_print(&a[2], full));
                }
                args.push(self.math_expr_print(&a[3], full));
                args.push(self.math_expr_print(&a[0], full));
                args.push(self.math_expr_print(&a[1], full));
                T::app("Beta", args)
            }
            Node::Func(Func::Piecewise, a) => {
                let mut cases = vec![];
                let mut default = T::Num("0".into());
                for pair in a {
                    if pair.args().len() != 2 {
                        continue;
                    }
                    let p = pair.args();
                    if p[1] == self.context.boolean(true) {
                        default = self.math_expr_print(&p[0], full);
                    } else {
                        cases.push(T::app(
                            "List",
                            vec![
                                self.math_expr_print(&p[0], full),
                                self.math_expr_print(&p[1], full),
                            ],
                        ));
                    }
                }
                T::app("Piecewise", vec![T::app("List", cases), default])
            }
            Node::Compound(Compound::CRootOf, a) if a.len() == 2 => {
                let polynomial = &a[0];
                let mut p = self.expr_term(polynomial);
                if let Some(x) = self.context.free_symbols(polynomial).into_iter().next() {
                    let name = x.to_string();
                    fn slot(t: &T, n: &str) -> T {
                        match t {
                            T::Sym(s) if s == n => T::app("Slot", vec![T::Num("1".into())]),
                            T::App(h, a) => {
                                T::App(Box::new(slot(h, n)), a.iter().map(|x| slot(x, n)).collect())
                            }
                            _ => t.clone(),
                        }
                    }
                    p = slot(&p, &name);
                }
                let index = a[1].to_string().parse::<i64>().unwrap_or(0) + 1;
                T::app(
                    "Root",
                    vec![T::app("Function", vec![p]), T::Num(index.to_string())],
                )
            }
            Node::Compound(Compound::Derivative, a) if !a.is_empty() => {
                if let Node::Apply(f, xs) = a[0].node()
                    && xs.len() == 1
                    && a.len() == 2
                    && a[1].args().len() == 2
                {
                    let p = a[1].args();
                    return T::App(
                        Box::new(T::App(
                            Box::new(T::app(
                                "Derivative",
                                vec![self.math_expr_print(&p[1], full)],
                            )),
                            vec![T::Sym(f.name().into())],
                        )),
                        vec![self.math_expr_print(&xs[0], full)],
                    );
                }
                T::app(
                    "D",
                    a.iter().map(|x| self.math_expr_print(x, full)).collect(),
                )
            }
            Node::Compound(k, a)
                if matches!(
                    k,
                    Compound::Sum
                        | Compound::Product
                        | Compound::Integral
                        | Compound::NonElementaryIntegral
                ) =>
            {
                T::app(
                    match k {
                        Compound::Sum => "Sum",
                        Compound::Product => "Product",
                        _ => "Integrate",
                    },
                    a.iter().map(|x| self.math_expr_print(x, full)).collect(),
                )
            }
            Node::Compound(Compound::Tuple, a) => T::app(
                "List",
                a.iter().map(|x| self.math_expr_print(x, full)).collect(),
            ),
            Node::Compound(Compound::And | Compound::Or | Compound::Not, a) => T::app(
                match e.node() {
                    Node::Compound(Compound::And, _) => "And",
                    Node::Compound(Compound::Or, _) => "Or",
                    _ => "Not",
                },
                a.iter().map(|x| self.math_expr_print(x, full)).collect(),
            ),
            Node::Compound(Compound::Contains, a) => T::app(
                "Element",
                a.iter().map(|x| self.math_expr_print(x, full)).collect(),
            ),
            Node::Func(Func::LambertW, a) if a.len() == 2 => T::app(
                "ProductLog",
                vec![
                    self.math_expr_print(&a[1], full),
                    self.math_expr_print(&a[0], full),
                ],
            ),
            Node::Func(f, a) if !matches!(f, Func::Atan2) => T::app(
                math::func_name(*f),
                a.iter().map(|x| self.math_expr_print(x, full)).collect(),
            ),
            _ => self.expr_term(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The matcher prints expressions to order them, from wherever it is on its
    /// stack.
    #[test]
    fn deep_expressions_are_printed_on_a_small_stack() {
        let s = Session::new();
        let c = s.context.clone();
        let x = c.symbol("x");
        let mut e = x.clone();
        for k in 0..60 {
            let inner = c.add_(vec![c.pow_(&e, &c.int(-1)), c.int(k + 1)]);
            e = c.func_(Func::Sin, vec![c.mul_(vec![x.clone(), inner])]);
        }
        let v = Value::Expr(e);
        let (full, input) = stacker::grow(80 * 1024, || (s.full_form(&v), s.input_form(&v)));
        assert_eq!(full.matches("Sin[").count(), 60);
        assert_eq!(input.matches("Sin[").count(), 60);
    }
}
