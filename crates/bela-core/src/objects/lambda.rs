//! `Lambda(signature, expr)`, SymPy's anonymous function
//! (`sympy.core.function.Lambda`), and `S.IdentityFunction`.
//!
//! The signature is a `Tuple` of symbols and nested tuples of them. Two
//! lambdas are equal when their arguments are (SymPy doesn't identify
//! lambdas that differ only in the names of their variables either).

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};
use crate::hash::ExprMap;

fn is_kind(e: &Expr, k: Compound) -> bool {
    matches!(e.node(), Node::Compound(c, _) if *c == k)
}

/// Whether `e` is a `Lambda` (or `S.IdentityFunction`).
pub fn is_lambda(e: &Expr) -> bool {
    is_kind(e, Compound::Lambda) || is_kind(e, Compound::IdentityFunction)
}

/// `e.is_symbol`: a symbol, a random symbol, or (as in Lambda
/// signatures) a symbol-like `Indexed`.
pub fn is_symbol_like(e: &Expr) -> bool {
    is_symbol(e)
}

/// `e.is_symbol`: a Symbol, a vector `BaseScalar`, an `Indexed`,
/// `IndexedBase` or `Idx`, or a random symbol.
fn is_symbol(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Symbol(_) | Node::Compound(crate::Compound::BaseScalar, _)
    ) || crate::indexed::kind(e).is_some()
        || crate::matrix_node::is_symbol_like(e)
        || crate::ext::operations::is_random_symbol(e)
}

impl Context {
    /// Master #30781: `IdentityFunction._symbol` is the ordinary `Symbol('x')`.
    pub fn identity_symbol(&self) -> Expr {
        self.symbol("x")
    }

    /// `S.IdentityFunction`.
    pub fn identity_function(&self) -> Expr {
        self.intern(Node::Compound(Compound::IdentityFunction, Box::new([])))
    }

    /// `Lambda(signature, expr)`: `signature` a symbol or a `Tuple`.
    pub fn lambda_new(&self, signature: &Expr, expr: &Expr) -> Result<Expr> {
        self.check_all([signature, expr])?;
        let sig = if is_kind(signature, Compound::Tuple) {
            signature.clone()
        } else {
            self.tuple_(vec![signature.clone()])
        };
        check_signature(&sig)?;
        if sig.args().len() == 1 && sig.args()[0] == *expr {
            return Ok(self.identity_function());
        }
        Ok(self.intern(Node::Compound(
            Compound::Lambda,
            vec![sig, expr.clone()].into(),
        )))
    }

    /// `Lambda(v, expr)` for one variable (a symbol), the common case.
    pub fn lambda1(&self, v: &Expr, expr: &Expr) -> Result<Expr> {
        self.lambda_new(&self.tuple_(vec![v.clone()]), expr)
    }

    /// `(signature, expr)` of a `Lambda`.
    pub fn lambda_parts(&self, l: &Expr) -> Result<(Expr, Expr)> {
        match l.node() {
            Node::Compound(Compound::Lambda, a) => Ok((a[0].clone(), a[1].clone())),
            Node::Compound(Compound::IdentityFunction, _) => {
                let x = self.identity_symbol();
                Ok((self.tuple_(vec![x.clone()]), x))
            }
            _ => Err(Error::Type(format!("{l} is not a Lambda"))),
        }
    }

    /// `Lambda.expr`.
    pub fn lambda_expr(&self, l: &Expr) -> Result<Expr> {
        Ok(self.lambda_parts(l)?.1)
    }

    /// `Lambda.signature`.
    pub fn lambda_signature(&self, l: &Expr) -> Result<Expr> {
        Ok(self.lambda_parts(l)?.0)
    }

    /// `Lambda.variables`: the symbols of the signature, flattened.
    pub fn lambda_variables(&self, l: &Expr) -> Result<Vec<Expr>> {
        let mut out = vec![];
        flatten(&self.lambda_parts(l)?.0, &mut out);
        Ok(out)
    }

    /// `Lambda.is_identity`.
    pub fn lambda_is_identity(&self, l: &Expr) -> Result<bool> {
        let (sig, e) = self.lambda_parts(l)?;
        Ok(sig.args().len() == 1 && sig.args()[0] == e)
    }

    /// `lamda(*args)`: the body with the arguments bound to the signature.
    pub fn lambda_call(&self, l: &Expr, args: &[Expr]) -> Result<Expr> {
        self.check_all(args)?;
        let (sig, e) = self.lambda_parts(l)?;
        let n = sig.args().len();
        if args.len() != n {
            // SymPy's `BadArgumentsError` (a TypeError).
            let shown = crate::display::to_str(l);
            return Err(Error::BadArguments(format!(
                "{shown} takes exactly {n} argument{} ({} given)",
                if n == 1 { "" } else { "s" },
                args.len()
            )));
        }
        let mut map = ExprMap::default();
        match_signature(sig.args(), args, &mut map)?;
        let mut replacements = crate::build::binder::Replacements::default();
        for (variable, value) in map {
            replacements.insert(variable, value);
        }
        crate::subs::replace_scoped(&e, replacements, false)
    }

    /// `Lambda` applied to one argument.
    pub fn lambda_call1(&self, l: &Expr, a: &Expr) -> Result<Expr> {
        self.lambda_call(l, std::slice::from_ref(a))
    }
}

fn flatten(sig: &Expr, out: &mut Vec<Expr>) {
    for s in sig.args() {
        if is_kind(s, Compound::Tuple) {
            flatten(s, out);
        } else {
            out.push(s.clone());
        }
    }
}

/// `Lambda._check_signature`.
fn check_signature(sig: &Expr) -> Result<()> {
    fn rcheck(args: &[Expr], seen: &mut Vec<Expr>) -> Result<()> {
        for a in args {
            if is_symbol(a) {
                if seen.contains(a) {
                    return Err(Error::Type(format!("Duplicate symbol {a}")));
                }
                seen.push(a.clone());
            } else if is_kind(a, Compound::Tuple) {
                rcheck(a.args(), seen)?;
            } else {
                return Err(Error::Type(format!(
                    "Lambda signature should be only tuples and symbols, not {}",
                    crate::display::to_str(a)
                )));
            }
        }
        Ok(())
    }
    rcheck(sig.args(), &mut vec![])
}

/// `Lambda._match_signature`: bind each argument to its signature item.
fn match_signature(pars: &[Expr], args: &[Expr], map: &mut ExprMap<Expr>) -> Result<()> {
    for (par, arg) in pars.iter().zip(args) {
        if is_symbol(par) {
            map.insert(par.clone(), arg.clone());
        } else if is_kind(par, Compound::Tuple) {
            if !is_kind(arg, Compound::Tuple) || args.len() != pars.len() {
                return Err(Error::Type(format!(
                    "Can't match {} and {}",
                    crate::display::to_str(&arg.context().tuple_(args.to_vec())),
                    crate::display::to_str(&arg.context().tuple_(pars.to_vec()))
                )));
            }
            match_signature(par.args(), arg.args(), map)?;
        }
    }
    Ok(())
}
