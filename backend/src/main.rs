use mercant_backend::app::routes;
use mercant_backend::config::Config;
use mercant_backend::db::connect;
use mercant_backend::logging::init;
use mercant_backend::AppState;
use std::net::SocketAddr;
use tracing::info;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Конфигурация
    let config = Config::from_env()?;

    // 2. Логирование
    init(&config.rust_log);
    info!(
        "конфигурация загружена: порт {}, база {}",
        config.backend_port, config.database_url
    );

    // 3. Подключение к базе данных
    let pool = connect(&config.database_url).await?;
    info!("подключение к PostgreSQL установлено");

    // 4. Автоматический запуск миграций
    info!("применение миграций базы данных...");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|e| format!("ошибка применения миграций: {e}"))?;
    info!("миграции применены успешно");

    // 5. Состояние приложения
    let state = AppState {
        db: pool,
        config: config.clone(),
    };

    // Фоновый воркер автозавершения розыгрышей и аукционов по таймеру (каждые 20 секунд)
    let worker_state = state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(20));
        loop {
            interval.tick().await;
            mercant_backend::services::giveaways::finish_due_giveaways(&worker_state).await;
            mercant_backend::services::auctions::finish_due_auctions(&worker_state).await;
        }
    });

    // Фоновый воркер расчёта пассивного дохода предприятий (проверка каждые 5 минут, начисление за каждый полный час)
    let biz_state = state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(300));
        loop {
            interval.tick().await;
            if let Err(e) = mercant_backend::services::businesses::calculate_passive_income(&biz_state).await {
                tracing::warn!("ошибка фонового расчёта дохода предприятий: {e}");
            }
        }
    });

    // Фоновый воркер ротации объявлений NPC-торговцев на рынке (каждые 15 минут)
    let npc_state = state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(900));
        loop {
            interval.tick().await;
            if let Err(e) = mercant_backend::services::marketplace::refresh_npc_traders(&npc_state).await {
                tracing::warn!("ошибка ротации NPC-торговцев: {e}");
            }
        }
    });

    // 6. Маршруты + middleware записи ошибок в error_logs
    let app = routes()
        .with_state(state.clone())
        .layer(axum::middleware::from_fn_with_state(
            state,
            mercant_backend::app::error_log_layer,
        ));

    // 7. Запуск сервера
    let addr: SocketAddr = format!("{}:{}", config.backend_host, config.backend_port).parse()?;
    info!("запуск бэкенда на {addr}");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
