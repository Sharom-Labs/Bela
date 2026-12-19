#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
// Unchanged typed Python adapter overrides, outside generic Host.
impl PyHost<'_> {
    fn agca_element(
        &self,
        value: &Value,
    ) -> Result<Option<std::sync::Arc<bela_native::ModuleElementValue>>, NativeError> {
        polys::agca_element(self, value)
    }
    fn agca_ideal(
        &self,
        v: &Value,
    ) -> Result<Option<std::sync::Arc<bela_native::IdealValue>>, NativeError> {
        polys::agca_ideal(self, v)
    }
    fn agca_module(
        &self,
        v: &Value,
    ) -> Result<Option<std::sync::Arc<bela_polys::agca::Module>>, NativeError> {
        polys::agca_module(self, v)
    }
    fn algebraic_field(
        &self,
        exts: &[Value],
    ) -> Result<Option<bela_polys::domain::Dom>, NativeError> {
        polys::algebraic_field(self, exts)
    }
    fn algebraic_field_over(
        &self,
        k: &bela_polys::domain::Dom,
        exts: &[Value],
        alias: &Value,
    ) -> Result<Option<bela_polys::domain::Dom>, NativeError> {
        polys::algebraic_field_over(self, k, exts, alias)
    }
    fn anp_value(
        &self,
        value: &Value,
    ) -> Result<Option<std::sync::Arc<bela_native::ops::polys::anp::AnpValue>>, NativeError> {
        if let Some(f) = bela_native_polys::models::transport::anp(&(value)) {
            return Ok(Some(f.clone()));
        }
        if let Some((domain, coefficient)) = self.domain_element(value)?
            && let Some(snapshot) =
                bela_native::ops::polys::anp::element_snapshot(&domain, &coefficient)
        {
            return Ok(Some(snapshot));
        }
        Ok(super::convert::foreign(self.py, value).and_then(|object| {
            object
                .cast::<crate::polys::polyclasses::anp::PyANP>()
                .ok()
                .map(|f| f.get().inner.clone())
        }))
    }
    fn dense_fraction(
        &self,
        value: &Value,
    ) -> Result<
        Option<(
            bela_polys::densebasic::Dmp,
            bela_polys::densebasic::Dmp,
            bela_polys::domain::Dom,
        )>,
        NativeError,
    > {
        polys::dense_fraction(self, value)
    }
    fn dense_polynomial_snapshot(
        &self,
        value: &Value,
    ) -> Result<
        Option<std::sync::Arc<bela_native::dense_polynomial::DensePolynomialValue>>,
        NativeError,
    > {
        if let Some(f) = bela_native_polys::models::transport::dense_polynomial(&(value)) {
            return Ok(Some(f.clone()));
        }
        let Some(object) = super::convert::foreign(self.py, value) else {
            return Ok(None);
        };
        if object
            .cast_exact::<crate::polys::polyclasses::PyDMP>()
            .is_err()
        {
            return Ok(None);
        }
        let value = super::convert::to_value(&object).map_err(py_err)?;
        Ok(match value {
            Value::Payload(__n16_payload_0)
                if bela_native_polys::models::transport::DENSE_POLYNOMIAL
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let f = bela_native_polys::models::transport::DENSE_POLYNOMIAL
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Some(f.clone())
            }
            _ => unreachable!(),
        })
    }
    fn domain_element(
        &self,
        v: &Value,
    ) -> Result<Option<(bela_polys::domain::Dom, bela_polys::domain::Coef)>, NativeError> {
        polys::domain_element(self, v)
    }
    fn domain_element_in(
        &self,
        v: &Value,
        k: &bela_polys::domain::Dom,
    ) -> Result<Option<bela_polys::domain::Coef>, NativeError> {
        polys::domain_element_in(self, v, k)
    }
    fn domain_object(
        &self,
        value: &Value,
    ) -> Result<Option<bela_polys::domain::Dom>, NativeError> {
        polys::domain_object(self, value)
    }
    fn groebner_basis(
        &self,
        v: &Value,
    ) -> Result<Option<std::sync::Arc<bela_native::GroebnerValue>>, NativeError> {
        polys::groebner_basis(self, v)
    }
    fn intrinsic_domain(
        &self,
        value: &Value,
    ) -> Result<Option<bela_polys::domain::Dom>, NativeError> {
        Ok(super::convert::foreign(self.py, value)
            .and_then(|object| crate::polys::domains::plain_dom(&object)))
    }
    fn own_domain(&self, domain: bela_polys::domain::Dom) -> Result<Value, NativeError> {
        let object = crate::polys::domains::wrap_dom(self.py, domain).map_err(py_err)?;
        Ok(super::free_groups::raw(object))
    }
    fn own_polynomial_record(
        &self,
        poly: bela_polytools::poly::Poly,
    ) -> Result<Value, NativeError> {
        let record = pyo3::Bound::new(self.py, crate::pp(poly)).map_err(py_err)?;
        Ok(super::free_groups::raw(record.into_any()))
    }
    fn poly_domain(&self, v: &Value) -> Result<Option<bela_polys::domain::Dom>, NativeError> {
        polys::poly_domain(self, v)
    }
    fn poly_ring(
        &self,
        v: &Value,
    ) -> Result<Option<(std::sync::Arc<bela_polys::rings::PolyRing>, bool)>, NativeError> {
        polys::poly_ring(self, v)
    }
    fn polynomial_record(
        &self,
        value: &Value,
    ) -> Result<Option<bela_polytools::poly::Poly>, NativeError> {
        let obj = self.obj(value)?;
        Ok(obj
            .extract::<pyo3::PyRef<'_, crate::PyPoly>>()
            .ok()
            .map(|p| p.inner.clone()))
    }
    fn puiseux_ring(
        &self,
        value: &Value,
    ) -> Result<Option<std::sync::Arc<bela_polys::rings::PolyRing>>, NativeError> {
        if let Some(r) = bela_native_polys::models::transport::puiseux_ring(&(value)) {
            return Ok(Some(r.clone()));
        }
        Ok(super::convert::foreign(self.py, value).and_then(|obj| {
            obj.cast::<crate::polys::puiseux::PyPuiseuxRing>()
                .ok()
                .map(|r| r.get().ring.clone())
        }))
    }
    fn puiseux_value(
        &self,
        value: &Value,
    ) -> Result<
        Option<std::sync::Arc<bela_native::ops::polys::ring_series::PuiseuxValue>>,
        NativeError,
    > {
        if let Some(p) = bela_native_polys::models::transport::puiseux(&(value)) {
            return Ok(Some(p.clone()));
        }
        Ok(super::convert::foreign(self.py, value).and_then(|obj| {
            obj.cast::<crate::polys::puiseux::PyPuiseuxPoly>()
                .ok()
                .map(|p| {
                    let p = p.get();
                    std::sync::Arc::new(bela_native::ops::polys::ring_series::PuiseuxValue {
                        p: p.p.clone(),
                        source: Some(super::free_groups::raw(
                            p.ring.bind(self.py).clone().into_any(),
                        )),
                    })
                })
        }))
    }
    fn root_interval(
        &self,
        i: bela_polys_roots::RootInterval,
    ) -> Result<Value, NativeError> {
        polys::root_interval(self, i)
    }

    fn matrix_rep(
        &self,
        v: &Value,
    ) -> Result<Option<std::sync::Arc<bela_polys::matrices::Rep>>, NativeError> {
        polys::matrix_rep(self, v)
    }
    fn domain_matrix(&self, v: &Value) -> Result<Option<bela_polys::matrices::Rep>, NativeError> {
        polys::domain_matrix(self, v)
    }
}
