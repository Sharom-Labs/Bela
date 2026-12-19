//! exception types adapter support.

pyo3::create_exception!(
    _sympy_bela,
    NameConflict,
    pyo3::exceptions::PyValueError,
    "A native name already has another live definition."
);

pyo3::create_exception!(
    _sympy_bela,
    BasePolynomialError,
    pyo3::exceptions::PyException,
    "SymPy's `BasePolynomialError`."
);

pyo3::create_exception!(
    _sympy_bela,
    RefinementFailed,
    BasePolynomialError,
    "SymPy's `RefinementFailed`."
);

pyo3::create_exception!(
    _sympy_bela,
    PolynomialError,
    BasePolynomialError,
    "SymPy's `PolynomialError`."
);

pyo3::create_exception!(
    _sympy_bela,
    ExactQuotientFailed,
    BasePolynomialError,
    "SymPy's `ExactQuotientFailed`."
);

pyo3::create_exception!(
    _sympy_bela,
    CoercionFailed,
    BasePolynomialError,
    "SymPy's `CoercionFailed`."
);

pyo3::create_exception!(
    _sympy_bela,
    GeneratorsError,
    BasePolynomialError,
    "SymPy's `GeneratorsError`."
);

pyo3::create_exception!(
    _sympy_bela,
    GeneratorsNeeded,
    GeneratorsError,
    "SymPy's `GeneratorsNeeded`."
);

pyo3::create_exception!(
    _sympy_bela,
    OptionError,
    BasePolynomialError,
    "SymPy's `OptionError`."
);

pyo3::create_exception!(
    _sympy_bela,
    DomainError,
    BasePolynomialError,
    "SymPy's `DomainError`."
);

pyo3::create_exception!(
    _sympy_bela,
    NotInvertible,
    BasePolynomialError,
    "SymPy's `NotInvertible`."
);

pyo3::create_exception!(
    _sympy_bela,
    NotAlgebraic,
    BasePolynomialError,
    "SymPy's `NotAlgebraic`."
);

pyo3::create_exception!(
    _sympy_bela,
    MultivariatePolynomialError,
    PolynomialError,
    "SymPy's `MultivariatePolynomialError`."
);

pyo3::create_exception!(
    _sympy_bela,
    PoleError,
    pyo3::exceptions::PyException,
    "SymPy's `PoleError`."
);
