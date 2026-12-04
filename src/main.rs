use std::net::SocketAddr;

use tokio::net::TcpListener;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use amoydash::{
    auth::ensure_default_admin, build_router, db::Database, state::AppState,
};

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "amoydash=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let db_path = Database::default_db_path();
    let db = Database::open(&db_path).expect("failed to initialize sqlite database");
    ensure_default_admin(&db).expect("failed to ensure default admin account");

    let state = AppState::new(db);
    let app = build_router(state);

    let bind_addr = std::env::var("AMOYDASH_BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let addr: SocketAddr = bind_addr
        .parse()
        .expect("invalid AMOYDASH_BIND socket address");

    let listener = TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");

    tracing::info!("amoydash listening on http://{}", addr);

    axum::serve(listener, app)
        .await
        .expect("server exited with error");
}
