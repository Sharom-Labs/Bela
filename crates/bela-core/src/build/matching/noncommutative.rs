use super::*;

impl Context {
    /// `args_cnc()` (with `split_1`) of a product, for `Mul.matches`:
    /// the commutative factors before the first noncommutative one (or
    /// `[1]`), and the rest.
    fn match_args_cnc(&self, e: &Expr) -> (Vec<Expr>, Vec<Expr>) {
        let args = self.make_mul_args(e);
        let i = args
            .iter()
            .position(|a| !crate::assume::commutes(a))
            .unwrap_or(args.len());
        let (mut c, nc) = (args[..i].to_vec(), args[i..].to_vec());
        if let Some(n) = c.first().and_then(Expr::as_number) {
            if n.is_negative() && !n.is_minus_one() {
                let m = self.number(n.neg());
                c.splice(0..1, [self.int(-1), m]);
            }
        }
        if c.is_empty() {
            c.push(self.one());
        }
        (c, nc)
    }

    /// The noncommutative path of `Mul.matches`.
    pub(super) fn mul_matches_nc(
        &self,
        pat: &Expr,
        expr: &Expr,
        repl: &Repl,
        old: bool,
    ) -> Option<Repl> {
        let (c1, nc1) = self.match_args_cnc(pat);
        let (c2, nc2) = self.match_args_cnc(expr);
        let cs = self.mul_(c1.clone());
        let ce = self.mul_(c2.clone());
        let d = self.matches(&cs, &ce, repl, old);
        if d.as_ref().is_none_or(|d| d.0.is_empty()) && c1 != c2 {
            return None;
        }
        let nc1 = self.matches_expand_pows(nc1)?;
        let nc2 = self.matches_expand_pows(nc2)?;
        self.matches_noncomm(&nc1, &nc2, d.unwrap_or_default())
            .filter(|d| !d.0.is_empty())
    }

    /// `Mul._matches_expand_pows`: positive integer powers become repeated
    /// factors. (SymPy raises a TypeError for other powers it can't
    /// compare with 0 or repeat; so does bela.)
    fn matches_expand_pows(&self, args: Vec<Expr>) -> Option<Vec<Expr>> {
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            if let Node::Pow([b, e]) = a.node() {
                match e.as_number() {
                    Some(Number::Integer(k)) => {
                        if !k.is_negative() && !k.is_zero() {
                            let k = k.to_i64().filter(|&k| k <= 1 << 16)?;
                            out.extend(std::iter::repeat_n(b.clone(), k as usize));
                            continue;
                        }
                    }
                    _ => {
                        // `arg.exp > 0`, then `[arg.base] * arg.exp`
                        let f = crate::assume::facts(e);
                        let msg = match (f.extended_real(), f.extended_positive()) {
                            (Some(false), _) => format!("Invalid comparison of non-real {e}"),
                            (Some(true), Some(false)) => String::new(),
                            (Some(true), Some(true)) => format!(
                                "can't multiply sequence by non-int of type '{}'",
                                crate::order::class_name(e)
                            ),
                            _ => format!("cannot determine truth value of Relational: {e} > 0"),
                        };
                        if !msg.is_empty() {
                            set_match_error(crate::Error::Type(msg));
                            return None;
                        }
                    }
                }
            }
            out.push(a);
        }
        Some(out)
    }

    /// `Mul._matches_noncomm(nodes, targets, repl_dict)`.
    fn matches_noncomm(&self, nodes: &[Expr], targets: &[Expr], repl: Repl) -> Option<Repl> {
        let mut repl = repl;
        let mut agenda: Vec<(usize, usize)> = Vec::new();
        let (mut ni, mut ti) = (0, 0);
        // wildcard index -> (begin, end) of the targets it matches, in
        // insertion order
        let mut wild: Vec<(usize, (usize, usize))> = Vec::new();
        let is_wild = |e: &Expr| matches!(e.node(), Node::Symbol(s) if s.is_wild());
        while ti < targets.len() && ni < nodes.len() {
            let node = &nodes[ni];
            if is_wild(node) {
                // _matches_add_wildcard
                match wild.iter_mut().find(|(k, _)| *k == ni) {
                    Some((_, r)) => r.1 = ti,
                    None => wild.push((ni, (ti, ti))),
                }
            }
            if let Some((states, found)) = self.matches_new_states(&wild, ni, ti, nodes, targets) {
                agenda.extend(states);
                if let Some(found) = found {
                    for (k, v) in &found.0 {
                        repl.insert(k, v);
                    }
                }
            }
            let (n, t) = agenda.pop()?;
            (ni, ti) = (n, t);
        }
        Some(repl)
    }

    /// `Mul._matches_new_states`.
    #[allow(clippy::type_complexity)]
    fn matches_new_states(
        &self,
        wild: &[(usize, (usize, usize))],
        ni: usize,
        ti: usize,
        nodes: &[Expr],
        targets: &[Expr],
    ) -> Option<(Vec<(usize, usize)>, Option<Repl>)> {
        let (node, target) = (&nodes[ni], &targets[ti]);
        if ti + 1 >= targets.len() && ni + 1 < nodes.len() {
            return None;
        }
        if matches!(node.node(), Node::Symbol(s) if s.is_wild()) {
            let range = |k: usize| wild.iter().find(|(i, _)| *i == k).map(|(_, r)| *r).unwrap();
            // _matches_match_wilds
            let (begin, end) = range(ni);
            let terms = &targets[begin..=end];
            let mult = if terms.len() > 1 {
                self.mul_(terms.to_vec())
            } else {
                terms[0].clone()
            };
            let found = self
                .matches(node, &mult, &Repl::default(), false)
                .filter(|d| !d.0.is_empty())?;
            // _matches_get_other_nodes: the same wildcard elsewhere must
            // match the same targets.
            for (k, (ob, oe)) in wild {
                if nodes[*k] != *node {
                    continue;
                }
                let other = &targets[*ob..=*oe];
                let current = &targets[begin..=end];
                if current.iter().zip(other).any(|(a, b)| a != b) {
                    return None;
                }
            }
            let mut states = vec![(ni, ti + 1)];
            if ni + 1 < nodes.len() {
                states.push((ni + 1, ti + 1));
            }
            return Some((states, Some(found)));
        }
        if ni + 1 >= nodes.len() && ti + 1 < targets.len() {
            return None;
        }
        match self
            .matches(node, target, &Repl::default(), false)
            .filter(|d| !d.0.is_empty())
        {
            Some(d) => Some((vec![(ni + 1, ti + 1)], Some(d))),
            None if node == target => Some((vec![(ni + 1, ti + 1)], None)),
            None => None,
        }
    }
}
