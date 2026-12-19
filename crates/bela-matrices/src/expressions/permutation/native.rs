//! Native permutation metadata for engine clients that do not load Python.
use crate::Expr;
use crate::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};
use std::sync::OnceLock;

struct NativePermutation;
impl OpaqueDef for NativePermutation {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn free_symbols(&self, _: &Expr) -> Option<Vec<Expr>> {
        Some(vec![])
    }
    fn str(&self, e: &Expr) -> Option<String> {
        super::array_form(e).map(|a| printed(&a, false))
    }
    fn repr(&self, e: &Expr) -> Option<String> {
        super::array_form(e).map(|a| printed(&a, true))
    }
}

fn printed(a: &[usize], repr: bool) -> String {
    if a.is_empty() {
        return if repr { "Permutation()" } else { "()" }.into();
    }
    let mut cycles = bela_combinatorics::perm::forms::cyclic_form(a);
    if a[a.len() - 1] == a.len() - 1 {
        cycles.insert(0, vec![a.len() - 1]);
    }
    let sep = if repr { ", " } else { " " };
    let mut out = if repr { "Permutation" } else { "" }.to_string();
    for cycle in cycles {
        out.push('(');
        out.push_str(
            &cycle
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(sep),
        );
        out.push(')');
    }
    out
}

pub(super) fn class() -> &'static OpaqueClass {
    static CLASS: OnceLock<OpaqueClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        OpaqueClass::new(
            ClassSpec {
                name: "Permutation".into(),
                class_key: (5, 0),
                kind: OpaqueKind::Basic,
                precedence: None,
                given: vec![],
                fact_hooks: 0,
                hooks: hooks::STR | hooks::REPR | hooks::FREE_SYMBOLS,
            },
            Box::new(NativePermutation),
        )
        .expect("native permutation has no assumptions")
    })
}

struct NativeAppliedPermutation;
impl OpaqueDef for NativeAppliedPermutation {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn rebuild(&self, ctx: &crate::Context, args: &[Expr]) -> Option<Expr> {
        let [perm, index] = args else { return None };
        if !bela_core::parameters::evaluate()
            || !matches!(
                index.as_number(),
                Some(bela_core::number::Number::Integer(_))
            )
        {
            return None;
        }
        Some(super::apply(perm, index).unwrap_or_else(|error| {
            bela_core::build::defer_error(error);
            ctx.nan()
        }))
    }
    fn is_pure(&self) -> bool {
        true
    }
    fn needs_host(&self) -> bool {
        false
    }
}

pub(super) fn applied_class() -> &'static OpaqueClass {
    static CLASS: OnceLock<OpaqueClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        OpaqueClass::new(
            ClassSpec {
                name: "AppliedPermutation".into(),
                class_key: (5, 0),
                kind: OpaqueKind::Expr,
                precedence: None,
                given: vec![],
                fact_hooks: 0,
                hooks: hooks::REBUILD,
            },
            Box::new(NativeAppliedPermutation),
        )
        .expect("native applied permutation has no assumptions")
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn native_permutations_without_python() {
        crate::test_support::install_subsystems();
        let c = crate::Context::new();
        for (af, text, repr) in [
            (vec![], "()", "Permutation()"),
            (vec![0, 1], "(1)", "Permutation(1)"),
            (vec![1, 0], "(0 1)", "Permutation(0, 1)"),
            (vec![1, 0, 2], "(2)(0 1)", "Permutation(2)(0, 1)"),
        ] {
            let e = super::super::permutation_node(&c, &af).unwrap();
            assert_eq!(super::super::array_form(&e), Some(af));
            assert_eq!(bela_core::display::to_str(&e), text);
            assert_eq!(bela_core::display::srepr(&e), repr);
        }
    }
}
