mod config;
mod http;
mod index;
mod pin;
mod sync;

use std::fs;
use std::io;
use std::net::SocketAddr;
use std::path::Path;

pub use config::ConfigError;
pub use index::IndexError;
pub use sync::SyncError;

use index::Index;

const CLONE_DIR: &str = "catalog";
const INDEX_FILE: &str = "index.sqlite";

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Sync(#[from] SyncError),
    #[error(transparent)]
    Index(#[from] IndexError),
    #[error(transparent)]
    Io(#[from] io::Error),
}

pub fn run(config_path: &Path) -> Result<(), ServeError> {
    let config = config::load(config_path)?;
    fs::create_dir_all(&config.data_dir)?;
    let clone = config.data_dir.join(CLONE_DIR);
    sync::ensure_clone(&config.catalog.remote, &clone)?;
    let index = Index::new(config.data_dir.join(INDEX_FILE));
    let indexed = index.rebuild(&clone)?;
    eprintln!("canon serve: indexed {} entries", indexed.entries);
    for id in &indexed.skipped {
        eprintln!("canon serve: skipped {id}: no comment syntax known for its language");
    }

    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(config.listen).await?;
        eprintln!(
            "canon serve: listening on http://{}",
            listener.local_addr()?
        );
        let app = http::router(index, config.limits);
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
    })?;
    Ok(())
}
