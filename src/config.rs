use std::env;

use crate::auth;

pub struct Config {
    pub port: u16,
    pub connect_timeout_secs: u64,
    pub inference_api: String,
    pub inference_api_key: Option<String>,
    api_key: String,
}

impl Config {
    #[must_use]
    pub fn from_env() -> Self {
        Self {
            port: env::var("PORT")
                .ok()
                .and_then(|port| port.parse().ok())
                .unwrap_or(8080),
            connect_timeout_secs: env::var("CONNECT_TIMEOUT_SECS")
                .ok()
                .and_then(|seconds| seconds.parse().ok())
                .unwrap_or(30),
            inference_api: env::var("INFERENCE_API")
                .unwrap_or_else(|_| "https://opencode.ai/inference".to_string())
                .trim_end_matches('/')
                .to_string(),
            inference_api_key: env::var("INFERENCE_API_KEY")
                .ok()
                .filter(|key| !key.trim().is_empty()),
            api_key: env::var("API_KEY")
                .ok()
                .filter(|key| !key.trim().is_empty())
                .unwrap_or_else(|| {
                    let key = auth::generate_token();
                    log::warn!("API_KEY is unset; generated a random key: {key}");
                    key
                }),
        }
    }

    /// The secret clients must present as `Authorization: Bearer <key>`.
    #[must_use]
    pub fn api_key(&self) -> &str {
        &self.api_key
    }
}

#[cfg(test)]
impl Config {
    #[must_use]
    pub fn test() -> Self {
        Self {
            port: 0,
            connect_timeout_secs: 5,
            inference_api: "http://127.0.0.1:1".to_string(),
            inference_api_key: None,
            api_key: "test-key".to_string(),
        }
    }
}
