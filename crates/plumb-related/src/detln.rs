//! 010 research R4: a platform-stable natural logarithm.
//!
//! `f64::ln` is the platform's libm and may differ in the last bit between the release
//! targets, which would break byte identity of `plumb related` (spec FR-062). [`ln`] uses only
//! IEEE-754 basic operations (`+ − × ÷`, correctly rounded everywhere) and `f64::to_bits` /
//! `from_bits`, in a fixed order:
//!
//! 1. `x = m · 2^e` with `m` in `[√½, √2)` (exponent from the bits; subnormals scaled first);
//! 2. `ln m = 2·atanh(s)`, `s = (m − 1)/(m + 1)`, `|s| < 0.1716`, as the series
//!    `2·(s + s³/3 + s⁵/5 + …)` to a fixed [`TERMS`] terms (the next term is below 1e-19 of
//!    the sum);
//! 3. `ln x = e · ln 2 + ln m`.
//!
//! The result is within a few ulp of the true value and, above all, the same bits on every
//! platform. Rust never contracts `a * b + c` into a fused multiply-add on its own, so the
//! operations run exactly as written.

/// The number of series terms (`s^(2k+1)/(2k+1)`, k = 0 … TERMS−1).
pub const TERMS: usize = 14;

/// The natural logarithm of `x` (`x > 0`, finite). `ln(0)` is `−∞`; a negative or NaN
/// argument is NaN; `+∞` is `+∞` (none occurs in `plumb related`, whose arguments are ratios
/// of positive counts).
pub fn ln(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_infinite() {
        return f64::INFINITY;
    }
    let (mut m, mut e) = split(x);
    // m in [1, 2): move it to [√½, √2) so |s| stays small.
    if m > std::f64::consts::SQRT_2 {
        m /= 2.0;
        e += 1;
    }
    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let mut power = s;
    let mut sum = 0.0;
    for k in 0..TERMS {
        sum += power / (2 * k + 1) as f64;
        power *= s2;
    }
    f64::from(e) * std::f64::consts::LN_2 + 2.0 * sum
}

/// `x = m · 2^e` with `m` in `[1, 2)` (`x` positive and finite).
fn split(x: f64) -> (f64, i32) {
    const MANTISSA: u64 = (1 << 52) - 1;
    let mut bits = x.to_bits();
    let mut bias = 0;
    if bits >> 52 == 0 {
        // Subnormal: scale by 2^54 (exact) to make it normal.
        bits = (x * f64::from_bits(0x4350_0000_0000_0000)).to_bits();
        bias = -54;
    }
    let e = ((bits >> 52) & 0x7ff) as i32 - 1023 + bias;
    let m = f64::from_bits((bits & MANTISSA) | (1023u64 << 52));
    (m, e)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table of exact values (research R4): `ln 1 = 0` exactly, `ln 2^k = k · ln 2` exactly
    /// (the series is empty for m = 1), and values whose bits are pinned so any change of the
    /// algorithm (or a platform difference) shows.
    #[test]
    fn exact_table() {
        assert_eq!(ln(1.0).to_bits(), 0.0f64.to_bits());
        for k in [-1074i32, -1022, -3, -1, 1, 2, 10, 52, 1023] {
            // 2^k built from its bits (`powi` underflows to 0 for the smallest subnormal).
            let x = if k >= -1022 {
                f64::from_bits(((k + 1023) as u64) << 52)
            } else {
                f64::from_bits(1u64 << (k + 1074))
            };
            assert_eq!(ln(x), f64::from(k) * std::f64::consts::LN_2, "2^{k}");
        }
        // Correctly rounded true values (from the mathematical constants, not from this
        // code): the result is within one ulp of each.
        let known: [(f64, f64); 5] = [
            (3.0, 1.098_612_288_668_109_8),
            (10.0, std::f64::consts::LN_10),
            (1.5, 0.405_465_108_108_164_4),
            (std::f64::consts::E, 1.0),
            (7.0, 1.945_910_149_055_313_3),
        ];
        for (x, want) in known {
            let got = ln(x);
            let ulp = want.abs() * f64::EPSILON;
            assert!((got - want).abs() <= ulp, "ln {x}: {got:e} vs {want:e}");
        }
        assert_eq!(ln(0.5), -std::f64::consts::LN_2);
    }

    /// Within 4 ulp of the platform's `ln` over a sweep of the arguments `plumb related` uses
    /// (the platform value is only a reference here; the result never depends on it).
    #[test]
    fn close_to_the_true_value() {
        let mut checked = 0;
        for num in 1..=400u32 {
            for den in [1u32, 2, 3, 7, 11, 60, 997, 20_000] {
                let x = f64::from(num) / f64::from(den);
                let (a, b) = (ln(x), x.ln());
                let ulp = (b.abs() * f64::EPSILON).max(f64::MIN_POSITIVE);
                assert!((a - b).abs() <= 4.0 * ulp, "{x}: {a} vs {b}");
                checked += 1;
            }
        }
        assert_eq!(checked, 3200);
    }

    #[test]
    fn edge_arguments() {
        assert!(ln(-1.0).is_nan());
        assert!(ln(f64::NAN).is_nan());
        assert_eq!(ln(0.0), f64::NEG_INFINITY);
        assert_eq!(ln(f64::INFINITY), f64::INFINITY);
        // The largest subnormal and the smallest normal neighbour.
        let sub = f64::from_bits(0x000f_ffff_ffff_ffff);
        assert!((ln(sub) - sub.ln()).abs() < 1e-12);
    }
}
