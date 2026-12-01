//! Shared nearest-rank summaries. Units are supplied by the owning measurement.

/// No distribution exists for an empty sample. Known zero values are retained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Distribution {
    pub min: u64,
    pub p50: u64,
    pub p95: u64,
    pub p99: u64,
    pub max: u64,
}

/// Sort in place and select rank ceil(p*n/100), using u128 rank arithmetic.
pub fn summarize(values: &mut [u64]) -> Option<Distribution> {
    values.sort_unstable();
    let (&min, &max) = values.first().zip(values.last())?;
    let percentile = |p: u128| values[((values.len() as u128 * p).div_ceil(100) - 1) as usize];
    Some(Distribution {
        min,
        p50: percentile(50),
        p95: percentile(95),
        p99: percentile(99),
        max,
    })
}
