//! Arithmetic host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        // SymPy's operators on objects. They are host services because the
        // host's operators follow its operand classes' reflected methods;
        // natively they are the engine's arithmetic, unevaluated under the
        // thread's `evaluate(False)` (`bela_core::parameters::evaluate`).

        /// `a / b` (`Mul(a, Pow(b, -1))` under `evaluate(False)`).
        fn div(&self, ctx: &Context, a: &Value, b: &Value) -> Result<Value> {
            let (a, b) = (self.convert(ctx, a)?, self.convert(ctx, b)?);
            if !bela_core::parameters::evaluate() {
                let inv = ctx.pow_unevaluated(&b, &ctx.integer(-1))?;
                return Ok(Value::Expr(ctx.mul_unevaluated(vec![a, inv])?));
            }
            if matches!(a.node(), Node::Special(Special::NaN)) {
                return Ok(Value::Expr(a));
            }
            Ok(Value::Expr(ctx.div(&a, &b)?))
        }

        /// `a * b`.
        fn mul(&self, ctx: &Context, a: &Value, b: &Value) -> Result<Value> {
            let (a, b) = (self.convert(ctx, a)?, self.convert(ctx, b)?);
            if !bela_core::parameters::evaluate() {
                return Ok(Value::Expr(ctx.mul_unevaluated(vec![a, b])?));
            }
            Ok(Value::Expr(ctx.mul([a, b])?))
        }

        /// `a % b`.
        fn rem(&self, ctx: &Context, a: &Value, b: &Value) -> Result<Value> {
            let (a, b) = (self.convert(ctx, a)?, self.convert(ctx, b)?);
            Ok(Value::Expr(ctx.number_mod_op(&a, &b)?))
        }

        /// A remainder whose result is only observed through host protocols.
        /// Object hosts retain it verbatim (including cyclic containers); native
        /// value-only hosts use their ordinary remainder service.
        fn rem_verbatim(&self, ctx: &Context, a: &Value, b: &Value) -> Result<Value> {
            self.rem(ctx, a, b)
        }

        /// `Add(*items)`.
        fn add(&self, ctx: &Context, items: Vec<Value>) -> Result<Value> {
            let items = items
                .iter()
                .map(|v| self.convert(ctx, v))
                .collect::<Result<Vec<_>>>()?;
            if !bela_core::parameters::evaluate() {
                return Ok(Value::Expr(ctx.add_unevaluated(items)?));
            }
            Ok(Value::Expr(ctx.add(items)?))
        }

        /// `e.as_coeff_Mul(rational=rational)`.
        fn as_coeff_mul(&self, ctx: &Context, e: &Value, rational: bool) -> Result<(Value, Value)> {
            let e = self.convert(ctx, e)?;
            let one = ctx.integer(1);
            let split = |c: &Expr| match c.as_number() {
                Some(Number::Integer(_) | Number::Rational(_)) => true,
                Some(_) => !rational,
                None => false,
            };
            if split(&e) {
                return Ok((Value::Expr(e), Value::Expr(one)));
            }
            if bela_core::order::class_name(&e) == "Mul" {
                let args = e.args();
                if let Some((first, rest)) = args.split_first()
                    && split(first)
                {
                    let rest = ctx.mul(rest.iter().cloned())?;
                    return Ok((Value::Expr(first.clone()), Value::Expr(rest)));
                }
            }
            Ok((Value::Expr(one), Value::Expr(e)))
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// Lossless codec view of an exact runtime builtin literal/container.
        /// Subclasses and user objects remain foreign; no coercion or math runs.
        /// Callback-free arithmetic projection; unlike general argument codecs,
        /// this must not traverse caller container subclasses speculatively.
        fn primitive_arithmetic_value(&self, value: &Value) -> Result<Option<Value>> {
            self.primitive_value(value)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// The host's own `a op b` (`op` is `"+"`, `"-"` or `"*"`: Python's
        /// number protocol), or None for the native rule
        /// ([`operators::binary`](crate::raw_ops::scalar_binary)).
        /// A runtime numeric unary slot; None selects common engine arithmetic.
        fn unary_operator(&self, _op: &str, _value: &Value) -> Result<Option<Value>> {
            Ok(None)
        }

        /// Implicit unary numeric slot retaining the actual runtime result;
        /// instance attribute hooks are not an explicit method lookup here.
        fn unary_object(&self, op: &str, value: &Value) -> Result<Option<Value>> {
            self.unary_operator(op, value)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// The caller's in-place numeric slot (not a default mathematical body).
        fn inplace_operator(&self, op: &str, a: &Value, b: &Value) -> Result<Option<Value>> {
            // A Native object-model instance's own numeric slots (A6.5).
            crate::object::slot::inplace(&crate::protocols::native_ctx(), op, a, b)
        }

        fn binary_operator(&self, op: &str, a: &Value, b: &Value) -> Result<Option<Value>> {
            // A Native object-model instance's own numeric slots (A6.5).
            crate::object::slot::binary(&crate::protocols::native_ctx(), op, a, b)
        }

        /// User numeric-slot dispatch retaining the returned runtime object.
        /// Callers must project default numeric layouts before requesting it.
        fn binary_object(&self, op: &str, a: &Value, b: &Value) -> Result<Option<Value>> {
            self.binary_operator(op, a, b)
        }
    };
}

pub(in super::super) use methods_3;
