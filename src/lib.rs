pub mod arrow_ipc;
pub mod engine;
pub mod io;
pub mod matching;
pub mod math;
pub mod metrics;
pub mod models;
pub mod portfolio;
pub mod strategy;

#[cfg(feature = "python")]
pub mod bindings;


// PyO3 module entry point — only compiled when building the Python extension.
#[cfg(feature = "python")]
use pyo3::prelude::*;

#[cfg(feature = "python")]
#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<bindings::backtest::Backtest>()?;
    m.add_class::<bindings::optimizer::PyOptimizer>()?;
    m.add_class::<bindings::result::PyBacktestResult>()?;
    m.add_class::<bindings::types::PyBar>()?;
    m.add_class::<bindings::types::PyOrderRequest>()?;
    m.add_class::<bindings::portfolio::PyPortfolio>()?;
    Ok(())
}
