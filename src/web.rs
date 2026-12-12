use std::sync::OnceLock;

use axum::{
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};

const INDEX_HTML: &str = include_str!("../frontend/index.html");
const STYLES_CSS: &str = include_str!("../frontend/styles.css");
const APP_JS: &str = include_str!("../frontend/app.js");

fn versioned_index_html() -> &'static str {
    static HTML: OnceLock<String> = OnceLock::new();
    HTML.get_or_init(|| {
        let ver = env!("CARGO_PKG_VERSION");
        INDEX_HTML
            .replace(
                "href=\"/styles.css\"",
                &format!("href=\"/styles.css?v={ver}\""),
            )
            .replace("src=\"/app.js\"", &format!("src=\"/app.js?v={ver}\""))
    })
    .as_str()
}

fn static_response(body: &'static str, content_type: &'static str) -> Response {
    let mut response = (StatusCode::OK, body).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, no-cache, must-revalidate"),
    );
    response
}

pub async fn index_handler() -> Response {
    static_response(versioned_index_html(), "text/html; charset=utf-8")
}

pub async fn styles_handler() -> Response {
    static_response(STYLES_CSS, "text/css; charset=utf-8")
}

pub async fn app_js_handler() -> Response {
    static_response(APP_JS, "application/javascript; charset=utf-8")
}
