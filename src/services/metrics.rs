//! Token estimate, ETA and cost math.

/// Exponential moving average update.
pub fn ema(previous: Option<f64>, sample: f64, alpha: f64) -> f64 {
    match previous {
        Some(p) => alpha * sample + (1.0 - alpha) * p,
        None => sample,
    }
}

/// Estimates tokens from characters using the calibrated chars-per-token ratio.
pub fn estimate_tokens(text: &str, chars_per_token: f64) -> u32 {
    if chars_per_token <= 0.0 {
        return 0;
    }
    (text.chars().count() as f64 / chars_per_token).ceil() as u32
}

/// Estimated wait before the reply is complete, as a (low, high) range in seconds.
/// Returns `None` when no speed data exists.
pub fn estimate_wait_secs(
    prompt_tokens: u32,
    expected_output: u32,
    prompt_speed: Option<f64>,
    gen_speed: Option<f64>,
) -> Option<(f64, f64)> {
    let (ps, gs) = (
        prompt_speed.filter(|s| *s > 0.0)?,
        gen_speed.filter(|s| *s > 0.0)?,
    );
    let mid = f64::from(prompt_tokens) / ps + f64::from(expected_output) / gs;
    Some((mid * 0.7, mid * 1.4))
}

/// Remaining seconds while generating, bounded by the max reply tokens.
pub fn eta_remaining_secs(
    generated: u32,
    expected_output: u32,
    max_reply: u32,
    gen_speed: f64,
) -> Option<f64> {
    if gen_speed <= 0.0 {
        return None;
    }
    let target = expected_output.max(generated).min(max_reply);
    Some(f64::from(target.saturating_sub(generated)) / gen_speed)
}

#[allow(dead_code)] // wired when per-model prices are configured
/// Cost in currency units from per-million-token prices. `None` when prices are unknown.
pub fn cost(
    tokens_in: u32,
    tokens_out: u32,
    price_in_per_m: Option<f64>,
    price_out_per_m: Option<f64>,
) -> Option<f64> {
    let (pi, po) = (price_in_per_m?, price_out_per_m?);
    Some(f64::from(tokens_in) * pi / 1_000_000.0 + f64::from(tokens_out) * po / 1_000_000.0)
}

/// Speeds measured from one finished request.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measured {
    pub prompt_tps: Option<f64>,
    pub gen_tps: Option<f64>,
}

/// Derives prompt and generation speeds from timings. Needs a first-token time to split the phases.
pub fn measure(
    prompt_tokens: u32,
    output_tokens: u32,
    first_token_ms: Option<u128>,
    total_ms: u128,
) -> Measured {
    let rate = |tokens: u32, ms: u128| {
        (ms > 0 && tokens > 0).then(|| f64::from(tokens) * 1000.0 / ms as f64)
    };
    let first = first_token_ms.unwrap_or(0);
    Measured {
        prompt_tps: first_token_ms.and_then(|f| rate(prompt_tokens, f)),
        gen_tps: rate(output_tokens, total_ms.saturating_sub(first)),
    }
}

/// One-line footer under a finished reply, e.g. "12 in · 34 out · 8.2 s · 4.1 tok/s · first token 1.2 s".
pub fn footer_line(
    tokens_in: Option<u32>,
    tokens_out: Option<u32>,
    total_ms: Option<u32>,
    first_ms: Option<u32>,
    cost: Option<f64>,
) -> String {
    let secs = |ms: u32| format!("{:.1} s", f64::from(ms) / 1000.0);
    let mut parts = Vec::new();
    if let Some(n) = tokens_in {
        parts.push(format!("{n} in"));
    }
    if let Some(n) = tokens_out {
        parts.push(format!("{n} out"));
    }
    if let Some(t) = total_ms {
        parts.push(secs(t));
    }
    if let (Some(out), Some(t), f) = (tokens_out, total_ms, first_ms.unwrap_or(0)) {
        if t > f {
            parts.push(format!(
                "{:.1} tok/s",
                f64::from(out) * 1000.0 / f64::from(t - f)
            ));
        }
    }
    if let Some(f) = first_ms {
        parts.push(format!("first token {}", secs(f)));
    }
    if let Some(c) = cost {
        parts.push(format!("${c:.4}"));
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ema_seeds_then_blends() {
        assert_eq!(ema(None, 10.0, 0.3), 10.0);
        assert!((ema(Some(10.0), 20.0, 0.3) - 13.0).abs() < 1e-9);
    }

    #[test]
    fn token_estimate_rounds_up() {
        assert_eq!(estimate_tokens("12345", 4.0), 2);
        assert_eq!(estimate_tokens("", 4.0), 0);
    }

    #[test]
    fn wait_range_needs_data() {
        assert!(estimate_wait_secs(100, 100, None, Some(5.0)).is_none());
        let (lo, hi) = estimate_wait_secs(200, 100, Some(100.0), Some(10.0)).expect("range");
        assert!((lo - 8.4).abs() < 1e-9 && (hi - 16.8).abs() < 1e-9);
    }

    #[test]
    fn eta_is_bounded_by_max_reply() {
        assert_eq!(eta_remaining_secs(50, 400, 100, 10.0), Some(5.0));
        assert_eq!(eta_remaining_secs(500, 400, 4096, 10.0), Some(0.0));
    }

    #[test]
    fn measure_splits_phases() {
        let m = measure(100, 50, Some(1000), 6000);
        assert_eq!(m.prompt_tps, Some(100.0));
        assert_eq!(m.gen_tps, Some(10.0));
        assert_eq!(
            measure(0, 0, None, 100),
            Measured {
                prompt_tps: None,
                gen_tps: None
            }
        );
    }

    #[test]
    fn footer_line_formats_known_parts_only() {
        let l = footer_line(Some(12), Some(34), Some(8200), Some(1200), None);
        assert_eq!(l, "12 in · 34 out · 8.2 s · 4.9 tok/s · first token 1.2 s");
        assert_eq!(footer_line(None, None, None, None, None), "");
    }

    #[test]
    fn cost_is_none_without_prices() {
        assert_eq!(cost(1000, 1000, None, Some(1.0)), None);
        assert!((cost(1_000_000, 500_000, Some(2.0), Some(4.0)).expect("c") - 4.0).abs() < 1e-9);
    }
}
