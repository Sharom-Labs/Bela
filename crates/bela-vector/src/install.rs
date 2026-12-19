//! Registering the vector subsystem with the kernel: the behaviour of the
//! vector classes that kernel operations need (`crate::vector_class`).
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Once;

use super::coordsys::sys_name;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node};
use crate::ext::native_vector::VectorRules;

struct Rules;

impl VectorRules for Rules {
    fn rebuild(&self, cx: &Context, old: &Node, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        cx.vector_rebuild(old, k, args)
    }

    fn doit_node(&self, cx: &Context, n: &Expr, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        cx.vector_doit_node(n, k, args)
    }

    fn map_components(
        &self,
        cx: &Context,
        e: &Expr,
        f: &dyn Fn(&Expr) -> Result<Expr>,
    ) -> Result<Expr> {
        cx.map_components(e, f)
    }

    fn post_add(&self, cx: &Context, sum: Expr) -> Expr {
        cx.vector_post_add(sum)
    }

    fn derivative(&self, cx: &Context, e: &Expr, s: &Expr) -> Result<Option<Expr>> {
        cx.vector_derivative(e, s)
    }

    fn conjugate(&self, cx: &Context, e: &Expr) -> Option<Result<Expr>> {
        cx.vector_conjugate(e)
    }

    fn str_basis(&self, e: &Expr, k: Compound, print: &mut dyn FnMut(&Expr) -> String) -> String {
        str_basis(e, k, print)
    }

    fn ordered_terms(&self, e: &Expr) -> Option<Vec<Expr>> {
        Some(crate::vector_class::print::structural_ordered_terms(e))
    }
    fn ordered_factors(&self, e: &Expr) -> Option<Vec<Expr>> {
        Some(crate::vector_class::print::structural_ordered_factors(e))
    }
}

/// `str` of a sum or product of vectors or dyadics, as their `_sympystr`
/// methods print them.
fn str_basis(e: &Expr, k: Compound, print: &mut dyn FnMut(&Expr) -> String) -> String {
    let c = e.context();
    match k {
        Compound::VectorMul | Compound::DyadicMul => {
            let Some((base, measure)) = c.base_and_measure(e) else {
                return String::new();
            };
            let mut m = print(&measure);
            if m.contains(['(', '-', '+']) {
                m = format!("({m})");
            }
            format!("{m}*{}", print(&base))
        }
        Compound::VectorAdd => {
            let Ok(mut parts) = c.separate(e) else {
                return String::new();
            };
            parts.sort_by_key(|(s, _)| sys_name(s).to_string());
            let comps = c.components(e).unwrap_or_default();
            let mut out = Vec::new();
            for (sys, part) in &parts {
                let mine = c.components(part).unwrap_or_default();
                for x in c.base_vectors(sys) {
                    if mine.iter().any(|(b, _)| *b == x) {
                        let m = &comps.iter().find(|(b, _)| *b == x).expect("a component").1;
                        let t = c.vec_py_mul(m, &x).unwrap_or(x);
                        out.push(print(&t));
                    }
                }
            }
            out.join(" + ")
        }
        Compound::DyadicAdd => {
            let mut comps = c.components(e).unwrap_or_default();
            comps.sort_by_key(|(b, _)| b.to_string());
            let parts: Vec<String> = comps
                .iter()
                .map(|(b, m)| {
                    let t = c.vec_py_mul(b, m).unwrap_or_else(|_| b.clone());
                    print(&t)
                })
                .collect();
            parts.join(" + ")
        }
        _ => String::new(),
    }
}

/// Register the vector subsystem (idempotent). Its constructors call it;
/// the bindings call it at start-up.
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| crate::ext::native_vector::register(&Rules));
}
