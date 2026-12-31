use bollard::Docker;
use chrono::Utc;
use serde::Serialize;
use sqlx::postgres::PgPoolOptions;
use std::env;
use std::time::Duration;
use sysinfo::{CpuRefreshKind, Disks, Networks, RefreshKind, System};

#[derive(Debug, Serialize)]
struct SystemMetrics {
    cpu_usage: f64,
    cpu_count: usize,
    memory_total: u64,
    memory_used: u64,
    memory_available: u64,
    swap_total: u64,
    swap_used: u64,
    disk_total: u64,
    disk_used: u64,
    disk_available: u64,
    load_1m: f64,
    load_5m: f64,
    load_15m: f64,
    uptime_seconds: u64,
    network_rx_bytes: u64,
    network_tx_bytes: u64,
    container_count: i32,
    containers_running: i32,
    hostname: String,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    tracing::info!("RomanEcho Monitoring starting");

    let db_url = format!(
        "postgres://{}:{}@{}:{}/{}",
        env::var("DB_USER").unwrap_or_else(|_| "romanecho".into()),
        env::var("DB_PASSWORD").unwrap_or_default(),
        env::var("DB_HOST").unwrap_or_else(|_| "localhost".into()),
        env::var("DB_PORT").unwrap_or_else(|_| "5432".into()),
        env::var("DB_NAME").unwrap_or_else(|_| "romanecho".into()),
    );

    let interval: u64 = env::var("METRICS_INTERVAL")
        .unwrap_or_else(|_| "30".into())
        .parse()
        .unwrap_or(30);

    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&db_url)
        .await
        .expect("Failed to connect to database");

    tracing::info!("Connected to database");

    ensure_table(&pool).await;

    let mut sys = System::new_with_specifics(
        RefreshKind::everything().with_cpu(CpuRefreshKind::everything()),
    );

    loop {
        sys.refresh_all();
        std::thread::sleep(Duration::from_millis(500));
        sys.refresh_cpu_all();

        let metrics = collect_metrics(&sys).await;

        if let Err(e) = store_metrics(&pool, &metrics).await {
            tracing::error!("Failed to store metrics: {}", e);
        } else {
            tracing::debug!(
                "Stored metrics: CPU {:.1}%, RAM {}/{}MB, Disk {}/{}GB",
                metrics.cpu_usage,
                metrics.memory_used / 1024 / 1024,
                metrics.memory_total / 1024 / 1024,
                metrics.disk_used / 1024 / 1024 / 1024,
                metrics.disk_total / 1024 / 1024 / 1024,
            );
        }

        tokio::time::sleep(Duration::from_secs(interval)).await;
    }
}

async fn ensure_table(pool: &sqlx::PgPool) {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS system_metrics (
            id BIGSERIAL PRIMARY KEY,
            timestamp TIMESTAMPTZ NOT NULL DEFAULT now(),
            cpu_usage DOUBLE PRECISION NOT NULL,
            cpu_count INTEGER NOT NULL,
            memory_total BIGINT NOT NULL,
            memory_used BIGINT NOT NULL,
            memory_available BIGINT NOT NULL,
            swap_total BIGINT NOT NULL,
            swap_used BIGINT NOT NULL,
            disk_total BIGINT NOT NULL,
            disk_used BIGINT NOT NULL,
            disk_available BIGINT NOT NULL,
            load_1m DOUBLE PRECISION NOT NULL,
            load_5m DOUBLE PRECISION NOT NULL,
            load_15m DOUBLE PRECISION NOT NULL,
            uptime_seconds BIGINT NOT NULL,
            network_rx_bytes BIGINT NOT NULL,
            network_tx_bytes BIGINT NOT NULL,
            container_count INTEGER NOT NULL DEFAULT 0,
            containers_running INTEGER NOT NULL DEFAULT 0,
            hostname TEXT NOT NULL DEFAULT ''
        )",
    )
    .execute(pool)
    .await
    .expect("Failed to create system_metrics table");

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_system_metrics_timestamp ON system_metrics (timestamp DESC)",
    )
    .execute(pool)
    .await
    .ok();

    tracing::info!("system_metrics table ready");
}

async fn collect_metrics(sys: &System) -> SystemMetrics {
    let cpu_usage = sys.global_cpu_usage() as f64;
    let cpu_count = sys.cpus().len();

    let memory_total = sys.total_memory();
    let memory_used = sys.used_memory();
    let memory_available = sys.available_memory();
    let swap_total = sys.total_swap();
    let swap_used = sys.used_swap();

    let disks = Disks::new_with_refreshed_list();
    let (mut disk_total, mut disk_used, mut disk_available) = (0u64, 0u64, 0u64);
    for disk in disks.list() {
        if disk.mount_point().to_str() == Some("/") {
            disk_total = disk.total_space();
            disk_available = disk.available_space();
            disk_used = disk_total.saturating_sub(disk_available);
            break;
        }
    }

    let load_avg = System::load_average();

    let networks = Networks::new_with_refreshed_list();
    let (mut rx, mut tx) = (0u64, 0u64);
    for (_name, net) in networks.list() {
        rx += net.total_received();
        tx += net.total_transmitted();
    }

    let (container_count, containers_running) = get_docker_stats().await;

    let hostname = System::host_name().unwrap_or_default();

    SystemMetrics {
        cpu_usage,
        cpu_count,
        memory_total,
        memory_used,
        memory_available,
        swap_total,
        swap_used,
        disk_total,
        disk_used,
        disk_available,
        load_1m: load_avg.one,
        load_5m: load_avg.five,
        load_15m: load_avg.fifteen,
        uptime_seconds: System::uptime(),
        network_rx_bytes: rx,
        network_tx_bytes: tx,
        container_count,
        containers_running,
        hostname,
    }
}

async fn get_docker_stats() -> (i32, i32) {
    match Docker::connect_with_socket_defaults() {
        Ok(docker) => {
            match docker
                .list_containers(Some(bollard::container::ListContainersOptions::<String> {
                    all: true,
                    ..Default::default()
                }))
                .await
            {
                Ok(containers) => {
                    let total = containers.len() as i32;
                    let running = containers
                        .iter()
                        .filter(|c| c.state.as_deref() == Some("running"))
                        .count() as i32;
                    (total, running)
                }
                Err(_) => (0, 0),
            }
        }
        Err(_) => (0, 0),
    }
}

async fn store_metrics(
    pool: &sqlx::PgPool,
    m: &SystemMetrics,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO system_metrics (
            timestamp, cpu_usage, cpu_count,
            memory_total, memory_used, memory_available,
            swap_total, swap_used,
            disk_total, disk_used, disk_available,
            load_1m, load_5m, load_15m,
            uptime_seconds, network_rx_bytes, network_tx_bytes,
            container_count, containers_running, hostname
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
            $11, $12, $13, $14, $15, $16, $17, $18, $19, $20
        )",
    )
    .bind(Utc::now())
    .bind(m.cpu_usage)
    .bind(m.cpu_count as i32)
    .bind(m.memory_total as i64)
    .bind(m.memory_used as i64)
    .bind(m.memory_available as i64)
    .bind(m.swap_total as i64)
    .bind(m.swap_used as i64)
    .bind(m.disk_total as i64)
    .bind(m.disk_used as i64)
    .bind(m.disk_available as i64)
    .bind(m.load_1m)
    .bind(m.load_5m)
    .bind(m.load_15m)
    .bind(m.uptime_seconds as i64)
    .bind(m.network_rx_bytes as i64)
    .bind(m.network_tx_bytes as i64)
    .bind(m.container_count)
    .bind(m.containers_running)
    .bind(&m.hostname)
    .execute(pool)
    .await?;

    // Keep only last 24h of data
    sqlx::query(
        "DELETE FROM system_metrics WHERE timestamp < now() - interval '24 hours'",
    )
    .execute(pool)
    .await
    .ok();

    Ok(())
}
