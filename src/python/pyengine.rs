use std::{ffi::CString, fs, path::Path, str::FromStr};

use pyo3::{
    ffi::c_str,
    prelude::*,
    types::{PyDict, PyList},
};

pub fn init_python<'py>(path: &str) -> Py<PyDict> {
    pyo3::prepare_freethreaded_python();

    let module: PyResult<Py<PyDict>> = Python::with_gil(|py| {
        // This is the global dictionary which contains our custom definitions from
        // coccinelle.py as well as any .py files imported by the user
        // For the .py file it is first put as an element in a tmp dict
        // then is updated
        let gdict = PyDict::new(py);

        let path = Path::new(path);

        if path.exists() {
            let py_app = CString::new(fs::read_to_string(path).expect("Could not read python file."))
                .expect("Could not convert file contents into Cstring.");
            let syspath = py.import("sys")?.getattr("path")?.downcast_into::<PyList>()?;
            syspath.insert(0, path)?;
            let module = PyModule::from_code(py, py_app.as_c_str(), c_str!(""), c_str!(""))
                .expect("Could not load python file");
            gdict
                .set_item("m", &module)
                .expect("Could not load module to global dict.");

            let tmp = PyDict::new(py);
            tmp.set_item("g", &gdict).unwrap();
            tmp.set_item("m", &module).unwrap();

            py.run(c_str!("g.update(m.__dict__)"), None, Some(&tmp))
                .expect("Could not init python code");
        }

        let cocci_py_code = include_str!("coccinelle.py");

        py.run(
            &CString::from_str(cocci_py_code).expect("Could not load coccinelle.py"),
            None,
            Some(&gdict),
        )?;
        return Ok(gdict.unbind());
    });

    return module.expect("Could not initialize python");
}
