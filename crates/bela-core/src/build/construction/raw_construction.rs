use super::*;

impl Context {
    /// `Add(*args, evaluate=False)`.
    pub fn add_unevaluated(&self, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        if args.iter().any(Expr::has_units) {
            crate::dimension::units::sum_dimension(&args)?;
            let args = args
                .iter()
                .map(|e| crate::dimension::units::coherent(e).clone())
                .collect();
            return Ok(self.ordered_assoc(args, Node::Add, 0));
        }
        Ok(self.ordered_assoc(args, Node::Add, 0))
    }

    /// `Mul(*args, evaluate=False)`.
    pub fn mul_unevaluated(&self, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        if args.iter().any(Expr::has_units) {
            crate::dimension::units::product_dimension(&args)?;
            let args = args
                .iter()
                .map(|e| crate::dimension::units::coherent(e).clone())
                .collect();
            return Ok(self.ordered_assoc(args, Node::Mul, 1));
        }
        Ok(self.ordered_assoc(args, Node::Mul, 1))
    }

    /// `Pow(base, exp, evaluate=False)`.
    pub fn pow_unevaluated(&self, base: &Expr, exp: &Expr) -> Result<Expr> {
        self.check_all([base, exp])?;
        if base.has_units() || exp.has_units() {
            crate::dimension::units::power_dimension(base, exp)?;
        }
        let r = self.raw_pow(
            crate::dimension::units::coherent(base),
            crate::dimension::units::coherent(exp),
        );
        // The constructor postprocessors run unevaluated too.
        if let Some(ext) = crate::ext::opaque::pow_postprocessor(base, exp) {
            return ext.postprocess_pow(self, &r);
        }
        Ok(r)
    }

    /// `f(*args, evaluate=False)`.
    pub fn func_unevaluated(&self, f: Func, args: &[Expr]) -> Result<Expr> {
        if f == Func::Heaviside && args.len() == 1 {
            return self.func_unevaluated(f, &[args[0].clone(), self.half()]);
        }
        if args.len() < f.arity() || args.len() > f.max_arity() {
            return Err(Error::Arity {
                func: f,
                expected: f.arity(),
                got: args.len(),
            });
        }
        self.check_all(args)?;
        let args = if args.iter().any(Expr::has_units) {
            crate::dimension::units::function_arguments(self, f, args)?
        } else {
            args.to_vec()
        };
        if matches!(f, Func::Min | Func::Max) {
            return Ok(self.minmax_raw(f, args));
        }
        Ok(self.intern(Node::Func(f, args.into())))
    }

    /// Construct a node like `node` with new arguments, without evaluating.
    pub fn rebuild_raw(&self, node: &Node, args: Vec<Expr>) -> Expr {
        let args = keep_unchanged(node, args);
        match node {
            Node::Number(n) => self.number(n.clone()),
            Node::Symbol(_) | Node::Str(_) => self.intern(node.clone()),
            Node::Special(s) => self.special(*s),
            Node::Add(_) => self.raw_add(args),
            Node::Mul(_) => self.raw_mul(args),
            Node::Pow(_) => self.raw_pow(&args[0], &args[1]),
            Node::Func(f @ (Func::Min | Func::Max), _) => self.minmax_raw(*f, args),
            Node::Func(f, _) => self.intern(Node::Func(*f, args.into())),
            Node::Apply(h, _) => self.intern(Node::Apply(h.clone(), args.into())),
            Node::Compound(k @ crate::Compound::Ext(h), old)
                if h.has(crate::ext::flags::NATIVE_SYMBOL) && args.len() == 3 =>
            {
                let mut args = args;
                args.push(old[3].clone());
                self.intern(Node::Compound(*k, args.into()))
            }
            Node::Compound(crate::Compound::NonElementaryIntegral, old)
                if !crate::integration::claim_holds(old, &args) =>
            {
                self.intern(Node::Compound(crate::Compound::Integral, args.into()))
            }
            Node::Compound(k, _) => self.intern(Node::Compound(*k, args.into())),
            Node::Opaque(c, _) => self.intern(Node::Opaque(c.clone(), args.into())),
        }
    }

    // -- unevaluated construction (SymPy's `_from_args`, `evaluate=False`) --

    fn raw_assoc(&self, mut args: Vec<Expr>, kind: fn(Box<[Expr]>) -> Node, identity: i64) -> Expr {
        match args.len() {
            0 => self.int(identity),
            1 => args.pop().unwrap(),
            _ => {
                args.sort_unstable();
                self.intern(kind(args.into()))
            }
        }
    }

    /// `Add(*args, evaluate=False)` from user code, keeping the order
    /// given: in SymPy's canonical order it is the canonical node;
    /// otherwise a node of its own, as SymPy compares argument tuples.
    /// (Internal construction uses `raw_add`/`raw_mul`, which canonicalize.)
    pub fn ordered_assoc(
        &self,
        args: Vec<Expr>,
        kind: fn(Box<[Expr]>) -> Node,
        identity: i64,
    ) -> Expr {
        if args.len() < 2 {
            return self.raw_assoc(args, kind, identity);
        }
        let given = args.clone();
        let canonical = match kind(Box::new([])) {
            Node::Mul(_) => self.raw_mul(args),
            _ => self.raw_assoc(args, kind, identity),
        };
        if crate::order::sympy_args(&canonical) == given {
            canonical
        } else {
            self.intern_ordered(kind(given.into()))
        }
    }

    /// `Add._from_args(args)`.
    pub fn raw_add(&self, args: Vec<Expr>) -> Expr {
        self.raw_assoc(args, Node::Add, 0)
    }

    /// `Mul._from_args(args)`. Noncommutative factors keep their order,
    /// after the commutative ones.
    pub fn raw_mul(&self, args: Vec<Expr>) -> Expr {
        if args.len() > 1 && args.iter().any(Expr::maybe_nc) {
            let (mut c, nc): (Vec<Expr>, Vec<Expr>) =
                args.iter().cloned().partition(crate::assume::commutes);
            if !nc.is_empty() {
                c.sort_unstable();
                c.extend(nc);
                return self.intern(Node::Mul(c.into()));
            }
        }
        self.raw_assoc(args, Node::Mul, 1)
    }

    /// `Pow(b, e, evaluate=False)`.
    pub fn raw_pow(&self, b: &Expr, e: &Expr) -> Expr {
        self.intern(Node::Pow([b.clone(), e.clone()]))
    }
}
