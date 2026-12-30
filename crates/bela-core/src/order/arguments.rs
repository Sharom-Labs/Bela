use super::*;

/// The arguments of `e` in SymPy's order (`e.args` in SymPy).
///
/// The order of a sum or product is computed once per node and cached, the
/// way SymPy stores its arguments sorted.
pub fn sympy_args(e: &Expr) -> Vec<Expr> {
    sympy_args_iter(e).cloned().collect()
}

/// Borrow arguments in public SymPy order without allocating an intermediate
/// Vec or cloning native handles. The canonical permutation stays on the node.
pub fn sympy_args_iter(e: &Expr) -> impl ExactSizeIterator<Item = &Expr> + Clone {
    let args = match e.node() {
        Node::Compound(crate::Compound::CoordSys3D, _) => crate::vector_class::sys_sympy_args(e),
        // A codegen `String`'s text is not one of its arguments.
        Node::Compound(crate::Compound::Ext(h), _)
            if crate::ext::family(h.family).hides_sympy_args(*h) =>
        {
            &[]
        }
        _ => e.args(),
    };
    let perm = if matches!(e.node(), Node::Add(_) | Node::Mul(_)) && !e.is_ordered() {
        Some(e.sympy_order(|| {
            let mut idx: Vec<u32> = (0..args.len() as u32).collect();
            if e.maybe_nc() && matches!(e.node(), Node::Mul(_)) {
                // Noncommutative factors come last, in their order
                // (`args_cnc`).
                let (mut c, nc): (Vec<u32>, Vec<u32>) = idx
                    .into_iter()
                    .partition(|&i| crate::assume::commutes(&args[i as usize]));
                c.sort_by(|&i, &j| arg_cmp(&args[i as usize], &args[j as usize]));
                c.extend(nc);
                return c.into_boxed_slice();
            }
            idx.sort_by(|&i, &j| arg_cmp(&args[i as usize], &args[j as usize]));
            idx.into_boxed_slice()
        }))
    } else {
        None
    };
    (0..args.len()).map(move |i| &args[perm.as_ref().map_or(i, |p| p[i] as usize)])
}

/// `e.args_cnc(split_1=False)`: the factors of `Mul.make_args(e)` before
/// the first one that isn't known to commute, and the rest.
pub fn args_cnc(e: &Expr) -> (Vec<Expr>, Vec<Expr>) {
    let mut args = match e.node() {
        Node::Mul(_) => sympy_args(e),
        Node::Opaque(_, _) if crate::opaque::assoc_is_mul(e) == Some(true) => sympy_args(e),
        _ => vec![e.clone()],
    };
    if !e.maybe_nc() {
        return (args, Vec::new());
    }
    let i = args
        .iter()
        .position(|f| !crate::assume::commutes(f))
        .unwrap_or(args.len());
    let nc = args.split_off(i);
    (args, nc)
}

/// The order of the arguments of a sum or product: SymPy keeps the
/// coefficient in front: numbers (sorted among themselves, as in the rare
/// unevaluated product with two), then `zoo`, then the other arguments in
/// `Basic.compare` order.
fn arg_cmp(a: &Expr, b: &Expr) -> Ordering {
    arg_cmp_in(a, b, &mut limited::Unlimited)
}

pub(super) fn arg_cmp_in<S: limited::Steps>(a: &Expr, b: &Expr, steps: &mut S) -> Ordering {
    arg_rank(a)
        .cmp(&arg_rank(b))
        .then_with(|| basic::compare_in(a, b, steps))
}

fn arg_rank(a: &Expr) -> u8 {
    match a.node() {
        Node::Number(_) => 0,
        Node::Special(s) if s.is_number_class() => 0,
        Node::Opaque(c, _) if c.is_number_class() => 0,
        Node::Special(Special::ComplexInfinity) => 1,
        // AccumulationBounds join the coefficient
        Node::Compound(crate::expr::Compound::AccumBounds, _) => 1,
        _ => 2,
    }
}

/// Whether `a` sorts among a product's leading coefficients (so a number
/// prepended to the factors need not stay in front in canonical order).
pub(crate) fn is_leading_factor(a: &Expr) -> bool {
    arg_rank(a) < 2
}
