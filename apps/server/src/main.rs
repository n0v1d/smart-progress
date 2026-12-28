use std::{
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use momentum_server::{
    AppState, app,
    config::Config,
    config::LogFormat,
    db, openapi_json,
    services::{accounts, journeys},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use tracing_subscriber::{EnvFilter, filter::LevelFilter};

const USAGE: &str = "usage: momentum-server [serve|openapi|healthcheck|reset-password <email>]";

#[tokio::main]
async fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        None | Some("serve") => serve().await,
        Some("openapi") => {
            println!("{}", openapi_json()?);
            Ok(())
        }
        Some("healthcheck") => healthcheck().await,
        Some("reset-password") => {
            let email = std::env::args().nth(2).context(USAGE)?;
            reset_password(&email).await
        }
        Some(other) => bail!("unknown command `{other}`\n{USAGE}"),
    }
}

async fn serve() -> Result<()> {
    // A missing .env file is normal in Docker.
    dotenvy::dotenv().ok();
    let config = Config::from_env()?;
    init_logging(config.log_format);

    let pool = db::connect(&config.database_url)
        .await
        .context("could not connect to the database")?;
    // SQLx takes a database lock, so two starting servers cannot migrate at once.
    db::MIGRATOR
        .run(&pool)
        .await
        .context("database migration failed")?;
    journeys::complete_reached(&pool)
        .await
        .context("could not complete finished journeys")?;

    let listener = TcpListener::bind(config.bind_address)
        .await
        .with_context(|| format!("could not listen on {}", config.bind_address))?;
    tracing::info!(address = %config.bind_address, version = env!("CARGO_PKG_VERSION"), "listening");

    tokio::fs::create_dir_all(&config.upload_dir)
        .await
        .with_context(|| format!("could not create {}", config.upload_dir.display()))?;
    let state = AppState::new(pool, config.auth).with_uploads(config.upload_dir);
    let service = app(state).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server stopped unexpectedly")
}

/// Account recovery for whoever runs the server, since there is no email.
async fn reset_password(email: &str) -> Result<()> {
    dotenvy::dotenv().ok();
    let config = Config::from_env()?;
    let pool = db::connect(&config.database_url)
        .await
        .context("could not connect to the database")?;
    let password = accounts::reset_password(&pool, email)
        .await?
        .context("no account has that email")?;
    println!("Temporary password: {password}");
    println!("Every device was signed out. Sign in and change the password.");
    Ok(())
}

fn init_logging(format: LogFormat) {
    let filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .from_env_lossy();
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    match format {
        LogFormat::Text => builder.init(),
        LogFormat::Json => builder.json().init(),
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
    tracing::info!("shutting down");
}

/// Used by the container health check, so the image needs no `curl`.
async fn healthcheck() -> Result<()> {
    let port = std::env::var("BIND_ADDRESS")
        .ok()
        .and_then(|a| a.parse::<std::net::SocketAddr>().ok())
        .map_or(8080, |a| a.port());

    let status = tokio::time::timeout(Duration::from_secs(3), async {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
        stream
            .write_all(
                b"GET /health/ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
            )
            .await?;
        let mut head = [0u8; 12];
        stream.read_exact(&mut head).await?;
        anyhow::Ok(head)
    })
    .await
    .context("health check timed out")??;

    if status.ends_with(b"200") {
        Ok(())
    } else {
        bail!("server is not ready")
    }
}
