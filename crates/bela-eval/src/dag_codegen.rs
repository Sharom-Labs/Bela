//! Opt-in algebraic scalar codegen. This DCE/CSE graph deliberately does not
//! change the interpreter tape or the SymPy CSE dialect.
use std::collections::HashMap;

use bela_core::{Error, Expr, Result, number::Number};

use crate::{Instruction as I, Literal, Program, Register, Unary};

/// Generate a residual and its row-major Jacobian by symbolically propagating
/// adjoints on one shared scalar arithmetic graph. This real-only path uses
/// algebraic identities (including powers of a reciprocal), so rounding,
/// signed zeros and intermediate overflow can differ from `JacobianProgram`.
/// The caller must keep samples in a finite, differentiable domain.
pub struct JacobianCodegen {
    tape: Program,
}

impl JacobianCodegen {
    pub fn compile(inputs: &[Expr], residuals: &[Expr]) -> Result<Self> {
        let primal = crate::lower::compile_primal(inputs, residuals)?;
        if primal.requires_complex() {
            return Err(Error::Unsupported(
                "Jacobian source graph is real-only".into(),
            ));
        }
        let mut graph = Graph::new(primal.input_count());
        let mut map: Vec<_> = (0..primal.input_count())
            .map(|id| Value(id, false))
            .collect();
        for op in primal.instructions() {
            let at = |r: Register| map[r as usize];
            let v = match *op {
                I::Load(k) => graph.constant(primal.machine_literals[k as usize].re),
                I::Add(a, b) => graph.add(at(a), at(b)),
                I::Mul(a, b) => graph.mul(at(a), at(b)),
                I::PowI(a, e) => graph.power(at(a), e),
                I::Unary(f, a) => graph.unary(f, at(a)),
                I::Pow(..) => {
                    return Err(Error::Unsupported(
                        "Jacobian source graph requires integer exponents".into(),
                    ));
                }
                I::Elementary(..) | I::Binary(..) | I::Select(..) | I::Numeric(_) => {
                    return Err(Error::Unsupported(
                        "Jacobian source graph of a program for any expression".into(),
                    ));
                }
            };
            map.push(v);
        }
        let mut outputs: Vec<_> = primal.outputs.iter().map(|&r| map[r as usize]).collect();
        let count = graph.ops.len();
        let roots = outputs.clone();
        for &root in &roots {
            outputs.extend(graph.adjoints(root, count)?);
        }
        // A forward column can expose a shared inner partial (e.g. a
        // rotation derivative). Try whole columns and then individual entries,
        // charging only arithmetic still reachable from the complete block.
        if count
            .saturating_mul(inputs.len())
            .saturating_mul(roots.len())
            <= 8192
        {
            graph.choose_partials(&roots, count, &mut outputs)?;
        }
        Ok(Self {
            tape: graph.to_tape(&outputs),
        })
    }

    pub fn emit_c(&self) -> Result<String> {
        self.tape.emit_algebraic(false)
    }
    pub fn emit_rust(&self) -> Result<String> {
        self.tape.emit_algebraic(true)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
struct Value(usize, bool);
impl Value {
    fn neg(self) -> Self {
        Self(self.0, !self.1)
    }
    fn unsigned(self) -> Self {
        Self(self.0, false)
    }
    fn with_sign(self, negative: bool) -> Self {
        Self(self.0, self.1 ^ negative)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Op {
    Input,
    Constant(u64),
    Add(Value, Value),
    Mul(Value, Value),
    PowI(Value, i32),
    Unary(Unary, Value),
}
struct Graph {
    n: usize,
    ops: Vec<Op>,
    intern: HashMap<Op, Value>,
    zero: Value,
    one: Value,
}
impl Graph {
    fn new(n: usize) -> Self {
        let mut g = Self {
            n,
            ops: vec![Op::Input; n],
            intern: HashMap::new(),
            zero: Value(n, false),
            one: Value(n + 1, false),
        };
        g.constant(0.0);
        g.constant(1.0);
        g
    }
    fn node(&mut self, op: Op) -> Value {
        *self.intern.entry(op).or_insert_with(|| {
            let value = Value(self.ops.len(), false);
            self.ops.push(op);
            value
        })
    }
    fn constant(&mut self, a: f64) -> Value {
        self.node(Op::Constant(a.abs().to_bits()))
            .with_sign(a < 0.0)
    }
    fn number(&self, a: Value) -> Option<f64> {
        match self.ops[a.0] {
            Op::Constant(bits) => Some(f64::from_bits(bits).copysign(if a.1 { -1. } else { 1. })),
            _ => None,
        }
    }
    fn add(&mut self, mut a: Value, mut b: Value) -> Value {
        if a.0 == self.zero.0 {
            return b;
        }
        if b.0 == self.zero.0 {
            return a;
        }
        if a == b.neg() {
            return self.zero;
        }
        if a == b {
            let two = self.constant(2.);
            return self.mul(two, a);
        }
        if let (Some(x), Some(y)) = (self.number(a), self.number(b))
            && (x + y).is_finite()
        {
            return self.constant(x + y);
        }
        if let (Op::Mul(a1, a2), Op::Mul(b1, b2)) = (self.ops[a.0], self.ops[b.0]) {
            for (factor, other) in [(a1, a2), (a2, a1)] {
                let rest = if factor == b1 {
                    b2
                } else if factor == b2 {
                    b1
                } else {
                    continue;
                };
                let sum = self.add(other.with_sign(a.1), rest.with_sign(b.1));
                return self.mul(factor, sum);
            }
        }
        if (self.number(a).is_some(), a.0) > (self.number(b).is_some(), b.0) {
            std::mem::swap(&mut a, &mut b);
        }
        self.node(Op::Add(a.unsigned(), b.with_sign(a.1)))
            .with_sign(a.1)
    }
    fn mul(&mut self, mut a: Value, mut b: Value) -> Value {
        let sign = a.1 ^ b.1;
        a = a.unsigned();
        b = b.unsigned();
        if a == self.zero || b == self.zero {
            return self.zero;
        }
        if a == self.one {
            return b.with_sign(sign);
        }
        if b == self.one {
            return a.with_sign(sign);
        }
        if let (Some(x), Some(y)) = (self.number(a), self.number(b))
            && (x * y).is_finite()
        {
            return self.constant(x * y).with_sign(sign);
        }
        // A scaled reciprocal is commonly used both by a quotient and its
        // derivatives. Give it a canonical home in a three-factor product.
        for (outer, inner) in [(a, b), (b, a)] {
            if let Op::Mul(x, y) = self.ops[inner.0] {
                for (first, rest) in [(x, y), (y, x)] {
                    if (matches!(self.ops[outer.0], Op::PowI(_, -1))
                        && self.number(first).is_some())
                        || (self.number(outer).is_some()
                            && matches!(self.ops[first.0], Op::PowI(_, -1)))
                    {
                        let scaled = self.mul_binary(outer, first);
                        return self.mul_binary(scaled, rest).with_sign(sign);
                    }
                }
            }
        }
        self.mul_binary(a, b).with_sign(sign)
    }
    fn mul_binary(&mut self, mut a: Value, mut b: Value) -> Value {
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        self.node(Op::Mul(a, b))
    }
    fn unary(&mut self, f: Unary, a: Value) -> Value {
        match f {
            Unary::Sin => self.node(Op::Unary(f, a.unsigned())).with_sign(a.1),
            Unary::Cos => self.node(Op::Unary(f, a.unsigned())),
            _ => self.node(Op::Unary(f, a)),
        }
    }
    fn power(&mut self, a: Value, e: i32) -> Value {
        match e {
            0 => self.one,
            1 => a,
            2 => self.mul(a, a),
            -8..=-2 => {
                let inv = self.power(a, -1);
                self.power(inv, -e)
            }
            _ => self
                .node(Op::PowI(a.unsigned(), e))
                .with_sign(a.1 && e % 2 != 0),
        }
    }
    fn choose_partials(
        &mut self,
        roots: &[Value],
        count: usize,
        outputs: &mut [Value],
    ) -> Result<()> {
        let mut score = self.cost(outputs);
        for j in 0..self.n {
            let mut tangent = vec![self.zero; count];
            tangent[j] = self.one;
            for i in self.n..count {
                let at = |a: Value| tangent[a.0].with_sign(a.1);
                tangent[i] = match self.ops[i] {
                    Op::Input | Op::Constant(_) => self.zero,
                    Op::Add(a, b) => self.add(at(a), at(b)),
                    Op::Mul(a, b) => {
                        let da = self.mul(at(a), b);
                        let db = self.mul(a, at(b));
                        self.add(da, db)
                    }
                    op => {
                        let (a, local) = self.local(i, op)?;
                        self.mul(at(a), local)
                    }
                };
            }
            let old: Vec<_> = (0..roots.len())
                .map(|i| outputs[roots.len() + i * self.n + j])
                .collect();
            let new: Vec<_> = roots.iter().map(|r| tangent[r.0].with_sign(r.1)).collect();
            for (i, &v) in new.iter().enumerate() {
                outputs[roots.len() + i * self.n + j] = v;
            }
            let together = self.cost(outputs);
            if together < score {
                score = together;
                continue;
            }
            for (i, &v) in old.iter().enumerate() {
                outputs[roots.len() + i * self.n + j] = v;
            }
            for i in 0..roots.len() {
                if old[i] == new[i] {
                    continue;
                }
                let slot = roots.len() + i * self.n + j;
                outputs[slot] = new[i];
                let candidate = self.cost(outputs);
                if candidate < score {
                    score = candidate;
                } else {
                    outputs[slot] = old[i];
                }
            }
        }
        Ok(())
    }
    fn cost(&self, outputs: &[Value]) -> usize {
        self.live(outputs)
            .into_iter()
            .zip(&self.ops)
            .filter(|(live, op)| *live && !matches!(op, Op::Input | Op::Constant(_)))
            .count()
            + outputs.iter().filter(|v| v.1).count()
    }
    fn local(&mut self, i: usize, op: Op) -> Result<(Value, Value)> {
        Ok(match op {
            Op::PowI(a, -1) => {
                let inv = Value(i, false);
                (a, self.mul(inv, inv).neg())
            }
            Op::PowI(a, e) => {
                let power = e
                    .checked_sub(1)
                    .ok_or_else(|| Error::Overflow("Jacobian power derivative exponent".into()))?;
                let p = self.power(a, power);
                let k = self.constant(f64::from(e));
                (a, self.mul(k, p))
            }
            Op::Unary(f, a) => {
                let local = match f {
                    Unary::Sin => self.unary(Unary::Cos, a),
                    Unary::Cos => self.unary(Unary::Sin, a).neg(),
                    Unary::Exp => Value(i, false),
                    Unary::Expm1 => self.unary(Unary::Exp, a),
                    Unary::Log => self.power(a, -1),
                    Unary::Log1p => {
                        let p = self.add(self.one, a);
                        self.power(p, -1)
                    }
                    _ => {
                        return Err(Error::Unsupported(
                            "unary derivative not supported by Jacobian source graph".into(),
                        ));
                    }
                };
                (a, local)
            }
            _ => unreachable!(),
        })
    }
    fn adjoints(&mut self, root: Value, count: usize) -> Result<Vec<Value>> {
        let mut adj = vec![self.zero; count];
        adj[root.0] = self.one.with_sign(root.1);
        for i in (self.n..=root.0).rev() {
            let d = adj[i];
            if d == self.zero {
                continue;
            }
            let (a, b) = match self.ops[i] {
                Op::Input | Op::Constant(_) => continue,
                Op::Add(a, b) => ((a, d), Some((b, d))),
                Op::Mul(a, b) => ((a, self.mul(d, b)), Some((b, self.mul(d, a)))),
                Op::PowI(a, -1) => {
                    // -d*r*r, instead of evaluating the denominator again.
                    let inv = Value(i, false);
                    let t = self.mul(d, inv);
                    ((a, self.mul(t, inv).neg()), None)
                }
                op => {
                    let (a, local) = self.local(i, op)?;
                    ((a, self.mul(d, local)), None)
                }
            };
            for (r, delta) in [Some(a), b].into_iter().flatten() {
                adj[r.0] = self.add(adj[r.0], delta.with_sign(r.1));
            }
        }
        adj.truncate(self.n);
        Ok(adj)
    }

    fn live(&self, outputs: &[Value]) -> Vec<bool> {
        let mut live = vec![false; self.ops.len()];
        for &v in outputs {
            live[v.0] = true;
        }
        for (i, op) in self.ops.iter().enumerate().rev() {
            if !live[i] {
                continue;
            }
            match *op {
                Op::Add(a, b) | Op::Mul(a, b) => {
                    live[a.0] = true;
                    live[b.0] = true;
                }
                Op::PowI(a, _) | Op::Unary(_, a) => live[a.0] = true,
                _ => (),
            }
        }
        live
    }

    fn to_tape(&self, outputs: &[Value]) -> Program {
        let live = self.live(outputs);
        let mut e = Tape {
            p: Program {
                inputs: self.n,
                code: vec![],
                literals: vec![],
                machine_literals: vec![],
                numeric: Vec::new(),
                choices: Vec::new(),
                outputs: vec![],
                requires_complex: false,
                batch: Default::default(),
            },
            map: (0..self.ops.len()).map(|i| i as Register).collect(),
            neg: HashMap::new(),
            minus_one: None,
        };
        for (i, op) in self.ops.iter().enumerate().skip(self.n) {
            if !live[i] {
                continue;
            }
            let r = match *op {
                Op::Input => unreachable!(),
                Op::Constant(bits) => e.load(f64::from_bits(bits)),
                Op::Add(a, b) => {
                    let a = e.reg(a);
                    let b = e.reg(b);
                    e.push(I::Add(a, b))
                }
                Op::Mul(a, b) => {
                    let a = e.reg(a);
                    let b = e.reg(b);
                    e.push(I::Mul(a, b))
                }
                Op::PowI(a, n) => {
                    let a = e.reg(a);
                    e.push(I::PowI(a, n))
                }
                Op::Unary(f, a) => {
                    let a = e.reg(a);
                    e.push(I::Unary(f, a))
                }
            };
            e.map[i] = r;
        }
        e.p.outputs = outputs.iter().map(|&v| e.reg(v)).collect();
        e.p
    }
}
struct Tape {
    p: Program,
    map: Vec<Register>,
    neg: HashMap<Register, Register>,
    minus_one: Option<Register>,
}
impl Tape {
    fn push(&mut self, op: I) -> Register {
        let r = self.p.register_count() as Register;
        self.p.code.push(op);
        r
    }
    fn load(&mut self, value: f64) -> Register {
        let i = self.p.machine_literals.len() as u32;
        self.p.literals.push(Literal::Number(
            Number::float(value).expect("finite graph literal"),
        ));
        self.p.machine_literals.push(value.into());
        self.push(I::Load(i))
    }
    fn reg(&mut self, v: Value) -> Register {
        let r = self.map[v.0];
        if !v.1 {
            return r;
        }
        if let Some(&s) = self.neg.get(&r) {
            return s;
        }
        let m = if let Some(m) = self.minus_one {
            m
        } else {
            let m = self.load(-1.);
            self.minus_one = Some(m);
            m
        };
        let s = self.push(I::Mul(m, r));
        self.neg.insert(r, s);
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::JacobianProgram;
    use bela_core::Context;

    #[test]
    fn adjoints_share_reciprocal_and_match_symbolic_jacobian() {
        let c = Context::new();
        let x = c.symbol("x");
        let y = c.symbol("y");
        let inputs = [x.clone(), y.clone()];
        let den = &y + 3;
        let residuals = [(-&x).sin() / &den, x.cos() * den.powi(-2)];
        let fast = JacobianCodegen::compile(&inputs, &residuals).unwrap();
        let strict = JacobianProgram::compile(&inputs, &residuals).unwrap();
        for p in [[0.2, 1.3], [2.6, -2.9], [1.5, -4.0]] {
            let expected = strict.program().evaluate(&p).unwrap();
            let actual = fast.tape.evaluate(&p).unwrap();
            for (a, b) in actual.into_iter().zip(expected) {
                assert!((a - b).abs() <= 1e-13 * b.abs().max(1.0), "{a} vs {b}");
            }
        }
        for source in [fast.emit_c().unwrap(), fast.emit_rust().unwrap()] {
            assert_eq!(source.matches("1.0 / ").count(), 1);
        }
    }

    #[test]
    fn constant_output_and_direct_input_have_constant_jacobians() {
        let c = Context::new();
        let x = c.symbol("x");
        let inputs = [x.clone()];
        let fast = JacobianCodegen::compile(&inputs, &[c.int(-3), x]).unwrap();
        assert_eq!(fast.tape.evaluate(&[2.]).unwrap(), [-3., 2., 0., 1.]);
    }
}
