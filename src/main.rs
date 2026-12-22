mod adapters;
mod model;
use ring::rand::{SecureRandom, SystemRandom};
fn random_id() -> String {
    let mut b = [0u8; 16];
    SystemRandom::new().fill(&mut b).unwrap();
    hex::encode(b)
}
mod api;
mod scheduler;
mod store;
use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::get,
};
use include_dir::{Dir, include_dir};
static DIST: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/web/dist");
async fn asset(uri: Uri) -> Response {
    let name = uri.path().trim_start_matches('/');
    if name.starts_with("api/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let file = if name.is_empty() || !name.contains('.') {
        "index.html"
    } else {
        name
    };
    if let Some(f) = DIST.get_file(file) {
        return (
            [
                (
                    header::CONTENT_TYPE,
                    mime_guess::from_path(file)
                        .first_or_octet_stream()
                        .to_string(),
                ),
                (
                    header::CACHE_CONTROL,
                    if file == "index.html" {
                        "no-cache"
                    } else {
                        "public,max-age=86400"
                    }
                    .to_owned(),
                ),
            ],
            f.contents(),
        )
            .into_response();
    }
    (
        StatusCode::NOT_FOUND,
        "未嵌入前端。请在 web 下执行 pnpm install --frozen-lockfile && pnpm run build，再重新构建 Rust 程序。",
    )
        .into_response()
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let addr = std::env::var("GS_BIND").unwrap_or_else(|_| "127.0.0.1:8732".into());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    let dir = std::env::var_os("GS_DATA").unwrap_or_else(|| "data".into());
    let app = store::App::new(std::path::Path::new(&dir))?;
    if let Ok(path) = std::env::var("GS_ADMIN_PASSWORD_FILE") {
        let mut db = app.lock();
        if db.password.is_none() {
            db.password(store::hash_password(
                std::fs::read_to_string(path)?.trim_end(),
            )?)?;
        }
    }
    tokio::spawn(scheduler::run(app.clone()));
    tokio::spawn(scheduler::calendar_job(app.clone()));
    let routes = Router::new()
        .route("/api", get(api::get).post(api::post))
        .fallback(get(asset))
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
        .layer(axum::middleware::map_response(headers))
        .with_state(app);
    println!("Good Sleep · http://{addr}");
    axum::serve(listener, routes).await?;
    Ok(())
}

async fn headers(mut response: Response) -> Response {
    let h = response.headers_mut();
    h.entry(header::CACHE_CONTROL)
        .or_insert("no-store".parse().unwrap());
    h.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    let policy = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; object-src 'none'; base-uri 'self'; form-action 'self'";
    h.insert(header::CONTENT_SECURITY_POLICY, policy.parse().unwrap());
    response
}
