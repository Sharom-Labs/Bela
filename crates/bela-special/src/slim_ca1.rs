//! Host-independent special-function policies moved from bela-py.
use crate::prelude::*;
use bela_core::assume::Fact;
use bela_core::{Compound, Context, Error, Expr, Func, Result, Special};

/// Canonical special-function index slots (runtime subclasses may override).
pub fn index_args(e: &Expr) -> &'static [i64] {
    use Func::*;
    let bela_core::Node::Func(f, _) = e.node() else {
        return &[];
    };
    match f {
        Besselj | Bessely | Besseli | Besselk | Hankel1 | Hankel2 | Jn | Yn | Hn1 | Hn2
        | Marcumq | Multigamma | Polylog | Jacobi | Gegenbauer | ChebyshevT | ChebyshevU
        | Legendre | Hermite | HermiteProb | Laguerre | AssocLaguerre => &[1],
        Lerchphi | Heaviside => &[2],
        AssocLegendre | Ynm | Mathieus | Mathieuc | Mathieusprime | Mathieucprime | Betainc
        | BetaincRegularized => &[1, 2],
        SingularityFunction => &[2, 3],
        _ => &[],
    }
}

pub fn hyper_property(e: &Expr, name: &str) -> Result<Expr> {
    let c = e.context();
    match name {
        "radius_of_convergence" => c.hyper_radius_of_convergence(e),
        "convergence_statement" => c.hyper_convergence_statement(e),
        "eta" => Ok(c.hyper_eta(e)),
        "nu" => Ok(c.meijerg_nu(e)),
        "delta" => Ok(c.meijerg_delta(e)),
        _ => Err(Error::InvalidArgument(format!("no property {name}"))),
    }
}
pub fn hyperrep_eval(c: &Context, args: &[Expr]) -> Result<Option<Vec<Expr>>> {
    let mut new = Vec::with_capacity(args.len());
    for (k, a) in args.iter().enumerate() {
        new.push(if k + 1 < args.len() {
            c.unpolarify(a, false)?
        } else {
            a.clone()
        });
    }
    Ok((new != args).then_some(new))
}
pub fn hyperrep_branch(c: &Context, args: &[Expr]) -> Result<(Vec<Expr>, Expr, Expr, bool)> {
    let Some(last) = args.last() else {
        return Err(Error::Type("a HyperRep without arguments".into()));
    };
    let (x, n) = c.branch_factor(last, true)?;
    let minus = !matches!(n.as_number(), Some(bela_core::Number::Integer(_)));
    let n = if minus {
        c.rational(1, 2).and_then(|h| c.sub(&n, &h))?
    } else {
        n
    };
    let mut new = args[..args.len() - 1].to_vec();
    new.push(x.clone());
    Ok((new, x, n, minus))
}
pub fn harmonic_piecewise(c: &Context, n: &Expr, m: &Expr, other: &Expr) -> Result<Expr> {
    let one = c.integer(1);
    let pg0 = c.func(
        Func::Polygamma,
        &[c.integer(0), c.add([n.clone(), one.clone()])?],
    )?;
    let first = c.add([pg0, c.special(Special::EulerGamma)])?;
    let eq = c.relational(Compound::Equality, m, &one)?;
    let pairs = [
        c.expr_cond_pair_new(&first, &eq)?,
        c.expr_cond_pair_new(other, &c.special(Special::True))?,
    ];
    c.func(Func::Piecewise, &pairs)
}
pub fn harmonic_polygamma(c: &Context, n: &Expr, m: &Expr) -> Result<Expr> {
    let one = c.integer(1);
    let m1 = c.add([m.clone(), c.integer(-1)])?;
    let n1 = c.add([n.clone(), one.clone()])?;
    let pa = c.func(Func::Polygamma, &[m1.clone(), one])?;
    let pb = c.func(Func::Polygamma, &[m1, n1])?;
    let diff = c.add([pa, c.mul([c.integer(-1), pb])?])?;
    let sign = c.pow(&c.integer(-1), m)?;
    let g = c.func(Func::Gamma, std::slice::from_ref(m))?;
    let ginv = c.pow(&g, &c.integer(-1))?;
    let other = c.mul([sign, diff, ginv])?;
    harmonic_piecewise(c, n, m, &other)
}
pub fn harmonic_sum(c: &Context, n: &Expr, m: &Expr) -> Result<Expr> {
    let k = c.dummy(Some("k"), &[(Fact::Integer, true)], None)?;
    let term = c.pow(&k, &c.mul([c.integer(-1), m.clone()])?)?;
    let limit = c.tuple(&[k, c.integer(1), n.clone()])?;
    c.limits_new(Compound::Sum, &term, &[limit], 1)
}
pub fn zeta_difference(c: &Context, n: &Expr, m: &Expr) -> Result<Expr> {
    let n1 = c.add([n.clone(), c.integer(1)])?;
    let z = c.func(Func::Zeta, std::slice::from_ref(m))?;
    let z1 = c.func(Func::Zeta, &[m.clone(), n1])?;
    c.add([z, c.mul([c.integer(-1), z1])?])
}
