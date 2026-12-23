//! Expressions as functions of one trig or hyperbolic function.
//!
//! Every algebraic expression in the six functions of multiples of `v` can
//! be written `p + q*w`, where `p` and `q` depend on the chosen function `t`
//! and `w^2` is a rational function of `t`: for `t = sin(v)`, `w = cos(v)`
//! and `w^2 = 1 - t^2`. The expression is a function of `t` when `q` is zero,
//! and `p` is then its form in `t`. Rubi states this as a set of parity
//! predicates followed by a separate substitution.
use bela_core::{Context, Expr, Func, Node};
use num_traits::ToPrimitive;

use crate::Fail;
use crate::eval::{free_of, int_of, is_zero, rat_of};

fn eng(e: bela_core::Error) -> Fail {
    Fail::Engine(e)
}

/// `p + q*w`; `None` for a zero `q`.
#[derive(Clone)]
struct Pair {
    p: Expr,
    q: Option<Expr>,
}

struct Field<'a> {
    c: &'a Context,
    x: &'a Expr,
    /// The new variable, and the argument of the chosen function.
    t: &'a Expr,
    v: &'a Expr,
    square: Expr,
    /// Sine and cosine (or hyperbolic sine and cosine) of `v`.
    sine: Pair,
    cosine: Pair,
    hyperbolic: bool,
    pure_heads: Option<[Func; 2]>,
}

pub(crate) fn is_field_function(f: Func) -> bool {
    use Func::*;
    matches!(
        f,
        Sin | Cos | Tan | Cot | Sec | Csc | Sinh | Cosh | Tanh | Coth | Sech | Csch
    )
}

const LARGEST_MULTIPLE: i64 = 12;
const LARGEST_POWER: i64 = 24;

impl Field<'_> {
    fn pair(&self, p: Expr, q: Expr) -> Result<Pair, Fail> {
        let zero = is_zero(self.c, &q)?;
        Ok(Pair {
            p,
            q: (!zero).then_some(q),
        })
    }

    fn add(&self, a: &Pair, b: &Pair) -> Result<Pair, Fail> {
        let c = self.c;
        let p = c.add(vec![a.p.clone(), b.p.clone()]).map_err(eng)?;
        match (&a.q, &b.q) {
            (None, None) => Ok(Pair { p, q: None }),
            (Some(q), None) | (None, Some(q)) => Ok(Pair {
                p,
                q: Some(q.clone()),
            }),
            (Some(q), Some(r)) => self.pair(p, c.add(vec![q.clone(), r.clone()]).map_err(eng)?),
        }
    }

    fn mul(&self, a: &Pair, b: &Pair) -> Result<Pair, Fail> {
        let c = self.c;
        let times = |fs: Vec<Expr>| c.mul(fs).map_err(eng);
        let p = times(vec![a.p.clone(), b.p.clone()])?;
        match (&a.q, &b.q) {
            (None, None) => Ok(Pair { p, q: None }),
            (Some(q), None) => self.pair(p, times(vec![q.clone(), b.p.clone()])?),
            (None, Some(q)) => self.pair(p, times(vec![q.clone(), a.p.clone()])?),
            (Some(q), Some(r)) => {
                let square = times(vec![q.clone(), r.clone(), self.square.clone()])?;
                let cross = c
                    .add(vec![
                        times(vec![a.p.clone(), r.clone()])?,
                        times(vec![q.clone(), b.p.clone()])?,
                    ])
                    .map_err(eng)?;
                self.pair(c.add(vec![p, square]).map_err(eng)?, cross)
            }
        }
    }

    fn inverse(&self, a: &Pair) -> Result<Option<Pair>, Fail> {
        let c = self.c;
        let reciprocal = |e: &Expr| c.pow(e, &c.integer(-1)).map_err(eng);
        let Some(q) = &a.q else {
            if is_zero(c, &a.p)? {
                return Ok(None);
            }
            return Ok(Some(Pair {
                p: reciprocal(&a.p)?,
                q: None,
            }));
        };
        if is_zero(c, &a.p)? {
            // 1/(q w) = w/(q w^2)
            let q = reciprocal(&c.mul(vec![q.clone(), self.square.clone()]).map_err(eng)?)?;
            return self.pair(c.integer(0), q).map(Some);
        }
        let norm = c
            .sub(
                &c.pow(&a.p, &c.integer(2)).map_err(eng)?,
                &c.mul(vec![
                    c.pow(q, &c.integer(2)).map_err(eng)?,
                    self.square.clone(),
                ])
                .map_err(eng)?,
            )
            .map_err(eng)?;
        if is_zero(c, &norm)? {
            return Ok(None);
        }
        let norm = reciprocal(&norm)?;
        let p = c.mul(vec![a.p.clone(), norm.clone()]).map_err(eng)?;
        let q = c.mul(vec![c.integer(-1), q.clone(), norm]).map_err(eng)?;
        self.pair(p, q).map(Some)
    }

    fn power(&self, base: &Pair, n: i64) -> Result<Option<Pair>, Fail> {
        let c = self.c;
        if base.q.is_none() {
            return Ok(Some(Pair {
                p: c.pow(&base.p, &c.integer(n)).map_err(eng)?,
                q: None,
            }));
        }
        if n.abs() > LARGEST_POWER {
            return Ok(None);
        }
        let mut out = Pair {
            p: c.integer(1),
            q: None,
        };
        for _ in 0..n.abs() {
            out = self.mul(&out, base)?;
        }
        if n < 0 {
            self.inverse(&out)
        } else {
            Ok(Some(out))
        }
    }

    /// Sine and cosine of `n*v` for `n >= 0`, by the addition formulas.
    fn multiple(&self, n: i64) -> Result<(Pair, Pair), Fail> {
        let c = self.c;
        let mut sine = Pair {
            p: c.integer(0),
            q: None,
        };
        let mut cosine = Pair {
            p: c.integer(1),
            q: None,
        };
        let sign = Pair {
            p: c.integer(if self.hyperbolic { 1 } else { -1 }),
            q: None,
        };
        for _ in 0..n {
            let next = self.add(
                &self.mul(&sine, &self.cosine)?,
                &self.mul(&cosine, &self.sine)?,
            )?;
            cosine = self.add(
                &self.mul(&cosine, &self.cosine)?,
                &self.mul(&sign, &self.mul(&sine, &self.sine)?)?,
            )?;
            sine = next;
        }
        Ok((sine, cosine))
    }

    fn function(&self, f: Func, arg: &Expr) -> Result<Option<Pair>, Fail> {
        let circular = matches!(
            f,
            Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc
        );
        let hyperbolic = matches!(
            f,
            Func::Sinh | Func::Cosh | Func::Tanh | Func::Coth | Func::Sech | Func::Csch
        );
        if !(if self.hyperbolic {
            hyperbolic
        } else {
            circular
        }) {
            return Ok(None);
        }
        let c = self.c;
        let ratio = c
            .cancel(&c.div(arg, self.v).map_err(eng)?, &[])
            .map_err(eng)?;
        let Some(n) = int_of(&ratio).and_then(|n| n.to_i64()) else {
            return Ok(None);
        };
        if n == 0 || n.abs() > LARGEST_MULTIPLE {
            return Ok(None);
        }
        if self
            .pure_heads
            .is_some_and(|heads| n != 1 || !heads.contains(&f))
        {
            return Ok(None);
        }
        let (mut sine, cosine) = self.multiple(n.abs())?;
        if n < 0 {
            sine = self.mul(
                &sine,
                &Pair {
                    p: c.integer(-1),
                    q: None,
                },
            )?;
        }
        let quotient = |a: &Pair, b: &Pair| -> Result<Option<Pair>, Fail> {
            match self.inverse(b)? {
                Some(b) => self.mul(a, &b).map(Some),
                None => Ok(None),
            }
        };
        match f {
            Func::Sin | Func::Sinh => Ok(Some(sine)),
            Func::Cos | Func::Cosh => Ok(Some(cosine)),
            Func::Tan | Func::Tanh => quotient(&sine, &cosine),
            Func::Cot | Func::Coth => quotient(&cosine, &sine),
            Func::Sec | Func::Sech => self.inverse(&cosine),
            _ => self.inverse(&sine),
        }
    }

    fn convert(&self, u: &Expr) -> Result<Option<Pair>, Fail> {
        bela_core::interrupt::check_work().map_err(eng)?;
        let c = self.c;
        if free_of(u, self.x) {
            return Ok(Some(Pair {
                p: u.clone(),
                q: None,
            }));
        }
        match u.node() {
            Node::Add(terms) => {
                let mut sum = Pair {
                    p: c.integer(0),
                    q: None,
                };
                for term in terms.iter() {
                    let Some(term) = self.convert(term)? else {
                        return Ok(None);
                    };
                    sum = self.add(&sum, &term)?;
                }
                Ok(Some(sum))
            }
            Node::Mul(factors) => {
                let mut product = Pair {
                    p: c.integer(1),
                    q: None,
                };
                for factor in factors.iter() {
                    let Some(factor) = self.convert(factor)? else {
                        return Ok(None);
                    };
                    product = self.mul(&product, &factor)?;
                }
                Ok(Some(product))
            }
            Node::Pow([base, exponent]) => {
                let Some(base) = self.convert(base)? else {
                    return Ok(None);
                };
                if let Some(n) = int_of(exponent).and_then(|n| n.to_i64()) {
                    return self.power(&base, n);
                }
                let Some(exponent) = self.convert(exponent)? else {
                    return Ok(None);
                };
                if base.q.is_some() || exponent.q.is_some() {
                    return Ok(None);
                }
                Ok(Some(Pair {
                    p: c.pow(&base.p, &exponent.p).map_err(eng)?,
                    q: None,
                }))
            }
            Node::Func(f, args) => {
                if args.len() == 1
                    && let Some(found) = self.function(*f, &args[0])?
                {
                    return Ok(Some(found));
                }
                let mut new = Vec::with_capacity(args.len());
                for a in args.iter() {
                    match self.convert(a)? {
                        Some(Pair { p, q: None }) => new.push(p),
                        _ => return Ok(None),
                    }
                }
                Ok(Some(Pair {
                    p: c.rebuild(u.node(), new).map_err(eng)?,
                    q: None,
                }))
            }
            _ => Ok(None),
        }
    }
}

/// `u` as a function of `f(v)`, written with `t` in place of `f(v)`, or
/// `None` if this method doesn't find one. With `pure`, `u` may contain only
/// `f(v)` and its reciprocal function.
pub(crate) fn as_function_of(
    c: &Context,
    u: &Expr,
    f: Func,
    v: &Expr,
    x: &Expr,
    t: &Expr,
    pure: bool,
) -> Result<Option<Expr>, Fail> {
    let one = c.integer(1);
    let t_square = c.pow(t, &c.integer(2)).map_err(eng)?;
    let minus = |a: &Expr, b: &Expr| c.sub(a, b).map_err(eng);
    let plus = |a: &Expr, b: &Expr| c.add(vec![a.clone(), b.clone()]).map_err(eng);
    let reciprocal = |a: Expr| c.pow(&a, &c.integer(-1)).map_err(eng);
    let plain = Pair {
        p: t.clone(),
        q: None,
    };
    let other = Pair {
        p: c.integer(0),
        q: Some(one.clone()),
    };
    let scaled = Pair {
        p: c.integer(0),
        q: Some(t.clone()),
    };
    // For the reciprocal functions the new variable is 1/sin or 1/cos.
    let inverted = Pair {
        p: reciprocal(t.clone())?,
        q: None,
    };
    let inverted_square = reciprocal(t_square.clone())?;
    let (square, sine, cosine, hyperbolic, heads) = match f {
        Func::Sin => (
            minus(&one, &t_square)?,
            plain,
            other,
            false,
            [Func::Sin, Func::Csc],
        ),
        Func::Cos => (
            minus(&one, &t_square)?,
            other,
            plain,
            false,
            [Func::Cos, Func::Sec],
        ),
        Func::Csc => (
            minus(&one, &inverted_square)?,
            inverted,
            other,
            false,
            [Func::Sin, Func::Csc],
        ),
        Func::Sec => (
            minus(&one, &inverted_square)?,
            other,
            inverted,
            false,
            [Func::Cos, Func::Sec],
        ),
        Func::Tan => (
            reciprocal(plus(&one, &t_square)?)?,
            scaled,
            other,
            false,
            [Func::Tan, Func::Cot],
        ),
        Func::Cot => (
            reciprocal(plus(&one, &t_square)?)?,
            other,
            scaled,
            false,
            [Func::Cot, Func::Cot],
        ),
        Func::Sinh => (
            plus(&one, &t_square)?,
            plain,
            other,
            true,
            [Func::Sinh, Func::Csch],
        ),
        Func::Cosh => (
            minus(&t_square, &one)?,
            other,
            plain,
            true,
            [Func::Cosh, Func::Sech],
        ),
        Func::Csch => (
            plus(&one, &inverted_square)?,
            inverted,
            other,
            true,
            [Func::Sinh, Func::Csch],
        ),
        Func::Sech => (
            minus(&inverted_square, &one)?,
            other,
            inverted,
            true,
            [Func::Cosh, Func::Sech],
        ),
        Func::Tanh => (
            reciprocal(minus(&one, &t_square)?)?,
            scaled,
            other,
            true,
            [Func::Tanh, Func::Coth],
        ),
        Func::Coth => (
            reciprocal(minus(&t_square, &one)?)?,
            other,
            scaled,
            true,
            [Func::Coth, Func::Coth],
        ),
        _ => return Ok(None),
    };
    let field = Field {
        c,
        x,
        t,
        v,
        square,
        sine,
        cosine,
        hyperbolic,
        pure_heads: pure.then_some(heads),
    };
    debug_assert!(free_of(field.t, x) || field.t == x);
    match field.convert(u)? {
        Some(Pair { p, q: None }) => Ok(Some(p)),
        _ => Ok(None),
    }
}

/// `u` with every occurrence of `generator` replaced by `t`, or `None` if
/// `x` occurs anywhere else.
pub(crate) fn replace_generator(
    c: &Context,
    u: &Expr,
    generator: &Expr,
    x: &Expr,
    t: &Expr,
) -> Result<Option<Expr>, Fail> {
    if u == generator {
        return Ok(Some(t.clone()));
    }
    if free_of(u, x) {
        return Ok(Some(u.clone()));
    }
    if u == x || u.args().is_empty() {
        return Ok(None);
    }
    let base_and_exponent = |e: &Expr| match e.node() {
        Node::Pow([b, n]) => (b.clone(), rat_of(n)),
        _ => (e.clone(), rat_of(&c.integer(1))),
    };
    if let (Node::Pow(_), (gb, Some(gn))) = (u.node(), base_and_exponent(generator))
        && let (ub, Some(un)) = base_and_exponent(u)
        && ub == gb
        && (&un / &gn).is_integer()
    {
        let n = crate::eval::rat_expr(c, &(un / gn))?;
        return c.pow(t, &n).map(Some).map_err(eng);
    }
    let mut args = Vec::with_capacity(u.args().len());
    for a in u.args() {
        match replace_generator(c, a, generator, x, t)? {
            Some(a) => args.push(a),
            None => return Ok(None),
        }
    }
    c.rebuild(u.node(), args).map(Some).map_err(eng)
}

/// The common argument of all trig functions in `u`, a linear function of
/// `x` of which every argument is an integer multiple; Rubi's
/// `FunctionOfTrig`. `None` if there is none.
pub(crate) fn common_argument(
    c: &Context,
    u: &Expr,
    x: &Expr,
    hyperbolic: bool,
) -> Result<Option<Expr>, Fail> {
    fn visit(
        c: &Context,
        u: &Expr,
        x: &Expr,
        hyperbolic: bool,
        found: &mut Option<Expr>,
    ) -> Result<bool, Fail> {
        if free_of(u, x) {
            return Ok(true);
        }
        if u == x {
            return Ok(false);
        }
        if let Node::Func(f, args) = u.node() {
            let circular = matches!(
                f,
                Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc
            );
            let hyper = matches!(
                f,
                Func::Sinh | Func::Cosh | Func::Tanh | Func::Coth | Func::Sech | Func::Csch
            );
            if if hyperbolic { hyper } else { circular }
                && crate::eval::poly_degree(&args[0], x) == Some(1)
            {
                let Some(old) = found.clone() else {
                    *found = Some(args[0].clone());
                    return Ok(true);
                };
                let ratio = c
                    .cancel(&c.div(&old, &args[0]).map_err(eng)?, &[])
                    .map_err(eng)?;
                let Some(ratio) = rat_of(&ratio) else {
                    return Ok(false);
                };
                *found = Some(
                    c.expand(
                        &c.div(
                            &old,
                            &c.integer(bela_core::Integer::from(ratio.numer().clone())),
                        )
                        .map_err(eng)?,
                    )
                    .map_err(eng)?,
                );
                return Ok(true);
            }
        }
        for a in u.args() {
            if !visit(c, a, x, hyperbolic, found)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    let mut found = None;
    Ok(if visit(c, u, x, hyperbolic, &mut found)? {
        found
    } else {
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(c: &Context, s: &str) -> Expr {
        bela_parsing::sympy::parse_expr(c, s).unwrap()
    }

    /// Substituting the function back must give the original value at a
    /// point, and the parity rules decide which expressions are found.
    #[test]
    fn substitution_preserves_the_value() {
        bela_engine::install_all();
        let c = Context::new();
        let (x, t) = (c.symbol("x"), c.symbol("t"));
        let v = parse(&c, "2*x+1");
        let point = parse(&c, "3/7");
        for (f, u, found) in [
            (Func::Sin, "cos(2*x+1)**2/(3+sin(6*x+3))", true),
            (Func::Sin, "tan(2*x+1)**2+cos(4*x+2)", true),
            (Func::Sin, "cos(2*x+1)", false),
            (Func::Sin, "sin(4*x+2)*cos(2*x+1)", true),
            (Func::Cos, "sin(4*x+2)*tan(2*x+1)*exp(sec(2*x+1))", true),
            (Func::Cos, "sin(2*x+1)", false),
            (Func::Tan, "1/(2+sin(4*x+2))", true),
            (Func::Tan, "sin(2*x+1)*cos(2*x+1)**3", true),
            (Func::Tan, "sin(2*x+1)", false),
            (Func::Cot, "1/(2+3*sin(2*x+1)**2)", true),
            (Func::Sinh, "cosh(2*x+1)**4/(1+csch(2*x+1))", true),
            (Func::Cosh, "sinh(2*x+1)*tanh(2*x+1)", true),
            (Func::Tanh, "1/(3+cosh(4*x+2))", true),
            (Func::Tanh, "x*tanh(2*x+1)", false),
        ] {
            let u = parse(&c, u);
            let result = as_function_of(&c, &u, f, &v, &x, &t, false).unwrap();
            assert_eq!(result.is_some(), found, "{f:?} {u}");
            let Some(result) = result else { continue };
            assert!(free_of(&result, &x));
            let back = c
                .subs(&result, &t, &c.func(f, std::slice::from_ref(&v)).unwrap())
                .unwrap();
            let difference = c.subs(&c.sub(&back, &u).unwrap(), &x, &point).unwrap();
            let (re, im) = crate::eval::numeric(&c, &difference).unwrap();
            assert!(re.abs() + im.abs() < 1e-9, "{f:?} {u}: {difference}");
        }
    }

    #[test]
    fn the_common_argument_divides_every_argument() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let common = |s: &str| common_argument(&c, &parse(&c, s), &x, false).unwrap();
        assert_eq!(common("sin(4*x)+cos(6*x)"), Some(parse(&c, "2*x")));
        assert_eq!(
            common("sin(a+b*x)/cos(2*a+2*b*x)"),
            Some(parse(&c, "a+b*x"))
        );
        assert_eq!(common("sin(x)+cos(pi*x)"), None);
        assert_eq!(common("x*sin(x)"), None);
        assert_eq!(common("exp(3)"), None);
    }
}
