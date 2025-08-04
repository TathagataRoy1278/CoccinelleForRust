use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::sync::{Arc, Mutex};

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
