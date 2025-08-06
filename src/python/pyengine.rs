use pyo3::{ffi::c_str, prelude::*};
use std::sync::{Arc, Mutex};

pub fn init_python() -> PyResult<()> {
    pyo3::prepare_freethreaded_python();
    Python::with_gil(|py| {
        let _: PyResult<()> = py.run(
            c_str!(
                "
class Coccinelle:
    pass

coccinelle = Coccinelle()"
            ),
            None,
            None,
        );
        Ok(())
    })
}
