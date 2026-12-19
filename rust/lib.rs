#![forbid(unsafe_code)]

// All Python object creation and storage ownership stays at this boundary.
#[path = "../src/faqe/native/kernels.rs"]
mod kernels;

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyList};

fn invalid() -> PyErr {
    PyValueError::new_err("Invalid kernel input")
}

#[pyfunction]
fn polynomial_learning<'py>(
    py: Python<'py>,
    data: &[u8],
    degree: u32,
) -> PyResult<Bound<'py, PyList>> {
    if data.len() > 4096 {
        return Err(invalid());
    }
    let terms = PyList::empty(py);
    // Let Python account for exactly one byte of scratch per truth-table row.
    PyBytes::new_with(py, data.len(), |row| {
        row.copy_from_slice(data);
        if !kernels::polynomial_learning::transform(row) {
            return Err(invalid());
        }
        for (i, &v) in row.iter().enumerate() {
            if v == 0 {
                continue;
            }
            if v != 1 || i.count_ones() > degree {
                return Err(PyValueError::new_err(
                    "Function exceeds the requested degree",
                ));
            }
            terms.append(i)?;
        }
        Ok(())
    })?;
    Ok(terms)
}

#[pyfunction]
fn group_testing(data: &[u8]) -> PyResult<u16> {
    kernels::group_testing::mask(data).ok_or_else(|| PyValueError::new_err("Not a pooled OR table"))
}

#[pyfunction]
fn or_draw(active: u16, u: f64) -> u16 {
    kernels::group_testing::draw(active, u)
}

#[pyfunction]
fn simon<'py>(
    py: Python<'py>,
    draws: &[u8],
    size: u32,
    period: u32,
) -> PyResult<Bound<'py, PyList>> {
    if draws.len() % 8 != 0 || draws.len() > 4096 || size > 4096 {
        return Err(invalid());
    }
    PyList::new(
        py,
        draws.chunks_exact(8).map(|d| {
            let mut bytes = [0; 8];
            bytes.copy_from_slice(d);
            let rank = (f64::from_ne_bytes(bytes) * size as f64) as u32;
            kernels::simon::word(rank, period)
        }),
    )
}

#[pyfunction]
fn amplitude_estimation<'py>(
    py: Python<'py>,
    n: usize,
    t: f64,
    offset: f64,
) -> PyResult<(Bound<'py, PyList>, Bound<'py, PyList>)> {
    if !(2..=4096).contains(&n) || !n.is_power_of_two() {
        return Err(invalid());
    }
    let step = std::f64::consts::PI / n as f64;
    let numerator = (std::f64::consts::PI * offset).sin() / n as f64;
    let values = PyList::new(
        py,
        (0..n / 2 + 1).map(|k| {
            let a = (step * k as f64).sin();
            a * a
        }),
    )?;
    let mass = PyList::new(
        py,
        (0..n / 2 + 1).map(|k| {
            if offset.abs() < 1e-14 {
                if k == t.round() as usize {
                    1.
                } else {
                    0.
                }
            } else {
                kernels::amplitude_estimation::mass(k, n, t, numerator, f64::sin)
            }
        }),
    )?;
    Ok((values, mass))
}

#[pyfunction]
fn backtracking<'py>(
    py: Python<'py>,
    left: &[u8],
    right: &[u8],
    weight: u32,
) -> PyResult<Bound<'py, PyBytes>> {
    PyBytes::new_with(py, left.len(), |out| {
        if !kernels::backtracking::response(left, right, weight, out) {
            return Err(invalid());
        }
        Ok(())
    })
}

#[pyfunction]
fn knapsack<'py>(
    py: Python<'py>,
    proposal: &[u8],
    costs: &[u8],
    capacity: Vec<u64>,
    order: Vec<usize>,
) -> PyResult<Bound<'py, PyBytes>> {
    PyBytes::new_with(py, proposal.len(), |out| {
        if !kernels::knapsack::repair(proposal, costs, &capacity, &order, out) {
            return Err(invalid());
        }
        Ok(())
    })
}

#[pyfunction]
fn spin(n: usize, times: Vec<f64>) -> PyResult<Vec<f64>> {
    let mut out = vec![0.; times.len()];
    if !kernels::spin::simulation(n, &times, &mut out, f64::sin_cos, f64::sqrt) {
        return Err(invalid());
    }
    Ok(out)
}

#[pyfunction]
fn nitrogen(eps: Vec<f64>, eri: &[u8], limit: usize) -> PyResult<Vec<u16>> {
    if limit > 606 {
        return Err(invalid());
    }
    let mut out = vec![0; limit];
    if !kernels::nitrogen::select(&eps, eri, &mut out) {
        return Err(invalid());
    }
    Ok(out)
}

#[pyclass(module = "faqe._kernels")]
struct Remaining {
    rows: Box<[u64]>,
    size: u64,
    #[pyo3(get)]
    i: u64,
    #[pyo3(get)]
    peak: usize,
    used: usize,
    cursor: usize,
}

#[pymethods]
impl Remaining {
    #[new]
    fn new(size: u64, budget: usize) -> PyResult<Self> {
        if size > 1 << 32 || budget as u64 > size {
            return Err(invalid());
        }
        Ok(Self {
            rows: vec![0; budget].into_boxed_slice(),
            size,
            i: 0,
            peak: 0,
            used: 0,
            cursor: 0,
        })
    }
    fn choose(&mut self, pos: u32) -> PyResult<u32> {
        if self.i >= self.rows.len() as u64 || pos as u64 >= self.size {
            return Err(PyIndexError::new_err("Invalid shuffle position"));
        }
        let result = kernels::rcs::choose(&mut self.rows, &mut self.used, self.i as u32, pos)
            .ok_or_else(invalid)?;
        self.i += 1;
        self.peak = self.peak.max(self.used);
        Ok(result)
    }
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }
    fn __next__(&mut self) -> Option<u32> {
        if self.i == self.size {
            return None;
        }
        let result = kernels::rcs::suffix(&self.rows[..self.used], &mut self.cursor, self.i as u32);
        self.i += 1;
        Some(result)
    }
}

#[pymodule]
fn _kernels(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Remaining>()?;
    m.add_function(wrap_pyfunction!(polynomial_learning, m)?)?;
    m.add_function(wrap_pyfunction!(group_testing, m)?)?;
    m.add_function(wrap_pyfunction!(or_draw, m)?)?;
    m.add_function(wrap_pyfunction!(simon, m)?)?;
    m.add_function(wrap_pyfunction!(amplitude_estimation, m)?)?;
    m.add_function(wrap_pyfunction!(backtracking, m)?)?;
    m.add_function(wrap_pyfunction!(knapsack, m)?)?;
    m.add_function(wrap_pyfunction!(spin, m)?)?;
    m.add_function(wrap_pyfunction!(nitrogen, m)?)?;
    Ok(())
}
