//! Pure-Rust backend: proves explicit recursion does not depend on Python.
use super::*;
use crate::array::{Array, Storage};
use crate::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind};
#[allow(unused_imports)]
use crate::prelude::*;

struct Data;
impl OpaqueDef for Data {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
struct NativeHost {
    ctx: Context,
    class: OpaqueClass,
}
impl NativeHost {
    fn new(ctx: &Context) -> Self {
        // The existing permutation service needs class metadata, not a
        // Python implementation. Install a data-only native definition.
        mx::permutation::set_permutation_class(
            OpaqueClass::new(
                ClassSpec {
                    name: "Permutation".into(),
                    class_key: (5, 0),
                    kind: OpaqueKind::Basic,
                    precedence: None,
                    given: vec![],
                    fact_hooks: 0,
                    hooks: 0,
                },
                Box::new(Data),
            )
            .unwrap(),
        );
        Self {
            ctx: ctx.clone(),
            class: OpaqueClass::new(
                ClassSpec {
                    name: "ImmutableDenseNDimArray".into(),
                    class_key: (5, 0),
                    kind: OpaqueKind::Basic,
                    precedence: None,
                    given: vec![],
                    fact_hooks: 0,
                    hooks: 0,
                },
                Box::new(Data),
            )
            .unwrap(),
        }
    }
}
impl ExplicitBackend for NativeHost {
    fn array_literal(&self, array: Array) -> Result<Expr> {
        let Storage::Dense(values) = array.storage else {
            panic!("dense fixture")
        };
        let shape = array
            .shape
            .iter()
            .map(|&d| self.ctx.int(d as i64))
            .collect::<Vec<_>>();
        self.ctx.opaque(
            &self.class,
            &[self.ctx.tuple(&values)?, self.ctx.tuple(&shape)?],
        )
    }
}
#[test]
fn native_matrix_basis_and_repeated_literal_gradient() {
    let ctx = Context::new();
    let host = NativeHost::new(&ctx);
    let engine = DerivativeEngine::new(&host);
    let m = mx::matexpr::symbol(&ctx, &ctx.symbol("M"), &ctx.int(2), &ctx.int(2)).unwrap();
    let v = mx::matexpr::getitem(&m, &ctx.zero(), &ctx.one()).unwrap();
    let expression = host
        .array_literal(Array {
            shape: vec![1],
            storage: Storage::Dense(vec![ctx.pow(&v, &ctx.int(2)).unwrap()]),
        })
        .unwrap();
    let first = engine.array_derive(&expression, &m).unwrap();
    assert_eq!(
        shape_vec(&first).unwrap(),
        vec![ctx.int(2), ctx.int(2), ctx.one()]
    );
    let data = first.args()[0].args();
    assert_eq!(
        data,
        &[
            ctx.zero(),
            ctx.mul_(vec![ctx.int(2), v]),
            ctx.zero(),
            ctx.zero()
        ]
    );
    let second = engine.array_derive(&first, &m).unwrap();
    assert_eq!(
        shape_vec(&second).unwrap(),
        vec![ctx.int(2), ctx.int(2), ctx.int(2), ctx.int(2), ctx.one()]
    );
    let data = second.args()[0].args();
    assert_eq!(data.len(), 16);
    for (i, value) in data.iter().enumerate() {
        assert_eq!(*value, if i == 5 { ctx.int(2) } else { ctx.zero() });
    }
}
#[test]
fn native_backend_is_retained_in_nested_tensor_gradient() {
    let ctx = Context::new();
    let host = NativeHost::new(&ctx);
    let engine = DerivativeEngine::new(&host);
    let a = elements::array_symbol(&ctx, &ctx.symbol("A"), vec![ctx.int(2)]).unwrap();
    let entry = elements::getitem(&a, vec![ctx.zero()]).unwrap();
    let literal = host
        .array_literal(Array {
            shape: vec![1],
            storage: Storage::Dense(vec![entry]),
        })
        .unwrap();
    let b = elements::array_symbol(&ctx, &ctx.symbol("B"), vec![ctx.int(3)]).unwrap();
    let tensor = product::tensor_product(&ctx, vec![literal, b.clone()]).unwrap();
    let result = engine.array_derive(&tensor, &a).unwrap();
    let literal = host
        .array_literal(Array {
            shape: vec![2, 1],
            storage: Storage::Dense(vec![ctx.one(), ctx.zero()]),
        })
        .unwrap();
    assert_eq!(
        result,
        product::tensor_product(&ctx, vec![literal, b]).unwrap()
    );
}

#[test]
fn matrix_power_uses_a_native_scoped_sum() {
    let ctx = Context::new();
    let host = NativeHost::new(&ctx);
    let engine = DerivativeEngine::new(&host);
    let m = mx::matexpr::symbol(&ctx, &ctx.symbol("M"), &ctx.int(2), &ctx.int(2)).unwrap();
    let power = mx::matpow::new(&ctx, &m, &ctx.int(2)).unwrap();
    let derivative = engine.array_derive(&power, &m).unwrap();
    assert_eq!(class(&derivative), Some(A::ArraySum));
    assert_eq!(shape_vec(&derivative).unwrap(), vec![ctx.int(2); 4]);
    assert_eq!(ctx.free_symbols(&derivative), [m].into_iter().collect());
    let terms = super::super::sum::finite_terms(&derivative, false)
        .unwrap()
        .unwrap();
    assert_eq!(terms.len(), 2);
    assert!(terms.iter().all(|term| shape_vec(term).unwrap().len() == 4));
}

#[test]
fn mixed_explicit_symbolic_product_preserves_gradient_axes() {
    crate::test_support::install_subsystems();
    let ctx = Context::new();
    let host = NativeHost::new(&ctx);
    let engine = DerivativeEngine::new(&host);
    let x = mx::matexpr::symbol(&ctx, &ctx.symbol("X"), &ctx.int(2), &ctx.int(2)).unwrap();
    let literal = mx::matexpr::as_explicit(&x).unwrap();
    let expression = mx::ops::mul(&literal, &x).unwrap();
    let gradient = engine.matrix_derivative(&expression, &x).unwrap().unwrap();
    assert_eq!(shape_vec(&gradient).unwrap(), vec![ctx.int(2); 4]);
    let basis = engine.array_derive(&literal, &x).unwrap();
    let first = product::tensor_product(&ctx, vec![basis, x]).unwrap();
    let first = contraction::contraction(&ctx, &first, vec![vec![3, 4]]).unwrap();
    let transposed =
        mx::transpose::transpose_doit(&mx::transpose::transpose(&ctx, &literal)).unwrap();
    let identity = mx::special::identity(&ctx, &ctx.int(2)).unwrap();
    let second = product::tensor_product(&ctx, vec![transposed, identity]).unwrap();
    let second = permute::permute_dims(&ctx, &second, &[0, 2, 1, 3]).unwrap();
    let expected = add::array_add(&ctx, vec![first, second]).unwrap();
    assert_eq!(gradient, expected);
}

#[test]
fn mixed_matrix_arguments_have_every_scalar_delta_coefficient() {
    let ctx = Context::new();
    let host = NativeHost::new(&ctx);
    let engine = DerivativeEngine::new(&host);
    for (rows, cols) in [(2, 3), (3, 2)] {
        let matrix = mx::matexpr::symbol(
            &ctx,
            &ctx.symbol("variable"),
            &ctx.int(rows),
            &ctx.int(cols),
        )
        .unwrap();
        let literal = mx::matexpr::as_explicit(&matrix).unwrap();
        for (expression, variable, variable_first) in
            [(&matrix, &literal, true), (&literal, &matrix, false)]
        {
            let blocks = engine
                .mixed_matrix_derivative(expression, variable)
                .unwrap()
                .unwrap();
            assert_eq!(
                shape_vec(&blocks).unwrap(),
                vec![ctx.int(rows), ctx.int(cols)]
            );
            let fields = if mx::is_explicit(&blocks) {
                crate::matrix_node::to_matrix(&blocks).unwrap().data
            } else {
                blocks.args()[0].args().to_vec()
            };
            let gradient = engine.array_derive(expression, variable).unwrap();
            assert_eq!(
                shape_vec(&gradient).unwrap(),
                vec![ctx.int(rows), ctx.int(cols), ctx.int(rows), ctx.int(cols)]
            );
            let data = gradient.args()[0].args();
            let count = (rows * cols) as usize;
            for i in 0..count {
                for j in 0..count {
                    let (field, entry) = if variable_first { (i, j) } else { (j, i) };
                    let coefficient = mx::matexpr::getitem(
                        &fields[field],
                        &ctx.int(entry as i64 / cols),
                        &ctx.int(entry as i64 % cols),
                    )
                    .unwrap();
                    assert_eq!(coefficient, ctx.int(i64::from(i == j)));
                    assert_eq!(data[i * count + j], coefficient);
                }
            }
        }
    }
}

#[test]
fn native_mixed_matrix_fields_keep_independent_gradient_shapes() {
    let ctx = Context::new();
    let host = NativeHost::new(&ctx);
    let engine = DerivativeEngine::new(&host);
    let m = mx::matexpr::symbol(&ctx, &ctx.symbol("M"), &ctx.int(2), &ctx.int(3)).unwrap();
    let n = mx::matexpr::symbol(&ctx, &ctx.symbol("N"), &ctx.int(3), &ctx.int(2)).unwrap();
    let literal = mx::matexpr::as_explicit(&m).unwrap();
    let blocks = engine
        .mixed_matrix_derivative(&literal, &n)
        .unwrap()
        .unwrap();
    let fields = crate::matrix_node::to_matrix(&blocks).unwrap();
    assert_eq!((fields.rows, fields.cols), (2, 3));
    assert!(
        fields
            .data
            .iter()
            .all(|field| *field == mx::special::zero(&ctx, &ctx.int(3), &ctx.int(2)).unwrap())
    );
    let entry = mx::matexpr::getitem(&m, &ctx.zero(), &ctx.zero()).unwrap();
    let bad = mx::ops::mul(&m, &mx::transpose::transpose(&ctx, &m)).unwrap();
    assert!(
        matches!(host.scalar_diff(&entry, &bad), Err(Error::InvalidArgument(message)) if message == format!("\nCan't calculate derivative wrt {bad}."))
    );
    let foreign = Context::new();
    let variable = mx::matexpr::symbol(
        &foreign,
        &foreign.symbol("variable"),
        &foreign.int(2),
        &foreign.int(2),
    )
    .unwrap();
    assert!(matches!(
        host.scalar_diff(&entry, &variable),
        Err(Error::ContextMismatch)
    ));
    let gradient = host
        .scalar_diff(&ctx.pow(&entry, &ctx.int(2)).unwrap(), &m)
        .unwrap();
    assert_eq!(shape_vec(&gradient).unwrap(), vec![ctx.int(2), ctx.int(3)]);
    for row in 0..2 {
        for col in 0..3 {
            let coefficient =
                mx::matexpr::getitem(&gradient, &ctx.int(row), &ctx.int(col)).unwrap();
            assert_eq!(
                coefficient,
                if row == 0 && col == 0 {
                    ctx.mul_(vec![ctx.int(2), entry.clone()])
                } else {
                    ctx.zero()
                }
            );
        }
    }
}

#[test]
fn mixed_matrix_gradient_retains_variable_validation_protocol() {
    struct Reject<'a> {
        host: &'a NativeHost,
        seen: std::cell::RefCell<Vec<Expr>>,
    }
    impl ExplicitBackend for Reject<'_> {
        fn valid_variable(&self, variable: &Expr) -> Result<bool> {
            self.seen.borrow_mut().push(variable.clone());
            Ok(false)
        }
        fn scalar_diff(&self, _: &Expr, _: &Expr) -> Result<Expr> {
            panic!("validation must precede scalar differentiation")
        }
        fn array_literal(&self, array: Array) -> Result<Expr> {
            self.host.array_literal(array)
        }
    }
    let ctx = Context::new();
    let host = NativeHost::new(&ctx);
    let reject = Reject {
        host: &host,
        seen: Default::default(),
    };
    let matrix =
        mx::matexpr::symbol(&ctx, &ctx.symbol("variable"), &ctx.int(2), &ctx.int(2)).unwrap();
    let literal = mx::matexpr::as_explicit(&matrix).unwrap();
    let result = DerivativeEngine::new(&reject).mixed_matrix_derivative(&matrix, &literal);
    assert!(
        matches!(result, Err(Error::InvalidArgument(message)) if message == "cannot derive by this array")
    );
    assert_eq!(
        &*reject.seen.borrow(),
        &[mx::matexpr::getitem(&matrix, &ctx.zero(), &ctx.zero()).unwrap()]
    );
}
