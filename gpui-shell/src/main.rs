mod app;
mod config;
mod ipc;
mod model;
mod services;
mod ui;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().init();
    tracing::info!("Starting Aktyn Shell");
    app::run();
}
