use std::time::Duration;

use actix_web::{
    Error, HttpRequest, HttpResponse,
    http::{StatusCode, header},
    web::{Bytes, Data},
};
use async_stream::stream;
use futures_util::StreamExt;

use crate::config::Config;

pub struct AppState {
    pub http: reqwest::Client,
    pub config: Config,
}

/// Builds the reusable upstream HTTP client.
#[must_use]
pub fn build_client(config: &Config) -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(config.connect_timeout_secs))
        .build()
        .expect("valid HTTP client configuration")
}

/// Authenticates and forwards an inference request to the upstream.
pub async fn proxy(
    state: Data<AppState>,
    req: HttpRequest,
    body: Bytes,
) -> Result<HttpResponse, Error> {
    if !crate::auth::is_authorized(&req, state.config.api_key()) {
        return Ok(unauthorized());
    }

    let method = reqwest::Method::from_bytes(req.method().as_str().as_bytes())
        .unwrap_or(reqwest::Method::POST);
    let url = upstream_url(&state.config.inference_api, req.path(), req.query_string());
    let mut request = state.http.request(method, url);
    if let Some(key) = state.config.inference_api_key.as_deref() {
        request = request.header("authorization", format!("Bearer {key}"));
    }
    if let Some(content_type) = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
    {
        request = request.header("content-type", content_type);
    }

    let response = match request.body(body).send().await {
        Ok(response) => response,
        Err(error) => {
            log::warn!("upstream request failed: {error}");
            return Ok(HttpResponse::BadGateway()
                .json(serde_json::json!({"error": "Could not reach the inference service."})));
        }
    };
    Ok(forward(response))
}

/// Rejects a caller whose bearer key is missing or wrong.
///
/// Divine forwards upstream statuses verbatim, so a caller cannot otherwise tell
/// a 401 minted here from a 401 the upstream returned. The RFC 6750 challenge
/// and the `code` field are what make the difference visible to clients; the
/// upstream never sends either.
fn unauthorized() -> HttpResponse {
    HttpResponse::Unauthorized()
        .insert_header((
            header::WWW_AUTHENTICATE,
            r#"Bearer realm="divine", error="invalid_token""#,
        ))
        .json(serde_json::json!({
            "error": "Invalid or missing API key.",
            "code": "invalid_api_key",
        }))
}

fn upstream_url(base_url: &str, path: &str, query: &str) -> String {
    if query.is_empty() {
        format!("{base_url}{path}")
    } else {
        format!("{base_url}{path}?{query}")
    }
}

/// Streams an upstream response back to the client, preserving its status,
/// content type (for server-sent events) and body.
fn forward(response: reqwest::Response) -> HttpResponse {
    let status =
        StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let mut upstream = response.bytes_stream();
    let body = stream! {
        while let Some(chunk) = upstream.next().await {
            match chunk {
                Ok(bytes) => yield Ok::<Bytes, Error>(bytes),
                Err(error) => {
                    log::warn!("upstream stream interrupted: {error}");
                    break;
                }
            }
        }
    };
    let mut builder = HttpResponse::build(status);
    if let Some(content_type) = content_type {
        builder.insert_header((header::CONTENT_TYPE, content_type));
    }
    builder.insert_header((header::CACHE_CONTROL, "no-cache, no-transform"));
    builder.insert_header(("X-Accel-Buffering", "no"));
    builder.streaming(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_urls_join_base_path_and_query() {
        assert_eq!(
            upstream_url("https://opencode.ai/inference", "/openai/v1/responses", ""),
            "https://opencode.ai/inference/openai/v1/responses"
        );
        assert_eq!(
            upstream_url(
                "https://opencode.ai/inference",
                "/google/v1beta/models/gemini-3.1-pro:streamGenerateContent",
                "alt=sse"
            ),
            "https://opencode.ai/inference/google/v1beta/models/gemini-3.1-pro:streamGenerateContent?alt=sse"
        );
    }
}
