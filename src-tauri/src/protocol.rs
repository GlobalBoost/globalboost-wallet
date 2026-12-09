//! Custom URI schemes.
//!
//! * `ordcontent://` serves inscription content for the sandboxed viewer. Only
//!   `/content/<id>` and ord's recursive `/r/...` endpoints are allowed, fetched
//!   from the configured Ordpool server (through Tor when on). Responses carry a
//!   strict Content-Security-Policy so content cannot reach the network or the wallet.
//! * `studio://` serves the bundled GlobalBoost Studio. Its policy lets it talk to
//!   model servers on this computer and nothing else, and its window has no access
//!   to wallet commands (see capabilities/).

use crate::commands::ordinals::ord_client;
use crate::state::AppState;
use tauri::http::{Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

const CONTENT_CSP: &str =
    "default-src 'self' ordcontent: http://ordcontent.localhost 'unsafe-eval' 'unsafe-inline' data: blob:; \
     connect-src 'self' ordcontent: http://ordcontent.localhost; form-action 'none'; base-uri 'none'";

const STUDIO_CSP: &str = "default-src 'self' studio: http://studio.localhost 'unsafe-inline' data: blob:; \
     connect-src 'self' http://localhost:* http://127.0.0.1:* http://[::1]:*; \
     img-src 'self' data: blob:; frame-ancestors 'none'; form-action 'none'";

static STUDIO_HTML: &[u8] = include_bytes!("../resources/studio/globalboost-studio.html");

fn text(status: StatusCode, msg: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("Content-Type", "text/plain; charset=utf-8")
        .header("Content-Security-Policy", "default-src 'none'")
        .body(msg.as_bytes().to_vec())
        .unwrap()
}

pub fn ordcontent<R: Runtime>(ctx: UriSchemeContext<'_, R>, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let app = ctx.app_handle().clone();
    let path = match request.uri().query() {
        Some(q) => format!("{}?{q}", request.uri().path()),
        None => request.uri().path().to_string(),
    };
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let resp = match ord_client(&state) {
            Err(e) => text(StatusCode::SERVICE_UNAVAILABLE, &e.message),
            Ok(client) => match client.proxy_path(&path).await {
                Ok(c) => {
                    // Never let content claim to be something the viewer would treat specially.
                    let ct = if c.content_type.len() > 200 {
                        "application/octet-stream".to_string()
                    } else {
                        c.content_type
                    };
                    Response::builder()
                        .status(StatusCode::OK)
                        .header("Content-Type", ct)
                        .header("Content-Security-Policy", CONTENT_CSP)
                        .header("X-Content-Type-Options", "nosniff")
                        .header("Cross-Origin-Resource-Policy", "same-origin")
                        .header("Cache-Control", "max-age=3600")
                        .body(c.bytes)
                        .unwrap()
                }
                Err(bsty_ordinals::OrdpoolError::NotFound) => text(StatusCode::NOT_FOUND, "not found"),
                Err(bsty_ordinals::OrdpoolError::Invalid(_)) => text(StatusCode::FORBIDDEN, "not allowed"),
                Err(e) => text(StatusCode::BAD_GATEWAY, &e.to_string()),
            },
        };
        responder.respond(resp);
    });
}

pub fn studio<R: Runtime>(_ctx: UriSchemeContext<'_, R>, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    match request.uri().path() {
        "/" | "/index.html" => Response::builder()
            .status(StatusCode::OK)
            .header("Content-Type", "text/html; charset=utf-8")
            .header("Content-Security-Policy", STUDIO_CSP)
            .header("X-Content-Type-Options", "nosniff")
            .header("Referrer-Policy", "no-referrer")
            .body(STUDIO_HTML.to_vec())
            .unwrap(),
        _ => text(StatusCode::NOT_FOUND, "not found"),
    }
}
