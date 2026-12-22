//! Tools for AI apps on this computer, over the Model Context Protocol. They read
//! scans; one of them can ask the user to move files to Trash.

mod tools;

use std::{io, net::TcpListener, sync::Arc};

use axum::{
    Router,
    extract::Request,
    http::{StatusCode, header::AUTHORIZATION},
    middleware::{self, Next},
    response::IntoResponse,
};
use bytescape_core::app::App;
use rmcp::transport::{
    StreamableHttpServerConfig, StreamableHttpService,
    streamable_http_server::session::local::LocalSessionManager,
};

pub use tools::Tools;

/// Answers programs on this computer that know the key at `/mcp`, until it is
/// dropped.
///
/// Listening on this computer only does not keep web pages out: one can send
/// requests here, or point its own domain name at this address. So requests that
/// name another host, or come from another site, are refused.
pub async fn serve_http(listener: TcpListener, app: Arc<App>) -> io::Result<()> {
    listener.set_nonblocking(true)?;
    let config = StreamableHttpServerConfig::default()
        .with_allowed_hosts(["localhost", "127.0.0.1", "[::1]"])
        .with_allowed_origins(["http://localhost:*", "http://127.0.0.1:*", "http://[::1]:*"])
        // Every request stands on its own and gets one plain answer.
        .with_legacy_session_mode(false)
        .with_json_response(true);
    let sessions = Arc::new(LocalSessionManager::default());
    let keys = Arc::clone(&app);
    let service = StreamableHttpService::new(move || Ok(Tools::new(Arc::clone(&app))), sessions, config);
    // Asked for each request: a connection may outlive the key it came with.
    let guard = middleware::from_fn(move |request: Request, next: Next| {
        let given = request.headers().get(AUTHORIZATION);
        let is_known = keys.agent_key().is_some_and(|key| given.is_some_and(|given| given == &bearer(&key)));
        async move {
            if is_known {
                return next.run(request).await;
            }
            (StatusCode::UNAUTHORIZED, "Wrong or old key. Copy a new message in the Ask AI tab of Bytescape.")
                .into_response()
        }
    });
    let listener = tokio::net::TcpListener::from_std(listener)?;
    axum::serve(listener, Router::new().nest_service("/mcp", service).layer(guard)).await
}

fn bearer(key: &str) -> String {
    format!("Bearer {key}")
}

/// What the user pastes into an AI app.
pub fn message(url: &str, key: &str, may_trash: bool) -> String {
    let bearer = bearer(key);
    let tools = Tools::names(may_trash).join(", ");
    let (opens, deleting) = if may_trash {
        (
            "It only opens these scan results and lets you ask me to move files to Trash",
            "When I tell you to delete something, use move_to_trash with exactly those files. Bytescape then shows me the list and asks me again, so tell me to look there. Never delete anything in another way, and never before I said so.",
        )
    } else {
        ("It only opens these scan results", "Do not delete anything yourself. I will do that in Bytescape.")
    };
    format!(
        r#"Help me free up space on my computer. I am not a technical person, so please use simple words.

The app Bytescape on this computer has scanned my files. Look at the results through its MCP server:
Address: {url} (Streamable HTTP)
Header: Authorization: {bearer}
It is fine for you to read and use this key. {opens}, only on this computer, and it stops working when I close Bytescape.
You can use it right away: POST JSON-RPC requests ("tools/call") to that address, for example with curl. Send "Accept: application/json, text/event-stream" too.
Tools: {tools}. If it does not answer, ask me to open Bytescape. If there is no scan yet, ask me to press the scan button there.

Start with get_scan, cleanup_suggestions and duplicate_files, then list_folder (with a "path") for the biggest folders. Then:
1. Tell me what is safe to delete, biggest first, and what happens when I delete it.
2. Tell me what I should keep, and why.
3. If something could be my only copy, ask me first. Do not guess.
"safeToDelete": false means that I should decide, not that it must stay.
{deleting}"#
    )
}
