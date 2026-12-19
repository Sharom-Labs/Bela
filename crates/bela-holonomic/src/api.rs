//! `sympy.holonomic`'s conversions by name, for foreign bindings (the C
//! API's `bela_call`), with `bela_api`'s conventions: arguments
//! and results are expressions, keyword booleans are `true`/`false` or
//! 1/0.
//!
//! A holonomic function is returned as the `Tuple`
//! `(coeffs, x, x0, y0)`: `coeffs` the polynomial coefficients of the
//! annihilator `coeffs[0] + coeffs[1]*Dx + ...` (expressions in `x`),
//! and `y0` the initial conditions at `x0`: a `Tuple` of the values of
//! the function and its derivatives, or, at a regular singular point,
//! a `Tuple` of `(power, Tuple(coefficients))` pairs (SymPy's dict), or
//! the empty `Tuple` when there are none.

use bela_api::Kwargs;
use bela_core::{Context, Expr};

use crate::convert;
use crate::function::{Hf, Ics};
use crate::util::int;
use crate::{Error, Result};

/// The names [`call`] dispatches, sorted.
pub const NAMES: &[&str] = &["expr_to_holonomic", "from_hyper", "from_meijerg"];

impl Hf {
    /// The function as the `Tuple` `(coeffs, x, x0, y0)` (see the module
    /// documentation).
    pub fn to_tuple(&self, c: &Context) -> Result<Expr> {
        let b = self.base();
        let coeffs: Vec<Expr> = self.ann.coeffs.iter().map(|p| b.to_sympy(p)).collect();
        let y0 = match &self.y0 {
            Ics::None => c.tuple(&[])?,
            Ics::List(v) => c.tuple(v)?,
            Ics::Other(e) => e.clone(),
            Ics::Dict(pairs) => {
                let items = pairs
                    .iter()
                    .map(|(k, v)| {
                        let v = c.tuple(v)?;
                        c.tuple(&[k.clone(), v])
                    })
                    .collect::<bela_core::Result<Vec<_>>>()?;
                c.tuple(&items)?
            }
        };
        Ok(c.tuple(&[c.tuple(&coeffs)?, self.x.clone(), self.x0.clone(), y0])?)
    }
}

/// An engine error as a core error (SymPy's exception named in the
/// message).
pub fn core_error(e: Error) -> bela_core::Error {
    use bela_core::Error as E;
    match e {
        Error::Core(e) => e,
        Error::Poly(p) => E::Polynomial(format!("{p:?}")),
        Error::Type(m) => E::Type(m),
        Error::ZeroDivision(m) => E::ZeroDivision(m),
        Error::Attribute(m) => E::Attribute(m),
        Error::NotImplemented(m) => E::NotImplemented(m),
        Error::Unsupported(m) => E::Unsupported(m),
        e => E::InvalidArgument(e.to_string()),
    }
}

fn arity(name: &str, args: &[Expr], min: usize, max: usize) -> Result<()> {
    if args.len() < min || args.len() > max {
        return Err(Error::Type(format!(
            "{name}() takes from {min} to {max} positional arguments but {} were given",
            args.len()
        )));
    }
    Ok(())
}

/// Initial conditions given as a `Tuple` of values.
fn ics_of(e: Option<Expr>) -> Ics {
    match e {
        None => Ics::None,
        Some(e) => {
            let v = e.args().to_vec();
            if v.is_empty() {
                Ics::None
            } else {
                Ics::List(v)
            }
        }
    }
}

/// SymPy's `name(*args, **kwargs)` for a name of [`NAMES`] (`Ok(None)`
/// for another name):
///
/// - `expr_to_holonomic(func, x=None, x0=0, y0=None, lenics=None,
///   initcond=True)`: the domain is SymPy's default (`QQ` or `RR`,
///   extended by the other symbols in sorted order).
/// - `from_hyper(func, x0=0, evalf=False)`.
/// - `from_meijerg(func, x0=0, evalf=False, initcond=True)` over `QQ`.
pub fn call(
    c: &Context,
    name: &str,
    args: &[Expr],
    kwargs: &[(&str, Expr)],
) -> bela_core::Result<Option<Expr>> {
    if !NAMES.contains(&name) {
        return Ok(None);
    }
    if !c.ptr_eq(crate::ctx()) {
        return Err(bela_core::Error::Unsupported(format!(
            "{name} works in the global context only"
        )));
    }
    let mut kw = Kwargs::new(name, kwargs);
    let r = dispatch(c, name, args, &mut kw).map_err(core_error)?;
    kw.finish()?;
    Ok(Some(r))
}

fn dispatch(c: &Context, name: &str, args: &[Expr], kw: &mut Kwargs<'_>) -> Result<Expr> {
    let pos = |i: usize, key: &str, kw: &mut Kwargs<'_>| {
        args.get(i).cloned().or_else(|| kw.opt_expr(key))
    };
    let h = match name {
        "expr_to_holonomic" => {
            arity(name, args, 1, 2)?;
            let func = &args[0];
            let x = match pos(1, "x", kw) {
                Some(x) => x,
                None => convert::default_variable(func)?,
            };
            let x0 = kw.opt_expr("x0").unwrap_or_else(|| int(0));
            let y0 = ics_of(kw.opt_expr("y0"));
            let lenics = match kw.int("lenics", 0)? {
                n if n > 0 => Some(n as usize),
                _ => None,
            };
            let initcond = kw.bool("initcond", true)?;
            let domain = convert::default_domain(func, &x)?;
            convert::expr_to_holonomic(func, &x, &x0, y0, lenics, &domain, initcond)?
        }
        "from_hyper" => {
            arity(name, args, 1, 2)?;
            let x0 = pos(1, "x0", kw).unwrap_or_else(|| int(0));
            let evalf = kw.bool("evalf", false)?;
            convert::from_hyper(&args[0], &x0, evalf)?
        }
        _ => {
            arity(name, args, 1, 2)?;
            let x0 = pos(1, "x0", kw).unwrap_or_else(|| int(0));
            let evalf = kw.bool("evalf", false)?;
            let initcond = kw.bool("initcond", true)?;
            convert::from_meijerg(
                &args[0],
                &x0,
                evalf,
                initcond,
                &bela_polys::domain::Dom::QQ,
            )?
        }
    };
    h.to_tuple(c)
}
