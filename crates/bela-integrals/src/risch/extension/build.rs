//! `DifferentialExtension(f, x)`: the tower built pass by pass, each pass
//! rewriting the integrand and adding the exponential and logarithmic
//! monomials it needs, until the integrand is a rational function of the
//! tower.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::rewrite::Target;
use crate::traverse::post_order;

use super::parts::ExpPart;
use super::rewrite::rewrite_funcs;
use super::{Case, DiffExt};
use crate::risch::RResult;
use crate::risch::basics::frac_in;
use crate::risch::poly as P;

/// Rewriting an exponential restarts the construction, which can then repeat
/// itself.
const MOST_PASSES: usize = 60;

/// `handle_first`: which kind of monomial each pass adds first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleFirst {
    Log,
    Exp,
}

impl HandleFirst {
    pub fn from_name(s: &str) -> Result<HandleFirst> {
        match s {
            "log" => Ok(HandleFirst::Log),
            "exp" => Ok(HandleFirst::Exp),
            _ => Err(Error::InvalidArgument(format!(
                "handle_first must be 'log' or 'exp', not {s}."
            ))),
        }
    }
}

impl DiffExt {
    /// The state `reset()` leaves: `T = [x]`, `D = [Poly(1, x)]`, the
    /// integrand `f` unchanged.
    fn reset_state(c: &Context, f: &Expr, x: &Expr, dummy: bool) -> Result<DiffExt> {
        let d0 = P::poly_int(c, 1, x)?;
        Ok(DiffExt {
            f: Some(f.clone()),
            x: x.clone(),
            t_list: vec![x.clone()],
            d_list: vec![d0.clone()],
            fa: None,
            fd: None,
            tfuncs: Some(vec![]),
            backsubs: Some(vec![]),
            exts: Some(vec![None]),
            extargs: Some(vec![None]),
            cases: vec![],
            case: Case::Base,
            t: x.clone(),
            d: d0,
            newf: Some(f.clone()),
            level: -1,
            dummy: Some(dummy),
            ts: Some(0),
            guessed_bounds: 0,
            held: None,
        })
    }

    /// `reset()`, keeping `f` (which may have changed).
    fn reset(&mut self, c: &Context) -> Result<()> {
        let f = self.f.clone().unwrap();
        let dummy = self.dummy == Some(true);
        let held = self.held.take();
        *self = DiffExt::reset_state(c, &f, &self.x.clone(), dummy)?;
        // `f` may have some of the constants.
        self.held = held;
        Ok(())
    }

    /// `DifferentialExtension(f, x, handle_first, dummy, rewrite_complex)`.
    pub fn build(
        c: &Context,
        f: &Expr,
        x: &Expr,
        handle_first: HandleFirst,
        dummy: bool,
        rewrite_complex: Option<bool>,
    ) -> RResult<DiffExt> {
        let de = DiffExt::reset_state(c, f, x, dummy)?;
        de.extend(c, handle_first, rewrite_complex)
    }

    /// [`DiffExt::build`] with [`DiffExt::held`] constants, for an
    /// antiderivative right on every branch.
    pub(crate) fn build_holding(
        c: &Context,
        f: &Expr,
        x: &Expr,
        handle_first: HandleFirst,
        rewrite_complex: Option<bool>,
    ) -> RResult<DiffExt> {
        let mut de = DiffExt::reset_state(c, f, x, true)?;
        de.held = Some(vec![]);
        de.extend(c, handle_first, rewrite_complex)
    }

    /// The passes of the construction, from the state `reset_state` leaves.
    fn extend(
        self,
        c: &Context,
        handle_first: HandleFirst,
        rewrite_complex: Option<bool>,
    ) -> RResult<DiffExt> {
        let mut de = self;
        let (f, x) = (&de.f.clone().unwrap(), &de.x.clone());
        let nodes = post_order(std::slice::from_ref(f));
        let rewrite_complex = rewrite_complex.unwrap_or_else(|| {
            nodes
                .iter()
                .any(|n| matches!(n.node(), Node::Special(Special::ImaginaryUnit)))
        });
        if rewrite_complex {
            let to_exp = [
                Func::Sin,
                Func::Cos,
                Func::Cot,
                Func::Tan,
                Func::Sinh,
                Func::Cosh,
                Func::Coth,
                Func::Tanh,
            ];
            let to_log = [Func::Asin, Func::Acos, Func::Acot, Func::Atan];
            let mut g = de.newf.clone().unwrap();
            g = rewrite_funcs(c, &g, &to_exp, Target::Exp)?;
            g = rewrite_funcs(c, &g, &to_log, Target::Log)?;
            de.newf = Some(c.cancel(&g, &[])?);
        } else {
            let trig = [
                Func::Sin,
                Func::Cos,
                Func::Cot,
                Func::Tan,
                Func::Sinh,
                Func::Cosh,
                Func::Coth,
                Func::Tanh,
                Func::Asin,
                Func::Acos,
                Func::Acot,
                Func::Atan,
            ];
            let bad = nodes.iter().any(|n| {
                matches!(n.node(), Node::Func(g, _) if trig.contains(g)) && crate::has(n, x)
            });
            if bad {
                return Err(Error::NotImplemented(
                    "Trigonometric and hyperbolic extensions are not supported (yet!).  Try rewriting in terms of exp and log, or using rewrite_complex=True.".into(),
                )
                .into());
            }
        }
        let (mut exp_new, mut log_new) = (true, true);
        let (mut exps, mut pows, mut numpows, mut sympows) = (vec![], vec![], vec![], vec![]);
        let (mut logs, mut symlogs) = (vec![], vec![]);
        // bela correction: SymPy gives up after a pass without a new monomial
        // even where it tried only one of the two kinds, with functions
        // collected before the last monomial was added. Here a pass that
        // changes nothing is followed by one that tries both.
        let (mut both, mut stuck) = (false, false);
        for _ in 0..MOST_PASSES {
            let newf = de.newf.clone().unwrap();
            if de.rational_in_t(c, &newf) || stuck {
                break;
            }
            (exps, pows, numpows, sympows, log_new) =
                de.rewrite_exps_pows(c, exps, pows, numpows, sympows, log_new)?;
            (logs, symlogs) = de.rewrite_logs(c, logs, symlogs)?;
            let try_exp = both || handle_first == HandleFirst::Exp || !log_new;
            if try_exp {
                match de.exp_part(c, &exps)? {
                    ExpPart::Restart => {
                        de.f = de.newf.clone();
                        de.reset(c)?;
                        exp_new = true;
                        continue;
                    }
                    ExpPart::New(b) => exp_new = b,
                }
            }
            let try_log = both || handle_first == HandleFirst::Log || !exp_new;
            if try_log {
                log_new = de.log_part(c, &logs)?;
            }
            let idle =
                !(try_exp && exp_new) && !(try_log && log_new) && de.newf.as_ref() == Some(&newf);
            stuck = idle && try_exp && try_log;
            both = idle;
        }
        if !de.rational_in_t(c, de.newf.as_ref().unwrap()) {
            return Err(Error::NotImplemented(format!(
                "Couldn't find an elementary transcendental extension for {}.  Try using a \
                 manual extension with the extension flag.",
                crate::display::to_str(f)
            ))
            .into());
        }
        let t = de.t.clone();
        let (fa, fd) = frac_in(c, de.newf.as_ref().unwrap(), &t, false, false)?;
        de.fa = Some(fa);
        de.fd = Some(fd);
        de.auto_attrs(c)?;
        Ok(de)
    }
}
