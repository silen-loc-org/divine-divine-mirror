mod auth;
mod config;
mod proxy;

use actix_web::{
    App, HttpServer, Responder,
    middleware::Logger,
    web::{self, Data},
};

use config::Config;
use proxy::AppState;

const MAX_REQUEST_SIZE: usize = 16 * 1024 * 1024;

async fn up() -> impl Responder {
    "up"
}

async fn version() -> impl Responder {
    web::Json(serde_json::json!({ "version": env!("CARGO_PKG_VERSION") }))
}

fn configure_app(cfg: &mut web::ServiceConfig) {
    cfg.route("/up", web::get().to(up))
        .route("/version", web::get().to(version))
        .route("/openai/v1/chat/completions", web::post().to(proxy::proxy))
        .route("/openai/v1/responses", web::post().to(proxy::proxy))
        .route("/anthropic/v1/messages", web::post().to(proxy::proxy))
        .route(
            "/google/v1beta/models/{model}:generateContent",
            web::post().to(proxy::proxy),
        )
        .route(
            "/google/v1beta/models/{model}:streamGenerateContent",
            web::post().to(proxy::proxy),
        );
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let _ = dotenvy::dotenv();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let config = Config::from_env();
    let http = proxy::build_client(&config);
    let port = config.port;
    let state = Data::new(AppState { http, config });
    log::info!("Divine listening on http://0.0.0.0:{port}");
    HttpServer::new(move || {
        App::new()
            .app_data(state.clone())
            .app_data(web::PayloadConfig::new(MAX_REQUEST_SIZE))
            .wrap(Logger::default())
            .configure(configure_app)
    })
    .bind(("0.0.0.0", port))?
    .run()
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{
        App,
        http::{StatusCode, header},
        test as aw_test,
    };

    fn test_state() -> Data<AppState> {
        let config = Config::test();
        Data::new(AppState {
            http: proxy::build_client(&config),
            config,
        })
    }

    #[actix_web::test]
    async fn health_endpoint_requires_no_auth() {
        let app =
            aw_test::init_service(App::new().app_data(test_state()).configure(configure_app)).await;
        let response =
            aw_test::call_service(&app, aw_test::TestRequest::get().uri("/up").to_request()).await;
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[actix_web::test]
    async fn inference_requires_a_bearer_token() {
        let app =
            aw_test::init_service(App::new().app_data(test_state()).configure(configure_app)).await;
        let response = aw_test::call_service(
            &app,
            aw_test::TestRequest::post()
                .uri("/openai/v1/responses")
                .set_payload("{}")
                .to_request(),
        )
        .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[actix_web::test]
    async fn an_invalid_token_is_rejected() {
        let app =
            aw_test::init_service(App::new().app_data(test_state()).configure(configure_app)).await;
        let response = aw_test::call_service(
            &app,
            aw_test::TestRequest::post()
                .uri("/anthropic/v1/messages")
                .set_payload("{}")
                .insert_header((header::AUTHORIZATION, "Bearer wrong-key"))
                .to_request(),
        )
        .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    /// A 401 from Divine must be distinguishable from a 401 the upstream
    /// returned, because upstream statuses are forwarded verbatim.
    #[actix_web::test]
    async fn divine_rejections_carry_a_challenge_and_code() {
        let app =
            aw_test::init_service(App::new().app_data(test_state()).configure(configure_app)).await;
        let response = aw_test::call_service(
            &app,
            aw_test::TestRequest::post()
                .uri("/openai/v1/responses")
                .set_payload("{}")
                .to_request(),
        )
        .await;

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response
                .headers()
                .get(header::WWW_AUTHENTICATE)
                .and_then(|value| value.to_str().ok()),
            Some(r#"Bearer realm="divine", error="invalid_token""#)
        );

        let body: serde_json::Value = aw_test::read_body_json(response).await;
        assert_eq!(body["code"], "invalid_api_key");
        assert_eq!(body["error"], "Invalid or missing API key.");
    }

    #[actix_web::test]
    async fn a_valid_token_is_forwarded_to_the_upstream() {
        let app =
            aw_test::init_service(App::new().app_data(test_state()).configure(configure_app)).await;
        let response = aw_test::call_service(
            &app,
            aw_test::TestRequest::post()
                .uri("/openai/v1/responses")
                .set_payload("{}")
                .insert_header((header::AUTHORIZATION, "Bearer test-key"))
                .to_request(),
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    }

    #[actix_web::test]
    async fn google_generate_and_stream_routes_are_registered() {
        let app =
            aw_test::init_service(App::new().app_data(test_state()).configure(configure_app)).await;
        for uri in [
            "/google/v1beta/models/gemini-3.1-pro:generateContent",
            "/google/v1beta/models/gemini-3.1-pro:streamGenerateContent",
        ] {
            let response = aw_test::call_service(
                &app,
                aw_test::TestRequest::post()
                    .uri(uri)
                    .set_payload("{}")
                    .to_request(),
            )
            .await;
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }
    }
}
