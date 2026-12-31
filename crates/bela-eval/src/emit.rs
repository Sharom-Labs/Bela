//! Standalone, real f64 source emission from the public register tape.
use bela_core::{Error, Result};
use std::{collections::HashMap, fmt::Write};

use crate::{Instruction, Program, Register, Unary};

type Fused = (Register, Register, Register, bool);

impl Program {
    /// Emit C99 source with `void bela_eval_point(const double *in, double *out)`.
    /// Link with the system math library. Do not enable fast-math/contraction.
    pub fn emit_c(&self) -> Result<String> {
        self.emit(false, false)
    }

    /// Emit dependency-free Rust source with `pub fn bela_eval_point(input: &[f64], out: &mut [f64])`.
    pub fn emit_rust(&self) -> Result<String> {
        self.emit(true, false)
    }

    pub(crate) fn emit_algebraic(&self, rust: bool) -> Result<String> {
        self.emit(rust, true)
    }

    // Absorb only products with one consumer and no output slot. This is
    // explicit FMA on the algebraic path, independent of compiler contraction.
    fn fma_plan(&self, is_minus_one: impl Fn(Register) -> bool) -> (Vec<Option<Fused>>, Vec<bool>) {
        use Instruction::*;
        let mut uses = vec![0u8; self.register_count()];
        let mut count = |r: Register| uses[r as usize] = uses[r as usize].saturating_add(1);
        for &op in &self.code {
            match op {
                Add(a, b) | Mul(a, b) | Pow(a, b) | Binary(_, a, b) => {
                    count(a);
                    count(b);
                }
                PowI(a, _) | Unary(_, a) | Elementary(_, a) => count(a),
                Select(k) => self.choices[k as usize].into_iter().for_each(&mut count),
                Load(_) | Numeric(_) => (),
            }
        }
        for &out in &self.outputs {
            count(out);
        }
        let mut fused = vec![None; self.code.len()];
        let mut skip = vec![false; self.code.len()];
        let index = |r: Register| (r as usize).checked_sub(self.inputs);
        for (i, &op) in self.code.iter().enumerate() {
            let Add(a, b) = op else { continue };
            for (prod, z) in [(a, b), (b, a)] {
                let Some(j) = index(prod) else { continue };
                if uses[prod as usize] != 1 {
                    continue;
                }
                let Mul(x, y) = self.code[j] else { continue };
                if is_minus_one(x) {
                    let Some(k) = index(y) else { continue };
                    if uses[y as usize] != 1 {
                        continue;
                    }
                    let Mul(x, y) = self.code[k] else { continue };
                    if is_minus_one(x) {
                        continue;
                    }
                    skip[k] = true;
                    fused[i] = Some((x, y, z, true));
                } else {
                    fused[i] = Some((x, y, z, false));
                }
                skip[j] = true;
                break;
            }
        }
        (fused, skip)
    }

    fn emit(&self, rust: bool, algebraic: bool) -> Result<String> {
        if self.requires_complex() {
            return Err(Error::Unsupported(
                "standalone source emission currently requires a real tape".into(),
            ));
        }
        let pairs = trig_pairs(self);
        let mut s = if rust {
            String::from("pub fn bela_eval_point(input: &[f64], out: &mut [f64]) {\n")
        } else {
            String::from(
                "#ifndef _GNU_SOURCE\n#define _GNU_SOURCE 1\n#endif\n#include <math.h>\n#include <stdint.h>\n#pragma STDC FP_CONTRACT OFF\n",
            )
        };
        if !rust {
            if pairs.iter().any(Option::is_some) {
                s.push_str(C_SINCOS);
            }
            if self
                .code
                .iter()
                .any(|i| matches!(i, Instruction::PowI(_, e) if e.unsigned_abs() > 8))
            {
                s.push_str("static double bela_powi(double a, int32_t e) {\n    uint32_t n = e < 0 ? 0u - (uint32_t)e : (uint32_t)e;\n    double r = 1.;\n    while (n != 0) {\n        if (n & 1u) r *= a;\n        n >>= 1;\n        if (n != 0) a *= a;\n    }\n    return e < 0 ? 1. / r : r;\n}\n");
            }
            s.push_str("void bela_eval_point(const double *input, double *out) {\n    (void)input; (void)out;\n");
        } else {
            writeln!(s, "    assert_eq!(input.len(), {});", self.input_count()).unwrap();
            writeln!(s, "    assert_eq!(out.len(), {});", self.outputs.len()).unwrap();
        }
        let declaration = if rust { "let" } else { "const double" };
        for j in 0..self.inputs {
            writeln!(s, "    {declaration} r{j} = input[{j}];").unwrap();
        }
        let mut powers = HashMap::new();
        let mut neg = HashMap::new();
        let is_minus_one = |r: Register| {
            matches!(self.code.get((r as usize).wrapping_sub(self.inputs)),
                Some(Instruction::Load(k)) if self.machine_literals[*k as usize].re == -1.0)
        };
        let (fused, absorbed) = if algebraic {
            self.fma_plan(is_minus_one)
        } else {
            (vec![], vec![])
        };
        for (i, op) in self.code.iter().enumerate() {
            if absorbed.get(i) == Some(&true) {
                continue;
            }
            let reg = self.inputs + i;
            if let Some((sin, cos)) = pairs[i] {
                if reg == sin.min(cos) {
                    let Instruction::Unary(_, source) = *op else {
                        unreachable!()
                    };
                    if rust {
                        writeln!(
                            s,
                            "    let (r{sin}, r{cos}) = {}.sin_cos();",
                            neg.get(&source)
                                .map_or_else(|| format!("r{source}"), |n| format!("(-r{n})"))
                        )
                        .unwrap();
                    } else {
                        writeln!(
                            s,
                            "    double r{sin}, r{cos};\n    bela_sincos({}, &r{sin}, &r{cos});",
                            neg.get(&source)
                                .map_or_else(|| format!("r{source}"), |n| format!("(-r{n})"))
                        )
                        .unwrap();
                    }
                }
                continue;
            }
            if algebraic
                && let Instruction::Mul(a, b) = *op
                && is_minus_one(a)
            {
                neg.insert(reg as Register, b);
                continue;
            }
            let operand = |r| {
                neg.get(&r)
                    .map_or_else(|| format!("r{r}"), |n| format!("(-r{n})"))
            };
            let rhs = match *op {
                Instruction::Load(k) => {
                    let value = self.machine_literals[k as usize].re;
                    if rust {
                        format!("f64::from_bits(0x{:016x})", value.to_bits())
                    } else {
                        format!("{value:.17e}")
                    }
                }
                Instruction::Add(a, b) => {
                    if let Some(&(x, y, z, negative)) = fused.get(i).and_then(Option::as_ref) {
                        let x = if negative {
                            format!("(-r{x})")
                        } else {
                            operand(x)
                        };
                        let y = operand(y);
                        let z = operand(z);
                        if rust {
                            format!("{x}.mul_add({y}, {z})")
                        } else {
                            format!("fma({x}, {y}, {z})")
                        }
                    } else if let Some(n) = neg.get(&b) {
                        format!("{} - r{n}", operand(a))
                    } else if let Some(n) = neg.get(&a) {
                        format!("r{b} - r{n}")
                    } else {
                        format!("r{a} + r{b}")
                    }
                }
                Instruction::Mul(a, b) => format!("r{a} * r{b}"),
                Instruction::Pow(a, b) => {
                    if rust {
                        format!("r{a}.powf(r{b})")
                    } else {
                        format!("pow(r{a}, r{b})")
                    }
                }
                Instruction::PowI(a, e) if e.unsigned_abs() <= 8 => {
                    if e == 0 {
                        String::from("1.0")
                    } else {
                        let positive =
                            positive_power(&mut s, declaration, &mut powers, a, e.unsigned_abs());
                        if e < 0 {
                            format!("1.0 / {positive}")
                        } else {
                            positive
                        }
                    }
                }
                Instruction::PowI(a, e) => {
                    if rust {
                        format!("r{a}.powi({e})")
                    } else {
                        format!("bela_powi(r{a}, {e})")
                    }
                }
                Instruction::Elementary(..)
                | Instruction::Binary(..)
                | Instruction::Select(..)
                | Instruction::Numeric(_) => {
                    return Err(Error::Unsupported(
                        "source emission of a program for any expression".into(),
                    ));
                }
                Instruction::Unary(f, a) => {
                    let name = match f {
                        Unary::Sin => "sin",
                        Unary::Cos => "cos",
                        Unary::Tan => "tan",
                        Unary::Sinh => "sinh",
                        Unary::Cosh => "cosh",
                        Unary::Tanh => "tanh",
                        Unary::Exp => "exp",
                        Unary::Log if rust => "ln",
                        Unary::Log => "log",
                        Unary::Log1p if rust => "ln_1p",
                        Unary::Log1p => "log1p",
                        Unary::Expm1 if rust => "exp_m1",
                        Unary::Expm1 => "expm1",
                    };
                    if rust {
                        format!("{}.{name}()", operand(a))
                    } else {
                        format!("{name}({})", operand(a))
                    }
                }
            };
            writeln!(s, "    {declaration} r{reg} = {rhs};").unwrap();
        }
        for (i, reg) in self.outputs.iter().enumerate() {
            if let Some(n) = neg.get(reg) {
                writeln!(s, "    out[{i}] = -r{n};").unwrap();
            } else {
                writeln!(s, "    out[{i}] = r{reg};").unwrap();
            }
        }
        s.push_str("}\n");
        Ok(s)
    }
}

// Pair at the first occurrence: both operations only need the same earlier
// source, and this location dominates every original use of either output.
fn trig_pairs(p: &Program) -> Vec<Option<(usize, usize)>> {
    let mut pairs = vec![None; p.code.len()];
    let mut pending = HashMap::new();
    for (i, op) in p.code.iter().enumerate() {
        let Instruction::Unary(f @ (Unary::Sin | Unary::Cos), source) = *op else {
            continue;
        };
        if let Some(j) = pending.remove(&(source, f == Unary::Cos)) {
            let (sin, cos) = if f == Unary::Sin { (i, j) } else { (j, i) };
            let pair = Some((sin + p.inputs, cos + p.inputs));
            pairs[i] = pair;
            pairs[j] = pair;
        } else {
            pending.insert((source, f == Unary::Sin), i);
        }
    }
    pairs
}

// Retain the squaring tree and final reciprocal of the original C powi
// helper. In particular, do not substitute powers of the reciprocal: that
// would move the overflow/underflow boundary for negative exponents.
fn positive_power(
    s: &mut String,
    declaration: &str,
    powers: &mut HashMap<(Register, u32), String>,
    base: Register,
    n: u32,
) -> String {
    if n == 1 {
        return format!("r{base}");
    }
    if let Some(name) = powers.get(&(base, n)) {
        return name.clone();
    }
    // Match the original right-to-left binary exponentiation's left fold
    // over the set bits, reusing each power-of-two squaring across outputs.
    let high = 1 << n.ilog2();
    let (a, b) = if high == n {
        (n / 2, n / 2)
    } else {
        (n - high, high)
    };
    let a = positive_power(s, declaration, powers, base, a);
    let b = positive_power(s, declaration, powers, base, b);
    let name = format!("p{base}_{n}");
    writeln!(s, "    {declaration} {name} = {a} * {b};").unwrap();
    powers.insert((base, n), name.clone());
    name
}

const C_SINCOS: &str = "\
#if !defined(BELA_PORTABLE_SINCOS) && defined(__GLIBC__) && defined(__USE_GNU)
#define BELA_NATIVE_SINCOS 1
#define bela_sincos(x, s, c) sincos(x, s, c)
#elif !defined(BELA_PORTABLE_SINCOS) && defined(__APPLE__) && \\
      ((defined(__MAC_OS_X_VERSION_MIN_REQUIRED) && __MAC_OS_X_VERSION_MIN_REQUIRED >= 1090) || \\
       (defined(__IPHONE_OS_VERSION_MIN_REQUIRED) && __IPHONE_OS_VERSION_MIN_REQUIRED >= 70000))
#define BELA_NATIVE_SINCOS 1
#define bela_sincos(x, s, c) __sincos(x, s, c)
#else
static void bela_sincos(double x, double *s, double *c) {
    *s = sin(x);
    *c = cos(x);
}
#endif
";
