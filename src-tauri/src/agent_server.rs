//! Turns agent access over HTTP on and off.

use std::{
    io,
    net::{Ipv4Addr, TcpListener},
    sync::{Arc, Mutex, MutexGuard},
};

use bytescape_core::app::App;
use tauri::async_runtime::{JoinHandle, spawn};

/// Always the same, so an agent can be set up once.
const PORT: u16 = 5178;

pub struct AgentServer {
    app: Arc<App>,
    running: Mutex<Option<Running>>,
}

struct Running {
    port: u16,
    task: JoinHandle<()>,
}

impl AgentServer {
    pub fn new(app: Arc<App>) -> Self {
        Self { app, running: Mutex::default() }
    }

    pub fn start(&self) -> io::Result<()> {
        let mut running = self.running();
        if running.is_some() {
            return Ok(());
        }
        // Any other port if a program has ours: the address shown follows.
        let listen = |port| TcpListener::bind((Ipv4Addr::LOCALHOST, port));
        let listener = listen(PORT).or_else(|_| listen(0))?;
        let port = listener.local_addr()?.port();
        let app = Arc::clone(&self.app);
        let task = spawn(async move {
            if let Err(error) = bytescape_mcp::serve_http(listener, app).await {
                log::error!("agent access stopped: {error}");
            }
        });
        *running = Some(Running { port, task });
        Ok(())
    }

    pub fn stop(&self) {
        if let Some(running) = self.running().take() {
            running.task.abort();
        }
    }

    pub fn url(&self) -> String {
        let port = self.running().as_ref().map_or(PORT, |running| running.port);
        format!("http://127.0.0.1:{port}/mcp")
    }

    fn running(&self) -> MutexGuard<'_, Option<Running>> {
        self.running.lock().expect("nothing panics while holding this")
    }
}
