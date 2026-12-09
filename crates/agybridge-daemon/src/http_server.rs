use agybridge_core::protocol::MAX_REQUEST_BYTES;
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::json;
use std::{sync::Arc, time::Duration};
use tower_http::{limit::RequestBodyLimitLayer, timeout::TimeoutLayer};

struct ServerState {
    access_key: String,
    port: u16,
}

fn authorize(state: &ServerState, headers: &HeaderMap) -> Result<(), StatusCode> {
    let expected_host = format!("127.0.0.1:{}", state.port);
    if headers.get("host").and_then(|v| v.to_str().ok()) != Some(expected_host.as_str()) {
        return Err(StatusCode::FORBIDDEN);
    }
    // Browser origins remain disabled until explicit extension enrollment is implemented.
    if headers.contains_key("origin") {
        return Err(StatusCode::FORBIDDEN);
    }
    let supplied = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    if supplied.len() != state.access_key.len() {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let difference = supplied
        .bytes()
        .zip(state.access_key.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b));
    if difference != 0 {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(())
}

async fn health(State(state): State<Arc<ServerState>>, headers: HeaderMap) -> Response {
    if let Err(status) = authorize(&state, &headers) {
        return status.into_response();
    }
    Json(json!({"status":"ok","version":agybridge_core::VERSION,"mode":"pure_alpha"}))
        .into_response()
}

async fn tools(State(state): State<Arc<ServerState>>, headers: HeaderMap) -> Response {
    if let Err(status) = authorize(&state, &headers) {
        return status.into_response();
    }
    Json(json!({"version":agybridge_core::VERSION,"toolNames":["system_version","synthetic_echo"],"mode":"pure_alpha"})).into_response()
}

async fn request(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(status) = authorize(&state, &headers) {
        return status.into_response();
    }
    if headers.get("content-type").and_then(|v| v.to_str().ok()) != Some("application/json") {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    Json(super::process_request(&body)).into_response()
}

pub async fn serve(port: u16) -> Result<(), Box<dyn std::error::Error>> {
    let access_key = std::env::var("AGYBRIDGE_ALPHA_KEY")
        .map_err(|_| "AGYBRIDGE_ALPHA_KEY must be configured")?;
    if access_key.len() != 64 || !access_key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("access key must contain 64 hexadecimal characters".into());
    }
    let state = Arc::new(ServerState { access_key, port });
    let app = Router::new()
        .route("/health", get(health))
        .route("/tools", get(tools))
        .route("/v1/request", post(request))
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES))
        .layer(RequestBodyLimitLayer::new(MAX_REQUEST_BYTES))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(10),
        ))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    eprintln!(
        "AgyBridge v{} | Your AI. Your machine.",
        env!("CARGO_PKG_VERSION")
    );
    eprintln!("Development preview | Pure tools only");
    eprintln!("Listening on http://127.0.0.1:{port}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> ServerState {
        ServerState {
            access_key: "a".repeat(64),
            port: 3101,
        }
    }
    fn headers() -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert("host", "127.0.0.1:3101".parse().unwrap());
        h.insert(
            "authorization",
            format!("Bearer {}", "a".repeat(64)).parse().unwrap(),
        );
        h
    }
    #[test]
    fn valid_access_allowed() {
        assert!(authorize(&state(), &headers()).is_ok());
    }
    #[test]
    fn missing_access_denied() {
        let mut h = headers();
        h.remove("authorization");
        assert_eq!(authorize(&state(), &h), Err(StatusCode::UNAUTHORIZED));
    }
    #[test]
    fn incorrect_access_denied() {
        let mut h = headers();
        h.insert(
            "authorization",
            format!("Bearer {}", "b".repeat(64)).parse().unwrap(),
        );
        assert_eq!(authorize(&state(), &h), Err(StatusCode::UNAUTHORIZED));
    }
    #[test]
    fn invalid_host_denied() {
        let mut h = headers();
        h.insert("host", "example.invalid".parse().unwrap());
        assert_eq!(authorize(&state(), &h), Err(StatusCode::FORBIDDEN));
    }
    #[test]
    fn browser_origin_denied_by_default() {
        let mut h = headers();
        h.insert("origin", "https://example.invalid".parse().unwrap());
        assert_eq!(authorize(&state(), &h), Err(StatusCode::FORBIDDEN));
    }
}
