//! Taylor jets of an analytic expression on the line t -> t * ratios.
//! Slot k is an exact homogeneous polynomial of total degree k in the
//! ratios. No directional limit or SymPy-style Order manipulation is used.
use std::collections::{BTreeMap, HashMap};

use num_traits::{ToPrimitive, Zero};
use bela_core::assume::facts;
use bela_core::traverse::post_order_objects;
use bela_core::{Context, Error, Expr, Func, Node, Result};

use crate::summation::power::exact_rational;

use super::{MAX_AXES, MAX_MONOMIALS};

pub(super) struct Jet {
    pub terms: Vec<Expr>,
    // A known upper degree, or None for a possibly infinite jet.
    pub degree: Option<usize>,
}

struct Algebra<'a> {
    c: &'a Context,
    cut: usize,
}

fn undecided() -> Error {
    Error::Unsupported(
        "could not establish a joint analytic Taylor germ at the small-ratio origin".into(),
    )
}

impl<'a> Algebra<'a> {
    fn constant(&self, e: Expr) -> Jet {
        Jet {
            terms: vec![e],
            degree: Some(0),
        }
    }

    fn integer(&self, n: usize) -> Expr {
        self.c.int_(n as i64)
    }

    fn at<'j>(&self, a: &'j Jet, k: usize) -> Option<&'j Expr> {
        a.terms.get(k).filter(|e| !e.is_zero())
    }

    fn add(&self, jets: &[&Jet]) -> Result<Jet> {
        let degree = jets.iter().try_fold(0, |m, a| Some(m.max(a.degree?)));
        let len = jets.iter().map(|a| a.terms.len()).max().unwrap_or(1);
        let terms = (0..len)
            .map(|k| {
                self.c.add(
                    jets.iter()
                        .filter_map(|a| self.at(a, k))
                        .cloned()
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Result<_>>()?;
        Ok(Jet { terms, degree })
    }

    fn mul(&self, a: &Jet, b: &Jet) -> Result<Jet> {
        let len = (a.terms.len() + b.terms.len() - 1).min(self.cut + 1);
        let terms = (0..len)
            .map(|k| {
                let terms = (0..=k)
                    .filter_map(|j| Some((self.at(a, j)?, self.at(b, k - j)?)))
                    .map(|(a, b)| self.c.mul([a.clone(), b.clone()]))
                    .collect::<Result<Vec<_>>>()?;
                self.c.add(terms)
            })
            .collect::<Result<_>>()?;
        let degree = a.degree.zip(b.degree).map(|(a, b)| a.saturating_add(b));
        Ok(Jet { terms, degree })
    }

    fn natural_power(&self, a: &Jet, n: u32) -> Result<Jet> {
        if n == 0 {
            return Ok(self.constant(self.c.one()));
        }
        if n == 1 {
            return Ok(Jet {
                terms: a.terms.clone(),
                degree: a.degree,
            });
        }
        let half = self.natural_power(a, n / 2)?;
        let even = self.mul(&half, &half)?;
        if n % 2 == 0 {
            Ok(even)
        } else {
            self.mul(&even, a)
        }
    }

    fn power(&self, a: &Jet, p: &Jet) -> Result<Jet> {
        let b0 = &a.terms[0];
        if let Some(exact) = (p.degree == Some(0))
            .then(|| exact_rational(&p.terms[0]))
            .flatten()
        {
            if exact.is_integer() && exact >= num_rational::BigRational::zero() {
                return self.natural_power(
                    a,
                    exact
                        .to_integer()
                        .to_u32()
                        .filter(|&n| n <= 256)
                        .ok_or_else(|| {
                            Error::Unsupported(
                                "joint Taylor exponent exceeds the power budget".into(),
                            )
                        })?,
                );
            }
            if if exact.is_integer() {
                facts(b0).zero() == Some(false)
            } else {
                facts(b0).positive() == Some(true)
            } {
                // B F' = p B' F, with F(0) = B(0)^p.
                let mut terms = vec![self.c.pow(b0, &p.terms[0])?];
                let factor = self.c.add([p.terms[0].clone(), self.c.one()])?;
                for k in 1..=self.cut {
                    let mut sum = Vec::new();
                    for j in 1..=k {
                        if let Some(bj) = self.at(a, j)
                            && !terms[k - j].is_zero()
                        {
                            let scale = self.c.sub(
                                &self.c.mul([factor.clone(), self.integer(j)])?,
                                &self.integer(k),
                            )?;
                            sum.push(self.c.mul([scale, bj.clone(), terms[k - j].clone()])?);
                        }
                    }
                    terms.push(self.c.div(
                        &self.c.add(sum)?,
                        &self.c.mul([self.integer(k), b0.clone()])?,
                    )?);
                }
                return Ok(Jet {
                    terms,
                    degree: None,
                });
            }
        }
        // Principal logarithm is analytic near a positive center, also
        // for symbolic or ratio-dependent exponents.
        self.exp(&self.mul(p, &self.log(a)?)?)
    }

    fn log(&self, a: &Jet) -> Result<Jet> {
        let b0 = &a.terms[0];
        if facts(b0).positive() != Some(true) {
            return Err(undecided());
        }
        // B log(B)' = B'.
        let mut terms = vec![self.c.func_r(Func::Log, vec![b0.clone()])?];
        for k in 1..=self.cut {
            let mut sum = match self.at(a, k) {
                Some(bk) => vec![self.c.mul([self.integer(k), bk.clone()])?],
                None => vec![],
            };
            for j in 1..k {
                if let Some(bj) = self.at(a, j)
                    && !terms[k - j].is_zero()
                {
                    sum.push(self.c.mul([
                        self.c.int_(-((k - j) as i64)),
                        bj.clone(),
                        terms[k - j].clone(),
                    ])?);
                }
            }
            terms.push(self.c.div(
                &self.c.add(sum)?,
                &self.c.mul([self.integer(k), b0.clone()])?,
            )?);
        }
        Ok(Jet {
            terms,
            degree: None,
        })
    }

    fn derivative_product(&self, a: &Jet, b: &[Expr], k: usize) -> Result<Expr> {
        // Slot k-1 of A'B, divided by k to integrate the result.
        let sum = (1..=k)
            .filter_map(|j| Some((j, self.at(a, j)?, &b[k - j])))
            .filter(|(_, _, b)| !b.is_zero())
            .map(|(j, a, b)| self.c.mul([self.integer(j), a.clone(), b.clone()]))
            .collect::<Result<Vec<_>>>()?;
        self.c.div(&self.c.add(sum)?, &self.integer(k))
    }

    fn exp(&self, a: &Jet) -> Result<Jet> {
        let mut terms = vec![self.c.func_r(Func::Exp, vec![a.terms[0].clone()])?];
        for k in 1..=self.cut {
            terms.push(self.derivative_product(a, &terms, k)?);
        }
        Ok(Jet {
            terms,
            degree: None,
        })
    }

    fn trig(&self, a: &Jet, f: Func) -> Result<Jet> {
        let hyperbolic = matches!(f, Func::Sinh | Func::Cosh);
        let (s, c) = if hyperbolic {
            (Func::Sinh, Func::Cosh)
        } else {
            (Func::Sin, Func::Cos)
        };
        let mut sin = vec![self.c.func_r(s, vec![a.terms[0].clone()])?];
        let mut cos = vec![self.c.func_r(c, vec![a.terms[0].clone()])?];
        for k in 1..=self.cut {
            let x = self.derivative_product(a, &cos, k)?;
            let y = self.derivative_product(a, &sin, k)?;
            sin.push(x);
            cos.push(if hyperbolic {
                y
            } else {
                self.c.mul([self.c.int_(-1), y])?
            });
        }
        Ok(Jet {
            terms: if matches!(f, Func::Sin | Func::Sinh) {
                sin
            } else {
                cos
            },
            degree: None,
        })
    }
}

pub(super) fn jet(c: &Context, expression: &Expr, parameters: &[Expr], cut: usize) -> Result<Jet> {
    let algebra = Algebra { c, cut };
    // None denotes a constant subtree; keep the original expression so a
    // fixed parameter or unsupported fixed function can be a coefficient.
    let mut memo = HashMap::<usize, Option<Jet>>::new();
    for e in post_order_objects(std::slice::from_ref(expression)) {
        let value = if parameters.contains(&e) {
            let terms = if cut == 0 {
                vec![c.zero()]
            } else {
                vec![c.zero(), e.clone()]
            };
            Some(Jet {
                terms,
                degree: Some(1),
            })
        } else if e.args().iter().any(|a| memo[&a.id()].is_some()) {
            let constants = e
                .args()
                .iter()
                .map(|a| algebra.constant(a.clone()))
                .collect::<Vec<_>>();
            let args = e
                .args()
                .iter()
                .zip(&constants)
                .map(|(a, k)| memo[&a.id()].as_ref().unwrap_or(k))
                .collect::<Vec<_>>();
            Some(match e.node() {
                Node::Add(_) => algebra.add(&args)?,
                Node::Mul(_) => args
                    .into_iter()
                    .try_fold(algebra.constant(c.one()), |a, b| algebra.mul(&a, b))?,
                Node::Pow(_) => algebra.power(args[0], args[1])?,
                Node::Func(Func::Exp, _) if args.len() == 1 => algebra.exp(args[0])?,
                Node::Func(Func::Log, _) if args.len() == 1 => algebra.log(args[0])?,
                Node::Func(f @ (Func::Sin | Func::Cos | Func::Sinh | Func::Cosh), _)
                    if args.len() == 1 =>
                {
                    algebra.trig(args[0], *f)?
                }
                _ => return Err(undecided()),
            })
        } else {
            None
        };
        memo.insert(e.id(), value);
    }
    Ok(memo
        .remove(&expression.id())
        .flatten()
        .unwrap_or_else(|| algebra.constant(expression.clone())))
}

// Split a homogeneous coefficient for a weighted cut. Keep fixed
// expressions opaque rather than calling a general expand() which might,
// for example, expand a huge fixed power unrelated to the small ratios.
type Degrees = [usize; MAX_AXES];
type Monomials = BTreeMap<Degrees, Expr>;

pub(super) fn monomials(
    c: &Context,
    root: &Expr,
    params: &[Expr],
    total: usize,
) -> Result<Monomials> {
    let invalid = || Error::Unsupported("could not isolate joint Taylor monomials".into());
    let constant = |e: Expr| BTreeMap::from([([0; MAX_AXES], e)]);
    let add = |out: &mut Monomials, key: Degrees, term: Expr| -> Result<()> {
        let term = match out.remove(&key) {
            Some(old) => c.add([old, term])?,
            None => term,
        };
        if !term.is_zero() {
            out.insert(key, term);
        }
        if out.len() > MAX_MONOMIALS {
            return Err(invalid());
        }
        Ok(())
    };
    let multiply = |a: &Monomials, b: &Monomials| -> Result<Monomials> {
        let mut out = BTreeMap::new();
        for (p, x) in a {
            for (q, y) in b {
                let degrees = std::array::from_fn(|i| p[i] + q[i]);
                if degrees.iter().sum::<usize>() > total {
                    return Err(invalid());
                }
                add(&mut out, degrees, c.mul([x.clone(), y.clone()])?)?;
            }
        }
        Ok(out)
    };
    let mut memo = HashMap::<usize, Option<Monomials>>::new();
    for e in post_order_objects(std::slice::from_ref(root)) {
        let value = if let Some(i) = params.iter().position(|p| *p == e) {
            let mut powers = [0; MAX_AXES];
            powers[i] = 1;
            Some(BTreeMap::from([(powers, c.one())]))
        } else if e.args().iter().any(|a| memo[&a.id()].is_some()) {
            let mut out = BTreeMap::new();
            match e.node() {
                Node::Add(args) => {
                    for a in args.iter() {
                        if let Some(m) = &memo[&a.id()] {
                            for (d, coeff) in m {
                                add(&mut out, *d, coeff.clone())?;
                            }
                        } else {
                            add(&mut out, [0; MAX_AXES], a.clone())?;
                        }
                    }
                }
                Node::Mul(args) => {
                    out = constant(c.one());
                    for a in args.iter() {
                        out = match &memo[&a.id()] {
                            Some(m) => multiply(&out, m)?,
                            None => multiply(&out, &constant(a.clone()))?,
                        };
                    }
                }
                Node::Pow([base, p]) => {
                    let p = exact_rational(p)
                        .filter(|p| p.is_integer())
                        .and_then(|p| p.to_integer().to_usize())
                        .filter(|&p| p <= total)
                        .ok_or_else(invalid)?;
                    let base = memo[&base.id()].as_ref().ok_or_else(invalid)?;
                    out = constant(c.one());
                    for _ in 0..p {
                        out = multiply(&out, base)?;
                    }
                }
                _ => return Err(invalid()),
            }
            Some(out)
        } else {
            None
        };
        memo.insert(e.id(), value);
    }
    let terms = memo
        .remove(&root.id())
        .flatten()
        .unwrap_or_else(|| constant(root.clone()));
    if terms
        .iter()
        .any(|(d, a)| !a.is_zero() && d.iter().sum::<usize>() != total)
    {
        return Err(invalid());
    }
    Ok(terms)
}
