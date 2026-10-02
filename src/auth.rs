use actix_web::HttpRequest;
use actix_web::http::header;
use rand::RngCore;

/// Generates a 32-byte random secret encoded as 64 lowercase hex characters.
#[must_use]
pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Compares two secrets in constant time so a caller cannot learn how many
/// leading characters of a guess match the real key.
#[must_use]
pub fn constant_time_eq(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .copied()
        .zip(right.iter().copied())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

/// Extracts the bearer token from the request's `Authorization` header.
#[must_use]
pub fn bearer_token(req: &HttpRequest) -> Option<&str> {
    req.headers()
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::trim)
}

/// Returns whether the request presents a valid `Authorization: Bearer` key.
#[must_use]
pub fn is_authorized(req: &HttpRequest, expected: &str) -> bool {
    bearer_token(req).is_some_and(|token| constant_time_eq(token, expected))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_tokens_are_unique_64_hex_characters() {
        let token = generate_token();
        assert_eq!(token.len(), 64);
        assert!(token.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(token, generate_token());
    }

    #[test]
    fn constant_time_comparison_matches_plain_equality() {
        assert!(constant_time_eq("secret", "secret"));
        assert!(!constant_time_eq("secret", "secrets"));
        assert!(!constant_time_eq("secret", "secr3t"));
        assert!(!constant_time_eq("", "a"));
    }
}
