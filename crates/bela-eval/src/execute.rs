use std::ops::{Add, Mul};

use bela_core::{Error, Result};

use super::{Complex64, Instruction, Program, Unary};

/// Maximum number of points processed by each bytecode dispatch in batch mode.
pub const TILE_WIDTH: usize = 128;

use super::batch::{Operation, tile_width};

mod sealed {
    pub trait Sealed {}
    impl Sealed for f64 {}
    impl Sealed for super::Complex64 {}
}

/// Supported machine scalar types: `f64` and [`Complex64`].
#[allow(private_bounds)]
pub trait Scalar:
    sealed::Sealed + Copy + Default + Add<Output = Self> + Mul<Output = Self>
{
    #[doc(hidden)]
    const COMPLEX: bool;
    #[doc(hidden)]
    fn literal(z: Complex64) -> Self;
    #[doc(hidden)]
    fn pow(self, exponent: Self) -> Self;
    #[doc(hidden)]
    fn powi(self, exponent: i32) -> Self;
    #[doc(hidden)]
    fn sin(self) -> Self;
    #[doc(hidden)]
    fn cos(self) -> Self;
    #[doc(hidden)]
    fn sin_cos(self) -> (Self, Self) {
        (self.sin(), self.cos())
    }
    #[doc(hidden)]
    fn tan(self) -> Self;
    #[doc(hidden)]
    fn sinh(self) -> Self;
    #[doc(hidden)]
    fn cosh(self) -> Self;
    #[doc(hidden)]
    fn tanh(self) -> Self;
    #[doc(hidden)]
    fn exp(self) -> Self;
    #[doc(hidden)]
    fn ln(self) -> Self;
    #[doc(hidden)]
    fn ln_1p(self) -> Self;
    #[doc(hidden)]
    fn exp_m1(self) -> Self;
}

macro_rules! primitives {
    ($t:ty; $($f:ident),*) => {$(
        #[inline]
        fn $f(self) -> Self { <$t>::$f(self) }
    )*};
}

impl Scalar for f64 {
    const COMPLEX: bool = false;
    #[inline]
    fn literal(z: Complex64) -> Self {
        z.re
    }
    #[inline]
    fn pow(self, exponent: Self) -> Self {
        self.powf(exponent)
    }
    primitives!(f64; sin, cos, tan, sinh, cosh, tanh, exp, ln, ln_1p, exp_m1);
    #[inline]
    fn sin_cos(self) -> (Self, Self) {
        f64::sin_cos(self)
    }
    #[inline]
    fn powi(self, exponent: i32) -> Self {
        f64::powi(self, exponent)
    }
}

impl Scalar for Complex64 {
    const COMPLEX: bool = true;
    #[inline]
    fn literal(z: Complex64) -> Self {
        z
    }
    #[inline]
    fn pow(self, exponent: Self) -> Self {
        // powf handles zero imaginary exponents without computing ln(z)*0.
        if exponent.im == 0.0 {
            self.powf(exponent.re)
        } else {
            self.powc(exponent)
        }
    }
    fn ln_1p(self) -> Self {
        Complex64::new(1.0 + self.re, self.im).ln()
    }
    fn exp_m1(self) -> Self {
        self.exp() - 1.0
    }
    primitives!(Complex64; sin, cos, tan, sinh, cosh, tanh, exp, ln);
    #[inline]
    fn powi(self, exponent: i32) -> Self {
        Complex64::powi(&self, exponent)
    }
}

// Specialize each unary arm *outside* the lane loop (the callback is inlined
// with a concrete arithmetic primitive, not a function pointer).
macro_rules! unary {
    ($op:expr, $apply:ident) => {
        match $op {
            Unary::Sin => $apply!(sin),
            Unary::Cos => $apply!(cos),
            Unary::Tan => $apply!(tan),
            Unary::Sinh => $apply!(sinh),
            Unary::Cosh => $apply!(cosh),
            Unary::Tanh => $apply!(tanh),
            Unary::Exp => $apply!(exp),
            Unary::Log => $apply!(ln),
            Unary::Log1p => $apply!(ln_1p),
            Unary::Expm1 => $apply!(exp_m1),
        }
    };
}

/// Reusable storage for scalar or tiled batch evaluation. One scratch value
/// can be used across multiple programs of the same scalar type.
#[derive(Debug, Default)]
pub struct Scratch<T> {
    registers: Vec<T>,
    loaded: Option<(usize, usize, usize)>,
}

impl Program {
    /// Evaluate one input point, allocating the result and temporary storage.
    pub fn evaluate<T: Scalar>(&self, inputs: &[T]) -> Result<Vec<T>> {
        let mut out = vec![T::default(); self.outputs.len()];
        self.evaluate_into(inputs, &mut out, &mut Scratch::default())?;
        Ok(out)
    }

    /// Evaluate one input point into caller-owned storage. Output length must
    /// match [`Self::output_registers`]. No allocation once scratch is sized.
    pub fn evaluate_into<T: Scalar>(
        &self,
        inputs: &[T],
        out: &mut [T],
        scratch: &mut Scratch<T>,
    ) -> Result<()> {
        self.check_layout::<T>(inputs.len(), out.len())?;
        scratch.loaded = None;
        let r = &mut scratch.registers;
        resize(r, self.register_count())?;
        r[..self.inputs].copy_from_slice(inputs);
        for (i, op) in self.code.iter().enumerate() {
            r[self.inputs + i] = match *op {
                Instruction::Load(k) => T::literal(self.machine_literals[k as usize]),
                Instruction::Add(a, b) => r[a as usize] + r[b as usize],
                Instruction::Mul(a, b) => r[a as usize] * r[b as usize],
                Instruction::Pow(a, b) => r[a as usize].pow(r[b as usize]),
                Instruction::PowI(a, e) => r[a as usize].powi(e),
                Instruction::Unary(op, a) => {
                    macro_rules! apply {
                        ($f:ident) => {
                            r[a as usize].$f()
                        };
                    }
                    unary!(op, apply)
                }
            };
        }
        for (out, &reg) in out.iter_mut().zip(&self.outputs) {
            *out = r[reg as usize];
        }
        Ok(())
    }

    /// Evaluate independent points in columns. `inputs[j][p]` is input `j`
    /// at point `p`; `out[k][p]` receives output `k`. Each input column must have length `points` or one (broadcast).
    /// Output columns must have length `points`. Scratch depends only on
    /// the number of registers and the tile width, not on the batch length.
    pub fn evaluate_batch_into<T: Scalar>(
        &self,
        points: usize,
        inputs: &[&[T]],
        out: &mut [&mut [T]],
        scratch: &mut Scratch<T>,
    ) -> Result<()> {
        self.check_layout::<T>(inputs.len(), out.len())?;
        if inputs.iter().any(|c| c.len() != points && c.len() != 1)
            || out.iter().any(|c| c.len() != points)
        {
            return Err(Error::InvalidArgument(
                "evaluator batch column length differs from point count".into(),
            ));
        }
        if points == 0 || out.is_empty() {
            return Ok(());
        }
        let max_width = points.min(tile_width::<T>(self.register_count()));
        let storage = self
            .register_count()
            .checked_mul(max_width)
            .ok_or(Error::Memory)?;
        scratch.loaded = None;
        let buf = &mut scratch.registers;
        resize(buf, storage)?;
        for start in (0..points).step_by(max_width) {
            let width = (points - start).min(max_width);
            let end = start + width;
            for (reg, col) in inputs.iter().enumerate() {
                let dst = &mut buf[reg * width..(reg + 1) * width];
                if let [scalar] = **col {
                    dst.fill(scalar);
                } else {
                    dst.copy_from_slice(&col[start..end]);
                }
            }
            self.execute_tile(width, start, buf, out);
        }
        Ok(())
    }

    // Transport adapters can load directly into the interpreter register
    // tile without allocating or copying a separate input array.
    pub fn transport_tile_width<T: Scalar>(&self) -> usize {
        tile_width::<T>(self.register_count())
    }

    /// Prepare the register tile, reading input column `j` via `read`.
    pub fn load_tile<T: Scalar>(
        &self,
        width: usize,
        scratch: &mut Scratch<T>,
        mut read: impl FnMut(usize, &mut [T]),
    ) -> Result<()> {
        if width > self.transport_tile_width::<T>() {
            return Err(Error::InvalidArgument("oversized evaluator tile".into()));
        }
        resize(
            &mut scratch.registers,
            self.register_count()
                .checked_mul(width)
                .ok_or(Error::Memory)?,
        )?;
        scratch.loaded = Some((width, self.inputs, self.register_count()));
        for j in 0..self.inputs {
            read(j, &mut scratch.registers[j * width..(j + 1) * width]);
        }
        Ok(())
    }

    /// Execute a loaded tile into Rust-owned columns, without host callbacks.
    pub fn evaluate_loaded_tile<T: Scalar>(
        &self,
        scratch: &mut Scratch<T>,
        out: &mut [&mut [T]],
    ) -> Result<()> {
        self.check_layout::<T>(self.inputs, out.len())?;
        let Some((width, inputs, registers)) = scratch.loaded.take() else {
            return Err(Error::InvalidArgument("no prepared evaluator tile".into()));
        };
        if inputs != self.inputs
            || registers != self.register_count()
            || out.iter().any(|col| col.len() != width)
        {
            return Err(Error::InvalidArgument(
                "prepared evaluator tile shape mismatch".into(),
            ));
        }
        self.execute_tile(width, 0, &mut scratch.registers, out);
        Ok(())
    }

    fn execute_tile<T: Scalar>(
        &self,
        width: usize,
        offset: usize,
        buf: &mut [T],
        out: &mut [&mut [T]],
    ) {
        for &(dest, op, direct) in self.batch.ops() {
            let (src, dsts) = buf.split_at_mut(dest * width);
            let reg = |r: u32| &src[r as usize * width..(r as usize + 1) * width];
            if let Operation::AddSinCos { a, b, sin, cos } = op {
                let (first, second) = (sin.min(cos) as usize, sin.max(cos) as usize);
                let (sum, tail) = dsts.split_at_mut((first - dest) * width);
                let (lo, hi) = tail.split_at_mut((second - first) * width);
                let (s, c) = if sin < cos { (lo, hi) } else { (hi, lo) };
                for ((((sum, s), c), &a), &b) in sum[..width]
                    .iter_mut()
                    .zip(&mut s[..width])
                    .zip(&mut c[..width])
                    .zip(reg(a))
                    .zip(reg(b))
                {
                    *sum = a + b;
                    (*s, *c) = sum.sin_cos();
                }
                continue;
            }
            if let Operation::SinCos {
                source,
                other,
                sin_first,
            } = op
            {
                let (first, tail) = dsts.split_at_mut((other as usize - dest) * width);
                let (first, second) = (&mut first[..width], &mut tail[..width]);
                let (sin, cos) = if sin_first {
                    (first, second)
                } else {
                    (second, first)
                };
                for ((s, c), &x) in sin.iter_mut().zip(cos).zip(reg(source)) {
                    (*s, *c) = x.sin_cos();
                }
                continue;
            }
            let dst = match direct {
                Some(column) => &mut out[column][offset..offset + width],
                None => &mut dsts[..width],
            };
            match op {
                Operation::Square(a) => map(dst, reg(a), |a| a * a),
                Operation::ProductSum {
                    a,
                    b,
                    c,
                    product_first,
                } => {
                    if product_first {
                        ternary(dst, reg(a), reg(b), reg(c), |a, b, c| a * b + c);
                    } else {
                        ternary(dst, reg(a), reg(b), reg(c), |a, b, c| c + a * b);
                    }
                }
                Operation::Load(k) => dst.fill(T::literal(self.machine_literals[k as usize])),
                Operation::Add(a, b) => binary(dst, reg(a), reg(b), |a, b| a + b),
                Operation::Mul(a, b) => binary(dst, reg(a), reg(b), |a, b| a * b),
                Operation::Pow(a, b) => binary(dst, reg(a), reg(b), T::pow),
                Operation::PowI(a, e) => map(dst, reg(a), |a| a.powi(e)),
                Operation::Unary(op, a) => {
                    macro_rules! apply {
                        ($f:ident) => {
                            map(dst, reg(a), T::$f)
                        };
                    }
                    unary!(op, apply);
                }
                Operation::SinCos { .. } | Operation::AddSinCos { .. } => unreachable!(),
            }
        }
        for &(column, reg) in self.batch.copies() {
            let src = reg * width;
            out[column][offset..offset + width].copy_from_slice(&buf[src..src + width]);
        }
    }

    fn check_layout<T: Scalar>(&self, inputs: usize, outputs: usize) -> Result<()> {
        if inputs != self.inputs || outputs != self.outputs.len() {
            return Err(Error::InvalidArgument(format!(
                "expected {} evaluator inputs and {} outputs, got {inputs} and {outputs}",
                self.inputs,
                self.outputs.len()
            )));
        }
        if self.requires_complex && !T::COMPLEX {
            return Err(Error::InvalidArgument(
                "program requires complex evaluation".into(),
            ));
        }
        Ok(())
    }
}

fn resize<T: Scalar>(buf: &mut Vec<T>, n: usize) -> Result<()> {
    if n > buf.len() {
        buf.try_reserve(n - buf.len()).map_err(|_| Error::Memory)?;
        buf.resize(n, T::default());
    }
    Ok(())
}

#[inline]
fn map<T: Copy>(dst: &mut [T], src: &[T], f: impl Fn(T) -> T) {
    for (out, &x) in dst.iter_mut().zip(src) {
        *out = f(x);
    }
}

#[inline]
fn binary<T: Copy>(dst: &mut [T], a: &[T], b: &[T], f: impl Fn(T, T) -> T) {
    for ((out, &a), &b) in dst.iter_mut().zip(a).zip(b) {
        *out = f(a, b);
    }
}

#[inline]
fn ternary<T: Copy>(dst: &mut [T], a: &[T], b: &[T], c: &[T], f: impl Fn(T, T, T) -> T) {
    for (((out, &a), &b), &c) in dst.iter_mut().zip(a).zip(b).zip(c) {
        *out = f(a, b, c);
    }
}
