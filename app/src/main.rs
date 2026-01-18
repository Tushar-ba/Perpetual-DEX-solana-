mod models;
mod config;
mod db;
mod utils;
mod handlers;
mod indexer;
mod reconciler;
mod event_decoder;
mod event_listener;

use actix_web::{web, App, HttpServer};
use log::info;
use std::sync::Arc;
use tokio::task;

use config::Config;
use db::Db;
use event_listener::EventListener;
use reconciler::Reconciler;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    // Initialize logger
    env_logger::init_from_env(env_logger::Env::new().default_filter_or("info"));
    
    // Load configuration
    dotenv::dotenv().ok();
    let config = Arc::new(Config::from_env());
    
    info!("Starting Perp DEX Backend");
    info!("MongoDB URI: {}", config.mongodb_uri);
    info!("Solana RPC: {}", config.solana_rpc_url);
    info!("Program ID: {}", config.program_id);
    
    // Initialize database
    let db = Arc::new(
        Db::new(&config)
            .await
            .expect("Failed to connect to MongoDB")
    );
    
    info!("Connected to MongoDB");
    
    // Start WebSocket event listener in background
    let listener_config = config.clone();
    let listener_db = (*db).clone();
    task::spawn(async move {
        let listener = EventListener::new(&listener_config, listener_db)
            .expect("Failed to create event listener");
        listener.start().await;
    });
    
    info!("Started WebSocket event listener");
    
    // Start reconciler in background
    let reconciler_config = config.clone();
    let reconciler_db = (*db).clone();
    let reconciler_interval = config.reconciler_interval_seconds;
    task::spawn(async move {
        let reconciler = Reconciler::new(&reconciler_config, reconciler_db)
            .expect("Failed to create reconciler");
        reconciler.start(reconciler_interval).await;
    });
    
    info!("Started reconciler (interval: {}s)", reconciler_interval);
    
    // Start HTTP server
    let server_config = config.clone();
    let server_db = db.clone();
    let api_port = server_config.api_port;
    
    info!("Starting HTTP server on port {}", api_port);
    
    HttpServer::new(move || {
        App::new()
            .app_data(web::Data::new(server_config.clone()))
            .app_data(web::Data::new(server_db.clone()))
            .route("/health", web::get().to(health_check))
            .route("/tx/deposit", web::post().to(handlers::build_deposit_transaction))
            .route("/tx/withdraw", web::post().to(handlers::build_withdraw_transaction))
    })
    .bind(("0.0.0.0", api_port))?
    .run()
    .await
}

async fn health_check() -> actix_web::HttpResponse {
    actix_web::HttpResponse::Ok().json(serde_json::json!({
        "status": "ok",
        "service": "perp-dex-backend"
    }))
}
