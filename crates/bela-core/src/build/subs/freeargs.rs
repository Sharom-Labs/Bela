//! SymPy's free-argument traversal (`iterfreeargs`) and what it needs:
//! which nodes bind symbols and their canonical variables.
use crate::Result;
use crate::expr::{Compound, Context, Expr, Node};

/// The variables bound by the outermost expression's own scope, in binder
/// order. For a class that does not introduce a scope, return an empty list.
pub fn binding_symbols(e: &Expr) -> Result<Vec<Expr>> {
    e.context().bound_variables(e)
}

/// Whether `e`'s class has `bound_symbols` (SymPy's `hasattr(e,
/// 'bound_symbols')`: `Lambda`, `Subs`, `ConditionSet`, the classes with
/// limits, a user class defining it).
pub fn has_bound_symbols(e: &Expr) -> bool {
    match e.node() {
        Node::Compound(k, _) => {
            k.has_limits()
                || matches!(
                    k,
                    Compound::ConditionSet
                        | Compound::Lambda
                        | Compound::IdentityFunction
                        | Compound::Subs
                )
        }
        Node::Opaque(class, _) => class.has(crate::opaque::hooks::BOUND_SYMBOLS),
        _ => false,
    }
}

/// Whether `e` has `s` among its subexpressions.
fn contains(e: &Expr, s: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e)).contains(s)
}

impl Context {
    /// `e.canonical_variables.values()`: the symbols `_0`, `_1`, ... that
    /// stand for the bound symbols (for a bound symbol, a name of a free
    /// symbol that is not bound is skipped).
    pub fn canonical_variable_values(&self, e: &Expr) -> Result<Vec<Expr>> {
        let bound = self.bound_variables(e)?;
        let names: Vec<String> = self
            .free_symbols(e)
            .into_iter()
            .filter(|s| !bound.contains(s))
            .filter_map(|s| match s.node() {
                Node::Symbol(symbol) => Some(symbol.name().to_owned()),
                _ => None,
            })
            .collect();
        let mut k = 0usize;
        let mut out = Vec::with_capacity(bound.len());
        for b in &bound {
            let mut name = format!("_{k}");
            k += 1;
            if matches!(b.node(), Node::Symbol(_)) {
                while names.contains(&name) {
                    name = format!("_{k}");
                    k += 1;
                }
            }
            out.push(self.symbol(&name));
        }
        Ok(out)
    }

    /// SymPy's `iterfreeargs(e)` (`sympy.core.traversal`), collected: the
    /// subexpressions breadth first, a node with bound symbols followed by
    /// the parts of its `as_dummy()` that don't contain its canonical
    /// variables; the traversal goes on from the last of those parts (as
    /// SymPy's reuse of its loop variable does), not from the node's own
    /// arguments.
    pub fn iterfreeargs(&self, e: &Expr) -> Result<Vec<Expr>> {
        let mut out = Vec::new();
        let mut queue = vec![e.clone()];
        let mut k = 0;
        while k < queue.len() {
            let i = queue[k].clone();
            k += 1;
            out.push(i.clone());
            let mut last = i.clone();
            if has_bound_symbols(&i) {
                let void = self.canonical_variable_values(&i)?;
                let mut inner = vec![self.basic_as_dummy(&i)?];
                let mut j = 0;
                while j < inner.len() {
                    let a = inner[j].clone();
                    j += 1;
                    inner.extend(crate::order::sympy_args(&a));
                    if !void.iter().any(|v| contains(&a, v)) {
                        out.push(a.clone());
                    }
                    last = a;
                }
            }
            queue.extend(crate::order::sympy_args(&last));
        }
        Ok(out)
    }

    /// Whether any node of `e` binds symbols (else `iterfreeargs` is the
    /// plain breadth-first traversal).
    pub fn has_binding_nodes(&self, e: &Expr) -> bool {
        crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(has_bound_symbols)
    }
}
