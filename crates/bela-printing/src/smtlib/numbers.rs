//! `SMTLibPrinter`'s methods for numbers: Floats (in scientific notation
//! as `(* m (pow 10 e))`), and number symbols by name or value.

use crate::build::evalf::EvalfOptions;
use crate::expr::{Expr, Node};
use crate::number::{Float, Number};
use bela_mp::mpf as mp;

use super::printer::Arg;
use super::{Key, SmtError, SmtResult, SmtlibPrinter};

impl SmtlibPrinter<'_> {
    /// `_print_Float(x)`.
    pub fn float(&mut self, f: &Float) -> SmtResult<String> {
        let dps = mp::prec_to_dps(f.prec());
        let s = mp::to_str(f.mpf(), dps, true, None, None, false);
        if let Some((mant, exp)) = s.split_once('e') {
            let exp = exp.strip_prefix('+').unwrap_or(exp);
            let mul = self.known_function(&Key::named("Mul"))?;
            let pow = self.known_function(&Key::named("Pow"))?;
            Ok(format!("({mul} {mant} ({pow} 10 {exp}))"))
        } else if s == "+inf" || s == "-inf" {
            Err(SmtError::ValueError(
                "Infinite values are not supported in SMT.".into(),
            ))
        } else {
            Ok(s)
        }
    }

    /// `_print_NumberSymbol(x)`: its name in `known_constants`, else its
    /// value.
    pub(crate) fn number_symbol(&mut self, x: &Expr) -> SmtResult<String> {
        if let Some(name) = self.settings.known_constants.get(x)
            && !name.is_empty()
        {
            return Ok(name.clone());
        }
        let n = match self.settings.precision {
            Some(p) if p != 0 => p,
            _ => 15,
        };
        let v = x
            .context()
            .evalf(x, n, &EvalfOptions::default())
            .map_err(|_| SmtError::NotImplemented(x.clone()))?;
        match v.node() {
            Node::Number(Number::Float(f)) => self.float(f),
            _ => Err(SmtError::NotImplemented(x.clone())),
        }
    }

    /// `_print_Exp1(x)`: `(exp 1)` when `exp` is known, else as a
    /// constant.
    pub(crate) fn exp1(&mut self, x: &Expr) -> SmtResult<String> {
        match self.settings.known_functions.get(&Key::named("exp")) {
            Some(op) => {
                let op = op.clone();
                let one = x.context().integer(1);
                self.s_expr(&op, &[Arg::Expr(&one)])
            }
            None => self.number_symbol(x),
        }
    }
}
