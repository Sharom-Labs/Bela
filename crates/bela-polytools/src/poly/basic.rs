//! `Poly` and `PurePoly` as `Basic` nodes (`sympy/polys/polytools.py`).
//!
//! SymPy's `Poly` is a `Basic` whose `args` are `(expr, *gens)` and whose
//! identity (`_hashable_content`) is its representation and generators,
//! so the domain is part of it: `Poly(x, domain=ZZ)` and `Poly(x,
//! domain=QQ)` differ. The node keeps the arguments followed by a private
//! domain token (hidden from [`Node::args`]), an interned `Str` naming an
//! entry of a process-wide domain table, so that equal polys are equal
//! nodes and the poly can be rebuilt over its exact domain.
//!
//! Poly arithmetic stays on the native [`Poly`]: the node is built when a
//! poly crosses into an expression, and [`Context::poly_of_node`] gets
//! the native poly back, from a side table of the polys of live nodes
//! (rebuilding it from the arguments and the domain otherwise).
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;
use std::sync::Mutex;

use bela_polys::domain::Dom;

use super::Poly;
use crate::Result;
use crate::error::Error;
use crate::expr::{Compound, Expr, Node, WeakExpr};
use crate::options::PolyOpts;

/// The domains of the poly nodes made so far, in order of first use, and
/// their indices.
#[derive(Default)]
struct Domains {
    list: Vec<Dom>,
    index: HashMap<Dom, usize>,
}

static DOMAINS: Mutex<Option<Domains>> = Mutex::new(None);

/// The prefix of a domain token's name.
const TOKEN: &str = "\u{0}poly-domain#";

fn domain_index(dom: &Dom) -> usize {
    let mut guard = DOMAINS.lock().expect("poly domain table poisoned");
    let doms = guard.get_or_insert_with(Domains::default);
    if let Some(&i) = doms.index.get(dom) {
        return i;
    }
    doms.list.push(dom.clone());
    doms.index.insert(dom.clone(), doms.list.len() - 1);
    doms.list.len() - 1
}

fn domain_at(i: usize) -> Option<Dom> {
    DOMAINS
        .lock()
        .expect("poly domain table poisoned")
        .as_ref()?
        .list
        .get(i)
        .cloned()
}

/// The native polys of poly nodes, by node address. The weak handle keeps
/// the address from being reused while the entry lives, and tells whether
/// the node is alive; dead entries are swept as the table grows.
#[derive(Default)]
struct Reps {
    map: HashMap<usize, (WeakExpr, Poly)>,
    /// The size after the last sweep.
    swept: usize,
}

static REPS: Mutex<Option<Reps>> = Mutex::new(None);

fn remember_rep(e: &Expr, p: &Poly) {
    let mut guard = REPS.lock().expect("poly rep table poisoned");
    let reps = guard.get_or_insert_with(Reps::default);
    if reps.map.contains_key(&e.id()) {
        return;
    }
    if reps.map.len() >= 2 * reps.swept.max(512) {
        let dead: Vec<(WeakExpr, Poly)> = {
            let keys: Vec<usize> = reps
                .map
                .iter()
                .filter(|(_, (w, _))| !w.is_alive())
                .map(|(k, _)| *k)
                .collect();
            keys.iter().filter_map(|k| reps.map.remove(k)).collect()
        };
        reps.swept = reps.map.len();
        // Drop the dead entries' weak handles outside the lock.
        drop(guard);
        drop(dead);
        guard = REPS.lock().expect("poly rep table poisoned");
    }
    guard
        .get_or_insert_with(Reps::default)
        .map
        .insert(e.id(), (e.downgrade(), p.clone()));
}

fn remembered_rep(e: &Expr) -> Option<Poly> {
    let guard = REPS.lock().expect("poly rep table poisoned");
    let (w, p) = guard.as_ref()?.map.get(&e.id())?;
    w.is_alive().then(|| p.clone())
}

pub use crate::ext::polys::{is_poly_node, is_pure_poly_node};

/// The ground domain, symbols and whether it is a fraction field, of a
/// polynomial ring or fraction field.
pub fn composite_parts(dom: &Dom) -> Option<(&Dom, Vec<Expr>, bool)> {
    match dom {
        Dom::Poly(r) | Dom::Frac(r) => Some((
            &r.dom,
            r.symbols.iter().map(super::gen_expr).collect(),
            matches!(dom, Dom::Frac(_)),
        )),
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyBasicContext {
    /// The `Poly` (or `PurePoly`) node of `p`: `(p.as_expr(), *p.gens)` and
    /// the domain token.
    fn poly_node(&self, p: &Poly, pure: bool) -> Expr;
    /// The domain of a poly node.
    fn poly_node_domain(&self, e: &Expr) -> Option<Dom>;
    /// The native poly of a `Poly` or `PurePoly` node.
    fn poly_of_node(&self, e: &Expr) -> Result<Poly>;
}

impl PolyBasicContext for crate::Context {
    fn poly_node(&self, p: &Poly, pure: bool) -> Expr {
        crate::install();
        let mut children = Vec::with_capacity(p.gens.len() + 2);
        children.push(self.poly_as_expr(p));
        children.extend(p.gens.iter().cloned());
        let name = format!("{TOKEN}{}", domain_index(&p.dom));
        children.push(self.intern(Node::Str(name.into())));
        let k = if pure {
            Compound::PurePoly
        } else {
            Compound::Poly
        };
        let e = self.intern(Node::Compound(k, children.into()));
        remember_rep(&e, p);
        e
    }
    fn poly_node_domain(&self, e: &Expr) -> Option<Dom> {
        let Node::Compound(Compound::Poly | Compound::PurePoly, a) = e.node() else {
            return None;
        };
        let Node::Str(s) = a.last()?.node() else {
            return None;
        };
        domain_at(s.strip_prefix(TOKEN)?.parse().ok()?)
    }
    fn poly_of_node(&self, e: &Expr) -> Result<Poly> {
        if let Some(p) = remembered_rep(e) {
            return Ok(p);
        }
        let dom = self
            .poly_node_domain(e)
            .ok_or_else(|| Error::InvalidArgument(format!("{e} is not a Poly")))?;
        let a = e.args();
        let opts = PolyOpts {
            domain: Some(dom),
            ..PolyOpts::with_gens(&a[1..])
        };
        self.poly_new_opts(&a[0], &opts)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolyBasicContextInternal {
    /// `Poly(expr, *gens)` (`func(*args)`): the domain found anew.
    fn poly_rebuild(&self, pure: bool, args: &[Expr]) -> Result<Expr>;
    /// Python's `a + b`, `a - b` or `a * b` (`op` `'+'`, `'-'`, `'*'`)
    /// when `a` or `b` is a poly: `Poly`'s operator (`_polifyit`), the
    /// other operand converted to a poly in the poly's generators, or
    /// else the operation on `as_expr()`.
    fn poly_node_binop(&self, op: char, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `Poly._eval_subs`: a generator replaced by a number evaluates the
    /// poly there, by another expression renames the generator (when
    /// `Poly.replace` can); anything else substitutes in `as_expr()`.
    fn poly_node_eval_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr>;
    /// `Poly._eval_derivative = Poly.diff`: the derivative in a generator,
    /// `None` for another symbol (left unevaluated).
    fn poly_node_derivative(&self, e: &Expr, s: &Expr) -> Result<Option<Expr>>;
}

impl PolyBasicContextInternal for crate::Context {
    fn poly_rebuild(&self, pure: bool, args: &[Expr]) -> Result<Expr> {
        if args.is_empty() {
            return Err(Error::InvalidArgument(
                "Poly() takes at least one argument".into(),
            ));
        }
        // `Poly.__new__`'s options: `Gens.preprocess` rejects duplicates
        // (an xreplace that maps one generator onto another).
        let gens = &args[1..];
        if gens.iter().enumerate().any(|(i, g)| gens[..i].contains(g)) {
            let names: Vec<String> = gens.iter().map(crate::display::to_str).collect();
            let tuple = if names.len() == 1 {
                format!("({},)", names[0])
            } else {
                format!("({})", names.join(", "))
            };
            return Err(Error::Polynomial(format!(
                "GeneratorsError: duplicated generators: {tuple}"
            )));
        }
        let p = self.poly_new_opts(&args[0], &PolyOpts::with_gens(gens))?;
        Ok(self.poly_node(&p, pure))
    }
    fn poly_node_binop(&self, op: char, a: &Expr, b: &Expr) -> Result<Expr> {
        // `a.__op__(b)` when `a` is a poly, else `b.__rop__(a)`.
        let (f, g, reflected) = if is_poly_node(a) {
            (a, b, false)
        } else {
            (b, a, true)
        };
        let p = self.poly_of_node(f)?;
        let q = if is_poly_node(g) {
            Some(self.poly_of_node(g)?)
        } else {
            let opts = if matches!(g.as_number(), Some(crate::number::Number::Integer(_))) {
                PolyOpts {
                    domain: Some(p.dom.clone()),
                    ..PolyOpts::with_gens(&p.gens)
                }
            } else {
                PolyOpts::with_gens(&p.gens)
            };
            match self.poly_new_opts(g, &opts) {
                Ok(q) => Some(q),
                Err(Error::Polynomial(m)) if super::is_polynomial_error(&m) => None,
                Err(e) => return Err(e),
            }
        };
        let Some(q) = q else {
            let fe = self.poly_as_expr(&p);
            let (l, r) = if reflected { (g, &fe) } else { (&fe, g) };
            return match op {
                '+' => self.py_add(l, r),
                '-' => self.py_sub(l, r),
                _ => self.py_mul(l, r),
            };
        };
        let (l, r) = if reflected { (&q, &p) } else { (&p, &q) };
        let res = match op {
            '+' => self.poly_add(l, r)?,
            '-' => self.poly_sub(l, r)?,
            _ => self.poly_mul2(l, r)?,
        };
        Ok(self.poly_node(&res, is_pure_poly_node(f)))
    }
    fn poly_node_eval_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
        let a = e.args();
        let gens = &a[1..];
        if let Some(i) = gens.iter().position(|g| g == old) {
            let p = self.poly_of_node(e)?;
            if crate::assume::is_number(new) {
                return Ok(match self.poly_eval(&p, i, new)? {
                    Ok(q) => self.poly_node(&q, is_pure_poly_node(e)),
                    Err(c) => c,
                });
            }
            let in_domain = match &p.dom {
                Dom::Poly(r) | Dom::Frac(r) => r.symbols.iter().any(|s| super::gen_expr(s) == *new),
                _ => false,
            };
            if !gens.contains(new) && !in_domain {
                let mut q = p;
                q.gens[i] = new.clone();
                return Ok(self.poly_node(&q, is_pure_poly_node(e)));
            }
        }
        self.subs(&a[0], old, new)
    }
    fn poly_node_derivative(&self, e: &Expr, s: &Expr) -> Result<Option<Expr>> {
        let a = e.args();
        let Some(i) = a[1..].iter().position(|g| g == s) else {
            return Ok(None);
        };
        let p = self.poly_of_node(e)?;
        let d = self.poly_diff(&p, i, 1)?;
        Ok(Some(self.poly_node(&d, is_pure_poly_node(e))))
    }
}
