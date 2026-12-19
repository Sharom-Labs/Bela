//! A conservative deep-argument map, selected by stage profiles.
//!
//! Only direct phase (atan) siblings with disjoint algebraic arguments
//! qualify. Their algebraic descendants contain no deep-stage callback, so the
//! argument requested after the bottom-up walk is exactly the original one.
//! This is not speculative pre-simplification of arbitrary original subtrees.
use super::*;
use crate::hash::ExprSet;
use bela_core::build::memo::{Setting, memoized_checked};

#[cfg(test)]
#[path = "subexpr_tests.rs"]
mod tests;

const MIN_SIBLINGS: usize = 4;
const MIN_NODES: usize = 256;
const MIN_ARGUMENT_NODES: usize = 64;

fn options_key(opts: SimplifyOpts, units: bool) -> OptsKey {
    (
        opts.ratio.map(f64::to_bits),
        opts.inverse,
        opts.doit,
        opts.rational,
        units,
    )
}

/// No user functions, extension families, unevaluated objects or floating
/// conversion strategies. Integer powers include polynomial denominators.
fn algebraic(e: &Expr, symbols: &mut ExprSet) -> bool {
    for node in post_order(std::slice::from_ref(e)) {
        match node.node() {
            Node::Symbol(_) => {
                symbols.insert(node.clone());
            }
            Node::Number(crate::Number::Integer(_) | crate::Number::Rational(_))
            | Node::Add(_)
            | Node::Mul(_) => {}
            Node::Pow([_, exponent])
                if matches!(exponent.as_number(), Some(crate::Number::Integer(_))) => {}
            _ => return false,
        }
    }
    true
}

fn unary(e: &Expr) -> bool {
    // Log sums measured no whole-call gain; trig/hyperbolic heads may be
    // dominated by a coupled global strategy. Retain only measured phase work.
    matches!(e.node(), Node::Func(Func::Atan, a) if a.len() == 1)
}

/// The existing walker, not a new evaluation strategy. It also preserves the
/// original recursion-limit checks on every algebraic descendant.
fn walk(c: &Context, e: &Expr, opts: SimplifyOpts) -> Result<Vec<Expr>> {
    let mut argument = None;
    let image = c.replace_bottom_up(e, &mut |node| {
        if unary(node) {
            let value = c.simplify(&node.args()[0], opts)?;
            argument = Some(value.clone());
            return c.rebuild(node.node(), vec![value]).map(Some);
        }
        Ok(None)
    })?;
    Ok(vec![image, argument.expect("eligible unary root")])
}

pub(super) fn deep_args(c: &Context, e: &Expr, opts: SimplifyOpts) -> Result<Option<Expr>> {
    // No tree scan, hash set or argument allocation at the default one thread.
    if e.args().len() < MIN_SIBLINGS || !bela_core::par::may_run(e.args().len()) {
        return Ok(None);
    }
    if !matches!(e.node(), Node::Add(_) | Node::Mul(_))
        // A trace session: its workers would simplify the arguments
        // untraced (T0720); the serial path records their steps.
        || bela_core::par::in_serial_scope()
        || e.needs_host()
        || e.maybe_nc()
        || measure_installed()
        || keyless_shorter().is_some()
        || ratio_error().is_some()
        // Reject ordinary algebraic sums before any tree scan or sorting.
        || e.args().iter().any(|node| !unary(node))
        || !bela_core::par::size_at_least(e.args(), MIN_NODES)
    {
        return Ok(None);
    }
    let args = sympy_args(e);
    let mut used_symbols = ExprSet::default();
    for node in &args {
        if !bela_core::par::size_at_least(node.args(), MIN_ARGUMENT_NODES) {
            return Ok(None);
        }
        let mut symbols = ExprSet::default();
        if !algebraic(&node.args()[0], &mut symbols)
            || symbols.is_empty()
            || !used_symbols.is_disjoint(&symbols)
        {
            return Ok(None);
        }
        used_symbols.extend(symbols);
    }
    let key = options_key(opts, quantity_simplifier().is_some());
    let setting = Setting::of(c);
    // A serial memo hit must not become fresh speculative worker evaluation.
    let mut jobs = Vec::new();
    for (index, node) in args.iter().enumerate() {
        let cached = SIMPLIFY.with(|memo| {
            memo.borrow()
                .get(&(setting.clone(), node.args()[0].clone(), key))
                .cloned()
        });
        match cached {
            // A known serial failure must not trigger evaluation of later args.
            Some(Err(_)) => return Ok(None),
            Some(Ok(_)) => {}
            None => jobs.push((index, node)),
        }
    }
    if jobs.len() < MIN_SIBLINGS {
        return Ok(None);
    }
    // Match the root frame of replace_bottom_up; child walks on workers then
    // start at exactly the serial recursion depth, including limit failures.
    crate::recursion::nested(|| {
        let dummies = crate::expr::dummy_count();
        let made = bela_core::par::DummiesMade::default();
        let mapped = made.count(|| {
            crate::settings::without_unreachable_quantity_hook(|| {
                bela_core::par::try_map(&jobs, || false, |(_, node)| walk(c, node, opts).ok())
            })
        })?;
        // Even an ephemeral Dummy that disappeared from the image must replay:
        // subsequent public Dummy indices are part of the serial contract.
        // Another thread's Dummies made meanwhile are not this region's.
        if made.get() > 0 {
            made.give_back(dummies);
            return Ok(None);
        }
        let Some(mapped) = mapped else {
            return Ok(None);
        };
        let mut images = vec![None; args.len()];
        for ((index, _), image) in jobs.iter().zip(mapped) {
            images[*index] = Some(image);
        }
        let mut new = Vec::with_capacity(args.len());
        for (index, node) in args.iter().enumerate() {
            if let Some(image) = images[index].take() {
                // Preserve the caller's simplify memo, including its units-key
                // namespace and normal eviction/stamp rules, in sibling order.
                let value = memoized_checked(
                    &SIMPLIFY,
                    4096,
                    c,
                    &node.args()[0],
                    key,
                    || Ok(image[1].clone()),
                    |_| true,
                )?;
                new.push(if value == image[1] {
                    image[0].clone()
                } else {
                    c.rebuild(node.node(), vec![value])?
                });
            } else {
                // Earlier insertions may have evicted a previously cached arg;
                // the original walker decides whether it still hits the memo.
                new.push(walk(c, node, opts)?[0].clone());
            }
        }
        Ok(Some(if new == args {
            e.clone()
        } else {
            c.rebuild(e.node(), new)?
        }))
    })?
}
