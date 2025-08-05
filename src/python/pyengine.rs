use pyo3::{ffi::c_str, prelude::*};
use std::{ffi::CStr, sync::{Arc, Mutex}};

/// Shared Python engine that serializes access and keeps global state.
#[derive(Clone)]
pub struct PyEngine {
    inner: Arc<Mutex<()>>, // simple mutex to serialize GIL-guarded usage
}

impl PyEngine {
    pub fn new() -> Self {
        // Ensure the Python runtime is initialized for multi-threaded usage.
        // auto-initialize feature takes care of most, but explicitly preparing is safe.
        pyo3::prepare_freethreaded_python();
        Self {
            inner: Arc::new(Mutex::new(())),
        }
    }
}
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
