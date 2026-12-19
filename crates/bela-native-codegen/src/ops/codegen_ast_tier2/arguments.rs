//! Portable codegen arguments and a call-local bridge for fallible Env calls.
use super::*;
use std::cell::RefCell;
use bela_codegen::CoreEnv;
use bela_codegen::Env;

pub fn argument(c: &Ctx<'_>, v: &Value) -> Result<Arg> {
    crate::ops::slim_vc1_codegen_arguments::argument_with(c, v, &crate::ops::slim_vc1_geometry::NativeCodec(c))
}

pub struct NativeEnv<'a, 'b> {
    pub c: &'a Ctx<'b>,
    pending: RefCell<Option<crate::NativeError>>,
}
impl<'a, 'b> NativeEnv<'a, 'b> {
    pub fn new(c: &'a Ctx<'b>) -> Self {
        Self {
            c,
            pending: RefCell::new(None),
        }
    }
    pub fn finish_cast(&self, r: std::result::Result<types::Cast, CgError>) -> Result<Value> {
        match self.pending.borrow_mut().take() {
            Some(e) => Err(e),
            None => match r {
                Ok(types::Cast::Expr(e)) => Ok(Value::Expr(e)),
                Ok(types::Cast::Float(f)) => Ok(Value::Float(f)),
                Err(e) => expression(self.c, Err(e)),
            },
        }
    }
    fn capture<T>(&self, r: Result<T>) -> bela_core::Result<T> {
        r.map_err(|e| {
            self.pending.borrow_mut().get_or_insert(e);
            Error::Unsupported("pending codegen environment error".into())
        })
    }
    pub fn finish(&self, r: std::result::Result<Expr, CgError>) -> Result<Value> {
        match self.pending.borrow_mut().take() {
            Some(e) => Err(e),
            None => expression(self.c, r),
        }
    }
}
impl Env for NativeEnv<'_, '_> {
    fn sympify_str(&self, s: &str) -> bela_core::Result<Expr> {
        self.capture(self.c.sympify_expr(&Value::str(s)))
    }
    fn iterate(&self, e: &Expr) -> bela_core::Result<Option<Vec<Expr>>> {
        if let Some(items) = CoreEnv.iterate(e)? {
            return Ok(Some(items));
        }
        self.capture((|| {
            let v = Value::Expr(e.clone());
            if self.c.items(&v)?.is_none() {
                return Ok(None);
            }
            Ok(Some(
                iter::items(self.c, &v)?
                    .iter()
                    .map(|v| self.c.sympify_expr(v))
                    .collect::<Result<_>>()?,
            ))
        })())
    }
}
