mod proxy;
mod storage;
mod optimizer;
mod providers;
mod tls;

use proxy::ProxyServer;
use storage::Database;
use optimizer::CacheManager;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt::init();

    tauri::async_runtime::spawn(async move {
        // Initialize database in local AppData
        let app_data = dirs::data_dir()
            .unwrap()
            .join("SaveYourToken");
        std::fs::create_dir_all(&app_data).unwrap();
        
        let db_path = app_data.join("cache.db");
        if !db_path.exists() {
            if let Err(e) = std::fs::File::create(&db_path) {
                tracing::error!("Failed to pre-create SQLite file: {}", e);
            }
        }
        match Database::new(db_path.clone()).await {
            Ok(db) => {
                tracing::info!("Database initialized successfully at {}", db_path.display());
                
                let db_arc = std::sync::Arc::new(db);
                let cache_manager = std::sync::Arc::new(CacheManager::new(db_arc));
                
                let proxy = ProxyServer::new(8888, cache_manager);
                if let Err(e) = proxy.start().await {
                    tracing::error!("Proxy error: {}", e);
                }
            }
            Err(e) => {
                tracing::error!("Failed to initialize database: {}", e);
            }
        }
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
