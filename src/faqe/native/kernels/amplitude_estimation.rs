#![forbid(unsafe_code)]

// Phases k and N-k have the same eigenvalue. DC and Nyquist occur once.
pub fn partner(k: usize, n: usize) -> Option<usize> {
    if k > 0 && k < n / 2 {
        Some(n - k)
    } else {
        None
    }
}

pub fn mass(k: usize, n: usize, phase: f64, numerator: f64, sin: fn(f64) -> f64) -> f64 {
    let step = core::f64::consts::PI / n as f64;
    let term = |x: f64| {
        let a = numerator / sin(step * x);
        a * a
    };
    let p = term(phase - k as f64);
    if partner(k, n).is_some() {
        p + term(phase + k as f64)
    } else {
        p
    }
}
