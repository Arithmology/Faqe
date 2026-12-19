#![forbid(unsafe_code)]

// Anti-periodic momenta k and 2π−k are conjugate. In each real 2x2
// block, propagate the initial covariance with its orthogonal rotation.
pub fn modes(n: usize) -> Option<usize> {
    if (2..=256).contains(&n) && n % 2 == 0 {
        Some(n / 2)
    } else {
        None
    }
}

pub fn momentum(i: usize) -> usize {
    2 * i + 1
}

pub fn simulation(
    n: usize,
    times: &[f64],
    out: &mut [f64],
    sin_cos: fn(f64) -> (f64, f64),
    sqrt: fn(f64) -> f64,
) -> bool {
    let count = match modes(n) {
        Some(x) => x,
        None => return false,
    };
    if times.len() != out.len() || times.len() > 4096 {
        return false;
    }
    out.fill(0.);
    for i in 0..count {
        let (s, c) = sin_cos(momentum(i) as f64 * core::f64::consts::PI / n as f64);
        let x = 0.4 - 2. * c;
        let y = 2. * s;
        let energy = sqrt(x * x + y * y);
        let scale = (x * x - y * y) / (energy * energy);
        for (&time, v) in times.iter().zip(out.iter_mut()) {
            let (s, c) = sin_cos(time * energy);
            *v += c * c + scale * (s * s);
        }
    }
    for v in out {
        *v /= count as f64;
    }
    true
}
