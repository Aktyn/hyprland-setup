mod app;
mod components;
mod displays;
mod ipc;
mod model;
mod panels;
mod services;
mod state;
mod ui;

use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .try_init()
        .map_err(|e| anyhow::anyhow!("Failed to initialize tracing: {e}"))?;
    tracing::info!("Starting Aktyn Shell");

    app::run()
}
