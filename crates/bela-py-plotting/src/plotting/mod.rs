//! Python plotting backends and series.

mod backend;
mod lambdifier;
mod mpl;
mod plot;
mod pyfmt;
mod series;
mod textplot;
mod utils;

pub(super) fn submodules() -> [(&'static str, super::Fill); 6] {
    [
        ("plotting.experimental_lambdify", lambdifier::fill),
        ("plotting.textplot", textplot::fill),
        ("plotting.utils", utils::fill),
        ("plotting.series", series::fill),
        ("plotting.backends", backend::fill),
        ("plotting.plot", plot::fill),
    ]
}
