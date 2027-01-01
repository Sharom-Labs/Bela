//! The continuous distributions of `sympy/stats/crv_types.py`: their
//! parameters, sets, densities and the closed forms SymPy gives
//! (`_cdf`, `_characteristic_function`, `_moment_generating_function`,
//! `_quantile`), as formulas (see [`super::formula`]) in SymPy's own
//! spelling. The density is in `x`, the transforms in `t`, the quantile
//! in `p`; a transform written `"!message"` raises `NotImplementedError`
//! with the message, as SymPy's does for transforms that don't exist.
//!
//! A check is `(condition, message)`, SymPy's `_value_check`: a tuple of
//! conditions must all hold. `{name}` in a message is the `str` of that
//! parameter.
#[allow(unused_imports)]
use crate::prelude::*;

use super::StatsClass;
use super::formula::Formula;

use StatsClass as C;

/// A distribution of `crv_types` (or `drv_types`, `frv_types`).
pub(crate) struct Spec {
    pub class: StatsClass,
    pub args: &'static [&'static str],
    /// The defaults of the trailing parameters (`FrechetDistribution(a,
    /// s=1, m=0)`).
    pub defaults: &'static [&'static str],
    /// `set`, `None` for the base class's.
    pub set: Option<Formula>,
    pub pdf: Option<Formula>,
    pub cdf: Option<Formula>,
    pub cf: Option<Formula>,
    pub mgf: Option<Formula>,
    pub quantile: Option<Formula>,
    pub checks: &'static [(&'static str, &'static str)],
}

const fn f(s: &'static str) -> Option<Formula> {
    Some(Formula::new(s))
}

impl Spec {
    const fn new(class: StatsClass, args: &'static [&'static str]) -> Spec {
        Spec {
            class,
            args,
            defaults: &[],
            set: None,
            pdf: None,
            cdf: None,
            cf: None,
            mgf: None,
            quantile: None,
            checks: &[],
        }
    }
}

macro_rules! spec {
    ($class:ident [$($a:literal),*] { $($field:ident: $val:expr),* $(,)? }) => {{
        const S: Spec = {
            #[allow(unused_mut)]
            let mut s = Spec::new(C::$class, &[$($a),*]);
            $(spec!(@set s $field $val);)*
            s
        };
        S
    }};
    (@set $s:ident checks $v:expr) => { $s.checks = $v; };
    (@set $s:ident defaults $v:expr) => { $s.defaults = $v; };
    (@set $s:ident $f:ident $v:expr) => { $s.$f = f($v); };
}

pub(crate) static CONTINUOUS: &[Spec] = &[
    spec!(ArcsinDistribution ["a", "b"] {
        set: "Interval(a, b)",
        pdf: "1/(pi*sqrt((x - a)*(b - x)))",
        cdf: "Piecewise((S.Zero, x < a), (2*asin(sqrt((x - a)/(b - a)))/pi, x <= b), (S.One, True))",
    }),
    spec!(BeniniDistribution ["alpha", "beta", "sigma"] {
        set: "Interval(sigma, oo)",
        pdf: "exp(-alpha*log(x/sigma) - beta*log(x/sigma)**2)*(alpha/x + 2*beta*log(x/sigma)/x)",
        mgf: "!The moment generating function of the Benini distribution does not exist.",
        checks: &[
            ("alpha > 0", "Shape parameter Alpha must be positive."),
            ("beta > 0", "Shape parameter Beta must be positive."),
            ("sigma > 0", "Scale parameter Sigma must be positive."),
        ],
    }),
    spec!(BetaDistribution ["alpha", "beta"] {
        set: "Interval(0, 1)",
        pdf: "x**(alpha - 1) * (1 - x)**(beta - 1) / beta(alpha, beta)",
        cf: "hyper((alpha,), (alpha + beta,), I*t)",
        mgf: "hyper((alpha,), (alpha + beta,), t)",
        checks: &[
            ("alpha > 0", "Shape parameter Alpha must be positive."),
            ("beta > 0", "Shape parameter Beta must be positive."),
        ],
    }),
    spec!(BetaNoncentralDistribution ["alpha", "beta", "lamda"] {
        set: "Interval(0, 1)",
        pdf: "Sum(exp(-lamda / 2) * (lamda / 2)**k * x**(alpha + k - 1) *(1 - x)**(beta - 1) / (factorial(k) * beta(alpha + k, beta)), (k, 0, oo))",
        checks: &[
            ("alpha > 0", "Shape parameter Alpha must be positive."),
            ("beta > 0", "Shape parameter Beta must be positive."),
            ("lamda >= 0", "Noncentrality parameter Lambda must be positive"),
        ],
    }),
    spec!(BetaPrimeDistribution ["alpha", "beta"] {
        set: "Interval(0, oo)",
        pdf: "x**(alpha - 1)*(1 + x)**(-alpha - beta)/beta(alpha, beta)",
        checks: &[
            ("alpha > 0", "Shape parameter Alpha must be positive."),
            ("beta > 0", "Shape parameter Beta must be positive."),
        ],
    }),
    spec!(BoundedParetoDistribution ["alpha", "left", "right"] {
        set: "Interval(left, right)",
        pdf: "alpha * (left**alpha) * x**(- alpha -1) / (1 - (left/right)**alpha)",
        checks: &[
            ("is_positive(alpha)", "Shape must be positive."),
            ("is_positive(left)", "Left value should be positive."),
            ("right > left", "Right should be greater than left."),
        ],
    }),
    spec!(CauchyDistribution ["x0", "gamma"] {
        pdf: "1/(pi*gamma*(1 + ((x - x0)/gamma)**2))",
        cdf: "(1/pi)*atan((x - x0)/gamma) + S.Half",
        cf: "exp(x0 * I * t -  gamma * Abs(t))",
        mgf: "!The moment generating function for the Cauchy distribution does not exist.",
        quantile: "x0 + gamma*tan(pi*(p - S.Half))",
        checks: &[
            ("gamma > 0", "Scale parameter Gamma must be positive."),
            ("is_real(x0)", "Location parameter must be real."),
        ],
    }),
    spec!(ChiDistribution ["k"] {
        set: "Interval(0, oo)",
        pdf: "2**(1 - k/2)*x**(k - 1)*exp(-x**2/2)/gamma(k/2)",
        cf: "hyper((k/2,), (S.Half,), -t**2/2) + I*t*sqrt(2)*gamma((k+1)/2)/gamma(k/2)*hyper(((k+1)/2,), (3/2,), -t**2/2)",
        mgf: "hyper((k / 2,), (S.Half,), t ** 2 / 2) + t * sqrt(2) * gamma((k + 1) / 2) / gamma(k / 2) * hyper(((k + 1) / 2,), (3 / 2,), t ** 2 / 2)",
        checks: &[
            ("k > 0", "Number of degrees of freedom (k) must be positive."),
            ("is_integer(k)", "Number of degrees of freedom (k) must be an integer."),
        ],
    }),
    spec!(ChiNoncentralDistribution ["k", "l"] {
        set: "Interval(0, oo)",
        pdf: "exp(-(x**2+l**2)/2)*x**k*l / (l*x)**(k/2) * besseli(k/2-1, l*x)",
        checks: &[
            ("k > 0", "Number of degrees of freedom (k) must be positive."),
            ("is_integer(k)", "Number of degrees of freedom (k) must be an integer."),
            ("l > 0", "Shift parameter Lambda must be positive."),
        ],
    }),
    spec!(ChiSquaredDistribution ["k"] {
        set: "Interval(0, oo)",
        pdf: "1/(2**(k/2)*gamma(k/2))*x**(k/2 - 1)*exp(-x/2)",
        cdf: "Piecewise((S.One/gamma(k/2)*lowergamma(k/2, x/2), x >= 0), (0, True))",
        cf: "(1 - 2*I*t)**(-k/2)",
        mgf: "(1 - 2*t)**(-k/2)",
        checks: &[
            ("k > 0", "Number of degrees of freedom (k) must be positive."),
            ("is_integer(k)", "Number of degrees of freedom (k) must be an integer."),
        ],
    }),
    spec!(DagumDistribution ["p", "a", "b"] {
        set: "Interval(0, oo)",
        pdf: "a*p/x*((x/b)**(a*p)/(((x/b)**a + 1)**(p + 1)))",
        cdf: "Piecewise(((S.One + (x/b)**-a)**-p, x>=0), (S.Zero, True))",
        checks: &[
            ("p > 0", "Shape parameter p must be positive."),
            ("a > 0", "Shape parameter a must be positive."),
            ("b > 0", "Scale parameter b must be positive."),
        ],
    }),
    spec!(DavisDistribution ["b", "n", "mu"] {
        set: "Interval(0, oo)",
        pdf: "b**n*(x - mu)**(-1-n)/((exp(b/(x-mu))-1)*(gamma(n)*zeta(n)))",
        checks: &[
            ("b > 0", "Scale parameter b must be positive."),
            ("n > 1", "Shape parameter n must be above 1."),
            ("mu > 0", "Location parameter mu must be positive."),
        ],
    }),
    spec!(ExGaussianDistribution ["mean", "std", "rate"] {
        set: "Interval(-oo, oo)",
        pdf: "rate/2*exp(rate * (2 * mean + rate * std**2 - 2*x)/2)*erfc((mean + rate*std**2 - x)/(sqrt(2)*std))",
        cdf: "erf(sqrt(2)*(rate*(x - mean))/(2*(rate*std)))/2 + S.Half - exp(-(rate*(x - mean)) + ((rate*std)**2/2) + log(erf(sqrt(2)*(-(rate*std)**2 + rate*(x - mean))/(2*(rate*std)))/2 + S.Half))",
        cf: "(1 - I*t/rate)**(-1)*exp(I*mean*t - std**2*t**2/2)",
        mgf: "(1 - t/rate)**(-1)*exp(mean*t + std**2*t**2/2)",
        checks: &[
            ("std > 0", "Standard deviation of ExGaussian must be positive."),
            ("rate > 0", "Rate of ExGaussian must be positive."),
        ],
    }),
    spec!(ExponentialDistribution ["rate"] {
        set: "Interval(0, oo)",
        pdf: "rate * exp(-rate*x)",
        cdf: "Piecewise((S.One - exp(-rate*x), x >= 0), (0, True))",
        cf: "rate / (rate - I*t)",
        mgf: "rate / (rate - t)",
        quantile: "-log(1-p)/rate",
        checks: &[("rate > 0", "Rate must be positive.")],
    }),
    spec!(ExponentialPowerDistribution ["mu", "alpha", "beta"] {
        set: "Interval(-oo, oo)",
        pdf: "beta*exp(-(Abs(x - mu)/alpha)**beta)/(2*alpha*gamma(1/beta))",
        cdf: "sign(x - mu)*lowergamma(1/beta, (Abs(x - mu) / alpha)**beta)/(2*gamma(1/beta)) + S.Half",
        checks: &[
            ("alpha > 0", "Scale parameter alpha must be positive."),
            ("beta > 0", "Shape parameter beta must be positive."),
        ],
    }),
    spec!(FDistributionDistribution ["d1", "d2"] {
        set: "Interval(0, oo)",
        pdf: "(sqrt((d1*x)**d1*d2**d2 / (d1*x+d2)**(d1+d2)) / (x * beta(d1/2, d2/2)))",
        mgf: "!The moment generating function for the F-distribution does not exist.",
        checks: &[
            ("(d1 > 0, is_integer(d1))", "Degrees of freedom d1 must be positive integer."),
            ("(d2 > 0, is_integer(d2))", "Degrees of freedom d2 must be positive integer."),
        ],
    }),
    spec!(FisherZDistribution ["d1", "d2"] {
        set: "Interval(-oo, oo)",
        pdf: "(2*d1**(d1/2)*d2**(d2/2) / beta(d1/2, d2/2) * exp(d1*x) / (d1*exp(2*x)+d2)**((d1+d2)/2))",
        checks: &[
            ("d1 > 0", "Degree of freedom d1 must be positive."),
            ("d2 > 0", "Degree of freedom d2 must be positive."),
        ],
    }),
    spec!(FrechetDistribution ["a", "s", "m"] {
        defaults: &["1", "0"],
        set: "Interval(0, oo)",
        pdf: "a/s * ((x-m)/s)**(-1-a) * exp(-((x-m)/s)**(-a))",
        cdf: "Piecewise((exp(-((x-m)/s)**(-a)), x >= m), (S.Zero, True))",
        checks: &[
            ("a > 0", "Shape parameter alpha must be positive."),
            ("s > 0", "Scale parameter s must be positive."),
        ],
    }),
    spec!(GammaDistribution ["k", "theta"] {
        set: "Interval(0, oo)",
        pdf: "x**(k - 1) * exp(-x/theta) / (gamma(k)*theta**k)",
        cdf: "Piecewise((lowergamma(k, x/theta)/gamma(k), x > 0), (S.Zero, True))",
        cf: "(1 - theta*I*t)**(-k)",
        mgf: "(1- theta*t)**(-k)",
        checks: &[
            ("k > 0", "k must be positive"),
            ("theta > 0", "Theta must be positive"),
        ],
    }),
    spec!(GammaInverseDistribution ["a", "b"] {
        set: "Interval(0, oo)",
        pdf: "b**a/gamma(a) * x**(-a-1) * exp(-b/x)",
        cdf: "Piecewise((uppergamma(a,b/x)/gamma(a), x > 0), (S.Zero, True))",
        cf: "2 * (-I*b*t)**(a/2) * besselk(a, sqrt(-4*I*b*t)) / gamma(a)",
        mgf: "!The moment generating function for the gamma inverse distribution does not exist.",
        checks: &[
            ("a > 0", "alpha must be positive"),
            ("b > 0", "beta must be positive"),
        ],
    }),
    spec!(GumbelDistribution ["beta", "mu", "minimum"] {
        set: "Interval(-oo, oo)",
        pdf: "Piecewise(((1/beta)*exp((x - mu)/beta - exp((x - mu)/beta)), minimum), ((1/beta)*exp(-((x - mu)/beta) - exp(-((x - mu)/beta))), ~minimum))",
        cdf: "Piecewise((1 - exp(-exp((x - mu)/beta)), minimum), (exp(-exp(-((x - mu)/beta))), ~minimum))",
        cf: "Piecewise((gamma(1 + I*beta*t) * exp(I*mu*t), minimum), (gamma(1 - I*beta*t) * exp(I*mu*t), ~minimum))",
        mgf: "Piecewise((gamma(1 + beta*t) * exp(mu*t), minimum), (gamma(1 - beta*t) * exp(mu*t), ~minimum))",
        checks: &[("beta > 0", "Scale parameter beta must be positive.")],
    }),
    spec!(GompertzDistribution ["b", "eta"] {
        set: "Interval(0, oo)",
        pdf: "b*eta*exp(b*x)*exp(eta)*exp(-eta*exp(b*x))",
        cdf: "Piecewise((S.Zero, x < 0), (1 - exp(eta)*exp(-eta*exp(b*x)), True))",
        mgf: "eta * exp(eta) * expint(-t/b, eta)",
        checks: &[
            ("b > 0", "b must be positive"),
            ("eta > 0", "eta must be positive"),
        ],
    }),
    spec!(KumaraswamyDistribution ["a", "b"] {
        set: "Interval(0, 1)",
        pdf: "a * b * x**(a-1) * (1-x**a)**(b-1)",
        cdf: "Piecewise((S.Zero, x < S.Zero), (1 - (1 - x**a)**b, x <= S.One), (S.One, True))",
        checks: &[
            ("a > 0", "a must be positive"),
            ("b > 0", "b must be positive"),
        ],
    }),
    spec!(LaplaceDistribution ["mu", "b"] {
        set: "Interval(-oo, oo)",
        pdf: "1/(2*b)*exp(-Abs(x - mu)/b)",
        cdf: "Piecewise((S.Half*exp((x - mu)/b), x < mu), (S.One - S.Half*exp(-(x - mu)/b), x >= mu))",
        cf: "exp(mu*I*t) / (1 + b**2*t**2)",
        mgf: "exp(mu*t) / (1 - b**2*t**2)",
        checks: &[
            ("b > 0", "Scale parameter b must be positive."),
            ("is_real(mu)", "Location parameter mu should be real"),
        ],
    }),
    spec!(LevyDistribution ["mu", "c"] {
        set: "Interval(mu, oo)",
        pdf: "sqrt(c/(2*pi))*exp(-c/(2*(x - mu)))/((x - mu)**(S.One + S.Half))",
        cdf: "Piecewise((S.Zero, x <= mu), (erfc(sqrt(c/(2*(x - mu)))), True))",
        cf: "exp(I * mu * t - sqrt(-2 * I * c * t))",
        mgf: "!The moment generating function of Levy distribution does not exist.",
        checks: &[
            ("c > 0", "c (scale parameter) must be positive"),
            ("is_real(mu)", "mu (location parameter) must be real"),
        ],
    }),
    spec!(LogCauchyDistribution ["mu", "sigma"] {
        set: "Interval.open(0, oo)",
        pdf: "1/(x*pi)*(sigma/((log(x) - mu)**2 + sigma**2))",
        cdf: "Piecewise((S.Zero, x <= 0), ((1/pi)*atan((log(x) - mu)/sigma) + S.Half, True))",
        cf: "!The characteristic function for the Log-Cauchy distribution does not exist.",
        mgf: "!The moment generating function for the Log-Cauchy distribution does not exist.",
        checks: &[
            ("not_false(sigma > 0)", "Scale parameter Gamma must be positive."),
            ("not_false(is_real(mu))", "Location parameter must be real."),
        ],
    }),
    spec!(LogisticDistribution ["mu", "s"] {
        set: "Interval(-oo, oo)",
        pdf: "exp(-(x - mu)/s)/(s*(1 + exp(-(x - mu)/s))**2)",
        cdf: "S.One/(1 + exp(-(x - mu)/s))",
        cf: "Piecewise((exp(I*t*mu) * pi*s*t / sinh(pi*s*t), Ne(t, 0)), (S.One, True))",
        mgf: "exp(mu*t) * beta(1 - s*t, 1 + s*t)",
        quantile: "mu - s*log(-S.One + S.One/p)",
        checks: &[("s > 0", "Scale parameter s must be positive.")],
    }),
    spec!(LogLogisticDistribution ["alpha", "beta"] {
        set: "Interval(0, oo)",
        pdf: "((beta/alpha)*(x/alpha)**(beta - 1))/(1 + (x/alpha)**beta)**2",
        cdf: "Piecewise((S.Zero, x <= 0), (1/(1 + (x/alpha)**(-beta)), True))",
        quantile: "alpha*((p/(1 - p))**(1/beta))",
        checks: &[
            ("alpha > 0", "Scale parameter Alpha must be positive."),
            ("beta > 0", "Shape parameter Beta must be positive."),
        ],
    }),
    spec!(LogitNormalDistribution ["mu", "s"] {
        set: "Interval.open(0, 1)",
        pdf: "exp(-(log(x / (1 - x)) - mu)**2/(2*s**2))*(S.One/sqrt(2*pi*(s**2)))*(1/(x*(1 - x)))",
        cdf: "Piecewise((S.Zero, x <= 0), ((S.One/2)*(1 + erf((log(x / (1 - x)) - mu)/(sqrt(2*s**2)))), x < 1), (S.One, True))",
        checks: &[
            ("pyand(not_false(is_real(s**2)), s ** 2 > 0)", "Squared scale parameter s must be positive."),
            ("not_false(is_real(mu))", "Location parameter must be real"),
        ],
    }),
    spec!(LogNormalDistribution ["mean", "std"] {
        set: "Interval(0, oo)",
        pdf: "exp(-(log(x) - mean)**2 / (2*std**2)) / (x*sqrt(2*pi)*std)",
        cdf: "Piecewise((S.Half + S.Half*erf((log(x) - mean)/sqrt(2)/std), x > 0), (S.Zero, True))",
        mgf: "!Moment generating function of the log-normal distribution is not defined.",
        checks: &[("std > 0", "Parameter std must be positive.")],
    }),
    spec!(LomaxDistribution ["alpha", "lamda"] {
        set: "Interval(0, oo)",
        pdf: "(alpha/lamda) * (S.One + x/lamda)**(-alpha-1)",
        checks: &[
            ("is_real(alpha)", "Shape parameter should be real."),
            ("is_real(lamda)", "Scale parameter should be real."),
            ("is_positive(alpha)", "Shape parameter should be positive."),
            ("is_positive(lamda)", "Scale parameter should be positive."),
        ],
    }),
    spec!(MaxwellDistribution ["a"] {
        set: "Interval(0, oo)",
        pdf: "sqrt(2/pi)*x**2*exp(-x**2/(2*a**2))/a**3",
        cdf: "Piecewise((S.Zero, x < 0), (erf(sqrt(2)*x/(2*a)) - sqrt(2)*x*exp(-x**2/(2*a**2))/(sqrt(pi)*a), True))",
        checks: &[("a > 0", "Parameter a must be positive.")],
    }),
    spec!(MoyalDistribution ["mu", "sigma"] {
        pdf: "exp(-(exp(-(x - mu)/sigma) + (x - mu)/(sigma))/2)/(sqrt(2*pi) * sigma)",
        cf: "(exp(I*t*mu) * (2**(-I*sigma*t) * gamma(1/2 - I*t*sigma)))/sqrt(pi)",
        mgf: "(exp(t*mu) * (2**(-1*sigma*t) * gamma(1/2 - t*sigma)))/sqrt(pi)",
        checks: &[
            ("is_real(mu)", "Location parameter must be real."),
            ("pyand(is_real(sigma), sigma > 0)", "Scale parameter must be real        and positive."),
        ],
    }),
    spec!(NakagamiDistribution ["mu", "omega"] {
        set: "Interval(0, oo)",
        pdf: "2*mu**mu/(gamma(mu)*omega**mu)*x**(2*mu - 1)*exp(-mu/omega*x**2)",
        cdf: "Piecewise((lowergamma(mu, (mu/omega)*x**2)/gamma(mu), x > 0), (S.Zero, True))",
        checks: &[
            ("mu >= S.Half", "Shape parameter mu must be greater than equal to 1/2."),
            ("omega > 0", "Spread parameter omega must be positive."),
        ],
    }),
    spec!(NormalDistribution ["mean", "std"] {
        pdf: "exp(-(x - mean)**2 / (2*std**2)) / (sqrt(2*pi)*std)",
        cdf: "erf(sqrt(2)*(-mean + x)/(2*std))/2 + S.Half",
        cf: "exp(I*mean*t - std**2*t**2/2)",
        mgf: "exp(mean*t + std**2*t**2/2)",
        quantile: "mean + std*sqrt(2)*erfinv(2*p - 1)",
        checks: &[("std > 0", "Standard deviation must be positive")],
    }),
    spec!(GaussianInverseDistribution ["mean", "shape"] {
        set: "Interval(0, oo)",
        pdf: "exp(-shape*(x - mean)**2 / (2*x*mean**2)) * sqrt(shape/(2*pi*x**3))",
        cdf: "Piecewise((S.Zero, x <= 0), (erf(sqrt(2)*(sqrt(shape/x) * ((x/mean) - S.One))/2)/2 + S.Half + exp(2*shape/mean) * (erf(sqrt(2)*(-sqrt(shape/x)*(x/mean + S.One))/2)/2 + S.Half), True))",
        cf: "exp((shape/mean)*(1 - sqrt(1 - (2*mean**2*I*t)/shape)))",
        mgf: "exp((shape/mean)*(1 - sqrt(1 - (2*mean**2*t)/shape)))",
        checks: &[
            ("shape > 0", "Shape parameter must be positive"),
            ("mean > 0", "Mean must be positive"),
        ],
    }),
    spec!(ParetoDistribution ["xm", "alpha"] {
        set: "Interval(xm, oo)",
        pdf: "alpha * xm**alpha / x**(alpha + 1)",
        cdf: "Piecewise((S.One - xm**alpha/x**alpha, x>=xm), (0, True))",
        cf: "alpha * (-I * xm * t) ** alpha * uppergamma(-alpha, -I * xm * t)",
        mgf: "alpha * (-xm*t)**alpha * uppergamma(-alpha, -xm*t)",
        checks: &[
            ("xm > 0", "Xm must be positive"),
            ("alpha > 0", "Alpha must be positive"),
        ],
    }),
    spec!(PowerFunctionDistribution ["alpha", "a", "b"] {
        set: "Interval(a, b)",
        pdf: "alpha*(x - a)**(alpha - 1)/(b - a)**alpha",
        checks: &[
            ("is_real(a)", "Continuous Boundary parameter should be real."),
            ("is_real(b)", "Continuous Boundary parameter should be real."),
            ("a < b", " 'a' the left Boundary must be smaller than 'b' the right Boundary."),
            ("is_positive(alpha)", "Continuous Shape parameter should be positive."),
        ],
    }),
    spec!(QuadraticUDistribution ["a", "b"] {
        set: "Interval(a, b)",
        pdf: "Piecewise((12 / (b-a)**3 * (x-(a+b) / 2)**2, And(a<=x, x<=b)), (S.Zero, True))",
        checks: &[("b > a", "Parameter b must be in range ({a}, oo).")],
    }),
    spec!(RaisedCosineDistribution ["mu", "s"] {
        set: "Interval(mu - s, mu + s)",
        pdf: "Piecewise(((1+cos(pi*(x-mu)/s)) / (2*s), And(mu-s<=x, x<=mu+s)), (S.Zero, True))",
        cf: "Piecewise((exp(-I*pi*mu/s)/2, Eq(t, -pi/s)), (exp(I*pi*mu/s)/2, Eq(t, pi/s)), (pi**2*sin(s*t)*exp(I*mu*t) / (s*t*(pi**2 - s**2*t**2)), True))",
        mgf: "pi**2 * sinh(s*t) * exp(mu*t) /  (s*t*(pi**2 + s**2*t**2))",
        checks: &[("s > 0", "s must be positive")],
    }),
    spec!(RayleighDistribution ["sigma"] {
        set: "Interval(0, oo)",
        pdf: "x/sigma**2*exp(-x**2/(2*sigma**2))",
        cdf: "Piecewise((S.Zero, x <= 0), (1 - exp(-x**2/(2*sigma**2)), True))",
        cf: "1 - sigma*t*exp(-sigma**2*t**2/2) * sqrt(pi/2) * (erfi(sigma*t/sqrt(2)) - I)",
        mgf: "1 + sigma*t*exp(sigma**2*t**2/2) * sqrt(pi/2) * (erf(sigma*t/sqrt(2)) + 1)",
        checks: &[("sigma > 0", "Scale parameter sigma must be positive.")],
    }),
    spec!(ReciprocalDistribution ["a", "b"] {
        set: "Interval(a, b)",
        pdf: "1/(x*(log(b) - log(a)))",
        checks: &[
            ("a > 0", "Parameter > 0. a = {a}"),
            ("a < b", "Parameter b must be in range ({a}, +oo]. b = {b}"),
        ],
    }),
    spec!(ShiftedGompertzDistribution ["b", "eta"] {
        set: "Interval(0, oo)",
        pdf: "b*exp(-b*x)*exp(-eta*exp(-b*x))*(1+eta*(1-exp(-b*x)))",
        checks: &[
            ("b > 0", "b must be positive"),
            ("eta > 0", "eta must be positive"),
        ],
    }),
    spec!(StudentTDistribution ["nu"] {
        set: "Interval(-oo, oo)",
        pdf: "1/(sqrt(nu)*beta(S.Half, nu/2))*(1 + x**2/nu)**(-(nu + 1)/2)",
        cdf: "S.Half + x*gamma((nu+1)/2)*hyper((S.Half, (nu+1)/2), (3/2,), -x**2/nu)/(sqrt(pi*nu)*gamma(nu/2))",
        mgf: "!The moment generating function for the Student-T distribution is undefined.",
        checks: &[("nu > 0", "Degrees of freedom nu must be positive.")],
    }),
    spec!(TrapezoidalDistribution ["a", "b", "c", "d"] {
        set: "Interval(a, d)",
        pdf: "Piecewise((2*(x-a) / ((b-a)*(d+c-a-b)), And(a <= x, x < b)), (2 / (d+c-a-b), And(b <= x, x < c)), (2*(d-x) / ((d-c)*(d+c-a-b)), And(c <= x, x <= d)), (S.Zero, True))",
        checks: &[
            ("a < d", "Lower bound parameter a < {d}. a = {a}"),
            ("(a <= b, b < c)", "Level start parameter b must be in range [{a}, {c}). b = {b}"),
            ("(b < c, c <= d)", "Level end parameter c must be in range ({b}, {d}]. c = {c}"),
            ("d >= c", "Upper bound parameter d > {c}. d = {d}"),
        ],
    }),
    spec!(TriangularDistribution ["a", "b", "c"] {
        set: "Interval(a, b)",
        pdf: "Piecewise((2*(x - a)/((b - a)*(c - a)), And(a <= x, x < c)), (2/(b - a), Eq(x, c)), (2*(b - x)/((b - a)*(b - c)), And(c < x, x <= b)), (S.Zero, True))",
        cf: "-2 *((b-c) * exp(I*a*t) - (b-a) * exp(I*c*t) + (c-a) * exp(I*b*t)) / ((b-a)*(c-a)*(b-c)*t**2)",
        mgf: "2 * ((b - c) * exp(a * t) - (b - a) * exp(c * t) + (c - a) * exp(b * t)) / ((b - a) * (c - a) * (b - c) * t ** 2)",
        checks: &[
            ("b > a", "Parameter b > {a}. b = {b}"),
            ("(a <= c, c <= b)", "Parameter c must be in range [{a}, {b}]. c = {c}"),
        ],
    }),
    spec!(UniformDistribution ["left", "right"] {
        set: "Interval(left, right)",
        pdf: "Piecewise((S.One/(right - left), And(left <= x, x <= right)), (S.Zero, True))",
        cdf: "Piecewise((S.Zero, x < left), ((x - left)/(right - left), x <= right), (S.One, True))",
        cf: "Piecewise(((exp(I*t*right) - exp(I*t*left)) / (I*t*(right - left)), Ne(t, 0)), (S.One, True))",
        mgf: "Piecewise(((exp(t*right) - exp(t*left)) / (t * (right - left)), Ne(t, 0)), (S.One, True))",
        checks: &[("left < right", "Lower limit should be less than Upper limit.")],
    }),
    spec!(UniformSumDistribution ["n"] {
        set: "Interval(0, n)",
        pdf: "1/factorial(n - 1)*Sum((-1)**k*binomial(n, k)*(x - k)**(n - 1), (k, 0, floor(x)))",
        cdf: "Piecewise((S.Zero, x < 0), (1/factorial(n)*Sum((-1)**k*binomial(n, k)*(x - k)**(n), (k, 0, floor(x))), x <= n), (S.One, True))",
        cf: "((exp(I*t) - 1) / (I*t))**n",
        mgf: "((exp(t) - 1) / t)**n",
        checks: &[("(n > 0, is_integer(n))", "Parameter n must be positive integer.")],
    }),
    spec!(VonMisesDistribution ["mu", "k"] {
        set: "Interval(0, 2*pi)",
        pdf: "exp(k*cos(x-mu)) / (2*pi*besseli(0, k))",
        checks: &[("k > 0", "k must be positive")],
    }),
    spec!(WeibullDistribution ["alpha", "beta"] {
        set: "Interval(0, oo)",
        pdf: "beta * (x/alpha)**(beta - 1) * exp(-(x/alpha)**beta) / alpha",
        checks: &[
            ("alpha > 0", "Alpha must be positive"),
            ("beta > 0", "Beta must be positive"),
        ],
    }),
    spec!(WignerSemicircleDistribution ["R"] {
        set: "Interval(-R, R)",
        pdf: "2/(pi*R**2)*sqrt(R**2 - x**2)",
        cf: "Piecewise((2 * besselj(1, R*t) / (R*t), Ne(t, 0)), (S.One, True))",
        mgf: "Piecewise((2 * besseli(1, R*t) / (R*t), Ne(t, 0)), (S.One, True))",
        checks: &[("R > 0", "Radius R must be positive.")],
    }),
];

/// The spec of a distribution class of `crv_types`, `drv_types` or
/// `frv_types`.
pub(crate) fn spec(c: StatsClass) -> Option<&'static Spec> {
    CONTINUOUS
        .iter()
        .chain(super::drv_types::DISCRETE)
        .chain(super::frv_types::FINITE)
        .find(|s| s.class == c)
}
