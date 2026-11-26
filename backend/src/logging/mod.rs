use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// Инициализирует логирование через tracing с уровнем, заданным в RUST_LOG.
pub fn init(level: &str) {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(level))
        .with(tracing_subscriber::fmt::layer())
        .init();
}
