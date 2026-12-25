//! Deterministic human-readable 40-bit Crockford Base32 run seed codec
//! (`XXXX-XXXX`), with unambiguous 64-bit legacy seed & share-URL parsing.

use crate::sim::RunMode;

/// Crockford Base32 alphabet (omits I, L, O, U to eliminate visual ambiguity).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Bitmask for canonical 40-bit readable run seeds (`1..=0xFF_FFFF_FFFF`).
pub const SEED_MASK_40: u64 = 0x0000_00FF_FFFF_FFFF;

/// Clamp a random seed into the canonical 40-bit non-zero range (`1..=SEED_MASK_40`).
pub const fn canonical_seed_40(raw: u64) -> u64 {
    let masked = raw & SEED_MASK_40;
    if masked == 0 { 1 } else { masked }
}

/// Format a run seed for HUD, Pause, Results, and share URLs.
/// - Seeds within `0..=0xFF_FFFF_FFFF` render as canonical `XXXX-XXXX` Crockford Base32.
/// - Legacy 64-bit seeds (`> 0xFF_FFFF_FFFF`, such as `DailySpec` or test constants)
///   preserve full 64-bit fidelity as `0x...` uppercase hex.
pub fn format_seed_code(seed: u64) -> String {
    if seed > SEED_MASK_40 {
        return format!("0x{seed:X}");
    }
    let mut chars = [b'0'; 8];
    let mut v = seed;
    for i in (0..8).rev() {
        chars[i] = ALPHABET[(v & 31) as usize];
        v >>= 5;
    }
    let mut out = String::with_capacity(9);
    for (idx, &b) in chars.iter().enumerate() {
        if idx == 4 {
            out.push('-');
        }
        out.push(b as char);
    }
    out
}

fn decode_crockford_digit(b: u8) -> Option<u64> {
    let upper = b.to_ascii_uppercase();
    let norm = match upper {
        b'I' | b'L' => b'1',
        b'O' => b'0',
        other => other,
    };
    ALPHABET.iter().position(|&c| c == norm).map(|i| i as u64)
}

/// Extract a query parameter value from a URL or query string fragment.
fn extract_query_param<'a>(raw: &'a str, key: &str) -> Option<&'a str> {
    let query = raw.split_once('?').map(|(_, q)| q).unwrap_or(raw);
    let query = query.split('#').next().unwrap_or(query);
    for part in query.split('&') {
        if let Some((k, v)) = part.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            let v = v.trim();
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

/// Unambiguously parse a user-entered seed code or pasted share URL:
/// 1. If `seed=` appears in the string, extract its query value first.
/// 2. `0x` / `0X` prefix -> 64-bit hexadecimal.
/// 3. `#` prefix, OR pure ASCII digits (ignoring `-`) longer than 8 chars -> 64-bit decimal.
/// 4. Otherwise strip `-`/`_` and parse `1..=8` Crockford Base32 chars (`I/L->1`, `O->0`),
///    mapping `0` to `1`.
pub fn parse_seed_code(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let token = if trimmed.contains("seed=") || trimmed.contains("SEED=") {
        extract_query_param(trimmed, "seed")?
    } else {
        trimmed
    };
    let token = token.trim();
    if token.is_empty() {
        return None;
    }
    if let Some(hex) = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
    {
        if hex.is_empty() || hex.len() > 16 {
            return None;
        }
        return u64::from_str_radix(hex, 16).ok();
    }
    if let Some(dec) = token.strip_prefix('#') {
        let dec = dec.trim();
        if dec.is_empty() || !dec.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        return dec.parse::<u64>().ok();
    }
    let compact: String = token
        .chars()
        .filter(|&c| c != '-' && c != '_' && !c.is_whitespace())
        .collect();
    if compact.is_empty() {
        return None;
    }
    if compact.len() > 8 {
        if compact.bytes().all(|b| b.is_ascii_digit()) {
            return compact.parse::<u64>().ok();
        }
        return None;
    }
    let mut acc = 0u64;
    for b in compact.bytes() {
        let digit = decode_crockford_digit(b)?;
        acc = (acc << 5) | digit;
    }
    Some(if acc == 0 { 1 } else { acc })
}

/// Parsed URL challenge query (`?seed=...&mode=...&d=...`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UrlChallenge {
    pub seed: u64,
    pub mode: Option<RunMode>,
    pub danger: Option<u8>,
}

/// Parse `?seed=&mode=&d=` query string (from browser `window.location.search`
/// or a pasted URL). Returns `None` if `seed` is missing or invalid.
pub fn parse_url_challenge(query: &str) -> Option<UrlChallenge> {
    let seed_raw = extract_query_param(query, "seed")?;
    let seed = parse_seed_code(seed_raw)?;
    let mode = extract_query_param(query, "mode").and_then(|m| {
        let lower = m.to_ascii_lowercase();
        match lower.as_str() {
            "tower" | "climb" => Some(RunMode::Tower),
            "classic" | "arena" => Some(RunMode::Classic),
            "bossrush" | "boss_rush" | "boss" | "rush" => Some(RunMode::BossRush),
            _ => None,
        }
    });
    let danger = extract_query_param(query, "d")
        .or_else(|| extract_query_param(query, "danger"))
        .and_then(|d| d.parse::<u8>().ok())
        .map(|d| d.min(5));
    Some(UrlChallenge { seed, mode, danger })
}

/// Canonical share URL parameter token for a run mode.
pub const fn mode_query_slug(mode: RunMode) -> &'static str {
    match mode {
        RunMode::Tower => "tower",
        RunMode::Classic => "classic",
        RunMode::BossRush => "bossrush",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crockford_40bit_roundtrip_and_unambiguous_parsing() {
        for seed in [
            1u64,
            16,
            32,
            0x0000_0012_3456_789A,
            0x0000_00FF_FFFF_FFFF,
            canonical_seed_40(0xCAFE_BABE_1234_5678),
        ] {
            let code = format_seed_code(seed);
            assert_eq!(code.len(), 9, "expected XXXX-XXXX for {seed}: {code}");
            assert_eq!(code.as_bytes()[4], b'-');
            assert_eq!(parse_seed_code(&code), Some(seed));
            assert_eq!(parse_seed_code(&code.to_lowercase()), Some(seed));
        }

        // Pure-digit 8-char code parses strictly as Crockford Base32, NOT decimal!
        assert_eq!(parse_seed_code("0000-0010"), Some(32));
        assert_eq!(format_seed_code(32), "0000-0010");
        // Ambiguous letters map cleanly: I/L -> 1, O -> 0.
        assert_eq!(parse_seed_code("OOOO-OOIO"), Some(32));
        assert_eq!(parse_seed_code("0000-00L0"), Some(32));
        // Zero maps to 1 so RNG never receives 0.
        assert_eq!(parse_seed_code("0000-0000"), Some(1));
        assert_eq!(canonical_seed_40(0), 1);

        // Explicit hex and >8-digit / #-prefixed decimal preserve 64-bit seeds.
        let wide = 0xDEAD_BEEF_CAFE_BABEu64;
        let hex_code = format_seed_code(wide);
        assert!(hex_code.starts_with("0x"));
        assert_eq!(parse_seed_code(&hex_code), Some(wide));
        assert_eq!(parse_seed_code("#12345678"), Some(12_345_678));
        assert_eq!(parse_seed_code("123456789012"), Some(123_456_789_012));

        // Invalid inputs fail cleanly.
        assert_eq!(parse_seed_code(""), None);
        assert_eq!(parse_seed_code("UUUU-UUUU"), None);
        assert_eq!(parse_seed_code("0x"), None);
    }

    #[test]
    fn url_challenge_extracts_seed_mode_and_danger() {
        let url = "https://benign.host/P0NIC/?seed=K7M2-9P4Q&mode=tower&d=3";
        let seed = parse_seed_code("K7M2-9P4Q").unwrap();
        assert_eq!(parse_seed_code(url), Some(seed));
        let ch = parse_url_challenge(url).unwrap();
        assert_eq!(ch.seed, seed);
        assert_eq!(ch.mode, Some(RunMode::Tower));
        assert_eq!(ch.danger, Some(3));

        // Danger clamps to 5; unknown mode degrades to None without dropping seed.
        let q = "?mode=bossrush&d=9&seed=0000-0010";
        let ch2 = parse_url_challenge(q).unwrap();
        assert_eq!(ch2.seed, 32);
        assert_eq!(ch2.mode, Some(RunMode::BossRush));
        assert_eq!(ch2.danger, Some(5));
    }
}
