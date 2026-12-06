//! Binomial utilities: Clopper-Pearson upper bound, allowed natural-mutation conflicts.

fn ln_gamma(x: f64) -> f64 {
    // Lanczos approximation (g=7, n=9)
    const G: [f64; 9] = [0.999_999_999_999_809_9, 676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7];
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = G[0];
    let t = x + 7.5;
    for (i, g) in G.iter().enumerate().skip(1) {
        a += g / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

fn ln_pmf(m: u64, k: u64, p: f64) -> f64 {
    if p <= 0.0 {
        return if k == 0 { 0.0 } else { f64::NEG_INFINITY };
    }
    if p >= 1.0 {
        return if k == m { 0.0 } else { f64::NEG_INFINITY };
    }
    ln_gamma(m as f64 + 1.0) - ln_gamma(k as f64 + 1.0) - ln_gamma((m - k) as f64 + 1.0) + k as f64 * p.ln() + (m - k) as f64 * (1.0 - p).ln()
}

/// P(X <= c), X ~ Bin(m, p)
pub fn binom_cdf(m: u64, c: u64, p: f64) -> f64 {
    (0..=c.min(m)).map(|k| ln_pmf(m, k, p).exp()).sum::<f64>().min(1.0)
}

/// One-sided Clopper-Pearson upper bound at confidence 1-alpha for c events in m trials.
pub fn cp_upper(c: u64, m: u64, alpha: f64) -> f64 {
    if m == 0 {
        return 1.0;
    }
    if c >= m {
        return 1.0;
    }
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        // cdf decreases in p; want cdf(c; m, p) = alpha
        if binom_cdf(m, c, mid) > alpha {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi
}

/// Largest number of conflicts still consistent with natural mutation at rate `rho_plus` in `m` rows:
/// smallest a with P(Bin(m, rho_plus) > a) <= 0.01. rho_plus = 0 -> 0 (no tolerance).
pub fn allowed_conflicts(m: u64, rho_plus: f64) -> u64 {
    if rho_plus <= 0.0 || m == 0 {
        return 0;
    }
    let mut cum = 0.0;
    for a in 0..=m {
        cum += ln_pmf(m, a, rho_plus).exp();
        if cum >= 0.99 {
            return a;
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cp_zero_events() {
        // rule of three: ~3/m at 95%
        let u = cp_upper(0, 299, 0.05);
        assert!((u - 0.01).abs() < 0.0006, "{u}");
    }
    #[test]
    fn allowed_basic() {
        assert_eq!(allowed_conflicts(1000, 0.0), 0);
        let a = allowed_conflicts(6000, 0.0109);
        assert!(a > 65 && a < 95, "{a}");
    }
}
